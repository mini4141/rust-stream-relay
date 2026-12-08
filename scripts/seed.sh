#!/usr/bin/env bash
# Demo data: a first batch of 1,000 messages so the counters are never empty.
set -euo pipefail
curl -fsS -X POST "${RELAY_A_HTTP:-http://localhost:8080}/api/send?n=1000"; echo
