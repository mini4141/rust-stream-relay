//! Rust Stream Relay: gRPC ingest, QUIC forwarding, SOCKS5, Kafka and RabbitMQ sinks.
pub mod config;
pub mod dedupe;
pub mod framing;
pub mod grpc;
pub mod http;
pub mod node;
pub mod quic;
pub mod sinks;
pub mod socks5;
pub mod store;
pub mod telemetry;

#[allow(clippy::result_large_err)] // generated tonic code
pub mod pb {
    tonic::include_proto!("relay.v1");
}
