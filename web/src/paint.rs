//! 元の `paint.rs` と同じ部品。ここでは描かずに命令を並べ、JavaScript が Canvas に描く。
use raden::Rgba32;
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
}

pub fn color(hex: u32, alpha: f32) -> Rgba32 {
    Rgba32(((alpha.clamp(0., 1.) * 255.).round() as u32) << 24 | hex & 0xffffff)
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    [16, 8, 0].iter().fold(0, |out, shift| {
        let (x, y) = ((a >> shift & 255) as f32, (b >> shift & 255) as f32);
        out | (((x + (y - x) * t).round() as u32) << shift)
    })
}

pub fn polar(x: f32, y: f32, r: f32, degrees: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (x + r * sin, y - r * cos)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Regular,
    Bold,
    Latin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn measure(size: f32, face: u32, text: *const u8, len: usize) -> f32;
}
#[cfg(not(target_arch = "wasm32"))]
unsafe fn measure(size: f32, _: u32, _: *const u8, len: usize) -> f32 {
    size * len as f32 / 3.
}

thread_local! {
    /// 描き置きを作り直す合図。拡大率が変わると増える。
    pub static EPOCH: Cell<u32> = const { Cell::new(0) };
    static NEXT: Cell<u32> = const { Cell::new(1) };
    static FREED: RefCell<Vec<u32>> = const { RefCell::new(vec![]) };
}

/// 描き置き。絵は JavaScript が `id` で持つ。
pub struct Layer<K>(Option<(K, u32, u32)>);

impl<K> Default for Layer<K> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K> Drop for Layer<K> {
    fn drop(&mut self) {
        if let Some((_, _, id)) = self.0 {
            FREED.with_borrow_mut(|f| f.push(id));
        }
    }
}

/// 命令の番号。`index.html` と揃える。
mod op {
    pub const RECT: u32 = 1;
    pub const POLYGON: u32 = 2;
    pub const PILLS: u32 = 3;
    pub const CIRCLE: u32 = 4;
    pub const ARC: u32 = 5;
    pub const LINES: u32 = 6;
    pub const TEXT: u32 = 7;
    pub const BANDS: u32 = 8;
    pub const BAKE: u32 = 9;
    pub const BAKED: u32 = 10;
    pub const BLIT: u32 = 11;
    pub const FREE: u32 = 12;
    pub const GLOW: u32 = 13;
    pub const BORDER: u32 = 14;
    pub const ZOOM: u32 = 15;
    pub const UNZOOM: u32 = 16;
}

#[derive(Default)]
pub struct Painter {
    pub ops: Vec<u32>,
    pub text: Vec<u8>,
}

impl Painter {
    pub fn begin(&mut self) {
        self.ops.clear();
        self.text.clear();
        for id in FREED.take() {
            self.ops.extend([op::FREE, id]);
        }
    }

    fn f(&mut self, list: &[f32]) {
        self.ops.extend(list.iter().map(|v| v.to_bits()));
    }

    fn points(&mut self, points: &[(f32, f32)]) {
        self.ops.push(points.len() as u32);
        for (x, y) in points {
            self.f(&[*x, *y]);
        }
    }

    pub fn visible(&self, _: Rect) -> bool {
        true
    }

    /// (x, y) を中心に `k` 倍にして描く。
    pub fn zoom(&mut self, (x, y): (f32, f32), k: f32, f: impl FnOnce(&mut Painter)) {
        self.ops.push(op::ZOOM);
        self.f(&[x, y, k]);
        f(self);
        self.ops.push(op::UNZOOM);
    }

    pub fn clip(&mut self, _: Rect, f: impl FnOnce(&mut Painter)) {
        f(self);
    }

    pub fn rect(&mut self, r: Rect, radius: f32, c: Rgba32) {
        self.ops.extend([op::RECT, c.0]);
        self.f(&[r.x, r.y, r.w, r.h, radius]);
    }

    pub fn bordered(&mut self, r: Rect, radius: f32, fill: Rgba32, width: f32, border: Rgba32) {
        self.rect(r, radius, fill);
        let half = width / 2.;
        self.ops.extend([op::BORDER, border.0]);
        self.f(&[r.x + half, r.y + half, r.w - width, r.h - width]);
        self.f(&[(radius - half).max(0.), width]);
    }

    pub fn polygon(&mut self, points: &[(f32, f32)], c: Rgba32) {
        self.ops.extend([op::POLYGON, c.0]);
        self.points(points);
    }

    pub fn pills(&mut self, parts: &[Rect], c: Rgba32) {
        self.ops.extend([op::PILLS, c.0, parts.len() as u32]);
        for r in parts {
            self.f(&[r.x, r.y, r.w, r.h]);
        }
    }

    pub fn circle(&mut self, x: f32, y: f32, r: f32, c: Rgba32) {
        self.ops.extend([op::CIRCLE, c.0]);
        self.f(&[x, y, r]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, x: f32, y: f32, r: f32, width: f32, from: f32, to: f32, c: Rgba32) {
        if to > from {
            self.ops.extend([op::ARC, c.0]);
            self.f(&[x, y, r, width]);
            self.f(&[(from - 90.).to_radians(), (to - 90.).to_radians()]);
        }
    }

    pub fn lines(&mut self, points: &[(f32, f32)], width: f32, c: Rgba32) {
        if points.len() > 1 {
            self.ops.extend([op::LINES, c.0, width.to_bits()]);
            self.points(points);
        }
    }

    pub fn measure(&self, size: f32, face: Face, text: &str) -> f32 {
        unsafe { measure(size, face as u32, text.as_ptr(), text.len()) }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        face: Face,
        align: Align,
        c: Rgba32,
        text: &str,
    ) -> f32 {
        let width = self.measure(size, face, text);
        let x = match align {
            Align::Left => x,
            Align::Center => x - width / 2.,
            Align::Right => x - width,
        };
        self.ops.extend([op::TEXT, c.0, face as u32]);
        self.ops.extend([self.text.len() as u32, text.len() as u32]);
        self.f(&[x, y + size * 0.7, size]);
        self.text.extend(text.as_bytes());
        width
    }

    pub fn bands(&mut self, r: Rect, top: u32, bottom: u32) {
        self.ops.extend([op::BANDS, color(top, 1.).0, color(bottom, 1.).0]);
        self.f(&[r.x, r.y, r.w, r.h]);
    }

    pub fn layer<K: PartialEq>(
        &mut self,
        layer: &mut Layer<K>,
        key: K,
        r: Rect,
        _opaque: bool,
        draw: impl FnOnce(&mut Painter),
    ) {
        let epoch = EPOCH.get();
        let id = match &layer.0 {
            Some((_, _, id)) => *id,
            None => {
                NEXT.set(NEXT.get() + 1);
                NEXT.get()
            }
        };
        if !matches!(&layer.0, Some((k, e, _)) if *k == key && *e == epoch) {
            self.ops.extend([op::BAKE, id]);
            self.f(&[r.x, r.y, r.w, r.h]);
            draw(self);
            self.ops.push(op::BAKED);
            layer.0 = Some((key, epoch, id));
        }
        self.ops.extend([op::BLIT, id]);
    }

    pub fn glow(&mut self, x: f32, y: f32, r: f32, blur: f32, hex: u32, alpha: f32) {
        self.ops.extend([op::GLOW, color(hex, alpha).0]);
        self.f(&[x, y, r, r + blur * 1.25]);
    }
}
