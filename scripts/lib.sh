#!/usr/bin/env bash
# Shared settings. Source this file.
export MSYS_NO_PATHCONV=1
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
winpath() { cygpath -m "$1" 2>/dev/null || echo "$1"; }  # native Windows tools need C:/ paths
export COMPOSE_PROJECT_NAME=rsr
SLUG=rust-stream-relay
RG=rg-$SLUG
LOCATION=southeastasia
RUST_IMAGE=rust:1.100-bookworm
export TF_IN_AUTOMATION=1
export TF_PLUGIN_CACHE_DIR="$(winpath "$HOME")/.terraform.d/plugin-cache"
tf() { terraform -chdir="$(winpath "$ROOT")/infra" "$@"; }
tfout() { tf output -raw "$1"; }
dc() { docker compose -f "$(winpath "$ROOT")/docker-compose.yml" --env-file "$(winpath "$ROOT")/.env" "$@"; }
# cargo in a Linux container (rdkafka needs cmake and a C++ toolchain, which the host does not have).
# Registry and build output live in the named volumes rsr-cargo and rsr-target, removed by scripts/cleanup.sh.
cargo_c() {
  docker run --rm --label project=rsr -v "$(winpath "$ROOT"):/src" -w //src \
    -v rsr-cargo:/usr/local/cargo/registry -v rsr-target:/target -e CARGO_TARGET_DIR=/target \
    -e RELAY_A_GRPC -e RELAY_B_GRPC -e CONSUMER_URL -e RELAY_A_HTTP -e PROOF_DIR \
    --network "${CARGO_NETWORK:-bridge}" rsr-builder "$@"
}
load_env() { [ -f "$ROOT/.env" ] || cp "$ROOT/.env.example" "$ROOT/.env"; }
az_sub() { az account show --query id -o tsv; }
