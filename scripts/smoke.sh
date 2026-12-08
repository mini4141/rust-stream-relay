#!/usr/bin/env bash
# The headline flow against a running stack: 1,000 messages into relay A, then compare every count.
# Usage: smoke.sh <relay-a-url> <consumer-url>   (local: http://localhost:8080 http://localhost:8090)
set -euo pipefail
A="${1:?relay A url}"; C="${2:?consumer url}"
curl -fsS "$A/healthz" >/dev/null; curl -fsS "$C/healthz" >/dev/null
j() { python -c "import sys,json; d=json.load(sys.stdin); print($1)"; }
before="$(curl -fsS "$A/api/stats")"
a0=$(echo "$before" | j "d['nodes'][0]['received']"); b0=$(echo "$before" | j "d['nodes'][1]['received']"); dd0=$(echo "$before" | j "d['nodes'][1]['deduped']")
af0=$(echo "$before" | j "d['nodes'][0]['forwarded']"); ad0=$(echo "$before" | j "d['nodes'][0]['deduped']")
cc0="$(curl -fsS "$C/counts")"
k0=$(echo "$cc0" | j "d['kafka']['unique']"); r0=$(echo "$cc0" | j "d['rabbitmq']['unique']")
echo "== send 1000 into relay A (gRPC Send, 32 in flight)"
res="$(curl -fsS -X POST "$A/api/send?n=1000&dup=20")"; echo "$res"
for i in $(seq 1 60); do
  c="$(curl -fsS "$C/counts")"
  [ "$(echo "$c" | j "d['kafka']['unique']-$k0")" = 1000 ] && [ "$(echo "$c" | j "d['rabbitmq']['unique']-$r0")" = 1000 ] && break; sleep 1
done
after="$(curl -fsS "$A/api/stats")"
echo "== counts"
echo "$after" | python -c "
import sys,json
d=json.load(sys.stdin); a,b=d['nodes'][0],d['nodes'][1]; c=d['consumer']
a0,b0,dd0,af0,ad0,k0,r0=$a0,$b0,$dd0,$af0,$ad0,$k0,$r0
print('relay A received  ', a['received']-a0)
print('relay A forwarded ', a['forwarded']-af0, '(QUIC, each acked by relay B)')
print('relay A deduped   ', a['deduped']-ad0, '(client resends of the first 20 ids)')
print('relay B received  ', b['received']-b0, '(over QUIC, each id once)')
print('relay B deduped   ', b['deduped']-dd0, '(simulated QUIC redelivery, dropped by id)')
print('kafka unique      ', c['kafka']['unique']-k0, '(of', c['kafka']['unique'], 'in the topic since the consumer started)')
print('rabbitmq unique   ', c['rabbitmq']['unique']-r0, '(of', c['rabbitmq']['unique'], 'in the queue since the consumer started)')
ok = a['received']-a0==1000 and b['received']-b0==1000 and c['kafka']['unique']-k0==1000 and c['rabbitmq']['unique']-r0==1000
print('RESULT:', 'counts match' if ok else 'COUNTS DIFFER')
sys.exit(0 if ok else 1)"
