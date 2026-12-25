//! 小さな言語モデル。llama-server を子として動かし、この機械の中だけでやりとりする。
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::talk::Prompt;

const PORT: u16 = 8137;
/// 返事を待つ時間。考えるしぐさ (45 秒) より短くする。
const PATIENCE: Duration = Duration::from_secs(40);
/// 続けてこの回数だめなら、立て直す。
const FAILURES: u32 = 3;

/// 熱いときは休む。`resting` は今休んでいるか。
pub fn may_work(resting: bool, celsius: f32) -> bool {
    celsius < if resting { 72. } else { 75. }
}

fn temperature() -> Option<f32> {
    let text = fs::read_to_string("/sys/class/thermal/thermal_zone0/temp").ok()?;
    Some(text.trim().parse::<f32>().ok()? / 1000.)
}

struct Server {
    program: PathBuf,
    model: PathBuf,
    child: Option<Child>,
    started: Instant,
}

impl Server {
    fn find(dir: &Path) -> Result<Self, String> {
        let program = dir.join("llama-server");
        if !program.is_file() {
            return Err(format!("{} not found", program.display()));
        }
        let files = fs::read_dir(dir).map_err(|e| e.to_string())?;
        let mut model = files
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == "gguf"))
            .collect::<Vec<_>>();
        model.sort();
        if model.len() > 1 {
            log::warn!("several models in {}", dir.display());
        }
        let model = model.pop();
        let model = model.ok_or_else(|| format!("no .gguf model in {}", dir.display()))?;
        let mut server = Self {
            program,
            model,
            child: None,
            started: Instant::now(),
        };
        server.launch();
        Ok(server)
    }

    fn launch(&mut self) {
        log::info!("model={}", self.model.display());
        // 画面の動きを妨げないように、優先度を下げて 2 スレッドだけ使う。
        // アプリが突然終わっても残らないように、一緒に終わらせる
        let child = Command::new("setpriv")
            .args(["--pdeathsig", "KILL", "nice", "-n", "10"])
            .arg(&self.program)
            .arg("-m")
            .arg(&self.model)
            .args(["-t", "2", "-c", "2048", "-np", "4", "--jinja"])
            .args(["--host", "127.0.0.1", "--port", &PORT.to_string()])
            .env(
                "LD_LIBRARY_PATH",
                self.program.parent().unwrap_or(Path::new(".")),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        self.started = Instant::now();
        self.child = child
            .map_err(|e| log::warn!("cannot start the model: {e}"))
            .ok();
    }

    /// 終わっていれば、1 分以上あけて立て直す。
    fn revive(&mut self) {
        let running = matches!(self.child.as_mut().map(Child::try_wait), Some(Ok(None)));
        if !running && self.started.elapsed() > Duration::from_secs(60) {
            log::warn!("restarting the model");
            self.launch();
        }
    }
}

impl Server {
    fn stop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Link {
    ask: Sender<(usize, Prompt)>,
    answer: Receiver<Result<String, String>>,
}

pub struct Llm {
    server: Option<Server>,
    link: Option<Link>,
    busy: bool,
    resting: bool,
    /// 続けて失敗した回数。
    failures: u32,
}

impl Llm {
    /// `dir` にある llama-server とモデルを使う。なければ、頼めない状態になる。
    pub fn start(dir: Option<&Path>) -> Self {
        let server = dir.and_then(|dir| {
            Server::find(dir)
                .map_err(|error| log::warn!("no model, using prepared lines: {error}"))
                .ok()
        });
        match server {
            Some(server) => Self {
                server: Some(server),
                ..Self::connect(PORT)
            },
            None => Self {
                server: None,
                link: None,
                busy: false,
                resting: false,
                failures: 0,
            },
        }
    }

    /// すでに動いているものにつなぐ。
    pub fn connect(port: u16) -> Self {
        let (ask, asked) = channel::<(usize, Prompt)>();
        let (tell, answer) = channel();
        thread::spawn(move || {
            for (slot, prompt) in asked {
                if tell.send(request(port, slot, &prompt)).is_err() {
                    return;
                }
            }
        });
        Self {
            server: None,
            link: Some(Link { ask, answer }),
            busy: false,
            resting: false,
            failures: 0,
        }
    }

    /// 頼む。忙しい、熱い、モデルがないなら `false`。
    ///
    /// `slot` をキャラごとに分けると、毎回同じ前置きを読み直さずに済む。
    pub fn ask(&mut self, slot: usize, prompt: Prompt) -> bool {
        let Some(link) = &self.link else { return false };
        if let Some(server) = &mut self.server {
            if let Some(celsius) = temperature() {
                self.resting = !may_work(self.resting, celsius);
            }
            server.revive();
        }
        if self.busy || self.resting {
            return false;
        }
        self.busy = link.ask.send((slot, prompt)).is_ok();
        self.busy
    }

    pub fn busy(&self) -> bool {
        self.busy
    }

    /// 返事が届いていれば受け取る。待たない。
    pub fn poll(&mut self) -> Option<Result<String, String>> {
        let answer = match self.link.as_ref()?.answer.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                self.link = None;
                Err("the model thread stopped".into())
            }
        };
        self.busy = false;
        self.failures = if answer.is_ok() { 0 } else { self.failures + 1 };
        if self.failures >= FAILURES
            && let Some(server) = &mut self.server
        {
            // 動いていても答えないので、次に頼むときに立て直す
            self.failures = 0;
            server.stop();
        }
        Some(answer)
    }
}

fn request(port: u16, slot: usize, prompt: &Prompt) -> Result<String, String> {
    let message = |role: &str, text: &str| json!({"role": role, "content": text});
    let mut messages = vec![message("system", &prompt.system)];
    for (question, answer) in &prompt.examples {
        messages.push(message("user", question));
        messages.push(message("assistant", answer));
    }
    messages.push(message("user", &prompt.user));
    let body = json!({
        "messages": messages,
        "grammar": prompt.grammar,
        "max_tokens": 80,
        "temperature": 0.7,
        "id_slot": slot,
        "cache_prompt": true,
    });
    let mut reply = ureq::post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .config()
        .timeout_global(Some(PATIENCE))
        .build()
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let text = reply
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let content = value["choices"][0]["message"]["content"].as_str();
    content
        .map(str::to_string)
        .ok_or_else(|| "no text in the reply".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    fn prompt() -> Prompt {
        Prompt {
            system: "s".into(),
            examples: vec![("q".into(), "a".into())],
            user: "u".into(),
            grammar: "root ::= \"a\"".into(),
            rules: String::new(),
            diary: false,
            cast: None,
            model: "",
        }
    }

    /// 1 回だけ答える偽のサーバー。`None` なら答えずに切る。
    fn serve(listener: TcpListener, delay: u64, reply: Option<&'static str>) {
        thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut got = vec![];
            let mut buffer = [0; 4096];
            while !String::from_utf8_lossy(&got).contains("max_tokens") {
                let n = socket.read(&mut buffer).unwrap();
                got.extend_from_slice(&buffer[..n]);
            }
            thread::sleep(Duration::from_millis(delay));
            if let Some(text) = reply {
                let body = json!({"choices": [{"message": {"content": text}}]}).to_string();
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                socket.write_all((head + &body).as_bytes()).unwrap();
            }
        });
    }

    fn wait(llm: &mut Llm) -> Result<String, String> {
        let start = Instant::now();
        loop {
            if let Some(answer) = llm.poll() {
                return answer;
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn returns_the_reply_without_blocking() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut llm = Llm::connect(listener.local_addr().unwrap().port());
        serve(listener, 300, Some("いい天気だも。"));
        assert!(llm.ask(0, prompt()));
        let start = Instant::now();
        assert_eq!(llm.poll(), None);
        assert!(start.elapsed() < Duration::from_millis(50));
        // 答えが来るまで、次は頼めない
        assert!(!llm.ask(1, prompt()));
        assert_eq!(wait(&mut llm).as_deref(), Ok("いい天気だも。"));
    }

    #[test]
    fn dead_server_is_an_error_then_recovers() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut llm = Llm::connect(address.port());
        serve(listener, 0, None);
        assert!(llm.ask(0, prompt()));
        assert!(wait(&mut llm).is_err());
        assert!(llm.ask(0, prompt()));
        assert!(wait(&mut llm).is_err());
        serve(
            TcpListener::bind(address).unwrap(),
            0,
            Some("ただいまだよ。"),
        );
        assert!(llm.ask(0, prompt()));
        assert_eq!(wait(&mut llm).as_deref(), Ok("ただいまだよ。"));
    }

    #[test]
    fn missing_model_never_asks() {
        for dir in [None, Some(Path::new("/nonexistent"))] {
            let mut llm = Llm::start(dir);
            assert!(!llm.ask(0, prompt()));
            assert_eq!(llm.poll(), None);
        }
    }

    #[test]
    fn rests_when_hot() {
        assert!(may_work(false, 74.9));
        assert!(!may_work(false, 75.));
        assert!(!may_work(true, 73.));
        assert!(may_work(true, 71.9));
    }
}
