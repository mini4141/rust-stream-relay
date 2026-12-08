# AI usage

Claude Code wrote most of the code, scripts and Terraform in this repository, working from `SPECS.md` and `CLAUDE.md`.

How the output was checked:
- Everything compiles under `cargo clippy -- -D warnings` and `cargo fmt --check`, in CI and locally.
- Unit tests cover dedupe, framing, the SOCKS5 handshake and the stats table.
- One integration test sends 1,000 messages into relay A and asserts the counts in relay B, Kafka and RabbitMQ.
- The proof folder holds the real output of those runs, captured by scripts, not typed by hand.
- Choices that were not obvious (single Container App for both relays, SQLite, self-signed QUIC certificate) are written down in `docs/DECISIONS.md`.
