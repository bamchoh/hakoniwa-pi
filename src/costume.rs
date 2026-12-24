//! 行事の衣装。頭の中心を基準に描く。
use crate::{
    chara::{Light, ellipse, lit},
    decor::{heart, star},
    paint::{Painter, color, mix, rect},
    season::Festival,
    villager::Who,
};

/// `side` は向いている方 (右が 1)。
pub fn draw(
    festival: Festival,
    who: Who,
    p: &mut Painter,
    light: Light,
    (x, head, side): (f32, f32, f32),
) {
    let c = |hex: u32| color(lit(hex, light), 1.);
    let top = head - 30.;
    match festival {
        Festival::Christmas if who == Who::Mochi => {
            // トナカイ
            for dx in [-1., 1.] {
                let at = |a: f32, b: f32| (x + dx * a, top - b);
                p.lines(&[at(13., -3.), at(20., 14.), at(32., 32.)], 5., c(0x8a5a3a));
                p.lines(&[at(20., 14.), at(12., 30.)], 4., c(0x8a5a3a));
            }
            p.circle(x + side * 6., head + 7., 6.5, c(0xe8483e));
        }
        Festival::Christmas => {
            let hex = if who == Who::Tsumugi {
                0x4f9e5c
            } else {
                0xd8443c
            };
            let tip = (x - side * 26., top - 28.);
            let hat = [
                (x - 27., top + 6.),
                (x - 12., top - 24.),
                (x - side * 4., top - 36.),
                tip,
                (x + 27., top + 6.),
            ];
            if side > 0. {
                p.polygon(&[hat[0], tip, hat[2], (x + 14., top - 24.), hat[4]], c(hex));
            } else {
                p.polygon(&[hat[0], hat[1], hat[2], tip, hat[4]], c(hex));
            }
            p.circle(tip.0, tip.1, 7., c(0xffffff));
            p.pills(&[rect(x - 31., top - 1., 62., 12.)], c(0xffffff));
        }
        Festival::NewYear => {
            // かがみもち
            p.polygon(&ellipse(x, top - 2., 20., 9.), c(0xfffaf0));
            p.polygon(&ellipse(x, top - 12., 14., 7.), c(0xffffff));
            p.circle(x, top - 23., 8., c(0xf5953a));
            p.polygon(&ellipse(x + 7., top - 31., 7., 3.5), c(0x5ca85a));
        }
        Festival::Setsubun => {
            let hair = [0xe06a50, 0x5a8fd0, 0x7a5a48, 0x58a878][who as usize];
            for dx in [-16., -5., 6., 17.] {
                p.circle(x + dx, top + 2., 9., c(hair));
            }
            let horns: &[f32] = if who == Who::Sora {
                &[0.]
            } else {
                &[-14., 14.]
            };
            for dx in horns {
                let horn = [
                    (x + dx - 8., top),
                    (x + dx * 1.3, top - 25.),
                    (x + dx + 8., top),
                ];
                p.polygon(&horn, c(0xf6d258));
                p.lines(
                    &[(x + dx - 5., top - 7.), (x + dx + 5., top - 9.)],
                    3.,
                    c(0x8a6a38),
                );
            }
        }
        Festival::Valentine => {
            p.arc(x, head, 35., 4., -62., 62., c(0xe0506a));
            for dx in [-1., 1.] {
                let end = (x + dx * 21., top - 20.);
                p.lines(&[(x + dx * 14., top - 1.), end], 2.4, c(0xe0506a));
                heart(p, end.0, end.1 - 4., 9., c(0xf0708c));
            }
        }
        Festival::Dolls if matches!(who, Who::Mochi | Who::Nami) => {
            // えぼし
            let hat = [
                (x - 18., top + 5.),
                (x - 15., top - 26.),
                (x - side * 4., top - 36.),
                (x + 15., top - 26.),
                (x + 18., top + 5.),
            ];
            p.polygon(&hat, c(0x3c3a48));
            p.pills(&[rect(x - 22., top, 44., 7.)], c(0x5a5668));
        }
        Festival::Dolls => {
            let crown = [
                (x - 19., top + 5.),
                (x - 24., top - 13.),
                (x - 9., top - 5.),
                (x, top - 21.),
                (x + 9., top - 5.),
                (x + 24., top - 13.),
                (x + 19., top + 5.),
            ];
            p.polygon(&crown, c(0xf2c14e));
            p.circle(x, top - 3., 4., c(0xe8607a));
        }
        Festival::Blossoms => {
            let (fx, fy) = (x - side * 21., top + 5.);
            for i in 0..5 {
                let (s, k) = (i as f32 * 72.).to_radians().sin_cos();
                p.circle(fx + s * 7.5, fy - k * 7.5, 6.5, c(0xfab4ca));
            }
            p.circle(fx, fy, 4., c(0xf6d258));
        }
        Festival::Carps => {
            let hex = [0xe8e2d0, 0xbfe0f2, 0xf4cdb8, 0xcfd8ee][who as usize];
            for dx in [-1., 1.] {
                p.polygon(
                    &[
                        (x + dx * 6., top - 12.),
                        (x + dx * 30., top - 35.),
                        (x + dx * 17., top - 4.),
                    ],
                    c(0xf2c14e),
                );
            }
            p.polygon(
                &[(x - 39., top + 10.), (x, top - 28.), (x + 39., top + 10.)],
                c(hex),
            );
            p.polygon(
                &[(x - 39., top + 10.), (x, top - 3.), (x + 39., top + 10.)],
                c(mix(hex, 0x5a6a8a, 0.25)),
            );
        }
        Festival::Stars => {
            p.arc(x, head, 35., 4., -58., 58., c(0x6a86c8));
            star(p, x - side * 14., top - 7., 14., c(0xf8d84e));
        }
        Festival::Fireworks => {
            let hex = [0xe8604c, 0x5a9fd8, 0x8a6fc0, 0xf0a83c][who as usize];
            p.pills(&[rect(x - 36., top + 5., 72., 9.)], c(0xffffff));
            for dx in [-20., 0., 20.] {
                p.circle(x + dx, top + 9.5, 3., c(hex));
            }
            let knot = x - side * 34.;
            for (dy, out) in [(-7., 13.), (8., 15.)] {
                p.lines(
                    &[(knot, top + 9.), (knot - side * out, top + 9. + dy)],
                    5.,
                    c(0xffffff),
                );
            }
        }
        Festival::Moon if who == Who::Sora => {
            p.circle(x - side * 23., top + 3., 11., c(0xf8d84e));
            p.circle(x - side * 18., top, 9., c(0xfaf3ee));
        }
        Festival::Moon => {
            p.arc(x, head, 35., 4., -50., 50., c(0xffffff));
            for dx in [-1., 1.] {
                p.polygon(&ellipse(x + dx * 14., top - 21., 8., 23.), c(0xffffff));
                p.polygon(&ellipse(x + dx * 14., top - 19., 4., 16.), c(0xf5b9bd));
            }
        }
        Festival::Halloween => match who {
            Who::Mochi => {
                for (dx, r) in [(-14., 12.), (14., 12.), (0., 13.)] {
                    p.polygon(&ellipse(x + dx, top - 5., r, 14.), c(0xf08c32));
                }
                p.lines(&[(x - 7., top - 16.), (x - 7., top + 6.)], 2., c(0xc86a20));
                p.lines(&[(x + 7., top - 16.), (x + 7., top + 6.)], 2., c(0xc86a20));
                p.lines(
                    &[(x, top - 17.), (x + side * 5., top - 27.)],
                    6.,
                    c(0x5c8a44),
                );
            }
            Who::Nami => {
                p.pills(&[rect(x - 32., top - 3., 64., 9.)], c(0x3a3444));
                p.rect(rect(x - 20., top - 34., 40., 36.), 4., c(0x4a4258));
                p.rect(rect(x - 20., top - 11., 40., 8.), 0., c(0xc0506a));
            }
            _ => {
                let hex = if who == Who::Sora { 0x7450a0 } else { 0x453c58 };
                p.polygon(&ellipse(x, top + 2., 43., 9.), c(hex));
                p.polygon(
                    &[
                        (x - 23., top + 1.),
                        (x - side * 9., top - 45.),
                        (x + 23., top + 1.),
                    ],
                    c(hex),
                );
                p.pills(&[rect(x - 21., top - 8., 42., 8.)], c(0xf08c32));
            }
        },
    }
}
