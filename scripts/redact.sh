#!/usr/bin/env bash
# Redact subscription and tenant ids, keys, connection strings, SAS tokens and the deployer's public IP from the files given.
set -euo pipefail
MYIP="$(curl -fsS https://api.ipify.org 2>/dev/null | tr -d '[:space:]' || true)"
SUB="$(az account show --query id -o tsv 2>/dev/null | tr -d '[:space:]' || true)"
TEN="$(az account show --query tenantId -o tsv 2>/dev/null | tr -d '[:space:]' || true)"
for f in "$@"; do
  [ -f "$f" ] || continue
  [ -n "$SUB" ] && sed -i "s/$SUB/<SUBSCRIPTION_ID>/gI" "$f"
  [ -n "$SUB" ] && sed -i "s/${SUB:0:8}[-0-9a-f]*/<SUBSCRIPTION_ID>/gI" "$f"
  [ -n "$TEN" ] && sed -i "s/$TEN/<TENANT_ID>/gI" "$f"
  sed -E -i \
    -e 's/(AccountKey|SharedAccessKey|Password|pwd|InstrumentationKey)=[^;"[:space:]]+/\1=<REDACTED>/Ig' \
    -e 's/sig=[A-Za-z0-9%+\/=]+/sig=<REDACTED>/g' "$f"
  if [ -n "$MYIP" ]; then sed -i "s/$MYIP/<DEPLOYER_IP>/g" "$f"; fi
done
