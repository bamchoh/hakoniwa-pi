#!/bin/sh
# 元のソースを写し、Web 版に要る所だけを直してビルドする。
set -eu
cd "$(dirname "$0")"
for m in bug card chara costume decor face garden island memory play scene season sound talk tunes villager visit world; do
  cp ../src/$m.rs src/$m.rs
done
# 時計とボタンは HTML で出す
sed -i 's/^        list.push(Moving::Clock(self.label.clone(), night));/        if !self.label.is_empty() {\n            list.push(Moving::Clock(self.label.clone(), night));\n        }/' src/scene.rs
# できごとの文を、画面の一覧でも使う
sed -i 's/^fn story(/pub fn story(/' src/talk.rs
# 言語モデルを待たないので、もう少しおしゃべりにする
sed -i 's/^const GAP: f64 = 60\.;/const GAP: f64 = 9.;/; s/self\.rng\.next()) \* 50\.;/self.rng.next()) * 14.;/' src/talk.rs
# 控えを小さくする
cat >> src/memory.rs <<'R'

impl Memory {
    /// 過ぎた日のできごとと、古い日記を忘れる。
    pub fn turn_page(&mut self) {
        for life in &mut self.lives {
            life.events.clear();
            trim(&mut life.diary, 7);
        }
    }
}
R
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER="${WASM_LD:-rust-lld}"
RUSTC="${RUSTC:-rustc}" "${CARGO:-cargo}" build --release --target wasm32-unknown-unknown
wasm-opt -O3 --all-features -o hakoniwa.wasm target/wasm32-unknown-unknown/release/hakoniwa_web.wasm
