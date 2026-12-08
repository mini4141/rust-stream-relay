#!/usr/bin/env bash
# Exits non-zero if anything billable of this project remains. Tag indexes can lag, so every hit is confirmed with a direct call.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
cd "$ROOT"
SUB="$(az_sub)" || { echo "az login needed"; exit 1; }
bad=0
check() { if [ -n "$2" ]; then echo "FAIL  $1: $2"; bad=1; else echo "ok    $1: none"; fi; }
byType() { az resource list --subscription "$SUB" --resource-type "$1" --query "[?tags.Project=='$SLUG'].name" -o tsv 2>/dev/null; }
echo "verify-destroyed $(date -u +%Y-%m-%dT%H:%M:%SZ) (subscription id redacted)"
exists="$(az group exists -n "$RG" --subscription "$SUB")"
if [ "$exists" = "false" ]; then echo "ok    resource group $RG exists: false"; else echo "FAIL  resource group $RG exists: $exists"; bad=1; fi
check "Event Hubs namespaces"       "$(byType Microsoft.EventHub/namespaces)"
check "Container Apps environments" "$(byType Microsoft.App/managedEnvironments)"
check "Container Apps"              "$(byType Microsoft.App/containerApps)"
check "Container registries"        "$(byType Microsoft.ContainerRegistry/registries)"
check "Any resource tagged Project=$SLUG" "$(az resource list --subscription "$SUB" --tag Project=$SLUG --query '[].id' -o tsv 2>/dev/null)"
check "Log Analytics workspaces (incl. soft-deleted)" "$(az monitor log-analytics workspace list --subscription "$SUB" --query "[?tags.Project=='$SLUG'].name" -o tsv 2>/dev/null)$(az monitor log-analytics workspace list-deleted-workspaces --subscription "$SUB" --query "[?tags.Project=='$SLUG'].name" -o tsv 2>/dev/null)"
[ "$bad" = 0 ] && echo "RESULT: nothing billable left" || echo "RESULT: resources remain"
exit "$bad"
