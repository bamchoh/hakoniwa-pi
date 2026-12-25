#!/usr/bin/env bash
# Pi 上で root として使う。起動中と終了中の文字の代わりに、はこにわの絵を出す。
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
# 足した設定を消す sed
clean='s/ ?\b(fullscreen_logo|fullscreen_logo_name|vt\.global_cursor_default)=[^ ]*//g; s/ ?\b(console=tty3|loglevel=3)( |$)/\2/g; s/^ +| +$//g'
lib=/usr/local/lib/hakoniwa
units=(hakoniwa-splash.service hakoniwa-goodbye.service)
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
    configure-splash "$work/splash.tga" --no-cmdline
    # 画面のドライバーが替わると絵が消えるので、同じ絵を画面の形 (RGB565) にして、起動のたびに描き直す
    install -d "$lib"
    gzip -dc "$dir/goodbye.tga.gz" >"$work/goodbye.tga"
    for name in splash goodbye; do
      LC_ALL=C perl -0777 -ne 'my @c = unpack("x18C*", $_); my $o = "";
        for (my $i = 0; $i < @c; $i += 3) { $o .= pack("v", $c[$i+2] >> 3 << 11 | $c[$i+1] >> 2 << 5 | $c[$i] >> 3) }
        binmode STDOUT; print $o' "$work/$name.tga" >"$lib/$name.raw"
    done
    install -m 755 "$dir/draw-splash.sh" "$lib/draw-splash.sh"
    for unit in "${units[@]}"; do install -m 644 "$dir/$unit" "/etc/systemd/system/$unit"; done
    systemctl daemon-reload
    systemctl enable hakoniwa-splash.service
    # 動いていないと、止まるときの仕事をしない
    systemctl enable --now hakoniwa-goodbye.service
    # 起動の設定は自分で書く。configure-splash は console=tty1 を外すだけなので、シリアルが
    # 無効な Pi では文字の出口がなくなり、起動の途中で止まる。見えない画面 tty3 を出口にする
    line=$(tr '\n' ' ' <"$boot/cmdline.txt" | sed -E "$clean; s/ ?\bconsole=tty1\b//g")
    if [[ $line == *console=serial0* ]]; then
      line=$(sed -E 's/(console=serial0[^ ]*)/\1 console=tty3/' <<<"$line")
    else
      line="console=tty3 $line"
    fi
    # カーネルの記録は console= に関係なく映っている画面に出るので、loglevel で重大なものだけにする
    line="$line fullscreen_logo=1 fullscreen_logo_name=logo.tga vt.global_cursor_default=0 loglevel=3"
    # 途中で電源が切れても、読めないファイルを残さない
    tr -s ' ' <<<"$line" >"$boot/cmdline.new"
    sync "$boot/cmdline.new"
    mv "$boot/cmdline.new" "$boot/cmdline.txt"
    if ! grep -qE '^disable_splash=1' "$boot/config.txt"; then
      printf '\n[all]\n%s\ndisable_splash=1\n' "$mark" >>"$boot/config.txt"
    fi
    ;;
  --uninstall)
    # 導入の後に変わった設定 (書き込み保護など) を残すため、控えは使わず、足した所だけを戻す
    sed -i -E "$clean" "$boot/cmdline.txt"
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
    systemctl disable "${units[@]}" || true
    rm -rf "$lib" "${units[@]/#//etc/systemd/system/}"
    systemctl daemon-reload
    rm -f /etc/initramfs-tools/hooks/splash-screen-hook.sh /lib/firmware/logo.tga
    update-initramfs -k all -u
    rm -f "$boot"/{cmdline.txt,config.txt}.before-splash
    ;;
  *) echo "usage: install-splash.sh [--uninstall]" >&2; exit 2 ;;
esac
