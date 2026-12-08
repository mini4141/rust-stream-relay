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
# A group delete leaves the Log Analytics workspace soft-deleted (billable name reservation, shown by verify-destroyed).
# Purge it: recreate an empty group, recover the workspace, force-delete it, remove the group again.
if [ -n "$(az monitor log-analytics workspace list-deleted-workspaces --subscription "$SUB" --query "[?tags.Project=='$SLUG'].name" -o tsv 2>/dev/null)" ]; then
  echo "purging soft-deleted Log Analytics workspace"
  az group create -n "$RG" -l "$LOCATION" --subscription "$SUB" -o none
  az monitor log-analytics workspace recover -g "$RG" -n "log-$SLUG" --subscription "$SUB" -o none || true
  az monitor log-analytics workspace delete -g "$RG" -n "log-$SLUG" --force --yes --subscription "$SUB" || true
  az group delete -n "$RG" --subscription "$SUB" --yes
fi
echo "destroy end $(date -u +%Y-%m-%dT%H:%M:%SZ); group exists: $(az group exists -n "$RG" --subscription "$SUB")"
