# Rust Stream Relay

A Rust relay that carries events between two regions: it accepts them over gRPC, forwards them over QUIC to a peer relay, and publishes copies to Kafka and RabbitMQ. It runs locally with Docker Compose and on Azure with Terraform.

## The problem

Services in different regions need a fast way to pass events and traffic to each other, and the receiving side must see every event once even when a delivery is retried. The relay does the transport (gRPC in, QUIC between nodes, a small SOCKS5 mode for plain TCP) and the delivery rules (at-least-once, deduplicated by message id), and hands the events to the messaging systems the rest of the platform already uses.

The one provable behaviour: **1,000 messages sent into relay A arrive in relay B, in Kafka and in RabbitMQ, and every count matches**, locally and on Azure.

## Architecture

```mermaid
flowchart LR
  C[Client] -->|gRPC| RA[Relay A]
  RA -->|QUIC| RB[Relay B]
  RA --> K[[Kafka / Event Hubs]]
  RB --> Q[[RabbitMQ]]
  K --> CO[Consumer]
  Q --> CO
  RA --> DB[(SQLite stats)]
  W[React view] -->|SSE| RA
```

- A message enters relay A through `Relay.Send` (or the `Stream` call).
- A drops repeats by id, publishes to Kafka, then forwards over QUIC and waits for the peer's ack. A failed attempt is retried on a fresh connection.
- B drops repeats by id (relay A also redelivers every tenth message on purpose, to show it), then publishes to RabbitMQ.
- The consumer reads both topics and counts unique ids. The React page reads the counters from relay A over server-sent events.
- Stats go to a SQLite table through sqlx; metrics are exposed in Prometheus format; logs are JSON.

## Stack to requirement

| Requirement | Where it shows |
|---|---|
| Rust with Tokio async | the whole `relay/` crate, spawned tasks per connection and stream |
| gRPC services | tonic `Relay.Send`, `Stream`, `Stats` ([grpc-call](../proof/phase1-local/logs/grpc-call.txt)) |
| QUIC and SOCKS5 networking | quinn link between the relays ([quic-link](../proof/phase1-local/logs/quic-link.txt)), no-auth SOCKS5 CONNECT ([socks5](../proof/phase1-local/logs/socks5.txt)) |
| Kafka and RabbitMQ | rdkafka and lapin sinks and consumers ([consume-counts](../proof/phase1-local/logs/consume-counts.txt)) |
| Distributed-systems semantics | at-least-once with retries, dedupe by id on both nodes ([dedupe](../proof/phase1-local/logs/dedupe.txt)) |
| Metrics and tracing | Prometheus endpoint and JSON tracing ([metrics](../proof/phase1-local/screenshots/02-metrics.png)) |
| Performance benchmarks | criterion: frame encode about 56 ns, dedupe check about 0.6 us, QUIC forward round trip about 0.25 ms on loopback ([criterion](../proof/phase1-local/tests/criterion.txt)) |
| Frontend integration | React 18, TypeScript, Vite, SSE counters ([view](../proof/phase1-local/screenshots/01-counters.png)) |
| Azure deployment with IaC | Terraform azurerm: Container Apps, Event Hubs (Kafka API), ACR, Log Analytics ([resources](../proof/phase2-cloud/resources.txt)) |
| CI | GitHub Actions with fmt, clippy `-D warnings`, tests, Terraform validate and a Compose run ([ci](../proof/phase1-local/screenshots/04-ci-pipeline.png)) |

## Screenshots

![Counters, local](../proof/phase1-local/screenshots/01-counters.png)

![Counters, Azure](../proof/phase2-cloud/screenshots/01-cloud-counters.png)

![Metrics](../proof/phase1-local/screenshots/02-metrics.png)

![Azure resources](../proof/phase2-cloud/screenshots/03-cloud-resources.png)

## What was hard

- **UDP in a cloud that only fronts HTTP.** Container Apps ingress carries no UDP, so two separate relay apps cannot talk QUIC. Both relays run as two containers of one app and share the replica's localhost; the code is unchanged, only the addresses differ.
- **Event Hubs as Kafka.** The same rdkafka producer and consumer work against Event Hubs by switching to SASL_SSL PLAIN with the connection string as the password. The topic is the event hub, created by Terraform.
- **A cancelled request left work half done.** The demo sender first ran inside the HTTP handler; when a browser disconnected, the handler was dropped between "counted" and "forwarded" and the counters drifted. The sender now runs in its own task, and a failed publish forgets the id so a retry is not mistaken for a duplicate.
- **Not logging secrets.** The first startup log printed the whole config, including broker credentials. It now logs only non-secret fields, and the proof folder was recaptured and checked.
- **Native dependencies.** rdkafka needs cmake and a C++ toolchain, so builds, tests and benchmarks run in a Linux container that matches CI and the images.

## Cost

One Azure window of about 40 minutes: Event Hubs Standard (1 throughput unit), a Basic registry, three small Container Apps (0.25 to 0.5 vCPU) and a Log Analytics workspace. Estimated under USD 1. Everything was destroyed right after the proof was captured; `verify-destroyed.txt` shows nothing left.

## Reproduce

```bash
scripts/dev-up.sh          # Redpanda, RabbitMQ, relay A and B, consumer; view on http://localhost:8080
scripts/smoke.sh http://localhost:8080 http://localhost:8090
scripts/test-all.sh        # unit, clippy and fmt, integration, criterion, Playwright
scripts/deploy.sh          # Azure: terraform, push to ACR, deploy, smoke test
scripts/capture-proof.sh phase2
scripts/destroy.sh && scripts/verify-destroyed.sh
```
