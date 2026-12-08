use crate::framing;
use crate::node::{Node, Source};
use crate::pb::Message;
use anyhow::{anyhow, Context, Result};
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::{Connection, Endpoint};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{ring, CryptoProvider};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const ALPN: &[u8] = b"relay/1";

/// The peer uses a throwaway self-signed certificate. Certificate management is out of scope,
/// so the client accepts it without checking (the link is still encrypted).
#[derive(Debug)]
struct AcceptAny(Arc<CryptoProvider>);

impl ServerCertVerifier for AcceptAny {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

#[allow(deprecated)] // the post-quantum default needs a newer rustls feature; plain ring is enough here
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

pub fn server_endpoint(addr: SocketAddr) -> Result<Endpoint> {
    let provider = provider();
    let ck = rcgen::generate_simple_self_signed(vec!["relay".into()])?;
    let cert = ck.cert.der().clone();
    let key = PrivatePkcs8KeyDer::from(ck.key_pair.serialize_der());
    let mut crypto = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_single_cert(vec![cert], key.into())?;
    crypto.alpn_protocols = vec![ALPN.to_vec()];
    let cfg = quinn::ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(crypto)?));
    Ok(Endpoint::server(cfg, addr)?)
}

fn client_endpoint() -> Result<Endpoint> {
    let provider = provider();
    let mut crypto = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AcceptAny(provider)))
        .with_no_client_auth();
    crypto.alpn_protocols = vec![ALPN.to_vec()];
    let mut ep = Endpoint::client("0.0.0.0:0".parse()?)?;
    ep.set_default_client_config(quinn::ClientConfig::new(Arc::new(
        QuicClientConfig::try_from(crypto)?,
    )));
    Ok(ep)
}

/// Accept QUIC connections from a peer relay. Each message arrives on its own bidirectional
/// stream and is answered with one ack byte once the node has taken it.
pub async fn serve(endpoint: Endpoint, node: Arc<Node>) {
    tracing::info!(addr = ?endpoint.local_addr().ok(), "quic listening");
    while let Some(incoming) = endpoint.accept().await {
        let node = node.clone();
        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            tracing::info!(remote = %conn.remote_address(), "quic peer connected");
            while let Ok((mut send, mut recv)) = conn.accept_bi().await {
                let node = node.clone();
                tokio::spawn(async move {
                    let result = async {
                        let msg = framing::read_frame(&mut recv).await?;
                        node.ingest(msg, Source::Quic).await?;
                        send.write_all(&[1]).await?;
                        let _ = send.finish(); // the peer may already have read the ack and closed its side
                        anyhow::Ok(())
                    }
                    .await;
                    if let Err(e) = result {
                        tracing::warn!(error = %e, "quic stream failed");
                    }
                });
            }
        });
    }
}

/// Client side of the link. Delivery is at-least-once: a failed attempt is retried on a fresh
/// connection, and the peer drops the repeat by message id.
pub struct Forwarder {
    endpoint: Endpoint,
    peer: String,
    conn: Mutex<Option<Connection>>,
    dup_every: u64,
    counter: AtomicU64,
}

impl Forwarder {
    pub fn new(peer: String, dup_every: u64) -> Result<Self> {
        Ok(Self {
            endpoint: client_endpoint()?,
            peer,
            conn: Mutex::new(None),
            dup_every,
            counter: AtomicU64::new(0),
        })
    }

    async fn connection(&self) -> Result<Connection> {
        let mut guard = self.conn.lock().await;
        if let Some(c) = guard.as_ref() {
            if c.close_reason().is_none() {
                return Ok(c.clone());
            }
        }
        let addr = tokio::net::lookup_host(&self.peer)
            .await?
            .next()
            .ok_or_else(|| anyhow!("cannot resolve {}", self.peer))?;
        let conn = self
            .endpoint
            .connect(addr, "relay")?
            .await
            .context("quic connect")?;
        *guard = Some(conn.clone());
        Ok(conn)
    }

    async fn send_once(&self, frame: &[u8]) -> Result<()> {
        let conn = self.connection().await?;
        let (mut send, mut recv) = conn.open_bi().await?;
        send.write_all(frame).await?;
        send.finish()?;
        let mut ack = [0u8; 1];
        recv.read_exact(&mut ack).await?;
        Ok(())
    }

    pub async fn forward(&self, msg: &Message) -> Result<Duration> {
        let frame = framing::encode(msg);
        let start = Instant::now();
        let mut attempt = 0u32;
        loop {
            match self.send_once(&frame).await {
                Ok(()) => break,
                Err(e) if attempt < 5 => {
                    attempt += 1;
                    tracing::warn!(attempt, error = %e, "forward failed, retrying");
                    *self.conn.lock().await = None;
                    tokio::time::sleep(Duration::from_millis(200 * attempt as u64)).await;
                }
                Err(e) => return Err(e),
            }
        }
        // Simulated redelivery: every Nth message is sent a second time, as a retry after a lost ack would.
        let n = self.counter.fetch_add(1, Ordering::Relaxed) + 1;
        if self.dup_every > 0 && n.is_multiple_of(self.dup_every) {
            self.send_once(&frame).await?;
        }
        Ok(start.elapsed())
    }
}
