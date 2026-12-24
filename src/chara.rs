//! 住人の絵。足もとの位置を原点にして、図形だけで描く。
use crate::{
    costume,
    paint::{Align, Face, Painter, Rect, color, mix, rect},
    season::Festival,
    villager::{Action, Gear, Villager, Who},
    world::World,
};

/// 絵を決めるものすべて。同じ値なら同じ絵になる。
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub who: Who,
    pub x: f32,
    pub y: f32,
    pub action: Action,
    beat: u8,
    blink: bool,
    left: bool,
    gear: Gear,
    festival: Option<Festival>,
}

/// 1 周期のコマ数。
const BEATS: u8 = 24;

/// 光の色。昼は白、夜は青。
pub type Light = [f32; 3];

/// `hex` に光を当てた色。
pub fn lit(hex: u32, light: Light) -> u32 {
    let part = |shift: u32, by: f32| (((hex >> shift & 255) as f32 * by) as u32).min(255) << shift;
    part(16, light[0]) | part(8, light[1]) | part(0, light[2])
}

/// 中心と半径から作る楕円。
pub fn ellipse(x: f32, y: f32, rx: f32, ry: f32) -> Vec<(f32, f32)> {
    (0..32)
        .map(|i| (i as f32 / 32. * std::f32::consts::TAU).sin_cos())
        .map(|(s, c)| (x + c * rx, y + s * ry))
        .collect()
}

struct Look {
    fur: u32,
    pale: u32,
    accent: u32,
}

fn look(who: Who) -> Look {
    let (fur, pale, accent) = match who {
        Who::Mochi => (0xb98a5e, 0xf2e2c4, 0xe27d60),
        Who::Sora => (0xfaf3ee, 0xffffff, 0x6fb7e0),
        Who::Tsumugi => (0xf0b25e, 0xfff3df, 0x8a6fc0),
        Who::Nami => (0x4f7099, 0xffffff, 0xf2c14e),
    };
    Look { fur, pale, accent }
}

/// 釣り糸の先。住人の足もとからの差。
fn float(who: Who) -> (f32, f32) {
    [(135., 28.), (190., -8.), (125., 8.), (105., -30.)][who as usize]
}

impl Pose {
    pub fn new(v: &Villager, seconds: f64) -> Self {
        let walking = v.action == Action::Walk && v.thinking == 0.;
        let speed = if walking { 30. } else { 8. };
        // 4 匹がそろって動かないように、少しずつずらす
        let beat = seconds * speed + v.who as usize as f64 * 7.;
        let blink = ((seconds * 8.) as u64 + v.who as u64 * 11) % 37 < 1;
        // 立ち止まって考えるときは、足を止める
        let action = if v.action == Action::Walk && !walking {
            Action::Idle
        } else {
            v.action
        };
        Self {
            who: v.who,
            x: (v.pos.0 * 2.).round() / 2.,
            y: (v.pos.1 * 2.).round() / 2.,
            action,
            beat: (beat as u64 % u64::from(BEATS)) as u8,
            blink,
            left: v.facing_left,
            gear: Gear::None,
            festival: None,
        }
    }

    /// 雨具と、行事の衣装を身に付ける。
    pub fn dress(mut self, gear: Gear, festival: Option<Festival>) -> Self {
        // カッパのフードをかぶるときは、衣装をぬぐ
        (self.gear, self.festival) = (gear, festival.filter(|_| gear != Gear::Raincoat));
        self
    }

    /// 絵がはみ出さない範囲。
    pub fn bounds(&self) -> Rect {
        let (x, y) = (self.x, self.y);
        match self.action {
            Action::Fish => rect(x - 64., y - 170., 272., 226.),
            Action::Nap => rect(x - 64., y - 170., 150., 184.),
            _ if self.gear == Gear::Umbrella => rect(x - 78., y - 190., 156., 204.),
            _ => rect(x - 64., y - 170., 134., 184.),
        }
    }

    /// -1〜1 のゆっくりした揺れ。
    fn sway(&self) -> f32 {
        (f32::from(self.beat) / f32::from(BEATS) * std::f32::consts::TAU).sin()
    }

    pub fn draw(&self, p: &mut Painter, light: Light) {
        let Look { fur, pale, accent } = look(self.who);
        let c = |hex: u32| color(lit(hex, light), 1.);
        let dark = |hex: u32| color(lit(mix(hex, 0x3a2c28, 0.18), light), 1.);
        let ink = c(0x4a3a38);
        let coat = self.gear == Gear::Raincoat;
        // カッパは耳の形のフードまで、その子の色
        let cover = if coat { accent } else { fur };
        let sway = self.sway();
        let walk = self.action == Action::Walk;
        let nap = matches!(self.action, Action::Nap | Action::Sleep);
        let side = if self.left { -1. } else { 1. };
        let hop = if walk { sway.abs() * 7. } else { 0. };
        // 息をするように、ほんの少し伸び縮みする
        let breath = if walk { 0. } else { sway * 1.2 };
        let (x, ground) = (self.x, self.y);
        let y = ground - hop;
        let sink = if nap { 12. } else { 0. };
        let head = y - 68. - breath + sink;

        p.polygon(
            &ellipse(x, ground, 34. - hop, 9. - hop * 0.3),
            color(0x1c2430, 0.2),
        );

        let umbrella = self.gear == Gear::Umbrella;
        let canopy = (x - side * 8., head - 37.);
        if umbrella {
            let hand = (x - side * 27., y - 16.);
            p.lines(&[hand, (canopy.0, canopy.1 - 40.)], 4., c(0x8a6a50));
        }

        // しっぽ
        match self.who {
            Who::Tsumugi => {
                let tip = 6. * sway;
                let line: Vec<_> = (0..=8)
                    .map(|i| i as f32 / 8.)
                    .map(|t| (x - side * (20. + 28. * t), y - 14. - 34. * t * t + tip * t))
                    .collect();
                p.lines(&line, 9., dark(fur));
            }
            Who::Sora => p.circle(x - side * 26., y - 16., 9., c(0xffffff)),
            Who::Mochi => p.circle(x - side * 27., y - 17., 6., dark(fur)),
            Who::Nami => {}
        }

        // 足
        let step = if walk { sway * 5. } else { 0. };
        let foot = if self.who == Who::Nami {
            c(0xf0a04a)
        } else {
            dark(fur)
        };
        for (dx, lift) in [(-13., step.max(0.)), (13., (-step).max(0.))] {
            p.polygon(&ellipse(x + dx + side * 2., y - 4. - lift, 11., 6.5), foot);
        }

        // 体
        let wide = if self.who == Who::Mochi { 31. } else { 27. };
        p.polygon(&ellipse(x, y - 27. + sink * 0.4, wide, 25.), c(cover));
        if coat {
            p.pills(
                &[rect(x - wide - 1., y - 13., wide * 2. + 2., 8.)],
                dark(accent),
            );
            for dy in [35., 22.] {
                p.circle(x + side * 3., y - dy, 2.8, c(0xffffff));
            }
        } else {
            p.polygon(
                &ellipse(x + side * 3., y - 23. + sink * 0.4, wide * 0.64, 18.),
                c(pale),
            );
        }

        // 耳
        for dx in [-1., 1.] {
            match self.who {
                Who::Mochi => {
                    p.circle(x + dx * 27., head - 25., 12., c(cover));
                    p.circle(x + dx * 27., head - 24., 6.5, c(0xe9b99a));
                }
                Who::Sora => {
                    let tilt = dx * 6. + if walk { -side * 3. } else { sway };
                    let ear = |rx: f32, ry: f32| -> Vec<_> {
                        ellipse(0., 0., rx, ry)
                            .into_iter()
                            .map(|(ex, ey)| {
                                let lean = tilt * (0.4 - ey / 60.);
                                (x + dx * 15. + ex + lean, head - 48. + ey)
                            })
                            .collect()
                    };
                    p.polygon(&ear(10., 30.), c(cover));
                    p.polygon(&ear(5., 21.), c(0xf5b9bd));
                }
                Who::Tsumugi => {
                    let ear = |s: f32| {
                        [
                            (x + dx * (34. - 6. * (1. - s)), head - 8.),
                            (x + dx * (30. - 2. * (1. - s)), head - 24. - 20. * s),
                            (x + dx * (8. + 5. * (1. - s)), head - 25.),
                        ]
                    };
                    p.polygon(&ear(1.), c(cover));
                    p.polygon(&ear(0.45), c(0xf3a9a0));
                }
                Who::Nami => {}
            }
        }

        // 頭
        p.polygon(&ellipse(x, head, 37., 32.), c(cover));
        let look = side * 6.;
        if coat {
            p.polygon(&ellipse(x + look * 0.6, head + 4., 32., 26.), c(fur));
        }
        match self.who {
            Who::Nami => {
                for dx in [-12., 12.] {
                    p.polygon(&ellipse(x + look + dx, head + 3., 18., 21.), c(pale));
                }
                p.polygon(&ellipse(x + look, head + 12., 22., 15.), c(pale));
            }
            Who::Tsumugi => {
                for (dx, w) in if coat {
                    [].as_slice()
                } else {
                    &[(-10., 4.), (0., 5.), (10., 4.)]
                } {
                    let (dx, w): (f32, f32) = (*dx, *w);
                    let top = head - 31. + f32::abs(dx) * 0.2;
                    p.polygon(&ellipse(x + dx, top + 8., w * 0.55, 8.), dark(0xd98b3a));
                }
                p.polygon(&ellipse(x + look, head + 12., 17., 12.), c(pale));
            }
            Who::Mochi => p.polygon(&ellipse(x + look, head + 11., 17., 13.), c(pale)),
            Who::Sora => {}
        }

        // 顔
        for dx in [-15., 15.] {
            let (ex, ey) = (x + look + dx, head + 1.);
            if nap || self.blink {
                p.lines(&[(ex - 5., ey), (ex, ey + 2.5), (ex + 5., ey)], 2.6, ink);
            } else {
                p.polygon(&ellipse(ex, ey, 4., 5.2), ink);
                p.circle(ex + 1.3, ey - 1.8, 1.5, c(0xffffff));
            }
            p.polygon(
                &ellipse(ex + dx * 0.36, ey + 10., 5.5, 3.5),
                color(lit(0xf08a8a, light), 0.55),
            );
        }
        let (nx, ny) = (x + look, head + 9.);
        if self.who == Who::Nami {
            p.polygon(
                &[(nx - 8., ny - 2.), (nx + 8., ny - 2.), (nx, ny + 8.)],
                c(0xf0a04a),
            );
        } else {
            let nose = if self.who == Who::Mochi {
                0x5a4038
            } else {
                0xe58a8a
            };
            p.polygon(&ellipse(nx, ny - 2., 4., 3.), c(nose));
            let talking = matches!(self.action, Action::Chat(_) | Action::Eat);
            if talking && (self.beat / 4).is_multiple_of(2) {
                p.polygon(&ellipse(nx, ny + 6., 4.5, 4.), c(0xb8555a));
            } else {
                let mouth = [
                    (nx - 6., ny + 3.),
                    (nx - 3., ny + 5.5),
                    (nx, ny + 3.),
                    (nx + 3., ny + 5.5),
                    (nx + 6., ny + 3.),
                ];
                p.lines(&mouth, 2., ink);
            }
        }

        // 首に巻いた布
        if !coat {
            p.pills(&[rect(x - 20., head + 26., 40., 9.)], c(accent));
            p.polygon(&ellipse(x - side * 13., head + 37., 5., 8.), c(accent));
        }
        if let Some(festival) = self.festival {
            costume::draw(festival, self.who, p, light, (x, head, side));
        }

        self.arms(p, light, (x, y, head, side));
        if umbrella {
            canopy_over(p, canopy, accent, light);
        }
    }

    /// 腕と、手に持つ物。
    fn arms(&self, p: &mut Painter, light: Light, (x, y, head, side): (f32, f32, f32, f32)) {
        let c = |hex: u32| color(lit(hex, light), 1.);
        let Look { fur, accent, .. } = look(self.who);
        let sleeve = if self.gear == Gear::Raincoat {
            accent
        } else {
            fur
        };
        let arm = c(mix(sleeve, 0x3a2c28, 0.08));
        let sway = self.sway();
        let hand = |p: &mut Painter, dx: f32, dy: f32| {
            p.polygon(&ellipse(x + dx, y + dy, 8., 9.), arm);
        };
        match self.action {
            Action::Fish => {
                let (fx, fy) = float(self.who);
                let bob = sway * 1.5;
                let (tip, end) = ((x + fx - 18., y - 96.), (x + fx, y + fy + bob));
                let line: Vec<_> = (0..=10)
                    .map(|i| i as f32 / 10.)
                    .map(|t| {
                        let sag = 14. * t * (1. - t);
                        (
                            tip.0 + (end.0 - tip.0) * t + sag,
                            tip.1 + (end.1 - tip.1) * t,
                        )
                    })
                    .collect();
                p.lines(&line, 1.4, color(lit(0xffffff, light), 0.8));
                p.lines(&[(x + 20., y - 30.), tip], 4., c(0x9a6b42));
                p.arc(
                    end.0,
                    end.1 + 3.,
                    10.,
                    1.6,
                    90.,
                    270.,
                    color(0xffffff, 0.45),
                );
                p.circle(end.0, end.1, 5., c(0xf25f4c));
                p.circle(end.0, end.1 + 2.5, 3.4, c(0xffffff));
                hand(p, 20., -30.);
                hand(p, 8., -24.);
            }
            Action::Farm => {
                // じょうろを傾けて水をまく
                let (cx, cy) = (x + side * 36., y - 36. + sway * 2.);
                for i in 0..4u8 {
                    let t = f32::from((self.beat + i * 6) % BEATS) / f32::from(BEATS);
                    let drop = (cx + side * (14. + 8. * t), cy + 2. + 34. * t);
                    p.circle(
                        drop.0,
                        drop.1,
                        2.2,
                        color(lit(0x9fd8f5, light), 0.9 - 0.6 * t),
                    );
                }
                p.lines(&[(cx, cy), (cx + side * 15., cy - 4.)], 5., c(0x5fa8a0));
                p.rect(rect(cx - 10., cy - 10., 20., 18.), 5., c(0x6fbfb5));
                hand(p, side * 25., -30.);
                hand(p, -side * 24., -24.);
            }
            Action::Eat => {
                let up = if self.beat < BEATS / 2 { 8. } else { 0. };
                let (cx, cy) = (x + side * 12., head + 30. - up);
                p.polygon(&ellipse(cx, cy, 13., 10.), c(0xe0a35c));
                p.polygon(&ellipse(cx, cy - 3., 10., 5.), c(0xf5d6a0));
                hand(p, side * 22., cy - y + 4.);
                hand(p, -side * 6., cy - y + 6.);
            }
            Action::Nap | Action::Sleep => {
                hand(p, -14., -14.);
                hand(p, 14., -14.);
                zzz(p, x + 36., head - 34., self.beat, light);
            }
            Action::Sunbathe => {
                hand(p, -30., -34. + sway);
                hand(p, 30., -34. - sway);
                p.pills(&[rect(x - 7., head - 27., 16., 4.)], c(0x86c06c));
                p.polygon(&ellipse(x + 4., head - 32., 8., 5.), c(0x86c06c));
            }
            Action::Walk => {
                hand(p, -26. + sway * 4., -28.);
                hand(p, 26. + sway * 4., -28.);
            }
            Action::Chat(_) => {
                hand(p, side * 28., -38. - sway * 5.);
                hand(p, -side * 24., -24.);
            }
            Action::Idle => {
                hand(p, -25., -24.);
                hand(p, 25., -24.);
            }
        }
    }
}

/// 顔と衣装の見える、すきとおった傘。
fn canopy_over(p: &mut Painter, (x, y): (f32, f32), accent: u32, light: Light) {
    let top = y - 40.;
    let mut dome: Vec<_> = (0..=20)
        .map(|i| (i as f32 * 9.).to_radians().sin_cos())
        .map(|(s, k)| (x - k * 62., y - s * 40.))
        .collect();
    for i in (0..4).rev() {
        // ふちは、骨の間で少し上がる
        let left = x - 62. + i as f32 * 31.;
        dome.extend([(left + 23., y - 5.), (left + 8., y - 5.), (left, y)]);
    }
    p.polygon(&dome, color(lit(mix(accent, 0xffffff, 0.35), light), 0.5));
    let line = color(lit(accent, light), 0.95);
    for end in [-31., 0., 31.] {
        let rib: Vec<_> = (0..=8)
            .map(|i| i as f32 / 8.)
            .map(|t| {
                (
                    x + end * (t * 1.57).sin(),
                    top + 40. * (1. - (t * 1.57).cos()),
                )
            })
            .collect();
        p.lines(&rib, 1.8, line);
    }
    let edge: Vec<_> = dome[..=20].to_vec();
    p.lines(&edge, 3.4, line);
    p.lines(&[(x, top - 7.), (x, top)], 4., c_dark(accent, light));
}

fn c_dark(hex: u32, light: Light) -> raden::Rgba32 {
    color(lit(mix(hex, 0x3a2c28, 0.4), light), 1.)
}

/// 寝息の z。
pub fn zzz(p: &mut Painter, x: f32, y: f32, beat: u8, light: Light) {
    for i in 0..3u8 {
        let t = f32::from((beat + i * 8) % BEATS) / f32::from(BEATS);
        let alpha = (t * 4.).min((1. - t) * 2.).clamp(0., 1.) * 0.9;
        let (cx, cy, s) = (x + 24. * t, y - 26. * t, 4. + 4. * t);
        let z = [
            (cx - s, cy - s),
            (cx + s, cy - s),
            (cx - s, cy + s),
            (cx + s, cy + s),
        ];
        p.lines(
            &z,
            2.4,
            color(lit(0xffffff, light.map(|v| v.max(0.8))), alpha),
        );
    }
}

/// クリックした所にいる住人。重なっていれば手前。
pub fn hit(world: &World, x: f32, y: f32) -> Option<Who> {
    let near = |v: &&Villager| {
        let (vx, vy) = v.pos;
        let r = if v.indoors() {
            // 家の中の子は、家をクリックする
            rect(vx - 95., vy - 225., 190., 225.)
        } else {
            rect(vx - 46., vy - 115., 92., 122.)
        };
        r.contains(x, y)
    };
    let found = world.villagers.iter().filter(near);
    found
        .max_by(|a, b| {
            b.indoors()
                .cmp(&a.indoors())
                .then(a.pos.1.total_cmp(&b.pos.1))
        })
        .map(|v| v.who)
}

/// 吹き出し 1 つの絵を決めるもの。
#[derive(Clone, Debug, PartialEq)]
pub struct Bubbles {
    pub who: Who,
    lines: Vec<String>,
    /// 考え中の点の数。
    dots: u8,
    /// 口もと。しっぽの先が来る所。
    x: f32,
    y: f32,
    /// ほかの吹き出しをよけて動かした分。
    shift: (f32, f32),
}

const SIZE: f32 = 28.;
/// 1 行の文字数。
const COLUMNS: usize = 15;

impl Bubbles {
    pub fn new(v: &Villager, seconds: f64) -> Option<Self> {
        let lines = match &v.bubble {
            _ if v.thinking > 0. => vec![],
            Some(bubble) => wrap(&bubble.text),
            None => return None,
        };
        let dots = (seconds * 2.) as u64 % 4;
        Some(Self {
            who: v.who,
            dots: if lines.is_empty() { dots as u8 } else { 0 },
            lines,
            x: v.pos.0.round(),
            y: (v.pos.1 - if v.who == Who::Sora { 150. } else { 124. }).round(),
            shift: (0., 0.),
        })
    }

    /// 傘や衣装にかからない高さまで上げる。
    pub fn above(mut self, pose: &Pose) -> Self {
        let tall = match (pose.gear, pose.festival) {
            (Gear::Umbrella, _) => 182.,
            (_, Some(_)) => 154.,
            _ => 0.,
        };
        self.y = self.y.min((pose.y - tall).round());
        self
    }

    fn frame(&self) -> Rect {
        let columns = self.lines.iter().map(|l| l.chars().count()).max();
        let w = columns.map_or(84., |n| n as f32 * SIZE + 44.);
        let h = self.lines.len().max(1) as f32 * SIZE * 1.4 + 22.;
        let x = (self.x - w / 2.).clamp(16., 1904. - w);
        let y = (self.y - h - 14.).max(16.);
        rect(x + self.shift.0, y + self.shift.1, w, h)
    }

    pub fn bounds(&self) -> Rect {
        let f = self.frame();
        let bottom = (f.y + f.h + 18.).max(self.tip(f).1 + 3.);
        rect(f.x - 3., f.y - 3., f.w + 6., bottom - f.y + 3.)
    }

    /// しっぽの先。上へよけたときは、話している子まで伸ばす。
    fn tip(&self, f: Rect) -> (f32, f32) {
        let x = self.x.clamp(f.x + 30., f.x + f.w - 30.);
        let near = f.y + f.h + 15.;
        (
            x,
            if self.shift.1 < 0. {
                near.max(self.y + 1.)
            } else {
                near
            },
        )
    }

    pub fn draw(&self, p: &mut Painter) {
        let f = self.frame();
        let (paper, ink) = (color(0xfffaf0, 0.97), color(0x5a4a44, 1.));
        let base = f.y + f.h;
        let (tail, tip) = self.tip(f);
        p.rect(rect(f.x, f.y + 3., f.w, f.h), 24., color(0x2a2430, 0.16));
        p.rect(f, 24., paper);
        p.polygon(
            &[
                (tail - 11., base - 1.),
                (tail + 11., base - 1.),
                (tail, tip),
            ],
            paper,
        );
        if self.lines.is_empty() {
            for i in 0..3u8 {
                let on = if i < self.dots { 1. } else { 0.25 };
                let x = f.x + f.w / 2. + (f32::from(i) - 1.) * 18.;
                p.circle(x, f.y + f.h / 2., 5., color(0x8a7a74, on));
            }
        }
        for (i, line) in self.lines.iter().enumerate() {
            let y = f.y + 11. + i as f32 * SIZE * 1.4;
            p.text(f.x + 22., y, SIZE, Face::Regular, Align::Left, ink, line);
        }
    }
}

/// すき間が `gap` より狭いか。
fn overlap(a: Rect, b: Rect, gap: f32) -> bool {
    a.x < b.x + b.w + gap && b.x < a.x + a.w + gap && a.y < b.y + b.h + gap && b.y < a.y + a.h + gap
}

/// 重なった吹き出しを離す。
pub fn arrange(list: &mut [Bubbles]) {
    const GAP: f32 = 8.;
    list.sort_by(|a, b| a.x.total_cmp(&b.x));
    // まず、しっぽが届く範囲で左右に離す
    for j in 1..list.len() {
        let i = j - 1;
        let (a, b) = (list[i].frame(), list[j].frame());
        if !overlap(a, b, GAP) {
            continue;
        }
        let need = a.x + a.w + GAP - b.x;
        let left = (a.x + a.w - 30. - list[i].x).min(a.x - 16.).max(0.);
        let right = (list[j].x - b.x - 30.).min(1904. - b.x - b.w).max(0.);
        if left + right < need {
            continue;
        }
        let by = (need / 2.).max(need - right).min(left).round();
        list[i].shift.0 -= by;
        list[j].shift.0 += (need - by).ceil();
    }
    // 残りは、手前の子のものから順に置き、後のものを上へずらす
    list.sort_by(|a, b| b.y.total_cmp(&a.y));
    for i in 1..list.len() {
        let f = list[i].frame();
        let placed: Vec<Rect> = list[..i].iter().map(Bubbles::frame).collect();
        if !placed.iter().any(|o| overlap(f, *o, GAP)) {
            continue;
        }
        // 置いたものの上か横のうち、いちばん近い空き
        let spots = placed.iter().flat_map(|o| {
            let above = o.y - GAP - f.h;
            let (left, right) = (o.x - GAP - f.w, o.x + o.w + GAP);
            [
                (f.x, above),
                (o.x, above),
                (left, o.y),
                (right, o.y),
                (left, f.y),
                (right, f.y),
            ]
        });
        let free = spots.filter(|(x, y)| {
            let r = rect(*x, *y, f.w, f.h);
            let on_screen = *x >= 16. && *x + f.w <= 1904. && *y >= 4.;
            on_screen && !placed.iter().any(|o| overlap(r, *o, GAP - 1.))
        });
        let far = |(x, y): (f32, f32)| (x - f.x).hypot(y - f.y);
        if let Some((x, y)) = free.min_by(|a, b| far(*a).total_cmp(&far(*b))) {
            list[i].shift.0 += x - f.x;
            list[i].shift.1 += y - f.y;
        }
    }
    // 上へよけたものを先に描き、長いしっぽがほかの文にかからないようにする
    list.sort_by(|a, b| a.frame().y.total_cmp(&b.frame().y));
}

/// 読みやすい所で折り返す。「、」の後があれば、そこを選ぶ。
pub fn wrap(text: &str) -> Vec<String> {
    let mut rest: Vec<char> = text.chars().collect();
    let mut lines = vec![];
    while rest.len() > COLUMNS {
        let comma = (5..COLUMNS).rev().find(|i| rest[i - 1] == '、');
        let mut at = comma.unwrap_or(COLUMNS);
        // 行の頭に来てはいけない文字は、前の行に残す
        while at < rest.len()
            && matches!(
                rest[at],
                '。' | '、' | 'ー' | '…' | '！' | '？' | 'ゃ' | 'ゅ' | 'ょ' | 'っ'
            )
        {
            at += 1;
        }
        lines.push(rest.drain(..at).collect());
    }
    if !rest.is_empty() {
        lines.push(rest.into_iter().collect());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        paint::Fonts,
        world::{Clock, World},
    };
    use raden::{Image, PipelineRuntime, PixelFormat};

    const DAY: Light = [1.; 3];
    const ACTIONS: [Action; 9] = [
        Action::Idle,
        Action::Walk,
        Action::Nap,
        Action::Sleep,
        Action::Fish,
        Action::Farm,
        Action::Eat,
        Action::Sunbathe,
        Action::Chat(Who::Mochi),
    ];

    fn world() -> World {
        World::new(Clock { day: 1, hour: 12. }, 1)
    }

    fn paint(f: impl FnOnce(&mut Painter)) -> Vec<u8> {
        let mut image = Image::new(960, 540, PixelFormat::Prgb32);
        let mut rt = PipelineRuntime::new();
        f(&mut Painter::new(
            &mut image,
            &mut rt,
            &Fonts::load().unwrap(),
        ));
        image.data().to_vec()
    }

    /// 色の付いた画素が `r` に収まっているか。画像は半分の大きさ。
    fn inside(data: &[u8], r: Rect) -> bool {
        data.as_chunks::<4>().0.iter().enumerate().all(|(i, c)| {
            let (x, y) = ((i % 960) as f32 * 2., (i / 960) as f32 * 2.);
            *c == [0; 4] || (x >= r.x - 2. && x <= r.x + r.w && y >= r.y - 2. && y <= r.y + r.h)
        })
    }

    #[test]
    fn stays_inside_its_bounds_and_actions_differ() {
        for who in Who::ALL {
            let mut v = world().get(who).clone();
            v.pos = (900., 600.);
            let mut seen: Vec<Vec<u8>> = vec![];
            for action in ACTIONS {
                for left in [false, true] {
                    v.action = action;
                    v.facing_left = left;
                    for beat in [0., 0.8, 1.7, 2.4] {
                        let pose = Pose::new(&v, beat);
                        let data = paint(|p| pose.draw(p, DAY));
                        assert!(inside(&data, pose.bounds()), "{who:?} {action:?} {beat}");
                        if beat == 0. && !left && action != Action::Sleep {
                            assert!(!seen.contains(&data), "{who:?} {action:?}");
                            seen.push(data);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn umbrellas_raincoats_and_costumes_show_and_fit() {
        let festivals = Festival::ALL.map(|f| (Gear::None, Some(f)));
        let rainy = [
            (Gear::Umbrella, None),
            (Gear::Raincoat, None),
            (Gear::Umbrella, Some(Festival::Moon)),
        ];
        for who in Who::ALL {
            let mut v = world().get(who).clone();
            v.pos = (900., 600.);
            for action in [Action::Walk, Action::Chat(Who::Mochi), Action::Fish] {
                v.action = action;
                let mut seen = vec![paint(|p| Pose::new(&v, 0.8).draw(p, DAY))];
                for (gear, festival) in festivals.into_iter().chain(rainy) {
                    if gear == Gear::Umbrella && action == Action::Fish {
                        continue;
                    }
                    for left in [false, true] {
                        v.facing_left = left;
                        let pose = Pose::new(&v, 0.8).dress(gear, festival);
                        let data = paint(|p| pose.draw(p, DAY));
                        assert!(
                            inside(&data, pose.bounds()),
                            "{who:?} {gear:?} {festival:?}"
                        );
                        if !left {
                            assert!(!seen.contains(&data), "{who:?} {gear:?} {festival:?}");
                            seen.push(data);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hit_prefers_the_one_in_front() {
        let mut w = world();
        for (v, pos) in
            w.villagers
                .iter_mut()
                .zip([(500., 500.), (510., 530.), (900., 500.), (1500., 490.)])
        {
            v.pos = pos;
        }
        assert_eq!(hit(&w, 505., 460.), Some(Who::Sora));
        assert_eq!(hit(&w, 900., 450.), Some(Who::Tsumugi));
        assert_eq!(hit(&w, 1200., 450.), None);
        w.villagers[3].action = Action::Sleep;
        w.villagers[3].place = crate::villager::Place::Home(Who::Nami);
        assert_eq!(hit(&w, 1500., 320.), Some(Who::Nami));
    }

    #[test]
    fn bubble_stays_on_screen() {
        for pos in [(20., 60.), (1900., 60.), (900., 1000.)] {
            let mut v = world().get(Who::Sora).clone();
            v.pos = pos;
            v.bubble = Some(crate::villager::Bubble {
                text: "あ".repeat(28),
                left: 5.,
            });
            let b = Bubbles::new(&v, 0.).unwrap();
            let r = b.bounds();
            assert!(
                r.x >= 0. && r.y >= 0. && r.x + r.w <= 1920. && r.y + r.h <= 1080.,
                "{r:?}"
            );
            assert!(inside(&paint(|p| b.draw(p)), r));
        }
    }

    #[test]
    fn bubbles_never_cover_each_other() {
        // (話している子の足もと, 文の長さ)
        let cases: [&[((f32, f32), usize)]; 6] = [
            &[((900., 560.), 28), ((980., 560.), 28)],
            &[((900., 560.), 12), ((900., 570.), 28)],
            &[((60., 500.), 28), ((120., 500.), 28)],
            &[((1880., 480.), 28), ((1820., 500.), 28)],
            &[((860., 560.), 28), ((900., 600.), 0), ((960., 570.), 28)],
            &[
                ((900., 420.), 28),
                ((940., 430.), 28),
                ((980., 420.), 28),
                ((1000., 440.), 28),
            ],
        ];
        for case in cases {
            let mut list: Vec<_> = case
                .iter()
                .zip(world().villagers.iter())
                .map(|((pos, count), v)| {
                    let mut v = v.clone();
                    v.pos = *pos;
                    v.thinking = if *count == 0 { 1. } else { 0. };
                    let text = "あ".repeat(*count);
                    v.bubble = Some(crate::villager::Bubble { text, left: 5. });
                    Bubbles::new(&v, 0.).unwrap()
                })
                .collect();
            arrange(&mut list);
            for (i, a) in list.iter().enumerate() {
                let (r, f) = (a.bounds(), a.frame());
                assert!(
                    r.x >= 0. && r.y >= 0. && r.x + r.w <= 1920.,
                    "{case:?} {r:?}"
                );
                assert!(inside(&paint(|p| a.draw(p)), r), "{case:?}");
                for b in &list[i + 1..] {
                    assert!(!overlap(f, b.frame(), 0.), "{case:?} {f:?} {:?}", b.frame());
                }
            }
        }
    }

    #[test]
    fn a_lone_bubble_stays_put() {
        let mut v = world().get(Who::Nami).clone();
        v.bubble = Some(crate::villager::Bubble {
            text: "いい天気です。".into(),
            left: 5.,
        });
        let mut list = vec![Bubbles::new(&v, 0.).unwrap()];
        let before = list[0].frame();
        arrange(&mut list);
        assert_eq!(list[0].frame(), before);
    }

    #[test]
    fn long_lines_break_at_commas() {
        assert_eq!(wrap("短いだも。"), ["短いだも。"]);
        assert_eq!(
            wrap("雨音が静かで、とても気持ちが落ち着くだも。"),
            ["雨音が静かで、", "とても気持ちが落ち着くだも。"]
        );
        for line in wrap("おおきなおおきなおおきなさかなっておいしいのかなあ、どうだろうね。")
        {
            assert!(!line.starts_with(['。', '、', 'っ']), "{line}");
        }
    }
}
