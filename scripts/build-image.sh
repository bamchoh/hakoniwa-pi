#!/usr/bin/env bash
# 公式の Raspberry Pi OS Lite にはこにわを載せた、SD カード用のイメージを PC で作る。root は要らない。
# 導入は、書き込んだ SD カードで Pi を初めて起動したときに、Pi が自分で行う (image/firstboot.sh)
set -euo pipefail
umask 077
export PATH=$PATH:/usr/sbin:/sbin LC_ALL=C.UTF-8
root=$(cd "$(dirname "$0")/.." && pwd)
work=$root/target/image
base=2026-12-22-raspios-trixie-arm64-lite.img
url=https://downloads.raspberrypi.com/raspios_lite_arm64/images/raspios_lite_arm64-2026-12-22/$base.xz
packages=(cage overlayroot rpi-splash-screen-support)
die() { echo "$*" >&2; exit 1; }
usage() {
  cat <<U
使い方: scripts/build-image.sh --ssh-key FILE [オプション]
  --ssh-key FILE     保守用のログインに使う公開鍵 (.pub)
  --claude-key FILE  Claude API のキー。なければ Pi の中のモデルが話す
  --place FILE       「緯度 経度」のファイル。なければ島だけの天気になる
  --user NAME        保守用の利用者 (既定 admin)
  --host NAME        ホスト名 (既定 hakoniwa)
  --timezone ZONE    既定 Asia/Tokyo
  --writable         SD カードを書き込み保護にしない
  --output FILE      既定 target/image/hakoniwa.img.xz
キーや場所を入れたイメージには、それがそのまま入る。人に渡さないこと。
U
}
key='' claude='' place='' user=admin host=hakoniwa zone=Asia/Tokyo readonly=1 out=$work/hakoniwa.img.xz
while (($#)); do
  case $1 in
    --ssh-key) key=$2; shift ;;
    --claude-key) claude=$2; shift ;;
    --place) place=$2; shift ;;
    --user) user=$2; shift ;;
    --host) host=$2; shift ;;
    --timezone) zone=$2; shift ;;
    --output) out=$2; shift ;;
    --writable) readonly=0 ;;
    -h | --help) usage; exit ;;
    *) usage >&2; exit 2 ;;
  esac
  shift
done
[[ -f $key ]] || { usage >&2; exit 2; }
[[ $user =~ ^[a-z][a-z0-9_-]{0,30}$ && $user != hakoniwa ]] || die "使えない利用者名です: $user"
[[ $host =~ ^[a-z][a-z0-9-]{0,40}$ ]] || die "使えないホスト名です: $host"
[[ $zone =~ ^[A-Za-z0-9_+/-]+$ ]] || die "タイムゾーンが正しくありません: $zone"
! grep -q 'PRIVATE KEY' "$key" || die "秘密鍵です。公開鍵 (.pub) を指定してください"
ssh-keygen -l -f "$key" >/dev/null 2>&1 && [[ $(grep -c . "$key") == 1 ]] || die "公開鍵として読めません: $key"
[[ -z $claude || -s $claude ]] || die "Claude API のキーがありません: $claude"
[[ -z $place ]] || grep -qxE -- '-?[0-9.]+ +-?[0-9.]+' "$place" || die "場所は「緯度 経度」で書いてください"
for c in debugfs e2fsck resize2fs mcopy sfdisk xz apt-get curl; do
  command -v "$c" >/dev/null || die "$c が必要です (e2fsprogs, mtools, fdisk, xz-utils)"
done
app=$root/target/aarch64-unknown-linux-gnu/release/hakoniwa
model=$(sed -n 's/^model=//p' "$root/scripts/fetch-model.sh")
[[ -x $app ]] || die "先に Pi 用のビルドをしてください: $app"
[[ -f $root/target/llm/$model && -x $root/target/llm/llama-server ]] || die "先に scripts/fetch-model.sh を実行してください"
ls "$root"/target/fonts/*.ttf >/dev/null || die "先に scripts/deploy.sh でフォントを用意してください"

mkdir -p "$work"; cd "$work"
if [[ ! -f $base ]]; then
  [[ -f $base.xz ]] || { curl -fsS -o "$base.xz.part" "$url"; mv "$base.xz.part" "$base.xz"; }
  curl -fsS -o "$base.xz.sha256" "$url.sha256"
  sha256sum -c "$base.xz.sha256"
  xz -dc -T0 "$base.xz" >"$base.part"; mv "$base.part" "$base"
fi
part() { sfdisk -J "$1" | python3 -Ic "import json,sys; print(json.load(sys.stdin)['partitiontable']['partitions'][$2]['$3'])"; }
fat=$(part "$base" 0 start) ext=$(part "$base" 1 start) size=$(part "$base" 1 size)
from_root() { debugfs -R "cat $1" "$base?offset=$((ext * 512))" 2>/dev/null; }

# 足りないパッケージを、元のイメージの導入状況から求め、署名を確かめて取ってくる
apt=$work/apt
rm -rf "$apt/etc" "$apt/empty"
mkdir -p "$apt/etc" "$apt/state/lists/partial" "$apt/cache/archives/partial" "$apt/empty/partial"
from_root /var/lib/dpkg/status >"$apt/state/status"
[[ -s $apt/state/status ]] || die "元のイメージを読めません"
for r in debian raspi; do
  from_root "/etc/apt/sources.list.d/$r.sources" | sed "s|/usr/share/keyrings/|$apt/etc/|" >"$apt/etc/$r.sources"
done
for k in debian-archive-keyring raspberrypi-archive-keyring; do
  from_root "/usr/share/keyrings/$k.pgp" >"$apt/etc/$k.pgp"
  [[ -s $apt/etc/$k.pgp ]] || die "$k を読めません"
done
cat >"$apt/apt.conf" <<S
Dir::State "$apt/state";
Dir::State::status "$apt/state/status";
Dir::Cache "$apt/cache";
Dir::Etc::sourcelist "/dev/null";
Dir::Etc::sourceparts "$apt/etc";
Dir::Etc::preferencesparts "/dev/null";
Dir::Etc::preferences "/dev/null";
APT::Architecture "arm64";
APT::Architectures { "arm64"; };
APT::Sandbox::User "";
Debug::NoLocking "true";
S
export APT_CONFIG=$apt/apt.conf
apt-get update -qq
apt-get install -y -qq --print-uris -o Dir::Cache::archives="$apt/empty" "${packages[@]}" |
  awk '/^\x27(http|https):/ { print $2 }' >"$apt/list"
[[ -s $apt/list ]] || die "必要なパッケージを求められませんでした"
apt-get install -y -qq --download-only "${packages[@]}" >/dev/null

# Pi に置く物を 1 つにまとめる。キーが入るので root だけが読めるようにし、導入が終わると消える
p=$work/payload
rm -rf "$p"; mkdir -p "$p/debs" "$p/hakoniwa/fonts"
while read -r f; do cp "$apt/cache/archives/$f" "$p/debs/"; done <"$apt/list"
cp "$app" "$root"/scripts/install-{kiosk,splash}.sh "$root"/deploy/* "$p/hakoniwa/"
cp "$root"/target/fonts/*.ttf "$p/hakoniwa/fonts/"
cp -al "$root/target/llm" "$p/hakoniwa/llm"
if [[ -n $claude ]]; then cp "$claude" "$p/claude.key"; fi
if [[ -n $place ]]; then cp "$place" "$p/place"; fi
tar cf payload.tar --owner=0 --group=0 -C "$p" .
rm -rf "$p"

# ルートの領域を広げて、まとめた物を入れる
more=$((($(stat -c %s payload.tar) / 1048576 + 200) * 2048))
dd if="$base" of=rootfs.ext4 bs=1M iflag=skip_bytes,count_bytes skip=$((ext * 512)) count=$((size * 512)) conv=sparse status=none
truncate -s $(((size + more) * 512)) rootfs.ext4
e2fsck -fp rootfs.ext4 >/dev/null || (($? == 1))
resize2fs rootfs.ext4 >/dev/null 2>&1
printf 'write payload.tar hakoniwa-setup.tar\nsif hakoniwa-setup.tar mode 0100600\nsif hakoniwa-setup.tar uid 0\nsif hakoniwa-setup.tar gid 0\n' |
  debugfs -w -f - rootfs.ext4 >/dev/null 2>&1
debugfs -R 'cat hakoniwa-setup.tar' rootfs.ext4 2>/dev/null | cmp - payload.tar
e2fsck -fn rootfs.ext4 >/dev/null 2>&1 || die "ルートの領域が壊れています"
rm -f payload.tar

img=$work/hakoniwa.img
rm -f "$img"
dd if="$base" of="$img" bs=1M iflag=count_bytes count=$((ext * 512)) conv=sparse status=none
truncate -s $(((ext + size + more) * 512)) "$img"
echo ", $((size + more))" | sfdisk -q -N 2 "$img" >/dev/null
dd if=rootfs.ext4 of="$img" bs=1M oflag=seek_bytes seek=$((ext * 512)) conv=sparse,notrunc status=none
rm -f rootfs.ext4

cat >user-data <<U
#cloud-config
hostname: $host
manage_etc_hosts: true
timezone: $zone
ssh_pwauth: false
users:
  - name: $user
    shell: /bin/bash
    groups: [adm, sudo, video, audio, input, render, netdev]
    sudo: ["ALL=(ALL) NOPASSWD:ALL"]
    lock_passwd: true
    ssh_authorized_keys:
      - "$(cut -d' ' -f1,2 "$key")"
bootcmd:
  - [systemctl, mask, userconfig.service]
runcmd:
  - [install, -m, "644", /boot/firmware/hakoniwa/firstboot.service, /etc/systemd/system/hakoniwa-firstboot.service]
  - [systemctl, enable, hakoniwa-firstboot.service]
  - [systemctl, start, --no-block, hakoniwa-firstboot.service]
U
echo "READONLY=$readonly" >image.conf
: >ssh
at=$img@@$((fat * 512))
mmd -i "$at" ::hakoniwa
mcopy -i "$at" "$root"/image/firstboot.{sh,service} image.conf ::hakoniwa/
mcopy -i "$at" -o user-data ssh ::
rm -f user-data image.conf ssh
xz -T0 -1 -c "$img" >"$out.part"
mv "$out.part" "$out"
echo "$out ($(du -h "$out" | cut -f1)、追加のパッケージ $(wc -l <"$apt/list") 個)"
