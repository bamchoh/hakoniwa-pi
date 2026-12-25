//! 音楽と効果音。録音は使わず、すべて計算で作る。
use std::{collections::VecDeque, f32::consts::TAU};

use crate::{
    season::{Festival, Season},
    tunes::{Bars, Tune},
    villager::Who,
    visit::Visit,
    world::{Rng, Weather},
};

/// 1 秒の標本の数。
pub const RATE: u32 = 32_000;
const STEP: f32 = 1. / RATE as f32;

/// 鳴らすきっかけ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    /// 魚か虫がいた。
    Found,
    Caught,
    Lost,
    Harvest,
    Built,
    Talk(Who),
    Hammer,
    Visit(Visit),
    Click,
    /// ニュースの始まり。
    News,
}

/// 読み上げの声を大きくする倍率。
const SPEECH: f32 = 2.6;

/// 音楽と、まわりの音を決めるもの。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    pub hour: f32,
    pub weather: Weather,
    pub season: Season,
    pub festival: Option<Festival>,
    /// 今来ているお客さん。
    pub guest: Option<Visit>,
    pub muted: bool,
}

impl Default for Mood {
    fn default() -> Self {
        Self {
            hour: 12.,
            weather: Weather::Sunny,
            season: Season::Spring,
            festival: None,
            guest: None,
            muted: false,
        }
    }
}

impl Mood {
    /// 夜ふけと早朝。音楽は休み、まわりの音も小さくする。
    fn hushed(&self) -> bool {
        !(6. ..22.).contains(&self.hour)
    }

    /// 今かける曲。順にくり返す。
    fn tunes(&self) -> Vec<Tune> {
        if self.hushed() {
            return vec![];
        }
        // お客さんは短い間しかいないので、その曲だけにする
        if let Some(visit) = self.guest {
            return vec![match visit {
                Visit::Birds => Tune::Birds,
                Visit::Whale => Tune::Whale,
                Visit::Dolphins => Tune::Dolphins,
            }];
        }
        let own = match self.hour {
            h if h < 10. => Tune::Morning,
            h if h < 16. => Tune::Day,
            h if h < 19. => Tune::Evening,
            _ => Tune::Night,
        };
        let mut list = vec![own];
        if let Some(festival) = self.festival {
            list.insert(0, song(festival));
        }
        if self.weather == Weather::Rain {
            list.insert(0, Tune::Rain);
        }
        list
    }
}

fn song(festival: Festival) -> Tune {
    match festival {
        Festival::NewYear => Tune::NewYear,
        Festival::Setsubun => Tune::Setsubun,
        Festival::Valentine => Tune::Valentine,
        Festival::Dolls => Tune::Dolls,
        Festival::Blossoms => Tune::Blossoms,
        Festival::Carps => Tune::Carps,
        Festival::Stars => Tune::Stars,
        Festival::Fireworks => Tune::Fireworks,
        Festival::Moon => Tune::Moon,
        Festival::Halloween => Tune::Halloween,
        Festival::Christmas => Tune::Christmas,
    }
}

/// メロディーの音色、小さくなる速さ、大きさ。
fn lead(tune: Tune) -> (Timbre, f32, f32) {
    use Timbre::{Bell, Flute, Koto, Pad, Wood};
    match tune {
        Tune::Rain => (Wood, 0.3, 0.13),
        Tune::Day | Tune::Setsubun | Tune::Carps | Tune::Halloween => (Wood, 0.38, 0.13),
        Tune::Night | Tune::Evening | Tune::Stars => (Bell, 1.1, 0.085),
        Tune::NewYear | Tune::Dolls | Tune::Blossoms | Tune::Moon => (Koto, 0.7, 0.11),
        Tune::Fireworks | Tune::Birds => (Flute, 0.4, 0.1),
        Tune::Whale => (Pad, 1.3, 0.12),
        Tune::Morning | Tune::Christmas | Tune::Valentine | Tune::Dolphins => (Bell, 0.7, 0.095),
    }
}

/// 太鼓を打つ所と強さ。`x` は強く、`o` は弱く。
fn drum(tune: Tune, i: usize) -> f32 {
    let beats = match tune {
        Tune::Fireworks => "x..ox.o.",
        Tune::Setsubun => "x...x.o.",
        Tune::Carps => "x...o...",
        Tune::Halloween => "o..o..o.",
        _ => return 0.,
    };
    match beats.as_bytes()[i] {
        b'x' => 0.26,
        b'o' => 0.14,
        _ => 0.,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Timbre {
    /// オルゴール。
    Bell,
    /// 木の鍵盤。
    Wood,
    /// やわらかくのびる音。
    Pad,
    /// 箏のような、はじく音。
    Koto,
    /// 笛。
    Flute,
    /// 風や水。
    Air,
    /// 鈴。
    Sleigh,
}

/// 1 つの音。
#[derive(Clone, Copy, Debug)]
struct Note {
    timbre: Timbre,
    /// 鳴るまでの秒数。
    wait: f32,
    /// 高さ (Hz)。`glide` 秒かけて `to` に変わる。
    from: f32,
    to: f32,
    glide: f32,
    attack: f32,
    /// 小さくなる速さ (秒)。
    decay: f32,
    gain: f32,
    /// -1 が左、1 が右。
    pan: f32,
}

fn tone(timbre: Timbre, wait: f32, hz: f32, decay: f32, gain: f32) -> Note {
    Note {
        timbre,
        wait,
        from: hz,
        to: hz,
        glide: 0.,
        attack: 0.003,
        decay,
        gain,
        pan: 0.,
    }
}

fn hz(number: i32) -> f32 {
    440. * 2f32.powf((number - 69) as f32 / 12.)
}

struct Voice {
    note: Note,
    age: f32,
    phase: f32,
    pitch: f32,
    bend: f32,
    level: f32,
    fade: f32,
    soft: f32,
}

impl Voice {
    fn new(note: Note) -> Self {
        let bend = if note.glide > 0. {
            (note.to / note.from).powf(STEP / note.glide)
        } else {
            1.
        };
        Self {
            age: -note.wait,
            phase: 0.,
            pitch: note.from,
            bend,
            level: 1.,
            fade: (-STEP / note.decay).exp(),
            soft: 0.,
            note,
        }
    }

    fn done(&self) -> bool {
        self.level < 0.001
    }

    fn next(&mut self, noise: f32) -> f32 {
        self.age += STEP;
        if self.age < 0. {
            return 0.;
        }
        let note = &self.note;
        let rise = (self.age / note.attack).min(1.);
        if rise >= 1. {
            self.level *= self.fade;
        }
        if self.age < note.glide {
            self.pitch *= self.bend;
        }
        self.phase = (self.phase + self.pitch * STEP).fract();
        let wave = |times: f32| (self.phase * times * TAU).sin();
        let e = self.level;
        let sound = match note.timbre {
            Timbre::Bell => wave(1.) + 0.35 * e * wave(4.) + 0.12 * e * e * wave(9.),
            Timbre::Wood => wave(1.) + 0.3 * e * e * wave(3.),
            Timbre::Pad => 0.8 * wave(1.) + 0.2 * wave(2.),
            Timbre::Koto => wave(1.) + 0.5 * e * wave(2.) + 0.35 * e * e * wave(3.),
            Timbre::Flute => {
                // 息のゆれ
                let sway = 1. + 0.12 * (self.age * 5.5 * TAU).sin();
                (0.85 * wave(1.) + 0.15 * wave(2.) + 0.03 * noise) * sway
            }
            Timbre::Air => {
                // 高さを、ざらつきの細かさに使う
                let open = (self.pitch * TAU * STEP).min(1.);
                self.soft += (noise - self.soft) * open;
                self.soft * 1.6
            }
            Timbre::Sleigh => (noise * 0.4 + wave(1.) * 0.3 + wave(1.37) * 0.3) * 0.7,
        };
        sound * rise * e * note.gain
    }
}

/// 音楽の、今のところ。
#[derive(Default)]
struct Player {
    playing: Option<(Tune, Bars)>,
    /// 今の曲の、何番目の 8 分音符か。
    step: usize,
    /// 次に進むまでの秒数。
    wait: f32,
    /// 何曲かけたか。
    count: usize,
}

/// 音を混ぜて、標本を作る。
pub struct Mixer {
    mood: Mood,
    voices: Vec<Voice>,
    player: Player,
    rng: Rng,
    /// ざらざらした音のもと。
    grit: u32,
    time: f64,
    /// 今の音量。消したときに、ぷつっと言わせない。
    volume: f32,
    sea: [f32; 2],
    rain: [f32; 2],
    /// 雨の強さと、まわりの音の大きさ。ゆっくり変わる。
    wet: f32,
    around: f32,
    /// 次に鳥か虫が鳴くまでの秒数。
    chirp: f32,
    echo: [Vec<f32>; 2],
    at: usize,
    /// 読み上げの声。始まりの音が鳴る間 (`lead` 秒) は待つ。
    speech: VecDeque<f32>,
    talking: bool,
    lead: f32,
    /// ほかの音の大きさ。読み上げの間は小さくする。
    duck: f32,
}

impl Mixer {
    pub fn new(seed: u64) -> Self {
        let echo = |seconds: f32| vec![0.; (seconds * RATE as f32) as usize];
        Self {
            mood: Mood::default(),
            voices: vec![],
            player: Player {
                wait: 1.5,
                ..Player::default()
            },
            rng: Rng::new(seed),
            grit: 0x1234_5678,
            time: 0.,
            volume: 0.,
            sea: [0.; 2],
            rain: [0.; 2],
            wet: 0.,
            around: 0.,
            chirp: 3.,
            echo: [echo(0.27), echo(0.36)],
            at: 0,
            speech: VecDeque::new(),
            talking: false,
            lead: 0.,
            duck: 1.,
        }
    }

    /// 読み上げの声を足す。`active` は、まだ続くか。
    pub fn talk(&mut self, active: bool, pcm: &[i16]) {
        if !pcm.is_empty() && !self.talking {
            self.talking = true;
            self.lead = 1.6;
            self.play(Cue::News);
        }
        self.speech
            .extend(pcm.iter().map(|v| f32::from(*v) / 32768. * SPEECH));
        if !active && self.speech.is_empty() {
            self.talking = false;
        }
    }

    /// 声の残りが `frames` 個より少ないか。
    pub fn hungry(&self, frames: usize) -> bool {
        self.speech.len() < frames
    }

    /// 読み上げを途中で止める。
    pub fn quiet(&mut self) {
        self.speech.clear();
        self.talking = false;
    }

    pub fn set(&mut self, mood: Mood) {
        self.mood = mood;
    }

    pub fn play(&mut self, cue: Cue) {
        let mut notes = self.notes(cue);
        if self.mood.hushed() {
            notes.iter_mut().for_each(|n| n.gain *= 0.4);
        }
        self.start(notes);
    }

    fn start(&mut self, notes: Vec<Note>) {
        // 鳴らしすぎない
        let room = 64usize.saturating_sub(self.voices.len());
        self.voices
            .extend(notes.into_iter().take(room).map(Voice::new));
    }

    fn notes(&mut self, cue: Cue) -> Vec<Note> {
        use Timbre::{Air, Bell, Pad, Wood};
        let rise = |list: &[(f32, i32)], decay: f32, gain: f32| -> Vec<Note> {
            let bell = |&(wait, n): &(f32, i32)| tone(Bell, wait, hz(n), decay, gain);
            list.iter().map(bell).collect()
        };
        match cue {
            Cue::News => rise(&[(0., 79), (0.22, 76), (0.44, 84)], 0.6, 0.2),
            Cue::Found => vec![
                Note {
                    to: 900.,
                    glide: 0.07,
                    ..tone(Wood, 0., 420., 0.07, 0.3)
                },
                Note {
                    to: 1300.,
                    glide: 0.07,
                    ..tone(Wood, 0.13, 620., 0.09, 0.3)
                },
            ],
            Cue::Caught => rise(&[(0., 72), (0.1, 76), (0.2, 79), (0.32, 84)], 0.35, 0.2),
            Cue::Lost => [(0., 330., 262.), (0.26, 247., 165.)]
                .map(|(wait, from, to)| Note {
                    to,
                    glide: 0.22,
                    ..tone(Wood, wait, from, 0.2, 0.26)
                })
                .to_vec(),
            Cue::Harvest => {
                let mut list = rise(&[(0.14, 79), (0.24, 84)], 0.3, 0.17);
                list.push(Note {
                    to: 700.,
                    glide: 0.06,
                    ..tone(Wood, 0., 200., 0.08, 0.36)
                });
                list
            }
            Cue::Built => {
                let tune = [
                    (0., 67),
                    (0.14, 72),
                    (0.28, 76),
                    (0.42, 79),
                    (0.7, 76),
                    (0.84, 79),
                    (0.98, 84),
                ];
                let mut list = rise(&tune, 0.5, 0.2);
                list.extend([60, 64, 67].map(|n| tone(Pad, 0.98, hz(n), 0.8, 0.09)));
                list
            }
            Cue::Talk(who) => {
                let base = [262., 523., 392., 330.][who as usize];
                let count = 3 + (self.rng.next() * 3.) as usize;
                (0..count)
                    .map(|i| {
                        let from = base * (0.9 + 0.35 * self.rng.next());
                        Note {
                            to: from * 1.12,
                            glide: 0.05,
                            ..tone(Wood, i as f32 * 0.095, from, 0.045, 0.16)
                        }
                    })
                    .collect()
            }
            Cue::Hammer => vec![
                tone(Wood, 0., 880., 0.035, 0.13),
                tone(Air, 0., 1800., 0.02, 0.2),
            ],
            Cue::Visit(Visit::Whale) => {
                // 低い声と、しおふき
                let call = |wait, from, to, gain| Note {
                    to,
                    glide: 1.6,
                    attack: 0.5,
                    ..tone(Pad, wait, from, 0.9, gain)
                };
                let blow = |wait| Note {
                    attack: 0.25,
                    ..tone(Air, wait, 2600., 0.7, 0.3)
                };
                vec![
                    call(1., 165., 247., 0.2),
                    blow(4.),
                    call(8., 247., 147., 0.2),
                    blow(12.),
                    call(17., 196., 294., 0.16),
                ]
            }
            Cue::Visit(Visit::Birds) => {
                let swallow = !matches!(self.mood.season, Season::Autumn | Season::Winter);
                (0..12)
                    .map(|i| {
                        let wait = 2. + i as f32 * 1.6 + self.rng.next();
                        let (from, to, decay, gain) = if swallow {
                            (3100., 3900., 0.05, 0.06)
                        } else {
                            (520. + 90. * self.rng.next(), 440., 0.13, 0.09)
                        };
                        Note {
                            to,
                            glide: decay * 1.5,
                            attack: 0.02,
                            pan: -0.7 + i as f32 * 0.12,
                            ..tone(Wood, wait, from, decay, gain)
                        }
                    })
                    .collect()
            }
            Cue::Visit(Visit::Dolphins) => (0..5)
                .flat_map(|i| {
                    let wait = 1.5 + i as f32 * 3.;
                    [
                        Note {
                            to: 2500.,
                            glide: 0.16,
                            attack: 0.02,
                            ..tone(Wood, wait, 1500., 0.12, 0.07)
                        },
                        Note {
                            attack: 0.03,
                            ..tone(Air, wait + 1.1, 1500., 0.25, 0.22)
                        },
                    ]
                })
                .collect(),
            Cue::Click => rise(&[(0., 84)], 0.08, 0.14),
        }
    }

    /// 音楽を 8 分音符 1 つ分進める。
    fn step(&mut self) {
        use Timbre::{Air, Flute, Pad, Sleigh, Wood};
        let wanted = self.mood.tunes();
        let p = &mut self.player;
        // 曲が合わなくなったら、小節の切れ目で終わる
        if p.step.is_multiple_of(8)
            && let Some((tune, bars)) = &p.playing
        {
            let over = p.step >= bars.len() * 8 * if bars.len() > 8 { 1 } else { 2 };
            if over || !wanted.contains(tune) {
                p.playing = None;
                // お客さんが帰る前に、曲を始める
                let rest = if over { 14. } else { 3. };
                p.wait = if self.mood.guest.is_some() { 0.5 } else { rest };
                return;
            }
        }
        let Some((tune, bars)) = &p.playing else {
            p.step = 0;
            p.wait = 1.;
            if !wanted.is_empty() {
                let tune = wanted[p.count % wanted.len()];
                p.count += 1;
                p.wait = 0.;
                p.playing = Some((tune, tune.score().bars()));
            }
            return;
        };
        let tune = *tune;
        let (chord, bar) = &bars[p.step / 8 % bars.len()];
        let i = p.step % 8;
        let mut notes = vec![];
        if let Some(n) = bar[i] {
            let (timbre, decay, gain) = lead(tune);
            let attack = match timbre {
                Pad => 0.12,
                Flute => 0.04,
                _ => 0.003,
            };
            notes.push(Note {
                attack,
                pan: 0.15,
                ..tone(timbre, 0., hz(n), decay, gain)
            });
        }
        if i == 0 {
            notes.push(tone(Pad, 0., hz(chord[0]), 0.7, 0.1));
            let calm = matches!(
                tune,
                Tune::Night | Tune::Evening | Tune::Rain | Tune::Stars | Tune::Whale | Tune::Birds
            );
            if calm {
                notes.extend(chord.iter().map(|n| Note {
                    attack: 0.5,
                    ..tone(Pad, 0., hz(n + 12), 1.3, 0.028)
                }));
            }
        }
        // 和音をばらして、しずかに添える
        let order = [None, None, Some(1), None, Some(2), None, Some(1), None];
        if let Some(k) = order[i] {
            notes.push(Note {
                pan: -0.35,
                ..tone(Wood, 0., hz(chord[k] + 12), 0.3, 0.055)
            });
        }
        if tune == Tune::Christmas && i.is_multiple_of(2) {
            let gain = if i.is_multiple_of(4) { 0.06 } else { 0.035 };
            notes.push(tone(Sleigh, 0., 5200., 0.05, gain));
        }
        let hit = drum(tune, i);
        if hit > 0. {
            notes.push(Note {
                to: 68.,
                glide: 0.1,
                ..tone(Wood, 0., 135., 0.17, hit)
            });
            notes.push(tone(Air, 0., 1200., 0.015, hit * 0.5));
        }
        p.step += 1;
        p.wait = 30. / tune.score().tempo;
        self.start(notes);
    }

    /// 昼は小鳥、夏と秋の夜は虫が鳴く。
    fn chirps(&mut self) {
        let Mood {
            hour,
            season,
            weather,
            ..
        } = self.mood;
        self.chirp = 4. + self.rng.next() * 9.;
        if weather.wet() {
            return;
        }
        let (pan, mut notes) = (self.rng.next() * 1.6 - 0.8, vec![]);
        if (5. ..17.).contains(&hour) {
            if season == Season::Winter {
                self.chirp *= 2.5;
            }
            let base = 2300. + self.rng.next() * 900.;
            for i in 0..2 + (self.rng.next() * 3.) as usize {
                notes.push(Note {
                    to: base * 1.25,
                    glide: 0.05,
                    attack: 0.01,
                    pan,
                    ..tone(Timbre::Wood, i as f32 * 0.14, base, 0.04, 0.022)
                });
            }
        } else if matches!(season, Season::Summer | Season::Autumn) {
            self.chirp *= 0.3;
            for i in 0..9 {
                notes.push(Note {
                    attack: 0.012,
                    pan,
                    ..tone(Timbre::Wood, i as f32 * 0.055, 4100., 0.018, 0.012)
                });
            }
        }
        self.start(notes);
    }

    fn noise(&mut self) -> f32 {
        self.grit ^= self.grit << 13;
        self.grit ^= self.grit >> 17;
        self.grit ^= self.grit << 5;
        self.grit as i32 as f32 / i32::MAX as f32
    }

    /// 左右 1 つずつの標本を、`frames` 組足す。
    pub fn render(&mut self, frames: usize, out: &mut Vec<i16>) {
        for _ in 0..frames {
            if self.mood.muted && self.volume < 0.001 && !self.talking {
                // 消している間は、何も計算しない
                self.volume = 0.;
                self.voices.clear();
                self.echo.iter_mut().for_each(|e| e.fill(0.));
                out.resize(out.len() + frames * 2, 0);
                return;
            }
            let goal = if self.mood.muted { 0. } else { 1. };
            self.volume += (goal - self.volume) * STEP / 0.05;
            let [left, right] = self.sample();
            let duck = if self.talking && self.lead <= 0. {
                0.22
            } else {
                1.
            };
            self.duck += (duck - self.duck) * STEP / 0.3;
            let voice = if self.lead > 0. {
                self.lead -= STEP;
                0.
            } else {
                self.speech.pop_front().unwrap_or(0.)
            };
            for (side, dry) in [left, right].into_iter().enumerate() {
                let value = (dry * self.volume * self.duck + voice).tanh();
                debug_assert!(value.is_finite(), "{side}");
                out.push((value * 30_000.) as i16);
            }
        }
    }

    fn sample(&mut self) -> [f32; 2] {
        self.time += f64::from(STEP);
        self.player.wait -= STEP;
        if self.player.wait <= 0. {
            self.step();
        }
        self.chirp -= STEP;
        if self.chirp <= 0. {
            self.chirps();
        }
        let mut dry = [0.; 2];
        for i in 0..self.voices.len() {
            let noise = self.noise();
            let v = &mut self.voices[i];
            let s = v.next(noise);
            dry[0] += s * (1. - v.note.pan.max(0.));
            dry[1] += s * (1. + v.note.pan.min(0.));
        }
        self.voices.retain(|v| !v.done());

        // 波はゆっくり寄せて返す。雨は、さあっと降り続く
        let slow = |now: &mut f32, goal: f32| *now += (goal - *now) * STEP / 2.;
        let wet = self.mood.weather == Weather::Rain;
        slow(&mut self.wet, if wet { 1. } else { 0. });
        slow(&mut self.around, if self.mood.hushed() { 0.45 } else { 1. });
        let mut out = [0.; 2];
        for side in 0..2 {
            let (sea, rain) = (self.noise(), self.noise());
            self.sea[side] += (sea - self.sea[side]) * 0.07;
            self.rain[side] += (rain - self.rain[side]) * 0.35;
            let turn = self.time / (9. + 2. * side as f64) + 0.3 * side as f64;
            let swell = (turn.fract() as f32 * TAU).sin() * 0.5 + 0.5;
            let water = self.sea[side] * (0.02 + 0.09 * swell * swell);
            let drops = (rain - self.rain[side]) * 0.028 * self.wet;
            let line = &mut self.echo[side];
            let at = self.at % line.len();
            let wet = line[at];
            line[at] = dry[side] + wet * 0.3;
            out[side] = dry[side] + wet * 0.2 + (water + drops) * self.around;
        }
        self.at = self.at.wrapping_add(1);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn cues() -> Vec<Cue> {
        let mut list = vec![
            Cue::Found,
            Cue::Caught,
            Cue::Lost,
            Cue::Harvest,
            Cue::Built,
            Cue::Hammer,
            Cue::Click,
            Cue::News,
        ];
        list.extend(Who::ALL.map(Cue::Talk));
        list.extend(Visit::ALL.map(Cue::Visit));
        list
    }

    fn at(hour: f32) -> Mood {
        Mood {
            hour,
            ..Mood::default()
        }
    }

    fn run(m: &mut Mixer, seconds: f32) -> Vec<i16> {
        let mut out = vec![];
        m.render((seconds * RATE as f32) as usize, &mut out);
        out
    }

    fn loud(data: &[i16]) -> f64 {
        let sum: f64 = data.iter().map(|v| f64::from(*v).powi(2)).sum();
        (sum / data.len() as f64).sqrt()
    }

    #[test]
    fn music_plays_by_day_and_rests_late_at_night() {
        let level = |hour| {
            let mut m = Mixer::new(1);
            m.set(at(hour));
            run(&mut m, 3.);
            loud(&run(&mut m, 12.))
        };
        assert!(
            level(12.) > level(23.) * 3.,
            "{} {}",
            level(12.),
            level(23.)
        );
        assert!(level(20.) > level(3.) * 2., "{} {}", level(20.), level(3.));
        assert!(level(23.) > 5., "波の音は残る {}", level(23.));
    }

    #[test]
    fn the_tune_follows_the_day() {
        let first = |mood: Mood| mood.tunes().first().copied();
        assert_eq!(first(at(7.)), Some(Tune::Morning));
        assert_eq!(first(at(12.)), Some(Tune::Day));
        assert_eq!(first(at(17.)), Some(Tune::Evening));
        assert_eq!(first(at(20.)), Some(Tune::Night));
        for hour in [22., 23.9, 0., 5.9] {
            assert_eq!(first(at(hour)), None, "{hour}");
        }
        let mut mood = at(12.);
        mood.festival = Some(Festival::Christmas);
        assert_eq!(mood.tunes(), [Tune::Christmas, Tune::Day]);
        mood.weather = Weather::Rain;
        assert_eq!(mood.tunes(), [Tune::Rain, Tune::Christmas, Tune::Day]);
    }

    #[test]
    fn every_festival_and_guest_has_its_own_tune() {
        let mut seen = HashSet::new();
        for festival in Festival::ALL {
            let mood = Mood {
                festival: Some(festival),
                ..at(12.)
            };
            assert_eq!(mood.tunes()[1..], [Tune::Day]);
            assert!(seen.insert(mood.tunes()[0]), "{festival:?}");
        }
        for visit in Visit::ALL {
            let mood = Mood {
                festival: Some(Festival::Christmas),
                guest: Some(visit),
                ..at(12.)
            };
            assert_eq!(mood.tunes().len(), 1);
            assert!(seen.insert(mood.tunes()[0]), "{visit:?}");
            // 夜ふけは、お客さんが来ても静かに
            assert_eq!(Mood { hour: 23., ..mood }.tunes(), []);
        }
    }

    #[test]
    fn a_guest_is_greeted_with_music_before_it_leaves() {
        for visit in Visit::ALL {
            let mut m = Mixer::new(1);
            m.set(at(20.));
            run(&mut m, 6.);
            let mood = Mood {
                guest: Some(visit),
                ..at(20.)
            };
            m.set(mood);
            run(&mut m, 6.);
            let now = m.player.playing.as_ref().map(|p| p.0);
            assert_eq!(now, Some(mood.tunes()[0]), "{visit:?}");
            m.set(at(20.));
            run(&mut m, 9.);
            let now = m.player.playing.as_ref().map(|p| p.0);
            assert_eq!(now, Some(Tune::Night), "{visit:?}");
        }
    }

    #[test]
    fn every_tune_is_about_as_loud_as_the_day() {
        let level = |mood: Mood| {
            let mut m = Mixer::new(1);
            m.set(mood);
            run(&mut m, 2.);
            let out = run(&mut m, 14.);
            assert!(out.iter().all(|v| v.abs() < 29_000));
            loud(&out)
        };
        let day = level(at(12.));
        let festivals = Festival::ALL.map(|f| (Some(f), None));
        let guests = Visit::ALL.map(|v| (None, Some(v)));
        for (festival, guest) in festivals.into_iter().chain(guests) {
            let mood = Mood {
                festival,
                guest,
                ..at(12.)
            };
            let ratio = level(mood) / day;
            println!("{:?} {ratio:.2}", mood.tunes()[0]);
            assert!((0.55..1.6).contains(&ratio), "{:?} {ratio}", mood.tunes());
        }
    }

    #[test]
    fn tunes_change_and_come_back_after_a_rest() {
        let mut m = Mixer::new(1);
        m.set(at(12.));
        let mut heard = vec![];
        for i in 0..150 {
            if i == 80 {
                m.set(at(17.));
            }
            run(&mut m, 1.);
            let now = m.player.playing.as_ref().map(|p| p.0);
            if heard.last() != Some(&now) {
                heard.push(now);
            }
        }
        let (day, evening) = (Some(Tune::Day), Some(Tune::Evening));
        assert_eq!(heard[..5], [None, day, None, day, None], "{heard:?}");
        assert!(heard.contains(&evening), "{heard:?}");
    }

    #[test]
    fn mute_is_silent_and_smooth() {
        let mut m = Mixer::new(1);
        m.set(at(12.));
        run(&mut m, 4.);
        m.set(Mood {
            muted: true,
            ..at(12.)
        });
        let fading = run(&mut m, 0.5);
        let jump = fading.chunks(2).zip(fading.chunks(2).skip(1));
        assert!(
            jump.map(|(a, b)| (i32::from(a[0]) - i32::from(b[0])).abs())
                .max()
                < Some(6000)
        );
        m.play(Cue::Built);
        assert!(run(&mut m, 2.).iter().all(|v| *v == 0));
        // 消している間のきっかけは、後から鳴らない
        assert!(m.voices.is_empty());
        m.set(at(12.));
        run(&mut m, 1.);
        assert!(loud(&run(&mut m, 5.)) > 100.);
    }

    #[test]
    fn the_voice_is_clear_over_the_music() {
        let word: Vec<i16> = (0..RATE * 4)
            .map(|i| ((i as f32 * 0.05).sin() * 6000.) as i16)
            .collect();
        let mut m = Mixer::new(1);
        m.set(at(12.));
        run(&mut m, 4.);
        let music = loud(&run(&mut m, 4.));
        m.talk(true, &word);
        run(&mut m, 2.6);
        let voice = run(&mut m, 2.);
        assert!(loud(&voice) > music * 1.5, "{} {music}", loud(&voice));
        assert!(voice.iter().all(|v| v.abs() < 29_000));
        run(&mut m, 2.);
        m.talk(false, &[]);
        run(&mut m, 2.);
        assert!(loud(&run(&mut m, 4.)) > music * 0.5);
        // 音を消していても、ボタンで頼まれた声は出す。止めたらすぐ静かになる
        m.set(Mood {
            muted: true,
            ..at(12.)
        });
        run(&mut m, 1.);
        m.talk(true, &word);
        run(&mut m, 2.);
        assert!(loud(&run(&mut m, 1.)) > 1000.);
        m.quiet();
        assert!(run(&mut m, 1.).iter().all(|v| *v == 0));
    }

    #[test]
    fn every_cue_is_heard_ends_and_never_clips() {
        let mut seen = HashSet::new();
        for cue in cues() {
            let mut m = Mixer::new(1);
            // 音楽のない時刻に聞く
            m.set(at(23.));
            run(&mut m, 1.);
            let quiet = loud(&run(&mut m, 1.));
            m.play(cue);
            let mut peak = 0f64;
            let mut all = vec![];
            for _ in 0..30 {
                let part = run(&mut m, 1.);
                peak = peak.max(loud(&part));
                all.extend(part);
            }
            assert!(peak > quiet * 1.5, "{cue:?} {peak} {quiet}");
            assert!(m.voices.len() < 12, "{cue:?} {}", m.voices.len());
            assert!(all.iter().all(|v| v.abs() < 29_000), "{cue:?}");
            assert!(seen.insert(all), "{cue:?}");
        }
    }

    #[test]
    fn a_busy_island_stays_within_range() {
        let mut m = Mixer::new(1);
        m.set(Mood {
            weather: Weather::Rain,
            ..at(12.)
        });
        run(&mut m, 3.);
        for _ in 0..4 {
            cues().into_iter().for_each(|cue| m.play(cue));
        }
        assert!(m.voices.len() <= 64);
        assert!(run(&mut m, 3.).iter().all(|v| v.abs() <= 30_000));
    }
}
