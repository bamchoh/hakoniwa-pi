#!/usr/bin/env bash
# 使い捨てのコンテナの中で、本物の configure-splash を使い、起動の設定の書きかえと取り外しを確かめる。
#   scripts/dev.sh scripts/test-install-splash.sh
set -euo pipefail
[[ -e /run/.containerenv ]] || { echo "コンテナの中で実行してください" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d); export LOG=$work/log PATH=$work/bin:$PATH ALLOW_OVERLAY=1
mkdir -p "$work/bin" "$work/src" /boot/firmware /etc/initramfs-tools/hooks /lib/firmware
printf '#!/bin/sh\necho "$*" >>"$LOG"\n' >"$work/bin/update-initramfs"; chmod +x "$work/bin/update-initramfs"
printf '#!/bin/sh\necho "$*" >>"$LOG.systemctl"\n' >"$work/bin/systemctl"; chmod +x "$work/bin/systemctl"
curl -fsSL -o "$work/tool.deb" https://archive.raspberrypi.com/debian/pool/main/r/rpi-splash-screen-support/rpi-splash-screen-support_1.0.2_all.deb
echo "a934f9a619d88770a5c7b9b3b735f9b8da5fdba9418e0d34fa0130621306b0c9  $work/tool.deb" | sha256sum -c --quiet
dpkg-deb -x "$work/tool.deb" /
cp "$root/scripts/install-splash.sh" "$root"/deploy/{splash.tga.gz,goodbye.tga.gz,draw-splash.sh,hakoniwa-splash.service,hakoniwa-goodbye.service} "$work/src/"
check() { [[ $2 == "$3" ]] && echo "ok: $1" || { echo "NG: $1"; diff <(echo "$2") <(echo "$3") || true; exit 1; }; }
line='console=serial0,115200 console=tty1 root=PARTUUID=0000-02 rootfstype=ext4 fsck.repair=yes rootwait'
config=$'dtparam=audio=on\n[pi5]\ndtoverlay=nospi10\n[all]\nmax_framebuffers=2'
reset() { echo "$1" >/boot/firmware/cmdline.txt; echo "$config" >/boot/firmware/config.txt; }
reset "$line"

"$work/src/install-splash.sh" >/dev/null
new='console=serial0,115200 console=tty3 root=PARTUUID=0000-02 rootfstype=ext4 fsck.repair=yes rootwait fullscreen_logo=1 fullscreen_logo_name=logo.tga vt.global_cursor_default=0 loglevel=3'
check "起動の設定" "$(cat /boot/firmware/cmdline.txt)" "$new"
check "文字の出口が残る (なければ起動の途中で止まる)" "$(grep -c "console=tty[0-9]" /boot/firmware/cmdline.txt)" 1
check "1 行のまま" "$(grep -c '' /boot/firmware/cmdline.txt)" 1
check "虹色の画面を消す" "$(tail -n 4 /boot/firmware/config.txt | sed -n '2p;4p')" $'[all]\ndisable_splash=1'
check "絵を置く" "$(gzip -dc "$root/deploy/splash.tga.gz" | sha256sum)" "$(sha256sum </lib/firmware/logo.tga)"
check "起動用のファイルに絵を入れる" "$(tail -n 1 /etc/initramfs-tools/hooks/splash-screen-hook.sh)" "add_firmware logo.tga"
lib=/usr/local/lib/hakoniwa
check "描き直す絵の大きさ" "$(stat -c %s $lib/splash.raw)" $((1920 * 1080 * 2))
# TGA の画素 (B G R) と、描き直す絵の画素 (RGB565) を何か所かで比べる
pixel() { od -An -tu1 -j $((18 + $1 * 3)) -N3 /lib/firmware/logo.tga | awk '{print int($3 / 8) * 2048 + int($2 / 4) * 32 + int($1 / 8)}'; }
for at in 0 192960 1036800 1500000 2073599; do
  check "描き直す絵の色 $at" "$(od -An -tu2 -j $((at * 2)) -N2 $lib/splash.raw | tr -d ' ')" "$(pixel $at)"
done
check "終了用の絵は起動用と違う" "$(stat -c %s $lib/goodbye.raw) $(cmp -s $lib/splash.raw $lib/goodbye.raw && echo same)" "$((1920 * 1080 * 2)) "
check "島が閉じた後に終了用の絵を描く" "$(grep -E "^(Before|ExecStop)=" /etc/systemd/system/hakoniwa-goodbye.service)" $'Before=hakoniwa-kiosk.service\nExecStop=-/usr/bin/setlogcons 3\nExecStop=-/usr/local/lib/hakoniwa/draw-splash.sh /usr/local/lib/hakoniwa/goodbye.raw\nExecStop=-/bin/sleep 2'
check "終了用も有効にする" "$(grep -c "^enable --now hakoniwa-goodbye.service" "$LOG.systemctl")" 1
check "起動のたびに描き直す" "$(grep "^enable hako" "$LOG.systemctl") $(ls /etc/systemd/system/hakoniwa-splash.service)" "enable hakoniwa-splash.service /etc/systemd/system/hakoniwa-splash.service"
mkdir "$work/fb"; screen() { echo "$1" >"$work/fb/name"; echo "$2" >"$work/fb/virtual_size"; echo 16 >"$work/fb/bits_per_pixel"; echo 3840 >"$work/fb/stride"; : >"$work/screen"; }
draw() { FB_INFO=$work/fb FB=$work/screen TRIES=${1:-2} $lib/draw-splash.sh $lib/splash.raw; }
screen vc4drmfb 1920,1080; draw
check "替わった画面に描く" "$(sha256sum <"$work/screen")" "$(sha256sum <$lib/splash.raw)"
screen vc4drmfb 3840,2160; draw
check "形の違う画面には描かない" "$(stat -c %s "$work/screen")" 0
screen simplefb 1920,1080; draw
check "替わらなければあきらめる" "$(stat -c %s "$work/screen")" 0
(sleep 0.5; echo vc4drmfb >"$work/fb/name") & draw 50; wait
check "替わるのを待つ" "$(stat -c %s "$work/screen")" $((1920 * 1080 * 2))
"$work/src/install-splash.sh" >/dev/null
check "2 回目でも同じ" "$(cat /boot/firmware/cmdline.txt) $(grep -c disable_splash /boot/firmware/config.txt)" "$new 1"
check "控えは最初の姿" "$(cat /boot/firmware/cmdline.txt.before-splash)" "$line"

sed -i 's/^/overlayroot=tmpfs /' /boot/firmware/cmdline.txt   # 後から書き込み保護を掛ける
"$work/src/install-splash.sh" --uninstall
check "保護を残して元に戻す" "$(cat /boot/firmware/cmdline.txt)" "overlayroot=tmpfs $line"
check "config.txt も元に戻す" "$(cat /boot/firmware/config.txt)" "$config"
check "絵を残さない" "$(ls -d $lib /etc/systemd/system/hakoniwa-{splash,goodbye}.service /lib/firmware/logo.tga /etc/initramfs-tools/hooks/splash-screen-hook.sh /boot/firmware/*.before-splash 2>/dev/null || true)" ""
check "起動用のファイルを毎回作り直す" "$(wc -l <"$LOG")" 3
