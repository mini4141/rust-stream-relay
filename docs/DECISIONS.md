# Decisions

One line each: date, decision, reason.

- 2026-12-08 Rust stable (1.100.1, newer than the "1.8x" in the specs) installed on the host with `winget` (Rustlang.Rustup); protoc with `winget` (Google.Protobuf). Reason: the user said to install them. Both stay installed (toolchains are kept).
- 2026-12-08 Builds, tests and benchmarks run in the `rsr-builder` container (rust:1.100 plus cmake and protoc). Reason: rdkafka needs cmake and a C++ toolchain, the host has no MSVC build tools, and Linux matches CI and the images.
- 2026-12-08 The React view is served by relay A (`STATIC_DIR`), not by a separate web container. Reason: one origin for the page, the SSE stream and the demo-send endpoint, one container less.
- 2026-12-08 The demo sender is `POST /api/send` on the relay admin port, which calls the node's own gRPC `Send` 32 at a time. Reason: the same path locally and in Azure, where ingress carries HTTP only.
- 2026-12-08 Relay A publishes to Kafka, relay B publishes to RabbitMQ (as in the architecture diagram). The consumer reads both and the headline compares the counts.
- 2026-12-08 Relay stats in SQLite (sqlx) on the container filesystem, in Azure too. Reason: the stats are re-derivable demo counters, so Postgres or Azure Files would add cost and time for no proof value. (The specs allow either row; this is the cheaper equivalent.)
- 2026-12-08 Azure: relay A and relay B are two containers of one Container App. Reason: Container Apps ingress has no UDP, so QUIC between two separate apps is not possible; in one replica they share localhost.
- 2026-12-08 Azure RabbitMQ runs as a Container App (same image as local) with internal TCP ingress, not Service Bus. Reason: keeps the AMQP client code (lapin) identical.
- 2026-12-08 Event Hubs Standard (Kafka API needs Standard), 2 partitions, retention 1 day, SASL_SSL PLAIN with the namespace-level listen+send rule. The topic is the event hub `relay.events`.
- 2026-12-08 QUIC uses a throwaway self-signed certificate that the client accepts without checking. Reason: PKI is out of scope; the link is still encrypted.
- 2026-12-08 Log Analytics retention 30 days (service minimum); the workspace is destroyed with the group and purged on destroy.
- 2026-12-08 Cloud screenshots are rendered from the public relay page (counters) and CLI output; there is no console login.
- 2026-12-08 The Terraform destroy of the Container Apps environment is slow (about 20 minutes), so the resource group was deleted in parallel; `destroy.sh` now also purges the soft-deleted Log Analytics workspace (recreate group, recover, force delete), which `verify-destroyed.sh` checks.
- 2026-12-08 The startup log no longer prints the config (it held broker credentials); `Config` has no `Debug` impl so it cannot be logged by accident.
- 2026-12-08 The view's "counts match" badge compares deltas since the page was opened, so a restart of one component does not skew it.
