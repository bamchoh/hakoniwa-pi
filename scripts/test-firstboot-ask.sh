#!/usr/bin/env bash
# image/ask.sh の試験。scripts/dev.sh の中で動かす。ネットにはつながない (curl は偽物)
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir "$t/bin"
# 「badkey」を含むキーだけを断る。引数にキーが出ていないかも記録する
cat >"$t/bin/curl" <<'C'
#!/bin/bash
echo "$*" >>"$CURL_LOG"
[[ ${OFFLINE:-} ]] && { printf 000; exit 6; }
if grep -q badkey; then printf 401; else printf 200; fi
C
chmod +x "$t/bin/curl"
export PATH=$t/bin:$PATH CURL_LOG=$t/curl.log ASK_CLOCK=0
good=sk-ant-api03-AAAA_bbbb-CCCC1234567890
n=0
new() { rm -rf "$t/boot" "$t/state"; mkdir "$t/boot"; }
ask() { ASK_WAIT=${W:-2} bash "$root/image/ask.sh" "$t/boot" "$t/state" >"$t/out" 2>>"$t/log"; }
is() { [[ $(cat "$t/state/$1") == "$2" ]] || { echo "NG: $3 ($1 = $(cat "$t/state/$1"))"; cat "$t/out" "$t/log"; exit 1; }; }
ok() { n=$((n + 1)); echo "ok $n: $1"; }

new; printf '\xef\xbb\xbf%s\r\n' "$good" >"$t/boot/claude.key"; echo '35.0 139.0' >"$t/boot/place.txt"
ask </dev/null; is claude.key "$good" file; is place '35.0 139.0' file
[[ ! -e $t/boot/claude.key && ! -e $t/boot/place.txt && $(stat -c %a "$t/state/claude.key") == 600 ]]
! grep -q Press "$t/out"; ok "置いたファイルを移し、元を消し、何も聞かない"

new; printf '\n %s\n%s\n' "$good" '-35.5, 139' | ask
is claude.key "$good" typed; is place '-35.5 139' typed; ok "キーボードから入れる"

new; ask </dev/null; is claude.key '' none; is place '' none; ok "だれもいなければ、なしで進む"

new; W=1; SECONDS=0; sleep 5 | ask; ((SECONDS < 7)); is claude.key '' timeout; ok "待つ時間が過ぎたら進む"; unset W

new; printf '\n\n\n' | ask; is claude.key '' skip; is place '' skip; ok "Enter だけなら飛ばす"

new; printf '\nx%s\n%s\n%s\n%s\n%s\n' hello sk-ant-api03-badkey-1234567890123 "$good" '95 10' '1 2' | ask
is claude.key "$good" retry; is place '1 2' retry; ok "形の違う物、断られたキー、ありえない場所は聞き直す"

new; export OFFLINE=1; printf '\n%s\n\n' "$good" | ask; unset OFFLINE; is claude.key "$good" offline; ok "ネットがなければ、確かめずに受け取る"

new; echo sk-ant-api03-badkey-1234567890123 >"$t/boot/claude.key"; printf '\n%s\n\n' "$good" | ask
is claude.key "$good" badfile; ok "置いたキーが断られたら聞く"

new; echo "$good" >"$t/boot/claude.key"; ask </dev/null; ask </dev/null; is claude.key "$good" again; ok "やり直しても、受け取った物は残る"

grep -q "$good" "$t/log" "$CURL_LOG" && { echo "NG: キーが記録に出ている"; exit 1; }
ok "キーは記録にも、プログラムの引数にも出ない"
