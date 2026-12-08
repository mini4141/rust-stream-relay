#!/usr/bin/env bash
# Start the whole stack locally: Redpanda, RabbitMQ, relay A, relay B, consumer (the React view is served by relay A).
set -euo pipefail
source "$(dirname "$0")/lib.sh"
cd "$ROOT"
load_env
dc up -d --build
"$ROOT/scripts/wait-ready.sh"
echo "Up: view http://localhost:8080  relay B http://localhost:8081  consumer http://localhost:8090  socks5 localhost:1080"
