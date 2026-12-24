#!/usr/bin/env bash
# ビルド用コンテナの中でコマンドを実行する。例: scripts/dev.sh cargo test --lib
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
image=localhost/hakoniwa-dev
podman build -q -t "$image" -f "$root/Containerfile" "$root/scripts" >/dev/null
exec podman run --rm --init \
  -v "$root:/work" \
  -v hakoniwa-cargo-registry:/opt/cargo/registry \
  -v hakoniwa-cargo-git:/opt/cargo/git \
  "$image" "$@"
