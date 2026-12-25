//! 島の外から来るお客さん。渡り鳥、クジラ、イルカ。
use serde::{Deserialize, Serialize};

use crate::{memory::Sight, season::Season, villager::Who, world::Weather};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Visit {
    Birds,
    Whale,
    Dolphins,
}

/// 今来ているお客さん。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guest {
    pub visit: Visit,
    /// 来てからの秒数。
    pub age: f32,
    /// 左の海なら真。鳥は、左から来るなら真。
    pub left: bool,
}

/// 来てから、みんなが気づくまでの秒数。
pub const NOTICE: f32 = 4.;

impl Visit {
    pub const ALL: [Visit; 3] = [Visit::Birds, Visit::Whale, Visit::Dolphins];

    /// 見えている秒数。
    pub fn seconds(self) -> f32 {
        match self {
            Visit::Birds => 26.,
            Visit::Whale => 30.,
            Visit::Dolphins => 18.,
        }
    }

    pub fn fits(self, weather: Weather, hour: f32) -> bool {
        match self {
            Visit::Birds => !weather.wet() && (5. ..19.).contains(&hour),
            Visit::Whale => true,
            Visit::Dolphins => weather != Weather::Snow && (6. ..19.).contains(&hour),
        }
    }

    /// その季節の鳥の名前。
    pub fn bird(season: Season) -> &'static str {
        match season {
            Season::Spring | Season::Summer => "つばめ",
            Season::Autumn => "がん",
            Season::Winter => "はくちょう",
        }
    }

    /// 日記の材料と、用意した文 (「〜した」まで)、書かれているべき語。
    pub fn story(self) -> (&'static str, &'static str, &'static [&'static str]) {
        match self {
            Visit::Birds => (
                "渡り鳥の群れが、島の上を飛んでいった。",
                "渡り鳥が島の上を飛んでいった",
                &["鳥", "飛"],
            ),
            Visit::Whale => (
                "海にクジラが来て、しおをふいた。",
                "海で大きなクジラを見た",
                &["クジラ", "くじら", "しお"],
            ),
            Visit::Dolphins => (
                "海でイルカがはねていた。",
                "海でイルカがはねるのを見た",
                &["イルカ", "いるか"],
            ),
        }
    }

    /// 見つけたときのことば。はじめて、別の日にまた、同じ日にまた、の順に 2 つずつ。
    pub fn lines(self, who: Who) -> [[&'static str; 2]; 3] {
        match (self, who) {
            (Visit::Birds, Who::Mochi) => [
                ["鳥さんが、いっぱいだも。", "はじめて見る鳥さんだも。"],
                ["鳥さん、おなかすかないんだも。", "いってらっしゃいだも。"],
                [
                    "さっきの鳥さんの、お友だちだも。",
                    "今日は、鳥さんの日だも。",
                ],
            ],
            (Visit::Birds, Who::Sora) => [
                [
                    "わあ、あんなにたくさんの鳥、はじめてだよ。",
                    "見て、鳥がいっぱいだよ。",
                ],
                [
                    "鳥たち、また来てくれたよ。",
                    "どこまで飛んでいくのかな、すごいね。",
                ],
                ["あっ、また鳥だよ。", "さっきより、高く飛んでるね。"],
            ],
            (Visit::Birds, Who::Tsumugi) => [
                [
                    "鳥、つかまえたいにゃ。",
                    "あんなにいるの、はじめて見たにゃ。",
                ],
                ["また鳥にゃ、今日こそにゃ。", "空は、にぎやかだにゃ。"],
                ["さっきの続きにゃ。", "何度来ても、とどかないにゃ。"],
            ],
            (Visit::Birds, Who::Nami) => [
                ["渡り鳥です、はじめて見ました。", "あれは、渡り鳥ですね。"],
                [
                    "渡り鳥ですね、長い旅です。",
                    "気をつけて、行ってほしいです。",
                ],
                [
                    "おくれて来た、なかまでしょうか、心配です。",
                    "今日は、二度目の渡り鳥です。",
                ],
            ],
            (Visit::Whale, Who::Mochi) => [
                ["クジラさん、大きいんだも。", "はじめてのクジラさんだも。"],
                ["クジラさん、また来たんだも。", "しおの雨が、ふるんだも。"],
                ["クジラさん、わすれものだも。", "クジラさん、おかわりだも。"],
            ],
            (Visit::Whale, Who::Sora) => [
                ["わあ、本物のクジラだよ。", "クジラだ、はじめて見たよ。"],
                ["またクジラに会えたね。", "見て見て、しおをふいたよ。"],
                [
                    "さっきのクジラが、もどってきたよ。",
                    "今日はクジラによく会うね。",
                ],
            ],
            (Visit::Whale, Who::Tsumugi) => [
                [
                    "あれは、大きすぎるお魚にゃ。",
                    "なんにゃ、島が動いてるにゃ。",
                ],
                ["またあの大きいのにゃ。", "クジラにも、もうなれたにゃ。"],
                ["さっきも見たにゃ。", "クジラも、ひまなのかにゃ。"],
            ],
            (Visit::Whale, Who::Nami) => [
                ["クジラです、はじめて見ました。", "あんなに大きいのですね。"],
                ["またクジラに会えました。", "ゆったり、およいでいますね。"],
                ["先ほどのクジラですね。", "この海が、気に入ったようです。"],
            ],
            (Visit::Dolphins, Who::Mochi) => [
                ["ぴょんぴょん、すごいんだも。", "はじめてのイルカさんだも。"],
                [
                    "イルカさん、げんきなんだも。",
                    "イルカさん、また来たんだも。",
                ],
                [
                    "まだまだ、とびたいんだも。",
                    "見てるだけで、おなかがへるんだも。",
                ],
            ],
            (Visit::Dolphins, Who::Sora) => [
                ["イルカだ、はじめて見たよ。", "わあ、イルカがとんだよ。"],
                ["イルカたち、また来たよ。", "いっしょに、およぎたいね。"],
                [
                    "もう一回、とんでくれるみたいだよ。",
                    "さっきより、高くとんだね。",
                ],
            ],
            (Visit::Dolphins, Who::Tsumugi) => [
                ["ぴちぴち、はねてるにゃ。", "あのお魚、とぶのにゃ。"],
                ["イルカは、いつも楽しそうにゃ。", "また、はねに来たにゃ。"],
                ["まだ、はねてるにゃ。", "見てるだけで、つかれるにゃ。"],
            ],
            (Visit::Dolphins, Who::Nami) => [
                ["イルカの群れですね。", "イルカです、はじめて見ました。"],
                ["きれいに、とびますね。", "またイルカに会えました。"],
                [
                    "先ほどより、数がふえました。",
                    "およぎなら、負けません、たぶんです。",
                ],
            ],
        }
    }

    /// 見た回数に合うことば。同じ日に何度見ても、続けて同じことは言わない。
    pub fn line(self, who: Who, sight: Sight) -> &'static str {
        let kind = match sight {
            Sight { times: 0 | 1, .. } => 0,
            Sight { today: 0 | 1, .. } => 1,
            _ => 2,
        };
        self.lines(who)[kind][sight.times as usize % 2]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        memory::Memory,
        world::{Event, EventKind},
    };

    #[test]
    fn the_first_time_is_only_once() {
        for visit in Visit::ALL {
            for who in Who::ALL {
                let mut m = Memory::default();
                let mut said = vec![];
                for day in [7, 7, 7, 8, 8, 20] {
                    let kind = EventKind::Saw(visit);
                    m.record(&Event {
                        day,
                        hour: 9.,
                        who,
                        kind,
                    });
                    said.push(visit.line(who, m.sight(who, visit)));
                }
                let first = visit.lines(who)[0];
                assert!(first.contains(&said[0]));
                assert!(said[1..].iter().all(|s| !first.contains(s)));
                assert!(said[1..].iter().all(|s| !s.contains("はじめて")));
                assert!(said.windows(2).all(|w| w[0] != w[1]), "{said:?}");
            }
        }
    }
}
