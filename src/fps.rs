//! 1 秒ごとの平均フレームレート。
use std::time::{Duration, Instant};

pub struct FpsCounter {
    since: Instant,
    frames: u32,
}

impl FpsCounter {
    pub fn new(now: Instant) -> Self {
        Self {
            since: now,
            frames: 0,
        }
    }

    /// 1 フレームを数える。前回の報告から 1 秒以上たっていれば平均値を返す。
    pub fn tick(&mut self, now: Instant) -> Option<f64> {
        self.frames += 1;
        let elapsed = now - self.since;
        if elapsed < Duration::from_secs(1) {
            return None;
        }
        let fps = f64::from(self.frames) / elapsed.as_secs_f64();
        *self = Self::new(now);
        Some(fps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fps_reports_each_second() {
        let start = Instant::now();
        let mut fps = FpsCounter::new(start);
        for second in 0..2u64 {
            for frame in 1..60u64 {
                let now = start + Duration::from_micros((second * 60 + frame) * 1_000_000 / 60);
                assert_eq!(fps.tick(now), None);
            }
            let value = fps.tick(start + Duration::from_secs(second + 1)).unwrap();
            assert!((value - 60.0).abs() < 0.1, "{value}");
        }
    }
}
