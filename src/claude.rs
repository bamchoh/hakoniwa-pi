//! Claude API。ネットの向こうのモデルに、せりふと日記を書いてもらう。
use std::{
    path::Path,
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    thread,
    time::Duration,
};

use anthropic::{
    Client,
    types::messages::{
        EffortLevel, JsonOutputFormat, MessageCreateParams, MessageParam, OutputConfig, StopReason,
    },
};

use serde_json::json;

use crate::talk::Prompt;

/// ふだんのせりふ。短く、回数が多い。
pub const LINES: &str = "claude-haiku-5-5";
/// 日記。1 日に 4 回だけ。
pub const DIARY: &str = "claude-opus-5-6";
/// 返事を待つ時間。だめなら Pi の中のモデルに頼むので、短くする。
const PATIENCE: Duration = Duration::from_secs(12);
/// 考える分も含めた長さの上限。
const MAX_TOKENS: i64 = 2048;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tokens {
    pub input: i64,
    pub output: i64,
}

#[derive(Debug, PartialEq)]
pub struct Reply {
    pub text: String,
    pub model: &'static str,
    pub tokens: Tokens,
}

struct Question {
    prompt: Prompt,
    /// 同じ子が最近話したこと。
    recent: Vec<String>,
}

pub struct Claude {
    ask: Sender<Question>,
    answer: Receiver<Result<Reply, String>>,
}

impl Claude {
    /// `key` はキーを書いたファイル。
    pub fn start(key: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(key).map_err(|e| format!("{}: {e}", key.display()))?;
        let text = text.trim();
        if text.is_empty() {
            return Err(format!("{} is empty", key.display()));
        }
        let client = Client::builder()
            .api_key(text)
            .timeout(PATIENCE)
            .max_retries(0)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self::with(client))
    }

    pub fn with(client: Client) -> Self {
        let (ask, asked) = channel::<Question>();
        let (tell, answer) = channel();
        thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let runtime = match runtime {
                Ok(runtime) => runtime,
                Err(error) => return log::warn!("claude: {error}"),
            };
            for question in asked {
                let reply = runtime.block_on(async {
                    let reply = request(&client, &question);
                    match tokio::time::timeout(PATIENCE, reply).await {
                        Ok(reply) => reply,
                        Err(_) => Err("timed out".into()),
                    }
                });
                if tell.send(reply).is_err() {
                    return;
                }
            }
        });
        Self { ask, answer }
    }

    pub fn ask(&self, prompt: Prompt, recent: Vec<String>) -> bool {
        self.ask.send(Question { prompt, recent }).is_ok()
    }

    /// 返事が届いていれば受け取る。待たない。
    pub fn poll(&self) -> Option<Result<Reply, String>> {
        match self.answer.try_recv() {
            Ok(reply) => Some(reply),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the claude thread stopped".into())),
        }
    }
}

async fn request(client: &Client, question: &Question) -> Result<Reply, String> {
    let Question { prompt, recent } = question;
    let model = if prompt.diary { DIARY } else { LINES };
    let mut system = format!("{}\n{}\n\n書き方の見本:", prompt.system, prompt.rules);
    for (scene, line) in &prompt.examples {
        system += &format!("\n場面: {scene}\n答え: {line}");
    }
    let mut user = prompt.user.clone();
    if !recent.is_empty() {
        user += "\n\n最近話したこと (同じ話や言い回しをくり返さない):";
        for line in recent {
            user += &format!("\n{line}");
        }
    }
    // 考えた過程を本文に書いてしまうことがあるので、答えの形を決める
    let schema = json!({
        "type": "object",
        "properties": {"text": {"type": "string", "description": "せりふか日記の本文だけ"}},
        "required": ["text"],
        "additionalProperties": false,
    });
    let params = MessageCreateParams::new(model, [MessageParam::user(user)], MAX_TOKENS)
        .system(system)
        .output_config(
            OutputConfig::new()
                .effort(EffortLevel::Low)
                .format(JsonOutputFormat::new(schema)),
        );
    let message = client
        .messages()
        .create(params)
        .await
        .map_err(|e| e.to_string())?;
    let tokens = Tokens {
        input: message.usage.input_tokens,
        output: message.usage.output_tokens,
    };
    match message.stop_reason {
        Some(StopReason::Refusal) => return Err("refused".into()),
        Some(StopReason::MaxTokens) => return Err("cut off".into()),
        _ => {}
    }
    let answer: serde_json::Value =
        serde_json::from_str(&message.text()).map_err(|e| format!("odd reply: {e}"))?;
    let text = answer["text"].as_str().unwrap_or("").trim().to_string();
    if text.is_empty() {
        return Err("no text in the reply".into());
    }
    Ok(Reply {
        text,
        model,
        tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use anthropic::{transport::mock::MockHttpClient, types::messages::Message};
    use std::time::Instant;

    fn prompt(diary: bool) -> Prompt {
        Prompt {
            system: "あなたはくま。".into(),
            examples: vec![("朝。".into(), "ねむいだも。".into())],
            user: "昼。".into(),
            grammar: String::new(),
            rules: "短く。".into(),
            diary,
        }
    }

    fn wait(claude: &Claude) -> Result<Reply, String> {
        let start = Instant::now();
        loop {
            if let Some(reply) = claude.poll() {
                return reply;
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn asks_with_the_scene_the_rules_and_what_was_said() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock(r#"{"text":"いい天気だも。"}"#));
        let claude = Claude::with(api.client());
        assert!(claude.ask(prompt(false), vec!["おなかがすいただも。".into()]));
        let reply = wait(&claude).unwrap();
        assert_eq!(
            (reply.text.as_str(), reply.model),
            ("いい天気だも。", LINES)
        );
        let body = api.requests()[0].json();
        assert_eq!(body["model"], LINES);
        assert_eq!(body["output_config"]["effort"], "low");
        assert_eq!(body["temperature"], json!(null));
        // 考えた過程が本文に混ざらないように、答えの形を決める
        let format = &body["output_config"]["format"];
        assert_eq!(format["type"], "json_schema");
        assert_eq!(format["schema"]["required"], json!(["text"]));
        let system = body["system"].to_string();
        for part in ["あなたはくま。", "短く。", "ねむいだも。"] {
            assert!(system.contains(part), "{part}");
        }
        let messages = body["messages"].to_string();
        assert!(messages.contains("昼。") && messages.contains("おなかがすいただも。"));
    }

    #[test]
    fn diaries_use_the_better_model() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock(r#"{"text":"畑を見ただも。"}"#));
        let claude = Claude::with(api.client());
        assert!(claude.ask(prompt(true), vec![]));
        assert_eq!(wait(&claude).unwrap().model, DIARY);
        assert_eq!(api.requests()[0].json()["model"], DIARY);
    }

    #[test]
    fn errors_come_back_and_the_next_one_works() {
        let api = MockHttpClient::new();
        let error = json!({"type": "error", "error": {"type": "invalid_request_error", "message": "credit"}});
        api.push_json(400, error.to_string());
        api.push_message(Message::mock(r#"{"text":"ただいまだも。"}"#));
        let claude = Claude::with(api.client());
        assert!(claude.ask(prompt(false), vec![]));
        assert!(wait(&claude).is_err());
        assert!(claude.ask(prompt(false), vec![]));
        assert_eq!(wait(&claude).unwrap().text, "ただいまだも。");
    }

    #[test]
    fn a_reply_in_another_shape_is_an_error() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock("いい天気だも。"));
        let claude = Claude::with(api.client());
        assert!(claude.ask(prompt(false), vec![]));
        assert!(wait(&claude).is_err());
    }

    #[test]
    fn a_missing_or_empty_key_is_an_error() {
        assert!(Claude::start(Path::new("/nonexistent")).is_err());
        assert!(Claude::start(Path::new("/dev/null")).is_err());
    }
}
