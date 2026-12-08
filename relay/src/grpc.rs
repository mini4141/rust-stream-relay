use crate::node::{Node, Source};
use crate::pb::relay_server::Relay;
use crate::pb::{Ack, Message, StatsReply, StatsRequest};
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::{Stream, StreamExt};
use tonic::{Request, Response, Status, Streaming};

pub struct RelaySvc {
    pub node: Arc<Node>,
}

type AckStream = Pin<Box<dyn Stream<Item = Result<Ack, Status>> + Send>>;

#[tonic::async_trait]
impl Relay for RelaySvc {
    async fn send(&self, req: Request<Message>) -> Result<Response<Ack>, Status> {
        let msg = req.into_inner();
        let id = msg.id.clone();
        let duplicate = self
            .node
            .ingest(msg, Source::Grpc)
            .await
            .map_err(|e| Status::unavailable(e.to_string()))?;
        Ok(Response::new(Ack { id, duplicate }))
    }

    type StreamStream = AckStream;

    async fn stream(
        &self,
        req: Request<Streaming<Message>>,
    ) -> Result<Response<Self::StreamStream>, Status> {
        let mut input = req.into_inner();
        let node = self.node.clone();
        let (tx, rx) = mpsc::channel(64);
        tokio::spawn(async move {
            while let Some(Ok(msg)) = input.next().await {
                let id = msg.id.clone();
                let ack = node
                    .ingest(msg, Source::Grpc)
                    .await
                    .map(|duplicate| Ack { id, duplicate })
                    .map_err(|e| Status::unavailable(e.to_string()));
                if tx.send(ack).await.is_err() {
                    break;
                }
            }
        });
        Ok(Response::new(Box::pin(ReceiverStream::new(rx))))
    }

    async fn stats(&self, _: Request<StatsRequest>) -> Result<Response<StatsReply>, Status> {
        Ok(Response::new(self.node.snapshot()))
    }
}
