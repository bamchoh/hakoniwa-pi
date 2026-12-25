//! 日本時間から島の様子を決め、絵、音、ことばへつなぐ。元の `app.rs` の Web 版。
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    bug::Bug,
    chat,
    chara::{self, Pose},
    memory::{DiaryPage, Memory},
    paint::Painter,
    scene::Scene,
    season::{Festival, Season, date, festival, season},
    sound::{Cue, Mood},
    talk::{Director, Topic, fallback, story},
    villager::{Action, Catch, Place, Who},
    world::{Clock, Event, EventKind, Rng, Weather, World},
};

/// 1 日の 0.1 秒の数。
const DAY: i64 = 864_000;
/// 日本時間とのずれから、朝 3 時までを引いた分。島の 1 日は、みんなが寝ている朝 3 時に始まる。
const SHIFT: i64 = (9 - 3) * 36_000;
/// この島の種。
const SEED: u64 = 0x_ba3c_0402_0261_225;

#[derive(Serialize, Deserialize)]
struct Saved {
    memory: Memory,
    snow: f32,
}

#[derive(Default)]
struct Heard {
    catches: [Option<Catch>; 4],
    said: [Option<String>; 4],
    strikes: [i64; 4],
    guest: bool,
}

pub struct App {
    pub world: World,
    pub memory: Memory,
    scene: Scene,
    director: Director,
    heard: Heard,
    cues: Vec<Cue>,
    /// 島の日と、朝 3 時からの 0.1 秒の数。
    day: i32,
    step: i64,
    saved: Vec<u8>,
    before: [(f32, f32); 4],
    festival: Option<Festival>,
}

fn clock(day: i32, step: i64) -> Clock {
    let hours = 3. + step as f64 / 36_000.;
    Clock {
        day: day + i32::from(hours >= 24.),
        hour: (hours % 24.) as f32,
    }
}

fn seed(day: i32) -> u64 {
    SEED ^ (day as u64).wrapping_mul(0xd6e8_feb8_6659_fd93)
}

/// 3 時間ごとの天気。日付だけで決まる。天気は少し続きやすい。
fn weather(clock: Clock) -> Weather {
    let block = i64::from(clock.day) * 8 + (clock.hour / 3.) as i64;
    let roll = |n: i64| {
        let mut rng = Rng::new(SEED ^ (n as u64).wrapping_mul(0x9e6c_63d0_876a_68de));
        rng.next();
        rng.next()
    };
    // その日の空もようと、その時間の空もよう
    let v = roll(i64::from(clock.day) + 1_000_000) * 0.55 + roll(block) * 0.45;
    let festival = festival(clock.day);
    let (sunny, cloudy) = match (season(clock.day), date(clock.day).month()) {
        // 梅雨
        (_, 6) => (0.4, 0.58),
        (Season::Winter, _) => (0.54, 0.64),
        _ => (0.6, 0.74),
    };
    // 聖夜は雪、花火と月は晴れ
    if festival == Some(Festival::Christmas) && date(clock.day).day() >= 24 {
        return if v < 0.3 { Weather::Cloudy } else { Weather::Snow };
    }
    let night = clock.hour >= 18.;
    if night && matches!(festival, Some(Festival::Fireworks | Festival::Moon)) && v < 0.8 {
        return Weather::Sunny;
    }
    match v {
        v if v < sunny => Weather::Sunny,
        v if v < cloudy => Weather::Cloudy,
        _ if season(clock.day) == Season::Winter => Weather::Snow,
        _ => Weather::Rain,
    }
}

impl App {
    /// 控えから、島の `day` 日目の朝 3 時を始める。
    pub fn restore(day: i32, data: &[u8]) -> Self {
        let saved = serde_json::from_slice(data).unwrap_or_else(|_| Saved {
            memory: Memory::default(),
            snow: 0.,
        });
        Self::begin(day, saved)
    }

    fn begin(day: i32, saved: Saved) -> Self {
        let data = serde_json::to_vec(&saved).expect("plain data");
        let clock = clock(day, 0);
        let mut world = World::new(clock, seed(day));
        world.weather = weather(clock);
        world.real = Some(world.weather);
        world.snow = saved.snow;
        if let Some(island) = saved.memory.island.clone() {
            world.island = island;
        }
        let before = world.villagers.each_ref().map(|v| v.pos);
        let mut app = Self {
            world,
            memory: saved.memory,
            scene: Scene::default(),
            director: Director::new(seed(day)),
            heard: Heard::default(),
            cues: vec![],
            day,
            step: 0,
            saved: data,
            before,
            festival: festival(clock.day),
        };
        app.remember_friends();
        app
    }

    pub fn checkpoint(&self) -> Vec<u8> {
        self.saved.clone()
    }

    fn now(&self) -> f64 {
        self.step as f64 * 0.1
    }

    /// `tick` まで、多くても `most` 回進める。残りを返す。
    pub fn advance(&mut self, tick: i64, most: u32) -> i64 {
        let goal = tick + SHIFT;
        let at = i64::from(self.day) * DAY + self.step;
        let left = goal - at;
        for _ in 0..left.min(i64::from(most)) {
            if self.step + 1 == DAY {
                self.turn();
            } else {
                self.step += 1;
                self.tick();
            }
        }
        (left - i64::from(most)).max(0)
    }

    /// 次の日へ。途中から見始めた人と同じになるように、控えにある物だけを引き継ぐ。
    fn turn(&mut self) {
        let mut memory = std::mem::take(&mut self.memory);
        memory.island = Some(self.world.island.clone());
        memory.turn_page();
        let saved = Saved {
            memory,
            snow: self.world.snow,
        };
        let data = serde_json::to_vec(&saved).expect("plain data");
        let scene = std::mem::take(&mut self.scene);
        *self = Self::restore(self.day + 1, &data);
        self.scene = scene;
    }

    fn tick(&mut self) {
        let clock = clock(self.day, self.step);
        self.before = self.world.villagers.each_ref().map(|v| v.pos);
        self.world.real = Some(weather(clock));
        self.festival = festival(clock.day);
        let events = self.world.step(0.1, clock);
        if !events.is_empty() {
            events.iter().for_each(|e| self.memory.record(e));
            events.iter().for_each(|e| self.cheer_or_sigh(e));
            self.point_at_guest(&events);
            self.remember_friends();
        }
        self.talk();
        self.listen(&events);
    }

    fn remember_friends(&mut self) {
        for a in Who::ALL {
            for b in Who::ALL {
                self.world.friendship[a as usize][b as usize] = self.memory.friendship(a, b);
            }
        }
    }

    pub fn mood(&self) -> Mood {
        let clock = self.world.clock;
        Mood {
            hour: clock.hour,
            weather: self.world.weather,
            season: season(clock.day),
            festival: self.festival,
            guest: self.world.guest.map(|g| g.visit),
            muted: false,
        }
    }

    pub fn heard_cues(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.cues)
    }

    fn cue(&mut self, cue: Cue) {
        if !self.cues.contains(&cue) && self.cues.len() < 8 {
            self.cues.push(cue);
        }
    }

    fn listen(&mut self, events: &[Event]) {
        for e in events {
            match e.kind {
                EventKind::Fished(true) | EventKind::Caught(Some(_)) => self.cue(Cue::Caught),
                EventKind::Fished(false) | EventKind::Caught(None) => self.cue(Cue::Lost),
                EventKind::Harvested(_) => self.cue(Cue::Harvest),
                EventKind::Built(_) => self.cue(Cue::Built),
                _ => {}
            }
        }
        let now = self.now();
        for who in Who::ALL {
            let i = who as usize;
            let v = self.world.get(who);
            let (catch, build) = (v.catch, v.action == Action::Build);
            let said = v.bubble.as_ref().map(|b| &b.text);
            let spoke = said != self.heard.said[i].as_ref();
            if spoke {
                self.heard.said[i] = said.cloned();
                if self.heard.said[i].is_some() {
                    self.cue(Cue::Talk(who));
                }
            }
            if catch == Some(Catch::Bite) && self.heard.catches[i] != catch {
                self.cue(Cue::Found);
            }
            self.heard.catches[i] = catch;
            let strike = chara::strikes(who, now + 0.2); // 音が出るまでの遅れの分、早めに鳴らす
            if build && strike != self.heard.strikes[i] {
                self.cue(Cue::Hammer);
            }
            self.heard.strikes[i] = strike;
        }
        let guest = self.world.guest;
        if let Some(guest) = guest
            && !self.heard.guest
        {
            self.cue(Cue::Visit(guest.visit));
        }
        self.heard.guest = guest.is_some();
    }

    fn cheer_or_sigh(&mut self, event: &Event) {
        let who = event.who;
        let v = self.world.get(who);
        if v.bubble.is_some() || v.indoors() {
            return;
        }
        let line = match (event.kind, v.catch) {
            (EventKind::Fished(_), Some(catch)) => {
                catch.lines(who)[(self.now() * 10.) as usize % 2].into()
            }
            (EventKind::Caught(Some(bug)), _) => bug.line(who),
            (EventKind::Caught(None), _) => Bug::lost(who).into(),
            (EventKind::Harvested(crop), _) => crop.line(who),
            (EventKind::Built(work), _) if v.place == Place::Site(work) => {
                let told = self.world.villagers.iter().any(|v| {
                    v.bubble.as_ref().is_some_and(|b| b.text == work.line(v.who))
                });
                if told {
                    return;
                }
                work.line(who)
            }
            _ => return,
        };
        self.world.say(who, line);
    }

    fn point_at_guest(&mut self, events: &[Event]) {
        let able: Vec<_> = events
            .iter()
            .filter_map(|e| match e.kind {
                EventKind::Saw(visit) => Some((e.who, visit)),
                _ => None,
            })
            .filter(|(who, _)| self.world.get(*who).bubble.is_none())
            .collect();
        let turn = self.step as usize;
        if !able.is_empty() {
            let (who, visit) = able[turn % able.len()];
            let line = visit.line(who, self.memory.sight(who, visit));
            self.world.say(who, line.into());
        }
    }

    fn talk(&mut self) {
        let now = self.now();
        if let Some((who, line)) = self.director.line(&self.world, now) {
            self.world.say(who, line);
        }
        let Some(topic) = self.director.next(&self.world, &self.memory, now) else {
            return;
        };
        let seed = seed(self.day) ^ self.step as u64;
        let line = fallback(&topic, &self.world, &self.memory, seed);
        let who = topic.who();
        let v = self.world.get(who);
        let action = v.action;
        let gone = v.indoors() || action == Action::Sleep;
        match topic {
            Topic::Diary(_, day) => self.memory.write_diary(who, DiaryPage { day, text: line }),
            Topic::Chat { to, .. } if action == Action::Chat(to) => {
                if let Some(script) = chat::read(&line) {
                    self.director.perform(who, to, script, now);
                }
            }
            Topic::Mutter(_) if !gone => self.world.say(who, line),
            _ => {}
        }
    }

    pub fn draw(&mut self, part: f32, p: &mut Painter) {
        // 0.1 秒ごとの位置の間をつなぐ
        let real = self.world.villagers.each_ref().map(|v| v.pos);
        for (v, old) in self.world.villagers.iter_mut().zip(self.before) {
            let (dx, dy) = (v.pos.0 - old.0, v.pos.1 - old.1);
            if dx.hypot(dy) < 20. {
                v.pos = (old.0 + dx * part, old.1 + dy * part);
            }
        }
        let seconds = self.now() + f64::from(part - 1.) * 0.1;
        self.scene.draw(&self.world, seconds.max(0.), true, p);
        for (v, pos) in self.world.villagers.iter_mut().zip(real) {
            v.pos = pos;
        }
    }

    pub fn portrait(&self, who: Who, p: &mut Painter) {
        let mut v = self.world.get(who).clone();
        v.pos = (100., 168.);
        v.facing_left = false;
        v.action = if v.action == Action::Sleep {
            Action::Nap
        } else {
            Action::Idle
        };
        v.catch = None;
        Pose::new(&v, 1.).draw(p, [1.; 3]);
    }

    pub fn status(&self) -> String {
        let clock = self.world.clock;
        let today = date(clock.day);
        let list: Vec<_> = Who::ALL.into_iter().map(|who| self.life(who)).collect();
        let light = crate::scene::light(clock.hour, self.world.weather);
        json!({
            "month": today.month(),
            "date": today.day(),
            "weekday": today.weekday().to_sunday_zero_offset(),
            "hour": clock.hour,
            "weather": match self.world.weather {
                Weather::Sunny => "晴れ",
                Weather::Cloudy => "くもり",
                Weather::Rain => "雨",
                Weather::Snow => "雪",
            },
            "festival": self.festival.map(Festival::name),
            "sea": [chara::lit(0x5fbcd6, light), chara::lit(0x3f9cc4, light)],
            "making": self.world.island.making().map(|w| w.name()),
            "guest": self.world.guest.map(|g| match g.visit {
                crate::visit::Visit::Whale => "クジラ",
                crate::visit::Visit::Dolphins => "イルカ",
                crate::visit::Visit::Birds => crate::visit::Visit::bird(season(clock.day)),
            }),
            "lives": list,
        })
        .to_string()
    }

    fn life(&self, who: Who) -> serde_json::Value {
        let v = self.world.get(who);
        let doing: String = match (v.action, v.place) {
            (Action::Idle, _) => "ひとやすみ".into(),
            (Action::Walk, _) => match v.plan {
                Action::Sleep => "おうちへかえる".into(),
                Action::Fish => "池へいく".into(),
                Action::Farm => "畑へいく".into(),
                Action::Chat(other) => format!("{}に会いにいく", other.name()),
                _ => "おさんぽ".into(),
            },
            (Action::Nap, _) => "おひるね".into(),
            (Action::Sleep, _) => "ぐっすり".into(),
            (Action::Fish, _) => "つり".into(),
            (Action::Farm, _) => "はたけしごと".into(),
            (Action::Build, Place::Site(work)) => format!("{}づくり", work.name()),
            (Action::Build, _) => "ものづくり".into(),
            (Action::Eat, _) => "もぐもぐ".into(),
            (Action::Sunbathe, _) => "日なたぼっこ".into(),
            (Action::Chat(other), _) => format!("{}とおしゃべり", other.name()),
            (Action::Play(play), _) => play.name().into(),
        };
        let mood = if v.action == Action::Sleep {
            "すやすや"
        } else {
            v.needs.mood()
        };
        let day = self.world.clock.day;
        let events: Vec<_> = self
            .memory
            .today(who, day)
            .iter()
            .map(|e| json!([e.hour, story(who, e.kind).0]))
            .collect();
        let bonds: Vec<_> = Who::ALL
            .into_iter()
            .filter(|o| *o != who)
            .map(|o| json!([o.name(), self.memory.friendship(who, o)]))
            .collect();
        let diary: Vec<_> = self
            .memory
            .diary(who)
            .iter()
            .rev()
            .take(7)
            .map(|p| {
                let d = date(p.day);
                json!([format!("{}月{}日", d.month(), d.day()), p.text])
            })
            .collect();
        json!({
            "name": who.name(),
            "x": v.pos.0, "y": v.pos.1,
            "indoors": v.indoors(),
            "doing": doing, "mood": mood,
            "events": events, "bonds": bonds, "diary": diary,
        })
    }
}
