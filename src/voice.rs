//! だれに書いてもらうか。まず Claude、だめなら Pi の中のモデル。
use std::{
    collections::VecDeque,
    path::Path,
    time::{Duration, Instant},
};

use crate::{
    claude::Claude,
    llm::Llm,
    talk::{BEST_CHAT, Prompt},
};

/// 1 日に Claude へ頼む回数の上限。ふだんは 700 回ほど。
const DAILY: u32 = 1000;
/// 会話の何回に 1 回を、いちばん上手なモデルに頼むか。朝のうちに使い切らないようにする。
const EVERY: u32 = 5;
/// それを 1 日に何回までにするか。
const BEST: u32 = 20;
/// Claude がだめだったら、しばらく Pi の中のモデルだけを使う。
const REST: Duration = Duration::from_secs(300);
/// 同じことを言わないように、覚えておくせりふの数。
const RECENT: usize = 6;

pub struct Voice {
    claude: Option<Claude>,
    llm: Llm,
    /// Claude に頼んでいること。
    waiting: Option<(usize, Prompt)>,
    resting: Option<Instant>,
    /// 今日の日付と、頼んだ回数。
    asked: (i32, u32),
    /// 今日、会話を頼んだ回数。
    chats: u32,
    /// 最近のせりふ。最後の 1 つは会話の分。
    recent: [VecDeque<String>; 5],
}

impl Voice {
    pub fn start(key: Option<&Path>, llm: Option<&Path>) -> Self {
        let claude = key.and_then(|key| {
            Claude::start(key)
                .map_err(|error| log::warn!("no claude: {error}"))
                .ok()
        });
        Self::with(claude, Llm::start(llm))
    }

    pub fn with(claude: Option<Claude>, llm: Llm) -> Self {
        Self {
            claude,
            llm,
            waiting: None,
            resting: None,
            asked: (0, 0),
            chats: 0,
            recent: Default::default(),
        }
    }

    /// 頼む。`slot` はキャラごとの番号、`day` は今日。
    pub fn ask(&mut self, slot: usize, mut prompt: Prompt, day: i32) -> bool {
        if self.waiting.is_some() {
            return false;
        }
        if self.asked.0 != day {
            (self.asked, self.chats) = ((day, 0), 0);
        }
        let rested = self.resting.is_none_or(|t| t.elapsed() >= REST);
        if let Some(claude) = &self.claude
            && rested
            && self.asked.1 < DAILY
            && !self.llm.busy()
        {
            if prompt.cast.is_some() {
                if self.chats.is_multiple_of(EVERY) && self.chats / EVERY < BEST {
                    prompt.model = BEST_CHAT;
                }
                self.chats += 1;
            }
            let recent = self.recent[shelf(slot, &prompt)].iter().cloned().collect();
            if claude.ask(prompt.clone(), recent) {
                self.asked.1 += 1;
                self.waiting = Some((slot, prompt));
                return true;
            }
        }
        self.ask_llm(slot, prompt)
    }

    /// 会話の台本は、Pi の中のモデルには難しいので頼まない。
    fn ask_llm(&mut self, slot: usize, prompt: Prompt) -> bool {
        prompt.cast.is_none() && self.llm.ask(slot, prompt)
    }

    /// 返事が届いていれば受け取る。待たない。
    pub fn poll(&mut self) -> Option<Result<String, String>> {
        let Some(claude) = self.claude.as_ref().filter(|_| self.waiting.is_some()) else {
            return self.llm.poll();
        };
        let reply = claude.poll()?;
        let (slot, prompt) = self.waiting.take()?;
        match reply {
            Ok(reply) => {
                self.resting = None;
                let (input, output) = (reply.tokens.input, reply.tokens.output);
                log::info!("claude model={} in={input} out={output}", reply.model);
                if !prompt.diary {
                    let recent = &mut self.recent[shelf(slot, &prompt)];
                    recent.push_back(reply.text.clone());
                    if recent.len() > RECENT {
                        recent.pop_front();
                    }
                }
                Some(Ok(reply.text))
            }
            Err(error) => {
                log::warn!("claude: {error}");
                self.resting = Some(Instant::now());
                // 代わりに頼めたら、その返事を待つ
                if self.ask_llm(slot, prompt) {
                    None
                } else {
                    Some(Err(error))
                }
            }
        }
    }
}

fn shelf(slot: usize, prompt: &Prompt) -> usize {
    if prompt.cast.is_some() { 4 } else { slot }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{talk::CHAT, villager::Who};
    use anthropic::{transport::mock::MockHttpClient, types::messages::Message};
    use std::thread;

    fn prompt() -> Prompt {
        Prompt {
            system: "s".into(),
            examples: vec![],
            user: "u".into(),
            grammar: String::new(),
            rules: String::new(),
            diary: false,
            cast: None,
            model: crate::talk::LINES,
        }
    }

    fn voice(api: &MockHttpClient) -> Voice {
        Voice::with(Some(Claude::with(api.client())), Llm::start(None))
    }

    fn wait(voice: &mut Voice) -> Result<String, String> {
        for _ in 0..1000 {
            if let Some(answer) = voice.poll() {
                return answer;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("no answer");
    }

    #[test]
    fn claude_answers_and_is_told_what_was_said() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock(r#"{"text":"一つめだよ。"}"#));
        api.push_message(Message::mock(r#"{"text":"二つめだよ。"}"#));
        let mut v = voice(&api);
        assert!(v.ask(1, prompt(), 5));
        assert!(!v.ask(2, prompt(), 5), "one at a time");
        assert_eq!(wait(&mut v).as_deref(), Ok("一つめだよ。"));
        assert!(v.ask(1, prompt(), 5));
        assert_eq!(wait(&mut v).as_deref(), Ok("二つめだよ。"));
        assert!(
            api.requests()[1].json()["messages"]
                .to_string()
                .contains("一つめだよ。")
        );
    }

    #[test]
    fn after_a_failure_claude_rests() {
        let api = MockHttpClient::new();
        api.push_json(400, "{}");
        let mut v = voice(&api);
        assert!(v.ask(0, prompt(), 5));
        assert!(wait(&mut v).is_err());
        assert!(!v.ask(0, prompt(), 5), "no local model here");
        assert_eq!(api.requests().len(), 1);
        v.resting = Instant::now().checked_sub(REST);
        api.push_message(Message::mock(r#"{"text":"ただいまだよ。"}"#));
        assert!(v.ask(0, prompt(), 5));
        assert_eq!(wait(&mut v).as_deref(), Ok("ただいまだよ。"));
    }

    #[test]
    fn stops_at_the_daily_limit_until_tomorrow() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock(r#"{"text":"あしただよ。"}"#));
        let mut v = voice(&api);
        v.asked = (5, DAILY);
        assert!(!v.ask(0, prompt(), 5));
        assert!(v.ask(0, prompt(), 6));
        assert!(wait(&mut v).is_ok());
    }

    #[test]
    fn the_best_writer_is_asked_now_and_then_up_to_a_limit() {
        let api = MockHttpClient::new();
        let mut v = voice(&api);
        let chat = Prompt {
            cast: Some([Who::Sora, Who::Nami]),
            model: CHAT,
            ..prompt()
        };
        let lines = r#"{"lines":[{"who":"そら","text":"やあ。"}]}"#;
        let ask = |v: &mut Voice, day| {
            api.push_message(Message::mock(lines));
            assert!(v.ask(1, chat.clone(), day));
            assert!(wait(v).is_ok());
            api.requests().last().unwrap().json()["model"] == BEST_CHAT
        };
        let day: Vec<bool> = (0..130).map(|_| ask(&mut v, 5)).collect();
        assert_eq!(day.iter().filter(|best| **best).count(), 20);
        assert_eq!(day[..6], [true, false, false, false, false, true]);
        assert!(!day[100]);
        assert!(ask(&mut v, 6), "次の日は、また頼める");
    }

    #[test]
    fn a_failed_conversation_is_not_given_to_the_local_model() {
        let api = MockHttpClient::new();
        api.push_json(400, "{}");
        // つながらない先でも、頼めば真になる
        let mut v = Voice::with(Some(Claude::with(api.client())), Llm::connect(9));
        let chat = Prompt {
            cast: Some([Who::Sora, Who::Nami]),
            ..prompt()
        };
        assert!(v.ask(1, chat.clone(), 5));
        assert!(wait(&mut v).is_err());
        assert!(!v.ask(1, chat, 5));
        assert!(v.ask(1, prompt(), 5));
    }

    #[test]
    fn the_local_model_takes_over() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let (mut got, mut buffer) = (vec![], [0; 4096]);
            while !String::from_utf8_lossy(&got).contains("max_tokens") {
                let n = socket.read(&mut buffer).unwrap();
                got.extend_from_slice(&buffer[..n]);
            }
            let body = r#"{"choices":[{"message":{"content":"るすばんだよ。"}}]}"#;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            socket.write_all((head + body).as_bytes()).unwrap();
        });
        let api = MockHttpClient::new();
        api.push_json(400, "{}");
        let mut v = Voice::with(Some(Claude::with(api.client())), Llm::connect(port));
        assert!(v.ask(0, prompt(), 5));
        assert_eq!(wait(&mut v).as_deref(), Ok("るすばんだよ。"));
    }
}
