//! 島、記憶、ことば、絵をつなぐ。
use std::{
    io,
    path::{Path, PathBuf},
    time::Instant,
};

use jiff::{
    Zoned,
    civil::{Date, Weekday},
};

use crate::{
    bug::Bug,
    card::{self, Card},
    chara, chat,
    island::Work,
    log::Log,
    memory::{DiaryPage, Memory},
    news::{News, Story},
    paint::{Painter, Rect},
    reader::{Reader, Speech},
    scene::{self, Scene},
    season::{date, festival, season},
    shell::{Input, Screen},
    sky::{Day, Sky},
    sound::{Cue, Mood},
    speaker::{self, Speaker},
    talk::{Director, Topic, accept, fallback, prompt},
    villager::{Action, Catch, Place, Who},
    visit::Visit,
    voice::Voice,
    world::{Clock, Event, EventKind, Weather, World},
};

/// 記憶を保存する間隔 (秒)。
const SAVE: f64 = 600.;
/// カードを開いておく秒数。
const CARD: f64 = 30.;

#[derive(Default)]
pub struct Options {
    /// 始まりの時刻。なければ本当の時刻。
    pub hour: Option<f32>,
    /// 始まりの日付。なければ今日。
    pub date: Option<Date>,
    pub weather: Option<Weather>,
    pub seed: Option<u64>,
    /// 記憶を残すフォルダ。
    pub data: Option<PathBuf>,
    /// llama-server とモデルのあるフォルダ。
    pub llm: Option<PathBuf>,
    /// Claude API のキーを書いたファイル。
    pub claude: Option<PathBuf>,
    /// 緯度と経度を書いたファイル。
    pub place: Option<PathBuf>,
    /// ニュースの RSS のアドレス。
    pub news: Option<String>,
    /// 読み上げのプログラムと声のあるフォルダ。
    pub voice: Option<PathBuf>,
    /// 音を出す先。`auto` なら画面。`none` ならボタンだけ出す。
    pub sound: Option<String>,
    /// いつもこのお客さんを呼ぶ (見本用)。
    pub visit: Option<Visit>,
}

/// 前に見た様子。変わったときに音を鳴らす。
#[derive(Default)]
struct Heard {
    catches: [Option<Catch>; 4],
    said: [Option<String>; 4],
    strikes: [i64; 4],
    guest: bool,
    card: Option<Who>,
}

pub struct App {
    pub world: World,
    pub memory: Memory,
    pub scene: Scene,
    director: Director,
    voice: Voice,
    sky: Option<Sky>,
    news: Option<News>,
    reader: Option<Reader>,
    log: Log,
    /// 音のボタンを出すか。
    audible: bool,
    speaker: Option<Speaker>,
    heard: Heard,
    /// 今回鳴らす音。
    pub cues: Vec<Cue>,
    celsius: Option<f32>,
    /// 言語モデルに頼んでいること。
    pending: Option<Topic>,
    data: Option<PathBuf>,
    /// 最後に読んだか書いたファイルの中身。
    on_disk: Option<Vec<u8>>,
    /// 開いているカードと、閉じる時刻。
    open: Option<(Who, f64)>,
    clicks: Vec<(f32, f32)>,
    now: f64,
    saved: f64,
    seed: u64,
    hour: Option<f32>,
    date: Option<Date>,
    started: Instant,
}

impl App {
    pub fn new(options: Options, clock: Clock) -> Self {
        let clock_seed = || {
            let time = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
            time.as_secs()
        };
        let seed = options.seed.unwrap_or_else(clock_seed);
        let speech = Speech::default();
        // 音もニュースもなければ、読み上げもない
        let reader = options
            .voice
            .filter(|_| options.news.is_some() && options.sound.is_some())
            .map(|dir| Reader::start(dir, speech.clone()));
        let mut world = World::new(clock, seed);
        if let Some(weather) = options.weather {
            world.fixed = Some(weather);
            world.weather = weather;
            world.snow = if weather == Weather::Snow { 1. } else { 0. };
        }
        world.invited = options.visit;
        let mut app = Self {
            world,
            memory: Memory::default(),
            scene: Scene::default(),
            director: Director::new(seed),
            voice: Voice::start(options.claude.as_deref(), options.llm.as_deref()),
            sky: options.place.as_deref().and_then(|file| {
                Sky::start(file)
                    .map_err(|error| log::warn!("no real weather: {error}"))
                    .ok()
            }),
            news: options.news.map(News::start),
            reader,
            log: Log::default(),
            audible: options.sound.is_some(),
            speaker: None,
            heard: Heard::default(),
            cues: vec![],
            celsius: None,
            pending: None,
            data: options.data,
            on_disk: None,
            open: None,
            clicks: vec![],
            now: 0.,
            saved: 0.,
            seed,
            hour: options.hour,
            date: options.date,
            started: Instant::now(),
        };
        if let Some(dir) = app.data.clone()
            && let Err(error) = app.join_disk(&dir)
        {
            log::warn!("cannot read {}: {error}", dir.display());
        }
        app.log.recall(&app.memory, clock.day);
        app.remember_friends();
        app.scene.label = app.label(clock);
        app.scene.muted = app.audible.then_some(app.memory.muted);
        app.speaker = options
            .sound
            .filter(|device| device != "none")
            .map(|device| Speaker::start(device, app.mood(), speech));
        app
    }

    /// 本当の時刻。`--time` があれば、そこから進めた時刻。
    pub fn clock(date: Option<Date>, hour: Option<f32>, elapsed: f64) -> Clock {
        let now = Zoned::now();
        let epoch = jiff::civil::date(1970, 1, 1);
        let day = epoch
            .until(date.unwrap_or(now.date()))
            .map_or(0, |span| span.get_days());
        let time = now.time();
        let real = f32::from(time.hour())
            + f32::from(time.minute()) / 60.
            + f32::from(time.second()) / 3600.;
        match hour {
            None => Clock { day, hour: real },
            Some(start) => {
                let hours = f64::from(start) + elapsed / 3600.;
                Clock {
                    day: day + (hours / 24.) as i32,
                    hour: (hours % 24.) as f32,
                }
            }
        }
    }

    fn label(&self, clock: Clock) -> String {
        let mut text = label(date(clock.day), clock.hour, self.world.weather);
        if let Some(celsius) = self.celsius {
            text += &format!(" {}度", celsius.round() as i32);
        }
        if let Some(festival) = festival(clock.day) {
            text += &format!(" {}", festival.name());
        }
        text
    }

    fn remember_friends(&mut self) {
        for a in Who::ALL {
            for b in Who::ALL {
                self.world.friendship[a as usize][b as usize] = self.memory.friendship(a, b);
            }
        }
    }

    pub fn click(&mut self, x: f32, y: f32) {
        if self.audible && scene::SOUND.contains(x, y) {
            self.mute();
        } else if self.scene.reading.is_some() && scene::READ.contains(x, y) {
            self.read_aloud();
        } else {
            self.clicks.push((x, y));
        }
    }

    /// 音を消すか、戻す。次に始めたときも同じにする。
    fn mute(&mut self) {
        self.memory.muted = !self.memory.muted;
        if self.memory.muted
            && let Some(reader) = &mut self.reader
        {
            reader.stop();
        }
        self.saved = f64::MIN;
    }

    fn stories(news: &Option<News>, now: f64) -> &[Story] {
        news.as_ref().map_or(&[], |news| news.stories(now))
    }

    /// 今のニュースを読む。読んでいれば止める。
    fn read_aloud(&mut self) {
        if let Some(reader) = &mut self.reader {
            reader.press(Self::stories(&self.news, self.now));
        }
    }

    fn mood(&self) -> Mood {
        let clock = self.world.clock;
        Mood {
            hour: clock.hour,
            weather: self.world.weather,
            season: season(clock.day),
            festival: festival(clock.day),
            guest: self.world.guest.map(|g| g.visit),
            muted: self.memory.muted,
        }
    }

    /// 前と変わった所から、鳴らす音を決める。
    fn listen(&mut self, events: &[Event], now: f64) {
        let mut cues: Vec<_> = events
            .iter()
            .filter_map(|e| match e.kind {
                EventKind::Fished(true) | EventKind::Caught(Some(_)) => Some(Cue::Caught),
                EventKind::Fished(false) | EventKind::Caught(None) => Some(Cue::Lost),
                EventKind::Harvested(_) => Some(Cue::Harvest),
                EventKind::Built(_) => Some(Cue::Built),
                _ => None,
            })
            .collect();
        for v in &self.world.villagers {
            let i = v.who as usize;
            if v.catch == Some(Catch::Bite) && self.heard.catches[i] != v.catch {
                cues.push(Cue::Found);
            }
            self.heard.catches[i] = v.catch;
            let said = v.bubble.as_ref().map(|b| &b.text);
            if said != self.heard.said[i].as_ref() {
                cues.extend(said.map(|_| Cue::Talk(v.who)));
                self.heard.said[i] = said.cloned();
            }
            // 絵の金づちが板に当たるときに聞こえるよう、少し早く渡す
            let strike = chara::strikes(v.who, now + speaker::LAG);
            if v.action == Action::Build && strike != self.heard.strikes[i] {
                cues.push(Cue::Hammer);
            }
            self.heard.strikes[i] = strike;
        }
        let guest = self.world.guest;
        if !self.heard.guest {
            cues.extend(guest.map(|g| Cue::Visit(g.visit)));
        }
        self.heard.guest = guest.is_some();
        let card = self.open.map(|o| o.0);
        if card != self.heard.card {
            cues.push(Cue::Click);
            self.heard.card = card;
        }
        // 4 匹で喜んでも、音は 1 度
        let mut once: Vec<Cue> = vec![];
        for cue in cues {
            if !once.contains(&cue) {
                once.push(cue);
            }
        }
        self.cues = once;
        self.scene.muted = self.audible.then_some(self.memory.muted);
        if let Some(speaker) = &self.speaker {
            speaker.set(self.mood());
            self.cues.iter().for_each(|cue| speaker.play(*cue));
        }
    }

    /// `now` 秒まで進める。
    pub fn tick(&mut self, now: f64, clock: Clock) {
        let real = self.sky.as_mut().and_then(|sky| sky.now(now));
        self.world.real = real.map(|r| r.weather);
        self.celsius = real.map(|r| r.celsius);
        let tomorrow = real.and_then(|r| r.tomorrow(date(clock.day)));
        self.scene.forecast = tomorrow.map(|day| (day.weather, forecast(day)));
        self.scene.news = self.news.as_mut().and_then(|news| news.strip(now));
        if let Some(reader) = &mut self.reader {
            let stories = Self::stories(&self.news, now);
            reader.tick(clock, self.memory.muted, stories);
            let ready = !stories.is_empty() || reader.reading();
            self.scene.reading = ready.then(|| reader.reading());
        }
        let events = self.world.step((now - self.now) as f32, clock);
        self.now = now;
        if !events.is_empty() {
            events.iter().for_each(|e| self.memory.record(e));
            events.iter().for_each(|e| self.log.add(e));
            events.iter().for_each(|e| self.cheer_or_sigh(e));
            self.point_at_guest(&events);
            self.remember_friends();
        }
        self.scene.log = self.log.notes(clock.day);
        // 大きなできごとは、電源が切れても消えないように、すぐに残す
        if events
            .iter()
            .any(|e| matches!(e.kind, EventKind::Built(_) | EventKind::Harvested(_)))
        {
            self.saved = f64::MIN;
        }
        self.talk(now);
        self.show_card(now);
        self.listen(&events, now);
        if now - self.saved >= SAVE {
            self.saved = now;
            self.save();
        }
    }

    /// 釣れたとき、野菜がとれたときなどは、その場で声が出る。
    fn cheer_or_sigh(&mut self, event: &Event) {
        let who = event.who;
        let v = self.world.get(who);
        if v.bubble.is_some() || v.thinking > 0. || v.indoors() {
            return;
        }
        let line = match (event.kind, v.catch) {
            (EventKind::Fished(_), Some(catch)) => {
                catch.lines(who)[(self.now * 10.) as usize % 2].into()
            }
            (EventKind::Caught(Some(bug)), _) => bug.line(who),
            (EventKind::Caught(None), _) => Bug::lost(who).into(),
            (EventKind::Harvested(crop), _) => crop.line(who),
            // 4 匹が一度に話さないように、近くの 1 匹だけ
            (EventKind::Built(work), _)
                if v.place == Place::Site(work) && !self.announced(work) =>
            {
                work.line(who)
            }
            _ => return,
        };
        self.world.say(who, line);
    }

    /// お客さんに気づいた中の 1 匹が、声を上げる。
    fn point_at_guest(&mut self, events: &[Event]) {
        let able: Vec<_> = events
            .iter()
            .filter_map(|e| match e.kind {
                EventKind::Saw(visit) => Some((e.who, visit)),
                _ => None,
            })
            .filter(|(who, _)| {
                let v = self.world.get(*who);
                v.bubble.is_none() && v.thinking == 0.
            })
            .collect();
        let turn = (self.now * 10.) as usize;
        if !able.is_empty() {
            let (who, visit) = able[turn % able.len()];
            let line = visit.line(who, self.memory.sight(who, visit));
            self.world.say(who, line.into());
        }
    }

    /// できあがったことを、だれかがもう言っているか。
    fn announced(&self, work: Work) -> bool {
        self.world.villagers.iter().any(|v| {
            let said = v.bubble.as_ref().map(|b| b.text.as_str());
            said == Some(work.line(v.who).as_str())
        })
    }

    fn talk(&mut self, now: f64) {
        if let Some(answer) = self.voice.poll()
            && let Some(topic) = self.pending.take()
        {
            let today = match &topic {
                Topic::Diary(who, day) => self.memory.today(*who, *day),
                _ => vec![],
            };
            let line = match answer {
                Ok(raw) => {
                    let line = accept(&topic, &raw, &today);
                    let mark = if line.is_some() { "said" } else { "rejected" };
                    log::info!("{mark} {:?}: {}", topic.who(), raw.trim());
                    line
                }
                Err(error) => {
                    log::warn!("model: {error}");
                    None
                }
            };
            let line = line.unwrap_or_else(|| self.prepared(&topic));
            self.speak(&topic, line, now);
        }
        if let Some((who, line)) = self.director.line(&self.world, now) {
            self.world.say(who, line);
        }
        if self.pending.is_some() {
            return;
        }
        let Some(topic) = self.director.next(&self.world, &self.memory, now) else {
            return;
        };
        let who = topic.who();
        let question = prompt(&topic, &self.world, &self.memory);
        if self.voice.ask(who as usize, question, self.world.clock.day) {
            if !matches!(topic, Topic::Diary(..)) {
                self.world.think(who);
            }
            self.pending = Some(topic);
        } else {
            let line = self.prepared(&topic);
            self.speak(&topic, line, now);
        }
    }

    fn prepared(&self, topic: &Topic) -> String {
        let seed = self.seed ^ (self.now * 10.) as u64;
        fallback(topic, &self.world, &self.memory, seed)
    }

    /// 書けた文を、吹き出しか日記にする。もう話せない子の分は捨てる。
    fn speak(&mut self, topic: &Topic, line: String, now: f64) {
        let who = topic.who();
        let v = self.world.get(who);
        let action = v.action;
        let gone = v.indoors() || action == Action::Sleep;
        match topic {
            Topic::Diary(_, day) => {
                let day = *day;
                self.memory.write_diary(who, DiaryPage { day, text: line });
            }
            Topic::Chat { to, .. } if action == Action::Chat(*to) => {
                self.world.stop_thinking(who);
                if let Some(script) = chat::read(&line) {
                    self.director.perform(who, *to, script, now);
                }
            }
            Topic::Mutter(_) if !gone => self.world.say(who, line),
            _ => self.world.stop_thinking(who),
        }
    }

    fn show_card(&mut self, now: f64) {
        for (x, y) in std::mem::take(&mut self.clicks) {
            let on_card = self.open.is_some() && card::AREA.contains(x, y);
            let who = chara::hit(&self.world, x, y).filter(|_| !on_card);
            let same = self.open.map(|o| o.0) == who;
            self.open = who.filter(|_| !same).map(|who| (who, now + CARD));
        }
        self.open = self.open.filter(|(_, until)| now < *until);
        let card = |(who, _)| Card::new(who, &self.world, &self.memory);
        self.scene.card = self.open.map(card);
    }

    /// 知らない中身のファイルがあれば読み込み、今の島の記憶をそこへ足す。
    ///
    /// USB メモリは、始まった後に見えるようになることがある。
    fn join_disk(&mut self, dir: &Path) -> io::Result<()> {
        let found = Memory::read(dir)?;
        if found.is_some() && found != self.on_disk {
            let mut old = Memory::parse(dir, found.as_deref().unwrap_or_default());
            self.memory.island = Some(self.world.island.clone());
            old.absorb(&self.memory);
            self.memory = old;
            if let Some(island) = self.memory.island.clone() {
                self.world.island = island;
            }
            self.on_disk = found;
            self.log.recall(&self.memory, self.world.clock.day);
            self.remember_friends();
        }
        Ok(())
    }

    fn save(&mut self) {
        let Some(dir) = self.data.clone() else { return };
        let result = self.join_disk(&dir).and_then(|()| {
            self.memory.island = Some(self.world.island.clone());
            // 夜の間など、変わっていなければ書かない
            if Some(self.memory.to_json()) != self.on_disk {
                self.on_disk = Some(self.memory.save(&dir)?);
            }
            Ok(())
        });
        if let Err(error) = result {
            log::warn!("cannot save to {}: {error}", dir.display());
        }
    }
}

fn sky_name(weather: Weather) -> &'static str {
    match weather {
        Weather::Sunny => "晴れ",
        Weather::Cloudy => "くもり",
        Weather::Rain => "雨",
        Weather::Snow => "雪",
    }
}

/// あしたの予報。降る確率は 10% きざみ。
fn forecast(day: Day) -> String {
    let degrees = |v: f32| v.round() as i32;
    let mut text = format!(
        "あした {}  最高{}度 最低{}度",
        sky_name(day.weather),
        degrees(day.high),
        degrees(day.low)
    );
    if let Some(chance) = day.chance {
        text += &format!("  降水{}%", (u32::from(chance) + 5) / 10 * 10);
    }
    text
}

fn label(date: Date, hour: f32, weather: Weather) -> String {
    let weekday = match date.weekday() {
        Weekday::Monday => "月",
        Weekday::Tuesday => "火",
        Weekday::Wednesday => "水",
        Weekday::Thursday => "木",
        Weekday::Friday => "金",
        Weekday::Saturday => "土",
        Weekday::Sunday => "日",
    };
    let sky = sky_name(weather);
    let minutes = (hour * 60. + 0.01) as u32;
    let (h, m) = (minutes / 60, minutes % 60);
    format!(
        "{}月{}日({weekday}) {h}:{m:02} {sky}",
        date.month(),
        date.day()
    )
}

impl Screen for App {
    fn name(&self) -> &str {
        "hakoniwa"
    }

    fn input(&mut self, input: Input) -> bool {
        match input {
            Input::Click(x, y) => self.click(x, y),
            Input::Key(key) if key == "m" => self.mute(),
            Input::Key(key) if key == "n" => self.read_aloud(),
            Input::Key(key) => return key != "escape",
            Input::Move(..) => {}
        }
        true
    }

    fn draw(&mut self, now: Instant, full: bool, p: &mut Painter) -> Vec<Rect> {
        let seconds = (now - self.started).as_secs_f64();
        let clock = Self::clock(self.date, self.hour, seconds);
        self.tick(seconds, clock);
        self.scene.label = self.label(clock);
        self.scene.draw(&self.world, seconds, full, p)
    }

    fn idle(&mut self, now: Instant) {
        let end = (now - self.started).as_secs_f64();
        // 世界は 1 回に 0.1 秒までしか進まないので、分けて進める
        let from = self.now.max(end - 2.);
        for i in 1..=10 {
            let seconds = from + (end - from) * f64::from(i) / 10.;
            self.tick(seconds, Self::clock(self.date, self.hour, seconds));
        }
    }

    fn close(&mut self) {
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        villager::Place,
        world::{Event, EventKind},
    };

    fn at(hour: f32) -> Clock {
        Clock { day: 50, hour }
    }

    fn app(hour: f32) -> App {
        App::new(
            Options {
                hour: Some(hour),
                seed: Some(3),
                weather: Some(Weather::Sunny),
                ..Options::default()
            },
            at(hour),
        )
    }

    #[test]
    fn click_opens_and_closes_the_card() {
        let mut a = app(12.);
        a.tick(0., at(12.));
        let (x, y) = a.world.get(Who::Nami).pos;
        a.click(x, y - 40.);
        a.tick(1., at(12.));
        assert_eq!(a.scene.card.as_ref().map(|c| c.who), Some(Who::Nami));
        let (x, y) = a.world.get(Who::Nami).pos;
        a.click(x, y - 40.);
        a.tick(2., at(12.));
        assert!(a.scene.card.is_none());

        a.click(x, y - 40.);
        a.tick(3., at(12.));
        a.tick(32., at(12.));
        assert!(a.scene.card.is_some());
        a.tick(34., at(12.));
        assert!(a.scene.card.is_none());
    }

    #[test]
    fn the_corner_button_mutes_and_is_remembered() {
        let dir = std::env::temp_dir().join(format!("hakoniwa-mute-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let start = || {
            let options = Options {
                hour: Some(12.),
                data: Some(dir.clone()),
                sound: Some("none".into()),
                ..Options::default()
            };
            App::new(options, at(12.))
        };
        let mut a = start();
        assert_eq!(a.scene.muted, Some(false));
        let r = scene::SOUND;
        a.click(r.x + r.w / 2., r.y + r.h / 2.);
        a.tick(0.1, at(12.));
        assert_eq!((a.scene.muted, a.mood().muted), (Some(true), true));
        assert!(a.scene.card.is_none());
        assert_eq!(start().scene.muted, Some(true));
        a.input(Input::Key("m".into()));
        a.tick(0.2, at(12.));
        assert_eq!(start().scene.muted, Some(false));
        std::fs::remove_dir_all(&dir).unwrap();
        // 音のない版には、ボタンもない
        assert_eq!(app(12.).scene.muted, None);
    }

    #[test]
    fn the_news_button_reads_and_stops() {
        let with = |sound: Option<&str>| {
            let options = Options {
                hour: Some(12.),
                news: Some("http://127.0.0.1:9/".into()),
                voice: Some("/no/such/place".into()),
                sound: sound.map(String::from),
                ..Options::default()
            };
            App::new(options, at(12.))
        };
        let mut a = with(Some("none"));
        a.tick(0.1, at(12.));
        // 見出しが届くまで、ボタンはない
        assert_eq!(a.scene.reading, None);
        let (title, detail) = ("あ".into(), String::new());
        a.news = Some(News::told(vec![Story { title, detail }]));
        a.tick(0.2, at(12.));
        assert_eq!(a.scene.reading, Some(false));
        let speech = Speech::default();
        // 声のプログラムを待たずに、押したことだけを見る
        a.reader = Some(Reader::silent(speech.clone()));
        let r = scene::READ;
        a.click(r.x + r.w / 2., r.y + r.h / 2.);
        a.tick(0.3, at(12.));
        assert_eq!(a.scene.reading, Some(true));
        a.input(Input::Key("n".into()));
        a.tick(0.4, at(12.));
        assert_eq!(a.scene.reading, Some(false));
        // 音を消すと、読むのもやめる
        a.input(Input::Key("n".into()));
        a.input(Input::Key("m".into()));
        assert!(!speech.active());
        assert!(with(None).reader.is_none());
    }

    #[test]
    fn what_happens_is_heard_once() {
        let mut a = app(12.);
        a.tick(0., at(12.));
        a.world.say(Who::Nami, "いい天気です。".into());
        a.tick(0.1, at(12.));
        assert_eq!(a.cues, [Cue::Talk(Who::Nami)]);
        a.tick(0.2, at(12.));
        assert_eq!(a.cues, []);
        let mut heard = std::collections::HashSet::new();
        for i in 3..(20 * 36_000) {
            let seconds = f64::from(i) * 0.1;
            a.tick(seconds, at(6. + (seconds / 3600.) as f32 % 15.));
            for cue in &a.cues {
                heard.insert(match cue {
                    Cue::Talk(_) => Cue::Talk(Who::Mochi),
                    Cue::Visit(_) => Cue::Visit(Visit::Whale),
                    cue => *cue,
                });
            }
        }
        for cue in [
            Cue::Found,
            Cue::Caught,
            Cue::Lost,
            Cue::Hammer,
            Cue::Talk(Who::Mochi),
            Cue::Visit(Visit::Whale),
        ] {
            assert!(heard.contains(&cue), "{cue:?} {heard:?}");
        }
    }

    #[test]
    fn the_hammer_is_sent_just_before_it_lands() {
        let mut a = app(12.);
        a.tick(0., at(12.));
        let mut heard = 0;
        for i in 1..2000 {
            let now = f64::from(i) / 100.;
            a.world.villagers[Who::Nami as usize].action = Action::Build;
            a.now = now;
            a.listen(&[], now);
            if a.cues.contains(&Cue::Hammer) {
                heard += 1;
                let hits = |t| chara::strikes(Who::Nami, t);
                assert_eq!(hits(now), hits(now + speaker::LAG - 0.02), "{now}");
                assert_ne!(hits(now), hits(now + speaker::LAG + 0.02), "{now}");
            }
        }
        assert_eq!(heard, 10);
    }

    #[test]
    fn one_of_them_points_at_the_guest() {
        for visit in Visit::ALL {
            let mut a = app(12.);
            a.world.invited = Some(visit);
            let mut said = 0;
            let mut before = vec![None; 4];
            for i in 0..100 {
                a.tick(f64::from(i) * 0.1, at(12.));
                for (v, old) in a.world.villagers.iter().zip(&mut before) {
                    let text = v.bubble.as_ref().map(|b| b.text.clone());
                    let new = text != *old && text.is_some();
                    let about = visit.lines(v.who).concat();
                    let about: Vec<_> = about.iter().map(|l| Some(l.to_string())).collect();
                    said += usize::from(new && about.contains(&text));
                    *old = text;
                }
            }
            assert_eq!(said, 1, "{visit:?}");
            assert!(a.world.villagers.iter().any(|v| v.cheer > 0.));
        }
    }

    #[test]
    fn tomorrow_is_shown_with_the_real_weather() {
        let (tell, news) = std::sync::mpsc::channel();
        let mut a = app(12.);
        a.tick(0., at(12.));
        assert_eq!(a.scene.forecast, None);
        a.sky = Some(Sky::with(news));
        let day = Day {
            date: date(51),
            weather: Weather::Rain,
            high: 7.6,
            low: -0.4,
            chance: Some(84),
        };
        let now = crate::sky::Now {
            weather: Weather::Sunny,
            celsius: 5.,
            days: [None, Some(day), None],
        };
        tell.send(now).unwrap();
        a.tick(1., at(12.));
        let text = "あした 雨  最高8度 最低0度  降水80%".to_string();
        assert_eq!(a.scene.forecast, Some((Weather::Rain, text)));
        a.tick(2., Clock { day: 51, hour: 0. });
        assert_eq!(a.scene.forecast, None);
    }

    #[test]
    fn card_shows_the_latest_diary() {
        let mut a = app(12.);
        for (day, text) in [(48, "おととい。"), (49, "きのうの日記。")] {
            let page = DiaryPage {
                day,
                text: text.into(),
            };
            a.memory.write_diary(Who::Mochi, page);
        }
        let card = Card::new(Who::Mochi, &a.world, &a.memory);
        assert_eq!(
            card.pages[0],
            ("きのう".into(), vec!["きのうの日記。".into()])
        );
        assert_eq!(card.pages[1].0, "2日前");
    }

    #[test]
    fn island_lives_without_llm() {
        let mut a = app(6.);
        let mut spoke = [0; 4];
        let mut before: [Option<String>; 4] = Default::default();
        for i in 0..(18 * 36_000) {
            let seconds = f64::from(i) * 0.1;
            a.tick(seconds, at(6. + (seconds / 3600.) as f32));
            for v in &a.world.villagers {
                let text = v.bubble.as_ref().map(|b| b.text.clone());
                let old = &mut before[v.who as usize];
                if text.is_some() && text != *old {
                    spoke[v.who as usize] += 1;
                }
                *old = text;
            }
        }
        for who in Who::ALL {
            assert!(spoke[who as usize] > 20, "{who:?} {spoke:?}");
            assert_eq!(a.memory.diary(who).len(), 1, "{who:?}");
        }
        assert!(a.memory.friendship(Who::Mochi, Who::Sora) >= 30);
    }

    #[test]
    fn reply_to_a_sleeping_villager_is_dropped() {
        let mut a = app(23.);
        a.tick(0., at(23.));
        assert_eq!(a.world.get(Who::Sora).place, Place::Home(Who::Sora));
        a.speak(&Topic::Mutter(Who::Sora), "まだ起きてるよ。".into(), 0.);
        assert!(a.world.get(Who::Sora).bubble.is_none());
        // 日記は寝ていても書ける
        a.speak(&Topic::Diary(Who::Sora, 50), "畑で遊んだよ。".into(), 0.);
        assert_eq!(a.memory.diary(Who::Sora).len(), 1);
    }

    #[test]
    fn a_late_memory_folder_is_joined_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("hakoniwa-late-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut old = Memory::default();
        for day in 10..20 {
            let text = "むかしの日記。".into();
            old.write_diary(Who::Mochi, DiaryPage { day, text });
        }
        let options = Options {
            hour: Some(12.),
            data: Some(dir.clone()),
            ..Options::default()
        };
        // 始まったときは USB メモリがまだ見えず、後から現れる
        let mut a = App::new(options, at(12.));
        a.memory.record(&Event {
            day: 50,
            hour: 12.,
            who: Who::Mochi,
            kind: EventKind::Farmed,
        });
        std::fs::create_dir_all(&dir).unwrap();
        old.save(&dir).unwrap();
        a.tick(601., at(12.));
        let saved = Memory::load(&dir);
        assert_eq!(saved.diary(Who::Mochi).len(), 10);
        assert_eq!(saved.today(Who::Mochi, 50).len(), 1);
        assert_eq!(a.memory.diary(Who::Mochi).len(), 10);
    }

    #[test]
    fn most_chats_are_finished_even_when_the_model_is_slow() {
        for delay in [0., 12., 26.] {
            let (mut opened, mut planned, mut said) = (0, 0, 0);
            let mut a = app(9.);
            let mut waiting: Option<(Topic, f64)> = None;
            for i in 0..(10 * 36_000) {
                let now = f64::from(i) * 0.1;
                a.world.step(0.1, at(9. + (now / 3600.) as f32));
                if let Some((topic, due)) = waiting.take() {
                    if now >= due {
                        let line = a.prepared(&topic);
                        a.speak(&topic, line.clone(), now);
                        if let Topic::Chat { from, to } = topic
                            && a.world.get(from).action == Action::Chat(to)
                        {
                            opened += 1;
                            planned += chat::read(&line).unwrap().len();
                        }
                    } else {
                        waiting = Some((topic, due));
                    }
                } else if let Some(topic) = a.director.next(&a.world, &a.memory, now) {
                    a.world.think(topic.who());
                    waiting = Some((topic, now + delay));
                }
                if let Some((who, line)) = a.director.line(&a.world, now) {
                    a.world.say(who, line);
                    said += 1;
                }
            }
            assert!(opened > 20, "{delay} {opened}");
            assert!(said * 100 >= planned * 95, "{delay}: {said}/{planned}");
        }
    }

    #[test]
    fn a_diary_answered_after_midnight_belongs_to_the_day_before() {
        let mut a = app(23.);
        a.speak(
            &Topic::Diary(Who::Nami, 49),
            "畑の世話をしました。".into(),
            0.,
        );
        assert_eq!(a.memory.diary(Who::Nami)[0].day, 49);
    }

    #[test]
    fn the_island_goes_on_while_the_screen_is_off() {
        let mut a = app(12.);
        a.world.villagers.iter_mut().for_each(|v| v.left = 100.);
        for i in 1..=20 {
            a.idle(a.started + std::time::Duration::from_secs(i));
        }
        let left = a.world.villagers[0].left;
        assert!((left - 80.).abs() < 0.5, "{left}");
    }

    #[test]
    fn the_island_is_still_grown_after_a_restart() {
        let dir = std::env::temp_dir().join(format!("hakoniwa-grown-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let start = |day: i32| {
            let options = Options {
                seed: Some(3),
                weather: Some(Weather::Sunny),
                data: Some(dir.clone()),
                ..Options::default()
            };
            App::new(options, Clock { day, hour: 9. })
        };
        let mut a = start(50);
        while !a.world.island.done(crate::island::Work::Bench) {
            a.world.island.build(10.);
        }
        let grown = a.world.island.clone();
        a.save();
        // 1 か月後に電源を入れる
        let b = start(80);
        assert_eq!(b.world.island, grown);
        let ripe = b.world.island.field(80.).iter().all(|f| f.1 == 4);
        assert!(ripe);
        // USB メモリが後から見えたとき
        let mut c = App::new(
            Options {
                seed: Some(3),
                ..Options::default()
            },
            Clock { day: 81, hour: 9. },
        );
        c.data = Some(dir.clone());
        c.save();
        assert_eq!(c.world.island, grown);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_catch_is_told_right_away() {
        let mut a = app(9.);
        a.world.fixed = Some(Weather::Sunny);
        let mut told = 0;
        for i in 0..200_000 {
            let now = f64::from(i) * 0.1;
            let quiet = a
                .world
                .villagers
                .each_ref()
                .map(|v| v.bubble.is_none() && v.thinking == 0.);
            let before = a.world.villagers.each_ref().map(|v| v.catch);
            a.tick(now, at(9.));
            for v in &a.world.villagers {
                let i = v.who as usize;
                if let Some(catch) = v.catch
                    && catch != Catch::Bite
                    && before[i] == Some(Catch::Bite)
                    && quiet[i]
                {
                    let text = v.bubble.as_ref().map(|b| b.text.as_str());
                    let right = text.is_some_and(|t| match v.bug {
                        Some(_) if catch == Catch::Escaped => t == Bug::lost(v.who),
                        Some(bug) => t == bug.line(v.who),
                        None => catch.lines(v.who).contains(&t),
                    });
                    assert!(right, "{text:?}");
                    told += 1;
                }
            }
        }
        assert!(told > 3, "{told}");
    }

    #[test]
    fn shows_the_real_weather() {
        let (tell, news) = std::sync::mpsc::channel();
        let options = Options {
            hour: Some(12.),
            ..Options::default()
        };
        let mut a = App::new(options, at(12.));
        a.sky = Some(Sky::with(news));
        let now = crate::sky::Now {
            weather: Weather::Snow,
            celsius: -0.4,
            days: [None; 3],
        };
        tell.send(now).unwrap();
        a.tick(0.1, at(12.));
        assert_eq!(a.world.weather, Weather::Snow);
        // 通算 40 日目は 2 月 10 日
        let clock = Clock { day: 40, hour: 12. };
        assert_eq!(a.label(clock), "2月10日(火) 12:00 雪 0度 バレンタイン");
    }

    #[test]
    fn saves_every_ten_minutes_and_on_exit() {
        let dir = std::env::temp_dir().join(format!("hakoniwa-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = App::new(
            Options {
                hour: Some(12.),
                data: Some(dir.clone()),
                ..Options::default()
            },
            at(12.),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let event = |kind| Event {
            day: 50,
            hour: 12.,
            who: Who::Nami,
            kind,
        };
        let saved = || Memory::load(&dir).today(Who::Nami, 50).len();
        a.memory.record(&event(EventKind::Fished(true)));
        a.tick(1., at(12.));
        a.tick(599., at(12.));
        assert_eq!(saved(), 0);
        a.tick(601., at(12.));
        assert_eq!(saved(), 1);
        a.memory.record(&event(EventKind::Farmed));
        a.close();
        assert_eq!(saved(), 2);
    }
}
