//! Web 版では、描画ライブラリの代わりに色の型だけを置く。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba32(pub u32);
