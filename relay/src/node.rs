use crate::dedupe::Dedupe;
use crate::pb::{Message, StatsReply};
use crate::quic::Forwarder;
use crate::sinks::Sinks;
use crate::telemetry::Metrics;
use anyhow::Result;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Grpc,
    Quic,
}

/// The pipeline every message goes through: dedupe, count, publish to the sinks,
/// and (for messages that came in over gRPC) forward to the peer over QUIC.
pub struct Node {
    pub name: String,
    pub metrics: Metrics,
    dedupe: Dedupe,
    sinks: Sinks,
    forwarder: Option<Forwarder>,
}

impl Node {
    pub fn new(name: &str, sinks: Sinks, forwarder: Option<Forwarder>) -> Self {
        Self {
            name: name.to_string(),
            metrics: Metrics::new(name),
            dedupe: Dedupe::new(200_000),
            sinks,
            forwarder,
        }
    }

    /// Returns true when the message was a duplicate and was dropped.
    pub async fn ingest(&self, msg: Message, source: Source) -> Result<bool> {
        if !self.dedupe.first_seen(&msg.id) {
            self.metrics.deduped.inc();
            return Ok(true);
        }
        let result = self.process(&msg, source).await;
        if result.is_err() {
            // Let the client's retry through: at-least-once delivery.
            self.dedupe.forget(&msg.id);
        }
        result.map(|_| false)
    }

    async fn process(&self, msg: &Message, source: Source) -> Result<()> {
        self.metrics.received.inc();
        if !self.sinks.is_empty() {
            match self.sinks.publish(msg).await {
                Ok(()) => self.metrics.published.inc(),
                Err(e) => {
                    self.metrics.publish_errors.inc();
                    return Err(e);
                }
            }
        }
        if source == Source::Grpc {
            if let Some(f) = &self.forwarder {
                let took = f.forward(msg).await?;
                self.metrics.forward_seconds.observe(took.as_secs_f64());
                self.metrics.forwarded.inc();
            }
        }
        tracing::debug!(id = %msg.id, ?source, "message handled");
        Ok(())
    }

    pub fn snapshot(&self) -> StatsReply {
        StatsReply {
            node: self.name.clone(),
            received: self.metrics.received.get(),
            forwarded: self.metrics.forwarded.get(),
            deduped: self.metrics.deduped.get(),
            published: self.metrics.published.get(),
        }
    }
}
