//! 住人の名前、性格、今の様子。
use serde::{Deserialize, Serialize};

use crate::{
    bug::Bug,
    island::{Crop, Work},
    play::Play,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Who {
    Mochi,
    Sora,
    Tsumugi,
    Nami,
}

impl Who {
    pub const ALL: [Who; 4] = [Who::Mochi, Who::Sora, Who::Tsumugi, Who::Nami];

    pub fn name(self) -> &'static str {
        ["もち", "そら", "つむぎ", "なみ"][self as usize]
    }

    /// 寝る時刻と起きる時刻。
    pub fn hours(self) -> (f32, f32) {
        [(21., 7.), (21.5, 6.), (22., 7.5), (21.25, 5.5)][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Home(Who),
    Field,
    Pond,
    Plaza,
    Tree,
    Swing,
    Sandbox,
    /// 虫のいる草むら。
    Meadow,
    /// みんなで作る物の前。
    Site(Work),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Idle,
    Walk,
    Nap,
    Sleep,
    Fish,
    Farm,
    Eat,
    Sunbathe,
    Chat(Who),
    Play(Play),
    Build,
}

/// 釣りの山場。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Catch {
    /// 魚がかかった。
    Bite,
    /// 釣り上げた。魚の種類。
    Landed(u8),
    /// 逃げられた。
    Escaped,
}

impl Catch {
    /// その場面を見せる秒数。
    pub const fn seconds(self) -> f32 {
        match self {
            Catch::Bite => 2.,
            _ => 6.,
        }
    }

    /// そのときのひとこと。すぐ言うので、言語モデルは使わない。
    pub fn lines(self, who: Who) -> [&'static str; 2] {
        let landed = matches!(self, Catch::Landed(_));
        match (who, landed) {
            (Who::Mochi, true) => ["やったも、つれたんだも。", "大きなお魚、うれしいんだも。"],
            (Who::Mochi, false) => ["ああ、にげちゃったんだも。", "おさかな、またこんどだも。"],
            (Who::Sora, true) => ["やったあ、つれたよ。", "見て見て、大きいよ。"],
            (Who::Sora, false) => [
                "ああっ、にげられちゃったよ。",
                "ざんねん、もうちょっとだったね。",
            ],
            (Who::Tsumugi, true) => ["つれたにゃ、ごちそうにゃ。", "ふふん、じょうずにゃ。"],
            (Who::Tsumugi, false) => ["にげられたにゃ。", "ごちそうが、行っちゃったにゃ。"],
            (Who::Nami, true) => ["やりました、つれました。", "りっぱなお魚です。"],
            (Who::Nami, false) => [
                "ああ、にげられてしまいました。",
                "ざんねんです、もう一度やります。",
            ],
        }
    }
}

/// 0 で満ち足りていて、1 で一番つらい。
#[derive(Clone, Copy, Debug, Default)]
pub struct Needs {
    pub sleepy: f32,
    pub hungry: f32,
    pub lonely: f32,
    pub bored: f32,
}

impl Needs {
    /// 今の気分をひとことで。
    pub fn mood(&self) -> &'static str {
        let list = [
            (self.sleepy, "うとうと"),
            (self.hungry, "おなかがすいた"),
            (self.lonely, "だれかと話したい"),
            (self.bored, "なにかしたい"),
        ];
        let worst = list.into_iter().max_by(|a, b| a.0.total_cmp(&b.0));
        worst.filter(|w| w.0 > 0.6).map_or("ごきげん", |w| w.1)
    }
}

/// 頭の上に出す吹き出し。
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub text: String,
    /// 消えるまでの秒数。
    pub left: f32,
}

/// 雨や雪をよける物。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Gear {
    #[default]
    None,
    Umbrella,
    /// 両手を使うときに着る。
    Raincoat,
}

#[derive(Clone, Debug)]
pub struct Villager {
    pub who: Who,
    pub pos: (f32, f32),
    pub action: Action,
    pub needs: Needs,
    pub bubble: Option<Bubble>,
    /// ことばを考えている残り時間の上限 (秒)。0 なら考えていない。
    pub thinking: f32,
    /// うれしいことがあって、喜んでいる残り時間 (秒)。
    pub cheer: f32,
    /// 釣りの山場にいるとき。
    pub catch: Option<Catch>,
    /// 見つけた虫。
    pub bug: Option<Bug>,
    /// 畑で収穫している畝と野菜。
    pub harvest: Option<(usize, Crop)>,
    pub facing_left: bool,
    /// 今いる、または向かっている場所。
    pub place: Place,
    pub(crate) route: Vec<(f32, f32)>,
    pub(crate) plan: Action,
    pub left: f32,
    pub(crate) last: Action,
    /// 最後にした遊び。
    pub(crate) played: Option<Play>,
}

impl Villager {
    /// 雨や雪のときに使う物。
    pub fn gear(&self, wet: bool) -> Gear {
        match self.action {
            _ if !wet || self.indoors() => Gear::None,
            Action::Fish | Action::Farm | Action::Play(_) | Action::Build => Gear::Raincoat,
            _ => Gear::Umbrella,
        }
    }

    /// 家の中にいて、外から見えない。
    pub fn indoors(&self) -> bool {
        matches!(self.place, Place::Home(_))
            && matches!(self.action, Action::Sleep | Action::Nap | Action::Eat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_stands_in_the_rain_empty_handed() {
        use crate::world::{Clock, World};
        let mut v = World::new(Clock { day: 1, hour: 12. }, 1)
            .get(Who::Sora)
            .clone();
        for action in [
            Action::Idle,
            Action::Walk,
            Action::Chat(Who::Nami),
            Action::Eat,
        ] {
            v.action = action;
            assert_eq!(v.gear(true), Gear::Umbrella, "{action:?}");
            assert_eq!(v.gear(false), Gear::None);
        }
        for action in [
            Action::Fish,
            Action::Farm,
            Action::Build,
            Action::Play(Play::Puddle),
        ] {
            v.action = action;
            assert_eq!(v.gear(true), Gear::Raincoat, "{action:?}");
            assert_eq!(v.gear(false), Gear::None);
        }
    }
}
