//! 島の外から来るお客さん。渡り鳥、クジラ、イルカ。
use serde::{Deserialize, Serialize};

use crate::{season::Season, villager::Who, world::Weather};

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

    pub fn lines(self, who: Who) -> [&'static str; 2] {
        let [mochi, sora, tsumugi, nami] = match self {
            Visit::Birds => [
                ["鳥さん、おなかすかないんだも。", "いってらっしゃいだも。"],
                [
                    "見て、鳥がいっぱいだよ。",
                    "どこまで飛んでいくのかな、すごいね。",
                ],
                ["鳥、つかまえたいにゃ。", "空は、にぎやかだにゃ。"],
                [
                    "渡り鳥ですね、長い旅です。",
                    "気をつけて、行ってほしいです。",
                ],
            ],
            Visit::Whale => [
                ["クジラさん、大きいんだも。", "しおの雨が、ふるんだも。"],
                ["わあ、クジラが来たよ。", "見て見て、しおをふいたよ。"],
                ["あれは、大きすぎるお魚にゃ。", "クジラにゃ、すごいにゃ。"],
                [
                    "クジラです、はじめて見ました。",
                    "ゆったり、およいでいますね。",
                ],
            ],
            Visit::Dolphins => [
                [
                    "イルカさん、げんきなんだも。",
                    "ぴょんぴょん、すごいんだも。",
                ],
                ["イルカだ、とんだよ。", "いっしょに、およぎたいね。"],
                ["ぴちぴち、はねてるにゃ。", "イルカは、楽しそうにゃ。"],
                ["イルカの群れですね。", "きれいに、とびますね。"],
            ],
        };
        [mochi, sora, tsumugi, nami][who as usize]
    }
}
