#!/usr/bin/env bash
# Pi 用の読み上げのプログラム (Open JTalk) と声を target/voice/ に取得する。
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
out=$root/target/voice; cache=$root/target/download
mkdir -p "$cache"
get() { # URL SHA256 名前
  local file=$cache/$3
  if ! echo "$2  $file" | sha256sum -c --status 2>/dev/null; then
    curl -fL --retry 5 -o "$file" "$1"
    echo "$2  $file" | sha256sum -c
  fi
}
pool=https://deb.debian.org/debian/pool/main
get "$pool/o/open-jtalk/open-jtalk_1.11-5%2bb1_arm64.deb" \
  c567027c73cb21ac8926517fe44265fa5f3e6863225a4b040796cff23a688fa7 open-jtalk.deb
get "$pool/h/htsengine/libhtsengine1_1.10-7%2bb2_arm64.deb" \
  359b808f64a438283a97c774773024334fae9a29ace1c5998a3ab083350fee1b htsengine.deb
get "$pool/o/open-jtalk/open-jtalk-mecab-naist-jdic_1.11-5_all.deb" \
  1a03272cd580283029ca1e1af6c57c4fcee97a5a932059fab318547564e3333d naist-jdic.deb
get https://downloads.sourceforge.net/project/mmdagent/MMDAgent_Example/MMDAgent_Example-1.8/MMDAgent_Example-1.8.zip \
  f702f2109a07dca103c7b9a5123a25c6dda038f0d7fcc899ff0281d07e873a63 mmdagent-example.zip
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
for name in open-jtalk htsengine naist-jdic; do dpkg-deb -x "$cache/$name.deb" "$work"; done
mei=MMDAgent_Example-1.8/Voice/mei
unzip -qo "$cache/mmdagent-example.zip" "$mei/mei_normal.htsvoice" "$mei/COPYRIGHT.txt" -d "$work"
rm -rf "$out"; mkdir -p "$out"
cp "$work/usr/bin/open_jtalk" "$out/"
cp "$work/usr/lib/aarch64-linux-gnu/libHTSEngine.so.1.0.0" "$out/libHTSEngine.so.1"
cp -r "$work/var/lib/mecab/dic/open-jtalk/naist-jdic" "$out/dic"
cp "$work/$mei/mei_normal.htsvoice" "$out/"
cp "$work/$mei/COPYRIGHT.txt" "$out/LICENSE-mei.txt"
cp "$work/usr/share/doc/open-jtalk/copyright" "$out/LICENSE-open-jtalk.txt"
cp "$work/usr/share/doc/libhtsengine1/copyright" "$out/LICENSE-htsengine.txt"
cp "$work/usr/share/doc/open-jtalk-mecab-naist-jdic/copyright" "$out/LICENSE-naist-jdic.txt"
ls -lh "$out" | tail -n +2
