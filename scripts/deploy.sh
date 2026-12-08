#!/usr/bin/env bash
# Phase 2: deploy to Azure from this PC. terraform (registry first), push images, terraform (rest), smoke test.
set -euo pipefail
source "$(dirname "$0")/lib.sh"
cd "$ROOT"
load_env
mkdir -p .local
az account show >/dev/null || { echo "az login needed"; exit 1; }
SUB="$(az_sub)"
export ARM_SUBSCRIPTION_ID="$SUB" TF_VAR_subscription_id="$SUB"
[ -f .local/cloud-start.txt ] || date -u +%Y-%m-%dT%H:%M:%SZ > .local/cloud-start.txt
echo "cloud window started $(cat .local/cloud-start.txt)"

echo "== 1. terraform: resource group and registry"
tf init -input=false >/dev/null
tf apply -auto-approve -input=false -target=azurerm_container_registry.acr

ACR="$(tfout acr_name)"; LOGIN="$(tfout acr_login_server)"
TAG="${IMAGE_TAG:-v1}"
echo "== 2. images to $LOGIN"
dc build relay-a consumer
az acr login --name "$ACR" --subscription "$SUB" >/dev/null
for pair in "rsr-relay" "rsr-consumer"; do
  docker tag "$pair" "$LOGIN/$pair:$TAG"
  docker push "$LOGIN/$pair:$TAG" | tail -1
done

echo "== 3. terraform: everything else"
tf apply -auto-approve -input=false -var "image_tag=$TAG"

RELAY="$(tfout relay_url)"; CONSUMER="$(tfout consumer_url)"
cat > .local/cloud.env <<ENV
RELAY_URL=$RELAY
CONSUMER_URL=$CONSUMER
ENV
echo "== 4. wait for the apps"
for i in $(seq 1 90); do
  curl -fsS "$RELAY/healthz" >/dev/null 2>&1 && curl -fsS "$CONSUMER/healthz" >/dev/null 2>&1 && curl -fsS "$RELAY/api/stats" 2>/dev/null | grep -q relay-b && break; sleep 5
done
curl -fsS "$RELAY/api/stats" | grep -q relay-b || { echo "relay did not come up"; exit 1; }
sleep 20 # consumers subscribe to Event Hubs and RabbitMQ
echo "== 5. smoke test: 1,000 messages into relay A on Azure"
scripts/smoke.sh "$RELAY" "$CONSUMER" | tee .local/smoke.txt
echo "deployed: $RELAY"
