# SPECS.md: Rust Stream Relay

## 1. Summary

Operators run two relay nodes. Clients send events by gRPC; the relay forwards them across a QUIC link to the peer, publishes copies to Kafka and RabbitMQ, and records stats. A consumer reads the queues and a React page shows live counters per node.

**Demo story:**
1. Start two relays, Kafka, RabbitMQ and the consumer.
2. Send 1,000 messages into relay A.
3. See 1,000 on relay B, in Kafka and in RabbitMQ.
4. Open the React view with counters and throughput.
5. Run the criterion benchmark and the same flow on Azure.

## 2. Requirement coverage matrix

Each row is a requirement found in the mapped jobs, in generic words (no company names). `Covered by` points to code or config. `Proof` points to a file in `proof/`.

| Requirement | Covered by | Proof |
|---|---|---|
| Rust with Tokio async | `relay/` | `tests/cargo-test.txt` |
| gRPC services | `proto/`, `relay/grpc` | `logs/grpc-call.txt` |
| QUIC and SOCKS5 networking | `relay/quic`, `relay/socks5` | `logs/quic-link.txt` |
| Kafka and RabbitMQ | `relay/sinks` | `logs/consume-counts.txt` |
| Distributed systems semantics (at-least-once, dedupe) | `relay/dedupe` | `logs/dedupe.txt` |
| Metrics and tracing | `relay/telemetry` | `screenshots/02-metrics.png` |
| Performance benchmarks | `benches/` | `tests/criterion.txt` |
| Frontend integration | `web/` | `screenshots/01-counters.png` |
| Azure deployment with IaC | `infra/` | `phase2-cloud/resources.txt` |

Mapped jobs (internal, kept out of the repo): 8, 12, 13. Headline items: Rust + Tokio, gRPC, Kafka and RabbitMQ, QUIC/SOCKS5, Azure.

## 3. Architecture

```mermaid
flowchart LR
  C[Client] -->|gRPC| RA[Relay A]
  RA -->|QUIC| RB[Relay B]
  RA --> K[[Kafka]]
  RB --> Q[[RabbitMQ]]
  K --> CO[Consumer]
  Q --> CO
  RA --> DB[(Stats DB)]
  W[React view] --> RA
```

## 4. Repository layout

```
relay/                 Rust crate (grpc, quic, socks5, sinks)
consumer/              Rust consumer
proto/  benches/  web/
infra/                 Terraform
scripts/  docs/  tests/  proof/
```

## 5. Features (end-to-end)

### F1: gRPC ingest
- `Send(Message)` and `Stream(Message)` on the relay.
- **Accept:** A message returns an ack with an id.

### F2: QUIC forwarding
- Relay A forwards to relay B with dedupe by id.
- **Accept:** B receives each id once.

### F3: Sinks
- Publish to Kafka and RabbitMQ.
- **Accept:** Both queues hold the same count.

### F4: SOCKS5 mode
- No-auth CONNECT through the relay to a test server.
- **Accept:** A curl via the proxy gets a response.

### F5: Counters view
- React page with per-node counters and throughput.
- **Accept:** Screenshot shows matching counts.

## 6. Data model

- `stats(node, received, forwarded, deduped, updated_at)`

## 7. Interfaces

- **gRPC:** `Relay.Send`, `Relay.Stream`, `Relay.Stats`.
- **HTTP:** `/metrics`, `/healthz`.
- **Queues:** Kafka topic `relay.events`, RabbitMQ queue `relay.events`.

## 8. Test plan

| Layer | Test |
|---|---|
| unit | dedupe and framing |
| integration | two relays, 1,000 messages, equal counts |
| benchmark | criterion throughput for the forward path |
| smoke (cloud) | the same send flow on Container Apps |

## 9. Phase 1: Local

Docker Compose runs two relays, Redpanda, RabbitMQ, the consumer and the web app.

- [ ] `tests/`: test reports for every layer in §8
- [ ] `logs/`: output of the headline check and each requirement log named in §2
- [ ] `screenshots/01-...png` onward: one per screenshot named in §2, named NN-what-it-shows

## 10. Phase 2: Cloud (Azure)

| Local | Azure |
|---|---|
| Redpanda | Event Hubs (Kafka API) |
| RabbitMQ container | Container Apps (same image) or Service Bus |
| relay containers | Container Apps |
| SQLite file | Postgres flexible server or Azure Files |
| local registry | ACR |

`scripts/deploy.sh`:
1. `terraform apply` in `infra/`
2. push images to ACR
3. deploy two relay apps and the consumer
4. send 1,000 messages and compare counts

- [ ] `screenshots/01-cloud-....png` for the headline behaviour on the cloud
- [ ] `logs/` smoke output, `resources.txt`

## 11. Phase 3: Destroy

Run `scripts/destroy.sh` (nothing blocks `terraform destroy`; delete the resource group as a fallback, then `terraform destroy`). `verify-destroyed.sh` checks for no the resource group, Event Hubs namespaces, Container Apps environments and registries.

## 12. Out of scope

Real blockchain nodes, TLS PKI management, large-scale load tests, auth.
