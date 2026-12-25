//! はこにわの Web 版。島の様子は日本時間だけで決まるので、だれがいつ開いても同じ島になる。
pub mod app;
pub mod bug;
pub mod card;
pub mod chara;
pub mod chat;
pub mod costume;
pub mod decor;
pub mod face;
pub mod garden;
pub mod island;
pub mod memory;
pub mod paint;
pub mod play;
pub mod scene;
pub mod season;
pub mod sound;
pub mod talk;
pub mod tunes;
pub mod villager;
pub mod visit;
pub mod world;

use app::App;
use paint::{EPOCH, Painter};
use sound::Mixer;
use std::cell::RefCell;
use villager::Who;

struct Web {
    app: App,
    painter: Painter,
    mixer: Mixer,
    pcm: Vec<i16>,
    /// JavaScript とやりとりする文字。
    text: Vec<u8>,
}

thread_local! {
    static WEB: RefCell<Option<Web>> = const { RefCell::new(None) };
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
}

fn web<R>(f: impl FnOnce(&mut Web) -> R) -> R {
    WEB.with_borrow_mut(|w| f(w.as_mut().expect("started")))
}

/// `len` バイトの入力を書く場所。
#[unsafe(no_mangle)]
pub extern "C" fn input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|i| {
        i.resize(len, 0);
        i.as_mut_ptr()
    })
}

/// 入力した控え (JSON) から、その日の朝 3 時の島を始める。長さ 0 なら、新しい島。
#[unsafe(no_mangle)]
pub extern "C" fn start(day: i32) {
    let app = INPUT.with_borrow(|i| App::restore(day, i));
    WEB.set(Some(Web {
        app,
        painter: Painter::default(),
        mixer: Mixer::new(u64::from(day as u32)),
        pcm: vec![],
        text: vec![],
    }));
}

/// `tick` (1970 年からの 0.1 秒の数) へ、多くても `most` 回進める。残りの回数を返す。
#[unsafe(no_mangle)]
pub extern "C" fn advance(tick: f64, most: u32) -> f64 {
    web(|w| {
        let left = w.app.advance(tick as i64, most);
        for cue in w.app.heard_cues() {
            if left == 0 {
                w.mixer.play(cue);
            }
        }
        left as f64
    })
}

/// 絵の命令を作る。`part` は前の 0.1 秒からの進み具合 (0〜1)。
#[unsafe(no_mangle)]
pub extern "C" fn draw(part: f32) -> usize {
    web(|w| {
        w.painter.begin();
        w.app.draw(part, &mut w.painter);
        w.painter.ops.len()
    })
}

/// 住人 1 匹の顔の絵。中心は (100, 100)。
#[unsafe(no_mangle)]
pub extern "C" fn portrait(who: usize) -> usize {
    web(|w| {
        w.painter.begin();
        w.app.portrait(Who::ALL[who], &mut w.painter);
        w.painter.ops.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ops() -> *const u32 {
    web(|w| w.painter.ops.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn texts() -> *const u8 {
    web(|w| w.painter.text.as_ptr())
}

/// 描き置きをすべて作り直させる。
#[unsafe(no_mangle)]
pub extern "C" fn rescale() {
    EPOCH.set(EPOCH.get() + 1);
}

/// 押した所の住人。いなければ -1。
#[unsafe(no_mangle)]
pub extern "C" fn hit(x: f32, y: f32) -> i32 {
    web(|w| chara::hit(&w.app.world, x, y).map_or(-1, |who| who as i32))
}

/// 画面に出す様子を JSON にする。
#[unsafe(no_mangle)]
pub extern "C" fn status() -> usize {
    web(|w| {
        w.text = w.app.status().into_bytes();
        w.text.len()
    })
}

/// 今日の朝 3 時の控えを JSON にする。
#[unsafe(no_mangle)]
pub extern "C" fn checkpoint() -> usize {
    web(|w| {
        w.text = w.app.checkpoint();
        w.text.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn text() -> *const u8 {
    web(|w| w.text.as_ptr())
}

/// 左右交互の音を `frames` 組作る (32000Hz)。
#[unsafe(no_mangle)]
pub extern "C" fn sound(frames: usize) -> *const i16 {
    web(|w| {
        w.pcm.clear();
        w.mixer.set(w.app.mood());
        w.mixer.render(frames, &mut w.pcm);
        w.pcm.as_ptr()
    })
}
