//! 小さな島で動物たちがのんびり暮らす、眺めるアプリの部品。
pub mod app;
pub mod bug;
pub mod card;
pub mod chara;
pub mod chat;
pub mod claude;
pub mod costume;
pub mod damage;
pub mod decor;
pub mod face;
pub mod fps;
pub mod garden;
pub mod island;
pub mod llm;
pub mod log;
pub mod memory;
pub mod news;
pub mod paint;
pub mod play;
pub mod reader;
pub mod scene;
pub mod season;
pub mod shell;
pub mod sky;
pub mod sound;
pub mod speaker;
pub mod talk;
pub mod tunes;
pub mod villager;
pub mod visit;
pub mod voice;
pub mod world;

/// 自分のログは info から、ライブラリは warn から出す。
pub fn init_log() {
    let default = env_logger::Env::default().default_filter_or("warn,hakoniwa=info");
    env_logger::Builder::from_env(default).init();
}
