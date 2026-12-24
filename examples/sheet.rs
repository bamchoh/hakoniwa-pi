//! 住人の行動の一覧と、吹き出し、カードの見本を作る。 cargo run --example sheet FILE
use hakoniwa::{
    card::Card,
    chara::{Bubbles, Pose},
    memory::{DiaryPage, Memory},
    paint::{Fonts, Painter, color, rect},
    villager::{Action, Who},
    world::{Clock, World},
};
use raden::{Image, PipelineRuntime, PixelFormat};

fn main() {
    let path = std::env::args().nth(1).expect("FILE");
    let mut world = World::new(Clock { day: 1, hour: 12. }, 1);
    let mut image = Image::new(1920, 1080, PixelFormat::Prgb32);
    let (mut rt, fonts) = (PipelineRuntime::new(), Fonts::load().unwrap());
    let mut p = Painter::new(&mut image, &mut rt, &fonts);
    p.rect(rect(0., 0., 1920., 1080.), 0., color(0x9ad57e, 1.));
    let actions = [
        Action::Idle,
        Action::Walk,
        Action::Nap,
        Action::Fish,
        Action::Farm,
        Action::Eat,
        Action::Sunbathe,
        Action::Chat(Who::Mochi),
    ];
    for (row, who) in Who::ALL.into_iter().enumerate() {
        for (column, action) in actions.into_iter().enumerate() {
            let mut v = world.get(who).clone();
            v.pos = (90. + column as f32 * 170., 215. + row as f32 * 265.);
            v.action = action;
            Pose::new(&v, 0.7).draw(&mut p, [1.; 3]);
        }
    }
    world.villagers[0].pos = (240., 215.);
    world.say(Who::Mochi, "雨の音、心地よいだも。".into());
    world.villagers[2].pos = (1100., 480.);
    world.say(
        Who::Tsumugi,
        "今日もひとつ、ひとつの植物と向き合おうにゃ。".into(),
    );
    world.villagers[3].pos = (600., 1010.);
    world.think(Who::Nami);
    for v in &world.villagers {
        if let Some(b) = Bubbles::new(v, 1.2) {
            b.draw(&mut p);
        }
    }
    let mut memory = Memory::default();
    for (day, text) in [
        (
            0,
            "池で魚を釣ったんだも。雨音が静かで、とっても気持ちがよかったんだも。",
        ),
        (
            1,
            "朝はすっかりねぼうしたんだも。そらとたくさんおしゃべりをしたんだも。",
        ),
    ] {
        let text = text.into();
        memory.write_diary(Who::Mochi, DiaryPage { day, text });
    }
    Card::new(Who::Mochi, &world, &memory).draw(&mut p);
    image.write_to_file(path).unwrap();
}
