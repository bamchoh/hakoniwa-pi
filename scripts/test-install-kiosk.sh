#!/usr/bin/env bash
# 使い捨てのコンテナの中で、systemctl と udevadm を記録用の偽物に替えて導入と取り外しを確かめる。
#   scripts/dev.sh scripts/test-install-kiosk.sh
set -euo pipefail
[[ -e /run/.containerenv ]] || { echo "コンテナの中で実行してください" >&2; exit 2; }
work=$(mktemp -d); export LOG=$work/log ENABLED=$work/enabled PATH=$work/bin:$PATH ALLOW_OVERLAY=1 FAIL=none
mkdir -p "$work/bin" "$work/src/fonts" "$work/src/llm" "$work/src/voice"
cat >"$work/bin/systemctl" <<'S'
#!/bin/sh
echo "$*" >>"$LOG"
# FAIL に書いた操作は、gpui 版に対して失敗する。disable は無効にした後の停止で失敗する
case "$*" in "$FAIL "*gpui*) [ "$FAIL" = disable ] && rm -f "$ENABLED"; exit 1 ;; esac
case "$1" in
  is-enabled) case "$*" in *gpui*) test -e "$ENABLED" ;; *) exit 1 ;; esac ;;
  disable) case "$*" in *gpui*) rm -f "$ENABLED" ;; esac ;;
  enable) case "$*" in *gpui*) touch "$ENABLED" ;; esac ;;
esac
S
printf '#!/bin/sh\n' | tee "$work/bin/cage" "$work/bin/udevadm" "$work/bin/setpriv" >/dev/null; chmod +x "$work"/bin/*
root=$(cd "$(dirname "$0")/.." && pwd)
cp "$root"/scripts/install-kiosk.sh "$root"/deploy/* "$work/src/"
touch "$work/src/hakoniwa" "$work/src/fonts/a.ttf" "$work/src/llm/"{llama-server,new.gguf} "$work/src/voice/open_jtalk" "$ENABLED"
for group in video render input; do groupadd -f "$group"; done
mkdir -p /etc/udev/rules.d
count() { grep -c -x -- "$1" "$LOG" || true; }
check() { [[ $2 == "$3" ]] && echo "ok: $1" || { echo "NG: $1 ($2)"; exit 1; }; }
gpui() { [[ -e $ENABLED ]] && echo on || echo off; }
left() { ls -d /opt/hakoniwa /etc/systemd/system/*hakoniwa* /etc/udev/rules.d/*hakoniwa* 2>/dev/null || true; }

echo secret >"$work/key"
echo "35.7 139.7" >"$work/place"
CLAUDE_KEY=$work/key PLACE=$work/place "$work/src/install-kiosk.sh"
mv "$work/src/llm/new.gguf" "$work/src/llm/newer.gguf"; echo memory >/var/lib/hakoniwa/data/memory.json
"$work/src/install-kiosk.sh"   # 更新のための 2 回目でも壊れない
check "gpui 版を 1 回だけ無効にする" "$(count 'disable --now gpui-kiosk.service')" 1
check "gpui 版は無効" "$(gpui)" off
check "フォントを置く" "$(ls /opt/hakoniwa/fonts)" a.ttf
check "モデルは新しい物だけにする" "$(cd /opt/hakoniwa/llm && ls *.gguf)" newer.gguf
check "読み上げのプログラムを動かせる" "$(stat -c "%U %a" /opt/hakoniwa/voice/open_jtalk)" "root 755"
check "記憶のフォルダはアプリの利用者の物" "$(stat -c %U /var/lib/hakoniwa/data)" hakoniwa
check "場所も同じ" "$(stat -c "%U %a" /opt/hakoniwa/place) $(cat /opt/hakoniwa/place)" "hakoniwa 400 35.7 139.7"
check "キーはアプリの利用者だけが読め、更新しても残る" "$(stat -c "%U %a" /opt/hakoniwa/claude.key) $(cat /opt/hakoniwa/claude.key)" "hakoniwa 400 secret"
"$work/src/install-kiosk.sh" --uninstall
check "gpui 版を 1 回だけ有効に戻す" "$(count 'enable --now gpui-kiosk.service')" 1
check "プログラムを残さない" "$(left)" ""
check "思い出は消さない" "$(cat /var/lib/hakoniwa/data/memory.json)" memory

FAIL=disable "$work/src/install-kiosk.sh" 2>/dev/null && { echo "NG: 失敗するはず"; exit 1; }
"$work/src/install-kiosk.sh"; "$work/src/install-kiosk.sh" --uninstall
check "中断した導入の後でも gpui 版を戻す" "$(gpui)" on

"$work/src/install-kiosk.sh"
check "キーがなくても導入できる" "$(ls /opt/hakoniwa/claude.key 2>/dev/null)" ""
status=0; message=$(FAIL=enable "$work/src/install-kiosk.sh" --uninstall 2>&1) || status=$?
check "戻せなければ終了コード 1" "$status" 1
check "戻せなかったユニットを示す" "$(grep -c 'gpui-kiosk.service' <<<"$message")" 1
check "戻せなくても取り外す" "$(left)" ""
