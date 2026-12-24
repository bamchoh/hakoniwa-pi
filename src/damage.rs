//! 変わった範囲の記録。表示用のバッファは数枚を使い回すので、古い分もさかのぼって写す。
use std::collections::VecDeque;

use crate::paint::Rect;

/// これより古いバッファは全面を写す。
const KEEP: usize = 4;

#[derive(Default)]
pub struct DamageLog {
    frames: VecDeque<Vec<Rect>>,
}

impl DamageLog {
    /// 1 フレームで変わった範囲を記録する。
    pub fn push(&mut self, frame: Vec<Rect>) {
        self.frames.push_front(frame);
        self.frames.truncate(KEEP);
    }

    /// `age` フレーム前の内容が残るバッファに写す範囲。`None` は全面。
    pub fn since(&self, age: u8) -> Option<Vec<Rect>> {
        let age = age as usize;
        if age == 0 || age > self.frames.len() {
            return None;
        }
        Some(self.frames.iter().take(age).flatten().copied().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::rect;

    #[test]
    fn damage_covers_buffer_age() {
        let (a, b) = (rect(0., 0., 10., 10.), rect(50., 50., 5., 5.));
        let mut log = DamageLog::default();
        log.push(vec![a]);
        log.push(vec![b]);
        assert_eq!(log.since(1), Some(vec![b]));
        let mut both = log.since(2).unwrap();
        both.sort_by(|p, q| p.x.total_cmp(&q.x));
        assert_eq!(both, vec![a, b]);
        assert_eq!(log.since(0), None);
        assert_eq!(log.since(9), None);
    }
}
