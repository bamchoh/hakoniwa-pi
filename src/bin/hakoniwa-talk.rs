//! 本物のモデルにせりふを書かせ、検査を通る割合を見る。
//!
//! hakoniwa-talk PORT [回数]      (llama-server は別に動かしておく)
//! hakoniwa-talk KEYFILE [回数]   (Claude API。料金がかかる)
//! hakoniwa-talk KEYFILE 回数 MODEL   (会話の台本だけを、そのモデルに書かせる)
use std::{thread::sleep, time::Duration, time::Instant};

use hakoniwa::{
    llm::Llm,
    memory::Memory,
    talk::{Topic, accept, prompt},
    villager::{Action, Place, Who},
    voice::Voice,
    world::{Clock, Event, EventKind, Weather, World},
};

fn main() {
    hakoniwa::init_log();
    let mut args = std::env::args().skip(1);
    let from = args.next().expect("PORT or KEYFILE");
    let count: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(24);
    let mut voice = match from.parse() {
        Ok(port) => Voice::with(None, Llm::connect(port)),
        Err(_) => Voice::start(Some(from.as_ref()), None),
    };
    let mut memory = Memory::default();
    let kinds = [
        EventKind::Overslept,
        EventKind::Farmed,
        EventKind::Fished(true),
        EventKind::RainStarted,
    ];
    for (i, who) in Who::ALL.into_iter().enumerate() {
        for (j, kind) in [kinds[i], kinds[(i + 1) % 4]].into_iter().enumerate() {
            memory.record(&Event {
                day: 1,
                hour: 8. + j as f32 * 4.,
                who,
                kind,
            });
        }
    }
    let scenes = [
        (Action::Fish, Place::Pond, Weather::Sunny, 9.),
        (Action::Farm, Place::Field, Weather::Cloudy, 13.),
        (Action::Walk, Place::Plaza, Weather::Sunny, 17.),
        (Action::Idle, Place::Plaza, Weather::Rain, 12.),
    ];
    let mut good = [(0, 0); 3];
    let model: Option<&'static str> = args.next().map(|m| &*m.leak());
    for i in 0..count {
        let who = Who::ALL[i % 4];
        let (action, place, weather, hour) = scenes[(i / 4 + i) % 4];
        let mut world = World::new(Clock { day: 1, hour }, i as u64);
        world.weather = weather;
        let v = &mut world.villagers[who as usize];
        (v.action, v.place) = (action, place);
        let kind = if model.is_some() { 1 } else { i / 4 % 3 };
        if model.is_some() {
            world.clock.hour += i as f32 * 0.2;
        }
        let to = Who::ALL[(i + 1) % 4];
        let topic = match kind {
            0 => Topic::Mutter(who),
            1 => Topic::Chat { from: who, to },
            _ => Topic::Diary(who, 1),
        };
        let start = Instant::now();
        let mut prompt = prompt(&topic, &world, &memory);
        prompt.model = model.unwrap_or(prompt.model);
        if !voice.ask(i % 4, prompt, 1) {
            println!("cannot ask");
            break;
        }
        let raw = loop {
            match voice.poll() {
                Some(answer) => break answer,
                None => sleep(Duration::from_millis(5)),
            }
        };
        let raw = match raw {
            Ok(raw) => raw,
            Err(error) => {
                println!("{error}");
                break;
            }
        };
        let ok = accept(&topic, &raw, &memory.today(who, 1));
        good[kind].1 += 1;
        good[kind].0 += usize::from(ok.is_some());
        let mark = if ok.is_some() { "o" } else { "x" };
        let seconds = start.elapsed().as_secs_f32();
        let raw = raw.replace('\n', "\n    ");
        println!("{mark} {seconds:4.1}s {topic:?} ->\n    {raw}");
    }
    println!("mutter, chat, diary (accepted/all): {good:?}");
}
