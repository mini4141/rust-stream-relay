use crate::config::Config;
use crate::node::Node;
use crate::pb::relay_client::RelayClient;
use crate::pb::{Message, StatsRequest};
use axum::extract::{Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use futures::{stream, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::convert::Infallible;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio_stream::wrappers::IntervalStream;
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
pub struct AppState {
    pub node: Arc<Node>,
    pub cfg: Arc<Config>,
    pub http: reqwest::Client,
}

pub fn router(state: AppState) -> Router {
    let mut app = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/metrics", get(metrics))
        .route("/api/stats", get(stats))
        .route("/api/events", get(events))
        .route("/api/send", post(send))
        .with_state(state.clone());
    if let Some(dir) = &state.cfg.static_dir {
        app = app.fallback_service(
            ServeDir::new(dir).fallback(ServeFile::new(format!("{dir}/index.html"))),
        );
    }
    app
}

async fn metrics(State(s): State<AppState>) -> impl IntoResponse {
    (
        [("content-type", "text/plain; version=0.0.4")],
        s.node.metrics.render(),
    )
}

/// Local counters, the peer's counters (over gRPC `Stats`) and the consumer's counts.
async fn collect(s: &AppState) -> Value {
    let me = s.node.snapshot();
    let mut nodes = vec![json!({
        "node": me.node, "received": me.received, "forwarded": me.forwarded,
        "deduped": me.deduped, "published": me.published
    })];
    if let Some(peer) = &s.cfg.peer_grpc {
        if let Ok(ch) = tonic::transport::Endpoint::from_shared(peer.clone())
            .map(|e| e.connect_timeout(Duration::from_secs(1)).connect_lazy())
        {
            if let Ok(r) = RelayClient::new(ch).stats(StatsRequest {}).await {
                let p = r.into_inner();
                nodes.push(json!({
                    "node": p.node, "received": p.received, "forwarded": p.forwarded,
                    "deduped": p.deduped, "published": p.published
                }));
            }
        }
    }
    let mut consumer = Value::Null;
    if let Some(url) = &s.cfg.consumer_url {
        if let Ok(r) = s
            .http
            .get(format!("{url}/counts"))
            .timeout(Duration::from_secs(1))
            .send()
            .await
        {
            consumer = r.json().await.unwrap_or(Value::Null);
        }
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    json!({ "ts": ts, "nodes": nodes, "consumer": consumer })
}

async fn stats(State(s): State<AppState>) -> Json<Value> {
    Json(collect(&s).await)
}

async fn events(
    State(s): State<AppState>,
) -> Sse<impl futures::Stream<Item = Result<Event, Infallible>>> {
    let ticks = IntervalStream::new(tokio::time::interval(Duration::from_millis(500)));
    let out = ticks.then(move |_| {
        let s = s.clone();
        async move { Ok(Event::default().data(collect(&s).await.to_string())) }
    });
    Sse::new(out).keep_alive(KeepAlive::default())
}

#[derive(Deserialize)]
struct SendParams {
    n: Option<u64>,
    /// Resend this many ids from the client, to show the dedupe at the ingest.
    dup: Option<u64>,
}

#[derive(Serialize)]
struct SendResult {
    run: String,
    sent: u64,
    acked: u64,
    duplicate_acks: u64,
    failed: u64,
    elapsed_ms: u128,
    msgs_per_sec: u64,
}

/// Demo sender: N messages through this node's own gRPC `Send`, 32 at a time.
async fn send(State(s): State<AppState>, Query(p): Query<SendParams>) -> Json<SendResult> {
    // Run to completion even if the caller disconnects, so a dropped request never leaves messages half-processed.
    Json(tokio::spawn(run_send(s, p)).await.expect("send task"))
}

async fn run_send(s: AppState, p: SendParams) -> SendResult {
    let n = p.n.unwrap_or(1000).min(100_000);
    let dup = p.dup.unwrap_or(0).min(n);
    let run = format!("run-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    let url = format!("http://127.0.0.1:{}", s.cfg.grpc_port());
    let channel = tonic::transport::Endpoint::from_shared(url)
        .expect("url")
        .connect_lazy();
    let start = Instant::now();
    let ids: Vec<u64> = (0..n).chain(0..dup).collect();
    let results: Vec<Option<bool>> = stream::iter(ids)
        .map(|i| {
            let mut client = RelayClient::new(channel.clone());
            let run = run.clone();
            async move {
                let msg = Message {
                    id: format!("{run}-{i}"),
                    payload: format!("event {i}").into_bytes(),
                    sent_at_ms: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_millis() as i64)
                        .unwrap_or(0),
                };
                client
                    .send(msg)
                    .await
                    .ok()
                    .map(|r| r.into_inner().duplicate)
            }
        })
        .buffer_unordered(32)
        .collect()
        .await;
    let elapsed = start.elapsed();
    let acked = results.iter().filter(|r| r.is_some()).count() as u64;
    let duplicate_acks = results.iter().filter(|r| **r == Some(true)).count() as u64;
    let failed = results.len() as u64 - acked;
    tracing::info!(%run, sent = n, acked, duplicate_acks, failed, elapsed_ms = elapsed.as_millis() as u64, "demo send finished");
    SendResult {
        run,
        sent: n + dup,
        acked,
        duplicate_acks,
        failed,
        elapsed_ms: elapsed.as_millis(),
        msgs_per_sec: (acked as f64 / elapsed.as_secs_f64().max(0.001)) as u64,
    }
}
