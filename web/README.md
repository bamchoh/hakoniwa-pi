# はこにわ Web 版

`../src` を WebAssembly にして、ブラウザの Canvas に描く。島の様子は日本時間だけで決まるので、だれがいつ開いても同じ島の同じ瞬間が見える。言語モデルと本当の天気は使わない。

```sh
./build.sh && cp hakoniwa.wasm site/      # wasm32-unknown-unknown の Rust と wasm-opt (binaryen) が要る
node same.mjs                             # 開く時刻がちがっても同じ島になるかを確かめる
python3 -m http.server 8123 -d site       # http://localhost:8123/ で見る。?at=2027-04-02T10:30 で日時を選べる
```

- `site/` をそのまま静的なサーバーに置けば動く。
- `src/app.rs`、`src/lib.rs`、`src/paint.rs` だけが Web 版のもの。ほかは `build.sh` が `../src` から写す。
- `site/days/` は、毎日の朝 3 時の島の控え (2029 年末まで)。開くと、その日の控えから今まで進める。
- **`../src` の動き (`world.rs` など) や天気を変えたら、控えも作り直す。** 絵と音だけなら要らない。通算の日は 1970-01-01 からの日数で、今日の日を渡すと昨日までの島はそのまま残る。

```sh
node checkpoints.mjs 20812 1102 site/days # 2026-12-25 から 1102 日分。3 分ほど
```
