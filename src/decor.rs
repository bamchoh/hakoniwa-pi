//! 季節の色と、行事の飾り。
use raden::Rgba32;

use crate::{
    chara::{Light, ellipse, lit},
    island::Crop,
    paint::{Painter, Rect, color, mix, rect},
    season::{Festival, Season, festival, season},
    world::World,
};

/// 島の見た目を決めるもの。変わったら、島の全体を描き直す。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub season: Season,
    pub festival: Option<Festival>,
    /// 積もった雪。0〜3。
    pub snow: u8,
    /// 畑の畝ごとの、野菜と育ち具合。
    pub field: [(Crop, u8); 3],
    /// みんなで作る物の進み具合。
    pub works: [u8; 5],
}

impl Look {
    pub fn of(world: &World) -> Self {
        Self {
            season: season(world.clock.day),
            festival: festival(world.clock.day),
            snow: (world.snow * 3.).ceil() as u8,
            field: world.island.field(world.clock.time()),
            works: world.island.progress(),
        }
    }

    /// 雪のおおう濃さ。
    pub fn white(&self) -> f32 {
        [0., 0.4, 0.65, 0.88][self.snow.min(3) as usize]
    }

    pub fn grass(&self) -> u32 {
        match self.season {
            Season::Spring => 0x9ad57e,
            Season::Summer => 0x86cf6c,
            Season::Autumn => 0xc2c878,
            Season::Winter => 0xb4c48e,
        }
    }

    /// 木の葉の色。葉の落ちた木は `None`。
    pub fn leaves(&self, i: u8) -> Option<u32> {
        let i = i as usize % 3;
        Some(match self.season {
            _ if self.festival == Some(Festival::Blossoms) => [0xf9c0d4, 0xf6aec8, 0xfbd2e0][i],
            Season::Spring | Season::Summer => [0x7dbb63, 0x68a862, 0x8fc46a][i],
            Season::Autumn => [0xe8a640, 0xd8693f, 0xcf8a3a][i],
            Season::Winter if i == 1 => 0x5c9166,
            Season::Winter => return None,
        })
    }

    pub fn flower(&self, i: u8) -> u32 {
        let list = match self.season {
            Season::Spring => [0xf7a8b8, 0xffe08a, 0xffffff],
            Season::Summer => [0x8aa4ea, 0xb296e4, 0xf7a8b8],
            Season::Autumn => [0xee8fb2, 0xffffff, 0xe0784a],
            Season::Winter => [0xe0524a, 0xffffff, 0xee8fb2],
        };
        list[i as usize % 3]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decor {
    Snowman,
    Presents,
    Kadomatsu,
    Mochi,
    Beans,
    Balloons,
    Dolls,
    Picnic,
    Pole,
    Bamboo,
    Stall,
    Lanterns,
    Dumplings,
    Pumpkin(bool),
}

/// 家の戸口の、すぐ横。
const DOORS: [(f32, f32); 4] = [(400., 455.), (760., 385.), (1160., 385.), (1510., 465.)];
/// 広場と池のあいだの草地。
const MAIN: (f32, f32) = (1035., 750.);
/// 池の上の草地。
pub const EAST: (f32, f32) = (1500., 668.);

/// 置く飾りと、足もとの位置。
pub fn list(look: Look) -> Vec<(Decor, f32, f32)> {
    let mut list = vec![];
    let mut add = |decor, (x, y): (f32, f32)| list.push((decor, x, y));
    match look.festival {
        Some(Festival::Christmas) => add(Decor::Presents, (905., 908.)),
        Some(Festival::NewYear) => {
            for (x, y) in DOORS {
                add(Decor::Kadomatsu, (x - 37., y + 5.));
                add(Decor::Kadomatsu, (x + 37., y + 5.));
            }
            add(Decor::Mochi, MAIN);
        }
        Some(Festival::Setsubun) => add(Decor::Beans, MAIN),
        Some(Festival::Valentine) => add(Decor::Balloons, MAIN),
        Some(Festival::Dolls) => add(Decor::Dolls, MAIN),
        Some(Festival::Blossoms) => add(Decor::Picnic, MAIN),
        Some(Festival::Carps) => add(Decor::Pole, EAST),
        Some(Festival::Stars) => add(Decor::Bamboo, EAST),
        Some(Festival::Fireworks) => {
            add(Decor::Stall, (EAST.0 + 35., EAST.1));
            add(Decor::Lanterns, (900., 512.));
        }
        Some(Festival::Moon) => add(Decor::Dumplings, MAIN),
        Some(Festival::Halloween) => {
            for (x, y) in DOORS {
                add(Decor::Pumpkin(false), (x + 48., y + 8.));
            }
            add(Decor::Pumpkin(true), MAIN);
        }
        None => {}
    }
    if look.snow >= 2 {
        add(Decor::Snowman, (EAST.0 + 55., EAST.1));
    }
    list
}

impl Decor {
    /// 幅と高さ。
    pub fn size(self) -> (f32, f32) {
        match self {
            Decor::Snowman => (110., 130.),
            Decor::Presents => (130., 84.),
            Decor::Kadomatsu => (36., 66.),
            Decor::Mochi => (120., 100.),
            Decor::Beans => (110., 70.),
            Decor::Balloons => (130., 160.),
            Decor::Dolls => (180., 130.),
            Decor::Picnic => (210., 90.),
            Decor::Pole => (40., 216.),
            Decor::Bamboo => (170., 216.),
            Decor::Stall => (220., 176.),
            Decor::Lanterns => (400., 150.),
            Decor::Dumplings => (180., 146.),
            Decor::Pumpkin(true) => (170., 128.),
            Decor::Pumpkin(false) => (90., 72.),
        }
    }

    /// 夜に光るか。
    pub fn glows(self) -> bool {
        matches!(self, Decor::Pumpkin(_) | Decor::Lanterns | Decor::Stall)
    }

    pub fn draw(self, p: &mut Painter, (x, y): (f32, f32), light: Light, glow: bool) {
        let c = |hex: u32| color(lit(hex, light), 1.);
        let shade = |p: &mut Painter, w: f32| {
            p.polygon(&ellipse(x, y, w, w * 0.2), color(0x1c2430, 0.18));
        };
        match self {
            Decor::Snowman => {
                shade(p, 38.);
                p.circle(x, y - 26., 30., c(0xf4f8fc));
                p.circle(x, y - 68., 22., c(0xffffff));
                for dx in [-7., 7.] {
                    p.circle(x + dx, y - 72., 2.8, c(0x3a3a44));
                }
                p.polygon(
                    &[(x, y - 68.), (x + 14., y - 64.), (x, y - 62.)],
                    c(0xf0923c),
                );
                for dy in [34., 22.] {
                    p.circle(x, y - dy, 2.8, c(0x3a3a44));
                }
                p.lines(&[(x - 27., y - 34.), (x - 46., y - 52.)], 3.5, c(0x8a6244));
                p.lines(&[(x + 27., y - 34.), (x + 46., y - 50.)], 3.5, c(0x8a6244));
                p.pills(&[rect(x - 20., y - 53., 40., 9.)], c(0xe0584c));
                p.polygon(
                    &[
                        (x - 15., y - 86.),
                        (x - 11., y - 106.),
                        (x + 11., y - 106.),
                        (x + 15., y - 86.),
                    ],
                    c(0x5a8fd0),
                );
            }
            Decor::Presents => {
                let mut gift = |dx: f32, w: f32, h: f32, hex: u32, ribbon: u32| {
                    let (l, t) = (x + dx - w / 2., y - h);
                    p.rect(rect(l, t, w, h), 4., c(hex));
                    p.rect(rect(l - 2., t, w + 4., 9.), 3., c(mix(hex, 0xffffff, 0.2)));
                    p.rect(rect(x + dx - 3.5, t, 7., h), 0., c(ribbon));
                    for s in [-1., 1.] {
                        p.polygon(&ellipse(x + dx + s * 7., t - 4., 7., 4.5), c(ribbon));
                    }
                };
                gift(20., 42., 54., 0x5aa86a, 0xf6d258);
                gift(-28., 48., 38., 0xdc5a50, 0xffffff);
                gift(38., 32., 24., 0x6a9fdc, 0xf28ab0);
            }
            Decor::Kadomatsu => {
                for (dx, h) in [(-7., 40.), (7., 34.), (0., 54.)] {
                    let stalk = [
                        (x + dx - 4.5, y - 8.),
                        (x + dx - 4.5, y - h + 9.),
                        (x + dx + 4.5, y - h),
                        (x + dx + 4.5, y - 8.),
                    ];
                    p.polygon(&stalk, c(0x74b45c));
                    p.lines(
                        &[(x + dx - 4., y - h + 9.), (x + dx + 4., y - h + 1.)],
                        3.,
                        c(0xe6eebc),
                    );
                }
                for dx in [-11., 0., 11.] {
                    p.circle(x + dx, y - 19., 6.5, c(0x3f8050));
                }
                p.circle(x + 5., y - 21., 3., c(0xe0524a));
                p.rect(rect(x - 13., y - 17., 26., 17.), 4., c(0xc79a5c));
                p.lines(&[(x - 12., y - 9.), (x + 12., y - 9.)], 2.5, c(0x9a6f3c));
            }
            Decor::Mochi => {
                shade(p, 50.);
                p.polygon(
                    &[
                        (x - 30., y),
                        (x - 38., y - 22.),
                        (x + 38., y - 22.),
                        (x + 30., y),
                    ],
                    c(0xd9ab72),
                );
                p.rect(rect(x - 48., y - 30., 96., 10.), 3., c(0xe8c08a));
                p.polygon(
                    &[(x - 16., y - 24.), (x, y - 6.), (x + 16., y - 24.)],
                    c(0xffffff),
                );
                p.polygon(&ellipse(x, y - 41., 36., 14.), c(0xfdf8ee));
                p.polygon(&ellipse(x, y - 58., 26., 11.), c(0xffffff));
                p.circle(x, y - 74., 10., c(0xf5953a));
                p.polygon(&ellipse(x + 9., y - 83., 8., 4.), c(0x5ca85a));
            }
            Decor::Beans => {
                shade(p, 42.);
                for i in 0..12 {
                    let a = i as f32 * 2.4;
                    let r = 8. + i as f32 * 2.;
                    p.polygon(
                        &ellipse(x + a.cos() * r, y - 38. + a.sin() * 5., 6., 5.),
                        c(0xe8c98a),
                    );
                }
                p.polygon(
                    &[
                        (x - 38., y - 36.),
                        (x + 38., y - 36.),
                        (x + 31., y),
                        (x - 31., y),
                    ],
                    c(0xd9ab72),
                );
                p.lines(&[(x - 38., y - 36.), (x + 38., y - 36.)], 5., c(0xeccb98));
                p.circle(x, y - 17., 11., c(0xe0584c));
                p.circle(x, y - 17., 5., c(0xffffff));
            }
            Decor::Balloons => {
                shade(p, 22.);
                for (dx, h, hex) in [
                    (-34., 96., 0xf4a0b8),
                    (32., 104., 0xf0708c),
                    (0., 128., 0xe0506a),
                ] {
                    p.lines(&[(x, y - 8.), (x + dx, y - h + 16.)], 2., c(0xffffff));
                    heart(p, x + dx, y - h, 24., c(hex));
                    p.circle(
                        x + dx - 9.,
                        y - h - 6.,
                        4.,
                        color(lit(0xffffff, light), 0.55),
                    );
                }
                p.rect(rect(x - 15., y - 18., 30., 18.), 5., c(0x9a6248));
                p.lines(&[(x, y - 18.), (x, y)], 5., c(0xf4a0b8));
            }
            Decor::Dolls => {
                shade(p, 78.);
                p.rect(rect(x - 76., y - 24., 152., 24.), 3., c(0xd8504a));
                p.rect(rect(x - 62., y - 44., 124., 22.), 3., c(0xe4635a));
                for dx in [-50., 50.] {
                    let folded = [
                        (x + dx * 1.3 - 14., y - 106.),
                        (x + dx * 1.3 + 14., y - 106.),
                        (x + dx * 1.3 + 14., y - 44.),
                        (x + dx * 1.3 - 14., y - 44.),
                    ];
                    p.polygon(&folded, c(0xf2cf68));
                }
                p.rect(rect(x - 52., y - 110., 104., 68.), 2., c(0xf6da82));
                for (dx, robe, sash) in [(-25., 0x5a7ab8, 0x3c3a48), (25., 0xe8708c, 0xf2c14e)] {
                    let dx: f32 = dx;
                    p.polygon(
                        &[
                            (x + dx - 24., y - 44.),
                            (x + dx, y - 78.),
                            (x + dx + 24., y - 44.),
                        ],
                        c(robe),
                    );
                    p.circle(x + dx, y - 80., 12., c(0x3c3a48));
                    p.circle(x + dx, y - 77., 10., c(0xfde8d8));
                    for e in [-4., 4.] {
                        p.circle(x + dx + e, y - 77., 1.6, c(0x3c3a48));
                    }
                    p.rect(rect(x + dx - 5., y - 101., 10., 13.), 3., c(sash));
                }
                for (dx, hex) in [(-56., 0xf9b0c4), (0., 0xffffff), (56., 0x9ad08a)] {
                    p.polygon(&ellipse(x + dx, y - 27., 11., 6.), c(hex));
                }
            }
            Decor::Picnic => {
                let cloth = [
                    (x - 80., y - 58.),
                    (x + 92., y - 58.),
                    (x + 80., y),
                    (x - 96., y),
                ];
                p.polygon(&cloth, c(0x6fa8dc));
                for t in [0.33, 0.66] {
                    let line = [
                        (x - 80. - 16. * t, y - 58. + 58. * t),
                        (x + 92. - 12. * t, y - 58. + 58. * t),
                    ];
                    p.lines(&line, 5., color(lit(0xffffff, light), 0.5));
                }
                p.rect(rect(x - 58., y - 50., 46., 32.), 5., c(0x5a4038));
                for (dx, dy, hex) in [
                    (-48., -41., 0xffffff),
                    (-34., -41., 0xf6d258),
                    (-22., -41., 0xe8604c),
                    (-46., -28., 0x86c65a),
                    (-28., -28., 0xffffff),
                ] {
                    p.circle(x + dx, y + dy, 6., c(hex));
                }
                for i in 0..3 {
                    let y = y - 44. + i as f32 * 13.;
                    p.lines(&[(x + 12., y), (x + 66., y)], 2.5, c(0xd0a870));
                    for (k, hex) in [0xf9b0c4u32, 0xffffff, 0x9ad08a].into_iter().enumerate() {
                        p.circle(x + 26. + k as f32 * 13., y, 6.5, c(hex));
                    }
                }
            }
            Decor::Pole => {
                shade(p, 14.);
                p.rect(rect(x - 3.5, y - 186., 7., 186.), 3., c(0xd0d4da));
                p.circle(x, y - 190., 8., c(0xf2c14e));
            }
            Decor::Bamboo => {
                shade(p, 18.);
                let bend = |t: f32| (x - 6. + 42. * t * t, y - 186. * t);
                let stalk: Vec<_> = (0..=10).map(|i| bend(i as f32 / 10.)).collect();
                p.lines(&stalk, 7., c(0x74b45c));
                let cards = [
                    0xf28a9cu32,
                    0xf6d258,
                    0x8ac4ee,
                    0xffffff,
                    0xb99ae4,
                    0xf4a860,
                ];
                for i in 0..9 {
                    let (bx, by) = bend(0.3 + i as f32 * 0.078);
                    let s = if i % 2 == 0 { -1. } else { 1. };
                    let end = (bx + s * (44. - i as f32 * 2.), by + 6.);
                    p.lines(&[(bx, by), end], 2.4, c(0x74b45c));
                    for k in 1..4 {
                        let t = k as f32 / 3.;
                        let (lx, ly) = (bx + (end.0 - bx) * t, by + 6. * t);
                        p.polygon(
                            &[
                                (lx, ly - 3.),
                                (lx + s * 15., ly + 9.),
                                (lx - s * 3., ly + 3.),
                            ],
                            c(0x5a9e52),
                        );
                    }
                    let card = rect(end.0 - 5., end.1 + 3., 10., 25.);
                    p.rect(card, 1.5, c(cards[i % 6]));
                }
            }
            Decor::Stall => {
                shade(p, 64.);
                for dx in [-78., 78.] {
                    p.rect(rect(x + dx - 4., y - 118., 8., 118.), 2., c(0xb08458));
                }
                if glow {
                    p.rect(rect(x - 74., y - 104., 148., 62.), 0., color(0xffe2a0, 0.9));
                } else {
                    p.rect(rect(x - 74., y - 104., 148., 62.), 0., c(0xf6e6c4));
                }
                for (dx, hex) in [
                    (-48., 0xffffff),
                    (-16., 0xf9b8cc),
                    (16., 0xbfe2f6),
                    (48., 0xffffff),
                ] {
                    p.lines(&[(x + dx, y - 42.), (x + dx, y - 62.)], 3., c(0xc79a5c));
                    p.circle(x + dx, y - 74., 13., c(hex));
                }
                p.rect(rect(x - 86., y - 46., 172., 46.), 4., c(0xd8504a));
                p.rect(rect(x - 86., y - 46., 172., 9.), 3., c(0xf0dcb0));
                for i in 0..8 {
                    let l = x - 96. + i as f32 * 24.;
                    let hex = if i % 2 == 0 { 0xe4574c } else { 0xffffff };
                    p.rect(rect(l, y - 142., 24., 30.), 0., c(hex));
                    p.circle(l + 12., y - 112., 12., c(hex));
                }
            }
            Decor::Lanterns => {
                for dx in [-180., 180.] {
                    p.rect(rect(x + dx - 3., y - 116., 6., 116.), 2., c(0x9a7450));
                }
                let sag = |t: f32| (x - 180. + 360. * t, y - 114. + 80. * t * (1. - t));
                let rope: Vec<_> = (0..=16).map(|i| sag(i as f32 / 16.)).collect();
                p.lines(&rope, 2.4, c(0x6a5548));
                for i in 1..8 {
                    let (lx, ly) = sag(i as f32 / 8.);
                    let hex = if i % 2 == 0 { 0xfdf0d8 } else { 0xec5a4a };
                    let fill = if glow {
                        p.glow(lx, ly + 17., 12., 11., 0xffb060, 0.8);
                        color(mix(hex, 0xffd080, 0.35), 1.)
                    } else {
                        c(hex)
                    };
                    p.polygon(&ellipse(lx, ly + 17., 12., 14.), fill);
                    p.rect(rect(lx - 6., ly + 1., 12., 4.), 1., c(0x4a4048));
                    p.rect(rect(lx - 6., ly + 29., 12., 4.), 1., c(0x4a4048));
                }
            }
            Decor::Dumplings => {
                shade(p, 50.);
                // すすき
                p.rect(rect(x + 38., y - 34., 22., 34.), 7., c(0x8a9ab0));
                for (dx, dy) in [(4., -110.), (24., -116.), (-12., -96.)] {
                    let (from, to) = ((x + 49., y - 32.), (x + 46. + dx, y + dy));
                    p.lines(&[from, to], 2.4, c(0xb9a860));
                    for k in 0..5 {
                        let t = k as f32 * 6.;
                        p.polygon(
                            &ellipse(to.0 + dx * 0.1 + k as f32, to.1 + t, 6., 4.5),
                            c(0xf2e6c0),
                        );
                    }
                }
                p.polygon(
                    &[
                        (x - 52., y),
                        (x - 58., y - 24.),
                        (x + 18., y - 24.),
                        (x + 12., y),
                    ],
                    c(0xd9ab72),
                );
                p.rect(rect(x - 66., y - 32., 92., 10.), 3., c(0xe8c08a));
                for (row, n) in [(0, 4), (1, 3), (2, 2), (3, 1)] {
                    for i in 0..n {
                        let dx = (i as f32 - (n - 1) as f32 / 2.) * 18.;
                        p.circle(x - 20. + dx, y - 40. - row as f32 * 14., 10., c(0xe8e0d0));
                        p.circle(x - 21. + dx, y - 41. - row as f32 * 14., 9., c(0xffffff));
                    }
                }
            }
            Decor::Pumpkin(big) => {
                let s = if big { 1. } else { 0.5 };
                shade(p, 48. * s);
                if glow {
                    p.glow(x, y - 32. * s, 28. * s, 14. * s, 0xffa040, 0.6);
                }
                p.lines(
                    &[(x, y - 60. * s), (x + 7. * s, y - 78. * s)],
                    10. * s,
                    c(0x6a8a48),
                );
                for (dx, w, hex) in [
                    (-30., 22., 0xdc7826),
                    (30., 22., 0xdc7826),
                    (-14., 24., 0xea8a30),
                    (14., 24., 0xea8a30),
                    (0., 20., 0xf4993e),
                ] {
                    p.polygon(&ellipse(x + dx * s, y - 33. * s, w * s, 33. * s), c(hex));
                }
                let face = if glow {
                    color(0xffe680, 1.)
                } else {
                    c(0x5a3424)
                };
                for dx in [-1., 1.] {
                    let at = |a: f32, b: f32| (x + dx * a * s, y - b * s);
                    p.polygon(&[at(10., 38.), at(26., 38.), at(18., 52.)], face);
                }
                let mouth = [
                    (-28., 28.),
                    (-12., 24.),
                    (0., 26.),
                    (12., 24.),
                    (28., 28.),
                    (14., 11.),
                    (5., 14.),
                    (-5., 10.),
                    (-14., 13.),
                ];
                let mouth = mouth.map(|(a, b): (f32, f32)| (x + a * s, y - b * s));
                p.polygon(&mouth, face);
            }
        }
    }
}

/// 家の軒と戸の飾り。
pub fn house(p: &mut Painter, festival: Festival, x: f32, y: f32, light: Light, glow: bool) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let beads: &[u32] = match festival {
        Festival::NewYear => &[0xffffff, 0xe0524a],
        Festival::Setsubun => &[0xe8604c, 0x5a8fd0],
        Festival::Valentine => &[0xf0708c, 0xffffff],
        Festival::Dolls => &[0xf9a8c0, 0xffffff, 0x8ccf8a],
        Festival::Blossoms => &[0xf9b4ca, 0xffffff],
        Festival::Carps => &[0x5a8fd0, 0xe8604c, 0xffffff],
        Festival::Stars => &[0x6fb7e0, 0xf6d258, 0xf28ab0],
        Festival::Fireworks => &[0xec5a4a, 0xfdf0d8],
        Festival::Moon => &[0xf6dc7a, 0xffffff],
        Festival::Halloween => &[0xf08c32, 0x7a4fa0],
        Festival::Christmas => &[0xe0524a, 0xf6d258, 0x5cb868],
    };
    let shines = matches!(festival, Festival::Christmas | Festival::Fireworks);
    for i in 0..11 {
        let hex = beads[i % beads.len()];
        let (bx, by) = (x - 95. + i as f32 * 19., y - 88. + (i % 2) as f32 * 4.);
        if glow && shines {
            p.glow(bx, by, 5., 7., hex, 0.8);
            p.circle(bx, by, 5., color(mix(hex, 0xffffff, 0.3), 1.));
        } else {
            p.circle(bx, by, 5., c(hex));
        }
    }
    let door = y - 48.;
    match festival {
        Festival::Christmas => {
            for i in 0..12 {
                let (s, k) = (i as f32 * 30.).to_radians().sin_cos();
                p.circle(x + s * 9., door + k * 9., 4.5, c(0x4a9a58));
            }
            for (dx, dy) in [(-9., -2.), (8., -5.), (3., 9.)] {
                p.circle(x + dx, door + dy, 2.4, c(0xe8584c));
            }
            p.polygon(
                &[(x - 8., door + 6.), (x, door + 10.), (x - 7., door + 15.)],
                c(0xe0524a),
            );
            p.polygon(
                &[(x + 8., door + 6.), (x, door + 10.), (x + 7., door + 15.)],
                c(0xe0524a),
            );
        }
        Festival::NewYear => {
            p.pills(&[rect(x - 17., door - 7., 34., 7.)], c(0xe2c274));
            for dx in [-9., 9.] {
                let z = [
                    (x + dx, door),
                    (x + dx + 4., door + 6.),
                    (x + dx - 2., door + 9.),
                    (x + dx + 3., door + 16.),
                ];
                p.lines(&z, 3., c(0xffffff));
            }
            p.circle(x, door - 3., 6., c(0xf5953a));
        }
        Festival::Valentine => heart(p, x, door, 10., c(0xf0708c)),
        Festival::Stars => star(p, x, door, 11., c(0xf6d258)),
        _ => {}
    }
}

/// 島の大きな木のクリスマスの飾りの位置 (足もとからの差)。
pub const ORNAMENTS: [(f32, f32); 14] = [
    (-118., -150.),
    (-82., -112.),
    (-78., -176.),
    (-52., -232.),
    (-40., -140.),
    (-14., -190.),
    (-6., -104.),
    (14., -262.),
    (26., -146.),
    (44., -208.),
    (66., -112.),
    (84., -168.),
    (92., -226.),
    (122., -138.),
];
pub const BULBS: [u32; 4] = [0xe8584c, 0xf6d258, 0x7ab8f0, 0xffffff];

pub fn christmas_tree(p: &mut Painter, x: f32, y: f32, light: Light, glow: bool) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    for (from, to, dip) in [
        (-108., 116., -128.),
        (-104., 108., -182.),
        (-62., 72., -240.),
    ] {
        let line: Vec<_> = (0..=14)
            .map(|i| i as f32 / 14.)
            .map(|t| {
                (
                    x + from + (to - from) * t,
                    y + dip - 16. + 64. * t * (1. - t),
                )
            })
            .collect();
        p.lines(&line, 4., c(0xf4dc90));
    }
    for (i, (dx, dy)) in ORNAMENTS.into_iter().enumerate() {
        let hex = BULBS[i % 4];
        if glow {
            p.glow(x + dx, y + dy, 8., 10., hex, 0.8);
            p.circle(x + dx, y + dy, 8., color(mix(hex, 0xffffff, 0.25), 1.));
        } else {
            p.circle(x + dx, y + dy, 8.5, c(hex));
            p.circle(
                x + dx - 2.5,
                y + dy - 3.,
                2.5,
                color(lit(0xffffff, light), 0.7),
            );
        }
    }
    if glow {
        p.glow(x, y - 292., 18., 14., 0xffe27a, 0.9);
        star(p, x, y - 292., 26., color(0xffe680, 1.));
    } else {
        star(p, x, y - 292., 26., c(0xf8d44a));
    }
}

/// 積もった雪。`points` は屋根の上の線。
pub fn cap(p: &mut Painter, points: &[(f32, f32)], bottom: f32, level: u8, light: Light) {
    let deep = f32::from(level) * 0.24;
    let mut shape = points.to_vec();
    shape.extend(points.iter().rev().enumerate().map(|(i, (x, y))| {
        let wave = if i % 2 == 0 { 0. } else { 7. };
        (*x, y + (bottom - y) * deep + wave)
    }));
    p.polygon(&shape, color(lit(0xf8fbff, light), 1.));
}

pub fn heart(p: &mut Painter, x: f32, y: f32, r: f32, c: Rgba32) {
    let points: Vec<_> = (0..32)
        .map(|i| (i as f32 / 32. * std::f32::consts::TAU).sin_cos())
        .map(|(s, k)| {
            let k2 = 2. * k * k - 1.;
            let (k3, k4) = (4. * k * k * k - 3. * k, 2. * k2 * k2 - 1.);
            let up = 13. * k - 5. * k2 - 2. * k3 - k4;
            (x + s * s * s * r, y - up / 16. * r)
        })
        .collect();
    p.polygon(&points, c);
}

pub fn star(p: &mut Painter, x: f32, y: f32, r: f32, c: Rgba32) {
    let points: Vec<_> = (0..10)
        .map(|i| {
            let (s, k) = (i as f32 * 36.).to_radians().sin_cos();
            let r = if i % 2 == 0 { r } else { r * 0.48 };
            (x + s * r, y - k * r)
        })
        .collect();
    p.polygon(&points, c);
}

/// 飾りを描く範囲。
pub fn area(decor: Decor, x: f32, y: f32) -> Rect {
    let (w, h) = decor.size();
    rect(x - w / 2., y - h + 14., w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::Fonts;
    use raden::{Image, PipelineRuntime, PixelFormat};

    /// 絵が範囲の中に収まっていないと、置いたときに端が切れる。
    #[test]
    fn decorations_fit_their_areas() {
        let looks = Festival::ALL.map(|f| Look {
            festival: Some(f),
            snow: 3,
            ..Look::default()
        });
        for (decor, ..) in looks.into_iter().flat_map(list) {
            for glow in [false, true] {
                let mut image = Image::new(960, 540, PixelFormat::Prgb32);
                let (mut rt, fonts) = (PipelineRuntime::new(), Fonts::load().unwrap());
                let mut p = Painter::new(&mut image, &mut rt, &fonts);
                decor.draw(&mut p, (900., 600.), [1.; 3], glow);
                let r = area(decor, 900., 600.);
                for (i, px) in image.data().as_chunks::<4>().0.iter().enumerate() {
                    let (x, y) = ((i % 960) as f32 * 2., (i / 960) as f32 * 2.);
                    let inside = x >= r.x - 2. && x <= r.x + r.w && y >= r.y - 2. && y <= r.y + r.h;
                    assert!(*px == [0; 4] || inside, "{decor:?} {glow} {x} {y} {r:?}");
                }
            }
        }
    }
}
