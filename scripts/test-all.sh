#!/usr/bin/env bash
# Run every local test layer. Reports go to $TEST_OUT (default proof/phase1-local/tests). Exits non-zero on the first failure.
#   1 cargo unit tests   2 clippy and fmt   3 integration (two relays, 1,000 messages)   4 criterion benchmark   5 Playwright
set -euo pipefail
source "$(dirname "$0")/lib.sh"
cd "$ROOT"
load_env
OUT="${TEST_OUT:-proof/phase1-local/tests}"
mkdir -p "$OUT"
docker image inspect rsr-builder >/dev/null 2>&1 || docker build -q --label project=rsr -t rsr-builder -f docker/Dockerfile.builder docker

echo "== layer 1: cargo unit tests (dedupe, framing, SOCKS5 CONNECT, stats table)"
cargo_c cargo test --workspace --lib --bins 2>&1 | tee "$OUT/cargo-test.txt" | tail -14

echo "== layer 2: clippy -D warnings and fmt --check"
{ cargo_c cargo clippy --workspace --all-targets -- -D warnings && cargo_c cargo fmt --check && echo "clippy and fmt clean"; } 2>&1 | tee "$OUT/clippy-fmt.txt" | tail -3

echo "== stack"
"$ROOT/scripts/dev-up.sh"

echo "== layer 3: integration test (1,000 messages into relay A, counts in B, Kafka and RabbitMQ)"
CARGO_NETWORK=rsr_default RELAY_A_GRPC=http://relay-a:50051 RELAY_B_GRPC=http://relay-b:50051 CONSUMER_URL=http://consumer:8090 \
  cargo_c cargo test -p relay --test headline -- --ignored --nocapture 2>&1 | tee "$OUT/integration.txt" | tail -8

echo "== layer 4: criterion benchmark (forward path)"
cargo_c cargo bench -p relay --bench forward -- --noplot 2>&1 | tee "$OUT/criterion.txt" | tail -25

echo "== layer 5: Playwright (React view)"
(cd tests/e2e && npm ci --no-audit --no-fund >/dev/null && PW_CHANNEL="${PW_CHANNEL-chrome}" JUNIT_OUT="$(winpath "$ROOT")/$OUT/playwright-junit.xml" npx playwright test 2>&1 | tee "$ROOT/$OUT/playwright.log" | tail -6)
echo "ALL LAYERS GREEN"
