#!/usr/bin/env bash
# ビルド済みのアプリを PC のコンテナ内の cage で開き、画面を target/preview.png に保存する。
# 例: scripts/preview.sh hakoniwa --time 14.5
# MODE=1280x1024 で画面の大きさ、OUT=target/a.png で保存先を変える。
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
podman build -q -t localhost/hakoniwa-preview -f "$root/scripts/Containerfile.preview" "$root/scripts" >/dev/null
exec podman run --rm --init -e MODE -e OUT -v "$root:/work" localhost/hakoniwa-preview bash -c '
  export XDG_RUNTIME_DIR=/tmp/xdg WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
  mkdir -p -m 700 $XDG_RUNTIME_DIR
  app=$1; shift
  cage -- "target/debug/$app" "$@" 2>/tmp/log & sleep 1
  export WAYLAND_DISPLAY=wayland-0
  wlr-randr --output HEADLESS-1 --custom-mode "${MODE:-1920x1080}"; sleep 4
  grim "${OUT:-target/preview.png}"; grep -vi xwayland /tmp/log | tail -20' preview "$@"
