#!/usr/bin/env bash
# Pi 上で root として使う。起動中の文字の代わりに、はこにわの絵を出す。
#   sudo ./install-splash.sh               導入と更新
#   sudo ./install-splash.sh --uninstall   元に戻す
# 起動しなくなったら、SD カードを PC に挿し、cmdline.txt と config.txt を
# 同じ場所の *.before-splash の中身に戻す (書き込み保護も外れるので、後で掛け直す)。
set -euo pipefail
((EUID == 0)) || { echo "root で実行してください" >&2; exit 1; }
if [[ $(findmnt -no FSTYPE /) == overlay && -z ${ALLOW_OVERLAY:-} ]]; then
  echo "ルートが読み取り専用で保護されています。解除して再起動してから実行してください" >&2
  exit 1
fi
dir=$(cd "$(dirname "$0")" && pwd)
boot=/boot/firmware
[[ -w $boot/cmdline.txt && -w $boot/config.txt ]] || { echo "$boot に書けません" >&2; exit 1; }
mark='# はこにわ: 電源を入れた直後の虹色の画面を消す'

case ${1:-} in
  "")
    command -v configure-splash >/dev/null || { apt-get update -qq; apt-get install -y rpi-splash-screen-support; }
    # 最初の導入の前の姿だけを残す
    for file in cmdline.txt config.txt; do
      [[ -e $boot/$file.before-splash ]] || cp "$boot/$file" "$boot/$file.before-splash"
    done
    work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
    gzip -dc "$dir/splash.tga.gz" >"$work/splash.tga"
    configure-splash "$work/splash.tga"
    if ! grep -qE '^disable_splash=1' "$boot/config.txt"; then
      printf '\n[all]\n%s\ndisable_splash=1\n' "$mark" >>"$boot/config.txt"
    fi
    ;;
  --uninstall)
    # 導入の後に変わった設定 (書き込み保護など) を残すため、控えは使わず、足した所だけを戻す
    sed -i -E 's/ ?\b(fullscreen_logo|fullscreen_logo_name|vt\.global_cursor_default)=[^ ]*//g' "$boot/cmdline.txt"
    if grep -qw console=tty1 "$boot/cmdline.txt.before-splash" 2>/dev/null \
      && ! grep -qw console=tty1 "$boot/cmdline.txt"; then
      # 起動の文字は最後の console に出るので、シリアルの後ろに戻す
      if grep -q 'console=serial0' "$boot/cmdline.txt"; then
        sed -i -E 's/(console=serial0[^ ]*)/\1 console=tty1/' "$boot/cmdline.txt"
      else
        sed -i 's/$/ console=tty1/' "$boot/cmdline.txt"
      fi
    fi
    if grep -qF "$mark" "$boot/config.txt"; then
      # 足した 4 行 (空行、[all]、説明、設定) だけを消す
      line=$(grep -nF "$mark" "$boot/config.txt" | head -1 | cut -d: -f1)
      sed -i "$((line - 2)),$((line + 1))d" "$boot/config.txt"
    fi
    rm -f /etc/initramfs-tools/hooks/splash-screen-hook.sh /lib/firmware/logo.tga
    update-initramfs -k all -u
    rm -f "$boot"/{cmdline.txt,config.txt}.before-splash
    ;;
  *) echo "usage: install-splash.sh [--uninstall]" >&2; exit 2 ;;
esac
