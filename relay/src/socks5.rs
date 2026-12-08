use crate::telemetry::Metrics;
use anyhow::{bail, Result};
use std::sync::Arc;
use tokio::io::{copy_bidirectional, AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Minimal SOCKS5: no authentication, CONNECT only.
pub async fn serve(addr: &str, metrics: Arc<crate::node::Node>) -> Result<()> {
    let listener = TcpListener::bind(addr).await?;
    tracing::info!(addr, "socks5 listening");
    loop {
        let (sock, peer) = listener.accept().await?;
        let node = metrics.clone();
        tokio::spawn(async move {
            if let Err(e) = handle(sock, &node.metrics).await {
                tracing::warn!(%peer, error = %e, "socks5 session failed");
            }
        });
    }
}

async fn handle(mut c: TcpStream, metrics: &Metrics) -> Result<()> {
    let mut head = [0u8; 2];
    c.read_exact(&mut head).await?;
    if head[0] != 5 {
        bail!("not a SOCKS5 client");
    }
    let mut methods = vec![0u8; head[1] as usize];
    c.read_exact(&mut methods).await?;
    if !methods.contains(&0) {
        c.write_all(&[5, 0xff]).await?;
        bail!("client offers no 'no authentication' method");
    }
    c.write_all(&[5, 0]).await?;

    let mut req = [0u8; 4];
    c.read_exact(&mut req).await?;
    if req[1] != 1 {
        c.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        bail!("only CONNECT is supported");
    }
    let host = match req[3] {
        1 => {
            let mut a = [0u8; 4];
            c.read_exact(&mut a).await?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        3 => {
            let len = c.read_u8().await? as usize;
            let mut name = vec![0u8; len];
            c.read_exact(&mut name).await?;
            String::from_utf8(name)?
        }
        4 => {
            let mut a = [0u8; 16];
            c.read_exact(&mut a).await?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        _ => bail!("unknown address type"),
    };
    let port = c.read_u16().await?;
    match TcpStream::connect((host.as_str(), port)).await {
        Ok(mut upstream) => {
            c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            metrics.socks5_connections.inc();
            tracing::info!(%host, port, "socks5 connect");
            let _ = copy_bidirectional(&mut c, &mut upstream).await;
            Ok(())
        }
        Err(e) => {
            c.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            bail!("connect to {host}:{port} failed: {e}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Node;
    use crate::sinks::Sinks;

    #[tokio::test]
    async fn connect_through_the_proxy() {
        let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let tport = target.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = target.accept().await.unwrap();
            s.write_all(b"hello").await.unwrap();
        });
        let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let paddr = proxy.local_addr().unwrap();
        drop(proxy);
        let node = Arc::new(Node::new("t", Sinks::none(), None));
        let addr = paddr.to_string();
        tokio::spawn(async move { serve(&addr, node).await });
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        let mut c = TcpStream::connect(paddr).await.unwrap();
        c.write_all(&[5, 1, 0]).await.unwrap();
        let mut r = [0u8; 2];
        c.read_exact(&mut r).await.unwrap();
        assert_eq!(r, [5, 0]);
        let mut req = vec![5, 1, 0, 1, 127, 0, 0, 1];
        req.extend_from_slice(&tport.to_be_bytes());
        c.write_all(&req).await.unwrap();
        let mut rep = [0u8; 10];
        c.read_exact(&mut rep).await.unwrap();
        assert_eq!(rep[1], 0);
        let mut body = [0u8; 5];
        c.read_exact(&mut body).await.unwrap();
        assert_eq!(&body, b"hello");
    }
}
