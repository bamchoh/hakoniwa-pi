//! 畑の野菜と、みんなで作った物の絵。
use crate::{
    chara::{Light, ellipse, lit},
    decor::Look,
    island::{Crop, Work},
    paint::{Painter, Rect, color, mix, rect},
};

/// 物の幅、高さ、足もとの位置。あかりだけは、いくつも並ぶ。
pub fn places(work: Work, stage: u8) -> Vec<((f32, f32), (f32, f32))> {
    if stage == 0 {
        return vec![];
    }
    match work {
        Work::FlowerBed => vec![((200., 84.), (960., 462.))],
        Work::Bench => vec![((126., 84.), (650., 470.))],
        Work::Birdhouse => vec![((90., 150.), (1398., 496.))],
        Work::Pier => vec![((230., 122.), (715., 1060.))],
        Work::Lanterns => [
            (745., 508.),
            (1128., 476.),
            (490., 578.),
            (1442., 568.),
            (950., 690.),
            (1163., 650.),
            (1092., 874.),
            (832., 870.),
        ][..usize::from(stage.min(4)) * 2]
            .iter()
            .map(|at| ((60., 74.), *at))
            .collect(),
    }
}

/// 野菜 1 つ。`at` は中心。
pub fn crop(p: &mut Painter, light: Light, crop: Crop, (x, y): (f32, f32), size: f32) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let at = |dx: f32, dy: f32| (x + dx * size, y + dy * size);
    let oval = |dx: f32, dy: f32, rx: f32, ry: f32| {
        let (x, y) = at(dx, dy);
        ellipse(x, y, rx * size, ry * size)
    };
    let green = c(0x64b054);
    let root = |p: &mut Painter, hex: u32| {
        for dx in [-7., 0., 7.] {
            p.lines(&[at(0., -9.), at(dx, -24.)], 4. * size, green);
        }
        let tip = [
            at(-9., -11.),
            at(9., -11.),
            at(7., 4.),
            at(0., 18.),
            at(-7., 4.),
        ];
        p.polygon(&tip, c(hex));
    };
    match crop {
        Crop::Daikon => root(p, 0xfbfbf4),
        Crop::Carrot => root(p, 0xf08a3a),
        Crop::Cabbage => {
            p.polygon(&oval(0., 0., 17., 14.), c(0x7cbc62));
            p.polygon(&oval(-3., -1., 12., 11.), c(0xa9d98a));
            p.polygon(&oval(3., -1., 9., 9.), c(0xc9eaa8));
        }
        Crop::Strawberry => {
            let body = [
                at(-11., -7.),
                at(0., -10.),
                at(11., -7.),
                at(8., 5.),
                at(0., 13.),
                at(-8., 5.),
            ];
            p.polygon(&body, c(0xec4a55));
            for (dx, dy) in [(-4., -2.), (4., -2.), (0., 4.)] {
                p.polygon(&oval(dx, dy, 1.4, 1.8), c(0xffe6a0));
            }
            p.polygon(&oval(0., -10., 9., 3.5), green);
        }
        Crop::Tomato => {
            p.polygon(&oval(0., 0., 13., 12.), c(0xf0604e));
            p.polygon(&oval(-4., -4., 3.5, 2.5), color(lit(0xffffff, light), 0.5));
            p.polygon(&oval(0., -10., 7., 3.), green);
        }
        Crop::Corn => {
            p.polygon(&oval(0., -4., 8., 17.), c(0xf8d050));
            for dy in [-13., -7., -1.] {
                p.lines(&[at(-6., dy), at(6., dy)], 1.4 * size, c(0xe0a838));
            }
            p.polygon(&[at(-11., -2.), at(0., 16.), at(-1., 4.)], green);
            p.polygon(&[at(11., -2.), at(0., 16.), at(1., 4.)], green);
        }
        Crop::SweetPotato => {
            let body = [
                at(-18., 3.),
                at(-8., -8.),
                at(8., -8.),
                at(18., -1.),
                at(7., 8.),
                at(-8., 9.),
            ];
            p.polygon(&body, c(0xa8507a));
            p.polygon(&oval(-3., -3., 6., 2.), c(0xc4749a));
        }
        Crop::Pumpkin => {
            for (dx, hex) in [(-8., 0xe88430), (8., 0xe88430), (0., 0xf49c46)] {
                p.polygon(&oval(dx, 0., 10., 13.), c(hex));
            }
            p.lines(&[at(0., -12.), at(3., -18.)], 4. * size, green);
        }
    }
}

/// 畑。畝ごとに、植わっている物と育ち具合が違う。
pub fn field(p: &mut Painter, light: Light, look: Look, area: Rect) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let soil = rect(area.x - 6., area.y - 4., area.w + 12., area.h + 10.);
    p.rect(soil, 16., c(0x9a7450));
    for (row, (kind, stage)) in look.field.into_iter().enumerate() {
        let y = area.y + 14. + row as f32 * 34.;
        p.rect(rect(area.x + 8., y, area.w - 16., 22.), 10., c(0x7d5a3c));
        for i in 0..8 {
            let (x, y) = (area.x + 30. + i as f32 * 31., y + 8.);
            let leaf = |p: &mut Painter, size: f32, hex: u32| {
                for s in [-1., 1.] {
                    p.polygon(
                        &ellipse(x + s * 6. * size, y - 2. * size, 7. * size, 4.5 * size),
                        c(hex),
                    );
                }
            };
            match stage {
                0 => p.polygon(&ellipse(x, y + 1., 7., 3.5), c(0x936c4a)),
                1 => leaf(p, 0.6, 0xa6d86c),
                2 => leaf(p, 1., 0x86c65a),
                3 => {
                    p.lines(&[(x, y + 5.), (x, y - 10.)], 3., c(0x64a84c));
                    leaf(p, 1.25, 0x74b850);
                    p.circle(x, y - 9., 4., c(0xd6e69a));
                }
                _ => {
                    leaf(p, 1.25, 0x68a848);
                    crop(p, light, kind, (x, y - 5.), 0.72);
                }
            }
        }
    }
}

/// みんなで作る物。`stage` は 1〜3 が作りかけ、4 が完成。
pub fn work(
    p: &mut Painter,
    light: Light,
    (work, stage): (Work, u8),
    (x, y): (f32, f32),
    glow: bool,
    look: Look,
) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let (wood, dark, new) = (c(0xb9814f), c(0x8f6240), c(0xd9ab74));
    let shade = |p: &mut Painter, w: f32, h: f32| {
        p.polygon(&ellipse(x, y, w, h), color(0x1c2430, 0.16));
    };
    // 積んである板
    let planks = |p: &mut Painter, x: f32, y: f32| {
        for (i, dx) in [(0., 0.), (1., 4.), (2., -3.)] {
            let at = y - 4. - i * 7.;
            p.lines(
                &[(x - 24. + dx, at), (x + 24. + dx, at)],
                6.,
                if i == 1. { wood } else { new },
            );
        }
    };
    match work {
        Work::FlowerBed => {
            let bed = rect(x - 84., y - 44., 168., 44.);
            if stage == 1 {
                // 杭とひもで、形を決めた
                p.rect(bed, 14., c(0xa9865c));
                for (dx, dy) in [(-84., -36.), (84., -36.), (-84., 2.), (84., 2.)] {
                    p.lines(&[(x + dx, y + dy), (x + dx, y + dy - 18.)], 5., dark);
                }
                for dy in [-48., -10.] {
                    p.lines(&[(x - 84., y + dy), (x + 84., y + dy)], 1.8, c(0xf4ead2));
                }
                return;
            }
            p.rect(
                rect(bed.x - 6., bed.y - 5., bed.w + 12., bed.h + 12.),
                18.,
                c(0xc98468),
            );
            for i in 0..9 {
                let bx = x - 80. + i as f32 * 20.;
                for by in [bed.y - 2., bed.y + bed.h + 3.] {
                    p.circle(bx, by, 7.5, c(if i % 2 == 0 { 0xdc9a7c } else { 0xe8b094 }));
                }
            }
            p.rect(
                rect(bed.x + 4., bed.y + 4., bed.w - 8., bed.h - 8.),
                12.,
                c(0x7d5a3c),
            );
            if stage == 2 {
                return;
            }
            for i in 0..14u8 {
                let fx = x - 68. + f32::from(i % 7) * 22.5 + if i >= 7 { 6. } else { 0. };
                let fy = y - if i < 7 { 22. } else { 6. };
                for s in [-1., 1.] {
                    p.polygon(&ellipse(fx + s * 4.5, fy, 5.5, 3.2), c(0x74b850));
                }
                if stage == 4 {
                    let hex = look.flower(i);
                    p.lines(&[(fx, fy), (fx, fy - 11.)], 2.6, c(0x64a84c));
                    for k in 0..5 {
                        let (s, k) = (k as f32 * 72.).to_radians().sin_cos();
                        p.circle(fx + s * 5., fy - 13. + k * 5., 3.9, c(hex));
                    }
                    p.circle(
                        fx,
                        fy - 13.,
                        2.8,
                        c(if hex == 0xffe08a { 0xe89040 } else { 0xf6c84a }),
                    );
                }
            }
        }
        Work::Bench => {
            shade(p, 50., 8.);
            if stage == 1 {
                return planks(p, x, y);
            }
            let (seat, leg) = if stage == 4 {
                (c(0xf0b860), c(0x6a9a8a))
            } else {
                (new, dark)
            };
            for dx in [-38., 38.] {
                let top = if stage >= 3 { 54. } else { 24. };
                p.lines(&[(x + dx, y), (x + dx, y - top)], 6.5, leg);
            }
            if stage >= 3 {
                for dy in [38., 50.] {
                    p.lines(&[(x - 46., y - dy), (x + 46., y - dy)], 8., seat);
                }
            }
            p.lines(&[(x - 50., y - 23.), (x + 50., y - 23.)], 11., seat);
            if look.snow > 0 && stage == 4 {
                p.lines(&[(x - 46., y - 56.), (x + 46., y - 56.)], 4., c(0xf8fbff));
            }
        }
        Work::Birdhouse => {
            shade(p, 20., 5.);
            if stage == 1 {
                return planks(p, x, y);
            }
            p.lines(&[(x, y), (x, y - 72.)], 8., dark);
            if stage == 2 {
                return;
            }
            p.rect(
                rect(x - 22., y - 112., 44., 44.),
                5.,
                if stage == 4 { c(0xf8ecd0) } else { new },
            );
            p.circle(x, y - 92., 9.5, c(0x5a4034));
            if stage == 4 {
                // のぞいている小鳥
                p.circle(x, y - 90., 7., c(0x7cb8e4));
                for dx in [-2.6, 2.6] {
                    p.circle(x + dx, y - 92., 1.3, c(0x3a2c30));
                }
                p.polygon(
                    &[(x - 2.2, y - 89.5), (x + 2.2, y - 89.5), (x, y - 86.)],
                    c(0xf0a04a),
                );
                p.lines(&[(x, y - 76.), (x, y - 73.)], 4., dark);
                p.polygon(
                    &[(x - 32., y - 108.), (x, y - 132.), (x + 32., y - 108.)],
                    c(0xe8705c),
                );
                if look.snow > 0 {
                    p.lines(
                        &[(x - 27., y - 114.), (x, y - 133.), (x + 27., y - 114.)],
                        5.,
                        c(0xf8fbff),
                    );
                }
            }
        }
        Work::Pier => {
            let top = y - 78.;
            let far = if stage == 1 { 30. } else { 78. };
            for dy in [8., 42., 76.] {
                if dy > far {
                    continue;
                }
                for dx in [-27., 27.] {
                    p.lines(&[(x + dx, top + dy), (x + dx, top + dy + 12.)], 9., dark);
                }
            }
            if stage >= 2 {
                for dx in [-22., 22.] {
                    p.lines(&[(x + dx, top), (x + dx, y)], 6., wood);
                }
            }
            let count = [0, 0, 0, 4, 8][usize::from(stage.min(4))];
            for i in 0..count {
                let at = top + 3. + i as f32 * 10.2;
                p.lines(
                    &[(x - 30., at), (x + 30., at)],
                    8.6,
                    if i % 2 == 0 { new } else { wood },
                );
            }
            if stage == 4 {
                // 先の明かりと、小さな舟
                p.lines(&[(x - 30., y - 4.), (x - 30., y - 46.)], 5.5, dark);
                if glow {
                    p.glow(x - 30., y - 52., 9., 8., 0xffd27a, 0.9);
                }
                let bulb = if glow {
                    color(0xfff0b8, 1.)
                } else {
                    c(0xf4f0e2)
                };
                p.circle(x - 30., y - 52., 8., bulb);
                let (bx, by) = (x + 70., y - 12.);
                p.polygon(&ellipse(bx, by + 9., 40., 6.), color(0xffffff, 0.3));
                p.lines(&[(x + 28., y - 22.), (bx - 32., by - 8.)], 1.8, c(0xf4ead2));
                p.polygon(
                    &[
                        (bx - 38., by - 12.),
                        (bx + 38., by - 12.),
                        (bx + 25., by + 9.),
                        (bx - 25., by + 9.),
                    ],
                    c(0xe8705c),
                );
                p.lines(
                    &[(bx - 38., by - 12.), (bx + 38., by - 12.)],
                    5.,
                    c(0xfdf4e2),
                );
            }
        }
        Work::Lanterns => {
            shade(p, 13., 4.);
            p.lines(&[(x, y), (x, y - 26.)], 5., dark);
            if glow {
                p.glow(x, y - 36., 8., 8., 0xffd27a, 0.85);
            }
            let pane = if glow {
                color(0xffe9a8, 1.)
            } else {
                c(0xfaf2dc)
            };
            p.rect(rect(x - 8., y - 45., 16., 19.), 4., pane);
            p.polygon(
                &[(x - 13., y - 44.), (x, y - 55.), (x + 13., y - 44.)],
                c(mix(0x6a9a8a, 0x3a2c28, 0.1)),
            );
        }
    }
}
