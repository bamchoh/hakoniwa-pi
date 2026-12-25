//! 虫とりで見つかる虫。つかまえて、よく見たら、にがしてあげる。
use serde::{Deserialize, Serialize};

use crate::{season::Season, villager::Who};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Bug {
    Butterfly,
    Ladybug,
    Beetle,
    Cicada,
    Dragonfly,
    Cricket,
}

impl Bug {
    pub const ALL: [Bug; 6] = [
        Bug::Butterfly,
        Bug::Ladybug,
        Bug::Beetle,
        Bug::Cicada,
        Bug::Dragonfly,
        Bug::Cricket,
    ];

    /// その季節にいる虫。冬は、落ち葉の下のてんとうむしだけ。
    pub fn of(season: Season) -> &'static [Bug] {
        match season {
            Season::Spring => &[Bug::Butterfly, Bug::Ladybug],
            Season::Summer => &[Bug::Beetle, Bug::Cicada, Bug::Butterfly],
            Season::Autumn => &[Bug::Dragonfly, Bug::Cricket],
            Season::Winter => &[Bug::Ladybug],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Bug::Butterfly => "ちょうちょ",
            Bug::Ladybug => "てんとうむし",
            Bug::Beetle => "かぶとむし",
            Bug::Cicada => "せみ",
            Bug::Dragonfly => "とんぼ",
            Bug::Cricket => "こおろぎ",
        }
    }

    /// つかまえたときのひとこと。
    pub fn line(self, who: Who) -> String {
        let name = self.name();
        match who {
            Who::Mochi => format!("{name}さん、見つけたんだも。"),
            Who::Sora => format!("やったあ、{name}だよ。"),
            Who::Tsumugi => format!("{name}、つかまえたにゃ。"),
            Who::Nami => format!("{name}です、きれいですね。"),
        }
    }

    /// にげられたときのひとこと。
    pub fn lost(who: Who) -> &'static str {
        match who {
            Who::Mochi => "ああ、とんでっちゃったんだも。",
            Who::Sora => "ああっ、はやすぎるよ。",
            Who::Tsumugi => "にげ足が、はやいにゃ。",
            Who::Nami => "ざんねんです、にげられました。",
        }
    }
}
