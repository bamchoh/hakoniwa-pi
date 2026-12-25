//! 1920×1080 の座標で描くための部品。実際の画面の大きさには `Painter` が合わせる。
//!
//! 図形と文字は raden で描く。描き置きした絵の転送だけは自前で行う。raden 2026.2.0 の
//! `blit_image_*` は、拡大や回転に備えて 1 画素ごとに座標を計算するため。
use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path as FilePath, PathBuf},
    rc::Rc,
};

use raden::{
    Circle, Context, Font, FontData, FontFace, Gradient, Image, Path, PipelineRuntime, PixelFormat,
    Point, Rgba32, StrokeCap, StrokeJoin,
};

pub const DESIGN_W: f32 = 1920.;
pub const DESIGN_H: f32 = 1080.;

/// 使い回す絵の合計がこの画素数を超えたら、作り直しに備えて捨てる。
const SPRITE_PIXELS: usize = 8_000_000;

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

/// 画面に収まる倍率と、中央に置くための余白。
pub fn fit(width: f32, height: f32) -> (f32, f32, f32) {
    let s = (width / DESIGN_W).min(height / DESIGN_H);
    (s, (width - DESIGN_W * s) / 2., (height - DESIGN_H * s) / 2.)
}

/// 0xRRGGBB と不透明度 (0..1) から色を作る。
pub fn color(hex: u32, alpha: f32) -> Rgba32 {
    Rgba32(((alpha.clamp(0., 1.) * 255.).round() as u32) << 24 | hex & 0xffffff)
}

/// 2 色を RGB で混ぜる。
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    [16, 8, 0].iter().fold(0, |out, shift| {
        let (x, y) = ((a >> shift & 255) as f32, (b >> shift & 255) as f32);
        out | (((x + (y - x) * t).round() as u32) << shift)
    })
}

/// 中心から `r` 離れた点。角度は度で、上が 0、時計回り。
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

type Sprites = HashMap<(String, [u32; 4]), Rc<Image>>;

/// フォントと、使い回す絵。
pub struct Fonts {
    faces: [FontFace; 3],
    sized: RefCell<HashMap<(Face, u32), Rc<Font>>>,
    sprites: RefCell<(Sprites, usize)>,
}

impl Fonts {
    /// 実行ファイルの横の `fonts/`、システムの順に探す。`HAKONIWA_FONTS` があればそこだけを使う。
    pub fn load() -> Result<Self, String> {
        if let Some(dir) = std::env::var_os("HAKONIWA_FONTS") {
            return Self::load_from(&[dir.into()]);
        }
        let mut dirs: Vec<PathBuf> = vec![];
        if let Ok(exe) = std::env::current_exe() {
            dirs.push(exe.with_file_name("fonts"));
        }
        for name in ["bizud-gothic", "dejavu"] {
            dirs.push(FilePath::new("/usr/share/fonts/truetype").join(name));
        }
        Self::load_from(&dirs)
    }

    pub fn load_from(dirs: &[PathBuf]) -> Result<Self, String> {
        let face = |file: &str| {
            let path = dirs.iter().map(|d| d.join(file)).find(|p| p.is_file());
            let path = path.ok_or_else(|| {
                let dirs: Vec<_> = dirs.iter().map(|d| d.display().to_string()).collect();
                format!("font {file} not found in: {}", dirs.join(", "))
            })?;
            FontData::from_file(&path)
                .and_then(|data| FontFace::from_data(&data, 0))
                .map_err(|error| format!("cannot use font {}: {error:?}", path.display()))
        };
        Ok(Self {
            faces: [
                face("BIZUDPGothic-Regular.ttf")?,
                face("BIZUDPGothic-Bold.ttf")?,
                face("DejaVuSans.ttf")?,
            ],
            sized: Default::default(),
            sprites: Default::default(),
        })
    }

    fn sized(&self, face: Face, size: f32) -> Rc<Font> {
        let mut sized = self.sized.borrow_mut();
        let new = || Rc::new(Font::from_face(&self.faces[face as usize], size as f64));
        sized
            .entry((face, size.to_bits()))
            .or_insert_with(new)
            .clone()
    }
}

/// 画素の範囲。右と下は含まない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelBox {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl PixelBox {
    pub fn intersect(self, o: Self) -> Self {
        Self {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }

    pub fn is_empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
}

/// 描き置きした絵。`key` か大きさが変わったときだけ描き直す。
pub struct Layer<K>(Option<(K, PixelBox, Image)>);

impl<K> Default for Layer<K> {
    fn default() -> Self {
        Self(None)
    }
}

pub struct Painter<'a> {
    image: &'a mut Image,
    rt: &'a mut PipelineRuntime,
    fonts: &'a Fonts,
    s: f32,
    ox: f32,
    oy: f32,
    clip: PixelBox,
}

impl<'a> Painter<'a> {
    pub fn new(image: &'a mut Image, rt: &'a mut PipelineRuntime, fonts: &'a Fonts) -> Self {
        let (s, ox, oy) = fit(image.width() as f32, image.height() as f32);
        // 余白を画素の境に揃え、1:1 の画面で線がにじまないようにする
        let clip = whole(image);
        Self {
            image,
            rt,
            fonts,
            s,
            ox: ox.round(),
            oy: oy.round(),
            clip,
        }
    }

    fn pt(&self, x: f32, y: f32) -> Point {
        Point::new((self.ox + x * self.s) as f64, (self.oy + y * self.s) as f64)
    }

    /// `r` を含む画素の範囲。
    pub fn pixels(&self, r: Rect) -> PixelBox {
        // 計算誤差で 1 画素広がらないように、わずかに内側で丸める
        let low = |o: f32, v: f32| (o + v * self.s + 0.002).floor() as i32;
        let high = |o: f32, v: f32| (o + v * self.s - 0.002).ceil() as i32;
        PixelBox {
            x0: low(self.ox, r.x),
            y0: low(self.oy, r.y),
            x1: high(self.ox, r.x + r.w),
            y1: high(self.oy, r.y + r.h),
        }
    }

    /// `r` の一部でも描く範囲に入っているか。
    pub fn visible(&self, r: Rect) -> bool {
        !self.pixels(r).intersect(self.clip).is_empty()
    }

    fn context(&mut self) -> Context<'_> {
        let c = self.clip;
        let mut context = Context::new(self.image, self.rt);
        let (w, h) = ((c.x1 - c.x0).max(0), (c.y1 - c.y0).max(0));
        context.clip_to_rect(&raden::Rect::new(
            c.x0 as f64,
            c.y0 as f64,
            w as f64,
            h as f64,
        ));
        context
    }

    fn fill(&mut self, bounds: Rect, path: &Path, c: Rgba32) {
        if self.visible(bounds) {
            let mut context = self.context();
            context.set_fill_style(c);
            context.fill_path(path);
        }
    }

    fn stroke(&mut self, path: &Path, width: f32, cap: StrokeCap, c: Rgba32) {
        let width = (width * self.s) as f64;
        let mut context = self.context();
        context.set_stroke_style(c);
        context.set_stroke_width(width);
        context.set_stroke_cap(cap);
        context.set_stroke_join(StrokeJoin::Round);
        context.stroke_path(path);
    }

    fn round_rect(&self, r: Rect, radius: f32) -> Path {
        let (a, b) = (self.pt(r.x, r.y), self.pt(r.x + r.w, r.y + r.h));
        let radius = (radius * self.s) as f64;
        let mut path = Path::new();
        if radius > 0. {
            path.add_round_rect(a.x, a.y, b.x - a.x, b.y - a.y, radius, radius);
        } else {
            path.add_polygon(&[a, Point::new(b.x, a.y), b, Point::new(a.x, b.y)]);
        }
        path
    }

    /// (x, y) を中心に `k` 倍にして描く。
    pub fn zoom(&mut self, (x, y): (f32, f32), k: f32, f: impl FnOnce(&mut Painter)) {
        let saved = (self.s, self.ox, self.oy);
        let (s, ox, oy) = saved;
        self.s = s * k;
        self.ox = ox + x * s * (1. - k);
        self.oy = oy + y * s * (1. - k);
        f(self);
        (self.s, self.ox, self.oy) = saved;
    }

    pub fn clip(&mut self, r: Rect, f: impl FnOnce(&mut Painter)) {
        let saved = self.clip;
        self.clip = saved.intersect(self.pixels(r));
        if !self.clip.is_empty() {
            f(self);
        }
        self.clip = saved;
    }

    pub fn rect(&mut self, r: Rect, radius: f32, c: Rgba32) {
        if !self.visible(r) {
            return;
        }
        let (a, b) = (self.pt(r.x, r.y), self.pt(r.x + r.w, r.y + r.h));
        let aligned = [a.x, a.y, b.x, b.y]
            .iter()
            .all(|v| (v - v.round()).abs() < 0.01);
        if radius == 0. && aligned {
            let (x, y) = (a.x.round(), a.y.round());
            let mut context = self.context();
            context.set_fill_style(c);
            context.fill_rect(&raden::Rect::new(x, y, b.x.round() - x, b.y.round() - y));
        } else {
            let path = self.round_rect(r, radius);
            self.fill(r, &path, c);
        }
    }

    /// 枠線は `r` の内側に描く。
    pub fn bordered(&mut self, r: Rect, radius: f32, fill: Rgba32, width: f32, border: Rgba32) {
        if !self.visible(r) {
            return;
        }
        self.rect(r, radius, fill);
        let half = width / 2.;
        let inner = rect(r.x + half, r.y + half, r.w - width, r.h - width);
        let path = self.round_rect(inner, radius - half);
        self.stroke(&path, width, StrokeCap::Butt, border);
    }

    /// 上から下へ色が変わる四角。
    pub fn gradient(&mut self, r: Rect, radius: f32, top: u32, bottom: u32) {
        if !self.visible(r) {
            return;
        }
        let path = self.round_rect(r, radius);
        self.gradient_path(&path, r.y, r.y + r.h, color(top, 1.), color(bottom, 1.));
    }

    fn gradient_path(&mut self, path: &Path, y0: f32, y1: f32, top: Rgba32, bottom: Rgba32) {
        let (a, b) = (self.pt(0., y0), self.pt(0., y1));
        let mut gradient = Gradient::new_linear(a.x, a.y, a.x, b.y);
        gradient.add_stop(0., top).add_stop(1., bottom);
        let mut context = self.context();
        context.set_fill_style_gradient(&gradient);
        context.fill_path(path);
    }

    /// 上から下へ薄くなる多角形。不透明度は `y0` から `y1` の間で変わる。
    #[allow(clippy::too_many_arguments)]
    pub fn fade_polygon(
        &mut self,
        points: &[(f32, f32)],
        y0: f32,
        y1: f32,
        hex: u32,
        from: f32,
        to: f32,
    ) {
        let path = self.polygon_path(points);
        self.gradient_path(&path, y0, y1, color(hex, from), color(hex, to));
    }

    fn polygon_path(&self, points: &[(f32, f32)]) -> Path {
        let points: Vec<_> = points.iter().map(|&(x, y)| self.pt(x, y)).collect();
        let mut path = Path::new();
        path.add_polygon(&points);
        path
    }

    pub fn polygon(&mut self, points: &[(f32, f32)], c: Rgba32) {
        let path = self.polygon_path(points);
        self.fill(bounds(points, 0.), &path, c);
    }

    /// 両端の丸い四角をつなげた 1 つの形。
    pub fn pills(&mut self, parts: &[Rect], c: Rgba32) {
        let mut path = Path::new();
        for r in parts {
            path.add_path(&self.round_rect(*r, r.w.min(r.h) / 2.));
        }
        let corners: Vec<_> = parts
            .iter()
            .flat_map(|r| [(r.x, r.y), (r.x + r.w, r.y + r.h)])
            .collect();
        self.fill(bounds(&corners, 0.), &path, c);
    }

    pub fn circle(&mut self, x: f32, y: f32, r: f32, c: Rgba32) {
        if self.visible(rect(x - r, y - r, r * 2., r * 2.)) {
            let (at, radius) = (self.pt(x, y), (r * self.s) as f64);
            let mut context = self.context();
            context.set_fill_style(c);
            context.fill_circle(&Circle::new(at.x, at.y, radius));
        }
    }

    /// 両端の丸い円弧の帯。角度は度で、上が 0、時計回り。
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, x: f32, y: f32, r: f32, width: f32, from: f32, to: f32, c: Rgba32) {
        let reach = r + width / 2. + 1.;
        if to <= from || !self.visible(rect(x - reach, y - reach, reach * 2., reach * 2.)) {
            return;
        }
        let (at, radius) = (self.pt(x, y), (r * self.s) as f64);
        let (start, sweep) = (
            (from - 90.).to_radians() as f64,
            (to - from).to_radians() as f64,
        );
        let mut path = Path::new();
        path.arc_to(at.x, at.y, radius, radius, start, sweep, true);
        self.stroke(&path, width, StrokeCap::Round, c);
    }

    /// 角の丸い折れ線。
    pub fn lines(&mut self, points: &[(f32, f32)], width: f32, c: Rgba32) {
        if points.len() < 2 || !self.visible(bounds(points, width)) {
            return;
        }
        let points: Vec<_> = points.iter().map(|&(x, y)| self.pt(x, y)).collect();
        let mut path = Path::new();
        path.add_polyline(&points);
        self.stroke(&path, width, StrokeCap::Butt, c);
    }

    pub fn measure(&self, size: f32, face: Face, text: &str) -> f32 {
        let font = self.fonts.sized(face, size * self.s);
        font.measure_text(text).advance as f32 / self.s
    }

    /// 文字を描き、幅を返す。`y` は行の上端、行の高さは文字の 1.4 倍。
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
        let font = self.fonts.sized(face, size * self.s);
        let width = self.measure(size, face, text);
        let x = match align {
            Align::Left => x,
            Align::Center => x - width / 2.,
            Align::Right => x - width,
        };
        if self.visible(rect(x - size * 0.2, y, width + size * 0.4, size * 1.4)) {
            // raden の descent は下向きが負
            let (ascent, descent) = (font.ascent(), -font.descent());
            let at = self.pt(x, y);
            let line = (size * 1.4 * self.s) as f64;
            let baseline = at.y + (line - ascent - descent) / 2. + ascent;
            let mut context = self.context();
            context.set_fill_style(c);
            context.fill_text(at.x, baseline, &font, text);
        }
        width
    }

    /// 縦のグラデーションを単色の帯に分けて塗る。帯の数は色の段数で決まる。
    ///
    /// 広い面では raden のグラデーションの 8 倍ほど速い。
    pub fn bands(&mut self, r: Rect, top: u32, bottom: u32) {
        if !self.visible(r) {
            return;
        }
        let gap = |shift: u32| (top >> shift & 255).abs_diff(bottom >> shift & 255);
        let steps = gap(0).max(gap(8)).max(gap(16)) as f32;
        let steps = steps.min(r.h / 2.).max(1.) as usize;
        let (a, b) = (self.pt(r.x, r.y), self.pt(r.x + r.w, r.y + r.h));
        let (x0, x1, y0, y1) = (a.x.round(), b.x.round(), a.y.round(), b.y.round());
        let mut context = self.context();
        for i in 0..steps {
            let edge = |i: usize| (y0 + (y1 - y0) * i as f64 / steps as f64).round();
            context.set_fill_style(color(mix(top, bottom, (i as f32 + 0.5) / steps as f32), 1.));
            context.fill_rect(&raden::Rect::new(
                x0,
                edge(i),
                x1 - x0,
                edge(i + 1) - edge(i),
            ));
        }
    }

    /// `key` が前と同じなら描き置きを写し、違えば `draw` で描き直す。
    ///
    /// `draw` の中でも画面と同じ座標を使う。`opaque` なら下の絵を隠すものとして写す。
    pub fn layer<K: PartialEq>(
        &mut self,
        layer: &mut Layer<K>,
        key: K,
        r: Rect,
        opaque: bool,
        draw: impl FnOnce(&mut Painter),
    ) {
        let place = self.pixels(r);
        if place.intersect(self.clip).is_empty() {
            return;
        }
        if !matches!(&layer.0, Some((k, a, _)) if *k == key && *a == place) {
            let image = self.bake(place, draw);
            layer.0 = Some((key, place, image));
        }
        if let Some((_, _, image)) = &layer.0 {
            self.copy(image, place.x0, place.y0, opaque);
        }
    }

    /// 横に動く描き置き。`r` の位置で描き、右へ `dx` だけずらして写す。
    pub fn moving_layer<K: PartialEq>(
        &mut self,
        layer: &mut Layer<K>,
        key: K,
        r: Rect,
        dx: f32,
        draw: impl FnOnce(&mut Painter),
    ) {
        let area = self.pixels(r);
        let shift = (dx * self.s).round() as i32;
        let place = PixelBox {
            x0: area.x0 + shift,
            x1: area.x1 + shift,
            ..area
        };
        if place.intersect(self.clip).is_empty() {
            return;
        }
        if !matches!(&layer.0, Some((k, a, _)) if *k == key && *a == area) {
            layer.0 = Some((key, area, self.bake(area, draw)));
        }
        if let Some((_, _, image)) = &layer.0 {
            self.copy(image, place.x0, place.y0, false);
        }
    }

    /// 画面の `area` にあたる部分だけの絵を作る。
    fn bake(&mut self, area: PixelBox, draw: impl FnOnce(&mut Painter)) -> Image {
        let (w, h) = ((area.x1 - area.x0) as u32, (area.y1 - area.y0) as u32);
        let mut image = Image::new(w, h, PixelFormat::Prgb32);
        let clip = whole(&image);
        draw(&mut Painter {
            image: &mut image,
            rt: self.rt,
            fonts: self.fonts,
            s: self.s,
            ox: self.ox - area.x0 as f32,
            oy: self.oy - area.y0 as f32,
            clip,
        });
        image
    }

    /// 描き置きした絵を、画面の画素 (x, y) を左上にして写す。
    pub fn copy(&mut self, src: &Image, x: i32, y: i32, opaque: bool) {
        let whole = PixelBox {
            x0: x,
            y0: y,
            x1: x + src.width() as i32,
            y1: y + src.height() as i32,
        };
        let area = whole.intersect(self.clip);
        if area.is_empty() {
            return;
        }
        let (from, to) = (src.stride(), self.image.stride());
        let bytes = (area.x1 - area.x0) as usize * 4;
        let target = self.image.data_mut();
        for row in area.y0..area.y1 {
            let s = (row - y) as usize * from + (area.x0 - x) as usize * 4;
            let d = row as usize * to + area.x0 as usize * 4;
            let (s, d) = (&src.data()[s..s + bytes], &mut target[d..d + bytes]);
            if opaque {
                d.copy_from_slice(s);
            } else {
                blend(d, s);
            }
        }
    }

    /// 円の周りに光をにじませる。
    pub fn glow(&mut self, x: f32, y: f32, r: f32, blur: f32, hex: u32, alpha: f32) {
        let alpha = (alpha.clamp(0., 1.) * 16.).round() as u32;
        if alpha == 0 {
            return;
        }
        let reach = r + blur * 1.25;
        let core = r / reach;
        // 時刻で変わる色でも枚数が増えすぎないように、色を粗くまとめる
        let hex = hex & 0xf0f0f0 | 0x080808;
        let key = format!("glow {hex} {alpha} {reach} {core}");
        self.sprite(
            key,
            rect(x - reach, y - reach, reach * 2., reach * 2.),
            |x, y| {
                let distance = x.hypot(y) * 2.;
                let fade = 1. - ((distance - core) / (1. - core).max(0.01)).clamp(0., 1.);
                (hex, fade * fade * 0.7 * alpha as f32 / 16.)
            },
        );
    }

    /// 画素ごとに作る小さな絵。一度だけ作り、以後は使い回す。
    ///
    /// `pixel` は中心を原点とする -0.5..0.5 の位置から、色と不透明度を返す。
    /// 小さい絵は 1/4 画素きざみの位置ごとに作り、ゆっくり動いてもがたつかせない。
    pub fn sprite(&mut self, key: String, r: Rect, pixel: impl Fn(f32, f32) -> (u32, f32)) {
        if !self.visible(r) {
            return;
        }
        let at = self.pt(r.x, r.y);
        let (w, h) = (r.w * self.s, r.h * self.s);
        let steps = if w * h <= 1024. { 4. } else { 1. };
        let place = |v: f64| {
            let v = (v as f32 * steps).round() / steps;
            (v.floor(), ((v - v.floor()) * steps) as u8)
        };
        let ((x, fx), (y, fy)) = (place(at.x), place(at.y));
        let fonts = self.fonts;
        let mut cache = fonts.sprites.borrow_mut();
        let (sprites, used) = &mut *cache;
        let key = (key, [fx as u32, fy as u32, w.to_bits(), h.to_bits()]);
        if !sprites.contains_key(&key) {
            let (columns, rows) = (w.ceil() as u32 + 1, h.ceil() as u32 + 1);
            let size = (columns * rows) as usize;
            if *used + size > SPRITE_PIXELS {
                sprites.clear();
                *used = 0;
            }
            *used += size;
            let mut image = Image::new(columns, rows, PixelFormat::Prgb32);
            for (i, out) in image
                .data_mut()
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .enumerate()
            {
                let (px, py) = (i as u32 % columns, i as u32 / columns);
                let u = (px as f32 + 0.5 - fx as f32 / steps) / w - 0.5;
                let v = (py as f32 + 0.5 - fy as f32 / steps) / h - 0.5;
                if u.abs() <= 0.5 && v.abs() <= 0.5 {
                    let (hex, alpha) = pixel(u, v);
                    *out = color(hex, alpha).to_prgb32().to_le_bytes();
                }
            }
            sprites.insert(key.clone(), Rc::new(image));
        }
        let image = sprites[&key].clone();
        drop(cache);
        self.copy(&image, x as i32, y as i32, false);
    }
}

fn whole(image: &Image) -> PixelBox {
    PixelBox {
        x0: 0,
        y0: 0,
        x1: image.width() as i32,
        y1: image.height() as i32,
    }
}

fn bounds(points: &[(f32, f32)], margin: f32) -> Rect {
    let start = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let (x0, y0, x1, y1) = points.iter().fold(start, |b, p| {
        (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
    });
    rect(
        x0 - margin,
        y0 - margin,
        x1 - x0 + margin * 2.,
        y1 - y0 + margin * 2.,
    )
}

/// 乗算済みの色を重ねる。計算は raden と同じ 1/256 の近似。
fn blend(target: &mut [u8], source: &[u8]) {
    let (target, source) = (target.as_chunks_mut::<4>().0, source.as_chunks::<4>().0);
    for (d, s) in target.iter_mut().zip(source) {
        let s = u32::from_le_bytes(*s);
        let old = u32::from_le_bytes(*d);
        let keep = 256 - (s >> 24);
        let even = (((old & 0xff00ff) * keep) >> 8) & 0xff00ff;
        let odd = (((old >> 8) & 0xff00ff) * keep) & 0xff00ff00;
        *d = s.wrapping_add(even | odd).to_le_bytes();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BACK: u32 = 0xff000000;

    fn canvas(w: u32, h: u32, f: impl FnOnce(&mut Painter)) -> Image {
        let mut image = Image::new(w, h, PixelFormat::Prgb32);
        let mut rt = PipelineRuntime::new();
        let fonts = Fonts::load().unwrap();
        let mut p = Painter::new(&mut image, &mut rt, &fonts);
        p.rect(rect(0., 0., DESIGN_W, DESIGN_H), 0., color(0, 1.));
        f(&mut p);
        image
    }

    fn at(image: &Image, x: usize, y: usize) -> u32 {
        let o = y * image.stride() + x * 4;
        u32::from_le_bytes(image.data()[o..o + 4].try_into().unwrap())
    }

    /// 背景から変わった画素の範囲 (左, 上, 右, 下)。右と下は含まない。
    fn changed(image: &Image) -> (usize, usize, usize, usize) {
        let mut b = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..image.height() as usize {
            for x in 0..image.width() as usize {
                if at(image, x, y) & 0xffffff != BACK & 0xffffff {
                    b = (b.0.min(x), b.1.min(y), b.2.max(x + 1), b.3.max(y + 1));
                }
            }
        }
        b
    }

    #[test]
    fn fit_centers() {
        let (s, x, y) = fit(1280., 1024.);
        assert!((s - 2. / 3.).abs() < 1e-4);
        assert!(x.abs() < 1e-3 && (y - 152.).abs() < 1e-3, "{x} {y}");
    }

    #[test]
    fn rect_is_exact() {
        let image = canvas(1920, 1080, |p| {
            p.rect(rect(10., 10., 20., 20.), 0., color(0xff0000, 1.))
        });
        assert_eq!(changed(&image), (10, 10, 30, 30));
        assert_eq!(at(&image, 10, 10) & 0xffffff, 0xff0000);
        assert_eq!(at(&image, 29, 29) & 0xffffff, 0xff0000);
    }

    #[test]
    fn clip_limits_drawing() {
        let image = canvas(1920, 1080, |p| {
            p.clip(rect(100., 100., 50., 50.), |p| {
                p.circle(100., 100., 40., color(0xffffff, 1.))
            });
        });
        let (x0, y0, x1, y1) = changed(&image);
        assert!(
            (x0, y0) == (100, 100) && x1 <= 141 && y1 <= 141,
            "{x1} {y1}"
        );
    }

    #[test]
    fn text_uses_line_box() {
        let mut width = 0.;
        let image = canvas(1920, 1080, |p| {
            width = p.text(
                200.,
                100.,
                48.,
                Face::Regular,
                Align::Left,
                color(0xffffff, 1.),
                "日本語",
            );
        });
        let (_, y0, _, y1) = changed(&image);
        assert!(width > 100., "{width}");
        assert!(y0 >= 100 && y1 <= 168 && y1 > y0, "{y0}..{y1}");
    }

    #[test]
    fn text_aligns_right() {
        let image = canvas(1920, 1080, |p| {
            p.text(
                500.,
                100.,
                40.,
                Face::Bold,
                Align::Right,
                color(0xffffff, 1.),
                "363 kW",
            );
        });
        let (x0, _, x1, _) = changed(&image);
        assert!(x1 <= 501 && x1 > 490 && x0 > 300, "{x0}..{x1}");
    }

    #[test]
    fn missing_font_names_paths() {
        let error = Fonts::load_from(&["/no/such/fonts".into()]).err().unwrap();
        assert!(error.contains("/no/such/fonts"), "{error}");
    }

    #[test]
    fn layer_redraws_only_on_new_key() {
        let (mut layer, mut count) = (Layer::default(), 0);
        canvas(1920, 1080, |p| {
            for key in [1, 1, 2] {
                p.layer(&mut layer, key, rect(0., 0., 50., 50.), true, |_| {
                    count += 1
                });
            }
        });
        assert_eq!(count, 2);
    }

    #[test]
    fn layer_looks_like_direct_drawing() {
        // 画面の倍率が半端でも、描き置きと直接の描画が同じになる
        let art = |p: &mut Painter| {
            p.rect(rect(100., 100., 300., 200.), 0., color(0x203040, 1.));
            p.circle(210.3, 190.7, 55.5, color(0x4dd0e1, 1.));
            p.text(
                120.,
                110.,
                30.,
                Face::Regular,
                Align::Left,
                color(0xffffff, 1.),
                "蓄電池 58%",
            );
        };
        let direct = canvas(1366, 768, art);
        let mut layer = Layer::default();
        let layered = canvas(1366, 768, |p| {
            p.layer(&mut layer, 0, rect(100., 100., 300., 200.), false, art)
        });
        for (a, b) in direct.data().iter().zip(layered.data()) {
            assert!(a.abs_diff(*b) <= 2, "{a} {b}");
        }
        assert_ne!(changed(&layered).2, 0);
    }

    #[test]
    fn sprites_follow_the_screen_size() {
        // 窓は小さく開いてから画面の大きさに変わる。前の大きさの絵を使い回さない
        let fonts = Fonts::load().unwrap();
        let mut rt = PipelineRuntime::new();
        let mut last = None;
        for (w, h) in [(1280, 720), (1920, 1080)] {
            let mut image = Image::new(w, h, PixelFormat::Prgb32);
            let mut p = Painter::new(&mut image, &mut rt, &fonts);
            p.rect(rect(0., 0., DESIGN_W, DESIGN_H), 0., color(0, 1.));
            p.glow(900., 500., 60., 30., 0xffffff, 1.);
            last = Some(changed(&image));
        }
        let (x0, y0, x1, y1) = last.unwrap();
        let center = ((x0 + x1) / 2, (y0 + y1) / 2);
        assert!(
            center.0.abs_diff(900) <= 1 && center.1.abs_diff(500) <= 1,
            "{center:?}"
        );
    }
}
