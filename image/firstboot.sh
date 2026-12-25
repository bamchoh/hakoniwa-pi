#!/usr/bin/env bash
# イメージの初回設定。Pi の上で 1 回だけ動き、終わると再起動する。ネットワークは使わない。
# 途中で電源が切れても、次の起動で最初からやり直せる
set -euo pipefail
boot=/boot/firmware
src=$boot/hakoniwa
payload=/hakoniwa-setup.tar
answers=/var/lib/hakoniwa-setup
work=/var/tmp/hakoniwa-setup
# 書き込み保護まで終わった後に電源が切れたときは、もうすることがない
[[ $(findmnt -no FSTYPE /) != overlay ]] || exit 0
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
exec >>"$src/firstboot.log" 2>&1
say() { echo "$(cut -d' ' -f1 /proc/uptime) $*"; sync "$src/firstboot.log"; }
# 画面の文字表示は日本語を出せないので英語にする
screen() { printf '\n  hakoniwa: %s\n' "$*" 2>/dev/null >/dev/tty1 || true; }
finish() {
  rc=$?
  ((rc)) || return 0
  say "失敗しました (終了コード $rc)。電源を入れ直すとやり直します"
  systemctl stop hakoniwa-kiosk 2>/dev/null || true
  screen "SETUP FAILED. See hakoniwa/firstboot.log on the boot partition."
}
trap finish EXIT
. "$src/image.conf"

say "初回設定を始めます"
# 先に聞いておけば、後は放っておける。記号の位置を合わせ、起動の記録が画面に混ざらないようにする
systemctl stop getty@tty1.service || true
sed -i "s/^XKBLAYOUT=.*/XKBLAYOUT=\"$KEYBOARD\"/" /etc/default/keyboard
setupcon -k --force </dev/tty1 || say "キーボードの配列を変えられませんでした"
dmesg -n 1 || true
bash "$src/ask.sh" "$boot" "$answers" </dev/tty1 >/dev/tty1 || say "キーと場所を聞けませんでした。なしで進みます"
screen "first boot setup (about 5 minutes). Do not turn off the power."
rm -rf "$work"; mkdir -m 700 "$work"
tar xf "$payload" -C "$work" --no-same-owner --warning=no-timestamp
dpkg --configure -a
# 取得元をすべて無効にして、イメージに入れたパッケージだけを使う
apt-get install -y -o Dir::Etc::sourcelist=/dev/null -o Dir::Etc::sourceparts=/dev/null \
  -o Dpkg::Options::=--force-confold "$work"/debs/*.deb
say "パッケージを入れました"

# 前の Pi で使っていた USB メモリの思い出に書けるように、利用者の番号をそろえる。ふさがっていれば、おまかせにする
if ! id hakoniwa &>/dev/null && ! getent passwd 995 >/dev/null; then
  useradd --system --uid 995 --create-home --home-dir /var/lib/hakoniwa --shell /usr/sbin/nologin hakoniwa
fi
cd "$work/hakoniwa"
if [[ -s $answers/claude.key ]]; then export CLAUDE_KEY=$answers/claude.key; fi
if [[ -s $answers/place ]]; then export PLACE=$answers/place; fi
bash ./install-kiosk.sh
say "はこにわを入れました"
bash ./install-splash.sh
say "起動と終了の絵を入れました"

sed -i 's/^camera_auto_detect=1/camera_auto_detect=0/' "$boot/config.txt"
touch /etc/cloud/cloud-init.disabled
apt-get clean
cd /; rm -rf "$work"
if [[ $READONLY == 1 ]]; then
  # 保護しているときのルートは付け直せず、起動のたびに失敗と記録されるので飛ばす
  mkdir -p /etc/systemd/system/systemd-remount-fs.service.d
  printf '[Unit]\nConditionKernelCommandLine=!overlayroot=tmpfs\n' \
    >/etc/systemd/system/systemd-remount-fs.service.d/hakoniwa.conf
  raspi-config nonint enable_overlayfs
  grep -q overlayroot=tmpfs "$boot/cmdline.txt"
  say "SD カードを書き込み保護にしました"
fi
systemctl disable hakoniwa-firstboot.service
rm -rf "$payload" "$answers"
say "初回設定が終わりました。再起動します"
screen "setup finished. Rebooting."
sync
systemctl reboot
