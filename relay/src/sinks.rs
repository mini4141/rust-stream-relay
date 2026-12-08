use crate::config::Config;
use crate::pb::Message;
use anyhow::{Context, Result};
use lapin::options::{BasicPublishOptions, ConfirmSelectOptions, QueueDeclareOptions};
use lapin::types::FieldTable;
use lapin::{BasicProperties, Channel, Connection, ConnectionProperties};
use prost::Message as _;
use rdkafka::config::ClientConfig;
use rdkafka::producer::{FutureProducer, FutureRecord};
use std::time::Duration;

/// Kafka client settings shared by the relay and the consumer.
/// With a password the client talks SASL_SSL PLAIN, which is how Azure Event Hubs exposes its Kafka API.
pub fn kafka_client_config(brokers: &str, sasl_password: Option<&str>) -> ClientConfig {
    let mut c = ClientConfig::new();
    c.set("bootstrap.servers", brokers);
    if let Some(pw) = sasl_password {
        c.set("security.protocol", "SASL_SSL")
            .set("sasl.mechanism", "PLAIN")
            .set("sasl.username", "$ConnectionString")
            .set("sasl.password", pw)
            .set("ssl.ca.location", "probe");
    }
    c
}

/// Retry a connection step while the dependency starts up.
pub async fn retry<T, F, Fut>(what: &str, mut f: F) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    let mut last = None;
    for attempt in 1..=30 {
        match f().await {
            Ok(v) => return Ok(v),
            Err(e) => {
                tracing::warn!(attempt, error = %e, "{what} not ready");
                last = Some(e);
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    }
    Err(last.expect("at least one attempt")).context(format!("{what} never became ready"))
}

pub struct KafkaSink {
    producer: FutureProducer,
    topic: String,
}

pub struct RabbitSink {
    channel: Channel,
    queue: String,
    _conn: Connection,
}

#[derive(Default)]
pub struct Sinks {
    kafka: Option<KafkaSink>,
    rabbit: Option<RabbitSink>,
}

pub async fn rabbit_connect(url: &str) -> Result<Connection> {
    let props = ConnectionProperties::default()
        .with_executor(tokio_executor_trait::Tokio::current())
        .with_reactor(tokio_reactor_trait::Tokio);
    Ok(Connection::connect(url, props).await?)
}

impl Sinks {
    pub fn none() -> Self {
        Self::default()
    }

    pub async fn from_config(cfg: &Config) -> Result<Self> {
        let mut sinks = Self::none();
        if let Some(brokers) = &cfg.kafka_brokers {
            let mut c = kafka_client_config(brokers, cfg.kafka_sasl_password.as_deref());
            c.set("message.timeout.ms", "15000").set("linger.ms", "5");
            let producer: FutureProducer = c.create().context("kafka producer")?;
            sinks.kafka = Some(KafkaSink {
                producer,
                topic: cfg.kafka_topic.clone(),
            });
            tracing::info!(brokers, topic = %cfg.kafka_topic, "kafka sink ready");
        }
        if let Some(url) = &cfg.rabbit_url {
            let url = url.clone();
            let conn = retry("rabbitmq", || rabbit_connect(&url)).await?;
            let channel = conn.create_channel().await?;
            channel
                .queue_declare(
                    &cfg.rabbit_queue,
                    QueueDeclareOptions {
                        durable: true,
                        ..Default::default()
                    },
                    FieldTable::default(),
                )
                .await?;
            channel
                .confirm_select(ConfirmSelectOptions::default())
                .await?;
            sinks.rabbit = Some(RabbitSink {
                channel,
                queue: cfg.rabbit_queue.clone(),
                _conn: conn,
            });
            tracing::info!(queue = %cfg.rabbit_queue, "rabbitmq sink ready");
        }
        Ok(sinks)
    }

    /// Publish one message to every configured sink. The payload is the protobuf message.
    pub async fn publish(&self, msg: &Message) -> Result<()> {
        let bytes = msg.encode_to_vec();
        if let Some(k) = &self.kafka {
            let rec = FutureRecord::to(&k.topic).key(&msg.id).payload(&bytes);
            k.producer
                .send(rec, Duration::from_secs(15))
                .await
                .map_err(|(e, _)| anyhow::anyhow!("kafka: {e}"))?;
        }
        if let Some(r) = &self.rabbit {
            let confirm = r
                .channel
                .basic_publish(
                    "",
                    &r.queue,
                    BasicPublishOptions::default(),
                    &bytes,
                    BasicProperties::default().with_delivery_mode(2),
                )
                .await?;
            confirm.await?;
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.kafka.is_none() && self.rabbit.is_none()
    }
}
