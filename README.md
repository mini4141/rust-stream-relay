# Rust Stream Relay

![ci](https://github.com/mini4141/rust-stream-relay/actions/workflows/ci.yml/badge.svg)

A Rust (Tokio) relay that accepts events over gRPC, forwards them over QUIC to a peer relay, publishes copies to Kafka and RabbitMQ, and records stats. A minimal SOCKS5 server, a consumer and a React view with live counters complete it. The one provable behaviour: **1,000 messages sent into relay A arrive in relay B, in Kafka and in RabbitMQ, and every count matches.**

```mermaid
flowchart LR
  C[Client] -->|gRPC| RA[Relay A]
  RA -->|QUIC| RB[Relay B]
  RA --> K[[Kafka]]
  RB --> Q[[RabbitMQ]]
  K --> CO[Consumer]
  Q --> CO
  RA --> DB[(SQLite stats)]
  W[React view] --> RA
```

| Area | What is used |
|---|---|
| Language | Rust, Tokio |
| RPC and network | tonic gRPC, a no-auth SOCKS5 CONNECT server, QUIC with quinn |
| Messaging | Kafka (rdkafka, Redpanda locally, Event Hubs Kafka API on Azure), RabbitMQ (lapin) |
| Data | SQLite via sqlx |
| Frontend | React 18, TypeScript, Vite, live counters over SSE |
| Observability | tracing (JSON logs), Prometheus `/metrics` |
| Tests | cargo test, criterion, an integration test against the running containers, Playwright |
| Cloud and IaC | Docker, Azure Container Apps, Event Hubs, ACR, Terraform azurerm |
| CI | GitHub Actions with clippy and fmt |

## Quickstart

Needs Docker Desktop. Rust and protoc are only needed for `cargo` on the host; `scripts/` builds in containers.

```bash
scripts/dev-up.sh        # builds and starts Redpanda, RabbitMQ, relay A, relay B, consumer
scripts/seed.sh          # 1,000 demo messages
open http://localhost:8080   # counters; the button sends 1,000 more
scripts/smoke.sh http://localhost:8080 http://localhost:8090   # the headline check
scripts/test-all.sh      # every test layer
scripts/dev-down.sh
```

Ports: view and admin API 8080 (relay A), relay B 8081, gRPC 50051 and 50052, SOCKS5 1080, consumer 8090.

```bash
curl --socks5-hostname localhost:1080 http://relay-b:8080/healthz   # SOCKS5 CONNECT through relay A
```

## Azure

```bash
scripts/deploy.sh        # terraform, push images to ACR, deploy, smoke test (about 15 minutes)
scripts/capture-proof.sh phase2
scripts/destroy.sh && scripts/verify-destroyed.sh
```

Everything lives in the resource group `rg-rust-stream-relay` (southeastasia) and is destroyed right after the proof is captured.

## More

- Proof index: [proof/README.md](proof/README.md)
- Write-up: [docs/PORTFOLIO.md](docs/PORTFOLIO.md)
- Decisions: [docs/DECISIONS.md](docs/DECISIONS.md)
