use prometheus::{Encoder, Histogram, HistogramOpts, IntCounter, Registry, TextEncoder};
use tracing_subscriber::EnvFilter;

/// Structured JSON logs on stdout.
pub fn init_tracing() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,rdkafka=warn"));
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(filter)
        .with_current_span(false)
        .init();
}

/// Prometheus counters for one node. The same counters feed the gRPC `Stats` call.
pub struct Metrics {
    pub registry: Registry,
    pub received: IntCounter,
    pub forwarded: IntCounter,
    pub deduped: IntCounter,
    pub published: IntCounter,
    pub publish_errors: IntCounter,
    pub socks5_connections: IntCounter,
    pub forward_seconds: Histogram,
}

fn counter(registry: &Registry, name: &str, help: &str) -> IntCounter {
    let c = IntCounter::new(name, help).expect("counter");
    registry.register(Box::new(c.clone())).expect("register");
    c
}

impl Metrics {
    pub fn new(node: &str) -> Self {
        let registry = Registry::new_custom(
            Some("relay".into()),
            Some([("node".to_string(), node.to_string())].into()),
        )
        .expect("registry");
        let forward_seconds = Histogram::with_opts(
            HistogramOpts::new("forward_seconds", "QUIC forward round trip").buckets(vec![
                0.0005, 0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 1.0,
            ]),
        )
        .expect("histogram");
        registry
            .register(Box::new(forward_seconds.clone()))
            .expect("register");
        Self {
            received: counter(
                &registry,
                "messages_received_total",
                "Unique messages accepted",
            ),
            forwarded: counter(
                &registry,
                "messages_forwarded_total",
                "Messages acknowledged by the peer over QUIC",
            ),
            deduped: counter(
                &registry,
                "messages_deduped_total",
                "Redeliveries dropped by id",
            ),
            published: counter(
                &registry,
                "messages_published_total",
                "Messages published to Kafka or RabbitMQ",
            ),
            publish_errors: counter(&registry, "publish_errors_total", "Failed sink publishes"),
            socks5_connections: counter(
                &registry,
                "socks5_connections_total",
                "SOCKS5 CONNECT requests served",
            ),
            forward_seconds,
            registry,
        }
    }

    pub fn render(&self) -> String {
        let mut buf = Vec::new();
        TextEncoder::new()
            .encode(&self.registry.gather(), &mut buf)
            .expect("encode metrics");
        String::from_utf8(buf).unwrap_or_default()
    }
}
