//! 住人の絵。足もとの位置を原点にして、図形だけで描く。
use crate::{
    bug::Bug,
    costume,
    face::{self, Face},
    garden,
    island::Crop,
    paint::{self, Align, Painter, Rect, color, mix, rect},
    play::Play,
    season::Festival,
    villager::{Action, Catch, Gear, Villager, Who},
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
    pub face: Face,
    /// せりふを言っているか、食べている。
    talk: bool,
    /// 畑ですること。0 水やり、1 くわ、2 収穫。
    chore: u8,
    /// くわか金づちの 1 振りの、何コマ目か。
    swing: u8,
    /// 収穫している野菜。
    crop: Crop,
    /// 見つけた虫。
    bug: Option<Bug>,
    /// 釣りか虫とりの山場と、始まってからのコマ数。
    catch: Option<(Catch, u8)>,
}

/// 釣りの山場の、1 秒のコマ数。
const CATCH_RATE: f32 = 15.;

/// くわと金づちを 1 回振る秒数。
const HOE: f32 = 2.5;
const HAMMER: f32 = 2.;
/// ブランコが 1 往復する秒数。
const RIDE: f32 = 3.;
/// 1 秒のコマ数。速い振り下ろしが見えるように、細かくする。
const SWING_RATE: f32 = 60.;
/// 金づちが板に当たる時 (秒)。
const HAMMER_HIT: f32 = 1.1;
/// くわが土に当たる時 (秒)。
const HOE_HIT: f32 = 1.4;

/// くわの高さ (0 で土の中、1 でふり上げた所) と、土を手前に引いた割合。
fn hoeing(t: f32) -> (f32, f32) {
    let part = |from: f32, to: f32| ((t - from) / (to - from)).clamp(0., 1.);
    let ease = |k: f32| k * k * (3. - 2. * k);
    if t < HOE_HIT {
        // ゆっくり上げ、上で少しためて、一気におろす
        let fall = part(HOE_HIT - 0.15, HOE_HIT);
        let high = ease(part(0., 0.95)) + 0.08 * ease(part(0.95, 1.25));
        (high * (1. - fall * fall), 1. - ease(part(0., 0.6)))
    } else {
        // 当たって小さくはね返り、土を手前に引く
        let back = part(HOE_HIT, HOE_HIT + 0.2) * std::f32::consts::PI;
        (0.07 * back.sin().max(0.), ease(part(1.75, 2.25)))
    }
}

/// 金づちの高さ。0 で板の上、1 でふり上げた所。
fn hammering(t: f32) -> f32 {
    let part = |from: f32, to: f32| ((t - from) / (to - from)).clamp(0., 1.);
    let ease = |k: f32| k * k * (3. - 2. * k);
    if t < HAMMER_HIT {
        // ゆっくり上げ、上で少しためて、一気に打つ
        let fall = part(HAMMER_HIT - 0.1, HAMMER_HIT);
        let high = ease(part(0., 0.7)) + 0.1 * ease(part(0.7, 0.95));
        high * (1. - fall * fall)
    } else {
        // かたい板なので、くわより高くはね返る
        let back = part(HAMMER_HIT, HAMMER_HIT + 0.26) * std::f32::consts::PI;
        0.2 * back.sin().max(0.)
    }
}

/// 4 匹がそろわないように、振り始めをずらした時刻。
fn swing_time(who: Who, seconds: f64) -> f64 {
    seconds + who as usize as f64 * 0.7
}

/// 1 周期のコマ数。
const BEATS: u8 = 24;

/// 光の色。昼は白、夜は青。
pub type Light = [f32; 3];

/// 金づちが、これまでに何度板に当たったか。
pub fn strikes(who: Who, seconds: f64) -> i64 {
    ((swing_time(who, seconds) - f64::from(HAMMER_HIT)) / f64::from(HAMMER)).floor() as i64
}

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
            face: face::of(v, seconds),
            talk: action == Action::Eat || (v.bubble.is_some() && v.thinking == 0.),
            chore: if action == Action::Farm {
                match v.harvest {
                    Some(_) => 2,
                    None => ((seconds / 20.) as usize + v.who as usize) as u8 % 2,
                }
            } else {
                0
            },
            swing: {
                let frame = |every: f32| {
                    let t = swing_time(v.who, seconds) % f64::from(every);
                    (t * f64::from(SWING_RATE)) as u8
                };
                match action {
                    Action::Farm => frame(HOE),
                    Action::Build => frame(HAMMER),
                    Action::Play(Play::Swing) => frame(RIDE),
                    _ => 0,
                }
            },
            crop: v.harvest.map_or(Crop::default(), |h| h.1),
            bug: v.bug,
            catch: v.catch.map(|catch| {
                let t = (catch.seconds() - v.left).max(0.);
                (catch, (t * CATCH_RATE) as u8)
            }),
        }
    }

    /// 雨具と、行事の衣装を身に付ける。
    pub fn dress(mut self, gear: Gear, festival: Option<Festival>) -> Self {
        // カッパのフードをかぶるときは、衣装をぬぐ
        (self.gear, self.festival) = (gear, festival.filter(|_| gear != Gear::Raincoat));
        // 雨の日に、水やりはしない
        if gear != Gear::None && self.action == Action::Farm && self.chore == 0 {
            self.chore = 1;
        }
        if gear != Gear::None && self.who == Who::Tsumugi && self.face == Face::Normal {
            self.face = Face::Grumpy;
        }
        self
    }

    /// 絵がはみ出さない範囲。
    pub fn bounds(&self) -> Rect {
        let (x, y) = (self.x, self.y);
        match self.action {
            Action::Fish => rect(x - 64., y - 176., 304., 252.),
            Action::Nap => rect(x - 64., y - 170., 150., 184.),
            Action::Play(Play::Swing) => rect(x - 90., y - 214., 180., 244.),
            Action::Play(Play::Bugs) => rect(x - 112., y - 210., 224., 232.),
            Action::Play(_) | Action::Farm | Action::Build => rect(x - 80., y - 194., 160., 216.),
            _ if self.gear == Gear::Umbrella => rect(x - 78., y - 190., 156., 204.),
            _ => rect(x - 64., y - 170., 134., 184.),
        }
    }

    /// -1〜1 のゆっくりした揺れ。
    fn sway(&self) -> f32 {
        (f32::from(self.beat) / f32::from(BEATS) * std::f32::consts::TAU).sin()
    }

    /// ブランコのふれ。1 でいちばん手前、-1 でいちばん奥。
    fn ride(&self) -> f32 {
        (f32::from(self.swing) / SWING_RATE / RIDE * std::f32::consts::TAU).sin()
    }

    /// 重なりの順を決める高さ。ブランコが奥へふれたら、枠の後ろになる。
    pub fn depth(&self) -> f32 {
        if self.action == Action::Play(Play::Swing) && self.ride() < 0. {
            self.y - 3.
        } else {
            self.y
        }
    }

    pub fn draw(&self, p: &mut Painter, light: Light) {
        if self.action != Action::Play(Play::Swing) {
            return self.figure(p, light);
        }
        // 枠は正面向きなので、手前と奥にふれる。手前ほど大きく、下に見える
        let c = |hex: u32| color(lit(hex, light), 1.);
        let (s, k) = (self.ride() * 0.6).sin_cos();
        let near = s * 160.;
        let up = (1. - k) * 160.;
        let size = 1. + near / 520.;
        let (x, y) = (self.x, self.y + near * 0.2 - up);
        p.polygon(
            &ellipse(x, self.y + near * 0.2, 32. * size, 8. * size),
            color(0x1c2430, 0.2 - up * 0.003),
        );
        for dx in [-1., 1.] {
            let end = (x + dx * 35. * size, y - 14. * size);
            p.lines(&[(x + dx * 34., self.y - 175.), end], 3.2, c(0xd9c08c));
        }
        let seat = [
            (x - 38. * size, y - 12. * size),
            (x + 38. * size, y - 12. * size),
        ];
        p.lines(&seat, 8. * size, c(0xa8744a));
        let mut rider = self.clone();
        (rider.x, rider.y) = (x, y);
        p.zoom((x, y), size, |p| rider.figure(p, light));
    }

    fn figure(&self, p: &mut Painter, light: Light) {
        let Look { fur, pale, accent } = look(self.who);
        let c = |hex: u32| color(lit(hex, light), 1.);
        let dark = |hex: u32| color(lit(mix(hex, 0x3a2c28, 0.18), light), 1.);
        let coat = self.gear == Gear::Raincoat;
        // カッパは耳の形のフードまで、その子の色
        let cover = if coat { accent } else { fur };
        let sway = self.sway();
        let walk = self.action == Action::Walk;
        let nap = matches!(self.action, Action::Nap | Action::Sleep);
        let side = if self.left { -1. } else { 1. };
        let hop = sway.abs()
            * match self.action {
                Action::Walk => 7.,
                Action::Play(Play::Puddle) => 18.,
                Action::Play(Play::Ball | Play::Snow) => 5.,
                Action::Play(Play::Music) => 3.,
                _ => 0.,
            };
        let hop = match self.catch {
            // 釣れて、とびはねる
            Some((Catch::Landed(_), i)) if i > 10 && i < 55 => {
                (f32::from(i) / CATCH_RATE * 6.).sin().abs() * 10.
            }
            _ => hop,
        };
        // 息をするように、ほんの少し伸び縮みする
        let breath = if walk { 0. } else { sway * 1.2 };
        let (x, ground) = (self.x, self.y);
        let y = ground - hop;
        if self.action == Action::Play(Play::Puddle) {
            p.polygon(&ellipse(x, ground + 2., 54., 14.), c(0x7cb8dc));
            p.polygon(&ellipse(x - 6., ground, 38., 8.), c(0xa4d4ee));
        }
        let sink = match self.catch {
            _ if nap => 12.,
            // がっかりして、うなだれる
            Some((Catch::Escaped, i)) => (f32::from(i) * 0.5).min(7.),
            // くわを上げるとのび上がり、おろすと腰が入る
            _ if self.action == Action::Farm && self.chore == 1 => {
                let t = f32::from(self.swing) / SWING_RATE;
                let rest = ((t - 1.9) / 0.6).clamp(0., 1.);
                let fall = ((t - HOE_HIT) / 0.05 + 1.).clamp(0., 1.);
                8. * fall * (1. - rest) - 4. * hoeing(t).0
            }
            _ if self.action == Action::Build => {
                let t = f32::from(self.swing) / SWING_RATE;
                let rest = ((t - 1.35) / 0.4).clamp(0., 1.);
                let fall = ((t - HAMMER_HIT) / 0.05 + 1.).clamp(0., 1.);
                5. * fall * (1. - rest) - 3. * hammering(t)
            }
            _ => 0.,
        };
        let head = y - 68. - breath + sink;

        if self.action != Action::Play(Play::Swing) {
            let (w, h) = (34. - hop * 0.8, 9. - hop * 0.25);
            p.polygon(&ellipse(x, ground, w, h), color(0x1c2430, 0.2));
        }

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

        let talking = self.talk && (self.beat / 4).is_multiple_of(2);
        face::draw(
            self.face,
            self.who,
            p,
            light,
            (x + look, head, side),
            (self.blink, talking),
        );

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
            Action::Fish if let Some((catch, i)) = self.catch => {
                self.catching(catch, f32::from(i) / CATCH_RATE, p, light, (x, y));
            }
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
            Action::Farm if self.chore == 0 => {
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
            Action::Farm if self.chore == 1 => {
                let t = f32::from(self.swing) / SWING_RATE;
                let (up, pull) = hoeing(t);
                let grip = (x + side * (25. + 7. * up - 7. * pull), y - 29. - 25. * up);
                let (s, k) = (-0.32 + up * 1.65).sin_cos();
                let tip = (grip.0 + side * k * 42., grip.1 - s * 42.);
                let back = (grip.0 - side * k * 15., grip.1 + s * 15.);
                p.lines(&[back, tip], 4.5, c(0xa87a4c));
                // 刃は柄に直角
                let blade = (tip.0 + side * s * 17., tip.1 + k * 17.);
                p.lines(&[tip, blade], 9., c(0x9aa4b0));
                // 当たったときに土がとび、すぐ落ちる
                let age = (t - HOE_HIT) / 0.5;
                if (0. ..1.).contains(&age) {
                    let ground = (x + side * 62., y);
                    for (dx, high, r) in [
                        (-20., 17., 3.),
                        (-9., 28., 3.6),
                        (3., 34., 3.),
                        (13., 24., 3.8),
                        (23., 14., 2.6),
                    ] {
                        let rise = high * 4. * age * (1. - age);
                        p.circle(ground.0 + dx * (0.3 + age), ground.1 - rise, r, c(0xc9a173));
                    }
                }
                hand(p, grip.0 - x, grip.1 - y);
                hand(p, back.0 - x, back.1 - y);
            }
            Action::Farm => {
                // とれた野菜を持ち上げる
                let (cx, cy) = (x + side * 41., y - 40. - (sway + 1.) * 5.);
                garden::crop(p, light, self.crop, (cx, cy), 1.05);
                hand(p, side * 33., cy - y + 6.);
                // かご
                let bx = x - side * 34.;
                for dx in [-9., 9., 0.] {
                    garden::crop(p, light, self.crop, (bx + dx, y - 21.), 0.6);
                }
                p.polygon(
                    &[
                        (bx - 18., y - 18.),
                        (bx + 18., y - 18.),
                        (bx + 14., y),
                        (bx - 14., y),
                    ],
                    c(0xc89a5e),
                );
                hand(p, -side * 22., -24.);
            }
            Action::Build => {
                // 金づちで、とんとん
                let t = f32::from(self.swing) / SWING_RATE;
                let up = hammering(t);
                let grip = (x + side * (26. + 7. * up), y - 29. - up * 20.);
                let angle = -0.12 + up * 1.65;
                let (s, k) = angle.sin_cos();
                let head = (grip.0 + side * k * 26., grip.1 - s * 26.);
                p.lines(&[grip, head], 4.5, c(0xa87a4c));
                let ends = [
                    (head.0 - side * s * 10., head.1 - k * 10.),
                    (head.0 + side * s * 10., head.1 + k * 10.),
                ];
                p.lines(&ends, 10., c(0x8a94a4));
                p.lines(
                    &[(x + side * 38., y - 10.), (x + side * 70., y - 10.)],
                    9.,
                    c(0xd9ab74),
                );
                if (HAMMER_HIT..HAMMER_HIT + 0.18).contains(&t) {
                    for (dx, dy) in [(-9., -10.), (1., -15.), (11., -10.)] {
                        let from = (x + side * 56. + dx * 0.6, y - 18. + dy * 0.4);
                        let to = (x + side * 56. + dx * 1.2, y - 20. + dy);
                        p.lines(&[from, to], 2.4, c(0xf6d258));
                    }
                }
                hand(p, grip.0 - x - side, grip.1 - y + 1.);
                hand(p, side * 34., -16.);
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
            Action::Play(Play::Bugs) => self.netting(p, light, (x, y, side)),
            Action::Play(play) => self.play(play, p, light, (x, y, head, side)),
            Action::Idle => {
                hand(p, -25., -24.);
                hand(p, 25., -24.);
            }
        }
    }
}

impl Pose {
    /// 魚がかかってから、釣り上げるか逃げられるまで。`t` は始まってからの秒数。
    fn catching(&self, catch: Catch, t: f32, p: &mut Painter, light: Light, (x, y): (f32, f32)) {
        let c = |hex: u32| color(lit(hex, light), 1.);
        let Look { fur, accent, .. } = look(self.who);
        let coat = self.gear == Gear::Raincoat;
        let arm = c(mix(if coat { accent } else { fur }, 0x3a2c28, 0.08));
        let hand = |p: &mut Painter, dx: f32, dy: f32| {
            p.polygon(&ellipse(x + dx, y + dy, 8., 9.), arm);
        };
        let (fx, fy) = float(self.who);
        // うきのあった水面。とびはねても動かない
        let water = (x + fx, self.y + fy);
        let ripple = |p: &mut Painter, age: f32| {
            let fade = (1. - age).clamp(0., 1.);
            let r = 8. + 10. * age;
            for from in [0., 180.] {
                let ring = color(0xffffff, 0.6 * fade);
                p.arc(water.0, water.1 + 3., r, 2., from, from + 180., ring);
            }
        };
        let splash = |p: &mut Painter, age: f32| {
            let fade = color(lit(0xd4eefa, light), (1. - age).clamp(0., 1.));
            for (dx, up) in [(-13., 20.), (-5., 30.), (6., 28.), (14., 18.)] {
                let rise = up * 4. * age * (1. - age);
                p.circle(water.0 + dx * (0.5 + age), water.1 - rise, 3., fade);
            }
        };
        let rod = c(0x9a6b42);
        let string = color(lit(0xffffff, light), 0.8);
        match catch {
            Catch::Bite => {
                let shake = (t * 26.).sin() * 2.5;
                ripple(p, (t * 1.6).fract());
                splash(p, (t * 1.3).fract());
                // 竿がしなり、うきが沈む
                let tip = (water.0 - 12., y - 66. + shake);
                let mid = (x + 20. + (tip.0 - x - 20.) * 0.55, y - 76. + shake * 0.5);
                p.lines(&[tip, (water.0 + shake, water.1 + 2.)], 1.6, string);
                p.lines(&[(x + 20., y - 30.), mid, tip], 4., rod);
                p.polygon(
                    &ellipse(water.0 + shake, water.1 + 2., 4.5, 2.5),
                    c(0xf25f4c),
                );
                hand(p, 20., -31. + shake * 0.4);
                hand(p, 8., -25. + shake * 0.4);
            }
            Catch::Landed(kind) => {
                // 竿は、わきに立てておく
                p.lines(&[(x - 34., self.y), (x - 46., self.y - 92.)], 4., rod);
                let k = (t / 0.7).min(1.);
                if k < 1. {
                    splash(p, k);
                }
                let rest = (x + 5., y - 31.);
                let at = (
                    water.0 + (rest.0 - water.0) * k,
                    water.1 + (rest.1 - water.1) * k - 200. * k * (1. - k),
                );
                let flap = if k < 1. {
                    -3.2 * (1. - k)
                } else {
                    (t * 9.).sin() * 0.12
                };
                fish(p, light, at, flap, kind);
                hand(p, -19., -26.);
                hand(p, 27., -26.);
            }
            Catch::Escaped => {
                // 魚は一度はねて、水へもどる
                let k = t / 0.9;
                if k < 1. {
                    splash(p, k);
                    let at = (water.0 + 8. * k, water.1 - 170. * k * (1. - k));
                    fish(p, light, at, -1.1 + 2.2 * k, 1);
                } else if t < 2.4 {
                    ripple(p, (t - 0.9) / 1.5);
                }
                // 糸は、だらりと下がる
                let swing = (t * 3.).sin() * 6. * (1. - t / 6.).max(0.);
                let tip = (water.0 - 22., y - 74.);
                let end = (tip.0 + swing, tip.1 + 44.);
                p.lines(&[tip, end], 1.4, string);
                p.circle(end.0, end.1, 5., c(0xf25f4c));
                p.circle(end.0, end.1 + 2.5, 3.4, c(0xffffff));
                p.lines(&[(x + 20., y - 26.), tip], 4., rod);
                hand(p, 20., -26.);
                hand(p, 8., -20.);
            }
        }
    }

    /// 遊びの手と道具。
    fn play(
        &self,
        play: Play,
        p: &mut Painter,
        light: Light,
        (x, y, head, side): (f32, f32, f32, f32),
    ) {
        let c = |hex: u32| color(lit(hex, light), 1.);
        let Look { fur, accent, .. } = look(self.who);
        let coat = self.gear == Gear::Raincoat;
        let arm = c(mix(if coat { accent } else { fur }, 0x3a2c28, 0.08));
        let (sway, ground) = (self.sway(), self.y);
        let phase = f32::from(self.beat) / f32::from(BEATS);
        let hand = |p: &mut Painter, dx: f32, dy: f32| {
            p.polygon(&ellipse(x + dx, y + dy, 8., 9.), arm);
        };
        match play {
            Play::Swing => {
                hand(p, -31., -36.);
                hand(p, 31., -36.);
            }
            Play::Ball => {
                // 手と地面の間ではねる
                let (bx, by) = (x + side * 50., ground - 13. - sway.abs() * 34.);
                p.polygon(&ellipse(bx, ground, 11., 3.5), color(0x1c2430, 0.18));
                p.circle(bx, by, 13., c(0xf2685c));
                p.polygon(&ellipse(bx, by, 5., 13.), c(0xffffff));
                p.circle(bx - 4., by - 6., 2.6, color(lit(0xffffff, light), 0.7));
                hand(p, side * 32., -40. - sway.abs() * 12.);
                hand(p, -side * 25., -26.);
            }
            Play::Music => {
                self.instrument(p, light, (x, y, side));
                for i in 0..2u8 {
                    let t = (phase + f32::from(i) * 0.5).fract();
                    let alpha = (t * 5.).min((1. - t) * 3.).clamp(0., 1.);
                    let nx =
                        x + side * (46. + 10. * (t * 6.).sin()) * if i == 0 { 1. } else { -1. };
                    let ny = head - 10. - 44. * t;
                    let hex = lit(if i == 0 { 0xf0708c } else { 0x5a8fd0 }, light);
                    p.polygon(&ellipse(nx, ny, 5.5, 4.2), color(hex, alpha));
                    let stem = [(nx + 4.5, ny), (nx + 4.5, ny - 17.), (nx + 11., ny - 12.)];
                    p.lines(&stem, 2.6, color(hex, alpha));
                }
            }
            Play::Read => {
                let (bx, by) = (x + side * 3., y - 30.);
                for s in [-1., 1.] {
                    let page = |out: f32, drop: f32| {
                        [
                            (bx, by - 9. + drop),
                            (bx + s * out, by - 14. + drop),
                            (bx + s * out, by + 9. + drop),
                            (bx, by + 14. + drop),
                        ]
                    };
                    p.polygon(&page(27., 2.5), c(accent));
                    p.polygon(&page(24., 0.), c(0xfffaf0));
                    for dy in [-5., 1.] {
                        let line = [(bx + s * 6., by + dy), (bx + s * 19., by + dy - 2.5)];
                        p.lines(&line, 1.8, c(0xc8bcae));
                    }
                }
                hand(p, -24. + side * 3., -24.);
                hand(p, 26. + side * 3., -24.);
            }
            Play::Sand => {
                let dig = sway * 6.;
                let (sx, sy) = (x + side * 33., y - 22. + dig);
                p.lines(
                    &[(sx - side * 6., sy - 14.), (sx + side * 5., sy + 6.)],
                    4.,
                    c(0xf2c14e),
                );
                p.polygon(&ellipse(sx + side * 8., sy + 12., 6.5, 9.), c(0xf28a5a));
                if dig < 0. {
                    for (dx, dy) in [(6., 0.), (12., 5.), (2., 6.)] {
                        p.circle(sx + side * dx, sy + dy, 2.6, c(0xe8cf98));
                    }
                }
                let bx = x - side * 38.;
                p.polygon(
                    &[
                        (bx - 12., y - 20.),
                        (bx + 12., y - 20.),
                        (bx + 9., y),
                        (bx - 9., y),
                    ],
                    c(0x6fb7e0),
                );
                p.polygon(&ellipse(bx, y - 20., 12., 5.), c(0xf0dcaa));
                hand(p, side * 26., -34. + dig);
                hand(p, -side * 25., -26.);
            }
            Play::Puddle => {
                hand(p, -31., -40. - sway.abs() * 6.);
                hand(p, 31., -40. - sway.abs() * 6.);
                // 着地のしぶき
                let t = 1. - sway.abs();
                if t > 0.35 {
                    for (dx, up) in [(-48., 12.), (-34., 22.), (34., 22.), (48., 12.)] {
                        let at = (self.x + dx * (0.75 + 0.3 * t), ground - up * t);
                        p.circle(at.0, at.1, 4., c(0xb4dff4));
                    }
                }
            }
            Play::Bugs => {}
            Play::Snow => {
                let (bx, r) = (x + side * 47., 21.);
                p.polygon(&ellipse(bx, ground, 20., 5.), color(0x1c2430, 0.16));
                p.circle(bx, ground - r + 2., r, c(0xe2ebf6));
                p.circle(bx - 2., ground - r, r - 3., c(0xffffff));
                // ころがる印
                let a = side * phase * std::f32::consts::TAU;
                for k in [0., 2.1, 4.2] {
                    let at = (bx + (a + k).cos() * 11., ground - r + (a + k).sin() * 11.);
                    p.circle(at.0, at.1, 2.4, c(0xcddbea));
                }
                hand(p, side * 27., -32.);
                hand(p, side * 22., -22.);
            }
        }
    }

    fn instrument(&self, p: &mut Painter, light: Light, (x, y, side): (f32, f32, f32)) {
        let c = |hex: u32| color(lit(hex, light), 1.);
        let Look { fur, .. } = look(self.who);
        let arm = c(mix(fur, 0x3a2c28, 0.08));
        let beat = self.sway();
        let hand = |p: &mut Painter, dx: f32, dy: f32| {
            p.polygon(&ellipse(x + dx, y + dy, 8., 9.), arm);
        };
        match self.who {
            Who::Mochi => {
                // たいこ
                p.rect(rect(x - 24., y - 26., 48., 24.), 5., c(0xe0584c));
                p.lines(
                    &[
                        (x - 22., y - 22.),
                        (x - 11., y - 6.),
                        (x, y - 22.),
                        (x + 11., y - 6.),
                        (x + 22., y - 22.),
                    ],
                    2.4,
                    c(0xf6d258),
                );
                p.polygon(&ellipse(x, y - 27., 25., 7.), c(0xfdf4e2));
                for (s, up) in [(-1., beat), (1., -beat)] {
                    let from = (x + s * 31., y - 42. - up * 6.);
                    let to = (x + s * 10., y - 33. - up * 7.);
                    p.lines(&[from, to], 3.4, c(0xa87a4c));
                    p.circle(to.0, to.1, 4., c(0xf4e2c0));
                    hand(p, s * 31., -42. - up * 6.);
                }
            }
            Who::Sora => {
                // タンバリン
                let (tx, ty) = (x + side * 46., y - 38. - beat * 5.);
                p.circle(tx, ty, 16., c(0xe8a04a));
                p.circle(tx, ty, 12.5, c(0xfdf4e2));
                for i in 0..6 {
                    let (s, k) = (i as f32 * 60. + beat * 12.).to_radians().sin_cos();
                    p.circle(tx + s * 14.5, ty + k * 14.5, 3., c(0xf6dc78));
                }
                hand(p, side * 32., -34. - beat * 5.);
                hand(p, -side * 26., -34. + beat * 4.);
            }
            Who::Tsumugi => {
                // ギター
                let (gx, gy) = (x - side * 4., y - 22.);
                p.lines(&[(gx, gy), (gx + side * 44., gy - 25.)], 6., c(0x8a5a3a));
                p.lines(
                    &[(gx + side * 40., gy - 23.), (gx + side * 48., gy - 27.)],
                    10.,
                    c(0x6a4430),
                );
                p.circle(gx - side * 8., gy + 4., 15., c(0xdc9a52));
                p.circle(gx + side * 7., gy - 4., 11., c(0xdc9a52));
                p.circle(gx - side * 1., gy, 5., c(0x5a3a2c));
                p.lines(
                    &[(gx - side * 13., gy + 7.), (gx + side * 42., gy - 24.)],
                    1.4,
                    c(0xfdf4e2),
                );
                hand(p, side * 27., -36.);
                hand(p, -side * 10., -20. + beat * 4.);
            }
            Who::Nami => {
                // 笛
                let mouth = (x + side * 7., y - 50.);
                let end = (x + side * 52., y - 27. + beat * 2.);
                p.lines(&[mouth, end], 6.5, c(0xf4ead2));
                p.lines(&[(end.0 - side * 5., end.1 - 3.), end], 9., c(0xb07a4a));
                hand(p, side * 21., -39.);
                hand(p, side * 35., -31. + beat * 2.);
            }
        }
    }
}

/// 魚。`turn` は傾き (ラジアン)。右が頭。
impl Pose {
    /// 虫とりのあみと虫。
    fn netting(&self, p: &mut Painter, light: Light, (x, y, side): (f32, f32, f32)) {
        let c = |hex: u32| color(lit(hex, light), 1.);
        let Look { fur, .. } = look(self.who);
        let arm = c(mix(fur, 0x3a2c28, 0.08));
        let hand = |p: &mut Painter, dx: f32, dy: f32| {
            p.polygon(&ellipse(x + dx, y + dy, 8., 9.), arm);
        };
        // あみ。持ち手から、わの真ん中まで
        let net = |p: &mut Painter, from: (f32, f32), to: (f32, f32)| {
            let far = (to.0 - from.0).hypot(to.1 - from.1);
            let (ux, uy) = ((to.0 - from.0) / far, (to.1 - from.1) / far);
            let rim = (to.0 - ux * 17., to.1 - uy * 17.);
            p.lines(&[from, rim], 3.6, c(0xa87a4c));
            p.circle(to.0, to.1, 17., color(lit(0xffffff, light), 0.45));
            for d in [-8., 0., 8.] {
                let half = (17f32 * 17. - d * d).sqrt();
                let mesh = color(lit(0xffffff, light), 0.8);
                p.lines(
                    &[(to.0 + d, to.1 - half), (to.0 + d, to.1 + half)],
                    1.2,
                    mesh,
                );
                p.lines(
                    &[(to.0 - half, to.1 + d), (to.0 + half, to.1 + d)],
                    1.2,
                    mesh,
                );
            }
            for from in [0., 180.] {
                p.arc(to.0, to.1, 17., 3., from, from + 180., c(0x5fa86a));
            }
        };
        let flap = |t: f32| (t * 22.).sin();
        let bug = self.bug.unwrap_or(Bug::Butterfly);
        match self.catch {
            None => {
                // あみをかついで、きょろきょろ
                let sway = self.sway() * 4.;
                net(
                    p,
                    (x + side * 20., y - 12.),
                    (x + side * 52. + sway, y - 104.),
                );
                hand(p, side * 25., -28.);
                hand(p, -side * 25., -26.);
            }
            Some((Catch::Bite, i)) => {
                // そっと、ふりかぶる
                let t = f32::from(i) / CATCH_RATE;
                let at = (x + side * 80., y - 30. + (t * 5.).sin() * 4.);
                insect(p, light, at, bug, 1.1, flap(t));
                let up = (t / 1.2).min(1.);
                net(
                    p,
                    (x + side * 22., y - 34.),
                    (x + side * (52. - 40. * up), y - 104. - 34. * up),
                );
                hand(p, side * 24., -36.);
                hand(p, side * 14., -28.);
            }
            Some((Catch::Landed(_), i)) => {
                // よく見たら、最後ににがしてあげる
                let t = f32::from(i) / CATCH_RATE;
                net(p, (x - side * 40., self.y), (x - side * 52., self.y - 92.));
                let away = (t - 4.4).max(0.) / 1.6;
                let at = (
                    x + side * (4. + 30. * away),
                    y - 32. - 120. * away * away.sqrt(),
                );
                insect(
                    p,
                    light,
                    at,
                    bug,
                    1.7,
                    flap(t) * if away > 0. { 1. } else { 0.25 },
                );
                hand(p, -21., -24.);
                hand(p, 25., -24.);
            }
            Some((Catch::Escaped, i)) => {
                // あみは空ぶり。虫は空へ
                let t = f32::from(i) / CATCH_RATE;
                net(p, (x + side * 24., y - 30.), (x + side * 76., self.y - 16.));
                if t < 1.6 {
                    let k = t / 1.6;
                    let at = (x + side * (70. - 20. * k), y - 40. - 140. * k);
                    insect(p, light, at, bug, 1.1, flap(t));
                }
                hand(p, side * 25., -30.);
                hand(p, -side * 25., -22.);
            }
        }
    }
}

/// 虫。`flap` は羽の開き (-1〜1)。
fn insect(p: &mut Painter, light: Light, at: (f32, f32), bug: Bug, size: f32, flap: f32) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let glass = color(lit(0xf4fbff, light), 0.8);
    let oval = |x: f32, y: f32, rx: f32, ry: f32| {
        ellipse(at.0 + x * size, at.1 + y * size, rx * size, ry * size)
    };
    let put = |x: f32, y: f32| (at.0 + x * size, at.1 + y * size);
    let dark = c(0x3a2c30);
    let feelers = |p: &mut Painter, y: f32, out: f32| {
        for s in [-1., 1.] {
            p.lines(&[put(s * 1.5, y), put(s * out, y - 6.)], 1.4, dark);
        }
    };
    match bug {
        Bug::Butterfly => {
            let open = 0.75 + 0.25 * flap;
            for s in [-1., 1.] {
                p.polygon(&oval(s * 6.5 * open, -3., 6.5 * open, 7.), c(0xffd24a));
                p.polygon(&oval(s * 5. * open, 5., 4.5 * open, 5.), c(0xffb03a));
                p.polygon(&oval(s * 7.5 * open, -4., 2. * open, 2.5), c(0xffffff));
            }
            p.polygon(&oval(0., 0., 1.6, 8.), dark);
            feelers(p, -7., 5.);
        }
        Bug::Ladybug => {
            p.polygon(&oval(0., -6.5, 4.5, 3.5), dark);
            let gap = 1. + flap.abs();
            for s in [-1., 1.] {
                p.polygon(&oval(s * gap, 1., 7., 7.5), c(0xe8483c));
            }
            p.lines(&[put(0., -6.), put(0., 8.)], 1.4, dark);
            for (x, y) in [(-4., -1.), (4., -1.), (-3.5, 4.5), (3.5, 4.5)] {
                p.polygon(&oval(x, y, 1.7, 1.7), dark);
            }
            feelers(p, -8., 4.);
        }
        Bug::Beetle => {
            for s in [-1., 1.] {
                for y in [-1., 3., 7.] {
                    p.lines(&[put(s * 5., y), put(s * 11., y + 2.)], 1.6, dark);
                }
            }
            p.polygon(&oval(0., 3., 7.5, 9.), c(0x7a4a2c));
            p.polygon(&oval(-2.5, 1., 1.6, 5.), c(0xa8704a));
            p.lines(&[put(0., -3.), put(0., 11.)], 1.2, dark);
            p.polygon(&oval(0., -6.5, 5.5, 3.5), c(0x5c3620));
            p.lines(&[put(0., -8.), put(0., -16.)], 2.4, c(0x5c3620));
            for s in [-1., 1.] {
                p.lines(&[put(0., -15.), put(s * 4., -18.)], 2., c(0x5c3620));
            }
        }
        Bug::Cicada => {
            p.polygon(&oval(0., 1., 5., 9.), c(0x6a5a3c));
            p.polygon(&oval(0., -7.5, 6., 3.5), c(0x7c8a4a));
            for s in [-1., 1.] {
                p.polygon(&oval(s * (5. + flap), 3., 3.8, 10.), glass);
                p.polygon(&oval(s * 5., -8.5, 1.6, 1.6), dark);
            }
        }
        Bug::Dragonfly => {
            for s in [-1., 1.] {
                p.polygon(&oval(s * 9., -4. + flap, 8.5, 2.6), glass);
                p.polygon(&oval(s * 8.5, 0.5 - flap, 8., 2.4), glass);
            }
            p.lines(&[put(0., -5.), put(0., 15.)], 3. * size, c(0xe05a3c));
            for s in [-1., 1.] {
                p.polygon(&oval(s * 2.2, -8., 2.8, 2.8), c(0x7a2c24));
            }
        }
        Bug::Cricket => {
            for s in [-1., 1.] {
                let leg = [put(s * 4., 2.), put(s * 10., -4.), put(s * 11., 8.)];
                p.lines(&leg, 1.8, c(0x4a3424));
            }
            p.polygon(&oval(0., 2., 5., 9.), c(0x6a4a30));
            p.polygon(&oval(0., -7., 4.5, 4.), c(0x4a3424));
            feelers(p, -9., 9.);
        }
    }
}

fn fish(p: &mut Painter, light: Light, at: (f32, f32), turn: f32, kind: u8) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let (body, belly, size) = match kind {
        0 => (0xf0705c, 0xffd8c8, 1.),
        1 => (0x5f9fd8, 0xe2f2fc, 0.9),
        2 => (0xf4c84a, 0xfff4cc, 0.8),
        _ => (0x6fb488, 0xe4f6e2, 1.2),
    };
    let (s, k) = turn.sin_cos();
    let put = |x: f32, y: f32| {
        let (x, y) = (x * size, y * size);
        (at.0 + x * k - y * s, at.1 + x * s + y * k)
    };
    let oval = |x: f32, y: f32, rx: f32, ry: f32| -> Vec<_> {
        ellipse(x, y, rx, ry)
            .into_iter()
            .map(|(x, y)| put(x, y))
            .collect()
    };
    let fin = c(mix(body, 0x3a2c28, 0.2));
    p.polygon(&[put(-20., 0.), put(-36., -13.), put(-36., 13.)], fin);
    p.polygon(&[put(-9., -10.), put(3., -20.), put(9., -9.)], fin);
    p.polygon(&oval(0., 0., 25., 13.), c(body));
    p.polygon(&oval(2., 5., 19., 6.5), c(belly));
    if kind == 2 {
        for x in [-10., 0.] {
            p.lines(&[put(x, -11.), put(x, 3.)], 3., fin);
        }
    }
    let eye = put(15., -3.);
    p.circle(eye.0, eye.1, 3.6 * size, c(0xffffff));
    p.circle(eye.0, eye.1, 2. * size, c(0x3a2c30));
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
            p.text(
                f.x + 22.,
                y,
                SIZE,
                paint::Face::Regular,
                Align::Left,
                ink,
                line,
            );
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

    const FACES: [Face; 13] = [
        Face::Regret,
        Face::Normal,
        Face::Smile,
        Face::Laugh,
        Face::Joy,
        Face::Surprise,
        Face::Curious,
        Face::Think,
        Face::Focus,
        Face::Sleepy,
        Face::Worry,
        Face::Grumpy,
        Face::Asleep,
    ];
    const DAY: Light = [1.; 3];
    const ACTIONS: [Action; 18] = [
        Action::Play(Play::Bugs),
        Action::Build,
        Action::Play(Play::Swing),
        Action::Play(Play::Sand),
        Action::Play(Play::Ball),
        Action::Play(Play::Music),
        Action::Play(Play::Read),
        Action::Play(Play::Puddle),
        Action::Play(Play::Snow),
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
    fn every_face_looks_different() {
        for who in Who::ALL {
            let mut v = world().get(who).clone();
            v.pos = (900., 600.);
            let mut seen: Vec<Vec<u8>> = vec![];
            for face in FACES {
                let mut pose = Pose::new(&v, 0.8);
                pose.face = face;
                let data = paint(|p| pose.draw(p, DAY));
                assert!(inside(&data, pose.bounds()), "{who:?} {face:?}");
                assert!(!seen.contains(&data), "{who:?} {face:?}");
                seen.push(data);
            }
        }
    }

    #[test]
    fn the_catch_shows_and_fits() {
        for who in Who::ALL {
            let mut v = world().get(who).clone();
            (v.pos, v.action) = ((900., 600.), Action::Fish);
            let mut seen = vec![paint(|p| Pose::new(&v, 1.).draw(p, DAY))];
            let all = (0..4)
                .map(Catch::Landed)
                .chain([Catch::Bite, Catch::Escaped]);
            for catch in all {
                v.catch = Some(catch);
                for i in 0..12 {
                    let t = i as f32 / 12. * catch.seconds();
                    v.left = catch.seconds() - t;
                    let pose = Pose::new(&v, f64::from(t));
                    let data = paint(|p| pose.draw(p, DAY));
                    assert!(inside(&data, pose.bounds()), "{who:?} {catch:?} {t}");
                    if i == 8 {
                        assert!(!seen.contains(&data), "{who:?} {catch:?}");
                        seen.push(data);
                    }
                }
            }
        }
    }

    #[test]
    fn the_hammer_lands_when_it_is_heard() {
        let mut v = world().get(Who::Nami).clone();
        v.action = Action::Build;
        // 板に当たるコマで、音が鳴る
        let frame = |seconds| f32::from(Pose::new(&v, seconds).swing) / SWING_RATE;
        let mut count = 0;
        for i in 1..2000 {
            let (a, b) = (f64::from(i - 1) / 100., f64::from(i) / 100.);
            if strikes(v.who, a) != strikes(v.who, b) {
                count += 1;
                assert!((frame(b) - HAMMER_HIT).abs() < 0.03, "{b}");
            }
        }
        assert_eq!(count, 10);
        let speed =
            |i: i32| hammering((i + 1) as f32 / SWING_RATE) - hammering(i as f32 / SWING_RATE);
        let rise = (0..60).map(speed).fold(0., f32::max);
        let fall = (0..66).map(|i| -speed(i)).fold(0., f32::max);
        assert!(fall > rise * 5., "{fall} {rise}");
    }

    #[test]
    fn every_bug_shows_and_fits() {
        for who in Who::ALL {
            let mut v = world().get(who).clone();
            (v.pos, v.action) = ((900., 600.), Action::Play(Play::Bugs));
            let mut seen: Vec<Vec<u8>> = vec![];
            for bug in Bug::ALL {
                v.bug = Some(bug);
                for catch in [Catch::Bite, Catch::Landed(0), Catch::Escaped] {
                    v.catch = Some(catch);
                    for i in 0..10 {
                        v.facing_left = i % 2 == 1;
                        let t = i as f32 / 10. * catch.seconds();
                        v.left = catch.seconds() - t;
                        let pose = Pose::new(&v, f64::from(t));
                        let data = paint(|p| pose.draw(p, DAY));
                        assert!(
                            inside(&data, pose.bounds()),
                            "{who:?} {bug:?} {catch:?} {t}"
                        );
                        if i == 1 {
                            assert!(!seen.contains(&data), "{who:?} {bug:?} {catch:?}");
                            seen.push(data);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_hoe_rises_slowly_and_falls_fast() {
        let up = |t: f32| hoeing(t).0;
        let speed = |i: i32| up((i + 1) as f32 / SWING_RATE) - up(i as f32 / SWING_RATE);
        let frames = (HOE * SWING_RATE) as i32;
        let rise = (0..frames).map(speed).fold(0., f32::max);
        let fall = (0..frames).map(|i| -speed(i)).fold(0., f32::max);
        assert!(fall > rise * 5., "{fall} {rise}");
        assert!(up(1.2) > 1. && up(HOE_HIT) < 0.01);
        // 次の 1 振りへ、なめらかにつながる
        assert!((hoeing(0.).1 - hoeing(HOE).1).abs() < 0.01);
    }

    #[test]
    fn field_work_changes_and_nobody_waters_in_the_rain() {
        let mut v = world().get(Who::Nami).clone();
        v.action = Action::Farm;
        let chores = |gear, harvest| -> Vec<u8> {
            let mut v = v.clone();
            v.harvest = harvest;
            let at = |i| {
                Pose::new(&v, f64::from(i) * 20. + 1.)
                    .dress(gear, None)
                    .chore
            };
            let mut list: Vec<_> = (0..3).map(at).collect();
            list.sort();
            list.dedup();
            list
        };
        assert_eq!(chores(Gear::None, None), [0, 1]);
        assert_eq!(chores(Gear::Raincoat, None), [1]);
        assert_eq!(chores(Gear::None, Some((0, Crop::Corn))), [2]);
        v.pos = (900., 600.);
        for (i, crop) in Crop::ALL.into_iter().enumerate() {
            v.harvest = (i > 1).then_some((0, crop));
            let second = i as f64 * 20. + 1.;
            for beat in [0., 0.8, 1.7, 2.4] {
                let pose = Pose::new(&v, second + beat);
                assert!(inside(&paint(|p| pose.draw(p, DAY)), pose.bounds()));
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
