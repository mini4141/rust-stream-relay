//! Reads relay.events from Kafka and RabbitMQ and counts what arrives, per source.
use anyhow::Result;
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use futures::StreamExt;
use lapin::options::{BasicAckOptions, BasicConsumeOptions, QueueDeclareOptions};
use lapin::types::FieldTable;
use prometheus::{Encoder, IntCounterVec, Opts, Registry, TextEncoder};
use prost::Message as _;
use rdkafka::consumer::{Consumer, StreamConsumer};
use rdkafka::Message as _;
use relay::pb::Message;
use relay::sinks::{kafka_client_config, rabbit_connect, retry};
use relay::telemetry::init_tracing;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Source {
    total: u64,
    unique: HashSet<String>,
}

struct State_ {
    kafka: Mutex<Source>,
    rabbitmq: Mutex<Source>,
    seen: IntCounterVec,
    registry: Registry,
}

type Shared = Arc<State_>;

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

fn record(src: &Mutex<Source>, seen: &IntCounterVec, label: &str, bytes: &[u8]) {
    if let Ok(m) = Message::decode(bytes) {
        let mut s = src.lock().expect("lock");
        s.total += 1;
        s.unique.insert(m.id);
        seen.with_label_values(&[label]).inc();
    }
}

async fn run_kafka(st: Shared, brokers: String, topic: String) -> Result<()> {
    let password = env("KAFKA_SASL_PASSWORD");
    let consumer: StreamConsumer = kafka_client_config(&brokers, password.as_deref())
        .set("group.id", "relay-consumer")
        .set("auto.offset.reset", "earliest")
        .set("enable.auto.commit", "true")
        .create()?;
    consumer.subscribe(&[&topic])?;
    tracing::info!(%brokers, %topic, "kafka consumer subscribed");
    loop {
        match consumer.recv().await {
            Ok(m) => {
                if let Some(p) = m.payload() {
                    record(&st.kafka, &st.seen, "kafka", p);
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "kafka receive error");
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        }
    }
}

async fn run_rabbit(st: Shared, url: String, queue: String) -> Result<()> {
    let conn = retry("rabbitmq", || rabbit_connect(&url)).await?;
    let ch = conn.create_channel().await?;
    ch.queue_declare(
        &queue,
        QueueDeclareOptions {
            durable: true,
            ..Default::default()
        },
        FieldTable::default(),
    )
    .await?;
    let mut deliveries = ch
        .basic_consume(
            &queue,
            "relay-consumer",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await?;
    tracing::info!(%queue, "rabbitmq consumer ready");
    while let Some(d) = deliveries.next().await {
        let d = d?;
        record(&st.rabbitmq, &st.seen, "rabbitmq", &d.data);
        d.ack(BasicAckOptions::default()).await?;
    }
    Ok(())
}

fn view(s: &Mutex<Source>) -> Value {
    let s = s.lock().expect("lock");
    json!({ "messages": s.total, "unique": s.unique.len() })
}

async fn counts(State(st): State<Shared>) -> Json<Value> {
    Json(json!({ "kafka": view(&st.kafka), "rabbitmq": view(&st.rabbitmq) }))
}

async fn reset(State(st): State<Shared>) -> Json<Value> {
    *st.kafka.lock().expect("lock") = Source::default();
    *st.rabbitmq.lock().expect("lock") = Source::default();
    Json(json!({ "reset": true }))
}

async fn metrics(State(st): State<Shared>) -> String {
    let mut buf = Vec::new();
    TextEncoder::new()
        .encode(&st.registry.gather(), &mut buf)
        .ok();
    String::from_utf8(buf).unwrap_or_default()
}

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();
    let registry = Registry::new();
    let seen = IntCounterVec::new(
        Opts::new("consumer_messages_total", "Messages read per source"),
        &["source"],
    )?;
    registry.register(Box::new(seen.clone()))?;
    let st: Shared = Arc::new(State_ {
        kafka: Mutex::default(),
        rabbitmq: Mutex::default(),
        seen,
        registry,
    });

    if let Some(brokers) = env("KAFKA_BROKERS") {
        let topic = env("KAFKA_TOPIC").unwrap_or_else(|| "relay.events".into());
        let st = st.clone();
        tokio::spawn(async move {
            if let Err(e) = run_kafka(st, brokers, topic).await {
                tracing::error!(error = %e, "kafka consumer stopped");
            }
        });
    }
    if let Some(url) = env("RABBIT_URL") {
        let queue = env("RABBIT_QUEUE").unwrap_or_else(|| "relay.events".into());
        let st = st.clone();
        tokio::spawn(async move {
            if let Err(e) = run_rabbit(st, url, queue).await {
                tracing::error!(error = %e, "rabbitmq consumer stopped");
            }
        });
    }

    let app = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/counts", get(counts))
        .route("/reset", post(reset))
        .route("/metrics", get(metrics))
        .with_state(st);
    let addr = env("HTTP_ADDR").unwrap_or_else(|| "0.0.0.0:8090".into());
    tracing::info!(%addr, "consumer http listening");
    axum::serve(tokio::net::TcpListener::bind(&addr).await?, app).await?;
    Ok(())
}
