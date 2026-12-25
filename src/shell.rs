//! 全画面の窓。入力を渡し、変わった範囲だけを画面へ写し、かかった時間を記録する。
use std::{
    num::NonZeroU32,
    path::Path,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use raden::{Image, PipelineRuntime, PixelFormat};
use softbuffer::Surface;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle},
    keyboard::{Key, NamedKey},
    window::{Fullscreen, Window, WindowId},
};

use crate::{
    damage::DamageLog,
    fps::FpsCounter,
    paint::{Fonts, Painter, PixelBox, Rect, fit},
};

/// 入力。位置は 1920×1080 の座標。
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Key(String),
    Click(f32, f32),
    Move(f32, f32),
}

pub trait Screen {
    /// ログに出す名前。
    fn name(&self) -> &str;
    /// `false` を返すと終了する。
    fn input(&mut self, input: Input) -> bool;
    /// 前のフレームの絵の上に描き、変わった範囲を返す。`full` なら全面を描き直す。
    fn draw(&mut self, now: Instant, full: bool, p: &mut Painter) -> Vec<Rect>;
    /// 画面が消えていて描けないとき、1 秒ごとに呼ばれる。
    fn idle(&mut self, _now: Instant) {}
    /// 窓を閉じた後に 1 度だけ呼ばれる。
    fn close(&mut self) {}
}

type Error = Box<dyn std::error::Error>;

struct View {
    window: Rc<Window>,
    surface: Surface<OwnedDisplayHandle, Rc<Window>>,
    image: Image,
    full: bool,
    damage: DamageLog,
}

struct Shell<S> {
    screen: S,
    fonts: Fonts,
    rt: PipelineRuntime,
    view: Option<View>,
    pointer: (f32, f32),
    cursor: Cursor,
    fps: FpsCounter,
    draw_time: Duration,
    copy_time: Duration,
    frames: u32,
    failed: bool,
    max_fps: u32,
    /// 次に描く時刻。
    due: Option<Instant>,
    /// 最後に描いたか、`idle` を呼んだ時刻。
    alive: Instant,
    /// 終了の合図 (SIGTERM) が届いた。
    stop: Arc<AtomicBool>,
    /// 速さをログに出す間隔。
    report: Duration,
    reported: Instant,
}

/// 窓を開いて動かし続ける。終わるとプロセスを終了する。
pub fn run(screen: impl Screen, max_fps: u32) -> ! {
    let code = match start(screen, max_fps) {
        Ok(false) => 0,
        Ok(true) => 1,
        Err(error) => {
            log::error!("{error}");
            1
        }
    };
    std::process::exit(code)
}

fn start(screen: impl Screen, max_fps: u32) -> Result<bool, Error> {
    let mut shell = Shell {
        screen,
        fonts: Fonts::load()?,
        rt: PipelineRuntime::new(),
        view: None,
        pointer: (0., 0.),
        cursor: Cursor::new(Instant::now()),
        fps: FpsCounter::new(Instant::now()),
        draw_time: Duration::ZERO,
        copy_time: Duration::ZERO,
        frames: 0,
        failed: false,
        max_fps,
        due: None,
        alive: Instant::now(),
        stop: Arc::default(),
        report: Duration::from_secs(if std::env::var_os("HAKONIWA_FPS").is_some() {
            0
        } else {
            600
        }),
        reported: Instant::now(),
    };
    stop_on_signals(&shell.stop)?;
    let result = EventLoop::new()?.run_app(&mut shell);
    shell.screen.close();
    result?;
    Ok(shell.failed)
}

/// 終了の合図で `stop` を立てる。
///
/// Pi を再起動すると、SIGTERM のすぐ後に SIGHUP も届く。受けないと、記憶を保存する前に落ちる。
fn stop_on_signals(stop: &Arc<AtomicBool>) -> std::io::Result<()> {
    use signal_hook::consts::{SIGHUP, SIGTERM};
    for signal in [SIGTERM, SIGHUP] {
        signal_hook::flag::register(signal, stop.clone())?;
    }
    Ok(())
}

/// 窓を開かずに 1 枚描き、BMP に保存する。
pub fn snapshot(mut screen: impl Screen, path: &Path) -> Result<(), Error> {
    let fonts = Fonts::load()?;
    let mut image = Image::new(1920, 1080, PixelFormat::Prgb32);
    let mut rt = PipelineRuntime::new();
    screen.draw(
        Instant::now(),
        true,
        &mut Painter::new(&mut image, &mut rt, &fonts),
    );
    Ok(image.write_to_file(path)?)
}

/// `max_fps` を超えないように、次の描画まで待つ時間。
fn frame_delay(spent: Duration, max_fps: u32) -> Duration {
    (Duration::from_secs(1) / max_fps).saturating_sub(spent)
}

/// 画面の画素を 1920×1080 の座標に直す。`Painter` の置き方と揃える。
pub fn to_design(x: f32, y: f32, width: f32, height: f32) -> (f32, f32) {
    let (s, ox, oy) = fit(width, height);
    ((x - ox.round()) / s, (y - oy.round()) / s)
}

/// 動かさずにいると隠れるマウスカーソル。
struct Cursor {
    moved: Instant,
    shown: bool,
}

impl Cursor {
    /// この間動かなければ隠す。
    const REST: Duration = Duration::from_secs(3);

    fn new(now: Instant) -> Self {
        Self {
            moved: now,
            shown: true,
        }
    }

    /// 動いた。出し直すなら `true` を返す。
    fn wake(&mut self, now: Instant) -> bool {
        self.moved = now;
        !std::mem::replace(&mut self.shown, true)
    }

    /// 隠すときになったら、1 度だけ `true` を返す。
    fn rest(&mut self, now: Instant) -> bool {
        let hide = self.shown && now >= self.moved + Self::REST;
        self.shown &= !hide;
        hide
    }
}

impl<S: Screen> Shell<S> {
    fn open(&mut self, events: &ActiveEventLoop) -> Result<(), Error> {
        let attributes = Window::default_attributes()
            .with_title("はこにわ")
            .with_fullscreen(Some(Fullscreen::Borderless(None)));
        let window = Rc::new(events.create_window(attributes)?);
        let context = softbuffer::Context::new(events.owned_display_handle())?;
        let surface = Surface::new(&context, window.clone())?;
        self.view = Some(View {
            window,
            surface,
            image: Image::new(1, 1, PixelFormat::Prgb32),
            full: true,
            damage: DamageLog::default(),
        });
        self.frame()
    }

    fn frame(&mut self) -> Result<(), Error> {
        let Some(view) = &mut self.view else {
            return Ok(());
        };
        let PhysicalSize { width, height } = view.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
            return Ok(());
        };
        if (view.image.width(), view.image.height()) != (width, height) {
            log::info!("size={width}x{height}");
            view.surface.resize(w, h)?;
            view.image = Image::new(width, height, PixelFormat::Prgb32);
            view.damage = DamageLog::default();
            view.full = true;
        }

        let started = Instant::now();
        self.alive = started;
        let mut painter = Painter::new(&mut view.image, &mut self.rt, &self.fonts);
        let changed = self.screen.draw(started, view.full, &mut painter);
        let everything = PixelBox {
            x0: 0,
            y0: 0,
            x1: width as i32,
            y1: height as i32,
        };
        let drawn = Instant::now();

        let mut buffer = view.surface.buffer_mut()?;
        let waited = Instant::now();
        if view.full {
            view.damage = DamageLog::default();
        }
        view.damage.push(changed);
        let areas = match view.damage.since(buffer.age()) {
            Some(changed) if !view.full => {
                let painter = Painter::new(&mut view.image, &mut self.rt, &self.fonts);
                let areas = changed
                    .into_iter()
                    .map(|r| painter.pixels(r).intersect(everything));
                areas.filter(|a| !a.is_empty()).collect()
            }
            _ => vec![everything],
        };
        copy(&view.image, &mut buffer, &areas);
        view.full = false;
        // 何も変わらなくても 1 画素は出し、次の描画の合図を受け取る
        let mut damage: Vec<_> = areas.iter().map(|a| area(*a)).collect();
        if damage.is_empty() {
            damage.push(area(PixelBox {
                x0: 0,
                y0: 0,
                x1: 1,
                y1: 1,
            }));
        }
        view.window.pre_present_notify();
        buffer.present_with_damage(&damage)?;
        self.due = Some(Instant::now() + frame_delay(started.elapsed(), self.max_fps));

        self.draw_time += drawn - started;
        self.copy_time += waited.elapsed();
        self.frames += 1;
        if let Some(fps) = self.fps.tick(Instant::now()) {
            let ms = |t: Duration| t.as_secs_f64() * 1000. / f64::from(self.frames);
            if self.reported.elapsed() >= self.report {
                self.reported = Instant::now();
                log::info!(
                    "fps stage={} value={fps:.1} draw_ms={:.2} copy_ms={:.2}",
                    self.screen.name(),
                    ms(self.draw_time),
                    ms(self.copy_time)
                );
            }
            (self.draw_time, self.copy_time, self.frames) = Default::default();
        }
        Ok(())
    }

    fn check(&mut self, events: &ActiveEventLoop, result: Result<(), Error>) {
        if let Err(error) = result {
            // 画面を出せないまま残らず、kiosk 側が再起動できるように終了する
            log::error!("display failed: {error}");
            self.failed = true;
            events.exit();
        }
    }
}

fn area(a: PixelBox) -> softbuffer::Rect {
    let size = |v: i32| NonZeroU32::new(v.max(1) as u32).unwrap();
    softbuffer::Rect {
        x: a.x0 as u32,
        y: a.y0 as u32,
        width: size(a.x1 - a.x0),
        height: size(a.y1 - a.y0),
    }
}

/// 描いた絵の一部を表示用のバッファへ写す。画素はどちらも 0x??RRGGBB。
pub fn copy(image: &Image, buffer: &mut [u32], areas: &[PixelBox]) {
    let width = image.width() as usize;
    let data = image.data();
    for a in areas {
        for y in a.y0 as usize..a.y1 as usize {
            let row = y * width + a.x0 as usize..y * width + a.x1 as usize;
            let source = &data[row.start * 4..row.end * 4];
            for (out, pixel) in buffer[row].iter_mut().zip(source.as_chunks::<4>().0) {
                *out = u32::from_le_bytes(*pixel);
            }
        }
    }
}

impl<S: Screen> ApplicationHandler for Shell<S> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.view.is_none() {
            let result = self.open(events);
            self.check(events, result);
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.stop.load(Ordering::Relaxed) {
            return events.exit();
        }
        let now = Instant::now();
        if self.due.is_some_and(|due| due <= now) {
            self.due = None;
            if let Some(view) = &self.view {
                view.window.request_redraw();
            }
        }
        if self.cursor.rest(now)
            && let Some(view) = &self.view
        {
            view.window.set_cursor_visible(false);
        }
        // 描く合図が来ないのは、画面が消えているとき
        let second = Duration::from_secs(1);
        if now >= self.alive + second {
            self.alive = now;
            self.screen.idle(now);
        }
        let next = self.due.unwrap_or(self.alive + second);
        events.set_control_flow(ControlFlow::WaitUntil(next));
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let input = match event {
            WindowEvent::CloseRequested => return events.exit(),
            WindowEvent::RedrawRequested => {
                let result = self.frame();
                return self.check(events, result);
            }
            WindowEvent::Resized(_) => {
                if let Some(view) = &self.view {
                    view.window.request_redraw();
                }
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let Some(view) = &self.view else { return };
                if self.cursor.wake(Instant::now()) {
                    view.window.set_cursor_visible(true);
                }
                let size = view.window.inner_size();
                let (w, h) = (size.width.max(1) as f32, size.height.max(1) as f32);
                self.pointer = to_design(position.x as f32, position.y as f32, w, h);
                Input::Move(self.pointer.0, self.pointer.1)
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => Input::Click(self.pointer.0, self.pointer.1),
            WindowEvent::KeyboardInput { event, .. }
                if event.state.is_pressed() && !event.repeat =>
            {
                match event.logical_key {
                    Key::Named(NamedKey::Space) => Input::Key("space".into()),
                    Key::Named(NamedKey::Escape) => Input::Key("escape".into()),
                    Key::Character(text) => Input::Key(text.to_string()),
                    _ => return,
                }
            }
            _ => return,
        };
        if !self.screen.input(input) {
            events.exit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_signals_of_a_reboot_only_ask_to_stop() {
        use signal_hook::{consts::*, low_level::raise};
        for signal in [SIGTERM, SIGHUP] {
            let stop = Arc::default();
            stop_on_signals(&stop).unwrap();
            raise(signal).unwrap();
            assert!(stop.load(Ordering::Relaxed));
        }
    }

    #[test]
    fn frame_delay_caps_the_rate() {
        let ms = Duration::from_millis;
        assert_eq!(frame_delay(ms(10), 30).as_micros(), 23_333);
        assert_eq!(frame_delay(ms(50), 30), Duration::ZERO);
    }

    #[test]
    fn the_cursor_hides_when_still_and_returns_when_moved() {
        let start = Instant::now();
        let at = |seconds: f32| start + Duration::from_secs_f32(seconds);
        let mut c = Cursor::new(start);
        assert!(!c.rest(at(2.9)));
        assert!(!c.wake(at(2.9)));
        assert!(!c.rest(at(5.8)));
        assert!(c.rest(at(6.)));
        assert!(!c.rest(at(7.)));
        assert!(c.wake(at(8.)));
        assert!(!c.wake(at(8.1)));
        assert!(c.rest(at(11.2)));
    }

    #[test]
    fn pointer_follows_the_letterbox() {
        // 1280×1024 では上下に 152 画素の余白ができる
        let (x, y) = to_design(640., 512., 1280., 1024.);
        assert!(
            (x - 960.).abs() < 0.01 && (y - 540.).abs() < 0.01,
            "{x} {y}"
        );
        assert!(to_design(0., 100., 1280., 1024.).1 < 0.);
    }

    #[test]
    fn copy_touches_only_the_areas() {
        let mut image = Image::new(4, 3, PixelFormat::Prgb32);
        for (i, pixel) in image
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            *pixel = (i as u32 + 1).to_le_bytes();
        }
        let mut buffer = [0; 12];
        copy(
            &image,
            &mut buffer,
            &[PixelBox {
                x0: 1,
                y0: 1,
                x1: 3,
                y1: 3,
            }],
        );
        assert_eq!(buffer, [0, 0, 0, 0, 0, 6, 7, 0, 0, 10, 11, 0]);
    }
}
