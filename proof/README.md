# Proof index

Everything here was produced by scripts (`scripts/test-all.sh`, `scripts/capture-proof.sh`, `scripts/deploy.sh`, `scripts/destroy.sh`). Subscription ids, keys and connection strings are redacted.

## Phase 1: local (Docker Compose)

| File | What it proves |
|---|---|
| `phase1-local/screenshots/01-counters.png` | React view after sending 1,000 messages: relay A, relay B, Kafka and RabbitMQ counts match |
| `phase1-local/screenshots/02-metrics.png` | Prometheus `/metrics` of relay A (received, forwarded, deduped, published, forward latency histogram) |
| `phase1-local/screenshots/03-grpc-and-socks5.png` | gRPC `Send`, the duplicate ack and `Relay.Stats` on both relays (grpcurl) |
| `phase1-local/screenshots/04-ci-pipeline.png` | GitHub Actions run on `main`: fmt, clippy `-D warnings`, tests, Terraform validate, stack, Playwright |
| `phase1-local/logs/headline.txt` | 1,000 messages into relay A: counts in A, B, Kafka and RabbitMQ |
| `phase1-local/logs/consume-counts.txt` | Same, plus the Redpanda topic high watermark and the RabbitMQ queue |
| `phase1-local/logs/grpc-call.txt` | `Relay.Send`, duplicate ack, `Relay.Stats` |
| `phase1-local/logs/quic-link.txt` | relay B accepts the QUIC peer; forward round-trip histogram on A |
| `phase1-local/logs/dedupe.txt` | at-least-once delivery: A redelivers every 10th message, B drops the repeats by id |
| `phase1-local/logs/socks5.txt` | `curl --socks5-hostname` through relay A to relay B, plus the SOCKS5 log line and metric |
| `phase1-local/logs/json-logs.txt`, `metrics.txt` | structured JSON logs and the full Prometheus output |
| `phase1-local/tests/cargo-test.txt` | unit tests: dedupe, framing, SOCKS5 CONNECT, stats table |
| `phase1-local/tests/clippy-fmt.txt` | `cargo clippy -- -D warnings` and `cargo fmt --check` clean |
| `phase1-local/tests/integration.txt` | integration test: 1,000 messages into A, counts in B, Kafka, RabbitMQ |
| `phase1-local/tests/criterion.txt` | criterion benchmark of the forward path |
| `phase1-local/tests/playwright.log`, `playwright-junit.xml` | browser test of the counters view |

## Phase 2: Azure

| File | What it proves |
|---|---|
| `phase2-cloud/screenshots/01-cloud-counters.png` | the same view against the Container Apps deployment, counts match |
| `phase2-cloud/screenshots/02-cloud-metrics.png` | `/metrics` of relay A on Azure |
| `phase2-cloud/screenshots/03-cloud-resources.png` | resources in `rg-rust-stream-relay` |
| `phase2-cloud/resources.txt` | resource list, Event Hub entity, Container Apps, cloud window |
| `phase2-cloud/logs/headline.txt`, `tests/smoke.txt` | smoke test: 1,000 messages into relay A on Azure, all counts match |
| `phase2-cloud/logs/container-logs.txt` | relay container logs from Log Analytics (QUIC peer connected, Kafka and RabbitMQ sinks ready) |
| `phase2-cloud/logs/metrics.txt` | Prometheus output from the cloud relay |
| `phase2-cloud/tests/playwright.log`, `playwright-junit.xml` | the browser test run against Azure |

## Phase 3: destroy

| File | What it proves |
|---|---|
| `phase3-destroy/destroy.txt` | Terraform destroy and the soft-deleted workspace purge |
| `phase3-destroy/verify-destroyed.txt` | resource group gone, no Event Hubs, Container Apps, registries or workspaces left |
