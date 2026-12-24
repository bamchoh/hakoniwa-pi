#!/usr/bin/env bash
# Pi の環境と GPU ハングの有無を調べる。問題があれば終了コード 1。
#   --dmesg-file FILE  カーネルログの代わりに FILE を読む
#   --since TIME       この時刻以降だけを調べる (journalctl の書式)
set -uo pipefail
dmesg_file= since=
while (($#)); do
  case $1 in
    --dmesg-file) dmesg_file=${2:?}; shift 2 ;;
    --since) since=${2:?}; shift 2 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done

echo "os:      $(. /etc/os-release; echo "$PRETTY_NAME")"
echo "kernel:  $(uname -rm)"
echo "cage:    $(cage -v 2>/dev/null || echo 'not installed')"
if [[ -n $dmesg_file ]]; then
  log=$(cat -- "$dmesg_file")
else
  log=$(journalctl -k -b --no-pager ${since:+--since "$since"})
fi
if (($? != 0)); then
  echo "NG: カーネルログを読めません"
  exit 1
fi
# 描画は CPU だが、画面の合成 (cage) は GPU を使う
hangs=$(grep -c 'Resetting GPU for hang' <<<"$log")
echo "hangs:   $hangs"
if ((hangs > 0)); then
  grep -i v3d <<<"$log" | tail -10
  echo "NG: GPU ハングを検出しました"
  exit 1
fi
echo OK
