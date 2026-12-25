//! 今日、だれが何をしたか。画面の左に、新しい順に出す。
use crate::{
    memory::Memory,
    play::Play,
    scene::Note,
    season::Festival,
    villager::Who,
    visit::Visit,
    world::{Event, EventKind},
};

/// 1 行の文字数。
const COLUMNS: usize = 10;
/// 作る数。画面に入る分より少し多い。
const MOST: usize = 14;
/// 同じことがこの時間 (約 3 分) の間に起きたら、1 つにまとめる。
const TOGETHER: f32 = 0.05;

/// 今日のできごと。古い順。
#[derive(Default)]
pub struct Log(Vec<Event>);

impl Log {
    /// 記憶にある今日の分を足す。
    pub fn recall(&mut self, memory: &Memory, day: i32) {
        for e in Who::ALL.into_iter().flat_map(|who| memory.today(who, day)) {
            if !self.0.iter().any(|old| same(old, e)) {
                self.0.push(*e);
            }
        }
        self.0.sort_by(|a, b| a.hour.total_cmp(&b.hour));
    }

    /// 同じ子が同じことをまたしたら、新しい時刻だけを残す。
    pub fn add(&mut self, e: &Event) {
        self.0.retain(|old| old.day == e.day && !same(old, e));
        self.0.push(*e);
    }

    pub fn notes(&self, day: i32) -> Vec<Note> {
        let mut groups: Vec<(&Event, Vec<Who>)> = vec![];
        for e in self.0.iter().rev().filter(|e| e.day == day) {
            let near = |old: &Event| old.hour - e.hour < TOGETHER;
            // おしゃべりは 2 匹の両方に起きるので、片方だけ出す
            let told = groups.iter().any(|(old, _)| {
                near(old)
                    && matches!((old.kind, e.kind), (EventKind::Chatted(a), EventKind::Chatted(b))
                        if a == e.who && b == old.who)
            });
            if told {
                continue;
            }
            match groups
                .iter_mut()
                .find(|(old, _)| near(old) && old.kind == e.kind)
            {
                Some((_, who)) => who.push(e.who),
                None => groups.push((e, vec![e.who])),
            }
        }
        groups.truncate(MOST);
        let note = |(e, mut who): (&Event, Vec<Who>)| {
            who.sort_by_key(|w| *w as usize);
            let minutes = (e.hour * 60. + 0.01) as u32;
            Note {
                time: format!("{}:{:02}", minutes / 60, minutes % 60),
                who,
                lines: wrap(&words(e.kind)),
            }
        };
        groups.into_iter().map(note).collect()
    }
}

fn same(a: &Event, b: &Event) -> bool {
    (a.day, a.who, a.kind) == (b.day, b.who, b.kind)
}

/// 長い文は、ことばの切れ目で 2 行に分ける。
fn wrap(text: &str) -> Vec<String> {
    let letters: Vec<char> = text.chars().collect();
    if letters.len() <= COLUMNS {
        return vec![text.into()];
    }
    let cut = |i: &usize| matches!(letters[i - 1], 'を' | 'が' | 'で' | 'の' | 'に' | '、');
    let at = (1..=COLUMNS).rev().find(cut).unwrap_or(COLUMNS);
    let (first, rest) = letters.split_at(at);
    vec![first.iter().collect(), rest.iter().collect()]
}

fn words(kind: EventKind) -> String {
    match kind {
        EventKind::Woke => "早起きした".into(),
        EventKind::Overslept => "ねぼうした".into(),
        EventKind::Fished(true) => "魚を釣った".into(),
        EventKind::Fished(false) => "魚ににげられた".into(),
        EventKind::Farmed => "畑の世話をした".into(),
        EventKind::Ate => "ごはんを食べた".into(),
        EventKind::Napped => "お昼寝をした".into(),
        EventKind::Sunbathed => "日なたぼっこをした".into(),
        EventKind::Walked => "島を散歩した".into(),
        EventKind::RainStarted => "雨が降ってきた".into(),
        EventKind::SnowStarted => "雪が降ってきた".into(),
        EventKind::Chatted(other) => format!("{}とおしゃべり", other.name()),
        EventKind::Harvested(crop) => format!("{}をとった", crop.name()),
        EventKind::Helped(work) => format!("{}づくりを手伝った", work.name()),
        EventKind::Built(work) => format!("{}が完成した", work.name()),
        EventKind::Caught(Some(bug)) => format!("{}をつかまえた", bug.name()),
        EventKind::Caught(None) => "虫ににげられた".into(),
        EventKind::Played(play) => match play {
            Play::Swing => "ブランコにのった",
            Play::Sand => "砂のお城を作った",
            Play::Ball => "ボールで遊んだ",
            Play::Music => "楽器をひいた",
            Play::Read => "絵本を読んだ",
            Play::Puddle => "水たまりで遊んだ",
            Play::Snow => "雪玉をころがした",
            Play::Bugs => "虫とりをした",
        }
        .into(),
        EventKind::Enjoyed(festival) => match festival {
            Festival::NewYear => "おもちを食べた",
            Festival::Setsubun => "豆まきをした",
            Festival::Valentine => "チョコをもらった",
            Festival::Dolls => "ひな人形を見た",
            Festival::Blossoms => "お花見をした",
            Festival::Carps => "こいのぼりを見た",
            Festival::Stars => "短ざくを書いた",
            Festival::Fireworks => "夏まつりに行った",
            Festival::Moon => "おだんごを食べた",
            Festival::Halloween => "おかしをもらった",
            Festival::Christmas => "ツリーをながめた",
        }
        .into(),
        EventKind::Saw(Visit::Whale) => "クジラが来た".into(),
        EventKind::Saw(Visit::Dolphins) => "イルカが来た".into(),
        EventKind::Saw(Visit::Birds) => "渡り鳥が来た".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::Work;

    fn event(hour: f32, who: Who, kind: EventKind) -> Event {
        Event {
            day: 7,
            hour,
            who,
            kind,
        }
    }

    fn shown(log: &Log, day: i32) -> Vec<(String, Vec<Who>, String)> {
        let notes = log.notes(day).into_iter();
        notes.map(|n| (n.time, n.who, n.lines.concat())).collect()
    }

    #[test]
    fn the_newest_comes_first_and_repeats_move_up() {
        let mut log = Log::default();
        log.add(&event(9., Who::Nami, EventKind::Farmed));
        log.add(&event(10., Who::Mochi, EventKind::Ate));
        log.add(&event(16.0834, Who::Nami, EventKind::Farmed));
        let expected = [
            ("16:05".into(), vec![Who::Nami], "畑の世話をした".into()),
            ("10:00".into(), vec![Who::Mochi], "ごはんを食べた".into()),
        ];
        assert_eq!(shown(&log, 7), expected);
        // 日が変わったら、きのうの分は出さない
        assert_eq!(shown(&log, 8), []);
    }

    #[test]
    fn things_done_together_are_told_once() {
        let mut log = Log::default();
        for who in [Who::Nami, Who::Mochi, Who::Sora, Who::Tsumugi] {
            log.add(&event(12., who, EventKind::Built(Work::ALL[0])));
        }
        log.add(&event(13., Who::Sora, EventKind::Chatted(Who::Nami)));
        log.add(&event(13., Who::Nami, EventKind::Chatted(Who::Sora)));
        let notes = shown(&log, 7);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert_eq!(notes[0].1, [Who::Nami]);
        assert_eq!(notes[1].1, Who::ALL);
    }

    #[test]
    fn a_restart_keeps_the_day() {
        let mut memory = Memory::default();
        memory.record(&event(9., Who::Sora, EventKind::Walked));
        memory.record(&event(8., Who::Mochi, EventKind::Woke));
        let mut log = Log::default();
        log.recall(&memory, 7);
        log.recall(&memory, 7);
        let times: Vec<_> = shown(&log, 7).into_iter().map(|n| n.0).collect();
        assert_eq!(times, ["9:00", "8:00"]);
    }

    #[test]
    fn every_line_is_short() {
        use EventKind::*;
        let mut kinds = vec![
            Woke,
            Overslept,
            Fished(true),
            Fished(false),
            Farmed,
            Ate,
            Napped,
            Sunbathed,
            Walked,
            RainStarted,
            SnowStarted,
            Caught(None),
            Chatted(Who::Tsumugi),
        ];
        kinds.extend(Work::ALL.into_iter().flat_map(|w| [Helped(w), Built(w)]));
        kinds.extend([Visit::Whale, Visit::Dolphins, Visit::Birds].map(Saw));
        kinds.extend(Play::ALL.into_iter().map(Played));
        for day in 0..366 {
            kinds.extend(crate::season::festival(day).map(Enjoyed));
        }
        for kind in kinds {
            let lines = wrap(&words(kind));
            for line in &lines {
                assert!((2..=COLUMNS).contains(&line.chars().count()), "{lines:?}");
            }
        }
    }
}
