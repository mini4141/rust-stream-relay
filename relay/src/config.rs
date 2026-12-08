use std::env;

/// Runtime configuration, read from environment variables (see `.env.example`).
#[derive(Clone, Debug)]
pub struct Config {
    pub node: String,
    pub grpc_addr: String,
    pub http_addr: String,
    pub socks5_addr: Option<String>,
    pub quic_listen: Option<String>,
    pub peer_quic: Option<String>,
    pub peer_grpc: Option<String>,
    pub kafka_brokers: Option<String>,
    pub kafka_topic: String,
    pub kafka_sasl_password: Option<String>,
    pub rabbit_url: Option<String>,
    pub rabbit_queue: String,
    pub data_dir: String,
    pub static_dir: Option<String>,
    pub consumer_url: Option<String>,
    pub forward_dup_every: u64,
}

fn opt(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.is_empty())
}

fn or(key: &str, default: &str) -> String {
    opt(key).unwrap_or_else(|| default.to_string())
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            node: or("NODE", "relay"),
            grpc_addr: or("GRPC_ADDR", "0.0.0.0:50051"),
            http_addr: or("HTTP_ADDR", "0.0.0.0:8080"),
            socks5_addr: opt("SOCKS5_ADDR"),
            quic_listen: opt("QUIC_LISTEN"),
            peer_quic: opt("PEER_QUIC"),
            peer_grpc: opt("PEER_GRPC"),
            kafka_brokers: opt("KAFKA_BROKERS"),
            kafka_topic: or("KAFKA_TOPIC", "relay.events"),
            kafka_sasl_password: opt("KAFKA_SASL_PASSWORD"),
            rabbit_url: opt("RABBIT_URL"),
            rabbit_queue: or("RABBIT_QUEUE", "relay.events"),
            data_dir: or("DATA_DIR", "./data"),
            static_dir: opt("STATIC_DIR"),
            consumer_url: opt("CONSUMER_URL"),
            forward_dup_every: or("FORWARD_DUP_EVERY", "0").parse().unwrap_or(0),
        }
    }

    /// Port of the local gRPC listener, used by the demo sender.
    pub fn grpc_port(&self) -> u16 {
        self.grpc_addr
            .rsplit(':')
            .next()
            .and_then(|p| p.parse().ok())
            .unwrap_or(50051)
    }
}
