use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use relay::dedupe::Dedupe;
use relay::framing;
use relay::node::Node;
use relay::pb::Message;
use relay::quic::{self, Forwarder};
use relay::sinks::Sinks;
use std::sync::Arc;
use tokio::runtime::Runtime;

fn msg(i: u64) -> Message {
    Message {
        id: format!("bench-{i}"),
        payload: vec![7u8; 256],
        sent_at_ms: 0,
    }
}

fn framing_and_dedupe(c: &mut Criterion) {
    let mut g = c.benchmark_group("hot_path");
    g.throughput(Throughput::Elements(1));
    let m = msg(1);
    g.bench_function("frame_encode", |b| b.iter(|| framing::encode(&m)));
    let d = Dedupe::new(1_000_000);
    let mut i = 0u64;
    g.bench_function("dedupe_first_seen", |b| {
        b.iter(|| {
            i += 1;
            d.first_seen(&format!("id-{i}"))
        })
    });
    g.finish();
}

/// Relay A -> QUIC -> relay B on loopback, no sinks: the forward path on its own.
fn quic_forward(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let (fwd, _server) = rt.block_on(async {
        let node_b = Arc::new(Node::new("bench-b", Sinks::none(), None));
        let ep = quic::server_endpoint("127.0.0.1:0".parse().unwrap()).unwrap();
        let addr = ep.local_addr().unwrap();
        let server = tokio::spawn(quic::serve(ep, node_b));
        (Forwarder::new(addr.to_string(), 0).unwrap(), server)
    });
    let mut g = c.benchmark_group("forward_path");
    g.throughput(Throughput::Elements(1));
    g.sample_size(30);
    let mut i = 0u64;
    g.bench_function("quic_forward_roundtrip", |b| {
        b.to_async(&rt).iter(|| {
            i += 1;
            let m = msg(i);
            let f = &fwd;
            async move { f.forward(&m).await.unwrap() }
        })
    });
    g.finish();
}

criterion_group!(benches, framing_and_dedupe, quic_forward);
criterion_main!(benches);
