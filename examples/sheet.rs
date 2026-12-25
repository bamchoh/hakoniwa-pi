//! 住人の行動の一覧と、吹き出し、カードの見本を作る。 cargo run --example sheet FILE [wear|face|play|fish|bugs]
//!
//! `wear` は衣装と雨具、`face` は表情、`play` は遊びと畑仕事、`fish` は釣り、`bugs` は虫とりの見本になる。
use hakoniwa::{
    bug::Bug,
    card::Card,
    chara::{Bubbles, Pose, arrange},
    face::Face,
    memory::{DiaryPage, Memory},
    paint::{Fonts, Painter, color, rect},
    play::Play,
    season::Festival,
    villager::{Action, Catch, Gear, Who},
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
    let kind = std::env::args().nth(2);
    if matches!(kind.as_deref(), Some("face" | "play" | "fish" | "bugs")) {
        p.rect(rect(0., 0., 1920., 1080.), 0., color(0x9ad57e, 1.));
        let faces = [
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
            Face::Regret,
            Face::Asleep,
        ];
        for (row, who) in Who::ALL.into_iter().enumerate() {
            let mut v = world.get(who).clone();
            let y = 220. + row as f32 * 262.;
            if kind.as_deref() == Some("bugs") {
                v.action = Action::Play(Play::Bugs);
                let scenes = [
                    (None, 0.),
                    (Some(Catch::Bite), 1.2),
                    (Some(Catch::Landed(0)), 2.),
                    (Some(Catch::Landed(0)), 5.),
                    (Some(Catch::Escaped), 0.6),
                    (Some(Catch::Landed(0)), 2.5),
                    (Some(Catch::Landed(0)), 3.),
                ];
                for (i, (catch, t)) in scenes.into_iter().enumerate() {
                    v.pos = (130. + i as f32 * 262., y);
                    v.bug = Some(Bug::ALL[(row + i) % 6]);
                    v.catch = catch;
                    v.left = catch.map_or(0., |c| c.seconds() - t);
                    Pose::new(&v, 0.7 + f64::from(t)).draw(&mut p, [1.; 3]);
                }
                continue;
            }
            if kind.as_deref() == Some("fish") {
                v.action = Action::Fish;
                let scenes = [
                    (None, 0.),
                    (Some(Catch::Bite), 0.6),
                    (Some(Catch::Landed(row as u8)), 0.35),
                    (Some(Catch::Landed(row as u8)), 1.),
                    (Some(Catch::Landed((row as u8 + 1) % 4)), 4.),
                    (Some(Catch::Escaped), 0.4),
                    (Some(Catch::Escaped), 3.),
                ];
                for (i, (catch, t)) in scenes.into_iter().enumerate() {
                    v.pos = (90. + i as f32 * 262., y);
                    v.catch = catch;
                    v.left = catch.map_or(0., |c| c.seconds() - t);
                    Pose::new(&v, 0.7 + f64::from(t)).draw(&mut p, [1.; 3]);
                }
                continue;
            }
            if kind.as_deref() == Some("face") {
                for (i, face) in faces.into_iter().enumerate() {
                    v.pos = (90. + i as f32 * 145., y);
                    let mut pose = Pose::new(&v, 0.7);
                    pose.face = face;
                    pose.draw(&mut p, [1.; 3]);
                }
                continue;
            }
            for (i, play) in Play::ALL.into_iter().enumerate() {
                v.pos = (110. + i as f32 * 185., y);
                v.action = Action::Play(play);
                let gear = v.gear(matches!(play, Play::Puddle | Play::Snow));
                Pose::new(&v, 0.35).dress(gear, None).draw(&mut p, [1.; 3]);
            }
            v.action = Action::Farm;
            for i in 0..3 {
                v.pos = (1420. + i as f32 * 185., y);
                let seconds = f64::from((i + 3 - who as i32 % 3) % 3) * 20. + 0.4;
                Pose::new(&v, seconds).draw(&mut p, [1.; 3]);
            }
        }
        image.write_to_file(path).unwrap();
        return;
    }
    if kind.is_some() {
        // 衣装と雨具
        p.rect(rect(0., 0., 1920., 1080.), 0., color(0x9ad57e, 1.));
        let mut wear: Vec<_> = Festival::ALL.map(|f| (Gear::None, Some(f))).to_vec();
        wear.extend([
            (Gear::Umbrella, None),
            (Gear::Raincoat, None),
            (Gear::Umbrella, Some(Festival::Christmas)),
        ]);
        for (row, who) in Who::ALL.into_iter().enumerate() {
            for (column, (gear, festival)) in wear.iter().enumerate() {
                let mut v = world.get(who).clone();
                v.pos = (70. + column as f32 * 136., 230. + row as f32 * 262.);
                v.action = Action::Chat(Who::Mochi);
                let pose = Pose::new(&v, 0.7).dress(*gear, *festival);
                pose.draw(&mut p, [1.; 3]);
            }
        }
        image.write_to_file(path).unwrap();
        return;
    }
    world.villagers[0].pos = (1000., 480.);
    world.say(Who::Mochi, "雨の音、心地よいだも。".into());
    world.villagers[2].pos = (1100., 480.);
    world.say(
        Who::Tsumugi,
        "今日もひとつ、ひとつの植物と向き合おうにゃ。".into(),
    );
    world.villagers[3].pos = (600., 1010.);
    world.think(Who::Nami);
    let mut bubbles: Vec<_> = world
        .villagers
        .iter()
        .filter_map(|v| Bubbles::new(v, 1.2))
        .collect();
    arrange(&mut bubbles);
    bubbles.iter().for_each(|b| b.draw(&mut p));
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
