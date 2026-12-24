#!/usr/bin/env bash
# Pi 上で使う。cage とアプリを HDMI 画面 (tty1) に一定時間表示し、結果をまとめる。
#   pi-run.sh SECONDS [KEY=VALUE ...] [-- アプリの引数]
# 例: pi-run.sh 60 -- --llm ~/hakoniwa/llm --data ~/hakoniwa/data
set -uo pipefail
seconds=${1:?usage: pi-run.sh SECONDS [KEY=VALUE ...] [-- ARGS]}; shift
envs=(-E HAKONIWA_FPS=1)
while (($#)) && [[ $1 != -- ]]; do envs+=(-E "$1"); shift; done
(($#)) && shift
dir=$(cd "$(dirname "$0")" && pwd)
app=${APP:-hakoniwa}
unit=hakoniwa-run
for busy in "$unit" hakoniwa-kiosk raden-kiosk gpui-kiosk; do
  if systemctl is-active -q "$busy"; then echo "$busy is using the screen" >&2; exit 2; fi
done

start=$(date '+%Y-%m-%d %H:%M:%S')
# tty1 の logind セッションとして起動し、root なしで画面と入力機器を使う
sudo systemd-run -q --collect --unit="$unit" --uid="$(id -u)" \
  -p PAMName=login -p TTYPath=/dev/tty1 -p TTYReset=yes -p TTYVHangup=yes \
  -p TTYVTDisallocate=yes -p StandardInput=tty-fail \
  -p StandardOutput=journal -p StandardError=journal \
  -p Conflicts=getty@tty1.service -p UtmpIdentifier=tty1 -p UtmpMode=user \
  "${envs[@]}" /usr/bin/cage -- "$dir/$app" "$@" || exit 1

# 使った CPU 時間 (秒)。1 コアを使い切ると 1 秒で 1 増える
cpu() { awk -v hz="$(getconf CLK_TCK)" '{ sub(/.*\) /, ""); print ($12 + $13) / hz }' "/proc/$1/stat" 2>/dev/null; }
status=0 memory=0 temperature=0 pid= cpu0= cage0= t0= cpu1= cage1= t1=
for ((i = 1; i <= seconds; i++)); do
  sleep 1
  if ! systemctl is-active -q "$unit"; then
    echo "NG: ${i}秒で終了しました"; status=1; break
  fi
  ((i % 5 == 0)) || continue
  pid=$(pgrep -n -x "$app") cage=$(pgrep -n -x cage)
  [[ -n $pid && -n $cage ]] || continue
  cpu1=$(cpu "$pid") cage1=$(cpu "$cage") t1=$(date +%s.%N)
  [[ -n $cpu0 ]] || { cpu0=$cpu1 cage0=$cage1 t0=$t1; }
  now=$(awk '/VmRSS/ { print $2 }' "/proc/$pid/status" 2>/dev/null)
  ((${now:-0} > memory)) && memory=$now
  now=$(cat /sys/class/thermal/thermal_zone0/temp)
  ((now > temperature)) && temperature=$now
done
sudo systemctl stop "$unit" 2>/dev/null
# PAM ログインで処理はセッション側のユニットに移るため、プロセス名で探す
log=$(sudo journalctl -b --no-pager -o cat --since "$start" _COMM="$app" + _COMM=cage)
grep -oE 'size=[0-9]+x[0-9]+' <<<"$log" | sort -u
grep -oE 'fps stage=.*' <<<"$log" | awk '
  { for (i = 2; i <= NF; i++) { split($i, p, "="); f[p[1]] = p[2] }
    n = f["stage"]; x = f["value"] + 0
    if (!(n in c)) { order[++k] = n; min[n] = x }
    c[n]++; sum[n] += x; if (x < min[n]) min[n] = x
    draw[n] += f["draw_ms"]; copy[n] += f["copy_ms"] }
  END { for (i = 1; i <= k; i++) { n = order[i]
    printf "%-10s avg=%.1f min=%.1f draw_ms=%.2f copy_ms=%.2f samples=%d\n",
      n, sum[n] / c[n], min[n], draw[n] / c[n], copy[n] / c[n], c[n] } }'
grep -q 'fps stage=' <<<"$log" || { echo "NG: 一度も描画されていません"; status=1; }
awk -v a="$cpu0" -v b="$cpu1" -v c="$cage0" -v d="$cage1" -v s="$t0" -v e="$t1" 'BEGIN {
  if (e > s) printf "cpu app=%.0f%% cage=%.0f%% (100%% = 1 core)\n", (b - a) / (e - s) * 100, (d - c) / (e - s) * 100 }'
awk -v m="$memory" -v t="$temperature" 'BEGIN { printf "memory=%.0fMB temperature=%.1fC\n", m / 1024, t / 1000 }'
if command -v vcgencmd >/dev/null; then
  throttled=$(vcgencmd get_throttled); echo "$throttled"
  [[ $throttled == *=0x0 ]] || echo "注意: 起動後に電圧低下か速度制限がありました"
fi
echo "--- warnings"
grep -E 'WARN|ERROR|panick|rror:' <<<"$log" | grep -v -i xwayland | sed -E 's/^\[[^ ]+ //' | sort | uniq -c | sort -rn | head -12
echo "--- said"
grep -oE '(said|rejected) .*' <<<"$log" | tail -40
left=$(pgrep -c -x llama-server); ((left == 0)) || { echo "NG: llama-server が残っています"; status=1; }
hangs=$(sudo journalctl -k -b --no-pager --since "$start" | grep -c 'Resetting GPU for hang')
echo "hangs=$hangs"
((hangs == 0)) || status=1
exit "$status"
