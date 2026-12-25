//! 島の絵。動かない物は描き置き、変わった所だけを描き直す。
use crate::{
    card::Card,
    chara::{self, Bubbles, Light, Pose, arrange, ellipse, lit},
    decor::{self, Decor, Look},
    garden,
    island::Work,
    paint::{Align, Face, Layer, Painter, Rect, color, mix, rect},
    play::Play,
    season::{Festival, Season},
    villager::{Action, Place, Who},
    visit::{Guest, Visit},
    world::{Weather, World, roads},
};

const SCREEN: Rect = rect(0., 0., 1920., 1080.);
/// 音を消すボタン。
pub const SOUND: Rect = rect(1846., 4., 54., 54.);

/// ニュースの番組のボタン。
pub const READ: Rect = rect(1784., 4., 54., 54.);

/// ニュースの帯。
pub const NEWS: Rect = rect(0., 1036., 1920., 44.);

/// ニュースの帯に出すもの。見出しは、左の端の場所と文。
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub from: String,
    pub lines: Vec<(f32, String)>,
}

impl Strip {
    pub const SIZE: f32 = 24.;

    fn draw(&self, p: &mut Painter) {
        let y = NEWS.y + 5.;
        let white = color(0xffffff, 1.);
        p.rect(NEWS, 0., color(0x20405a, 0.55));
        for (x, line) in &self.lines {
            p.text(*x, y, Self::SIZE, Face::Regular, Align::Left, white, line);
            p.circle(x - 55., NEWS.y + 22., 4., color(0xffd45a, 0.9));
        }
        // 見出しは、配信元の名前の下をくぐって消える
        let w = p.measure(20., Face::Bold, &self.from) + 44.;
        p.rect(rect(NEWS.x, NEWS.y, w, NEWS.h), 0., color(0x20405a, 1.));
        p.text(22., y + 3., 20., Face::Bold, Align::Left, white, &self.from);
    }
}

/// 今日のできごとの枠。左の海の、クジラの出る所より上。
const LOG: Rect = rect(12., 152., 230., 664.);

/// できごと 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub time: String,
    pub who: Vec<Who>,
    pub lines: Vec<String>,
}

impl Note {
    fn height(&self) -> f32 {
        36. + self.lines.len() as f32 * 26.
    }

    fn names(&self) -> String {
        if self.who.len() == Who::ALL.len() {
            return "みんな".into();
        }
        let names: Vec<_> = self.who.iter().map(|w| w.name()).collect();
        names.join("・")
    }
}

fn draw_log(p: &mut Painter, notes: &[Note]) {
    // 入る分だけ、新しい順に出す
    let mut bottom = LOG.y + 48.;
    let fits = |note: &&Note| {
        bottom += note.height();
        bottom <= LOG.y + LOG.h
    };
    let notes: Vec<_> = notes.iter().take_while(fits).collect();
    let height = 48. + notes.iter().map(|n| n.height()).sum::<f32>();
    p.rect(
        rect(LOG.x, LOG.y, LOG.w, height),
        22.,
        color(0x20405a, 0.42),
    );
    let (white, soft) = (color(0xffffff, 1.), color(0xd8e8f4, 1.));
    let x = LOG.x + 14.;
    let mut y = LOG.y + 12.;
    p.text(x, y, 18., Face::Bold, Align::Left, white, "今日のできごと");
    y += 34.;
    for note in notes {
        let hex = match note.who[..] {
            [Who::Mochi] => 0xd9a06a,
            [Who::Sora] => 0x9ad4f8,
            [Who::Tsumugi] => 0xffa24a,
            [Who::Nami] => 0xffe27a,
            _ => 0xffffff,
        };
        p.pills(&[rect(x, y + 3., 4., note.height() - 14.)], color(hex, 1.));
        let head = format!("{} {}", note.time, note.names());
        p.text(x + 12., y, 16., Face::Regular, Align::Left, soft, &head);
        for (i, line) in note.lines.iter().enumerate() {
            let y = y + 23. + i as f32 * 26.;
            p.text(x + 12., y, 19., Face::Regular, Align::Left, white, line);
        }
        y += note.height();
    }
}

/// 島の輪郭。
const ISLAND: [(f32, f32); 14] = [
    (250., 420.),
    (420., 270.),
    (700., 205.),
    (980., 190.),
    (1260., 200.),
    (1530., 270.),
    (1700., 420.),
    (1740., 620.),
    (1690., 820.),
    (1500., 950.),
    (1180., 985.),
    (820., 1000.),
    (470., 950.),
    (250., 760.),
];
const POND: (f32, f32, f32, f32) = (1440., 800., 185., 88.);
const FIELD: Rect = rect(330., 635., 280., 112.);

/// 時刻ごとの光の色。
const LIGHTS: [(f32, Light); 9] = [
    (0., [0.47, 0.54, 0.77]),
    (4.5, [0.47, 0.54, 0.77]),
    (6.3, [1.00, 0.84, 0.78]),
    (8.5, [1.00, 1.00, 1.00]),
    (15.5, [1.00, 1.00, 1.00]),
    (17.6, [1.00, 0.84, 0.77]),
    (19.2, [0.62, 0.56, 0.76]),
    (21., [0.47, 0.54, 0.77]),
    (24., [0.47, 0.54, 0.77]),
];

/// 島を照らす色。描き直しを減らすため、10 分ごとに変わる。
pub fn light(hour: f32, weather: Weather) -> Light {
    let hour = (hour * 6.).floor() / 6.;
    let i = (1..LIGHTS.len() - 1).find(|i| hour < LIGHTS[*i].0);
    let i = i.unwrap_or(LIGHTS.len() - 1);
    let ((h0, a), (h1, b)) = (LIGHTS[i - 1], LIGHTS[i]);
    let t = (hour - h0) / (h1 - h0);
    let sky = match weather {
        Weather::Sunny => [1.; 3],
        Weather::Cloudy => [0.88, 0.90, 0.93],
        Weather::Rain => [0.72, 0.78, 0.86],
        Weather::Snow => [0.86, 0.91, 0.98],
    };
    std::array::from_fn(|k| (a[k] + (b[k] - a[k]) * t) * sky[k])
}

fn dark(hour: f32) -> bool {
    !(6. ..18.).contains(&hour)
}

/// 点を通るなめらかな輪。
fn smooth(points: &[(f32, f32)], grow: f32) -> Vec<(f32, f32)> {
    let n = points.len();
    let (cx, cy) = (975., 600.);
    let at = |i: usize| {
        let (x, y) = points[i % n];
        let far = (x - cx).hypot(y - cy);
        (x + (x - cx) / far * grow, y + (y - cy) / far * grow)
    };
    let mut out = vec![];
    for i in 0..n {
        let (a, b, c, d) = (at(i + n - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..10 {
            let t = k as f32 / 10.;
            let f = |a: f32, b: f32, c: f32, d: f32| {
                b + 0.5
                    * t
                    * (c - a + t * (2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a)))
            };
            out.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
        }
    }
    out
}

/// 立っている物。`base` より手前 (下) にいる住人が、この前に出る。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    House(Who),
    BigTree,
    Tree(u8),
    Bush(u8),
    Lamp,
    Swing,
    Castle,
    Work(Work, u8),
    Decor(Decor),
}

struct Prop {
    thing: Thing,
    x: f32,
    base: f32,
    area: Rect,
    layer: Layer<(Light, bool)>,
}

fn props(look: Look) -> Vec<Prop> {
    let mut list = vec![];
    let mut add = |thing, x: f32, base: f32| {
        let (w, h) = match thing {
            Thing::House(_) => (230., 250.),
            Thing::BigTree => (330., 350.),
            Thing::Tree(_) => (150., 190.),
            Thing::Bush(_) => (100., 60.),
            Thing::Lamp => (50., 150.),
            Thing::Swing => (200., 212.),
            Thing::Castle => (110., 90.),
            Thing::Work(work, stage) => garden::places(work, stage)[0].0,
            Thing::Decor(decor) => decor.size(),
        };
        list.push(Prop {
            thing,
            x,
            base,
            area: rect(x - w / 2., base - h + 14., w, h),
            layer: Layer::default(),
        });
    };
    for (who, x, y) in [
        (Who::Mochi, 400., 455.),
        (Who::Sora, 760., 385.),
        (Who::Tsumugi, 1160., 385.),
        (Who::Nami, 1510., 465.),
    ] {
        add(Thing::House(who), x, y);
    }
    add(Thing::BigTree, 755., 872.);
    add(Thing::Lamp, 1085., 548.);
    add(Thing::Swing, 1318., 668.);
    if look.snow == 0 {
        add(Thing::Castle, 520., 852.);
    }
    for (i, (x, y)) in [
        (585., 325.),
        (960., 300.),
        (1335., 330.),
        (1655., 610.),
        (310., 590.),
        (1010., 945.),
    ]
    .into_iter()
    .enumerate()
    {
        add(Thing::Tree(i as u8), x, y);
    }
    let bushes = [
        (270., 520.),
        (560., 480.),
        (1330., 460.),
        (1640., 720.),
        (1200., 950.),
        (606., 948.),
        (330., 830.),
    ];
    for (i, (x, y)) in bushes.into_iter().enumerate() {
        add(Thing::Bush(i as u8), x, y);
    }
    for (work, stage) in Work::ALL.into_iter().zip(look.works) {
        for (_, (x, y)) in garden::places(work, stage) {
            add(Thing::Work(work, stage), x, y);
        }
    }
    for (decor, x, y) in decor::list(look) {
        add(Thing::Decor(decor), x, y);
    }
    list
}

impl Prop {
    fn draw(&self, p: &mut Painter, light: Light, glow: bool, look: Look) {
        let (x, y) = (self.x, self.base);
        let c = |hex: u32| color(lit(hex, light), 1.);
        let shade = |p: &mut Painter, w: f32, h: f32| {
            p.polygon(&ellipse(x, y, w, h), color(0x1c2430, 0.18));
        };
        let leaves = |p: &mut Painter, parts: &[(f32, f32, f32)], hex: u32| {
            for (dx, dy, r) in parts {
                p.circle(x + dx, y + dy + 5., *r, c(mix(hex, 0x1f4a3a, 0.35)));
            }
            for (dx, dy, r) in parts {
                p.circle(x + dx, y + dy, r - 2., c(hex));
            }
            for (dx, dy, r) in parts {
                p.circle(
                    x + dx - r * 0.25,
                    y + dy - r * 0.3,
                    r * 0.5,
                    color(lit(0xffffff, light), 0.12),
                );
            }
            if look.snow > 0 {
                let deep = f32::from(look.snow) / 3.;
                for (dx, dy, r) in parts {
                    let (w, h) = (r * (0.55 + 0.25 * deep), r * (0.2 + 0.25 * deep));
                    let at = (x + dx, y + dy - r * 0.95 + h);
                    p.polygon(&ellipse(at.0, at.1, w, h), c(0xf8fbff));
                }
            }
        };
        match self.thing {
            Thing::Decor(decor) => decor.draw(p, (x, y), light, glow),
            Thing::Work(work, stage) => {
                garden::work(p, light, (work, stage), (x, y), glow, look);
            }
            Thing::Bush(i) => {
                shade(p, 42., 8.);
                leaves(
                    p,
                    &[(-20., -14., 18.), (18., -14., 18.), (0., -20., 22.)],
                    mix(0x6fae5c, look.grass(), 0.25),
                );
                let flower = look.flower(i);
                for (dx, dy) in [(-22., -18.), (2., -28.), (20., -14.), (-4., -10.)] {
                    p.circle(x + dx, y + dy, 4.5, c(flower));
                    p.circle(x + dx, y + dy, 1.8, c(0xf0b040));
                }
            }
            Thing::Tree(i) => {
                shade(p, 48., 11.);
                p.rect(rect(x - 9., y - 52., 18., 52.), 6., c(0x94694a));
                let Some(hex) = look.leaves(i) else {
                    // 葉の落ちた枝
                    let at = |dx: f32, dy: f32| (x + dx, y - dy);
                    for (from, to, width) in [
                        (at(0., 46.), at(2., 128.), 9.),
                        (at(0., 58.), at(-36., 104.), 7.),
                        (at(1., 66.), at(36., 112.), 7.),
                        (at(-18., 81.), at(-20., 122.), 4.5),
                        (at(-27., 93.), at(-50., 98.), 4.),
                        (at(18., 88.), at(22., 130.), 4.5),
                        (at(26., 98.), at(50., 104.), 4.),
                        (at(1., 100.), at(-10., 138.), 4.),
                    ] {
                        p.lines(&[from, to], width, c(0x94694a));
                        if look.snow > 0 {
                            let up = |(x, y): (f32, f32)| (x, y - width * 0.6);
                            let thick = 1.5 + f32::from(look.snow);
                            p.lines(&[up(from), up(to)], thick, c(0xf8fbff));
                        }
                    }
                    return;
                };
                leaves(
                    p,
                    &[
                        (-28., -72., 34.),
                        (28., -72., 34.),
                        (0., -112., 40.),
                        (0., -70., 34.),
                    ],
                    hex,
                );
            }
            Thing::BigTree => {
                shade(p, 110., 20.);
                let trunk = [
                    (x - 24., y),
                    (x - 16., y - 110.),
                    (x + 16., y - 110.),
                    (x + 26., y),
                ];
                p.polygon(&trunk, c(0x8c6244));
                p.lines(&[(x - 6., y - 20.), (x - 3., y - 80.)], 4., c(0x775238));
                let crown = [
                    (-92., -140., 58.),
                    (92., -140., 58.),
                    (-46., -196., 66.),
                    (46., -200., 68.),
                    (0., -236., 60.),
                    (0., -140., 66.),
                ];
                let hex = match look.season {
                    Season::Spring | Season::Summer => 0x74b35e,
                    Season::Autumn => 0xa9ae52,
                    Season::Winter => 0x5b9a62,
                };
                leaves(p, &crown, hex);
                if look.festival == Some(Festival::Christmas) {
                    decor::christmas_tree(p, x, y, light, glow);
                }
                let fruit = matches!(look.season, Season::Summer | Season::Autumn);
                for (dx, dy) in [
                    (-70., -150.),
                    (62., -170.),
                    (8., -222.),
                    (-18., -120.),
                    (100., -118.),
                ] {
                    if look.season == Season::Spring {
                        p.circle(x + dx, y + dy, 6.5, c(0xffffff));
                        p.circle(x + dx, y + dy, 2.5, c(0xf6d258));
                    }
                    if !fruit {
                        continue;
                    }
                    p.circle(x + dx, y + dy, 8., c(0xf06a5a));
                    p.circle(
                        x + dx - 2.,
                        y + dy - 2.5,
                        2.5,
                        color(lit(0xffffff, light), 0.6),
                    );
                }
            }
            Thing::Swing => {
                let bar = y - 176.;
                for s in [-1., 1.] {
                    for out in [88., 54.] {
                        let foot = (x + s * out, y - if out < 60. { 6. } else { 0. });
                        p.polygon(&ellipse(foot.0, foot.1, 9., 3.), color(0x1c2430, 0.18));
                        p.lines(&[foot, (x + s * 68., bar)], 7., c(0x6fb7e0));
                    }
                }
                p.lines(&[(x - 74., bar), (x + 74., bar)], 9., c(0xf2c14e));
                if look.snow > 0 {
                    p.lines(&[(x - 74., bar - 6.), (x + 74., bar - 6.)], 6., c(0xf8fbff));
                }
                // だれも乗っていないとき
                if !glow {
                    for s in [-1., 1.] {
                        p.lines(
                            &[(x + s * 34., bar), (x + s * 34., y - 15.)],
                            3.,
                            c(0xd9c08c),
                        );
                    }
                    p.lines(&[(x - 38., y - 13.), (x + 38., y - 13.)], 7., c(0xa8744a));
                }
            }
            Thing::Castle => {
                let sand = 0xe6cc92;
                p.polygon(&ellipse(x, y, 44., 9.), c(mix(sand, 0x9a7a50, 0.2)));
                for (dx, w, h) in [(-24., 22., 34.), (24., 22., 34.), (0., 30., 50.)] {
                    let (l, t) = (x + dx - w / 2., y - h);
                    p.rect(
                        rect(l, t, w, h),
                        2.,
                        c(if dx == 0. { sand } else { 0xdcc084 }),
                    );
                    for i in 0..3 {
                        let step = w / 3.;
                        p.rect(
                            rect(l + i as f32 * step + 1., t - 6., step - 2., 7.),
                            1.,
                            c(sand),
                        );
                    }
                }
                p.rect(rect(x - 6., y - 17., 12., 17.), 6., c(0x9a7a50));
                p.lines(&[(x, y - 54.), (x, y - 70.)], 2.4, c(0x8a6244));
                p.polygon(
                    &[(x, y - 70.), (x + 15., y - 65.), (x, y - 60.)],
                    c(0xe8604c),
                );
            }
            Thing::Lamp => {
                shade(p, 16., 5.);
                p.rect(rect(x - 3., y - 92., 6., 92.), 3., c(0x5a5560));
                if glow {
                    p.glow(x, y - 104., 10., 9., 0xffd27a, 0.9);
                }
                let bulb = if glow {
                    color(0xfff0b8, 1.)
                } else {
                    c(0xf4f0e2)
                };
                p.circle(x, y - 104., 12., bulb);
                p.rect(rect(x - 9., y - 122., 18., 6.), 3., c(0x5a5560));
            }
            Thing::House(who) => {
                let (roof, wall) = match who {
                    Who::Mochi => (0xc98a5a, 0xf7e6c8),
                    Who::Sora => (0x7fb8dc, 0xfdf4ec),
                    Who::Tsumugi => (0xe9a25a, 0xf6ead8),
                    Who::Nami => (0x5a7ea8, 0xeaf1f5),
                };
                shade(p, 104., 13.);
                // 屋根に、住んでいる子の耳を付ける
                for dx in [-1., 1.] {
                    match who {
                        Who::Mochi => p.circle(x + dx * 50., y - 184., 20., c(roof)),
                        Who::Sora => p.polygon(&ellipse(x + dx * 24., y - 200., 12., 32.), c(roof)),
                        Who::Tsumugi => {
                            let ear = [
                                (x + dx * 74., y - 150.),
                                (x + dx * 60., y - 214.),
                                (x + dx * 18., y - 180.),
                            ];
                            p.polygon(&ear, c(roof));
                        }
                        Who::Nami => {}
                    }
                }
                p.rect(rect(x - 80., y - 112., 160., 112.), 14., c(wall));
                p.rect(
                    rect(x - 80., y - 16., 160., 16.),
                    6.,
                    c(mix(wall, 0x9a7a60, 0.35)),
                );
                let top = [
                    (x - 104., y - 100.),
                    (x - 78., y - 162.),
                    (x - 40., y - 188.),
                    (x, y - 194.),
                    (x + 40., y - 188.),
                    (x + 78., y - 162.),
                    (x + 104., y - 100.),
                ];
                p.polygon(&top, c(roof));
                if look.snow > 0 {
                    decor::cap(p, &top[1..6], y - 104., look.snow, light);
                }
                p.pills(
                    &[rect(x - 106., y - 108., 212., 16.)],
                    c(mix(roof, 0x3a2c28, 0.18)),
                );
                if who == Who::Nami {
                    // 旗
                    p.rect(rect(x - 2., y - 228., 4., 38.), 2., c(0x5a5560));
                    p.polygon(
                        &[(x + 2., y - 228.), (x + 32., y - 218.), (x + 2., y - 208.)],
                        c(0xf2c14e),
                    );
                }
                p.rect(rect(x - 20., y - 64., 40., 64.), 18., c(0x9a6b4a));
                p.circle(x + 11., y - 30., 3., c(0xf2d08a));
                for dx in [-52., 52.] {
                    let pane = rect(x + dx - 15., y - 76., 30., 30.);
                    if glow {
                        p.glow(x + dx, y - 61., 14., 14., 0xffd27a, 0.8);
                    }
                    let glass = if glow {
                        color(0xffe29a, 1.)
                    } else {
                        c(0xa9d6e8)
                    };
                    p.bordered(pane, 7., glass, 3.5, c(0xffffff));
                    p.rect(rect(x + dx - 1.5, y - 74., 3., 26.), 0., c(0xffffff));
                }
                if let Some(festival) = look.festival {
                    decor::house(p, festival, x, y, light, glow);
                }
            }
        }
    }
}

/// 海、島、道、池、畑。
fn ground(p: &mut Painter, light: Light, look: Look) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    p.bands(SCREEN, lit(0x5fbcd6, light), lit(0x3f9cc4, light));
    p.polygon(&smooth(&ISLAND, 62.), color(lit(0x8fd8e4, light), 0.55));
    p.polygon(&smooth(&ISLAND, 34.), c(0xc4eef0));
    p.polygon(&smooth(&ISLAND, 24.), c(0xf3e2b8));
    p.polygon(&smooth(&ISLAND, -10.), c(mix(look.grass(), 0x4a9a4a, 0.15)));
    p.polygon(&smooth(&ISLAND, -34.), c(look.grass()));
    // 草むら
    for i in 0..90u32 {
        let (a, b) = (
            i.wrapping_mul(2654435761) >> 8,
            i.wrapping_mul(1597334677) >> 9,
        );
        let (x, y) = (330. + (a % 1290) as f32, 330. + (b % 580) as f32);
        let round = ((x - 975.) / 690.).powi(2) + ((y - 600.) / 350.).powi(2);
        if round < 0.9 {
            for (dx, tip) in [(-5., -8.), (0., -2.), (5., 7.)] {
                p.lines(
                    &[(x + dx, y), (x + dx + tip * 0.4, y - 10.)],
                    2.4,
                    c(mix(look.grass(), 0x3a8a44, 0.3)),
                );
            }
        }
    }
    let snow = look.white();
    if snow > 0. {
        p.polygon(
            &smooth(&ISLAND, 20.),
            color(lit(0xf4f8ff, light), snow * 0.45),
        );
        p.polygon(&smooth(&ISLAND, -10.), color(lit(0xf4f8ff, light), snow));
    }
    // 道は、雪がかいてある
    for (width, hex) in [(46., 0xd9c492), (38., 0xead8a8)] {
        let hex = mix(hex, 0xf4f8ff, snow * 0.45);
        for [a, b] in roads() {
            p.lines(&[a, b], width, c(hex));
            for (x, y) in [a, b] {
                p.circle(x, y, width / 2., c(hex));
            }
        }
        let wide = width - 38.;
        p.polygon(&ellipse(940., 592., 165. + wide, 58. + wide / 2.), c(hex));
        p.polygon(&ellipse(1160., 806., 105. + wide, 50. + wide / 2.), c(hex));
    }
    for i in 0..26 {
        let a = i as f32 * 2.4;
        let r = (i as f32 / 26.).sqrt();
        let at = (940. + a.cos() * r * 145., 592. + a.sin() * r * 46.);
        p.polygon(&ellipse(at.0, at.1, 11., 5.), c(0xdcc894));
    }
    // 砂場
    p.rect(
        rect(442., 820., 156., 64.),
        16.,
        c(mix(0xb98a5a, 0xf4f8ff, snow * 0.4)),
    );
    p.rect(
        rect(450., 826., 140., 50.),
        11.,
        c(mix(0xf0dcaa, 0xf4f8ff, snow)),
    );
    // 池
    let (x, y, rx, ry) = POND;
    p.polygon(&ellipse(x, y, rx + 12., ry + 9.), c(0xcdb98a));
    p.polygon(&ellipse(x, y + 3., rx, ry), c(0x5fb4d4));
    p.polygon(&ellipse(x, y + 8., rx - 12., ry - 10.), c(0x74c4e0));
    for (dx, dy, r) in [(110., -30., 20.), (134., 4., 15.), (90., 46., 18.)] {
        p.polygon(&ellipse(x + dx, y + dy, r, r * 0.5), c(0x6cb56a));
        if look.season == Season::Summer {
            p.polygon(
                &ellipse(x + dx, y + dy - 4., r * 0.35, r * 0.28),
                c(0xf9c0d0),
            );
        }
    }
    garden::field(p, light, look, FIELD);
}

/// 毎秒何度か変わる小さな物。同じ値なら同じ絵になる。
#[derive(Clone, Debug, PartialEq)]
enum Moving {
    Pose(Pose, Light),
    Bubble(Bubbles),
    Card(Box<Card>),
    /// 描き置きの物の様子が変わった (窓の明かり)。
    Lit(usize, bool),
    Wave {
        x: f32,
        y: f32,
        w: f32,
        light: Light,
    },
    Glint {
        x: f32,
        y: f32,
        alpha: f32,
    },
    Snore {
        x: f32,
        y: f32,
        beat: u8,
        light: Light,
    },
    Drop {
        x: f32,
        y: f32,
    },
    Ripple {
        x: f32,
        y: f32,
        r: f32,
    },
    Flake {
        x: f32,
        y: f32,
        r: f32,
    },
    Butterfly {
        x: f32,
        y: f32,
        open: bool,
        hex: u32,
        light: Light,
    },
    Firefly {
        x: f32,
        y: f32,
        alpha: f32,
    },
    /// 散る花びらと落ち葉。
    Leaf {
        x: f32,
        y: f32,
        flat: f32,
        hex: u32,
        light: Light,
    },
    /// 花火の 1 発。`t` は開き始めてからの割合。
    Burst {
        x: f32,
        y: f32,
        t: f32,
        hex: u32,
    },
    Bat {
        x: f32,
        y: f32,
        open: bool,
    },
    Carp {
        x: f32,
        y: f32,
        size: f32,
        beat: u8,
        hex: u32,
        light: Light,
    },
    /// 池にうつる月。
    Moon(f32),
    /// 木の飾りのまたたき。
    Twinkle {
        x: f32,
        y: f32,
        alpha: f32,
    },
    Clock(String, bool),
    /// あしたの天気。
    Forecast(Weather, String, bool),
    News(Strip),
    Log(Vec<Note>),
    /// 音のボタン。真なら消している。
    Sound(bool),
    /// ニュースの番組のボタン。真なら流している。
    Read(bool),
    /// クジラ。`t` は来てからの秒数。
    Whale {
        x: f32,
        t: f32,
        light: Light,
    },
    /// はねているイルカ。`turn` は体の向き。
    Dolphin {
        x: f32,
        y: f32,
        turn: f32,
        side: f32,
        light: Light,
    },
    /// 海の上に広がる輪。
    Foam {
        x: f32,
        y: f32,
        r: f32,
    },
    Bird {
        x: f32,
        y: f32,
        flap: f32,
        side: f32,
        season: Season,
        light: Light,
    },
    /// 鳥の影。
    Shade(f32, f32),
}

/// 海のお客さんが顔を出す高さ。
const SEA: f32 = 985.;

/// 花火の広がる大きさ。
const BURST: f32 = 92.;

impl Moving {
    fn bounds(&self, props: &[Prop]) -> Rect {
        let around = |x: f32, y: f32, w: f32, h: f32| rect(x - w, y - h, w * 2., h * 2.);
        match self {
            Moving::Pose(pose, _) => pose.bounds(),
            Moving::Bubble(b) => b.bounds(),
            Moving::Card(_) => crate::card::AREA,
            Moving::Lit(i, _) => props[*i].area,
            Moving::Wave { x, y, w, .. } => rect(x - 3., y - 8., w + 6., 16.),
            Moving::Glint { x, y, .. } => around(*x, *y, 18., 4.),
            Moving::Snore { x, y, .. } => rect(x - 12., y - 40., 50., 54.),
            Moving::Drop { x, y } => rect(x - 7., y - 2., 10., 28.),
            Moving::Flake { x, y, r } => around(*x, *y, r + 2., r + 2.),
            Moving::Ripple { x, y, r } => around(*x, *y, r + 3., r * 0.5 + 3.),
            Moving::Butterfly { x, y, .. } => around(*x, *y, 16., 12.),
            Moving::Firefly { x, y, .. } => around(*x, *y, 16., 16.),
            Moving::Leaf { x, y, .. } => around(*x, *y, 9., 9.),
            Moving::Burst { x, y, .. } => around(*x, *y, BURST + 8., BURST + 22.),
            Moving::Bat { x, y, .. } => around(*x, *y, 26., 18.),
            Moving::Carp { x, y, size, .. } => rect(x - 4., y - 22., size + 12., 44.),
            Moving::Moon(x) => around(*x, POND.1 + 8., 44., 24.),
            Moving::Twinkle { x, y, .. } => around(*x, *y, 14., 14.),
            Moving::Clock(..) => rect(24., 20., 760., 64.),
            Moving::Forecast(..) => rect(24., 84., 760., 56.),
            Moving::News(_) => NEWS,
            Moving::Log(_) => LOG,
            Moving::Sound(_) => SOUND,
            Moving::Read(_) => READ,
            Moving::Whale { x, .. } => rect(x - 130., SEA - 160., 260., 184.),
            Moving::Dolphin { x, y, .. } => around(*x, *y, 44., 44.),
            Moving::Foam { x, y, r } => around(*x, *y, r + 3., r * 0.4 + 3.),
            Moving::Bird { x, y, .. } => around(*x, *y, 60., 46.),
            Moving::Shade(x, y) => around(*x, *y, 28., 10.),
        }
    }

    /// 地面に貼り付いていて、住人や家より先に描くもの。
    fn flat(&self) -> bool {
        matches!(
            self,
            Moving::Wave { .. }
                | Moving::Glint { .. }
                | Moving::Ripple { .. }
                | Moving::Moon(_)
                | Moving::Shade(..)
                | Moving::Foam { .. }
        )
    }

    fn draw(&self, p: &mut Painter) {
        match self {
            Moving::Pose(pose, light) => pose.draw(p, *light),
            Moving::Bubble(b) => b.draw(p),
            Moving::Card(card) => card.draw(p),
            Moving::Lit(..) => {}
            Moving::Wave { x, y, w, light } => {
                let line: Vec<_> = (0..=6)
                    .map(|i| i as f32 / 6.)
                    .map(|t| (x + w * t, y + (t * 9.42).sin() * 3.))
                    .collect();
                p.lines(&line, 3., color(lit(0xffffff, *light), 0.5));
            }
            Moving::Glint { x, y, alpha } => {
                p.pills(&[rect(x - 15., y - 1.5, 30., 3.)], color(0xffffff, *alpha));
            }
            Moving::Snore { x, y, beat, light } => chara::zzz(p, *x, *y, *beat, *light),
            Moving::Drop { x, y } => {
                p.lines(&[(x + 1., *y), (x - 4., y + 24.)], 2., color(0xdcecf8, 0.5))
            }
            Moving::Flake { x, y, r } => p.polygon(&ellipse(*x, *y, *r, *r), color(0xffffff, 0.9)),
            Moving::Ripple { x, y, r } => {
                let mut ring = ellipse(*x, *y, *r, r * 0.45);
                ring.push(ring[0]);
                p.lines(&ring, 1.6, color(0xffffff, 0.5 * (1. - r / 20.)));
            }
            Moving::Butterfly {
                x,
                y,
                open,
                hex,
                light,
            } => {
                let w = if *open { 7. } else { 3. };
                for side in [-1., 1.] {
                    p.polygon(
                        &ellipse(x + side * w * 0.8, y - 2., w, 6.),
                        color(lit(*hex, *light), 1.),
                    );
                }
                p.pills(&[rect(x - 1., y - 5., 2., 10.)], color(0x4a3a38, 1.));
            }
            Moving::Firefly { x, y, alpha } => p.glow(*x, *y, 3., 9., 0xe8f58a, *alpha),
            Moving::Leaf {
                x,
                y,
                flat,
                hex,
                light,
            } => {
                p.polygon(
                    &ellipse(*x, *y, 6., 1.5 + 3. * flat),
                    color(lit(*hex, *light), 0.95),
                );
            }
            Moving::Burst { x, y, t, hex } => {
                let alpha = (1.6 * (1. - t)).min(1.);
                let far = BURST * (1. - (1. - t).powi(3));
                for (count, share, hex) in [(18, 1., *hex), (11, 0.6, mix(*hex, 0xffffff, 0.6))] {
                    for i in 0..count {
                        let a = i as f32 / count as f32 * std::f32::consts::TAU;
                        let at = |r: f32| (x + a.cos() * r, y + a.sin() * r + 12. * t * t);
                        let (from, to) = (at(far * share * 0.78), at(far * share));
                        p.lines(&[from, to], 3.2, color(hex, alpha * 0.7));
                        p.circle(to.0, to.1, 3.4, color(mix(hex, 0xffffff, 0.4), alpha));
                    }
                }
            }
            Moving::Bat { x, y, open } => {
                let ink = color(0x2c2440, 1.);
                let tip = if *open { -11. } else { 7. };
                for s in [-1., 1.] {
                    let wing = [
                        (*x, y - 4.),
                        (x + s * 13., y + tip),
                        (x + s * 23., y + tip * 0.5),
                        (x + s * 14., y + 4. + tip * 0.2),
                        (*x, y + 5.),
                    ];
                    p.polygon(&wing, ink);
                    p.polygon(
                        &[
                            (x + s * 1., y - 6.),
                            (x + s * 4.5, y - 13.),
                            (x + s * 6., y - 4.),
                        ],
                        ink,
                    );
                }
                p.circle(*x, *y, 7., ink);
                for s in [-2.6, 2.6] {
                    p.circle(x + s, y - 1., 1.4, color(0xffe27a, 1.));
                }
            }
            Moving::Carp {
                x,
                y,
                size,
                beat,
                hex,
                light,
            } => {
                let c = |hex: u32| color(lit(hex, *light), 1.);
                let wave = |t: f32| {
                    let turn = t * 5. - f32::from(*beat) / 12. * std::f32::consts::TAU;
                    y + turn.sin() * 6. * t
                };
                let half = |t: f32| {
                    if t < 0.8 {
                        12. - 5. * t
                    } else {
                        8. + (t - 0.8) * 35.
                    }
                };
                let edge = |s: f32| move |i: i32| (i as f32 / 12., s);
                let top = (0..=12).map(edge(-1.));
                let low = (0..=12).rev().map(edge(1.));
                let body: Vec<_> = top
                    .chain(low)
                    .map(|(t, s)| (x + size * t, wave(t) + s * half(t)))
                    .collect();
                p.polygon(&body, c(*hex));
                for t in [0.32, 0.48, 0.64] {
                    p.circle(x + size * t, wave(t), 5., c(mix(*hex, 0xffffff, 0.45)));
                }
                p.circle(x + size * 0.13, wave(0.13) - 1., 6., c(0xffffff));
                p.circle(x + size * 0.13, wave(0.13) - 1., 3., c(0x3a3a48));
            }
            Moving::Moon(x) => {
                let y = POND.1 + 8.;
                p.polygon(&ellipse(*x, y, 38., 19.), color(0xfff0b0, 0.25));
                p.polygon(&ellipse(*x, y, 30., 14.), color(0xfff0b0, 0.9));
            }
            Moving::Twinkle { x, y, alpha } => {
                for (w, h) in [(11., 1.6), (1.6, 11.)] {
                    p.polygon(
                        &ellipse(*x, *y, w * alpha, h * alpha),
                        color(0xffffff, *alpha),
                    );
                }
            }
            Moving::Forecast(weather, text, night) => {
                let hex = if *night { 0xe8eefc } else { 0xffffff };
                let w = p.measure(22., Face::Regular, text) + 86.;
                p.rect(rect(26., 88., w, 48.), 24., color(0x20405a, 0.28));
                weather_mark(p, *weather, 56., 112.);
                p.text(
                    84.,
                    96.,
                    22.,
                    Face::Regular,
                    Align::Left,
                    color(hex, 1.),
                    text,
                );
            }
            Moving::News(strip) => strip.draw(p),
            Moving::Log(notes) => draw_log(p, notes),
            Moving::Sound(muted) => {
                let (x, y) = (SOUND.x + SOUND.w / 2., SOUND.y + SOUND.h / 2.);
                let ink = color(0xffffff, if *muted { 0.65 } else { 1. });
                p.circle(x, y, 25., color(0x20405a, 0.28));
                let horn = [
                    (x - 14., y - 5.),
                    (x - 8., y - 5.),
                    (x, y - 12.),
                    (x, y + 12.),
                    (x - 8., y + 5.),
                    (x - 14., y + 5.),
                ];
                p.polygon(&horn, ink);
                if *muted {
                    p.lines(&[(x + 5., y - 5.), (x + 15., y + 5.)], 3., ink);
                    p.lines(&[(x + 5., y + 5.), (x + 15., y - 5.)], 3., ink);
                } else {
                    for r in [7., 13.] {
                        let line: Vec<_> = (-4..=4)
                            .map(|i| (i as f32 * 0.21).sin_cos())
                            .map(|(s, k)| (x + 2. + r * k, y + r * s))
                            .collect();
                        p.lines(&line, 2.6, ink);
                    }
                }
            }
            Moving::Read(reading) => {
                let (x, y) = (READ.x + READ.w / 2., READ.y + READ.h / 2.);
                if *reading {
                    // 押すと止まる
                    p.circle(x, y, 25., color(0xffd45a, 0.95));
                    p.rect(rect(x - 9., y - 9., 18., 18.), 3., color(0x20405a, 1.));
                } else {
                    // 新聞
                    p.circle(x, y, 25., color(0x20405a, 0.28));
                    p.rect(rect(x - 14., y - 12., 28., 24.), 3., color(0xffffff, 1.));
                    let ink = color(0x3f6a88, 1.);
                    p.rect(rect(x - 10., y - 8., 9., 8.), 1., ink);
                    for (dx, dy, w) in [
                        (2., -7., 8.),
                        (2., -2., 8.),
                        (-10., 3., 20.),
                        (-10., 7., 20.),
                    ] {
                        p.pills(&[rect(x + dx, y + dy, w, 2.)], ink);
                    }
                }
            }
            Moving::Whale { x, t, light } => whale(p, *x, *t, *light),
            Moving::Dolphin {
                x,
                y,
                turn,
                side,
                light,
            } => dolphin(p, (*x, *y), *turn, *side, *light),
            Moving::Foam { x, y, r } => {
                let mut ring = ellipse(*x, *y, *r, r * 0.4);
                ring.push(ring[0]);
                p.lines(&ring, 2., color(0xffffff, 0.6 * (1. - r / 50.)));
            }
            Moving::Bird {
                x,
                y,
                flap,
                side,
                season,
                light,
            } => bird(p, (*x, *y), *flap, *side, *season, *light),
            Moving::Shade(x, y) => {
                p.polygon(&ellipse(*x, *y, 24., 6.), color(0x1c2430, 0.1));
            }
            Moving::Clock(text, night) => {
                let hex = if *night { 0xe8eefc } else { 0xffffff };
                let w = p.measure(26., Face::Regular, text) + 52.;
                p.rect(rect(26., 22., w, 58.), 29., color(0x20405a, 0.28));
                p.text(
                    52.,
                    32.,
                    26.,
                    Face::Regular,
                    Align::Left,
                    color(hex, 1.),
                    text,
                );
            }
        }
    }
}

pub struct Scene {
    ground: Layer<(Light, Look)>,
    look: Look,
    props: Vec<Prop>,
    last: Vec<Moving>,
    light: Light,
    /// 出すカード。
    pub card: Option<Card>,
    /// 左上に出す日付と時刻。
    pub label: String,
    /// 左上の 2 段目に出す、あしたの天気。
    pub forecast: Option<(Weather, String)>,
    /// 下の端に流すニュース。
    pub news: Option<Strip>,
    /// 左に出す、今日のできごと。新しい順。
    pub log: Vec<Note>,
    /// 音を消しているか。`None` なら、ボタンを出さない。
    pub muted: Option<bool>,
    /// ニュースの番組を流しているか。`None` なら、ボタンを出さない。
    pub reading: Option<bool>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            ground: Layer::default(),
            look: Look::default(),
            props: props(Look::default()),
            last: vec![],
            light: [0.; 3],
            card: None,
            label: String::new(),
            forecast: None,
            news: None,
            log: vec![],
            muted: None,
            reading: None,
        }
    }
}

/// 何週間たっても細かさの落ちない正弦波。`rate` はラジアン/秒。
fn wave(seconds: f64, rate: f64, phase: f64) -> f32 {
    (seconds * rate + phase).sin() as f32
}

fn hash(i: u64) -> f32 {
    let v = i.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    ((v ^ v >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 40) as f32 / (1u64 << 24) as f32
}

/// 予報の小さな絵。
fn weather_mark(p: &mut Painter, weather: Weather, x: f32, y: f32) {
    let cloud = |p: &mut Painter, y: f32, hex: u32| {
        for (dx, dy, r) in [(-7., 2., 6.5), (0., -3., 8.5), (8., 2., 6.)] {
            p.circle(x + dx, y + dy, r, color(hex, 1.));
        }
        p.pills(&[rect(x - 13., y - 1., 27., 9.5)], color(hex, 1.));
    };
    match weather {
        Weather::Sunny => {
            for i in 0..8 {
                let (s, k) = (i as f32 / 8. * std::f32::consts::TAU).sin_cos();
                let line = [(x + k * 11.5, y + s * 11.5), (x + k * 15.5, y + s * 15.5)];
                p.lines(&line, 2.6, color(0xffd45a, 1.));
            }
            p.circle(x, y, 8.5, color(0xffd45a, 1.));
        }
        Weather::Cloudy => cloud(p, y, 0xf2f6fa),
        Weather::Rain => {
            cloud(p, y - 4., 0xdfe8f0);
            for dx in [-7., 1., 9.] {
                p.lines(
                    &[(x + dx, y + 7.), (x + dx - 3., y + 14.)],
                    2.4,
                    color(0x9ad4f8, 1.),
                );
            }
        }
        Weather::Snow => {
            cloud(p, y - 4., 0xdfe8f0);
            for (dx, dy) in [(-7., 9.), (1., 13.), (9., 9.)] {
                p.circle(x + dx, y + dy, 2.4, color(0xffffff, 1.));
            }
        }
    }
}

fn whale(p: &mut Painter, x: f32, t: f32, light: Light) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let white = |alpha: f32| color(lit(0xffffff, light), alpha);
    let ease = |from: f32, to: f32| ((t - from) / (to - from)).clamp(0., 1.);
    // 浮かんで、しばらくして、頭からもぐる
    let up = ease(0., 3.).min(1. - ease(21., 24.));
    let smooth = up * up * (3. - 2. * up);
    let high = 62. * smooth + 2. * (t * 1.6).sin() * smooth;
    // 水面より上だけの形
    let dome = |rx: f32, ry: f32, dx: f32| -> Vec<(f32, f32)> {
        (0..=24)
            .map(|i| (i as f32 / 24. * std::f32::consts::PI).sin_cos())
            .map(|(s, k)| (x + dx - rx * k, SEA - ry.max(0.) * s))
            .collect()
    };
    let foam = 1. - ease(27., 30.);
    p.polygon(&ellipse(x, SEA + 2., 112., 15.), white(0.28 * foam));
    if high > 1. {
        p.polygon(&dome(92., high, 0.), c(0x4f78a8));
        p.polygon(&dome(80., high * 0.3, -6.), c(0xdfeaf4));
        if smooth > 0.7 {
            let y = SEA - high * 0.42;
            p.circle(x - 58., y, 4.6, c(0x26344a));
            p.circle(x - 59.5, y - 1.5, 1.6, c(0xffffff));
            p.polygon(
                &ellipse(x - 46., y + 9., 8., 4.),
                color(lit(0xf49aa8, light), 0.6),
            );
        }
    }
    // しおふき
    for start in [4., 12.] {
        let age = t - start;
        if (0. ..2.6).contains(&age) {
            let power = (age / 0.4).min(1.) * (1. - ((age - 1.6) / 1.).clamp(0., 1.));
            let top = SEA - high;
            for s in [-1., 1.] {
                let line: Vec<_> = (0..=8)
                    .map(|i| i as f32 / 8.)
                    .map(|k| {
                        (
                            x + s * 34. * k,
                            top - 78. * power * (1.7 * k).sin() * (1.5 - 0.5 * k),
                        )
                    })
                    .collect();
                p.lines(&line, 7., white(0.85 * power));
            }
            for i in 0..8u64 {
                let k = (age * 1.3 + hash(i + 30)).fract();
                let dx = (hash(i + 20) - 0.5) * 84. * (0.4 + 0.6 * k);
                let y = top - 84. * power * (1. - k * k);
                p.circle(x + dx, y, 3.2, white(0.8 * power));
            }
        }
    }
    // もぐるとき、しっぽが上がる
    let tail = ease(22.5, 24.5).min(1. - ease(26., 28.));
    if tail > 0. {
        let (bx, by) = (x + 48., SEA - 74. * tail);
        let stem = [
            (bx - 24., SEA),
            (bx - 5., by + 4.),
            (bx + 5., by + 4.),
            (bx + 24., SEA),
        ];
        p.polygon(&stem, c(0x4f78a8));
        for s in [-1., 1.] {
            let fin = [
                (bx, by + 14.),
                (bx + s * 20., by + 3.),
                (bx + s * 44., by - 12.),
                (bx + s * 30., by - 14.),
                (bx + s * 10., by - 8.),
                (bx, by - 2.),
            ];
            p.polygon(&fin, c(0x436a98));
        }
    }
    for (dx, w) in [(-70., 46.), (0., 60.), (66., 44.)] {
        let drift = (t * 1.3 + dx).sin() * 4.;
        let r = rect(x + dx - w / 2. + drift, SEA - 1., w, 5.);
        p.pills(&[r], white(0.7 * foam * ease(0., 1.)));
    }
}

fn dolphin(p: &mut Painter, at: (f32, f32), turn: f32, side: f32, light: Light) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let (s, k) = turn.sin_cos();
    let put = |x: f32, y: f32| (at.0 + side * (x * k - y * s), at.1 + x * s + y * k);
    let shape = |list: &[(f32, f32)]| -> Vec<_> { list.iter().map(|(x, y)| put(*x, *y)).collect() };
    let oval = |x: f32, y: f32, rx: f32, ry: f32| shape(&ellipse(x, y, rx, ry));
    let (back, belly) = (c(0x6a8cb4), c(0xe6eff6));
    p.polygon(
        &shape(&[(-20., 0.), (-37., -10.), (-31., 0.), (-37., 10.)]),
        back,
    );
    p.polygon(&shape(&[(-7., -7.), (-9., -19.), (6., -8.)]), back);
    p.polygon(&oval(0., 0., 26., 10.), back);
    p.polygon(&oval(27., 2., 9., 3.4), back);
    p.polygon(&oval(3., 4.5, 19., 5.), belly);
    p.polygon(&shape(&[(4., 6.), (-3., 17.), (11., 8.)]), back);
    let eye = put(17., -2.);
    p.circle(eye.0, eye.1, 2., c(0x26344a));
}

fn bird(p: &mut Painter, (x, y): (f32, f32), flap: f32, s: f32, season: Season, light: Light) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let (body, wing, beak) = match season {
        Season::Winter => (0xffffff, 0xe8eef6, 0xf2b84a),
        Season::Autumn => (0x9a7c5e, 0x7c6248, 0xe89a4a),
        _ => (0x34466a, 0x2a3856, 0x34466a),
    };
    // 遠くのテレビでも見える大きさにする
    let z = 1.5;
    let s = s * z;
    let tip = -24. * flap * z;
    let far = [
        (x + s * 7., y - 2. * z),
        (x - s * 3., y - 2. * z),
        (x - s * 4., y + tip * 0.8),
    ];
    p.polygon(&far, c(mix(wing, 0x3a4a60, 0.2)));
    let small = !matches!(season, Season::Autumn | Season::Winter);
    if small {
        // つばめの、ふたつに分かれた尾
        for dy in [-5., 4.] {
            p.lines(
                &[(x - s * 8., y), (x - s * 24., y + dy * z)],
                2.4 * z,
                c(body),
            );
        }
        p.polygon(&ellipse(x, y, 11. * z, 4.2 * z), c(body));
        p.polygon(
            &ellipse(x + s * 2., y + 2. * z, 7.5 * z, 2.4 * z),
            c(0xffffff),
        );
        p.circle(x + s * 11., y - 1. * z, 4. * z, c(body));
        p.circle(x + s * 12., y + 1.2 * z, 1.8 * z, c(0xd8604a));
    } else {
        p.polygon(
            &[
                (x - s * 9., y - 3. * z),
                (x - s * 21., y),
                (x - s * 9., y + 3. * z),
            ],
            c(wing),
        );
        p.polygon(&ellipse(x, y, 13. * z, 5.4 * z), c(body));
        p.lines(
            &[(x + s * 9., y - 1. * z), (x + s * 25., y - 4. * z)],
            4. * z,
            c(body),
        );
        p.circle(x + s * 26., y - 4. * z, 3.8 * z, c(body));
        p.polygon(
            &[
                (x + s * 28., y - 6. * z),
                (x + s * 36., y - 3. * z),
                (x + s * 28., y - 2. * z),
            ],
            c(beak),
        );
    }
    let near = [
        (x + s * 6., y),
        (x - s * 6., y),
        (x - s * 11., y + tip),
        (x - s * 2., y + tip * 0.75),
    ];
    p.polygon(&near, c(wing));
}

/// 海と空のお客さん。
fn visitors(list: &mut Vec<Moving>, guest: Guest, season: Season, light: Light) {
    let side = if guest.left { 1. } else { -1. };
    let sea = if guest.left { 140. } else { 1780. };
    // なめらかに見える中で、いちばん少ない描き直しにする
    let at = |rate: f32| (guest.age * rate).floor() / rate;
    match guest.visit {
        Visit::Whale => {
            let t = at(15.);
            list.push(Moving::Whale { x: sea, t, light });
        }
        Visit::Dolphins => {
            for i in 0..3u8 {
                // 3 頭が、少しずつおくれてとぶ
                let t = at(30.) - 1.5 - f32::from(i) * 0.28;
                let (jump, age) = ((t / 3.).floor(), t.rem_euclid(3.));
                if !(0. ..5.).contains(&jump) {
                    continue;
                }
                let x0 = sea - side * 78. + side * f32::from(i) * 36.;
                let y0 = SEA - 6. - f32::from(i) * 24.;
                let far = 112.;
                if age < 1.1 {
                    let k = age / 1.1;
                    list.push(Moving::Dolphin {
                        x: x0 + side * far * k,
                        y: y0 - 4. * 84. * k * (1. - k),
                        turn: -1. + 2. * k,
                        side,
                        light,
                    });
                }
                for (start, x) in [(0., x0), (1.1, x0 + side * far)] {
                    let k = (age - start) / 0.9;
                    if (0. ..1.).contains(&k) {
                        list.push(Moving::Foam {
                            x,
                            y: y0 + 6.,
                            r: 10. + 32. * k,
                        });
                    }
                }
            }
        }
        Visit::Birds => {
            let t = at(20.);
            let head = if guest.left { -70. } else { 1990. };
            for i in 0..9i32 {
                // 先頭から、V の字に並ぶ
                let (back, arm) = ((i + 1) / 2, if i % 2 == 0 { 1. } else { -1. });
                let back = back as f32;
                let x = head + side * (t * 98. - back * 66.);
                if !(-70. ..1990.).contains(&x) {
                    continue;
                }
                let bob = (t * 1.1 + i as f32).sin() * 5.;
                let y = 250. + t * 5. + arm * back * 40. + bob;
                let rate = if matches!(season, Season::Autumn | Season::Winter) {
                    6.
                } else {
                    11.
                };
                let flap = (t * rate + i as f32 * 0.8).sin();
                list.push(Moving::Shade(x, y + 130.));
                list.push(Moving::Bird {
                    x,
                    y,
                    flap,
                    side,
                    season,
                    light,
                });
            }
        }
    }
}

/// 季節と行事の、動くもの。
fn festive(
    list: &mut Vec<Moving>,
    look: Look,
    weather: Weather,
    night: bool,
    seconds: f64,
    light: Light,
) {
    let falling: Option<(u64, [u32; 3])> = match look.season {
        _ if weather.wet() => None,
        _ if look.festival == Some(Festival::Blossoms) => {
            Some((36, [0xfbc8da, 0xf9b2ca, 0xffe2ec]))
        }
        Season::Autumn => Some((12, [0xe8a640, 0xd8693f, 0xc98a3a])),
        _ => None,
    };
    if let Some((count, colors)) = falling {
        for i in 0..count {
            let turn =
                seconds * (0.05 + 0.03 * f64::from(hash(i + 700))) + f64::from(hash(i + 800));
            let seed = i * 7919 + turn as u64 * 104_729;
            let y = 130. + turn.fract() as f32 * 860.;
            list.push(Moving::Leaf {
                x: 260. + hash(seed) * 1420. + wave(seconds, 1.1, i as f64) * 24.,
                y,
                flat: wave(seconds, 2.3, i as f64 * 1.7).abs(),
                hex: colors[i as usize % 3],
                light,
            });
        }
    }
    match look.festival {
        Some(Festival::Christmas) if night => {
            for (i, (dx, dy)) in decor::ORNAMENTS.into_iter().enumerate() {
                let t = ((seconds * 6.) as u64 + i as u64 * 11) % 36;
                let alpha = 1. - (t as f32 / 4. - 1.).abs();
                if alpha > 0. {
                    let (x, y) = (755. + dx - 2., 872. + dy - 2.);
                    list.push(Moving::Twinkle { x, y, alpha });
                }
            }
        }
        Some(Festival::Carps) => {
            let beat = ((seconds * 8.) as u64 % 12) as u8;
            for (i, (size, hex)) in [(116., 0x4a5a7a), (98., 0xe4604e), (80., 0x5a9ad8)]
                .into_iter()
                .enumerate()
            {
                let y = 506. + i as f32 * 42.;
                let beat = (beat + i as u8 * 4) % 12;
                list.push(Moving::Carp {
                    x: decor::EAST.0 + 5.,
                    y,
                    size,
                    beat,
                    hex,
                    light,
                });
            }
        }
        Some(Festival::Fireworks) if night && !weather.wet() => {
            for i in 0..3u64 {
                let turn = seconds / 4.5 + i as f64 / 3.;
                let t = (turn.fract() * 4.5 * 15.).floor() as f32 / 15. / 1.8;
                if (0.01..1.).contains(&t) {
                    let seed = i * 7919 + turn as u64 * 104_729;
                    let colors = [0xff7a6a, 0xffd85a, 0x7ac8ff, 0xc89aff, 0x8af0a0];
                    list.push(Moving::Burst {
                        x: 200. + hash(seed) * 1520.,
                        y: 125. + hash(seed + 1) * 90.,
                        t,
                        hex: colors[(hash(seed + 2) * 5.) as usize],
                    });
                }
            }
        }
        Some(Festival::Moon) if night && weather == Weather::Sunny => {
            let sway = wave((seconds * 5.).floor() / 5., 0.8, 0.) * 3.;
            list.push(Moving::Moon(POND.0 - 40. + sway));
        }
        Some(Festival::Halloween) if night => {
            for i in 0..5u64 {
                let (t, k) = ((seconds * 15.).floor() / 15., i as f64 * 1.9);
                let x = 260. + i as f32 * 350. + wave(t, 0.5, k) * 130.;
                let y = 150. + hash(i + 900) * 130. + wave(t, 1.3, k * 1.7) * 34.;
                let open = ((t * 7.) as u64 + i).is_multiple_of(2);
                list.push(Moving::Bat { x, y, open });
            }
        }
        _ => {}
    }
}

impl Scene {
    fn moving(&self, world: &World, seconds: f64, light: Light) -> Vec<Moving> {
        let mut list = vec![];
        let (hour, rain) = (world.clock.hour, world.weather == Weather::Rain);
        let (night, look) = (dark(hour), Look::of(world));
        for (i, prop) in self.props.iter().enumerate() {
            let on = match prop.thing {
                Thing::Lamp => night,
                Thing::Work(Work::Pier | Work::Lanterns, _) => night,
                Thing::Swing => world
                    .villagers
                    .iter()
                    .any(|v| v.action == Action::Play(Play::Swing)),
                Thing::BigTree => night && look.festival == Some(Festival::Christmas),
                Thing::Decor(decor) => night && decor.glows(),
                // 夜でも、寝たら明かりを消す
                Thing::House(who) => night && world.get(who).action != Action::Sleep,
                _ => continue,
            };
            list.push(Moving::Lit(i, on));
        }
        // 波は少しずつ寄せて、また返す
        for i in 0..14u64 {
            let left = i.is_multiple_of(2);
            let x = hash(i * 3 + 1) * 150. + if left { 20. } else { 1730. };
            let y = 110. + (i / 2) as f32 * 140. + hash(i * 3 + 2) * 60.;
            let t = ((seconds * 4.) as u64 + i * 9) % 40;
            let move_x = (t as f32 / 40. * std::f32::consts::TAU).sin() * 9.;
            list.push(Moving::Wave {
                x: x + move_x,
                y,
                w: 46.,
                light,
            });
        }
        for i in 0..7u64 {
            let t = ((seconds * 5.) as u64 + i * 7) % 30;
            let alpha = (1. - (t as f32 / 8. - 1.).abs()).max(0.) * 0.7 * light[2];
            if alpha > 0. {
                let x = POND.0 - 120. + hash(i + 40) * 170.;
                let y = POND.1 - 40. + hash(i + 50) * 90.;
                list.push(Moving::Glint { x, y, alpha });
            }
        }
        if rain {
            for i in 0..70u64 {
                let turn = seconds * 1.5 + f64::from(hash(i + 100));
                let seed = i * 7919 + turn as u64 * 104_729;
                let t = turn.fract() as f32;
                let y = -30. + hash(seed) * 200. + t * 960.;
                list.push(Moving::Drop {
                    x: (hash(seed + 1) * 1900.).round(),
                    y: y.round(),
                });
            }
            for i in 0..6u64 {
                let turn = seconds + f64::from(hash(i + 200));
                let seed = i * 31 + turn as u64 * 7907;
                let r = ((turn.fract() * 6.) as f32 + 1.) * 3.;
                let x = POND.0 - 110. + hash(seed) * 190.;
                let y = POND.1 - 40. + hash(seed + 1) * 90.;
                list.push(Moving::Ripple { x, y, r });
            }
        } else if world.weather == Weather::Snow {
            for i in 0..110u64 {
                let turn =
                    seconds * (0.09 + 0.05 * f64::from(hash(i + 300))) + f64::from(hash(i + 100));
                let seed = i * 7919 + turn as u64 * 104_729;
                let y = -20. + turn.fract() as f32 * 1120.;
                let sway = wave(seconds, 0.8, i as f64) * 14.;
                list.push(Moving::Flake {
                    x: hash(seed) * 1900. + sway,
                    y,
                    r: 2.5 + hash(i + 500) * 3.5,
                });
            }
        } else if night && look.season == Season::Summer {
            for i in 0..9u64 {
                let (t, k) = ((seconds * 8.).floor() / 8. * 0.4, i as f64 * 2.1);
                let x = POND.0 - 260. + hash(i + 60) * 420. + wave(t, 0.9, k * 0.9) * 40.;
                let y = POND.1 - 130. + hash(i + 70) * 190. + wave(t, 1.3, k * 1.3) * 22.;
                let alpha = (wave(t, 1.7, k * 1.7) * 0.6 + 0.5).clamp(0., 1.);
                if alpha > 0.05 {
                    list.push(Moving::Firefly { x, y, alpha });
                }
            }
        } else if !night && look.season != Season::Winter {
            for (i, hex) in [0xffffffu32, 0xffe27a, 0xf7b2d0].into_iter().enumerate() {
                let (t, k) = ((seconds * 12.).floor() / 12. * 0.35, i as f64 * 2.3);
                let x = [560., 1120., 1560.][i] + wave(t, 1.1, k * 1.1) * 90.;
                let y = [560., 680., 640.][i] + wave(t, 1.9, k * 1.9 + 1.57) * 46.;
                let open = ((seconds * 6.) as u64).is_multiple_of(2);
                list.push(Moving::Butterfly {
                    x,
                    y,
                    open,
                    hex,
                    light,
                });
            }
        }
        festive(&mut list, look, world.weather, night, seconds, light);
        if let Some(guest) = world.guest {
            visitors(&mut list, guest, look.season, light);
        }
        let wet = world.weather.wet();
        let dressed = |v| Pose::new(v, seconds).dress(v.gear(wet), look.festival);
        for v in &world.villagers {
            if !v.indoors() {
                list.push(Moving::Pose(dressed(v), light));
            } else if matches!(v.action, Action::Sleep | Action::Nap)
                && let Place::Home(_) = v.place
            {
                let beat = ((seconds * 5.) as u64 % 24) as u8;
                let (x, y) = (v.pos.0 + 82., v.pos.1 - 190.);
                list.push(Moving::Snore { x, y, beat, light });
            }
        }
        list.push(Moving::Clock(self.label.clone(), night));
        let ahead = self.forecast.clone();
        list.extend(ahead.map(|(weather, text)| Moving::Forecast(weather, text, night)));
        list.extend(self.muted.map(Moving::Sound));
        list.extend(self.reading.map(Moving::Read));
        list.extend(self.news.clone().map(Moving::News));
        if !self.log.is_empty() {
            list.push(Moving::Log(self.log.clone()));
        }
        let bubbles = world.villagers.iter();
        let mut bubbles: Vec<_> = bubbles
            .filter_map(|v| Some(Bubbles::new(v, seconds)?.above(&dressed(v))))
            .collect();
        arrange(&mut bubbles);
        list.extend(bubbles.into_iter().map(Moving::Bubble));
        list.extend(self.card.clone().map(|card| Moving::Card(Box::new(card))));
        list
    }

    /// 前のフレームの絵の上に描き、変わった範囲を返す。
    pub fn draw(&mut self, world: &World, seconds: f64, full: bool, p: &mut Painter) -> Vec<Rect> {
        let light = light(world.clock.hour, world.weather);
        let look = Look::of(world);
        let changed = look != self.look;
        if changed {
            (self.look, self.props) = (look, props(look));
        }
        let now = self.moving(world, seconds, light);
        let areas = if full || changed || light != self.light {
            vec![SCREEN]
        } else {
            // 前と違うものの、前の場所と今の場所
            let gone = self.last.iter().filter(|m| !now.contains(m));
            let new = now.iter().filter(|m| !self.last.contains(m));
            merge(gone.chain(new).map(|m| m.bounds(&self.props)).collect())
        };
        self.light = light;
        for area in &areas {
            p.clip(*area, |p| self.paint(&now, light, p));
        }
        self.last = now;
        areas
    }

    fn paint(&mut self, now: &[Moving], light: Light, p: &mut Painter) {
        let look = self.look;
        p.layer(&mut self.ground, (light, look), SCREEN, true, |p| {
            ground(p, light, look)
        });
        let show = |m: &Moving, p: &mut Painter, props: &[Prop]| {
            if p.visible(m.bounds(props)) {
                m.draw(p);
            }
        };
        for m in now.iter().filter(|m| m.flat()) {
            show(m, p, &self.props);
        }
        // 奥のものから順に
        enum Item<'a> {
            Prop(usize),
            Pose(&'a Pose),
        }
        let mut items: Vec<(f32, Item)> = vec![];
        for (i, prop) in self.props.iter().enumerate() {
            if p.visible(prop.area) {
                items.push((prop.base, Item::Prop(i)));
            }
        }
        for m in now {
            if let Moving::Pose(pose, _) = m
                && p.visible(pose.bounds())
            {
                items.push((pose.depth(), Item::Pose(pose)));
            }
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, item) in items {
            match item {
                Item::Pose(pose) => pose.draw(p, light),
                Item::Prop(i) => {
                    let on = now.contains(&Moving::Lit(i, true));
                    let mut layer = std::mem::take(&mut self.props[i].layer);
                    let prop = &self.props[i];
                    p.layer(&mut layer, (light, on), prop.area, false, |p| {
                        prop.draw(p, light, on, look)
                    });
                    self.props[i].layer = layer;
                }
            }
        }
        for m in now
            .iter()
            .filter(|m| !m.flat() && !matches!(m, Moving::Pose(..)))
        {
            show(m, p, &self.props);
        }
    }
}

/// 重なる範囲をまとめ、同じ所を何度も描かないようにする。
fn merge(mut areas: Vec<Rect>) -> Vec<Rect> {
    let union = |a: Rect, b: Rect| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        rect(
            x,
            y,
            (a.x + a.w).max(b.x + b.w) - x,
            (a.y + a.h).max(b.y + b.h) - y,
        )
    };
    let size = |r: Rect| r.w * r.h;
    let mut i = 0;
    while i < areas.len() {
        // まとめても塗る面積が増えない相手だけ
        let other = (i + 1..areas.len())
            .find(|j| size(union(areas[i], areas[*j])) <= size(areas[i]) + size(areas[*j]));
        match other {
            Some(j) => {
                areas[i] = union(areas[i], areas.swap_remove(j));
                i = 0;
            }
            None => i += 1,
        }
    }
    areas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{memory::Memory, paint::Fonts, world::Clock};
    use raden::{Image, PipelineRuntime, PixelFormat};

    struct Canvas(Image, PipelineRuntime, Fonts);

    impl Canvas {
        /// 島と置き物だけを描く。
        fn look(&mut self, look: Look) {
            let mut p = Painter::new(&mut self.0, &mut self.1, &self.2);
            ground(&mut p, [1.; 3], look);
            for prop in props(look) {
                prop.draw(&mut p, [1.; 3], true, look);
            }
        }

        fn new() -> Self {
            let image = Image::new(1920, 1080, PixelFormat::Prgb32);
            Self(image, PipelineRuntime::new(), Fonts::load().unwrap())
        }

        fn draw(&mut self, s: &mut Scene, w: &World, seconds: f64, full: bool) -> Vec<Rect> {
            let mut p = Painter::new(&mut self.0, &mut self.1, &self.2);
            s.draw(w, seconds, full, &mut p)
        }

        fn at(&self, x: usize, y: usize) -> &[u8] {
            &self.0.data()[(y * 1920 + x) * 4..][..4]
        }
    }

    fn world(hour: f32, weather: Weather) -> World {
        // 4 月 21 日。春の、行事のない日
        let clock = Clock { day: 110, hour };
        let mut w = World::new(clock, 11);
        w.fixed = Some(weather);
        w.step(0.1, clock);
        w
    }

    /// 変わった所だけを描き続けた絵が、全体を描いた絵と同じになる。
    fn check(hours: &[f32]) {
        for &hour in hours {
            for weather in [
                Weather::Sunny,
                Weather::Cloudy,
                Weather::Rain,
                Weather::Snow,
            ] {
                let (mut w, mut s) = (world(hour, weather), Scene::default());
                let mut partial = Canvas::new();
                partial.draw(&mut s, &w, 0., true);
                let mut seconds = 0.;
                for i in 0..40 {
                    seconds = f64::from(i) * 0.37;
                    for _ in 0..3 {
                        w.step(0.1, w.clock);
                    }
                    match i {
                        5 => w.think(Who::Mochi),
                        15 => w.say(Who::Mochi, "いい天気だも。".into()),
                        20 => s.card = Some(Card::new(Who::Sora, &w, &Memory::default())),
                        30 => s.card = None,
                        _ => {}
                    }
                    partial.draw(&mut s, &w, seconds, false);
                }
                let mut whole = Canvas::new();
                whole.draw(&mut Scene::default(), &w, seconds, true);
                let (a, b) = (partial.0.data(), whole.0.data());
                let wrong = a.iter().zip(b).position(|(a, b)| a != b);
                let at = wrong.map(|i| (i / 4 % 1920, i / 4 / 1920));
                assert_eq!(at, None, "{hour} {weather:?}");
            }
        }
    }

    #[test]
    fn partial_draw_matches_full_draw_morning_and_noon() {
        check(&[7., 12.]);
    }

    #[test]
    fn partial_draw_matches_full_draw_evening_and_night() {
        check(&[17.5, 20.5]);
    }

    /// 行事ごとの日 (1970 年) と、季節の日。
    const DAYS: [i32; 14] = [
        2, 30, 40, 55, 88, 120, 184, 218, 262, 295, 350, 160, 320, 20,
    ];

    fn check_days(hour: f32) {
        for day in DAYS {
            let clock = Clock { day, hour };
            let mut w = World::new(clock, 11);
            w.fixed = Some(if day % 4 == 0 {
                Weather::Snow
            } else {
                Weather::Sunny
            });
            let (mut s, mut partial) = (Scene::default(), Canvas::new());
            let mut seconds = 0.;
            for i in 0..14 {
                seconds = f64::from(i) * 0.41;
                if i == 6 {
                    w.snow = 0.9;
                }
                w.step(0.1, clock);
                partial.draw(&mut s, &w, seconds, i == 0);
            }
            let mut whole = Canvas::new();
            whole.draw(&mut Scene::default(), &w, seconds, true);
            assert!(partial.0.data() == whole.0.data(), "day {day} {hour}");
        }
    }

    #[test]
    fn partial_draw_matches_on_festival_days() {
        check_days(12.);
    }

    #[test]
    fn partial_draw_matches_on_festival_nights() {
        check_days(20.5);
    }

    #[test]
    fn partial_draw_matches_while_guests_come_and_go() {
        for (day, visit) in [(110, 0), (290, 0), (20, 0), (110, 1), (200, 2)] {
            for left in [true, false] {
                let visit = Visit::ALL[visit];
                let clock = Clock { day, hour: 12. };
                let mut w = World::new(clock, 11);
                w.fixed = Some(Weather::Cloudy);
                let (mut s, mut partial) = (Scene::default(), Canvas::new());
                partial.draw(&mut s, &w, 0., true);
                let plain = partial.0.data().to_vec();
                for i in 0..24 {
                    let age = visit.seconds() * i as f32 / 24.;
                    w.guest = Some(Guest { visit, age, left });
                    s.muted = Some(i % 3 == 0);
                    s.reading = Some(i % 4 == 0);
                    partial.draw(&mut s, &w, 0., false);
                    let mut whole = Canvas::new();
                    let mut fresh = Scene {
                        muted: s.muted,
                        reading: s.reading,
                        ..Scene::default()
                    };
                    whole.draw(&mut fresh, &w, 0., true);
                    let same = partial.0.data() == whole.0.data();
                    assert!(same, "{visit:?} {day} {left} {age}");
                }
                assert!(partial.0.data() != plain);
                (w.guest, s.muted, s.reading) = (None, None, None);
                partial.draw(&mut s, &w, 0., false);
                assert!(partial.0.data() == plain, "{visit:?} leaves nothing");
            }
        }
    }

    #[test]
    fn the_forecast_fits_and_changes() {
        let w = world(12., Weather::Cloudy);
        let mut plain = Canvas::new();
        plain.draw(&mut Scene::default(), &w, 0., true);
        let (mut s, mut partial, mut seen) = (Scene::default(), Canvas::new(), vec![]);
        partial.draw(&mut s, &w, 0., true);
        for weather in [
            Weather::Sunny,
            Weather::Cloudy,
            Weather::Rain,
            Weather::Snow,
        ] {
            // いちばん長くなる文
            let text = "あした くもり  最高-10度 最低-10度  降水100%".to_string();
            s.forecast = Some((weather, text));
            partial.draw(&mut s, &w, 0., false);
            let mut whole = Canvas::new();
            let mut fresh = Scene {
                forecast: s.forecast.clone(),
                ..Scene::default()
            };
            whole.draw(&mut fresh, &w, 0., true);
            assert!(partial.0.data() == whole.0.data(), "{weather:?}");
            assert!(!seen.contains(&whole.0.data().to_vec()));
            seen.push(whole.0.data().to_vec());
        }
        s.forecast = None;
        partial.draw(&mut s, &w, 0., false);
        assert!(partial.0.data() == plain.0.data());
    }

    #[test]
    fn the_log_changes_cleanly() {
        let w = world(12., Weather::Snow);
        let (mut s, mut partial) = (Scene::default(), Canvas::new());
        partial.draw(&mut s, &w, 0., true);
        let note = |lines: usize| Note {
            time: "12:34".into(),
            who: Who::ALL[..3].to_vec(),
            lines: vec!["草むらでてんとうむしを".into(); lines],
        };
        for count in [1, 14, 3, 0] {
            s.log = (0..count).map(|i| note(1 + i % 2)).collect();
            partial.draw(&mut s, &w, 0., false);
            let mut whole = Canvas::new();
            let mut fresh = Scene {
                log: s.log.clone(),
                ..Scene::default()
            };
            whole.draw(&mut fresh, &w, 0., true);
            assert!(partial.0.data() == whole.0.data(), "{count}");
        }
    }

    #[test]
    fn the_news_flows_cleanly() {
        let w = world(12., Weather::Snow);
        let mut plain = Canvas::new();
        plain.draw(&mut Scene::default(), &w, 0., true);
        let (mut s, mut partial) = (Scene::default(), Canvas::new());
        partial.draw(&mut s, &w, 0., true);
        for x in [1500., 1498., 20.] {
            let line = "あしたは島でお祭り 123".to_string();
            let from = "しま新聞".into();
            s.news = Some(Strip {
                from,
                lines: vec![(x, line)],
            });
            partial.draw(&mut s, &w, 0., false);
            let mut whole = Canvas::new();
            let mut fresh = Scene {
                news: s.news.clone(),
                ..Scene::default()
            };
            whole.draw(&mut fresh, &w, 0., true);
            assert!(partial.0.data() == whole.0.data(), "{x}");
            assert!(whole.0.data() != plain.0.data());
        }
        s.news = None;
        partial.draw(&mut s, &w, 0., false);
        assert!(partial.0.data() == plain.0.data());
    }

    #[test]
    fn every_festival_and_season_looks_different() {
        let mut seen: Vec<Vec<u8>> = vec![];
        for day in DAYS {
            let clock = Clock { day, hour: 12. };
            let mut w = World::new(clock, 11);
            w.weather = Weather::Cloudy;
            w.villagers.iter_mut().for_each(|v| v.pos = (-300., 500.));
            let mut c = Canvas::new();
            c.draw(&mut Scene::default(), &w, 0., true);
            assert!(!seen.iter().any(|s| s == c.0.data()), "day {day}");
            seen.push(c.0.data().to_vec());
        }
    }

    #[test]
    fn works_and_vegetables_show_and_fit() {
        let mut look = Look::default();
        let bare = {
            let mut c = Canvas::new();
            c.look(look);
            c
        };
        let mut seen: Vec<Vec<u8>> = vec![bare.0.data().to_vec()];
        for (i, work) in Work::ALL.into_iter().enumerate() {
            for stage in 1..=4 {
                look = Look::default();
                look.works[i] = stage;
                look.snow = u8::from(stage == 4);
                let mut plain = Canvas::new();
                plain.look(Look {
                    works: [0; 5],
                    ..look
                });
                let mut c = Canvas::new();
                c.look(look);
                assert!(!seen.iter().any(|s| s == c.0.data()), "{work:?} {stage}");
                // 置き場所の外には、はみ出さない
                let places = garden::places(work, stage);
                let (a, b) = (c.0.data(), plain.0.data());
                for (k, _) in a
                    .chunks(4)
                    .zip(b.chunks(4))
                    .enumerate()
                    .filter(|(_, (a, b))| a != b)
                {
                    let (x, y) = ((k % 1920) as f32, (k / 1920) as f32);
                    let inside = places.iter().any(|((w, h), (px, py))| {
                        rect(px - w / 2., py - h + 14., *w, *h).contains(x, y)
                    });
                    assert!(inside, "{work:?} {stage} {x} {y}");
                }
                seen.push(c.0.data().to_vec());
            }
        }
        for crop in crate::island::Crop::ALL {
            let mut c = Canvas::new();
            c.look(Look {
                field: [(crop, 4); 3],
                ..Look::default()
            });
            assert!(!seen.iter().any(|s| s == c.0.data()), "{crop:?}");
            seen.push(c.0.data().to_vec());
        }
    }

    #[test]
    fn nearer_things_cover_farther_ones() {
        // 大きな木の幹の前と後ろに立つ
        let mut colors = vec![];
        for y in [1200., 850., 905.] {
            let mut w = world(12., Weather::Cloudy);
            w.villagers.iter_mut().for_each(|v| v.pos = (-300., 500.));
            w.villagers[1].pos = (755., y);
            let mut c = Canvas::new();
            c.draw(&mut Scene::default(), &w, 0., true);
            colors.push(c.at(755, 840).to_vec());
        }
        assert_eq!(colors[0], colors[1]);
        assert_ne!(colors[0], colors[2]);
    }

    #[test]
    fn windows_glow_at_night_until_bedtime() {
        let pane = |hour: f32| {
            let mut c = Canvas::new();
            c.draw(
                &mut Scene::default(),
                &world(hour, Weather::Sunny),
                0.,
                true,
            );
            // もちの家の窓
            c.at(340, 394)[2]
        };
        assert!(pane(20.) > 240, "{}", pane(20.));
        assert!(pane(23.) < 120, "{}", pane(23.));
    }

    #[test]
    fn quiet_moments_redraw_little() {
        let (mut w, mut s, mut c) = (world(12., Weather::Sunny), Scene::default(), Canvas::new());
        c.draw(&mut s, &w, 0., true);
        let mut total = 0.;
        for i in 1..=60 {
            w.step(0.033, w.clock);
            let areas = c.draw(&mut s, &w, f64::from(i) / 30., false);
            total += areas.iter().map(|r| r.w * r.h).sum::<f32>();
        }
        let share = total / 60. / (1920. * 1080.);
        assert!(share < 0.15, "{share}");
    }

    #[test]
    fn butterflies_stay_smooth_for_weeks() {
        let s = Scene::default();
        let w = world(12., Weather::Sunny);
        let light = [1.; 3];
        let place = |seconds: f64| {
            let list = s.moving(&w, seconds, light);
            list.iter()
                .find_map(|m| match m {
                    Moving::Butterfly { x, y, .. } => Some((*x, *y)),
                    _ => None,
                })
                .unwrap()
        };
        let start = 60. * 86_400.;
        let mut last = place(start);
        for i in 1..600 {
            let now = place(start + f64::from(i) / 12.);
            let step = (now.0 - last.0).hypot(now.1 - last.1);
            assert!(step < 5., "{step}");
            last = now;
        }
    }

    #[test]
    fn light_is_continuous_over_the_day() {
        let mut last = light(0., Weather::Sunny);
        for i in 1..144 {
            let now = light(i as f32 / 6. + 0.01, Weather::Sunny);
            for k in 0..3 {
                assert!((now[k] - last[k]).abs() < 0.13, "{i} {now:?} {last:?}");
            }
            last = now;
        }
    }
}
