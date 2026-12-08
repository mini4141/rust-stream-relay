//! Integration test against the running stack (scripts/dev-up.sh): two relays, Redpanda, RabbitMQ, consumer.
//! Run with `cargo test -p relay --test headline -- --ignored` (scripts/test-all.sh does).
use relay::pb::relay_client::RelayClient;
use relay::pb::{Message, StatsRequest};
use std::time::Duration;

fn var(k: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| panic!("{k} must point at the running stack"))
}

#[tokio::test]
#[ignore = "needs the compose stack"]
async fn thousand_messages_into_a_arrive_in_b_kafka_and_rabbitmq() {
    let mut a = RelayClient::connect(var("RELAY_A_GRPC")).await.unwrap();
    let mut b = RelayClient::connect(var("RELAY_B_GRPC")).await.unwrap();
    let consumer = var("CONSUMER_URL");
    let http = reqwest::Client::new();

    let b0 = b.stats(StatsRequest {}).await.unwrap().into_inner();
    let a0 = a.stats(StatsRequest {}).await.unwrap().into_inner();
    let c0: serde_json::Value = http
        .get(format!("{consumer}/counts"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let (k0, r0) = (
        c0["kafka"]["unique"].as_u64().unwrap(),
        c0["rabbitmq"]["unique"].as_u64().unwrap(),
    );

    let run = uuid::Uuid::new_v4().to_string();
    let mut set = tokio::task::JoinSet::new();
    for chunk in 0..10 {
        let mut a = a.clone();
        let run = run.clone();
        set.spawn(async move {
            for i in 0..100 {
                let id = format!("{run}-{}", chunk * 100 + i);
                let ack = a
                    .send(Message {
                        id: id.clone(),
                        payload: b"it".to_vec(),
                        sent_at_ms: 0,
                    })
                    .await
                    .unwrap();
                assert_eq!(ack.into_inner().id, id);
            }
        });
    }
    while let Some(r) = set.join_next().await {
        r.unwrap();
    }

    let mut counts = serde_json::Value::Null;
    for _ in 0..60 {
        counts = http
            .get(format!("{consumer}/counts"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        if counts["kafka"]["unique"].as_u64().unwrap() - k0 == 1000
            && counts["rabbitmq"]["unique"].as_u64().unwrap() - r0 == 1000
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let a1 = a.stats(StatsRequest {}).await.unwrap().into_inner();
    let b1 = b.stats(StatsRequest {}).await.unwrap().into_inner();
    assert_eq!(a1.received - a0.received, 1000, "relay A received");
    assert_eq!(
        a1.forwarded - a0.forwarded,
        1000,
        "relay A forwarded over QUIC"
    );
    assert_eq!(
        b1.received - b0.received,
        1000,
        "relay B received each id once"
    );
    assert_eq!(
        counts["kafka"]["unique"].as_u64().unwrap() - k0,
        1000,
        "kafka copies"
    );
    assert_eq!(
        counts["rabbitmq"]["unique"].as_u64().unwrap() - r0,
        1000,
        "rabbitmq copies"
    );
}
