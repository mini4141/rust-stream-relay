# PROGRESS

Operation 4 started 2026-12-08. Cloud window: 2026-12-08T14:57:48Z to 2026-12-08T15:34Z (about 36 min), destroyed and verified

## Disk baseline (2026-12-08, before any work)
- Free space on C: 48.51 GB
- `docker system df`: Images 3 (2.842 GB), Containers 3, Local Volumes 10 (371.6 MB), Build cache 0
- Containers: roblox-trend-analytics-postgres-1, casebook-embeddings, casebook-vector-db (not ours)
- Networks: bridge, casebook_default, host, kind, none, roblox-trend-analytics_default
- Volumes: 10 existing (casebook_*, roblox-trend-analytics_*, anonymous)
- kind clusters: none
- docker_data.vhdx before: see OPS-LOG
- Host toolchain: node 24, terraform 1.17, az, gh. Rust, protoc, cmake missing: builds run in containers (nothing installed on host).
- Compose project name / label: `rsr`

## Checklist

### Coverage matrix (SPECS section 2)
- [x] Rust with Tokio async: `relay/`, proof `tests/cargo-test.txt`
- [x] gRPC services: `proto/`, `relay/src/grpc.rs`, `logs/grpc-call.txt`
- [x] QUIC and SOCKS5: `relay/src/quic.rs`, `socks5.rs`, `logs/quic-link.txt`, `logs/socks5.txt`
- [x] Kafka and RabbitMQ: `relay/src/sinks.rs`, `consumer/`, `logs/consume-counts.txt`
- [x] Dedupe and at-least-once: `relay/src/dedupe.rs`, `logs/dedupe.txt`
- [x] Metrics and tracing: `relay/src/telemetry.rs`, `screenshots/02-metrics.png`
- [x] Criterion benchmark: `benches/forward.rs`, `tests/criterion.txt`
- [x] React view: `web/`, `screenshots/01-counters.png`
- [x] Azure with Terraform: `infra/`, `phase2-cloud/resources.txt`

### Phase 0 and 1
- [x] README, PROGRESS, docs/DECISIONS.md, .gitignore, .gitattributes, .env.example, CI workflow
- [x] F1 gRPC ingest, F2 QUIC forwarding with dedupe, F3 sinks, F4 SOCKS5, F5 counters view
- [x] `scripts/test-all.sh` green (5 layers), CI green on main, proof index complete
- [x] tests/, logs/, screenshots/ per SPECS section 9

### Phase 2
- [x] `screenshots/01-cloud-counters.png` and the other cloud screenshots
- [x] logs/ smoke output, resources.txt

### Phase 3
- [x] `destroy.sh` and `verify-destroyed.sh` (exit 0), output in `proof/phase3-destroy/`

### Phase 4
- [x] README, `docs/PORTFOLIO.md`, `proof/README.md`, `docs/AI_USAGE.md`

### Deviations
- Rust 1.100 (newer than 1.8x); SQLite on the container filesystem; both relays in one Container App (no UDP ingress); relay B receives over QUIC and publishes to RabbitMQ, relay A publishes to Kafka. See docs/DECISIONS.md.
