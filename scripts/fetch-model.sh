#!/usr/bin/env bash
# Pi 用の llama.cpp と言語モデルを target/llm/ に取得する。途中で切れたら、もう一度実行すると続きから取る。
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
out=$root/target/llm; cache=$root/target/download
mkdir -p "$out" "$cache"
get() { # URL SHA256
  local file=$cache/${1##*/}
  if ! echo "$2  $file" | sha256sum -c --status 2>/dev/null; then
    curl -fL --retry 5 -C - -o "$file" "$1" || true
    if ! echo "$2  $file" | sha256sum -c; then
      # 大きさがそろっているのに違うなら壊れている。次は最初から取り直す
      echo "incomplete or damaged: $file" >&2
      echo "run again to resume, or delete the file to start over" >&2
      exit 1
    fi
  fi
}
runtime=llama-b13691-bin-ubuntu-arm64.tar.gz
model=sarashina2.2-1b-instruct-v0.1.Q4_K_M.gguf
get "https://github.com/ggml-org/llama.cpp/releases/download/b13691/$runtime" \
  693f2101ed965d13ef016f21e8cee09c5620a23c36c10d618c70cc9252229007
get "https://huggingface.co/mradermacher/sarashina2.2-1b-instruct-v0.1-GGUF/resolve/main/$model" \
  69ef0de4382ad23cab112045f2f60a1c5ae2404908e73a45ab9e3b646550e52c
tar xzf "$cache/$runtime" -C "$out" --strip-components=1
# 使うのはサーバーと、その共有ライブラリだけ
find "$out" -maxdepth 1 -type f ! -name llama-server ! -name '*.so*' ! -name 'LICENSE*' -delete
find "$out" -maxdepth 1 -type l ! -name '*.so*' -delete
find "$out" -name '*.gguf' ! -name "$model" -delete
ln -f "$cache/$model" "$out/$model"
ls -lh "$out" | tail -n +2
