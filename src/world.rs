//! 島の進行。描画も言語モデルも知らない。
use serde::{Deserialize, Serialize};

use crate::bug::Bug;
use crate::island::{Crop, Island, Work};
use crate::play::Play;
use crate::season::{Festival, festival, season};
use crate::villager::{Action, Bubble, Catch, Needs, Place, Villager, Who};
use crate::visit::{Guest, NOTICE, Visit};

/// 歩く速さ (画素/秒)。
pub const WALK: f32 = 42.;
/// せりふを出しておく秒数。
pub const BUBBLE: f32 = 7.;
/// 1 回に進める時間の上限 (秒)。
const STEP: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    /// 通算の日。
    pub day: i32,
    pub hour: f32,
}

impl Clock {
    /// 通算の日。小数で時刻まで表す。
    pub fn time(self) -> f64 {
        f64::from(self.day) + f64::from(self.hour) / 24.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weather {
    Sunny,
    Cloudy,
    Rain,
    Snow,
}

impl Weather {
    /// 外にいるとぬれるか。
    pub fn wet(self) -> bool {
        matches!(self, Weather::Rain | Weather::Snow)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventKind {
    Woke,
    Overslept,
    /// 釣れたか。
    Fished(bool),
    Farmed,
    Ate,
    Napped,
    Sunbathed,
    Chatted(Who),
    RainStarted,
    SnowStarted,
    Walked,
    Played(Play),
    /// 野菜をとった。
    Harvested(Crop),
    /// みんなで作る物を手伝った。
    Helped(Work),
    /// みんなで作った物ができあがった。
    Built(Work),
    /// 行事を楽しんだ。
    Enjoyed(Festival),
    /// 虫をつかまえた。にげられたら `None`。
    Caught(Option<Bug>),
    /// 島の外から来たお客さんを見た。
    Saw(Visit),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub day: i32,
    pub hour: f32,
    pub who: Who,
    pub kind: EventKind,
}

pub struct World {
    pub villagers: [Villager; 4],
    pub weather: Weather,
    pub clock: Clock,
    /// 天気を固定する。
    pub fixed: Option<Weather>,
    /// 本当の天気。分かっている間は、島もこれに合わせる。
    pub real: Option<Weather>,
    /// 積もった雪。0〜1。
    pub snow: f32,
    /// 日をまたいで育つもの。
    pub island: Island,
    /// 海や空に来ているお客さん。
    pub guest: Option<Guest>,
    /// いつもこのお客さんを呼ぶ (見本用)。
    pub invited: Option<Visit>,
    /// 次のお客さんまでの秒数。
    until_guest: f32,
    guests: Rng,
    /// 行事を最後に楽しんだ日。
    enjoyed: [i32; 4],
    /// 相手の選びやすさ。0〜100。
    pub friendship: [[u8; 4]; 4],
    seed: u64,
    rng: Rng,
}

/// 同じ種から同じ並びを作る乱数。
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    /// 0 以上 1 未満。
    pub(crate) fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }
}

/// 道の交わる所と、場所の前。
const NODES: [(f32, f32); 18] = [
    (400., 480.),
    (760., 410.),
    (1160., 410.),
    (1510., 490.),
    (640., 590.),
    (940., 590.),
    (1230., 590.),
    (880., 790.),
    (470., 770.),
    (1130., 800.),
    (760., 900.),
    (1318., 645.),
    (520., 850.),
    (960., 512.),
    (650., 520.),
    (1395., 533.),
    (735., 950.),
    (1010., 715.),
];
const ROADS: [(usize, usize); 17] = [
    (0, 4),
    (1, 4),
    (1, 5),
    (2, 5),
    (2, 6),
    (3, 6),
    (4, 5),
    (5, 6),
    (4, 8),
    (4, 7),
    (5, 7),
    (6, 9),
    (7, 9),
    (7, 10),
    (7, 8),
    (6, 11),
    (8, 12),
];

/// 絵には描かない、草の上の近道。
const TRAILS: [(usize, usize); 6] = [(5, 13), (4, 14), (3, 15), (6, 15), (10, 16), (7, 17)];

fn links() -> impl Iterator<Item = &'static (usize, usize)> {
    ROADS.iter().chain(&TRAILS)
}

/// 絵を描くために、道の線を返す。
pub fn roads() -> impl Iterator<Item = [(f32, f32); 2]> {
    ROADS.iter().map(|(a, b)| [NODES[*a], NODES[*b]])
}

fn node(place: Place) -> usize {
    match place {
        Place::Home(who) => who as usize,
        Place::Plaza => 5,
        Place::Field => 8,
        Place::Pond => 9,
        Place::Tree => 10,
        Place::Swing => 11,
        Place::Sandbox => 12,
        Place::Meadow => 17,
        Place::Site(Work::FlowerBed) => 13,
        Place::Site(Work::Bench) => 14,
        Place::Site(Work::Birdhouse) => 15,
        Place::Site(Work::Pier) => 16,
        // あかりは広場から立てていく
        Place::Site(Work::Lanterns) => 5,
    }
}

/// `who` がその場所で立つ位置。重ならないように、1 匹ずつずらす。
pub fn spot(place: Place, who: Who) -> (f32, f32) {
    let (x, y) = NODES[node(place)];
    let (dx, dy) = match place {
        Place::Home(owner) if owner == who => (0., 0.),
        // 池のふちに並ぶ
        Place::Pond => [(65., -58.), (-10., 0.), (75., 25.), (140., 93.)][who as usize],
        Place::Field => [(-110., 0.), (-45., 20.), (15., -6.), (75., 14.)][who as usize],
        // 乗る子が真ん中。順番にしか来ない
        Place::Swing => (0., 24.),
        Place::Sandbox => [(-84., 0.), (-32., 36.), (34., 36.), (86., 2.)][who as usize],
        Place::Meadow => [(-85., 4.), (45., 30.), (-20., 40.), (100., -8.)][who as usize],
        Place::Site(Work::Lanterns) => {
            [(-125., 14.), (-50., 38.), (52., 30.), (125., 2.)][who as usize]
        }
        Place::Site(_) => [(-92., 2.), (-34., 18.), (32., 20.), (90., 0.)][who as usize],
        _ => [(-105., -8.), (-35., 24.), (35., -14.), (105., 18.)][who as usize],
    };
    (x + dx, y + dy)
}

/// 畑仕事で立つ位置。道ではなく、畑のうねの間。
fn plot(who: Who) -> (f32, f32) {
    [(395., 714.), (470., 749.), (545., 714.), (470., 682.)][who as usize]
}

/// 道に沿った経由点。最後は `end`。
fn route(from: (f32, f32), to: Place, end: (f32, f32), who: Who) -> Vec<(f32, f32)> {
    let far = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
    let goal = node(to);
    if far(from, end) < 160. {
        return vec![end];
    }
    // 着く所から逆に、各点までの近さを求める
    let mut cost = [f32::MAX; NODES.len()];
    cost[goal] = 0.;
    for _ in 0..NODES.len() {
        for &(a, b) in links() {
            let d = far(NODES[a], NODES[b]);
            cost[a] = cost[a].min(cost[b] + d);
            cost[b] = cost[b].min(cost[a] + d);
        }
    }
    let near = |list: &mut dyn Iterator<Item = usize>, at: (f32, f32)| {
        list.min_by(|a, b| {
            let total = |i: usize| far(at, NODES[i]) + cost[i];
            total(*a).total_cmp(&total(*b))
        })
    };
    // 遠回りや池の横断をしないように、まず近くの点に乗る
    let mut at = near(
        &mut (0..NODES.len()).filter(|i| far(from, NODES[*i]) < 330.),
        from,
    )
    .unwrap_or(goal);
    let (dx, dy) = [(-14., -6.), (12., 8.), (-6., 10.), (16., -8.)][who as usize];
    let mut path = vec![];
    while at != goal {
        path.push((NODES[at].0 + dx, NODES[at].1 + dy));
        let mut next = links().filter_map(|&(a, b)| match at {
            _ if a == at => Some(b),
            _ if b == at => Some(a),
            _ => None,
        });
        at = near(&mut next, NODES[at]).unwrap_or(goal);
    }
    path.push(end);
    path
}

/// したいことの好み。性格の違いはここと起きる時刻で決まる。
fn taste(who: Who, action: Action) -> f32 {
    let list = match who {
        Who::Mochi => [0.35, 0.0, 0.1, 0.25, 0.1, 0.0, 0.0],
        Who::Sora => [-0.3, 0.0, 0.1, 0.0, 0.0, 0.2, 0.35],
        Who::Tsumugi => [0.1, 0.0, -0.2, 0.0, 0.4, -0.1, 0.1],
        Who::Nami => [-0.2, 0.4, 0.3, 0.0, -0.1, 0.0, 0.0],
    };
    let i = match action {
        Action::Nap => 0,
        Action::Fish => 1,
        Action::Farm => 2,
        Action::Eat => 3,
        Action::Sunbathe => 4,
        Action::Chat(_) => 5,
        Action::Walk => 6,
        Action::Play(play) => return play.taste(who),
        Action::Build => return [0.05, 0.2, -0.05, 0.25][who as usize],
        Action::Idle | Action::Sleep => return 0.,
    };
    list[i]
}

impl World {
    pub fn new(clock: Clock, seed: u64) -> Self {
        let villagers = Who::ALL.map(|who| {
            let asleep = is_night(who, clock.hour);
            let place = if asleep {
                Place::Home(who)
            } else {
                Place::Plaza
            };
            let action = if asleep { Action::Sleep } else { Action::Idle };
            Villager {
                who,
                pos: spot(place, who),
                action,
                needs: Needs {
                    sleepy: 0.2,
                    hungry: 0.4,
                    lonely: 0.4,
                    bored: 0.3,
                },
                bubble: None,
                thinking: 0.,
                cheer: 0.,
                catch: None,
                bug: None,
                harvest: None,
                facing_left: false,
                place,
                route: vec![],
                plan: action,
                left: 5. + who as usize as f32 * 4.,
                last: Action::Idle,
                played: None,
            }
        });
        let mut world = Self {
            villagers,
            weather: Weather::Sunny,
            clock,
            fixed: None,
            real: None,
            snow: 0.,
            island: Island::new(clock.time(), season(clock.day)),
            guest: None,
            invited: None,
            until_guest: 180. + 240. * Rng::new(seed ^ 0xb1d).next(),
            guests: Rng::new(seed ^ 0xb1d5),
            enjoyed: [i32::MIN; 4],
            friendship: [[30; 4]; 4],
            seed,
            rng: Rng::new(seed),
        };
        world.weather = world.forecast(clock);
        world
    }

    pub fn get(&self, who: Who) -> &Villager {
        &self.villagers[who as usize]
    }

    fn edit(&mut self, who: Who) -> &mut Villager {
        &mut self.villagers[who as usize]
    }

    /// ことばを考え始める。答えがなければ、しばらくしてやめる。
    pub fn think(&mut self, who: Who) {
        self.edit(who).thinking = 45.;
    }

    pub fn say(&mut self, who: Who, text: String) {
        let v = self.edit(who);
        v.thinking = 0.;
        v.bubble = Some(Bubble { text, left: BUBBLE });
        // 話の途中なら、相手が答える間を残す
        if let Action::Chat(other) = v.action {
            for who in [who, other] {
                let v = self.edit(who);
                v.left = v.left.max(12.);
            }
        }
    }

    /// 考えるのをやめる。
    pub fn stop_thinking(&mut self, who: Who) {
        self.edit(who).thinking = 0.;
    }

    /// 3 時間ごとの天気。同じ島の同じ時刻なら、いつ見ても同じ。
    fn forecast(&self, clock: Clock) -> Weather {
        if let Some(weather) = self.fixed.or(self.real) {
            return weather;
        }
        let block = i64::from(clock.day) * 8 + (clock.hour / 3.) as i64;
        let mut rng = Rng::new(self.seed ^ (block as u64).wrapping_mul(0xd6e8_feb8_6659_fd93));
        rng.next();
        match rng.next() {
            v if v < 0.6 => Weather::Sunny,
            v if v < 0.83 => Weather::Cloudy,
            _ => Weather::Rain,
        }
    }

    /// 時間を進め、起きたことを返す。`dt` は秒で、長すぎる分は捨てる。
    pub fn step(&mut self, dt: f32, clock: Clock) -> Vec<Event> {
        let dt = dt.clamp(0., STEP);
        self.clock = clock;
        self.island.settle(clock.time());
        let mut kinds = vec![];
        let weather = self.forecast(clock);
        if weather != self.weather {
            self.weather = weather;
            let kind = match weather {
                Weather::Rain => Some(EventKind::RainStarted),
                Weather::Snow => Some(EventKind::SnowStarted),
                _ => None,
            };
            if let Some(kind) = kind {
                let awake = self.villagers.iter().filter(|v| v.action != Action::Sleep);
                kinds.extend(awake.map(|v| (v.who, kind)));
                for who in Who::ALL {
                    let outside = matches!(self.get(who).plan, Action::Nap | Action::Sunbathe);
                    if outside && !self.get(who).indoors() {
                        self.begin(who, Action::Idle);
                    }
                }
            }
        }
        if weather == Weather::Rain {
            self.island.tend(clock.day);
        }
        // 1 時間で積もり、3 時間でとける
        let change = if weather == Weather::Snow {
            1.
        } else {
            -1. / 3.
        };
        self.snow = (self.snow + dt / 3600. * change).clamp(0., 1.);
        for who in Who::ALL {
            // 天気が変わったら、合わない遊びはやめる
            if let Action::Play(play) = self.get(who).plan
                && !play.fits(self.weather, self.snow)
            {
                self.begin(who, Action::Idle);
            }
            self.live(who, dt, &mut kinds);
        }
        if let Some(festival) = festival(clock.day) {
            for who in Who::ALL {
                let v = self.get(who);
                let there = v.place == Place::Plaza && v.route.is_empty();
                if there && v.action != Action::Sleep && self.enjoyed[who as usize] != clock.day {
                    self.enjoyed[who as usize] = clock.day;
                    kinds.push((who, EventKind::Enjoyed(festival)));
                }
            }
        }
        self.welcome(dt, &mut kinds);
        for (who, kind) in &kinds {
            let joy = matches!(
                kind,
                EventKind::Fished(true)
                    | EventKind::Caught(Some(_))
                    | EventKind::Saw(_)
                    | EventKind::Enjoyed(_)
                    | EventKind::Built(_)
                    | EventKind::Harvested(_)
            );
            if joy {
                self.edit(*who).cheer = 6.;
            }
        }
        let event = |(who, kind)| Event {
            day: clock.day,
            hour: clock.hour,
            who,
            kind,
        };
        kinds.into_iter().map(event).collect()
    }

    /// お客さんを迎え、見送る。
    fn welcome(&mut self, dt: f32, kinds: &mut Vec<(Who, EventKind)>) {
        if let Some(guest) = &mut self.guest {
            let before = guest.age;
            guest.age += dt;
            let Guest { visit, age, .. } = *guest;
            if before < NOTICE && age >= NOTICE {
                let looking = self
                    .villagers
                    .iter()
                    .filter(|v| !v.indoors() && v.action != Action::Sleep && v.catch.is_none());
                kinds.extend(looking.map(|v| (v.who, EventKind::Saw(visit))));
            }
            if age >= visit.seconds() {
                self.guest = None;
                self.until_guest = match self.invited {
                    Some(_) => 10.,
                    None => self.guests.between(600., 1500.),
                };
            }
            return;
        }
        self.until_guest -= dt;
        let first = self.invited.is_some() && self.until_guest > 10.;
        if first {
            self.until_guest = 3.;
        }
        if self.until_guest > 0. {
            return;
        }
        let (weather, hour) = (self.weather, self.clock.hour);
        let able: Vec<_> = match self.invited {
            Some(visit) => vec![visit],
            None => Visit::ALL
                .into_iter()
                .filter(|v| v.fits(weather, hour))
                .collect(),
        };
        let i = (self.guests.next() * able.len() as f32) as usize;
        self.guest = able.get(i).map(|visit| Guest {
            visit: *visit,
            age: 0.,
            left: self.guests.next() < 0.5,
        });
    }

    fn live(&mut self, who: Who, dt: f32, kinds: &mut Vec<(Who, EventKind)>) {
        let hour = self.clock.hour;
        let v = self.edit(who);
        v.cheer = (v.cheer - dt).max(0.);
        if let Some(bubble) = &mut v.bubble {
            bubble.left -= dt;
            if bubble.left <= 0. {
                v.bubble = None;
            }
        }
        let rate = |hours: f32| dt / (hours * 3600.);
        let doing = |a: Action| if v.action == a { -1. } else { 0. };
        let chatting = matches!(v.action, Action::Chat(_));
        let resting = matches!(v.action, Action::Sleep | Action::Nap);
        let n = &mut v.needs;
        let change = |value: &mut f32, up: f32, down: f32, minutes: f32| {
            let by = if down < 0. {
                -dt / (minutes * 60.)
            } else {
                rate(up)
            };
            *value = (*value + by).clamp(0., 1.);
        };
        change(&mut n.sleepy, 2.5, if resting { -1. } else { 0. }, 6.);
        change(&mut n.hungry, 2., doing(Action::Eat), 1.2);
        change(&mut n.lonely, 0.4, if chatting { -1. } else { 0. }, 0.5);
        let fun = matches!(
            v.action,
            Action::Fish | Action::Farm | Action::Walk | Action::Play(_) | Action::Build
        );
        change(&mut n.bored, 0.3, if fun || resting { -1. } else { 0. }, 4.);

        if v.thinking > 0. {
            v.thinking = (v.thinking - dt).max(0.);
            return;
        }
        if let Action::Chat(other) = v.action
            && self.get(other).thinking > 0.
        {
            return;
        }
        let v = self.edit(who);
        // 夜になったら、話の途中でなければ家へ帰る
        if is_night(who, hour) && v.plan != Action::Sleep && !chatting {
            return self.begin(who, Action::Sleep);
        }
        if let Some(&(x, y)) = v.route.first() {
            v.action = Action::Walk;
            let (dx, dy) = (x - v.pos.0, y - v.pos.1);
            let (far, reach) = (dx.hypot(dy), WALK * dt);
            if dx.abs() > 1. {
                v.facing_left = dx < 0.;
            }
            if far <= reach {
                v.pos = (x, y);
                v.route.remove(0);
            } else {
                v.pos = (v.pos.0 + dx / far * reach, v.pos.1 + dy / far * reach);
            }
            if v.route.is_empty() {
                self.arrive(who);
            }
            return;
        }
        if v.plan == Action::Sleep {
            if !is_night(who, hour) {
                let day = self.clock.day as u64;
                let lazy = Rng::new(self.seed ^ day << 3 ^ who as u64).next();
                let late = lazy < if who == Who::Mochi { 0.4 } else { 0.1 };
                kinds.push((
                    who,
                    if late {
                        EventKind::Overslept
                    } else {
                        EventKind::Woke
                    },
                ));
                self.begin(who, Action::Idle);
            }
            return;
        }
        v.left -= dt;
        if v.action == Action::Build
            && let Some(work) = self.island.build(dt)
        {
            // できあがった。みんなで喜ぶ
            for who in Who::ALL {
                let plan = self.get(who).plan;
                if plan == Action::Build {
                    self.edit(who).last = plan;
                    self.begin(who, Action::Idle);
                }
                if plan != Action::Sleep {
                    kinds.push((who, EventKind::Built(work)));
                }
            }
            return;
        }
        let v = self.get(who);
        if v.left <= 0. && !self.fishing(who, kinds) {
            self.finish(who, kinds);
        }
    }

    /// 釣りか虫とりを次の場面へ進める。まだ続けるなら true。
    fn fishing(&mut self, who: Who, kinds: &mut Vec<(Who, EventKind)>) -> bool {
        let v = self.get(who);
        let net = v.plan == Action::Play(Play::Bugs);
        if v.plan != Action::Fish && !net {
            return false;
        }
        let bug = v.bug;
        let catch = match v.catch {
            None => {
                if net {
                    let list = Bug::of(season(self.clock.day));
                    let i = (self.rng.next() * list.len() as f32) as usize;
                    self.edit(who).bug = list.get(i).copied();
                }
                Some(Catch::Bite)
            }
            Some(Catch::Bite) => {
                let landed = self.rng.next() < 0.6;
                let kind = if net {
                    EventKind::Caught(bug.filter(|_| landed))
                } else {
                    EventKind::Fished(landed)
                };
                kinds.push((who, kind));
                Some(if landed {
                    Catch::Landed((self.rng.next() * 4.) as u8 % 4)
                } else {
                    Catch::Escaped
                })
            }
            Some(_) => None,
        };
        // 見せ場が終わったら、もう一度投げるか、やめる
        let again = catch.is_some() || self.rng.next() < 0.5;
        let wait = if net {
            self.rng.between(25., 50.)
        } else {
            self.rng.between(50., 120.)
        };
        let v = self.edit(who);
        v.catch = catch;
        if again {
            v.left = catch.map_or(wait, Catch::seconds);
        }
        again
    }

    /// 食べごろで、まだだれもとっていない畝。
    fn ripe(&self) -> Option<(usize, Crop)> {
        let field = self.island.field(self.clock.time()).into_iter().enumerate();
        let taken = |row| {
            self.villagers
                .iter()
                .any(|v| v.harvest.is_some_and(|h| h.0 == row))
        };
        field
            .filter(|(row, (_, stage))| *stage == 4 && !taken(*row))
            .map(|(row, (crop, _))| (row, crop))
            .next()
    }

    /// 目的の場所に着いた。
    fn arrive(&mut self, who: Who) {
        let plan = self.get(who).plan;
        if let Action::Chat(other) = plan {
            let there = self.get(other);
            let free = there.route.is_empty()
                && there.thinking == 0.
                && there.catch.is_none()
                && there.place == self.get(who).place
                && !matches!(there.plan, Action::Sleep | Action::Nap | Action::Chat(_));
            if !free {
                return self.begin(who, Action::Idle);
            }
            let left = self.rng.between(20., 28.);
            for (a, b) in [(who, other), (other, who)] {
                let facing_left = self.get(b).pos.0 < self.get(a).pos.0;
                let v = self.edit(a);
                (v.plan, v.action, v.left) = (Action::Chat(b), Action::Chat(b), left);
                v.harvest = None;
                v.facing_left = facing_left;
            }
            return;
        }
        let harvest = self.ripe().filter(|_| plan == Action::Farm);
        let v = self.edit(who);
        v.harvest = harvest;
        v.action = if plan == Action::Walk {
            Action::Idle
        } else {
            plan
        };
        if v.place == Place::Pond {
            v.facing_left = false;
        }
    }

    fn finish(&mut self, who: Who, kinds: &mut Vec<(Who, EventKind)>) {
        let plan = self.get(who).plan;
        let kind = match plan {
            Action::Nap => Some(EventKind::Napped),
            Action::Farm => {
                let (now, day) = (self.clock.time(), self.clock.day);
                Some(match self.get(who).harvest {
                    Some((row, crop)) => {
                        self.island.pick(row, now, season(day));
                        EventKind::Harvested(crop)
                    }
                    None => {
                        self.island.tend(day);
                        EventKind::Farmed
                    }
                })
            }
            Action::Build => self.island.making().map(EventKind::Helped),
            Action::Eat => Some(EventKind::Ate),
            Action::Sunbathe => Some(EventKind::Sunbathed),
            Action::Chat(other) => Some(EventKind::Chatted(other)),
            Action::Walk => Some(EventKind::Walked),
            // 釣りと虫とりの結果は、そのたびに伝えてある
            Action::Fish | Action::Play(Play::Bugs) | Action::Idle | Action::Sleep => None,
            Action::Play(play) => Some(EventKind::Played(play)),
        };
        kinds.extend(kind.map(|kind| (who, kind)));
        self.edit(who).last = plan;
        if let Action::Play(play) = plan {
            self.edit(who).played = Some(play);
        }
        let next = self.choose(who);
        self.begin(who, next);
    }

    fn choose(&mut self, who: Who) -> Action {
        let v = self.get(who);
        let (n, last, hour) = (v.needs, v.last, self.clock.hour);
        let rain = self.weather.wet();
        let meal = [7.5, 12., 18.].iter().any(|m| (hour - m).abs() < 0.5);
        let mut list = vec![
            (Action::Idle, 0.25),
            (
                Action::Nap,
                n.sleepy * 0.9 - if hour < 10. { 0.3 } else { 0. },
            ),
            (Action::Eat, n.hungry * 0.9 + if meal { 0.3 } else { 0. }),
            (Action::Walk, n.bored * 0.6 - if rain { 0.3 } else { 0. }),
            (Action::Fish, n.bored * 0.6),
            (Action::Farm, n.bored * 0.6 + 0.05),
        ];
        if self.island.making().is_some() {
            list.push((Action::Build, n.bored * 0.6));
        }
        if self.ripe().is_some() {
            list.push((Action::Farm, n.bored * 0.6 + 0.25));
        }
        for play in Play::ALL {
            let others = self.villagers.iter().filter(|o| o.who != who);
            let taken = others
                .filter(|o| {
                    o.plan == Action::Play(play) || o.place == Place::Swing && play == Play::Swing
                })
                .count();
            if play.fits(self.weather, self.snow) && taken < play.seats() {
                list.push((Action::Play(play), n.bored * 0.6));
            }
        }
        if !self.weather.wet() && (7. ..18.).contains(&hour) {
            let sun = if self.weather == Weather::Sunny {
                0.3
            } else {
                0.
            };
            list.push((Action::Sunbathe, sun));
        }
        for other in Who::ALL {
            let there = self.get(other);
            let busy = matches!(there.plan, Action::Sleep | Action::Nap | Action::Chat(_));
            // ブランコは 1 匹だけの場所
            let busy = busy || there.place == Place::Swing || there.catch.is_some();
            if other != who && !busy && there.route.is_empty() {
                let close = f32::from(self.friendship[who as usize][other as usize]) / 400.;
                list.push((Action::Chat(other), n.lonely * 0.7 + close));
            }
        }
        let played = self.get(who).played.map(Action::Play);
        let mut best = (Action::Idle, f32::MIN);
        for (action, score) in list {
            let again = match (action, last) {
                (Action::Chat(_), Action::Chat(_)) => 0.8,
                (a, b) if a == b => 0.6,
                // いつも同じ遊びにならないように
                (a, _) if Some(a) == played => 0.4,
                _ => 0.,
            };
            let score = score + taste(who, action) - again + self.rng.between(0., 0.4);
            if score > best.1 {
                best = (action, score);
            }
        }
        best.0
    }

    /// `action` をするために、場所を決めて歩き出す。
    fn begin(&mut self, who: Who, action: Action) {
        let rain = self.weather.wet();
        let home = Place::Home(who);
        let here = self.get(who).place;
        let roll = self.rng.next();
        let place = match action {
            Action::Sleep => home,
            Action::Nap | Action::Eat if rain => home,
            Action::Nap => Place::Tree,
            Action::Eat => Place::Plaza,
            Action::Fish => Place::Pond,
            Action::Farm => Place::Field,
            Action::Build => self.island.making().map_or(here, Place::Site),
            Action::Sunbathe if roll < 0.7 => Place::Plaza,
            Action::Sunbathe => Place::Tree,
            Action::Chat(other) => self.get(other).place,
            Action::Walk => {
                let mut list = vec![Place::Field, Place::Pond, Place::Plaza, Place::Tree, home];
                // できあがった物も見に行く
                let sights = Work::ALL.into_iter().filter(|w| *w != Work::Lanterns);
                list.extend(sights.filter(|w| self.island.done(*w)).map(Place::Site));
                let (i, n) = (list.iter().position(|p| *p == here), list.len());
                list[(i.unwrap_or(0) + 1 + (roll * (n - 1) as f32) as usize) % n]
            }
            Action::Play(play) => play.place(),
            // ブランコは、次の子のために空ける
            Action::Idle if here == Place::Swing => Place::Plaza,
            Action::Idle => here,
        };
        let (low, high) = match action {
            Action::Nap => (180., 420.),
            Action::Fish => (70., 170.),
            Action::Farm => (70., 160.),
            Action::Eat => (50., 90.),
            Action::Sunbathe => (120., 280.),
            Action::Walk => (5., 15.),
            Action::Play(Play::Bugs) => (25., 50.),
            Action::Play(_) => (60., 150.),
            Action::Build => (120., 240.),
            _ => (10., 28.),
        };
        let left = self.rng.between(low, high);
        let v = self.edit(who);
        (v.plan, v.left, v.place) = (action, left, place);
        (v.catch, v.bug, v.harvest) = (None, None, None);
        // 畑仕事が終わったら、野菜をふまないように、畑の外へ出る
        let planted = place == Place::Field && v.pos == plot(who);
        if action == Action::Idle && place == here && v.route.is_empty() && !planted {
            v.action = Action::Idle;
            return;
        }
        // 途中でやめたときも、道の途中に立ち止まらず最寄りの場所まで行く
        let end = match action {
            Action::Farm => plot(who),
            _ => spot(place, who),
        };
        v.route = route(v.pos, place, end, who);
        v.action = Action::Walk;
        if v.route == [v.pos] {
            v.route.clear();
            self.arrive(who);
        }
    }
}

/// `who` が寝ている時間か。
pub fn is_night(who: Who, hour: f32) -> bool {
    let (bed, wake) = who.hours();
    hour >= bed || hour < wake
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn at(hour: f32) -> Clock {
        Clock { day: 100, hour }
    }

    /// `from` 時から `hours` 時間進める。
    fn live(w: &mut World, from: f32, hours: f32, mut look: impl FnMut(&World, &[Event])) {
        for i in 0..(hours * 36000.) as u32 {
            let hour = from as f64 + f64::from(i) / 36000.;
            let clock = Clock {
                day: 100 + (hour / 24.) as i32,
                hour: (hour % 24.) as f32,
            };
            let events = w.step(0.1, clock);
            look(w, &events);
        }
    }

    #[test]
    fn guests_come_now_and_then_and_are_noticed() {
        let mut w = World::new(at(8.), 3);
        w.fixed = Some(Weather::Sunny);
        let (mut came, mut saw) = (vec![], HashSet::new());
        let mut here = false;
        live(&mut w, 8., 10., |w, events| {
            if let Some(guest) = w.guest
                && !here
            {
                came.push((w.clock.hour, guest.visit));
            }
            here = w.guest.is_some();
            for e in events {
                if let EventKind::Saw(visit) = e.kind {
                    saw.insert(visit);
                }
            }
        });
        // 始まってすぐに 1 度、あとは 10〜25 分おき
        assert!(came[0].0 < 8.2, "{came:?}");
        assert!((22..=60).contains(&came.len()), "{}", came.len());
        for pair in came.windows(2) {
            assert!(pair[1].0 - pair[0].0 > 0.16, "{pair:?}");
        }
        assert_eq!(saw.len(), 3, "{saw:?}");
    }

    #[test]
    fn birds_stay_away_in_rain_and_at_night() {
        for (hour, weather) in [(12., Weather::Rain), (22., Weather::Sunny)] {
            let mut w = World::new(at(hour), 3);
            w.fixed = Some(weather);
            let mut came = HashSet::new();
            for _ in 0..200_000 {
                w.step(0.1, at(hour));
                came.extend(w.guest.map(|g| g.visit));
            }
            assert!(came.contains(&Visit::Whale));
            assert!(!came.contains(&Visit::Birds), "{hour}");
        }
    }

    #[test]
    fn bugs_are_caught_by_season_and_never_in_the_rain() {
        // 4 月、7 月、10 月、1 月
        for day in [100, 200, 290, 375] {
            let clock = |hour| Clock { day, hour };
            let mut w = World::new(clock(8.), 5);
            w.fixed = Some(Weather::Sunny);
            let (mut caught, mut lost) = (HashSet::new(), 0);
            for i in 0..400_000 {
                for e in w.step(0.1, clock(8. + (i % 360_000) as f32 / 36_000.)) {
                    match e.kind {
                        EventKind::Caught(Some(bug)) => {
                            caught.insert(bug);
                        }
                        EventKind::Caught(None) => lost += 1,
                        _ => {}
                    }
                }
            }
            let there: HashSet<_> = Bug::of(season(day)).iter().copied().collect();
            assert_eq!(caught, there, "{day}");
            assert!(lost > 0);
        }
        for weather in [Weather::Rain, Weather::Snow] {
            assert!(!Play::Bugs.fits(weather, 0.));
        }
        assert!(!Play::Bugs.fits(Weather::Sunny, 0.2));
    }

    #[test]
    fn everyone_sleeps_at_home_at_night() {
        let mut w = World::new(at(20.), 1);
        live(&mut w, 20., 3., |_, _| {});
        for v in &w.villagers {
            assert_eq!(v.action, Action::Sleep, "{:?}", v.who);
            assert_eq!(v.place, Place::Home(v.who));
            assert!(v.indoors());
        }
    }

    #[test]
    fn a_day_is_varied() {
        let mut w = World::new(at(6.), 2);
        w.fixed = Some(Weather::Sunny);
        let mut kinds = vec![HashSet::new(); 4];
        let mut seconds = [[0u32; 3]; 4];
        live(&mut w, 6., 15., |w, _| {
            for v in &w.villagers {
                let action = match v.action {
                    Action::Chat(_) => Action::Chat(Who::Mochi),
                    a => a,
                };
                kinds[v.who as usize].insert(action);
                let i = [Action::Nap, Action::Sunbathe, Action::Fish]
                    .iter()
                    .position(|a| *a == action);
                if let Some(i) = i {
                    seconds[v.who as usize][i] += 1;
                }
            }
        });
        for (who, k) in Who::ALL.iter().zip(&kinds) {
            assert!(k.len() >= 6, "{who:?} {k:?}");
        }
        // 好きなことを、ほかの誰よりも長くしている
        for (who, i) in [(Who::Mochi, 0), (Who::Tsumugi, 1), (Who::Nami, 2)] {
            let mine = seconds[who as usize][i];
            let most = Who::ALL.iter().map(|w| seconds[*w as usize][i]).max();
            assert_eq!(Some(mine), most, "{who:?} {seconds:?}");
        }
    }

    #[test]
    fn they_farm_in_the_field_and_rest_outside() {
        let mut w = World::new(at(8.), 3);
        w.fixed = Some(Weather::Sunny);
        let mut farmed = HashSet::new();
        live(&mut w, 8., 10., |w, _| {
            for v in &w.villagers {
                match v.action {
                    Action::Farm => {
                        farmed.insert(v.who);
                        assert_eq!(v.pos, plot(v.who));
                    }
                    Action::Idle => assert_ne!(v.pos, plot(v.who), "{:?}", v.who),
                    _ => {}
                }
            }
        });
        assert!(farmed.len() >= 3, "{farmed:?}");
    }

    /// 1 日の間に、誰がどの遊びをしたか。
    fn plays(weather: Weather, seed: u64) -> HashSet<(Who, Play)> {
        let mut w = World::new(at(8.), seed);
        w.fixed = Some(weather);
        w.snow = if weather == Weather::Snow { 1. } else { 0. };
        let mut seen = HashSet::new();
        live(&mut w, 8., 12., |w, _| {
            for play in Play::ALL {
                let now = w
                    .villagers
                    .iter()
                    .filter(|v| v.action == Action::Play(play));
                let now: Vec<_> = now.collect();
                assert!(now.len() <= play.seats(), "{play:?}");
                assert!(now.is_empty() || play.fits(w.weather, w.snow), "{play:?}");
                assert!(now.iter().all(|v| v.place == play.place()));
                seen.extend(now.iter().map(|v| (v.who, play)));
            }
            // ブランコには、1 匹しかいない
            let near = w.villagers.iter().filter(|v| v.place == Place::Swing);
            assert!(near.count() <= 1);
        });
        seen
    }

    #[test]
    fn a_sunny_day_is_full_of_play() {
        let seen: HashSet<_> = plays(Weather::Sunny, 3);
        let kinds: HashSet<_> = seen.iter().map(|s| s.1).collect();
        assert_eq!(kinds.len(), 6, "{seen:?}");
        for who in Who::ALL {
            assert!(seen.iter().filter(|s| s.0 == who).count() >= 3, "{seen:?}");
        }
    }

    #[test]
    fn rain_and_snow_have_their_own_play() {
        assert!(plays(Weather::Rain, 2).contains(&(Who::Sora, Play::Puddle)));
        assert!(plays(Weather::Snow, 2).contains(&(Who::Sora, Play::Snow)));
    }

    #[test]
    fn a_change_of_weather_ends_the_play() {
        for (play, before, after) in [
            (Play::Swing, Weather::Sunny, Weather::Rain),
            (Play::Puddle, Weather::Rain, Weather::Cloudy),
        ] {
            let mut w = World::new(at(12.), 2);
            w.fixed = Some(before);
            w.step(0.1, at(12.));
            w.begin(Who::Sora, Action::Play(play));
            w.fixed = Some(after);
            w.step(0.1, at(12.));
            assert_ne!(w.get(Who::Sora).plan, Action::Play(play));
        }
    }

    #[test]
    fn a_good_catch_is_a_joy() {
        let mut w = World::new(at(9.), 4);
        w.fixed = Some(Weather::Sunny);
        let mut caught = 0;
        live(&mut w, 9., 6., |w, events| {
            for e in events.iter().filter(|e| e.kind == EventKind::Fished(true)) {
                caught += 1;
                assert!(w.get(e.who).cheer > 0.);
            }
        });
        assert!(caught > 0);
        for _ in 0..200 {
            w.villagers.iter_mut().for_each(|v| v.left = 99.);
            w.step(0.1, at(15.));
        }
        assert!(w.villagers.iter().all(|v| v.cheer == 0.));
    }

    /// 起きてから寝るまでを `days` 日くり返し、できごとを集める。
    fn days(w: &mut World, days: i32) -> Vec<Event> {
        let mut all = vec![];
        for day in 110..110 + days {
            for i in 0..16 * 36_000 {
                let hour = 5.5 + i as f32 / 36_000.;
                all.extend(w.step(0.1, Clock { day, hour }));
                for v in &w.villagers {
                    if v.action == Action::Build {
                        let work = w.island.making().unwrap();
                        assert_eq!(v.place, Place::Site(work));
                    }
                    assert!(v.harvest.is_none() || v.action == Action::Farm);
                }
            }
        }
        all
    }

    #[test]
    fn villagers_build_and_harvest_together() {
        let mut w = World::new(
            Clock {
                day: 110,
                hour: 5.5,
            },
            5,
        );
        // もうすぐできあがる花だん
        while w.island.progress()[0] < 3 {
            w.island.build(10.);
        }
        let events = days(&mut w, 2);
        let built: Vec<_> = events
            .iter()
            .filter(|e| e.kind == EventKind::Built(Work::FlowerBed))
            .collect();
        assert!(!built.is_empty());
        assert!(w.island.done(Work::FlowerBed));
        assert!(w.island.making() == Some(Work::Bench));
        let of = |f: &dyn Fn(EventKind) -> bool| events.iter().filter(|e| f(e.kind)).count();
        assert!(of(&|k| matches!(k, EventKind::Helped(_))) >= 3);
        let picked = of(&|k| matches!(k, EventKind::Harvested(_)));
        assert!((1..=3).contains(&picked), "{picked}");
    }

    #[test]
    fn two_weeks_of_growth_is_neither_fast_nor_slow() {
        for seed in [5, 6] {
            let mut w = World::new(
                Clock {
                    day: 110,
                    hour: 5.5,
                },
                seed,
            );
            let events = days(&mut w, 20);
            let (mut built, mut picked) = (vec![], vec![]);
            let mut helped = HashSet::new();
            for e in &events {
                match e.kind {
                    EventKind::Built(work) if built.iter().all(|(_, b)| *b != work) => {
                        built.push((e.day - 110, work));
                    }
                    EventKind::Harvested(crop) => picked.push((e.day - 110, crop)),
                    EventKind::Helped(_) => drop(helped.insert(e.who)),
                    _ => {}
                }
            }
            println!("{built:?}\n{} {picked:?}", picked.len());
            assert_eq!(built.len(), 5, "{built:?}");
            assert!((0..=3).contains(&built[0].0), "{built:?}");
            let gaps: Vec<_> = built.windows(2).map(|w| w[1].0 - w[0].0).collect();
            assert!(gaps.iter().all(|g| (1..=6).contains(g)), "{built:?}");
            assert_eq!(helped.len(), 4, "{helped:?}");
            assert!((8..=20).contains(&picked.len()), "{picked:?}");
        }
    }

    #[test]
    fn rain_waters_the_field() {
        let mut w = World::new(at(9.), 4);
        w.fixed = Some(Weather::Sunny);
        w.step(0.1, at(9.));
        let dry = w.island.clone();
        w.fixed = Some(Weather::Rain);
        w.step(0.1, at(9.));
        assert_ne!(w.island, dry);
    }

    #[test]
    fn fishing_has_a_bite_then_joy_or_regret() {
        let mut w = World::new(at(8.), 4);
        w.fixed = Some(Weather::Sunny);
        let mut before = w.villagers.each_ref().map(|v| v.catch);
        let (mut landed, mut escaped, mut again) = (0, 0, 0);
        live(&mut w, 8., 10., |w, events| {
            for e in events {
                let EventKind::Fished(caught) = e.kind else {
                    continue;
                };
                let v = w.get(e.who);
                assert_eq!(before[e.who as usize], Some(Catch::Bite));
                assert_eq!(v.action, Action::Fish);
                assert!(v.left > 5., "{}", v.left);
                if caught {
                    assert!(matches!(v.catch, Some(Catch::Landed(_))));
                    landed += 1;
                } else {
                    assert_eq!(v.catch, Some(Catch::Escaped));
                    escaped += 1;
                }
            }
            for v in &w.villagers {
                let netting = v.action == Action::Play(Play::Bugs);
                assert_eq!(
                    v.bug.is_some() && v.catch.is_some(),
                    netting && v.catch.is_some()
                );
                assert!(
                    v.catch.is_none() || v.action == Action::Fish || netting,
                    "{:?}",
                    v.action
                );
                let done = matches!(
                    before[v.who as usize],
                    Some(Catch::Landed(_) | Catch::Escaped)
                );
                if done && v.catch.is_none() && v.action == Action::Fish {
                    again += 1;
                }
                before[v.who as usize] = v.catch;
            }
        });
        assert!(
            landed > 3 && escaped > 1 && again > 1,
            "{landed} {escaped} {again}"
        );
    }

    #[test]
    fn same_seed_same_day() {
        let day = |seed| {
            let mut w = World::new(at(9.), seed);
            let mut all = vec![];
            live(&mut w, 9., 2., |_, e| all.extend_from_slice(e));
            all
        };
        assert!(day(3).len() > 5);
        assert_eq!(day(3), day(3));
        assert_ne!(day(3), day(4));
    }

    #[test]
    fn villagers_never_jump() {
        let mut w = World::new(at(12.), 5);
        let mut before = w.villagers.each_ref().map(|v| v.pos);
        for i in 0..60_000 {
            // 途中で時計が 9 時間進み、また戻る
            let hour = if (20_000..40_000).contains(&i) {
                21.
            } else {
                12.
            };
            w.step(if i % 1000 == 0 { 30. } else { 0.1 }, at(hour));
            for (v, old) in w.villagers.iter().zip(&mut before) {
                let moved = (v.pos.0 - old.0).hypot(v.pos.1 - old.1);
                assert!(moved <= WALK * STEP + 0.01, "{:?} {moved}", v.who);
                *old = v.pos;
            }
        }
    }

    #[test]
    fn chat_ends_before_sleep() {
        let mut checked = 0;
        for seed in 0..40 {
            let mut w = World::new(at(15.), seed);
            w.fixed = Some(Weather::Sunny);
            // 誰かが話し始めるまで待ち、そこで夜にする
            let mut pair = None;
            for _ in 0..36_000 {
                w.step(0.1, at(15.));
                pair = w.villagers.iter().find_map(|v| match v.action {
                    Action::Chat(other) => Some((v.who, other)),
                    _ => None,
                });
                if pair.is_some() {
                    break;
                }
            }
            let Some((a, b)) = pair else { continue };
            checked += 1;
            assert_eq!(w.get(b).action, Action::Chat(a));
            w.step(0.1, at(22.5));
            assert_eq!(w.get(a).action, Action::Chat(b));
            for _ in 0..1200 {
                w.step(0.1, at(22.5));
            }
            // 相手が考えている間は、待っている
            for who in [a, b] {
                assert!(!matches!(w.get(who).action, Action::Chat(_)), "{who:?}");
                assert_eq!(w.get(who).plan, Action::Sleep);
            }
        }
        assert!(checked > 20, "{checked}");
    }

    #[test]
    fn a_friend_waits_while_the_other_thinks() {
        let mut w = World::new(at(15.), 1);
        w.fixed = Some(Weather::Sunny);
        let (a, b) = loop {
            w.step(0.1, at(15.));
            if let Some(v) = w
                .villagers
                .iter()
                .find(|v| matches!(v.action, Action::Chat(_)))
                && let Action::Chat(other) = v.action
            {
                break (v.who, other);
            }
        };
        w.think(a);
        for _ in 0..400 {
            w.step(0.1, at(15.));
        }
        assert_eq!(w.get(b).action, Action::Chat(a));
    }

    #[test]
    fn follows_the_real_weather_while_it_is_known() {
        let mut w = World::new(at(12.), 3);
        w.villagers.iter_mut().for_each(|v| v.action = Action::Idle);
        let own = w.weather;
        w.real = Some(Weather::Snow);
        let events = w.step(0.1, at(12.));
        assert_eq!(w.weather, Weather::Snow);
        assert!(events.iter().any(|e| e.kind == EventKind::SnowStarted));
        w.real = None;
        w.step(0.1, at(12.));
        assert_eq!(w.weather, own);
        w.real = Some(Weather::Snow);
        w.fixed = Some(Weather::Sunny);
        w.step(0.1, at(12.));
        assert_eq!(w.weather, Weather::Sunny);
    }

    #[test]
    fn rain_and_snow_send_nappers_indoors() {
        for weather in [Weather::Rain, Weather::Snow] {
            naps_indoors(weather);
        }
    }

    fn naps_indoors(weather: Weather) {
        let mut w = World::new(at(9.), 6);
        w.fixed = Some(weather);
        let mut naps = 0;
        live(&mut w, 9., 10., |w, _| {
            for v in &w.villagers {
                assert_ne!(v.action, Action::Sunbathe);
                if v.action == Action::Nap {
                    naps += 1;
                    assert!(v.indoors());
                }
            }
        });
        assert!(naps > 0);
    }

    #[test]
    fn snow_piles_up_and_melts() {
        let mut w = World::new(at(9.), 6);
        w.fixed = Some(Weather::Snow);
        live(&mut w, 9., 0.5, |_, _| {});
        assert!(w.snow > 0.2 && w.snow < 0.9, "{}", w.snow);
        live(&mut w, 9.5, 1.5, |_, _| {});
        assert_eq!(w.snow, 1.);
        w.fixed = Some(Weather::Cloudy);
        live(&mut w, 11., 1., |_, _| {});
        assert!(w.snow > 0.3 && w.snow < 1., "{}", w.snow);
        live(&mut w, 12., 6., |_, _| {});
        assert_eq!(w.snow, 0.);
    }

    #[test]
    fn everyone_enjoys_a_festival_once_a_day() {
        let count = |day: i32| {
            let mut w = World::new(Clock { day, hour: 9. }, 6);
            let mut seen = vec![];
            for i in 0..36_000 * 3 {
                let hour = 9. + i as f32 / 36_000.;
                let events = w.step(0.1, Clock { day, hour });
                let fun = events
                    .iter()
                    .filter(|e| matches!(e.kind, EventKind::Enjoyed(_)));
                seen.extend(fun.map(|e| (e.who, e.kind)));
            }
            seen
        };
        // 1970 年 1 月 2 日はお正月、4 月 21 日は何もない日
        let seen = count(1);
        for who in Who::ALL {
            let mine: Vec<_> = seen.iter().filter(|s| s.0 == who).collect();
            assert_eq!(mine, [&(who, EventKind::Enjoyed(Festival::NewYear))]);
        }
        assert_eq!(count(110), []);
    }

    #[test]
    fn needs_stay_in_range() {
        let mut w = World::new(at(0.), 7);
        live(&mut w, 0., 48., |w, _| {
            for v in &w.villagers {
                let n = v.needs;
                for x in [n.sleepy, n.hungry, n.lonely, n.bored] {
                    assert!((0. ..=1.).contains(&x), "{n:?}");
                }
            }
        });
    }

    #[test]
    fn thinking_stops_the_feet_but_not_forever() {
        let mut w = World::new(at(12.), 8);
        while w.get(Who::Sora).action != Action::Walk {
            w.step(0.1, at(12.));
        }
        w.think(Who::Sora);
        let pos = w.get(Who::Sora).pos;
        for _ in 0..100 {
            w.step(0.1, at(12.));
        }
        assert_eq!(w.get(Who::Sora).pos, pos);
        // 考えるのは 45 秒まで。着いて戻ってくる前に見る
        for _ in 0..400 {
            w.step(0.1, at(12.));
        }
        assert_ne!(w.get(Who::Sora).pos, pos);
        w.say(Who::Sora, "いい天気だね。".into());
        assert!(w.get(Who::Sora).bubble.is_some() && w.get(Who::Sora).thinking == 0.);
        for _ in 0..80 {
            w.step(0.1, at(12.));
        }
        assert!(w.get(Who::Sora).bubble.is_none());
    }

    #[test]
    fn weather_changes_over_days() {
        let mut seen = HashSet::new();
        let mut w = World::new(at(0.), 9);
        for block in 0..80 {
            let hour = (block % 8) as f32 * 3.;
            w.step(
                0.1,
                Clock {
                    day: block / 8,
                    hour,
                },
            );
            seen.insert(w.weather);
        }
        assert_eq!(seen.len(), 3);
    }
}
