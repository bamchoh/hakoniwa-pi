//! 作った音を、`aplay` に渡してスピーカーから鳴らす。
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    reader::Speech,
    sound::{Cue, Mixer, Mood, RATE},
};

/// 鳴らせなかったとき、次に試すまでの時間。
const RETRY: Duration = Duration::from_secs(15);
/// `aplay` へのパイプにためる量 (バイト)。ふつうの 64KB だと、音が 0.5 秒おくれる。
const PIPE: usize = 8192;
/// きっかけを渡してから、スピーカーで鳴るまでのおよその時間 (秒)。
/// 時刻の分かっている音は、この分だけ早く渡す。
pub const LAG: f64 = 0.2;
/// これより前のきっかけは、もう鳴らさない。
const LATE: Duration = Duration::from_secs(1);

pub struct Speaker {
    cues: SyncSender<(Instant, Cue)>,
    mood: Arc<Mutex<Mood>>,
}

impl Speaker {
    /// `device` は ALSA の名前。`auto` なら、つながっている HDMI の画面。
    pub fn start(device: String, mood: Mood, speech: Speech) -> Self {
        let (cues, inbox) = sync_channel(32);
        let shared = Arc::new(Mutex::new(mood));
        let mood = shared.clone();
        thread::spawn(move || run(&device, &shared, &inbox, &speech));
        Self { cues, mood }
    }

    pub fn set(&self, mood: Mood) {
        *self.mood.lock().unwrap_or_else(|e| e.into_inner()) = mood;
    }

    /// たまっていれば捨てる。画面を待たせない。
    pub fn play(&self, cue: Cue) {
        let _ = self.cues.try_send((Instant::now(), cue));
    }
}

fn run(device: &str, mood: &Mutex<Mood>, inbox: &Receiver<(Instant, Cue)>, speech: &Speech) {
    let mut mixer = Mixer::new(
        std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_secs(),
    );
    let mut first = true;
    loop {
        let name = match device {
            "auto" => screen(Path::new("/proc/asound")),
            name => name.into(),
        };
        let result = open(&name, first).and_then(|mut child| {
            if first {
                log::info!("sound {name}");
            }
            let result = feed(&mut child, &mut mixer, mood, inbox, speech);
            let _ = child.kill();
            let _ = child.wait();
            result
        });
        match result {
            Ok(()) => return,
            // 音が出なくても、島は続ける。同じ知らせで記録を埋めない
            Err(error) if first => log::warn!("no sound from {name}: {error}"),
            Err(_) => {}
        }
        first = false;
        thread::sleep(RETRY);
    }
}

fn open(name: &str, loud: bool) -> std::io::Result<Child> {
    let rate = RATE.to_string();
    let mut command = Command::new("aplay");
    command
        .args(["-q", "-t", "raw", "-f", "S16_LE", "-c", "2", "-r", &rate])
        .args(["--buffer-time=200000", "-D", name, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    if !loud {
        command.stderr(Stdio::null());
    }
    command.spawn()
}

/// パイプにたまる量を減らす。できなければ、おくれるだけなのでそのまま続ける。
fn narrow(pipe: &ChildStdin) {
    if let Err(error) = rustix::pipe::fcntl_setpipe_size(pipe, PIPE) {
        log::warn!("sound will be late: {error}");
    }
}

/// アプリが終わるまで流し続ける。`aplay` が止まったらエラーを返す。
fn feed(
    child: &mut Child,
    mixer: &mut Mixer,
    mood: &Mutex<Mood>,
    inbox: &Receiver<(Instant, Cue)>,
    speech: &Speech,
) -> std::io::Result<()> {
    let mut pipe = child.stdin.take().expect("piped");
    narrow(&pipe);
    let (mut samples, mut bytes) = (vec![], vec![]);
    loop {
        mixer.set(*mood.lock().unwrap_or_else(|e| e.into_inner()));
        loop {
            match inbox.try_recv() {
                Ok((at, cue)) if at.elapsed() < LATE => mixer.play(cue),
                Ok(_) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        samples.clear();
        bytes.clear();
        let frames = RATE as usize / 50;
        // 声は少しずつ渡す。止めたときに、すぐ止まるように
        if mixer.hungry(frames) {
            mixer.talk(speech.active(), &speech.take(frames));
        }
        if !speech.active() && !mixer.hungry(1) {
            mixer.quiet();
        }
        mixer.render(frames, &mut samples);
        bytes.extend(samples.iter().flat_map(|v| v.to_le_bytes()));
        pipe.write_all(&bytes)?;
    }
}

/// 画面のつながっている HDMI の音の出口。なければ、いつもの出口。
fn screen(cards: &Path) -> String {
    let mut found: Vec<String> = fs::read_dir(cards)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|card| {
            let eld = fs::read_to_string(card.path().join("eld#0")).unwrap_or_default();
            let mut names = eld.lines().filter_map(|l| l.strip_prefix("monitor_name"));
            names.any(|name| !name.trim().is_empty())
        })
        .filter_map(|card| fs::read_to_string(card.path().join("id")).ok())
        .map(|id| format!("default:CARD={}", id.trim()))
        .collect();
    found.sort();
    found.into_iter().next().unwrap_or_else(|| "default".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_screen_that_is_plugged_in() {
        let dir = std::env::temp_dir().join(format!("hakoniwa-cards-{}", std::process::id()));
        for (card, id, name) in [("card1", "vc4hdmi0", ""), ("card2", "vc4hdmi1", "TV")] {
            let card = dir.join(card);
            fs::create_dir_all(&card).unwrap();
            fs::write(card.join("id"), format!("{id}\n")).unwrap();
            let eld = format!("monitor_name\t\t{name}\nconnection_type\t\tHDMI\n");
            fs::write(card.join("eld#0"), eld).unwrap();
        }
        assert_eq!(screen(&dir), "default:CARD=vc4hdmi1");
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(screen(&dir), "default");
    }

    #[test]
    fn little_sound_waits_in_the_pipe() {
        let mut child = Command::new("sleep")
            .arg("60")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let pipe = child.stdin.take().unwrap();
        narrow(&pipe);
        let size = rustix::pipe::fcntl_getpipe_size(&pipe).unwrap();
        let _ = child.kill();
        let _ = child.wait();
        // 0.1 秒より短い
        assert!(size * 10 < RATE as usize * 4, "{size}");
    }

    #[test]
    fn no_sound_device_does_not_stop_anything() {
        let speaker = Speaker::start("no-such-device".into(), Mood::default(), Speech::default());
        for _ in 0..100 {
            speaker.play(Cue::Click);
        }
        speaker.set(Mood::default());
    }
}
