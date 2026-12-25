//! 住人の表情。していること、気分、話していることから決まる。
use crate::{
    chara::{Light, ellipse, lit},
    decor::star,
    paint::{Painter, color, mix},
    play::Play,
    villager::{Action, Catch, Villager, Who},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Normal,
    /// 目を細めて笑う。
    Smile,
    /// 口も開けて笑う。
    Laugh,
    /// 目をかがやかせる。
    Joy,
    Surprise,
    /// 「なんだろう」。
    Curious,
    /// 上を見て考える。
    Think,
    Focus,
    Sleepy,
    Worry,
    Grumpy,
    /// 目をぎゅっとつぶって、残念がる。
    Regret,
    Asleep,
}

/// せりふにあれば、その顔になることば。先にあるものを優先する。
const WORDS: [(Face, &[&str]); 7] = [
    (Face::Surprise, &["わあ", "びっくり", "どきどき", "えっ"]),
    (
        Face::Worry,
        &["心配", "こわ", "つめた", "さむ", "ぬれ", "にがて", "さみし"],
    ),
    (
        Face::Sleepy,
        &["ねむ", "眠", "ひるね", "昼寝", "うとうと", "あくび"],
    ),
    (
        Face::Joy,
        &[
            "おいし",
            "わくわく",
            "きらきら",
            "うれし",
            "嬉し",
            "やった",
            "大好き",
        ],
    ),
    (
        Face::Laugh,
        &[
            "楽し",
            "たのし",
            "あそ",
            "遊",
            "いっしょ",
            "とくい",
            "おめでとう",
        ],
    ),
    (
        Face::Curious,
        &["かな", "どう", "なに", "だれ", "？", "気にな"],
    ),
    (
        Face::Smile,
        &[
            "いい",
            "すき",
            "好き",
            "きれい",
            "かわいい",
            "すてき",
            "きもち",
            "気持ち",
            "ありがとう",
        ],
    ),
];

pub fn of(v: &Villager, seconds: f64) -> Face {
    if matches!(v.action, Action::Nap | Action::Sleep) {
        return Face::Asleep;
    }
    if v.thinking > 0. {
        return Face::Think;
    }
    match v.catch {
        Some(Catch::Bite) => return Face::Surprise,
        Some(Catch::Landed(_)) => return Face::Joy,
        Some(Catch::Escaped) => return Face::Regret,
        None => {}
    }
    if v.cheer > 0. {
        return Face::Joy;
    }
    if let Some(bubble) = &v.bubble {
        let said = |words: &[&str]| words.iter().any(|w| bubble.text.contains(w));
        let found = WORDS.iter().find(|(_, words)| said(words));
        return found.map_or(Face::Smile, |f| f.0);
    }
    // 9 秒ごとに、ときどき変わる
    let slot = (seconds / 9. + v.who as usize as f64 * 0.37) as usize;
    let turn = |list: &[Face]| {
        let mixed = (slot * 7 + v.who as usize * 3).wrapping_mul(2_654_435_761) >> 9;
        list[mixed % list.len()]
    };
    let n = v.needs;
    match v.action {
        Action::Eat | Action::Sunbathe => return Face::Smile,
        Action::Play(Play::Swing | Play::Ball | Play::Puddle | Play::Snow) => return Face::Laugh,
        Action::Play(Play::Music) => return turn(&[Face::Smile, Face::Laugh]),
        _ => {}
    }
    if n.sleepy > 0.75 {
        return Face::Sleepy;
    }
    if n.hungry > 0.8 || n.lonely > 0.85 {
        return Face::Worry;
    }
    match v.action {
        Action::Play(_) => turn(&[Face::Focus, Face::Smile]),
        Action::Fish => turn(&[Face::Focus, Face::Focus, Face::Focus, Face::Curious]),
        Action::Farm if v.harvest.is_some() => Face::Smile,
        Action::Farm | Action::Build => turn(&[Face::Focus, Face::Smile]),
        Action::Chat(_) => turn(&[Face::Smile, Face::Curious, Face::Normal]),
        _ => turn(&[
            Face::Normal,
            Face::Smile,
            Face::Normal,
            Face::Curious,
            Face::Normal,
        ]),
    }
}

/// 顔を描く。`x`, `head` は顔の向きまで含めた中心。`open` なら口を開ける。
pub fn draw(
    face: Face,
    who: Who,
    p: &mut Painter,
    light: Light,
    (x, head, side): (f32, f32, f32),
    (blink, open): (bool, bool),
) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let ink = c(0x4a3a38);
    for s in [-1., 1.] {
        let (ex, ey) = (x + s * 15., head + 1.);
        // 眉。内側と外側の高さ
        let brow = match face {
            Face::Focus => Some((-10.5, -11.5)),
            Face::Grumpy => Some((-8., -12.)),
            Face::Worry => Some((-13., -9.)),
            Face::Curious if s == side => Some((-13., -13.)),
            _ => None,
        };
        if let Some((inner, outer)) = brow {
            p.lines(
                &[(ex - s * 5.5, ey + inner), (ex + s * 5.5, ey + outer)],
                2.4,
                ink,
            );
        }
        let arc = |p: &mut Painter, bend: f32| {
            let line = [
                (ex - 5.5, ey + bend * 0.4),
                (ex - 3., ey - bend * 0.35),
                (ex, ey - bend * 0.6),
                (ex + 3., ey - bend * 0.35),
                (ex + 5.5, ey + bend * 0.4),
            ];
            p.lines(&line, 2.8, ink);
        };
        match face {
            Face::Asleep => arc(p, -4.),
            Face::Smile | Face::Laugh => arc(p, 6.),
            Face::Regret => {
                let line = [
                    (ex + s * 5., ey - 5.),
                    (ex - s * 4., ey),
                    (ex + s * 5., ey + 5.),
                ];
                p.lines(&line, 2.8, ink);
            }
            _ if blink => arc(p, -3.),
            Face::Joy => {
                p.polygon(&ellipse(ex, ey, 5.8, 6.8), ink);
                star(p, ex + 0.8, ey - 1.8, 4.2, c(0xffffff));
                p.circle(ex - 2., ey + 3.2, 1.5, c(0xffffff));
            }
            Face::Surprise => {
                p.circle(ex, ey, 7.2, ink);
                p.circle(ex, ey, 5.2, c(0xffffff));
                p.circle(ex, ey, 2.6, ink);
            }
            Face::Sleepy | Face::Grumpy => {
                p.polygon(&ellipse(ex, ey + 2., 4.2, 3.), ink);
                p.lines(&[(ex - 6., ey - 0.5), (ex + 6., ey - 0.5)], 2.6, ink);
            }
            _ => {
                let up = if face == Face::Think { 2.5 } else { 0. };
                let r = if face == Face::Curious { 1.18 } else { 1. };
                p.polygon(&ellipse(ex, ey - up, 4. * r, 5.2 * r), ink);
                p.circle(ex + 1.3, ey - 1.8 - up * 1.4, 1.5 * r, c(0xffffff));
            }
        }
        let blush = match face {
            Face::Joy | Face::Laugh | Face::Smile => 1.2,
            _ => 1.,
        };
        p.polygon(
            &ellipse(ex + s * 5.4, ey + 10., 5.5 * blush, 3.5 * blush),
            color(lit(0xf08a8a, light), 0.45 + 0.1 * blush),
        );
    }

    let (nx, ny) = (x, head + 9.);
    let wide = matches!(face, Face::Laugh | Face::Joy);
    if who == Who::Nami {
        if wide || open || matches!(face, Face::Surprise) {
            let drop = if wide || open { 12. } else { 10. };
            p.polygon(
                &[(nx - 6.5, ny - 1.), (nx + 6.5, ny - 1.), (nx, ny + drop)],
                c(0xc0583e),
            );
            p.polygon(
                &[(nx - 8., ny - 3.), (nx + 8., ny - 3.), (nx, ny + 4.)],
                c(0xf0a04a),
            );
        } else {
            p.polygon(
                &[(nx - 8., ny - 2.), (nx + 8., ny - 2.), (nx, ny + 8.)],
                c(0xf0a04a),
            );
        }
    } else {
        let nose = if who == Who::Mochi {
            0x5a4038
        } else {
            0xe58a8a
        };
        p.polygon(&ellipse(nx, ny - 2., 4., 3.), c(nose));
        let mouth = |p: &mut Painter, points: &[(f32, f32)]| {
            let line: Vec<_> = points.iter().map(|(a, b)| (nx + a, ny + b)).collect();
            p.lines(&line, 2., ink);
        };
        if wide {
            // 大きく開けた口
            let mut shape = vec![(nx - 8., ny + 2.5), (nx + 8., ny + 2.5)];
            shape.extend((0..=8).map(|i| {
                let (s, k) = (i as f32 * 22.5).to_radians().sin_cos();
                (nx + k * 8., ny + 2.5 + s * 9.)
            }));
            p.polygon(&shape, c(0xa8464e));
            p.polygon(&ellipse(nx, ny + 9., 4.4, 2.2), c(0xf09a9a));
        } else if open || face == Face::Surprise {
            p.polygon(&ellipse(nx, ny + 6., 4.5, 4.4), c(0xb8555a));
        } else {
            match face {
                Face::Worry | Face::Grumpy | Face::Regret => {
                    mouth(p, &[(-5., 7.), (0., 4.), (5., 7.)])
                }
                Face::Focus => mouth(p, &[(-4., 4.), (0., 5.5), (4., 4.)]),
                Face::Think => mouth(p, &[(0., 6.), (6., 4.5)]),
                Face::Curious => p.polygon(&ellipse(nx, ny + 5.5, 2.8, 2.8), c(0xb8555a)),
                Face::Sleepy => p.polygon(&ellipse(nx, ny + 6., 3.4, 2.4), c(0xb8555a)),
                _ => mouth(p, &[(-6., 3.), (-3., 5.5), (0., 3.), (3., 5.5), (6., 3.)]),
            }
        }
    }

    // 顔の横のしるし
    let (mx, my) = (x + side * 36., head - 24.);
    match face {
        Face::Joy => {
            star(p, mx, my, 9., c(0xf8d84e));
            star(p, mx + side * 8., my + 15., 5.5, c(0xf8d84e));
        }
        Face::Surprise => {
            let hex = c(0xf08040);
            p.lines(&[(mx, my - 12.), (mx, my)], 4.5, hex);
            p.circle(mx, my + 7., 2.8, hex);
        }
        Face::Worry => {
            let drop = c(mix(0x7cc4ee, 0xffffff, 0.1));
            p.circle(mx - side * 5., my + 9., 5., drop);
            p.polygon(
                &[
                    (mx - side * 5. - 4.4, my + 7.),
                    (mx - side * 5., my - 3.),
                    (mx - side * 5. + 4.4, my + 7.),
                ],
                drop,
            );
        }
        Face::Regret => {
            // どんより
            for (a, long) in [(-9., 9.), (-2., 14.), (5., 10.)] {
                let line = [(mx + a, my - 6.), (mx + a, my - 6. + long)];
                p.lines(&line, 2.6, c(0x6f86bc));
            }
        }
        Face::Grumpy => {
            for (a, b) in [(-5., 0.), (1., -4.), (5., 3.)] {
                p.circle(mx + a, my + b, 4.6, color(lit(0xf4f4f8, light), 0.9));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::villager::{Bubble, Needs};
    use crate::world::{Clock, World};
    use std::collections::HashSet;

    fn villager(who: Who) -> Villager {
        let mut v = World::new(
            Clock {
                day: 110,
                hour: 12.,
            },
            1,
        )
        .get(who)
        .clone();
        v.needs = Needs::default();
        v
    }

    fn saying(text: &str) -> Face {
        let mut v = villager(Who::Sora);
        v.bubble = Some(Bubble {
            text: text.into(),
            left: 5.,
        });
        of(&v, 0.)
    }

    #[test]
    fn the_face_fits_the_words() {
        assert_eq!(saying("わあ、きいろい羽がきれいだね。"), Face::Surprise);
        assert_eq!(saying("ころばないか、少し心配です。"), Face::Worry);
        assert_eq!(saying("もう眠くなってきただも。"), Face::Sleepy);
        assert_eq!(saying("まっかなトマト、おいしそうだも。"), Face::Joy);
        assert_eq!(saying("いっしょに遊ぼうよ。"), Face::Laugh);
        assert_eq!(saying("これは、なにかな、見てみるよ。"), Face::Curious);
        assert_eq!(saying("きれいな花だよ。"), Face::Smile);
    }

    #[test]
    fn the_face_fits_what_they_do_and_need() {
        let mut v = villager(Who::Mochi);
        for (action, face) in [
            (Action::Nap, Face::Asleep),
            (Action::Fish, Face::Focus),
            (Action::Sunbathe, Face::Smile),
            (Action::Play(Play::Swing), Face::Laugh),
        ] {
            v.action = action;
            assert_eq!(of(&v, 1.), face, "{action:?}");
        }
        v.action = Action::Fish;
        for (catch, face) in [
            (Catch::Bite, Face::Surprise),
            (Catch::Landed(0), Face::Joy),
            (Catch::Escaped, Face::Regret),
        ] {
            v.catch = Some(catch);
            assert_eq!(of(&v, 1.), face, "{catch:?}");
        }
        v.catch = None;
        v.action = Action::Idle;
        v.needs.sleepy = 0.9;
        assert_eq!(of(&v, 1.), Face::Sleepy);
        v.needs = Needs {
            hungry: 0.9,
            ..Needs::default()
        };
        assert_eq!(of(&v, 1.), Face::Worry);
        v.cheer = 3.;
        assert_eq!(of(&v, 1.), Face::Joy);
        v.thinking = 10.;
        assert_eq!(of(&v, 1.), Face::Think);
    }

    #[test]
    fn idle_faces_change_now_and_then() {
        let v = villager(Who::Tsumugi);
        let faces: Vec<_> = (0..600).map(|i| of(&v, f64::from(i))).collect();
        let kinds: HashSet<_> = faces.iter().collect();
        let changes = faces.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(kinds.len() >= 3, "{kinds:?}");
        assert!((10..150).contains(&changes), "{changes}");
    }
}
