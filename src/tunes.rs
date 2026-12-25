//! 島のための曲。どれもこの島だけの、短い曲。
//!
//! 1 小節は 8 つに分かれる。`#` は半音上げる。`.` は、前の音をのばすか、休む。

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tune {
    Morning,
    Day,
    Evening,
    Night,
    Rain,
    // 行事
    NewYear,
    Setsubun,
    Valentine,
    Dolls,
    Blossoms,
    Carps,
    Stars,
    Fireworks,
    Moon,
    Halloween,
    Christmas,
    // お客さん
    Birds,
    Whale,
    Dolphins,
}

pub struct Score {
    /// 1 分に打つ拍 (1 小節に 4 つ)。
    pub tempo: f32,
    /// 書いた高さから、半音いくつ動かすか。
    pub shift: i32,
    /// 1 小節に 1 つの和音。
    chords: &'static str,
    melody: &'static str,
}

/// 曲を並べたもの。小節ごとに、和音の音とメロディー (半音の番号、60 が真ん中のド)。
pub type Bars = Vec<(Vec<i32>, [Option<i32>; 8])>;

impl Tune {
    pub const ALL: [Tune; 19] = [
        Tune::Morning,
        Tune::Day,
        Tune::Evening,
        Tune::Night,
        Tune::Rain,
        Tune::Christmas,
        Tune::NewYear,
        Tune::Setsubun,
        Tune::Valentine,
        Tune::Dolls,
        Tune::Blossoms,
        Tune::Carps,
        Tune::Stars,
        Tune::Fireworks,
        Tune::Moon,
        Tune::Halloween,
        Tune::Birds,
        Tune::Whale,
        Tune::Dolphins,
    ];

    pub fn score(self) -> Score {
        match self {
            Tune::Morning => Score {
                tempo: 92.,
                shift: 2,
                chords: "C Am F G C Em F G Am Em F C Dm G C C",
                melody: "g4 . c5 d5 e5 . . . | c5 . a4 . e5 . d5 . | c5 . a4 c5 f5 . e5 . | d5 . . . . . g4 . |
                    e5 . d5 e5 g5 . . . | g5 . e5 . b4 . . . | a4 . c5 . f5 e5 c5 . | d5 . b4 . g4 . . . |
                    a4 . c5 e5 a5 . . . | g5 . e5 . b4 . . . | a4 . c5 . f5 . a5 . | g5 . . . e5 . . . |
                    f5 . e5 d5 a4 . . . | b4 . d5 . g5 . f5 . | e5 . . . c5 . . . | . . . . . . . .",
            },
            Tune::Day => Score {
                tempo: 108.,
                shift: -2,
                chords: "C G Am F C F Dm G F F C C F G C C",
                melody: "e5 . e5 g5 . e5 c5 . | d5 . b4 . g4 . . . | c5 . c5 e5 . c5 a4 . | f4 a4 c5 . a4 . . . |
                    e5 . e5 g5 . c6 g5 . | a5 . f5 . c5 . . . | d5 . f5 . a5 f5 d5 . | g5 . d5 . b4 . . . |
                    a5 . a5 g5 . f5 e5 . | f5 . a4 . c5 . . . | g5 . g5 f5 . e5 d5 . | e5 . c5 . . . . . |
                    a4 . c5 . f5 . e5 . | d5 . f5 . b4 . d5 . | c5 . e5 c5 . g4 c5 . | c5 . . . . . . .",
            },
            Tune::Evening => Score {
                tempo: 76.,
                shift: 0,
                chords: "Am F C G Am F G C F G Em Am Dm G C C",
                melody: "e5 . . . c5 . a4 . | c5 . . . a4 . . . | g4 . c5 . e5 . . . | d5 . . . b4 . . . |
                    e5 . . . a5 . g5 . | f5 . e5 . c5 . . . | d5 . . . g5 . d5 . | e5 . . . . . . . |
                    a5 . . . g5 . f5 . | g5 . . . d5 . . . | b4 . e5 . g5 . . . | c5 . . . a4 . . . |
                    f5 . . . d5 . a4 . | b4 . . . d5 . . . | c5 . . . . . . . | . . . . . . . .",
            },
            Tune::Night => Score {
                tempo: 62.,
                shift: -3,
                chords: "CM7 FM7 Em Am FM7 G G CM7",
                melody: "e5 . . . . . b4 . | c5 . . . . . . . | g4 . . . b4 . . . | e4 . . . . . . . |
                    a4 . . . c5 . e5 . | d5 . . . . . . . | g4 . . . b4 . d5 . | c5 . . . . . . .",
            },
            Tune::Rain => Score {
                tempo: 84.,
                shift: 0,
                chords: "C F G C Am Dm G C",
                melody: "c5 . g4 . e4 . g4 . | a4 . . . f4 . . . | b4 . g4 . d4 . g4 . | c5 . . . . . . . |
                    e5 . c5 . a4 . c5 . | d5 . . . a4 . . . | b4 . d5 . f5 . d5 . | c5 . . . . . . .",
            },
            Tune::Christmas => Score {
                tempo: 120.,
                shift: 3,
                chords: "C C F G C Dm G C Am Em F C Dm Dm G C",
                melody: "c5 . c5 d5 e5 . g5 . | g5 . e5 . c5 . . . | f5 . e5 d5 c5 . a4 . | b4 . d5 . g4 . . . |
                    c5 . c5 d5 e5 . g5 . | a5 . f5 . d5 . . . | g5 . d5 . b4 . d5 . | c5 . . . . . . . |
                    a5 . a5 g5 e5 . c5 . | g5 . e5 . b4 . . . | a4 . c5 . f5 . a5 . | g5 . e5 . . . . . |
                    f5 . f5 e5 d5 . a4 . | d5 . f5 . a5 . . . | g5 . d5 . f5 . b4 . | c5 . . . c5 . . .",
            },
            Tune::NewYear => Score {
                tempo: 80.,
                shift: 0,
                chords: "Am F Em Am Dm F Em Am",
                melody: "e5 . f5 e5 c5 . b4 . | a4 . c5 . f5 . e5 . | b4 . e5 . b4 c5 b4 . | a4 . . . e5 . . . | f5 . a5 . f5 e5 c5 . | a4 . c5 e5 f5 . . . | e5 . c5 b4 . . e5 . | a4 . . . . . . .",
            },
            Tune::Setsubun => Score {
                tempo: 126.,
                shift: 0,
                chords: "C C F G Am F G C",
                melody: "c5 c5 e5 . g5 . e5 . | g5 e5 c5 . g4 . . . | a4 a4 c5 . f5 . c5 . | d5 . b4 d5 g5 . . . | a5 . e5 . c5 . e5 . | f5 f5 a5 . f5 . c5 . | d5 d5 g5 . d5 . b4 . | c5 . . c5 c5 . . .",
            },
            Tune::Valentine => Score {
                tempo: 88.,
                shift: 0,
                chords: "CM7 Am Dm G Em Am Dm G CM7 FM7 Em Am FM7 G C C",
                melody: "e5 . . d5 e5 . g5 . | e5 . c5 . a4 . . . | f5 . . e5 f5 . a5 . | g5 . d5 . b4 . . . | g5 . . e5 b4 . e5 . | c5 . e5 . a5 . . . | f5 . e5 . d5 . a4 . | b4 . d5 . g5 . . . | b5 . . g5 e5 . g5 . | a5 . e5 . c5 . . . | b4 . e5 . g5 . e5 . | a4 . c5 . e5 . . . | a5 . g5 . f5 . e5 . | d5 . g5 . b4 . d5 . | c5 . . . . . . . | . . . . . . . .",
            },
            Tune::Dolls => Score {
                tempo: 84.,
                shift: 5,
                chords: "Am Am Dm Em F Dm Em Am",
                melody: "a4 . b4 . c5 . e5 . | c5 . b4 . a4 . . . | f5 . e5 f5 a5 . f5 . | e5 . c5 . b4 . . . | a4 . c5 . f5 . e5 . | f5 . a5 . f5 . e5 . | b4 . c5 . e5 . b4 . | a4 . . . . . . .",
            },
            Tune::Blossoms => Score {
                tempo: 96.,
                shift: 2,
                chords: "C Am F G C Em F G Am Em F C Dm G C C",
                melody: "e5 . g5 . a5 . g5 . | e5 . d5 e5 c5 . . . | a4 . c5 . d5 . c5 . | d5 . . e5 d5 . . . | e5 . g5 . c6 . a5 . | g5 . e5 . d5 . . . | c5 . d5 . a5 . g5 . | g5 . . . d5 . . . | c6 . a5 . e5 . a5 . | g5 . . e5 d5 . e5 . | c5 . a4 . c5 . d5 . | e5 . . . g5 . . . | a5 . g5 . d5 . e5 . | d5 . g5 . d5 . a4 . | c5 . . . . . . . | . . . . . . . .",
            },
            Tune::Carps => Score {
                tempo: 116.,
                shift: 0,
                chords: "C F C G Am F G C",
                melody: "g4 . c5 . e5 . g5 . | a5 . . g5 f5 . a5 . | g5 . e5 . c5 . e5 . | d5 . . . g4 . . . | a4 . c5 . e5 . a5 . | c6 . . a5 f5 . a5 . | g5 . b5 . d5 . g5 . | c5 . . . c5 . . .",
            },
            Tune::Stars => Score {
                tempo: 72.,
                shift: 4,
                chords: "CM7 Em FM7 G Am FM7 G CM7",
                melody: "g5 . . e5 b5 . . . | g5 . . . e5 . b4 . | a5 . . e5 c5 . . . | d5 . . . g5 . . . | c6 . . a5 e5 . . . | a5 . g5 . e5 . c5 . | b4 . d5 . g5 . b5 . | c6 . . . . . . .",
            },
            Tune::Fireworks => Score {
                tempo: 112.,
                shift: 0,
                chords: "Am Am Dm Am Em Am Em Am",
                melody: "a4 . a4 c5 d5 . e5 . | e5 . d5 c5 a4 . . . | d5 . d5 e5 a5 . e5 . | c5 d5 e5 . e5 . . . | g5 . e5 . d5 e5 g5 . | a5 . e5 d5 c5 . a4 . | b4 . d5 . e5 d5 b4 . | a4 . . a4 a4 . . .",
            },
            Tune::Moon => Score {
                tempo: 60.,
                shift: -2,
                chords: "Am F Em Am F Dm Em Am",
                melody: "e5 . . . f5 . e5 . | c5 . . . a4 . . . | b4 . . c5 e5 . . . | a4 . . . . . . . | a5 . . . f5 . e5 . | f5 . . e5 a4 . . . | b4 . . . c5 . b4 . | a4 . . . . . . .",
            },
            Tune::Halloween => Score {
                tempo: 104.,
                shift: -2,
                chords: "Am Am Dm E Am F E Am",
                melody: "a4 . c5 . e5 . c5 . | a5 . g#5 . e5 . . . | d5 . f5 . a5 . f5 . | e5 . g#4 . b4 . . . | a4 c5 e5 . d#5 . e5 . | c5 . a4 . f5 . . . | e5 . d5 . b4 . g#4 . | a4 . . . a4 . . .",
            },
            Tune::Birds => Score {
                tempo: 80.,
                shift: 0,
                chords: "F C Dm Am F C G C",
                melody: "c5 . . f5 a5 . . . | g5 . . e5 c5 . . . | d5 . . f5 a5 . . . | c6 . . a5 e5 . . . | a5 . . c6 a5 . f5 . | g5 . . . e5 . c5 . | d5 . . g5 b4 . . . | c5 . . . . . . .",
            },
            Tune::Whale => Score {
                tempo: 72.,
                shift: -3,
                chords: "CM7 FM7 Am G FM7 Em Dm C",
                melody: "g4 . . . e5 . . . | c5 . . . . . a4 . | e5 . . . c5 . . . | d5 . . . . . . . | a4 . . . e5 . . . | b4 . . . . . g4 . | d5 . . . f5 . . . | e5 . . . . . . .",
            },
            Tune::Dolphins => Score {
                tempo: 132.,
                shift: 2,
                chords: "C F C G Am F G C",
                melody: "c5 e5 g5 . c6 . g5 . | a5 . f5 a5 c6 . . . | g5 . e5 g5 e5 . c5 . | d5 g5 b5 . g5 . . . | a5 . e5 a5 c6 . a5 . | f5 a5 c6 . a5 . f5 . | g5 . d5 g5 b5 . g5 . | c6 . . . c5 . . .",
            },
        }
    }
}

impl Score {
    /// 音の番号に直す。
    pub fn bars(&self) -> Bars {
        let chords = self.chords.split_whitespace().map(chord);
        let melody = self.melody.split('|').map(|bar| {
            let mut notes = bar.split_whitespace().map(note);
            std::array::from_fn(|_| notes.next().flatten())
        });
        let up = |n: i32| n + self.shift;
        chords
            .zip(melody)
            .map(|(chord, bar): (Vec<i32>, [Option<i32>; 8])| {
                (chord.into_iter().map(up).collect(), bar.map(|n| n.map(up)))
            })
            .collect()
    }
}

fn step(letter: char) -> i32 {
    match letter.to_ascii_lowercase() {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        _ => 11,
    }
}

fn note(text: &str) -> Option<i32> {
    let mut chars = text.chars();
    let letter = chars.next().filter(|c| *c != '.')?;
    let sharp = text.contains('#');
    let octave = chars.find(|c| *c != '#')?.to_digit(10)? as i32;
    Some(12 * (octave + 1) + step(letter) + i32::from(sharp))
}

/// 低い方のドの辺りからの、和音の音。
fn chord(name: &str) -> Vec<i32> {
    let (root, rest) = name.split_at(1);
    let root = 48 + step(root.chars().next().unwrap_or('C'));
    // 高すぎる和音は、1 オクターブ下げる
    let root = if root > 53 { root - 12 } else { root };
    let parts: &[i32] = match rest {
        "m" => &[0, 3, 7],
        "M7" => &[0, 4, 7, 11],
        _ => &[0, 4, 7],
    };
    parts.iter().map(|p| root + p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tune_is_written_out_in_full() {
        for tune in Tune::ALL {
            let score = tune.score();
            let (chords, bars) = (
                score.chords.split_whitespace().count(),
                score.melody.split('|').count(),
            );
            assert_eq!(chords, bars, "{tune:?}");
            for (i, bar) in score.melody.split('|').enumerate() {
                assert_eq!(bar.split_whitespace().count(), 8, "{tune:?} {i}");
            }
            let bars = score.bars();
            assert_eq!(bars.len(), chords);
            let written = score.melody.split_whitespace();
            let written = written.filter(|w| !matches!(*w, "." | "|")).count();
            let read = bars.iter().flat_map(|b| b.1).flatten().count();
            assert_eq!(read, written, "{tune:?}");
            for (i, (chord, bar)) in bars.iter().enumerate() {
                assert!(bar.iter().flatten().all(|n| (55..=90).contains(n)));
                // 小節の頭の音は、和音からはずれない
                let first = bar[0].map(|n| n % 12);
                let fits = first.is_none_or(|n| chord.iter().any(|c| c % 12 == n));
                assert!(fits, "{tune:?} {i}");
            }
        }
    }

    #[test]
    fn names_become_numbers() {
        assert_eq!(
            [note("c4"), note("a4"), note("g#4"), note(".")],
            [Some(60), Some(69), Some(68), None]
        );
        assert_eq!(chord("Am"), [45, 48, 52]);
        assert_eq!(chord("CM7"), [48, 52, 55, 59]);
    }
}
