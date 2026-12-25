#!/usr/bin/env bash
# Claude のキーと場所を用意する。firstboot.sh が、画面とキーボードにつないで使う。
#   ask.sh BOOT STATE
# BOOT (SD カードの見えている領域) に claude.key と place があれば STATE へ移し、なければ画面で聞く。
# 答えがなければ空のファイルを置く。画面の文字表示は日本語を出せないので、案内は英語にする
set -euo pipefail
umask 077
boot=$1 state=$2
mkdir -p "$state"
log() { echo "$*" >&2; }

# 前後の空白、Windows の改行と BOM を取る
clean() { sed $'1s/^\xef\xbb\xbf//' | tr -d '\r' | sed -E 's/^[[:space:]]+|[[:space:]]+$//g' | grep -m1 . || true; }

# だめなら、わけを why に入れる
why=''
check_key() {
  [[ $1 =~ ^sk-ant-[A-Za-z0-9_-]{20,}$ ]] || { why="That does not look like a Claude API key (sk-ant-...)."; return 1; }
  # 時計が合うまでは、暗号の証明書を確かめられない
  local i code
  for ((i = 0; i < ${ASK_CLOCK:-20}; i++)); do
    [[ -n $(ip route show default 2>/dev/null) ]] || break
    [[ $(timedatectl show -p NTPSynchronized --value 2>/dev/null) != yes ]] || break
    sleep 1
  done
  # キーが ps に出ないように、標準入力で渡す。モデルの一覧を見るだけなので料金はかからない
  code=$(printf 'x-api-key: %s\nanthropic-version: 2023-06-01\n' "$1" |
    curl -s -m 15 -o /dev/null -w '%{http_code}' -H @- https://api.anthropic.com/v1/models) || true
  [[ $code != 401 ]] || { why="Claude refused this key."; return 1; }
  [[ $code == 200 ]] || log "Claude のキーは、ネットで確かめられないまま受け取りました ($code)"
}
check_place() {
  why='Write latitude and longitude, like: 35.0 139.0'
  [[ $1 =~ ^-?[0-9]+(\.[0-9]+)?\ -?[0-9]+(\.[0-9]+)?$ ]] &&
    awk '{ exit !($1 >= -90 && $1 <= 90 && $2 >= -180 && $2 <= 180) }' <<<"$1"
}
save() { printf '%s' "$2" >"$state/$1.new"; sync "$state/$1.new"; mv "$state/$1.new" "$state/$1"; }
tidy() { if [[ $1 == place ]]; then tr ',' ' ' | tr -s ' '; else cat; fi; }

# SD カードに置いてあれば移す。メモ帳などが付ける .txt も受け取る
for name in claude.key place; do
  for file in "$boot/$name" "$boot/$name.txt"; do
    [[ -f $file ]] || continue
    value=$(clean <"$file" | tidy "$name")
    if "check_${name#claude.}" "$value"; then
      save "$name" "$value"
      sync
      rm -f "$file"
      log "$name を SD カードから受け取り、元のファイルを消しました"
    else
      log "SD カードの $(basename "$file") は使えません: $why"
      printf '\n  %s on the SD card: %s\n' "$(basename "$file")" "$why"
    fi
  done
done
[[ ! -e $state/claude.key || ! -e $state/place ]] || exit 0

wait=${ASK_WAIT:-180}
printf '\n  hakoniwa: Press Enter within %s seconds to type the Claude API key and location.\n' "$wait"
printf '  Without a keyboard, just wait. The island also works without them.\n'
present=1
read -r -t "$wait" _ || present=0
for name in claude.key place; do
  [[ ! -e $state/$name ]] || continue
  value=''
  if ((present)); then
    if [[ $name == place ]]; then prompt='Location, like 35.0 139.0'; else prompt='Claude API key'; fi
    while printf '\n  %s (Enter to skip): ' "$prompt"; read -r -t 1800 value; do
      value=$(clean <<<"$value" | tidy "$name")
      [[ -n $value ]] || break
      if "check_${name#claude.}" "$value"; then printf '  OK\n'; break; fi
      printf '  %s Try again.\n' "$why"
    done
  fi
  save "$name" "$value"
  if [[ -n $value ]]; then log "$name をキーボードから受け取りました"; else log "$name はなしで進みます"; fi
done
