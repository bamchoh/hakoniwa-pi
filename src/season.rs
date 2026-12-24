//! 日付から決まる、季節と行事。
use jiff::{ToSpan, civil::Date};
use serde::{Deserialize, Serialize};

use crate::villager::Who;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Season {
    #[default]
    Spring,
    Summer,
    Autumn,
    Winter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Festival {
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
}

/// (月, 日)。
type MonthDay = (i8, i8);

/// 始まりと終わり。どちらの日も含む。
const CALENDAR: [(Festival, MonthDay, MonthDay); 11] = [
    (Festival::NewYear, (1, 1), (1, 7)),
    (Festival::Setsubun, (1, 28), (2, 3)),
    (Festival::Valentine, (2, 8), (2, 14)),
    (Festival::Dolls, (2, 22), (3, 3)),
    (Festival::Blossoms, (3, 25), (4, 10)),
    (Festival::Carps, (4, 25), (5, 5)),
    (Festival::Stars, (7, 1), (7, 7)),
    (Festival::Fireworks, (8, 1), (8, 16)),
    (Festival::Moon, (9, 15), (9, 30)),
    (Festival::Halloween, (10, 15), (10, 31)),
    (Festival::Christmas, (12, 10), (12, 25)),
];

/// 通算の日 (1970 年 1 月 1 日が 0) の日付。
pub fn date(day: i32) -> Date {
    let epoch = jiff::civil::date(1970, 1, 1);
    epoch.checked_add(day.days()).unwrap_or(epoch)
}

pub fn season(day: i32) -> Season {
    match date(day).month() {
        3..=5 => Season::Spring,
        6..=8 => Season::Summer,
        9..=11 => Season::Autumn,
        _ => Season::Winter,
    }
}

pub fn festival(day: i32) -> Option<Festival> {
    let today = date(day);
    let today = (today.month(), today.day());
    let found = CALENDAR
        .iter()
        .find(|(_, from, to)| (*from..=*to).contains(&today));
    found.map(|f| f.0)
}

impl Season {
    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "春",
            Season::Summer => "夏",
            Season::Autumn => "秋",
            Season::Winter => "冬",
        }
    }
}

impl Festival {
    pub const ALL: [Festival; 11] = [
        Festival::NewYear,
        Festival::Setsubun,
        Festival::Valentine,
        Festival::Dolls,
        Festival::Blossoms,
        Festival::Carps,
        Festival::Stars,
        Festival::Fireworks,
        Festival::Moon,
        Festival::Halloween,
        Festival::Christmas,
    ];

    /// 画面に出す名前。
    pub fn name(self) -> &'static str {
        match self {
            Festival::NewYear => "お正月",
            Festival::Setsubun => "節分",
            Festival::Valentine => "バレンタイン",
            Festival::Dolls => "ひなまつり",
            Festival::Blossoms => "お花見",
            Festival::Carps => "こどもの日",
            Festival::Stars => "七夕",
            Festival::Fireworks => "夏まつり",
            Festival::Moon => "お月見",
            Festival::Halloween => "ハロウィン",
            Festival::Christmas => "クリスマス",
        }
    }

    /// 言語モデルに伝える、島の様子。
    pub fn sight(self) -> &'static str {
        match self {
            Festival::NewYear => "お正月で、門松とかがみもちがかざってある",
            Festival::Setsubun => "もうすぐ節分で、みんな鬼のつのを付けて豆まきの用意をしている",
            Festival::Valentine => "バレンタインで、ハートのかざりとチョコがある",
            Festival::Dolls => "ひなまつりで、広場のそばにひな人形がかざってある",
            Festival::Blossoms => "お花見の時期で、桜がさき、しき物にだんごがある",
            Festival::Carps => "こどもの日で、こいのぼりがおよいでいる",
            Festival::Stars => "七夕で、ささにねがいごとの短ざくがかざってある",
            Festival::Fireworks => "夏まつりで、ちょうちんがならび、夜は花火が上がる",
            Festival::Moon => "お月見の時期で、だんごとすすきがかざってある",
            Festival::Halloween => "ハロウィンで、かぼちゃがかざられ、みんな仮装をしている",
            Festival::Christmas => "クリスマスで、大きな木にかざりとプレゼントがある",
        }
    }

    /// 日記の材料と、用意した文 (「〜した」まで)、書かれているべき語。
    pub fn story(self) -> (&'static str, &'static str, &'static [&'static str]) {
        match self {
            Festival::NewYear => (
                "お正月のかざりを見て、おもちを食べた。",
                "お正月のおもちをみんなで食べた",
                &["正月", "もち", "門松"],
            ),
            Festival::Setsubun => (
                "節分の豆まきをした。",
                "節分の豆まきをたのしくした",
                &["節分", "豆", "鬼"],
            ),
            Festival::Valentine => (
                "バレンタインのチョコをもらった。",
                "バレンタインのチョコをもらった",
                &["バレンタイン", "チョコ"],
            ),
            Festival::Dolls => (
                "ひなまつりの人形を見た。",
                "きれいなひな人形をながめた",
                &["ひな", "人形"],
            ),
            Festival::Blossoms => (
                "桜の下でお花見をした。",
                "桜の下でお花見をした",
                &["桜", "花"],
            ),
            Festival::Carps => (
                "こいのぼりを見た。",
                "大きなこいのぼりを見上げた",
                &["こい", "のぼり"],
            ),
            Festival::Stars => (
                "七夕の短ざくに、ねがいごとを書いた。",
                "七夕の短ざくにねがいごとを書いた",
                &["七夕", "短ざく", "ねがい", "ささ"],
            ),
            Festival::Fireworks => (
                "夏まつりに行った。",
                "夏まつりでたくさんあそんだ",
                &["まつり", "祭", "花火"],
            ),
            Festival::Moon => (
                "お月見のだんごを食べた。",
                "お月見のだんごを食べた",
                &["月", "だんご", "すすき"],
            ),
            Festival::Halloween => (
                "ハロウィンの仮装をして、おかしをもらった。",
                "ハロウィンのおかしをもらった",
                &["ハロウィン", "おかし", "かぼちゃ", "仮装"],
            ),
            Festival::Christmas => (
                "クリスマスのかざりを付けた木を見た。",
                "クリスマスのきらきらの木をながめた",
                &["クリスマス", "プレゼント", "木"],
            ),
        }
    }

    /// 用意した、行事のひとこと。
    pub fn lines(self, who: Who) -> [&'static str; 2] {
        let [mochi, sora, tsumugi, nami] = match self {
            Festival::NewYear => [
                [
                    "おもち、もうひとつ食べたいんだも。",
                    "ことしも、のんびりいくんだも。",
                ],
                [
                    "あけまして、おめでとうだよ。",
                    "はつひので、きれいだったね。",
                ],
                [
                    "おぞうには、さめてから食べるにゃ。",
                    "ことしも、きままにいくにゃ。",
                ],
                [
                    "ことしも、よろしくおねがいします。",
                    "門松が、りっぱですね。",
                ],
            ],
            Festival::Setsubun => [
                [
                    "豆は、まくより食べたいんだも。",
                    "このつの、にあうかなだも。",
                ],
                ["鬼は外、ふくは内だよ。", "豆まき、いっしょにやろうよ。"],
                [
                    "豆があたると、くすぐったいにゃ。",
                    "つのは、ちょっとじゃまにゃ。",
                ],
                [
                    "豆を、年のかずだけ食べます。",
                    "鬼さんも、なかよくしたいです。",
                ],
            ],
            Festival::Valentine => [
                [
                    "チョコのにおいがするんだも。",
                    "あまいものは、しあわせだも。",
                ],
                [
                    "みんなにチョコをくばるよ。",
                    "ハートがいっぱいで、かわいいね。",
                ],
                [
                    "チョコより、お魚がいいにゃ。",
                    "ハートのかざり、つつきたいにゃ。",
                ],
                [
                    "チョコを、ていねいにつつみました。",
                    "いつもありがとうと、伝えたいです。",
                ],
            ],
            Festival::Dolls => [
                ["ひなあられ、おいしいんだも。", "おひなさま、にこにこだも。"],
                ["おひなさま、きれいだね。", "ももの花も、さいてるよ。"],
                [
                    "人形のとなりで、ねたいにゃ。",
                    "ひしもち、三色でおしゃれにゃ。",
                ],
                [
                    "おひなさまを、しずかにながめます。",
                    "早めに、かたづけましょうと思います。",
                ],
            ],
            Festival::Blossoms => [
                ["花より、だんごだも。", "さくらの下は、ねむくなるんだも。"],
                ["花びらが、ふってくるよ。", "お花見、たのしいね。"],
                [
                    "花びら、つかまえたにゃ。",
                    "しき物のまんなかは、もらったにゃ。",
                ],
                [
                    "さくらが、まんかいですね。",
                    "おだんごを、わけましょうと思います。",
                ],
            ],
            Festival::Carps => [
                [
                    "かしわもち、もぐもぐだも。",
                    "こいのぼり、気もちよさそうだも。",
                ],
                [
                    "こいのぼり、およいでるよ。",
                    "かぶと、かっこいいでしょうよ。",
                ],
                ["あのお魚、大きすぎるにゃ。", "空のお魚は、とどかないにゃ。"],
                [
                    "風が、よくふいていますね。",
                    "みんな、すくすく育ってほしいです。",
                ],
            ],
            Festival::Stars => [
                [
                    "おなかいっぱい食べたいと書いたんだも。",
                    "お星さま、きらきらだも。",
                ],
                ["ねがいごと、たくさん書いたよ。", "天の川、見えるといいね。"],
                [
                    "ささの葉が、そよそよするにゃ。",
                    "ねがいごとは、ないしょにゃ。",
                ],
                [
                    "みんなの元気を、おねがいしました。",
                    "今夜は、晴れてほしいです。",
                ],
            ],
            Festival::Fireworks => [
                ["わたあめ、ふわふわだも。", "やきそばのにおいがするんだも。"],
                [
                    "花火、もうすぐかな、楽しみだね。",
                    "ちょうちんが、きれいだよ。",
                ],
                ["大きな音は、びっくりするにゃ。", "金魚すくい、とくいにゃ。"],
                [
                    "うちわで、すずしくします。",
                    "花火は、すぐ消えてしまいますね。",
                ],
            ],
            Festival::Moon => [
                ["おだんご、つまみたいんだも。", "お月さま、まんまるだも。"],
                ["お月さまに、うさぎがいるよ。", "みんな、うさぎの耳だね。"],
                [
                    "すすきに、じゃれたくなるにゃ。",
                    "今夜は、夜ふかしするにゃ。",
                ],
                [
                    "月が、池にうつっています。",
                    "静かで、いい夜になりそうです。",
                ],
            ],
            Festival::Halloween => [
                [
                    "おかしをくれないと、ねちゃうんだも。",
                    "かぼちゃのプリン、食べたいんだも。",
                ],
                [
                    "おかしをくれないと、いたずらするよ。",
                    "みんなの仮装、すてきだね。",
                ],
                [
                    "まじょのねこに、なったにゃ。",
                    "かぼちゃの顔、へんてこにゃ。",
                ],
                [
                    "おかしは、一人ひとつずつです。",
                    "こうもりが、少しこわいです。",
                ],
            ],
            Festival::Christmas => [
                [
                    "ケーキ、大きいのがいいんだも。",
                    "くつ下、大きいのにしたんだも。",
                ],
                [
                    "プレゼント、なにかな、楽しみだね。",
                    "大きな木が、きらきらだよ。",
                ],
                [
                    "木のかざり、つつきたくなるにゃ。",
                    "あったかい所で、ケーキにゃ。",
                ],
                [
                    "みんなに、おくり物をえらびました。",
                    "すてきなクリスマスですね。",
                ],
            ],
        };
        [mochi, sora, tsumugi, nami][who as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i16, month: i8, day: i8) -> i32 {
        let epoch = jiff::civil::date(1970, 1, 1);
        let to = jiff::civil::date(year, month, day);
        epoch.until(to).unwrap().get_days()
    }

    #[test]
    fn days_become_dates() {
        assert_eq!(date(day(2026, 12, 25)), jiff::civil::date(2026, 12, 25));
    }

    #[test]
    fn seasons_follow_the_months() {
        for (month, want) in [
            (1, Season::Winter),
            (3, Season::Spring),
            (5, Season::Spring),
            (6, Season::Summer),
            (9, Season::Autumn),
            (11, Season::Autumn),
            (12, Season::Winter),
        ] {
            assert_eq!(season(day(2027, month, 1)), want, "{month}");
        }
    }

    #[test]
    fn festivals_start_and_end_on_time() {
        for (month, d, want) in [
            (12, 9, None),
            (12, 10, Some(Festival::Christmas)),
            (12, 25, Some(Festival::Christmas)),
            (12, 26, None),
            (1, 1, Some(Festival::NewYear)),
            (1, 8, None),
            (2, 3, Some(Festival::Setsubun)),
            (2, 14, Some(Festival::Valentine)),
            (3, 3, Some(Festival::Dolls)),
            (4, 1, Some(Festival::Blossoms)),
            (5, 5, Some(Festival::Carps)),
            (7, 7, Some(Festival::Stars)),
            (8, 10, Some(Festival::Fireworks)),
            (9, 20, Some(Festival::Moon)),
            (10, 31, Some(Festival::Halloween)),
            (11, 1, None),
        ] {
            assert_eq!(festival(day(2027, month, d)), want, "{month}/{d}");
        }
    }

    #[test]
    fn every_festival_comes_once_a_year() {
        let start = day(2027, 1, 1);
        let mut seen: Vec<_> = (start..start + 365).filter_map(festival).collect();
        seen.dedup();
        assert_eq!(seen, Festival::ALL);
    }
}
