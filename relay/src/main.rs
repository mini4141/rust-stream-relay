use anyhow::Result;
use relay::config::Config;
use relay::grpc::RelaySvc;
use relay::http::{router, AppState};
use relay::node::Node;
use relay::pb::relay_server::RelayServer;
use relay::quic::{self, Forwarder};
use relay::sinks::Sinks;
use relay::{socks5, store, telemetry};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    telemetry::init_tracing();
    let cfg = Arc::new(Config::from_env());
    // Never log the whole config: it holds broker and queue credentials.
    tracing::info!(
        node = %cfg.node,
        grpc = %cfg.grpc_addr,
        http = %cfg.http_addr,
        quic_listen = ?cfg.quic_listen,
        peer_quic = ?cfg.peer_quic,
        kafka = cfg.kafka_brokers.is_some(),
        rabbitmq = cfg.rabbit_url.is_some(),
        "starting"
    );

    let sinks = Sinks::from_config(&cfg).await?;
    let forwarder = match &cfg.peer_quic {
        Some(peer) => Some(Forwarder::new(peer.clone(), cfg.forward_dup_every)?),
        None => None,
    };
    let node = Arc::new(Node::new(&cfg.node, sinks, forwarder));

    let pool = store::open(&cfg.data_dir).await?;
    store::spawn_flusher(pool, node.clone());

    if let Some(listen) = &cfg.quic_listen {
        let endpoint = quic::server_endpoint(listen.parse()?)?;
        tokio::spawn(quic::serve(endpoint, node.clone()));
    }
    if let Some(addr) = cfg.socks5_addr.clone() {
        let n = node.clone();
        tokio::spawn(async move {
            if let Err(e) = socks5::serve(&addr, n).await {
                tracing::error!(error = %e, "socks5 stopped");
            }
        });
    }

    let state = AppState {
        node: node.clone(),
        cfg: cfg.clone(),
        http: reqwest::Client::new(),
    };
    let listener = tokio::net::TcpListener::bind(&cfg.http_addr).await?;
    tracing::info!(addr = %cfg.http_addr, "http listening");
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, router(state)).await {
            tracing::error!(error = %e, "http stopped");
        }
    });

    let grpc_addr = cfg.grpc_addr.parse()?;
    tracing::info!(addr = %grpc_addr, "grpc listening");
    tonic::transport::Server::builder()
        .add_service(RelayServer::new(RelaySvc { node }))
        .serve_with_shutdown(grpc_addr, async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
