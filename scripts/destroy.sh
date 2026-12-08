#!/usr/bin/env bash
# Phase 3: destroy everything. Idempotent. terraform destroy first, then delete the resource group as a fallback.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
cd "$ROOT"
SUB="$(az_sub)" || { echo "az login needed"; exit 1; }
export ARM_SUBSCRIPTION_ID="$SUB" TF_VAR_subscription_id="$SUB"
echo "destroy start $(date -u +%Y-%m-%dT%H:%M:%SZ)"
if [ -d infra/.terraform ] && [ -f infra/terraform.tfstate ]; then
  tf destroy -auto-approve -input=false || echo "terraform destroy reported errors, falling back to group delete"
fi
if [ "$(az group exists -n "$RG" --subscription "$SUB")" = "true" ]; then
  echo "deleting resource group $RG"
  az group delete -n "$RG" --subscription "$SUB" --yes
fi
echo "destroy end $(date -u +%Y-%m-%dT%H:%M:%SZ); group exists: $(az group exists -n "$RG" --subscription "$SUB")"
