#!/usr/bin/env bash
# Pi 上で root として使う。はこにわを電源投入時に全画面で自動起動する。
#   sudo ./install-kiosk.sh               導入と更新 (他の表示があれば自動起動だけ無効にする)
#   sudo CLAUDE_KEY=FILE ./install-kiosk.sh  Claude API のキーも入れる (更新のときは要らない)
#   sudo PLACE=FILE ./install-kiosk.sh       「緯度 経度」のファイル。その場所の本当の天気になる (同上)
#   sudo ./install-kiosk.sh --uninstall   元に戻す (思い出 /var/lib/hakoniwa/data は残す)
set -euo pipefail
((EUID == 0)) || { echo "root で実行してください" >&2; exit 1; }
if [[ $(findmnt -no FSTYPE /) == overlay && -z ${ALLOW_OVERLAY:-} ]]; then
  echo "ルートが読み取り専用で保護されています。解除して再起動してから実行してください" >&2
  exit 1
fi
dir=$(cd "$(dirname "$0")" && pwd)
opt=/opt/hakoniwa
data=/var/lib/hakoniwa/data
state=$opt/replaced-units
units=/etc/systemd/system
rules=/etc/udev/rules.d

case ${1:-} in
  "")
    command -v cage >/dev/null || { apt-get update -qq; apt-get install -y cage; }
    id hakoniwa &>/dev/null || useradd --system --create-home \
      --home-dir /var/lib/hakoniwa --shell /usr/sbin/nologin hakoniwa
    usermod -aG video,render,input,audio hakoniwa
    # USB メモリがないときの置き場所にもなる
    install -d -o hakoniwa -g hakoniwa "$data"
    install -d "$opt/fonts"
    install -m 755 "$dir/hakoniwa" "$opt/"
    install -m 644 "$dir"/fonts/*.ttf "$opt/fonts/"
    # アプリが古いモデルを選ばないように、フォルダごと入れ替える
    rm -rf "$opt/llm.new"
    cp -r "$dir/llm" "$opt/llm.new"
    chown -R root:root "$opt/llm.new"
    chmod -R u=rwX,go=rX "$opt/llm.new"
    chmod 755 "$opt/llm.new/llama-server"
    rm -rf "$opt/llm"
    mv "$opt/llm.new" "$opt/llm"
    rm -rf "$opt/voice.new"
    cp -r "$dir/voice" "$opt/voice.new"
    chown -R root:root "$opt/voice.new"
    chmod -R u=rwX,go=rX "$opt/voice.new"
    chmod 755 "$opt/voice.new/open_jtalk"
    rm -rf "$opt/voice"
    mv "$opt/voice.new" "$opt/voice"
    if [[ -n ${CLAUDE_KEY:-} ]]; then
      install -m 400 -o hakoniwa -g hakoniwa "$CLAUDE_KEY" "$opt/claude.key"
    fi
    if [[ -n ${PLACE:-} ]]; then
      install -m 400 -o hakoniwa -g hakoniwa "$PLACE" "$opt/place"
    fi
    install -m 644 "$dir"/{hakoniwa-kiosk.service,var-lib-hakoniwa-data.mount} "$units/"
    install -m 644 "$dir/90-hakoniwa.rules" "$rules/"
    # 戻せるように、無効にしたユニットを記録する
    for unit in gpui-kiosk.service raden-kiosk.service; do
      if systemctl is-enabled -q "$unit" 2>/dev/null; then
        # 途中で失敗しても戻せるように、先に記録する
        grep -qxF "$unit" "$state" 2>/dev/null || echo "$unit" >>"$state"
        systemctl disable --now "$unit"
      fi
    done
    systemctl daemon-reload
    udevadm control --reload
    udevadm trigger --subsystem-match=block
    systemctl enable hakoniwa-kiosk.service
    systemctl restart hakoniwa-kiosk.service
    ;;
  --uninstall)
    systemctl disable --now hakoniwa-kiosk.service || true
    systemctl stop var-lib-hakoniwa-data.mount || true
    status=0
    if [[ -f $state ]]; then
      while read -r unit; do
        systemctl enable --now "$unit" || { echo "$unit の自動起動を戻せませんでした" >&2; status=1; }
      done <"$state"
    fi
    rm -f "$units"/{hakoniwa-kiosk.service,var-lib-hakoniwa-data.mount} "$rules/90-hakoniwa.rules"
    rm -rf "$opt"
    systemctl daemon-reload
    udevadm control --reload
    exit "$status"
    ;;
  *) echo "usage: install-kiosk.sh [--uninstall]" >&2; exit 2 ;;
esac
