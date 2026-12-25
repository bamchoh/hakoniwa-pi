#!/bin/sh
# 起動中の絵を描き直す。終了中の絵も描く。カーネルが描いた絵は、画面のドライバーが vc4 に替わるときに消える。
#   draw-splash.sh 絵 (RGB565 で 1920x1080)
fb=${FB_INFO:-/sys/class/graphics/fb0}
out=${FB:-/dev/fb0}
i=0
until [ "$(cat "$fb/name" 2>/dev/null)" = vc4drmfb ]; do
  i=$((i + 1))
  [ "$i" -le "${TRIES:-200}" ] || exit 0
  sleep 0.1
done
# 絵と形が違う画面には描かない
[ "$(cat "$fb/virtual_size" "$fb/bits_per_pixel" "$fb/stride" | tr '\n' ' ')" = "1920,1080 16 3840 " ] || exit 0
# 替わった直後は、コンソールの準備でもう一度消えることがある
for wait in ${WAITS:-0 0.2 0.3 0.5 1}; do
  sleep "$wait"
  cat "$1" >"$out"
done
