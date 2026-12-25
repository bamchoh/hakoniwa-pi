//! 起動中と終了中に出す絵を、カーネルが読める TGA で作る。
//!   cargo run --example splash target/splash.tga じゅんびちゅう… && gzip -9nc target/splash.tga > deploy/splash.tga.gz
//!   cargo run --example splash target/goodbye.tga またね && gzip -9nc target/goodbye.tga > deploy/goodbye.tga.gz
use std::collections::HashMap;

use hakoniwa::{
    chara::Pose,
    face,
    paint::{Align, Face, Fonts, Painter, color, rect},
    villager::{Action, Who},
    world::{Clock, World},
};
use raden::{Image, PipelineRuntime, PixelFormat};

fn main() {
    let path = std::env::args().nth(1).expect("FILE");
    let line = std::env::args().nth(2).expect("LINE");
    let world = World::new(Clock { day: 1, hour: 12. }, 1);
    let mut image = Image::new(1920, 1080, PixelFormat::Prgb32);
    let (mut rt, fonts) = (PipelineRuntime::new(), Fonts::load().unwrap());
    let mut p = Painter::new(&mut image, &mut rt, &fonts);
    // 色の数に限りがあるので、ぼかしは使わない
    p.rect(rect(0., 0., 1920., 1080.), 0., color(0x4fa3bf, 1.));
    for (x, y, w) in [
        (180., 250., 90.),
        (420., 470., 60.),
        (1560., 210., 80.),
        (1700., 480., 100.),
        (130., 760., 70.),
        (1760., 800., 60.),
        (330., 960., 100.),
        (1500., 985., 90.),
    ] {
        p.pills(
            &[rect(x, y, w, 7.), rect(x + w * 0.45, y + 18., w * 0.6, 7.)],
            color(0x86c5d8, 1.),
        );
    }
    // 小さな島
    for (dy, rx, ry, hex) in [
        (34., 730., 196., 0x74bad0),
        (18., 690., 176., 0xf1dfae),
        (0., 650., 150., 0x9ad57e),
    ] {
        // 大きいので、`chara::ellipse` より細かくする
        let edge: Vec<_> = (0..240)
            .map(|i| (i as f32 / 240. * std::f32::consts::TAU).sin_cos())
            .map(|(sin, cos)| (960. + rx * cos, 720. + dy + ry * sin))
            .collect();
        p.polygon(&edge, color(hex, 1.));
    }
    for (x, y, hex) in [
        (430., 745., 0xffffff),
        (505., 820., 0xf6a5b8),
        (735., 862., 0xffe27a),
        (1180., 866., 0xffffff),
        (1410., 822., 0xffe27a),
        (1490., 748., 0xf6a5b8),
    ] {
        for (dx, dy) in [(-7., 0.), (7., 0.), (0., -7.), (0., 7.)] {
            p.circle(x + dx, y - 40. + dy, 6., color(hex, 1.));
        }
        p.circle(x, y - 40., 5., color(0xf2b63c, 1.));
    }
    for (i, who) in Who::ALL.into_iter().enumerate() {
        let mut v = world.get(who).clone();
        let at = (570. + i as f32 * 260., if i % 3 == 0 { 745. } else { 785. });
        (v.pos, v.action, v.facing_left) = (at, Action::Idle, i > 1);
        let mut pose = Pose::new(&v, 0.7);
        pose.face = face::Face::Smile;
        p.zoom(at, 2.1, |p| pose.draw(p, [1.; 3]));
    }
    let white = color(0xffffff, 1.);
    p.text(
        960.,
        110.,
        150.,
        Face::Bold,
        Align::Center,
        white,
        "はこにわ",
    );
    p.text(960., 984., 40., Face::Regular, Align::Center, white, &line);
    std::fs::write(path, tga(&image)).unwrap();
}

/// カーネルが使える色の数。
const COLORS: usize = 224;

/// 色を減らし、24 ビットの圧縮しない TGA にする。
fn tga(image: &Image) -> Vec<u8> {
    let stride = image.stride();
    let data = image.data();
    let rows = data.chunks(stride).take(1080);
    let pixels: Vec<[u8; 3]> = rows
        .flat_map(|row| row[..1920 * 4].as_chunks::<4>().0)
        .map(|p| [p[0], p[1], p[2]])
        .collect();
    let mut count: HashMap<[u8; 3], usize> = HashMap::new();
    pixels
        .iter()
        .for_each(|p| *count.entry(*p).or_default() += 1);
    // よく出る色を残し、ふちのぼかしなどは一番近い色にする
    let mut palette: Vec<_> = count.into_iter().collect();
    palette.sort_by_key(|(c, n)| (std::cmp::Reverse(*n), *c));
    let kept: Vec<_> = palette.iter().take(COLORS).map(|p| p.0).collect();
    let far = |a: [u8; 3], b: [u8; 3]| -> u32 {
        a.iter()
            .zip(b)
            .map(|(a, b)| u32::from(a.abs_diff(b)).pow(2))
            .sum()
    };
    let near: HashMap<_, _> = palette
        .iter()
        .map(|(c, _)| (*c, *kept.iter().min_by_key(|k| far(*c, **k)).unwrap()))
        .collect();
    let mut out = vec![0; 18];
    out[2] = 2;
    out[12..14].copy_from_slice(&1920u16.to_le_bytes());
    out[14..16].copy_from_slice(&1080u16.to_le_bytes());
    out[16] = 24;
    // 上の行から並べる。印を見ない古いカーネルも、この順で読む
    out[17] = 0x20;
    out.extend(pixels.iter().flat_map(|p| near[p]));
    out
}
