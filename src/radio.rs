//! ニュースのポッドキャスト。新しい回が出たら 1 時間に 1 度まで流す。ボタンでも流す。
//!
//! 番組には手を加えず、そのまま流す。取ってきた音は流す間だけ持ち、保存しない。
use std::{
    collections::VecDeque,
    io::Cursor,
    sync::{
        Arc, Mutex, MutexGuard,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Duration,
};

use jiff::Timestamp;
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, errors::Error, formats::FormatOptions,
    io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
};

use crate::{sky, sound::RATE, world::Clock};

/// 自分から流す時間。
const AWAKE: std::ops::Range<f32> = 6. ..22.;
/// 自分から流す回の、長さの上限 (秒)。
const SHORT: u32 = 6 * 60;
/// 新しい回を調べる間隔。
const EVERY: Duration = Duration::from_secs(5 * 60);
/// 1 回を取ってくるのに待つ時間。
const PATIENCE: Duration = Duration::from_secs(120);
/// 1 回の大きさの上限 (バイト)。
const HEAVY: usize = 60_000_000;
/// 先に作っておく音の長さ (標本の数)。
const AHEAD: usize = RATE as usize * 10;

#[derive(Default)]
struct Queue {
    pcm: VecDeque<i16>,
    /// 何度目の番組か。止めたり、次を始めたりすると進む。
    turn: u64,
    /// まだ続きがあるか。
    busy: bool,
}

/// これから鳴らす声。片方だけの標本を、`RATE` で持つ。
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

    /// 続きを足す。たまっていれば、減るまで待つ。止められていたら偽。
    fn push(&self, turn: u64, pcm: &[i16]) -> bool {
        loop {
            let mut q = self.lock();
            if q.turn != turn {
                return false;
            }
            if q.pcm.len() < AHEAD {
                q.pcm.extend(pcm);
                return true;
            }
            drop(q);
            thread::sleep(Duration::from_millis(100));
        }
    }

    fn finish(&self, turn: u64) {
        let mut q = self.lock();
        if q.turn == turn {
            q.busy = false;
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Episode {
    title: String,
    url: String,
    seconds: u32,
    at: Timestamp,
}

/// 配信の一覧を、新しい順に読む。
fn episodes(rss: &str) -> Option<Vec<Episode>> {
    let doc = roxmltree::Document::parse(rss).ok()?;
    let items = doc.descendants().filter(|n| n.has_tag_name("item"));
    let mut list: Vec<_> = items.filter_map(episode).collect();
    list.sort_by_key(|e| std::cmp::Reverse(e.at));
    (!list.is_empty()).then_some(list)
}

fn episode(item: roxmltree::Node) -> Option<Episode> {
    // `itunes:duration` のように、名前の前に印が付くものもある
    let part = |name| item.children().find(|n| n.tag_name().name() == name);
    let text = |name| part(name)?.text().map(str::trim);
    Some(Episode {
        title: text("title")?.into(),
        url: part("enclosure")?.attribute("url")?.into(),
        seconds: seconds(text("duration")?)?,
        at: jiff::fmt::rfc2822::parse(text("pubDate")?)
            .ok()?
            .timestamp(),
    })
}

/// `00:04:57`、`4:57`、`297` のどれでも読む。
fn seconds(text: &str) -> Option<u32> {
    text.split(':').try_fold(0u32, |sum, part| {
        sum.checked_mul(60)?.checked_add(part.parse().ok()?)
    })
}

pub struct Radio {
    speech: Speech,
    lists: Receiver<Vec<Episode>>,
    orders: Sender<(u64, String)>,
    /// 一番新しい回。
    latest: Option<Episode>,
    /// 前に自分から流した時間。
    played: Option<(i32, i32)>,
}

impl Radio {
    pub fn start(url: String, speech: Speech) -> Self {
        let (tell, lists) = channel();
        thread::spawn(move || {
            loop {
                match sky::fetch(&url).map(|text| episodes(&text)) {
                    Ok(Some(list)) => {
                        if tell.send(list).is_err() {
                            return;
                        }
                    }
                    Ok(None) => log::warn!("odd podcast"),
                    Err(error) => log::warn!("no podcast: {error}"),
                }
                thread::sleep(EVERY);
            }
        });
        let (orders, inbox) = channel();
        let shared = speech.clone();
        thread::spawn(move || run(&shared, &inbox));
        Self::with(speech, lists, orders)
    }

    fn with(speech: Speech, lists: Receiver<Vec<Episode>>, orders: Sender<(u64, String)>) -> Self {
        Self {
            speech,
            lists,
            orders,
            latest: None,
            played: None,
        }
    }

    /// 流せる回があれば、今流しているか。
    pub fn playing(&self) -> Option<bool> {
        self.latest.as_ref().map(|_| self.speech.active())
    }

    /// 新しい短い回が出ていたら流す。
    pub fn tick(&mut self, clock: Clock, muted: bool) {
        let Some(mut list) = self.lists.try_iter().last() else {
            return;
        };
        // 始めたときにもう出ていた回は、自分からは流さない
        let known = self.latest.as_ref().map(|e| e.at);
        self.latest = list.first().cloned();
        list.retain(|e| known.is_some_and(|at| e.at > at) && e.seconds <= SHORT);
        let hour = Some((clock.day, clock.hour as i32));
        let quiet = muted || !AWAKE.contains(&clock.hour) || self.played == hour;
        if quiet || self.speech.active() {
            return;
        }
        if let Some(episode) = list.first() {
            self.played = hour;
            self.play(episode);
        }
    }

    /// ボタンが押された。流していれば止め、いなければ一番新しい回を流す。
    pub fn press(&mut self) {
        if self.speech.active() {
            self.speech.stop();
        } else if let Some(episode) = &self.latest {
            self.play(episode);
        }
    }

    pub fn stop(&mut self) {
        if self.speech.active() {
            self.speech.stop();
        }
    }

    fn play(&self, episode: &Episode) {
        log::info!("podcast {} ({} s)", episode.title, episode.seconds);
        let _ = self.orders.send((self.speech.begin(), episode.url.clone()));
    }
}

fn run(speech: &Speech, inbox: &Receiver<(u64, String)>) {
    // 島の絵をじゃましないように、このスレッドだけ優先度を下げる
    if let Err(error) = rustix::process::nice(10) {
        log::warn!("nice: {error}");
    }
    for (turn, url) in inbox {
        let result = sky::download(&url, PATIENCE, HEAVY)
            .and_then(|mp3| decode(mp3, |pcm| speech.push(turn, pcm)));
        if let Err(error) = result {
            log::warn!("cannot play the podcast: {error}");
        }
        speech.finish(turn);
    }
}

/// MP3 を少しずつ `RATE` の標本にして渡す。`push` が偽を返したらやめる。
fn decode(mp3: Vec<u8>, mut push: impl FnMut(&[i16]) -> bool) -> Result<(), String> {
    let stream = MediaSourceStream::new(Box::new(Cursor::new(mp3)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let (formats, metadata) = (FormatOptions::default(), MetadataOptions::default());
    let mut reader = symphonia::default::get_probe()
        .format(&hint, stream, &formats, &metadata)
        .map_err(|e| e.to_string())?
        .format;
    let track = reader.default_track().ok_or("no sound in it")?;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| e.to_string())?;
    let mut shrink: Option<Shrink> = None;
    loop {
        let packet = match reader.next_packet() {
            Ok(packet) => packet,
            // 終わりまで読んだ
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(error) => return Err(error.to_string()),
        };
        let sound = match decoder.decode(&packet) {
            Ok(sound) => sound,
            // 少しこわれていても、続きを流す
            Err(Error::DecodeError(_)) => continue,
            Err(error) => return Err(error.to_string()),
        };
        let spec = *sound.spec();
        let mut buffer = SampleBuffer::<f32>::new(sound.capacity() as u64, spec);
        buffer.copy_interleaved_ref(sound);
        let sides = spec.channels.count();
        let shrink = shrink.get_or_insert_with(|| Shrink::new(spec.rate));
        let mut out = vec![];
        for frame in buffer.samples().chunks_exact(sides) {
            shrink.add(frame.iter().sum::<f32>() / sides as f32, &mut out);
        }
        if !push(&out) {
            break;
        }
    }
    Ok(())
}

/// 標本の数を `RATE` に合わせる。重なる分の平均をとる。
struct Shrink {
    /// 出す 1 つに入る、元の標本の数。
    step: f32,
    sum: f32,
    filled: f32,
}

impl Shrink {
    fn new(rate: u32) -> Self {
        Self {
            step: rate as f32 / RATE as f32,
            sum: 0.,
            filled: 0.,
        }
    }

    fn add(&mut self, value: f32, out: &mut Vec<i16>) {
        let mut left: f32 = 1.;
        while left > 1e-4 {
            let part = left.min(self.step - self.filled);
            self.sum += value * part;
            self.filled += part;
            left -= part;
            if self.filled >= self.step - 1e-4 {
                out.push((self.sum / self.step * 32_767.) as i16);
                (self.sum, self.filled) = (0., 0.);
            }
        }
    }
}

#[cfg(test)]
impl Radio {
    /// もう 1 回分が届いていて、頼まれても音を取りに行かない。
    pub fn silent(speech: Speech) -> Self {
        let mut radio = Self::with(speech, channel().1, channel().0);
        radio.latest = Some(Episode {
            title: "しまのニュース".into(),
            url: String::new(),
            seconds: 300,
            at: Timestamp::UNIX_EPOCH,
        });
        radio
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: f32) -> Clock {
        Clock { day: 7, hour }
    }

    fn item(name: &str, minute: i64, seconds: u32) -> Episode {
        Episode {
            title: name.into(),
            url: format!("http://localhost/{name}.mp3"),
            seconds,
            at: Timestamp::from_second(minute * 60).unwrap(),
        }
    }

    #[test]
    fn reads_the_list_newest_first() {
        let rss = r#"<rss xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>
            <title>しま</title>
            <item><title>古い</title><enclosure url="http://a/1.mp3" length="1" type="audio/mp3"/>
              <pubDate>Fri, 25 Dec 2026 17:05:00 +0900</pubDate>
              <itunes:duration>00:04:57</itunes:duration></item>
            <item><title>音がない</title>
              <pubDate>Fri, 25 Dec 2026 19:05:00 +0900</pubDate>
              <itunes:duration>00:04:57</itunes:duration></item>
            <item><title>新しい</title><enclosure url="http://a/2.mp3" length="1" type="audio/mp3"/>
              <pubDate>Fri, 25 Dec 2026 18:05:00 +0900</pubDate>
              <itunes:duration>00:19:30</itunes:duration></item>
            </channel></rss>"#;
        let list = episodes(rss).unwrap();
        let names: Vec<_> = list.iter().map(|e| (&*e.title, e.seconds)).collect();
        assert_eq!(names, [("新しい", 1170), ("古い", 297)]);
        assert_eq!(list[1].url, "http://a/1.mp3");
        assert_eq!(episodes("<rss><channel/></rss>"), None);
        assert_eq!(episodes("x"), None);
        assert_eq!((seconds("4:57"), seconds("297")), (Some(297), Some(297)));
        assert_eq!(seconds("a"), None);
    }

    #[test]
    fn new_short_ones_are_played_once_an_hour() {
        let speech = Speech::default();
        let ((tell, lists), (orders, asked)) = (channel(), channel());
        let mut r = Radio::with(speech.clone(), lists, orders);
        let mut list = vec![];
        let mut step = |new: Episode, hour, muted| {
            list.insert(0, new);
            tell.send(list.clone()).unwrap();
            r.tick(at(hour), muted);
            r.tick(at(hour), muted);
            let heard = asked.try_iter().map(|o| o.1).collect::<Vec<_>>();
            speech.stop();
            heard
        };
        let none: [&str; 0] = [];
        // 始めたときに出ていた回は流さない
        assert_eq!(step(item("a", 1, 300), 12.1, false), none);
        assert_eq!(
            step(item("b", 2, 300), 13.1, false),
            ["http://localhost/b.mp3"]
        );
        // 同じ時間に 2 度は流さず、後からも流さない
        assert_eq!(step(item("c", 3, 300), 13.6, false), none);
        // 長い回、消している間、夜
        assert_eq!(step(item("d", 4, 900), 14.1, false), none);
        assert_eq!(step(item("e", 5, 300), 15.1, true), none);
        assert_eq!(step(item("f", 6, 300), 22.1, false), none);
        assert_eq!(step(item("g", 7, 300), 5.9, false), none);
        assert_eq!(
            step(item("h", 8, 300), 6.1, false),
            ["http://localhost/h.mp3"]
        );
        // 後から直された古い回は、新しい回ではない
        assert_eq!(step(item("i", 3, 300), 7.1, false), none);
    }

    #[test]
    fn the_button_plays_the_latest_and_stops() {
        let speech = Speech::default();
        let ((tell, lists), (orders, asked)) = (channel(), channel());
        let mut r = Radio::with(speech.clone(), lists, orders);
        r.press();
        assert_eq!(r.playing(), None);
        tell.send(vec![item("long", 2, 1200), item("old", 1, 300)])
            .unwrap();
        r.tick(at(23.), true);
        assert_eq!(r.playing(), Some(false));
        r.press();
        assert_eq!(r.playing(), Some(true));
        let (turn, url) = asked.try_recv().unwrap();
        assert_eq!(url, "http://localhost/long.mp3");
        assert!(speech.push(turn, &[1, 2, 3]));
        assert_eq!(speech.take(2), [1, 2]);
        r.press();
        assert_eq!(r.playing(), Some(false));
        assert!(!speech.push(turn, &[4]) && speech.take(9).is_empty());
        // 前の回の終わりは、次の回を止めない
        r.press();
        speech.finish(turn);
        assert_eq!(r.playing(), Some(true));
    }

    #[test]
    fn a_missing_file_does_not_get_stuck() {
        let speech = Speech::default();
        let (orders, inbox) = channel();
        orders
            .send((speech.begin(), "http://127.0.0.1:9/a.mp3".into()))
            .unwrap();
        drop(orders);
        run(&speech, &inbox);
        assert!(!speech.active());
    }

    #[test]
    fn a_broken_file_is_an_error() {
        assert!(decode(vec![], |_| true).is_err());
        assert!(decode(vec![7; 5000], |_| true).is_err());
    }

    #[test]
    fn a_real_file_becomes_our_rate() {
        // 48000Hz、0.5 秒、440Hz の音
        let mp3 = include_bytes!("../tests/tone.mp3").to_vec();
        let mut all = vec![];
        decode(mp3, |pcm| {
            all.extend_from_slice(pcm);
            true
        })
        .unwrap();
        let seconds = all.len() as f32 / RATE as f32;
        assert!((0.45..0.65).contains(&seconds), "{seconds}");
        // 0 をまたぐ回数で、高さを確かめる
        let middle = &all[RATE as usize / 8..RATE as usize * 3 / 8];
        let turns = middle.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
        assert!((108..=112).contains(&turns), "{turns}");
    }

    #[test]
    fn rates_are_matched() {
        for rate in [48_000, 44_100, 32_000, 24_000] {
            let (mut shrink, mut out) = (Shrink::new(rate), vec![]);
            (0..rate).for_each(|_| shrink.add(0.5, &mut out));
            assert!(
                out.len().abs_diff(RATE as usize) < 4,
                "{rate} {}",
                out.len()
            );
            assert!(out.iter().all(|v| (16_300..16_400).contains(v)), "{rate}");
        }
    }
}
