#!/usr/bin/env bash
# Capture proof for a phase. Usage: capture-proof.sh phase1 | phase2
# phase1 needs the local stack up (scripts/dev-up.sh). phase2 needs the cloud stack (scripts/deploy.sh writes .local/cloud.env).
set -euo pipefail
source "$(dirname "$0")/lib.sh"
cd "$ROOT"
case "${1:?phase1|phase2}" in
  phase1) P=proof/phase1-local; PFX=""; A=http://localhost:8080; C=http://localhost:8090 ;;
  phase2) P=proof/phase2-cloud; PFX="cloud-"; . .local/cloud.env; A="$RELAY_URL"; C="$CONSUMER_URL" ;;
  *) echo "phase1|phase2"; exit 2 ;;
esac
mkdir -p "$P/logs" "$P/screenshots" "$P/tests" .local

echo "== headline: 1,000 messages into A, counts everywhere"
"$ROOT/scripts/smoke.sh" "$A" "$C" 2>&1 | tee "$P/logs/headline.txt"

if [ "$1" = phase1 ]; then
  cp "$P/logs/headline.txt" "$P/logs/consume-counts.txt"
  {
    echo; echo "# Kafka topic relay.events (Redpanda): partitions and high watermarks (rpk)"
    docker exec rsr-redpanda-1 rpk topic describe relay.events -p 2>&1
    echo; echo "# RabbitMQ queues (rabbitmqctl)"
    docker exec rsr-rabbitmq-1 rabbitmqctl list_queues name messages_ready messages_unacknowledged consumers 2>&1 | grep -v '^Timeout\|^Listing'
  } >> "$P/logs/consume-counts.txt"

  echo "== gRPC call (grpcurl, Send and Stats)"
  GU() { docker run --rm --label project=rsr --network rsr_default -v "$(winpath "$ROOT")/proto:/proto" fullstorydev/grpcurl:v1.9.1 -plaintext -import-path /proto -proto relay.proto "$@"; }
  {
    echo "# grpcurl -d '{\"id\":\"proof-grpc-1\",\"payload\":\"aGVsbG8=\"}' relay-a:50051 relay.v1.Relay/Send"
    GU -d '{"id":"proof-grpc-1","payload":"aGVsbG8=","sent_at_ms":1}' relay-a:50051 relay.v1.Relay/Send
    echo "# same id again: the ack says duplicate"
    GU -d '{"id":"proof-grpc-1","payload":"aGVsbG8="}' relay-a:50051 relay.v1.Relay/Send
    echo "# Relay.Stats on relay A and relay B"
    GU -d '{}' relay-a:50051 relay.v1.Relay/Stats
    GU -d '{}' relay-b:50051 relay.v1.Relay/Stats
  } > "$P/logs/grpc-call.txt" 2>&1

  echo "== QUIC link"
  {
    echo "# relay-b log: QUIC listener and the peer connection from relay A (JSON logs)"
    dc logs --no-color --no-log-prefix relay-b 2>&1 | grep -E 'quic' | head -6
    echo; echo "# relay-a: forward round trip histogram (Prometheus), messages forwarded over QUIC"
    curl -fsS http://localhost:8080/metrics | grep -E 'relay_forward_seconds_(count|sum)|relay_messages_forwarded_total'
    echo; echo "# relay-b: messages received over QUIC, redeliveries dropped"
    curl -fsS http://localhost:8081/metrics | grep -E 'relay_messages_(received|deduped)_total'
  } > "$P/logs/quic-link.txt"

  echo "== dedupe"
  {
    echo "# at-least-once delivery with dedupe by message id"
    echo "# relay A forwards every 10th message twice (FORWARD_DUP_EVERY=10), as a retry after a lost ack would."
    echo "# relay B drops the repeat by id, so its received count stays equal to what was sent."
    grep -E 'relay (A|B) (received|forwarded|deduped)|kafka|rabbitmq|RESULT' "$P/logs/headline.txt"
    echo; echo "# Prometheus on relay B"; curl -fsS http://localhost:8081/metrics | grep -E 'relay_messages_(received|deduped)_total'
  } > "$P/logs/dedupe.txt"

  echo "== SOCKS5 CONNECT (no auth) through relay A to relay B's /healthz"
  {
    echo "# curl --socks5-hostname localhost:1080 http://relay-b:8080/healthz   (relay-b resolves only inside the compose network)"
    curl -sS -i --socks5-hostname localhost:1080 http://relay-b:8080/healthz
    echo; echo "# relay-a log"; dc logs --no-color --no-log-prefix relay-a 2>&1 | grep socks5 | tail -3
    echo "# metric"; curl -fsS http://localhost:8080/metrics | grep relay_socks5_connections_total
  } > "$P/logs/socks5.txt" 2>&1

  echo "== structured logs"
  { echo "# relay-a stdout (JSON, tracing)"; dc logs --no-color --no-log-prefix relay-a 2>&1 | grep -v rdkafka | tail -12; } > "$P/logs/json-logs.txt"
  curl -fsS http://localhost:8080/metrics > "$P/logs/metrics.txt"
else
  {
    echo "# Deployed Azure resources (az resource list, group rg-$SLUG, region $LOCATION)"
    SUB="$(az_sub)"
    az resource list -g "$RG" --subscription "$SUB" --query "[].{name:name, type:type, project:tags.Project, ephemeral:tags.Ephemeral}" -o table
    echo; echo "# Event Hub (Kafka API) entities"
    az eventhubs eventhub list -g "$RG" --namespace-name "$(tfout eventhub_namespace)" --subscription "$SUB" --query "[].{name:name, partitions:partitionCount}" -o table
    echo; echo "# Container Apps"
    az containerapp list -g "$RG" --subscription "$SUB" --query "[].{name:name, replicas:properties.template.scale.minReplicas, containers:properties.template.containers[].name}" -o json
    echo; echo "# Cloud window"; echo "start $(cat .local/cloud-start.txt)"; echo "captured $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  } > "$P/resources.txt"
  cp "$P/logs/headline.txt" "$P/tests/smoke.txt"
  curl -fsS "$A/metrics" > "$P/logs/metrics.txt"
  {
    echo "# relay app container logs (Log Analytics via az containerapp logs), last lines"
    az containerapp logs show -g "$RG" -n ca-relay --container relay-a --tail 20 --format text --subscription "$SUB" 2>&1 | grep -v rdkafka | tail -12
    az containerapp logs show -g "$RG" -n ca-relay --container relay-b --tail 20 --format text --subscription "$SUB" 2>&1 | grep -E 'quic|rabbit' | tail -6
  } > "$P/logs/container-logs.txt" 2>&1 || true
fi

echo "== redact"
"$ROOT/scripts/redact.sh" "$P"/logs/*.txt "$P"/resources.txt "$P"/tests/smoke.txt 2>/dev/null || true

echo "== screenshots"
(cd tests/e2e && npm ci --no-audit --no-fund >/dev/null)
SPEC=.local/shots-spec.json
if [ "$1" = phase1 ]; then
  (cd tests/e2e && WEB_URL="$A" PW_CHANNEL="${PW_CHANNEL-chrome}" JUNIT_OUT="$(winpath "$ROOT")/$P/tests/playwright-junit.xml" SHOT="$(winpath "$ROOT")/$P/screenshots/01-counters.png" npx playwright test 2>&1 | tee "$ROOT/$P/tests/playwright.log" | tail -4)
  RUN="$(gh run list --branch main --status success --limit 1 --json databaseId --jq '.[0].databaseId' 2>/dev/null || true)"
  CIJSON=""; [ -n "$RUN" ] && CIJSON=",{\"file\":\"04-ci-pipeline.png\",\"url\":\"https://github.com/mini4141/rust-stream-relay/actions/runs/$RUN\",\"waitFor\":\"build-test\",\"settleMs\":3000}"
  cat > "$SPEC" <<JSON
[
 {"file":"02-metrics.png","url":"$A/metrics","settleMs":500},
 {"file":"03-grpc-and-socks5.png","textFile":"$(winpath "$ROOT")/$P/logs/grpc-call.txt","title":"gRPC Send, duplicate ack and Relay.Stats (grpcurl)"}
 $CIJSON
]
JSON
else
  (cd tests/e2e && WEB_URL="$A" PW_CHANNEL="${PW_CHANNEL-chrome}" JUNIT_OUT="$(winpath "$ROOT")/$P/tests/playwright-junit.xml" SHOT="$(winpath "$ROOT")/$P/screenshots/01-cloud-counters.png" npx playwright test 2>&1 | tee "$ROOT/$P/tests/playwright.log" | tail -4)
  cat > "$SPEC" <<JSON
[
 {"file":"02-cloud-metrics.png","url":"$A/metrics","settleMs":500},
 {"file":"03-cloud-resources.png","textFile":"$(winpath "$ROOT")/$P/resources.txt","title":"Azure resources in rg-$SLUG"}
]
JSON
fi
(cd tests/e2e && node shots.mjs "$(winpath "$ROOT")/$SPEC" "$(winpath "$ROOT")/$P/screenshots")
echo "proof captured in $P"
