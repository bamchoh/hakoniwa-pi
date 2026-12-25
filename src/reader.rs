//! ニュースの読み上げ。1 時間に 1 度、新しい見出しだけを読む。ボタンでも読む。
//!
//! 声は Open JTalk という別のプログラムで作り、`Speech` を通してスピーカーへ渡す。
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{news::Story, sound::RATE, world::Clock};

/// 1 時間に 1 度の読み上げで、多くて読む数。
const MOST: usize = 3;
/// 自分から読む時間。
const AWAKE: std::ops::Range<f32> = 6. ..22.;
/// 1 度に声にする長さの上限 (バイト)。Open JTalk は 1023 バイトまでしか読まない。
const CHUNK: usize = 900;
/// 1 つの声を作るのに待つ時間。
const PATIENCE: Duration = Duration::from_secs(60);
/// 文の間の休み (秒)。
const PAUSE: f32 = 0.45;
/// 声のデータの細かさ。
const VOICE_RATE: u32 = 48_000;
/// 読んだ見出しを覚えておく数。
const TOLD: usize = 200;

#[derive(Default)]
struct Queue {
    pcm: VecDeque<i16>,
    /// 何度目の読み上げか。止めたり、次を始めたりすると進む。
    turn: u64,
    /// まだ声を作っているか。
    busy: bool,
}

/// これから鳴らす声。片方の声だけの標本を、`RATE` で持つ。
#[derive(Clone, Default)]
pub struct Speech(Arc<Mutex<Queue>>);

impl Speech {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn active(&self) -> bool {
        let q = self.lock();
        q.busy || !q.pcm.is_empty()
    }

    /// 次の `most` 個を取り出す。
    pub fn take(&self, most: usize) -> Vec<i16> {
        let mut q = self.lock();
        let count = most.min(q.pcm.len());
        q.pcm.drain(..count).collect()
    }

    fn begin(&self) -> u64 {
        let mut q = self.lock();
        q.pcm.clear();
        q.busy = true;
        q.turn += 1;
        q.turn
    }

    fn stop(&self) {
        let mut q = self.lock();
        q.pcm.clear();
        q.busy = false;
        q.turn += 1;
    }

    /// `turn` がまだ続いていれば、`change` をする。
    fn during(&self, turn: u64, change: impl FnOnce(&mut Queue)) -> bool {
        let mut q = self.lock();
        let going = q.turn == turn;
        if going {
            change(&mut q);
        }
        going
    }
}

pub struct Reader {
    speech: Speech,
    orders: Sender<(u64, Vec<String>)>,
    /// もう読んだ見出し。
    told: VecDeque<String>,
    /// 前に見た時刻。
    hour: Option<(i32, i32)>,
}

impl Reader {
    /// `dir` は `scripts/fetch-voice.sh` が用意したフォルダ。
    pub fn start(dir: PathBuf, speech: Speech) -> Self {
        let (orders, inbox) = channel();
        let shared = speech.clone();
        thread::spawn(move || run(&dir, &shared, &inbox));
        Self {
            speech,
            orders,
            told: VecDeque::new(),
            hour: None,
        }
    }

    pub fn reading(&self) -> bool {
        self.speech.active()
    }

    /// 時刻が次の時間に変わったら、まだ読んでいない見出しを読む。
    pub fn tick(&mut self, clock: Clock, muted: bool, stories: &[Story]) {
        let hour = Some((clock.day, clock.hour as i32));
        let turned = self.hour.is_some() && self.hour != hour;
        self.hour = hour;
        if !turned || muted || !AWAKE.contains(&clock.hour) || self.reading() {
            return;
        }
        let new = stories.iter().filter(|s| !self.told.contains(&s.title));
        let new: Vec<_> = new.take(MOST).cloned().collect();
        self.read(&new);
    }

    /// ボタンが押された。読んでいれば止め、いなければ今の見出しをすべて読む。
    pub fn press(&mut self, stories: &[Story]) {
        if self.reading() {
            self.speech.stop();
        } else {
            self.read(stories);
        }
    }

    pub fn stop(&mut self) {
        if self.reading() {
            self.speech.stop();
        }
    }

    fn read(&mut self, stories: &[Story]) {
        if stories.is_empty() {
            return;
        }
        for story in stories {
            if !self.told.contains(&story.title) {
                self.told.push_back(story.title.clone());
            }
        }
        let extra = self.told.len().saturating_sub(TOLD);
        self.told.drain(..extra);
        let mut lines = vec!["ニュースをおつたえします。".to_string()];
        lines.extend(stories.iter().flat_map(script));
        log::info!("reading {} news", stories.len());
        let _ = self.orders.send((self.speech.begin(), lines));
    }
}

/// 読みやすい文に直す。
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in text.trim().chars() {
        match c {
            // 【更新】などの目印は読まない
            '【' => inside = true,
            '】' => inside = false,
            _ if inside => {}
            '～' | '〜' => out.push_str("から"),
            '…' => out.push('、'),
            c if c.is_whitespace() => out.push('、'),
            c => out.push(c),
        }
    }
    while out.contains("、、") {
        out = out.replace("、、", "、");
    }
    out.trim_matches('、').replace("、。", "。")
}

/// 途中で切れた文は、最後の「、」までにする。「、」もなければ、その文は除く。
fn whole(detail: &str) -> String {
    let detail = detail.trim();
    let end = detail.rfind('。').map_or(0, |i| i + '。'.len_utf8());
    let (done, rest) = detail.split_at(end);
    let rest = if rest.ends_with('…') || rest.ends_with("...") {
        rest.rfind('、')
            .map(|i| format!("{}、以下略。", &rest[..i]))
    } else {
        (!rest.is_empty()).then(|| format!("{rest}。"))
    };
    done.to_string() + &rest.unwrap_or_default()
}

/// 見出し、くわしい文の順に、声にする長さに分ける。
fn script(story: &Story) -> Vec<String> {
    let mut lines = vec![];
    let title = plain(&story.title);
    if !title.is_empty() {
        lines.push(title.trim_end_matches('。').to_string() + "。");
    }
    let detail = whole(&story.detail);
    let mut line = String::new();
    for sentence in detail.split_inclusive('。') {
        let sentence = plain(sentence);
        if line.len() + sentence.len() > CHUNK {
            lines.push(std::mem::take(&mut line));
        }
        line += &sentence;
    }
    lines.push(line);
    lines.retain(|l| !l.is_empty() && l.len() <= CHUNK);
    lines
}

fn run(dir: &Path, speech: &Speech, inbox: &Receiver<(u64, Vec<String>)>) {
    for (turn, lines) in inbox {
        for line in lines {
            if !speech.during(turn, |_| {}) {
                break;
            }
            match say(dir, &line) {
                Ok(pcm) => {
                    let rest = (PAUSE * RATE as f32) as usize;
                    speech.during(turn, |q| {
                        q.pcm.extend(pcm);
                        q.pcm.extend(std::iter::repeat_n(0, rest));
                    });
                }
                Err(error) => {
                    log::warn!("cannot read aloud: {error}");
                    break;
                }
            }
        }
        speech.during(turn, |q| q.busy = false);
    }
}

/// 1 つの文を声にする。
fn say(dir: &Path, line: &str) -> Result<Vec<i16>, String> {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("hakoniwa-voice-{}-{n}", std::process::id());
    let text = std::env::temp_dir().join(name.clone() + ".txt");
    let wav = std::env::temp_dir().join(name + ".wav");
    let result = fs::write(&text, format!("{line}\n"))
        .map_err(|e| e.to_string())
        .and_then(|()| speak(dir, &text, &wav))
        .and_then(|()| fs::read(&wav).map_err(|e| e.to_string()))
        .and_then(|data| samples(&data).ok_or_else(|| "odd wav".into()));
    let _ = fs::remove_file(&text);
    let _ = fs::remove_file(&wav);
    result
}

fn speak(dir: &Path, text: &Path, wav: &Path) -> Result<(), String> {
    // 島の絵と音楽をじゃましないように、優先度を下げる
    let mut child = Command::new("nice")
        .args(["-n", "10"])
        .arg(dir.join("open_jtalk"))
        .arg("-x")
        .arg(dir.join("dic"))
        .arg("-m")
        .arg(dir.join("mei_normal.htsvoice"))
        .args(["-r", "0.95", "-ow"])
        .args([wav, text])
        .env("LD_LIBRARY_PATH", dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let started = Instant::now();
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => return Err(format!("open_jtalk: {status}")),
            None if started.elapsed() > PATIENCE => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("open_jtalk took too long".into());
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// WAV (48000Hz、16 ビット、1 つの声) を、`RATE` の標本にする。
fn samples(wav: &[u8]) -> Option<Vec<i16>> {
    let number = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
    if wav.get(..4)? != b"RIFF" || number(20)? != 0x1_0001 || number(24)? != VOICE_RATE {
        return None;
    }
    let mut at = 12;
    while wav.get(at..at + 4)? != b"data" {
        at += 8 + number(at + 4)? as usize;
    }
    let end = (at + 8 + number(at + 4)? as usize).min(wav.len());
    let pairs = wav.get(at + 8..end)?.as_chunks::<2>().0;
    let data: Vec<i32> = pairs
        .iter()
        .map(|b| i16::from_le_bytes(*b).into())
        .collect();
    // 3 つを 2 つにする。となりと混ぜて、高い音のにごりをおさえる
    const { assert!(VOICE_RATE * 2 == RATE * 3) };
    let of = |i: usize| data.get(i).copied().unwrap_or(0);
    let two = |i: usize| {
        let before = if i == 0 { 0 } else { of(i - 1) };
        [
            (before + 2 * of(i) + of(i + 1)) / 4,
            (of(i + 1) + of(i + 2)) / 2,
        ]
    };
    let out = (0..data.len()).step_by(3).flat_map(two);
    Some(out.map(|v| v as i16).collect())
}

#[cfg(test)]
impl Reader {
    /// 頼まれても声を作らない。
    pub fn silent(speech: Speech) -> Self {
        Self {
            speech,
            orders: channel().0,
            told: VecDeque::new(),
            hour: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn story(title: &str, detail: &str) -> Story {
        Story {
            title: title.into(),
            detail: detail.into(),
        }
    }

    fn at(hour: f32) -> Clock {
        Clock { day: 7, hour }
    }

    fn wav(data: &[i16]) -> Vec<u8> {
        let size = data.len() as u32 * 2;
        let mut out = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        out.extend(VOICE_RATE.to_le_bytes());
        out.extend((VOICE_RATE * 2).to_le_bytes());
        out.extend(b"\x02\0\x10\0data");
        out.extend(size.to_le_bytes());
        out.extend(data.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    /// 本物の代わりに、読んだ文を書き残して短い音を返すプログラムを置く。
    fn fake(name: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("hakoniwa-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("tone.wav"), wav(&[900; 4800])).unwrap();
        let program = dir.join("open_jtalk");
        let body =
            "#!/bin/sh\nd=$(dirname \"$0\")\ncat \"$9\" >>\"$d/said\"\ncp \"$d/tone.wav\" \"$8\"\n";
        fs::write(&program, body).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        dir
    }

    /// 声を作り終わるまで待ち、読んだ文と声の長さを返す。
    fn finish(dir: &Path, speech: &Speech) -> (String, usize) {
        let started = Instant::now();
        while speech.lock().busy {
            assert!(started.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(5));
        }
        let said = fs::read_to_string(dir.join("said")).unwrap_or_default();
        let _ = fs::remove_file(dir.join("said"));
        (said, speech.take(usize::MAX).len())
    }

    #[test]
    fn reads_up_to_a_good_place_to_stop() {
        let s = story(
            "【更新】会見へ 17時～ ",
            "雨がふりました。あすは「晴れ」です。その次は…",
        );
        assert_eq!(
            script(&s),
            ["会見へ、17時から。", "雨がふりました。あすは「晴れ」です。"]
        );
        // 途中で切れた文は、きりのよい所まで読む
        let cut = story(
            "a",
            "雨です。雪の影響で、9000人分を含む、情報がもれた可能性があ…",
        );
        let expected = "雨です。雪の影響で、9000人分を含む、以下略。";
        assert_eq!(script(&cut)[1..], [expected]);
        assert_eq!(
            script(&story("a", "雪で、道が..."))[1..],
            ["雪で、以下略。"]
        );
        // 切れていなければ、「。」がなくても終わりまで読む
        assert_eq!(
            script(&story("a", "雪で、道が白い"))[1..],
            ["雪で、道が白い。"]
        );
        assert_eq!(script(&story("晴れ", "とちゅうで…")), ["晴れ。"]);
        assert_eq!(script(&story("【速報】", "")), Vec::<String>::new());
        let long = "とても長い文です。".repeat(100);
        let lines = script(&story("a", &long));
        assert!(lines.len() > 2 && lines.iter().all(|l| l.len() <= CHUNK));
        assert_eq!(lines[1..].concat(), long);
    }

    #[test]
    fn once_an_hour_only_new_ones_are_read() {
        let dir = fake("hourly");
        let speech = Speech::default();
        let mut r = Reader::start(dir.clone(), speech.clone());
        let mut list: Vec<_> = ["あ", "い", "う", "え"].map(|t| story(t, "")).to_vec();
        // 始めたときと、同じ時間の間は読まない
        r.tick(at(12.5), false, &list);
        r.tick(at(12.9), false, &list);
        assert!(!r.reading());
        r.tick(at(13.), false, &list);
        assert!(r.reading());
        let (said, length) = finish(&dir, &speech);
        assert_eq!(said, "ニュースをおつたえします。\nあ。\nい。\nう。\n");
        assert_eq!(length, 4 * (3200 + 14_400));
        r.tick(at(14.), false, &list);
        assert_eq!(
            finish(&dir, &speech).0,
            "ニュースをおつたえします。\nえ。\n"
        );
        r.tick(at(15.), false, &list);
        assert!(!r.reading());
        // 音を消しているときと、夜は読まない
        list.push(story("お", ""));
        r.tick(at(16.), true, &list);
        r.tick(at(22.), false, &list);
        r.tick(at(5.), false, &list);
        assert!(!r.reading());
        r.tick(at(6.), false, &list);
        assert_eq!(
            finish(&dir, &speech).0,
            "ニュースをおつたえします。\nお。\n"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_button_reads_everything_and_stops() {
        let dir = fake("button");
        let speech = Speech::default();
        let mut r = Reader::start(dir.clone(), speech.clone());
        let list = [story("あ", "くわしく。"), story("い", "")];
        r.press(&[]);
        assert!(!r.reading());
        r.press(&list);
        r.press(&list);
        assert!(!r.reading());
        thread::sleep(Duration::from_millis(200));
        assert!(speech.take(10).is_empty());
        let _ = fs::remove_file(dir.join("said"));
        r.press(&list);
        let said = finish(&dir, &speech).0;
        assert_eq!(said, "ニュースをおつたえします。\nあ。\nくわしく。\nい。\n");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_program_does_not_get_stuck() {
        let speech = Speech::default();
        let mut r = Reader::start("/no/such/place".into(), speech.clone());
        r.press(&[story("あ", "")]);
        finish(Path::new("/no/such/place"), &speech);
        assert!(!r.reading());
    }

    #[test]
    fn wav_becomes_our_rate() {
        let steady = samples(&wav(&[600; 4800])).unwrap();
        assert_eq!(steady.len(), 3200);
        assert!(steady[1..3199].iter().all(|v| *v == 600));
        assert_eq!(samples(b"RIFF"), None);
        assert_eq!(samples(&[0; 100]), None);
    }
}
