//! できごと、日記、仲の良さ。1 つの JSON ファイルに残す。
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};

use crate::{
    island::Island,
    villager::Who,
    visit::Visit,
    world::{Event, EventKind},
};

const EVENTS: usize = 50;
const PAGES: usize = 30;
const FILE: &str = "memory.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiaryPage {
    pub day: i32,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Life {
    events: Vec<Event>,
    diary: Vec<DiaryPage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Bond {
    value: u8,
    /// 最後に仲良くなった日。1 日に 1 回だけ増やす。
    day: i32,
}

/// お客さんを見た回数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sight {
    pub times: u32,
    /// 最後に見た日と、その日に見た回数。
    day: i32,
    pub today: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    lives: [Life; 4],
    bonds: [[Bond; 4]; 4],
    /// 島の育ち具合。前の版のファイルにはない。
    #[serde(default)]
    pub island: Option<Island>,
    /// 音を消しているか。
    #[serde(default)]
    pub muted: bool,
    /// 前の版のファイルにはない。
    #[serde(default)]
    sights: [[Sight; 3]; 4],
}

impl Default for Memory {
    fn default() -> Self {
        let bond = Bond {
            value: 30,
            day: i32::MIN,
        };
        Self {
            lives: Default::default(),
            bonds: [[bond; 4]; 4],
            island: None,
            muted: false,
            sights: Default::default(),
        }
    }
}

impl Sight {
    fn see(&mut self, day: i32) {
        self.today = if self.times > 0 && self.day == day {
            self.today + 1
        } else {
            1
        };
        (self.times, self.day) = (self.times + 1, day);
    }
}

/// 古い方を捨てて `limit` 個にする。
fn trim<T>(list: &mut Vec<T>, limit: usize) {
    list.drain(..list.len().saturating_sub(limit));
}

impl Memory {
    /// ファイルの中身。まだなければ `None`。
    pub fn read(dir: &Path) -> io::Result<Option<Vec<u8>>> {
        match fs::read(dir.join(FILE)) {
            Ok(data) => Ok(Some(data)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub fn load(dir: &Path) -> Self {
        let data = Self::read(dir).ok().flatten();
        data.map_or_else(Self::default, |data| Self::parse(dir, &data))
    }

    /// 壊れていれば、新しい島として始める。壊れたファイルは別名で残す。
    pub fn parse(dir: &Path, data: &[u8]) -> Self {
        let path = dir.join(FILE);
        let mut memory = serde_json::from_slice(data).unwrap_or_else(|error| {
            log::warn!("{} is broken: {error}", path.display());
            if let Err(error) = fs::rename(&path, dir.join("memory.json.broken")) {
                log::warn!("cannot keep the broken file: {error}");
            }
            Self::default()
        });
        memory.recall_sights();
        memory
    }

    /// 回数を数えていなかった版の記憶でも、見たことは覚えている。
    fn recall_sights(&mut self) {
        for (life, sights) in self.lives.iter().zip(&mut self.sights) {
            for e in &life.events {
                if let EventKind::Saw(visit) = e.kind
                    && sights[visit as usize].times == 0
                {
                    sights[visit as usize].see(e.day);
                }
            }
        }
    }

    pub fn sight(&self, who: Who, visit: Visit) -> Sight {
        self.sights[who as usize][visit as usize]
    }

    pub fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("memory is plain data")
    }

    /// 途中で電源が切れても、前の内容か新しい内容のどちらかが残る。
    /// 書いた中身を返す。
    pub fn save(&self, dir: &Path) -> io::Result<Vec<u8>> {
        let temporary = dir.join("memory.json.tmp");
        let mut file = fs::File::create(&temporary)?;
        let data = self.to_json();
        file.write_all(&data)?;
        file.sync_all()?;
        fs::rename(&temporary, dir.join(FILE))?;
        // 名前の付け替えも書き込ませる。対応しない保存先もあるので、失敗は気にしない
        let _ = fs::File::open(dir).and_then(|d| d.sync_all());
        Ok(data)
    }

    /// 後から始まった `newer` のできごとと日記を足す。
    pub fn absorb(&mut self, newer: &Memory) {
        // 後から見つかった記憶で、急に鳴り出さないように
        self.muted |= newer.muted;
        self.island = match (self.island.take(), newer.island.clone()) {
            (Some(old), Some(new)) => Some(old.or_better(new)),
            (old, new) => old.or(new),
        };
        for (who, life) in Who::ALL.into_iter().zip(&newer.lives) {
            life.events.iter().for_each(|e| self.record(e));
            for page in &life.diary {
                self.write_diary(who, page.clone());
            }
        }
    }

    /// 同じ日の同じできごとは 1 度だけ覚える。
    pub fn record(&mut self, e: &Event) {
        if let EventKind::Chatted(other) = e.kind {
            let (a, b) = (e.who as usize, other as usize);
            let bond = &mut self.bonds[a.min(b)][a.max(b)];
            if bond.day != e.day {
                bond.day = e.day;
                bond.value = (bond.value + 2).min(100);
            }
        }
        if let EventKind::Saw(visit) = e.kind {
            self.sights[e.who as usize][visit as usize].see(e.day);
        }
        let events = &mut self.lives[e.who as usize].events;
        if !events
            .iter()
            .any(|old| old.day == e.day && old.kind == e.kind)
        {
            events.push(*e);
            trim(events, EVENTS);
        }
    }

    /// 0〜100。
    pub fn friendship(&self, a: Who, b: Who) -> u8 {
        let (a, b) = (a as usize, b as usize);
        self.bonds[a.min(b)][a.max(b)].value
    }

    pub fn today(&self, who: Who, day: i32) -> Vec<&Event> {
        let events = self.lives[who as usize].events.iter();
        events.filter(|e| e.day == day).collect()
    }

    /// 1 日 1 枚。同じ日の 2 枚目は捨てる。
    pub fn write_diary(&mut self, who: Who, page: DiaryPage) {
        let diary = &mut self.lives[who as usize].diary;
        if !diary.iter().any(|p| p.day == page.day) {
            diary.push(page);
            trim(diary, PAGES);
        }
    }

    pub fn diary(&self, who: Who) -> &[DiaryPage] {
        &self.lives[who as usize].diary
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hakoniwa-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn event(day: i32, who: Who, kind: EventKind) -> Event {
        Event {
            day,
            hour: 12.,
            who,
            kind,
        }
    }

    fn page(day: i32, text: &str) -> DiaryPage {
        DiaryPage {
            day,
            text: text.into(),
        }
    }

    #[test]
    fn counts_what_they_saw() {
        let saw = |day| event(day, Who::Nami, EventKind::Saw(Visit::Whale));
        let mut m = Memory::default();
        let count = |m: &Memory| {
            let s = m.sight(Who::Nami, Visit::Whale);
            (s.times, s.today)
        };
        assert_eq!(count(&m), (0, 0));
        for (day, want) in [(0, (1, 1)), (0, (2, 2)), (3, (3, 1)), (3, (4, 2))] {
            m.record(&saw(day));
            assert_eq!(count(&m), want);
        }
        assert_eq!(m.sight(Who::Mochi, Visit::Whale).times, 0);
        // 数えていなかった版のファイル
        let mut old: serde_json::Value = serde_json::from_slice(&m.to_json()).unwrap();
        old.as_object_mut().unwrap().remove("sights");
        let old = Memory::parse(Path::new("/nonexistent"), old.to_string().as_bytes());
        assert_eq!(count(&old), (1, 1));
    }

    #[test]
    fn survives_a_round_trip() {
        let dir = folder("round");
        let mut m = Memory::default();
        m.record(&event(1, Who::Mochi, EventKind::Chatted(Who::Sora)));
        m.write_diary(Who::Nami, page(1, "釣れました。"));
        m.save(&dir).unwrap();
        assert_eq!(Memory::load(&dir), m);
        assert_ne!(m, Memory::default());
    }

    #[test]
    fn broken_file_is_kept_and_ignored() {
        let dir = folder("broken");
        fs::write(dir.join(FILE), "{").unwrap();
        assert_eq!(Memory::load(&dir), Memory::default());
        assert_eq!(fs::read(dir.join("memory.json.broken")).unwrap(), b"{");
    }

    #[test]
    fn unwritable_dir_is_an_error_not_a_panic() {
        let dir = folder("missing").join("nowhere");
        assert!(Memory::default().save(&dir).is_err());
        assert_eq!(Memory::load(&dir), Memory::default());
    }

    #[test]
    fn old_entries_are_dropped() {
        let mut m = Memory::default();
        for day in 0..80 {
            m.record(&event(day, Who::Sora, EventKind::Walked));
            m.write_diary(Who::Sora, page(day, "a"));
        }
        assert!(m.today(Who::Sora, 0).is_empty());
        assert_eq!(m.today(Who::Sora, 79).len(), 1);
        assert_eq!(m.diary(Who::Sora).len(), 30);
        assert_eq!(m.diary(Who::Sora).last().unwrap().day, 79);
    }

    #[test]
    fn one_diary_page_per_day() {
        let mut m = Memory::default();
        m.write_diary(Who::Sora, page(3, "1 枚目"));
        m.write_diary(Who::Sora, page(3, "2 枚目"));
        assert_eq!(m.diary(Who::Sora), [page(3, "1 枚目")]);
    }

    #[test]
    fn a_repeated_event_is_remembered_once_a_day() {
        let mut m = Memory::default();
        for _ in 0..100 {
            m.record(&event(1, Who::Sora, EventKind::Ate));
        }
        m.record(&event(1, Who::Sora, EventKind::Farmed));
        assert_eq!(m.today(Who::Sora, 1).len(), 2);
    }

    #[test]
    fn friendship_grows_slowly_for_both() {
        let mut m = Memory::default();
        let (a, b) = (Who::Mochi, Who::Nami);
        assert_eq!(m.friendship(a, b), 30);
        for _ in 0..50 {
            m.record(&event(1, a, EventKind::Chatted(b)));
            m.record(&event(1, b, EventKind::Chatted(a)));
        }
        assert_eq!((m.friendship(a, b), m.friendship(b, a)), (32, 32));
        for day in 2..200 {
            m.record(&event(day, b, EventKind::Chatted(a)));
            m.record(&event(day, a, EventKind::Chatted(b)));
        }
        assert_eq!(m.friendship(a, b), 100);
        assert_eq!(m.friendship(a, Who::Sora), 30);
    }
}
