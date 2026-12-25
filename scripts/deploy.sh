#!/usr/bin/env bash
# ビルド済みのアプリ、フォント、言語モデルを Pi の ~/hakoniwa/ に送る。例: scripts/deploy.sh pi@raspberrypi
set -euo pipefail
host=${1:?usage: deploy.sh <ssh-host>}
root=$(cd "$(dirname "$0")/.." && pwd)
app=$root/target/aarch64-unknown-linux-gnu/release/hakoniwa
[[ -x $app ]] || { echo "not built: $app" >&2; exit 1; }
[[ -x $root/target/voice/open_jtalk ]] || { echo "run scripts/fetch-voice.sh first" >&2; exit 1; }
[[ -x $root/target/llm/llama-server ]] || { echo "run scripts/fetch-model.sh first" >&2; exit 1; }
fonts=$root/target/fonts
if [[ ! -f $fonts/DejaVuSans.ttf ]]; then
  mkdir -p "$fonts"
  "$root/scripts/dev.sh" sh -c 'cp /usr/share/fonts/truetype/bizud-gothic/BIZUDPGothic-*.ttf \
    /usr/share/fonts/truetype/dejavu/DejaVuSans.ttf target/fonts/'
fi
ssh "$host" 'mkdir -p ~/hakoniwa/fonts ~/hakoniwa/llm ~/hakoniwa/voice ~/hakoniwa/data'
scp -q "$app" "$root"/scripts/{pi-run,pi-report,install-kiosk}.sh "$root"/deploy/* "$host:hakoniwa/"
scp -q "$fonts"/*.ttf "$host:hakoniwa/fonts/"
tar czf - -C "$root/target/voice" . | ssh "$host" 'tar xzf - -C hakoniwa/voice'
# モデルは大きいので、同じ大きさの物がもうあれば送らない
model=$(sed -n 's/^model=//p' "$root/scripts/fetch-model.sh")
[[ -f $root/target/llm/$model ]] || { echo "run scripts/fetch-model.sh first: $model" >&2; exit 1; }
tar cf - -C "$root/target/llm" --exclude='*.gguf' . | ssh "$host" 'tar xf - -C hakoniwa/llm'
# アプリが別のモデルを選ばないように、前に送った物は消す
ssh "$host" "find hakoniwa/llm -name '*.gguf' ! -name '$model' -delete"
size=$(stat -c %s "$root/target/llm/$model")
if [[ $(ssh "$host" "stat -c %s hakoniwa/llm/$model 2>/dev/null") != "$size" ]]; then
  scp -q "$root/target/llm/$model" "$host:hakoniwa/llm/"
fi
echo "deployed to $host:hakoniwa/"
