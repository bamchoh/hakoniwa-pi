//! 遊び。どこで、どんなときにできて、何と言うか。
use serde::{Deserialize, Serialize};

use crate::{
    villager::{Place, Who},
    world::Weather,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Play {
    Swing,
    Sand,
    Ball,
    Music,
    Read,
    Puddle,
    Snow,
    Bugs,
}

impl Play {
    pub const ALL: [Play; 8] = [
        Play::Swing,
        Play::Sand,
        Play::Ball,
        Play::Music,
        Play::Read,
        Play::Puddle,
        Play::Snow,
        Play::Bugs,
    ];

    /// この天気でできるか。`snow` は積もった雪 (0〜1)。
    pub fn fits(self, weather: Weather, snow: f32) -> bool {
        match self {
            Play::Puddle => weather == Weather::Rain,
            Play::Snow => snow > 0.3 && weather != Weather::Rain,
            Play::Sand | Play::Bugs => !weather.wet() && snow == 0.,
            _ => !weather.wet(),
        }
    }

    /// 1 度に遊べる数。
    pub fn seats(self) -> usize {
        match self {
            Play::Swing => 1,
            Play::Sand | Play::Ball | Play::Bugs => 2,
            _ => 4,
        }
    }

    pub fn place(self) -> Place {
        match self {
            Play::Swing => Place::Swing,
            Play::Sand => Place::Sandbox,
            Play::Read => Place::Tree,
            Play::Bugs => Place::Meadow,
            _ => Place::Plaza,
        }
    }

    /// 好み。
    pub fn taste(self, who: Who) -> f32 {
        let [mochi, sora, tsumugi, nami] = match self {
            Play::Swing => [0.05, 0.3, 0.1, 0.],
            Play::Sand => [0.15, 0.1, 0., 0.2],
            Play::Ball => [-0.1, 0.35, 0.2, -0.1],
            Play::Music => [0.2, 0.05, 0.25, 0.1],
            Play::Read => [0., -0.2, 0., 0.35],
            Play::Puddle => [0., 0.4, -0.5, 0.05],
            Play::Snow => [0.15, 0.4, -0.3, 0.1],
            Play::Bugs => [-0.05, 0.3, 0.3, 0.1],
        };
        [mochi, sora, tsumugi, nami][who as usize]
    }

    /// カードに出す名前。
    pub fn name(self) -> &'static str {
        match self {
            Play::Swing => "ブランコ",
            Play::Sand => "すなあそび",
            Play::Ball => "ボールあそび",
            Play::Music => "えんそう中",
            Play::Read => "どくしょ",
            Play::Puddle => "水たまりあそび",
            Play::Snow => "雪あそび",
            Play::Bugs => "虫とり",
        }
    }

    /// 言語モデルに伝える様子。
    pub fn doing(self, who: Who) -> &'static str {
        match self {
            Play::Swing => "ブランコにのっている",
            Play::Sand => "砂場でお城を作っている",
            Play::Ball => "広場でボールをついて遊んでいる",
            Play::Music => match who {
                Who::Mochi => "広場でたいこをたたいている",
                Who::Sora => "広場でタンバリンを鳴らしている",
                Who::Tsumugi => "広場でギターをひいている",
                Who::Nami => "広場で笛をふいている",
            },
            Play::Read => "木の下で絵本を読んでいる",
            Play::Puddle => "水たまりでぴょんぴょん遊んでいる",
            Play::Snow => "雪玉をころがして遊んでいる",
            Play::Bugs => "草むらであみを持って虫をさがしている",
        }
    }

    /// 日記の材料と、用意した文 (「〜した」まで)、書かれているべき語。
    pub fn story(self) -> (&'static str, &'static str, &'static [&'static str]) {
        match self {
            Play::Swing => (
                "ブランコにのった。",
                "ブランコを高くまでこいだ",
                &["ブランコ", "こい"],
            ),
            Play::Sand => (
                "砂場でお城を作った。",
                "砂場で大きなお城を作った",
                &["砂", "すな", "城"],
            ),
            Play::Ball => (
                "広場でボール遊びをした。",
                "広場でボール遊びをした",
                &["ボール"],
            ),
            Play::Music => (
                "広場で楽器をえんそうした。",
                "広場でたのしくえんそうした",
                &["楽器", "えんそう", "演奏", "音", "曲"],
            ),
            Play::Read => (
                "木の下で絵本を読んだ。",
                "木の下で絵本をゆっくり読んだ",
                &["本", "読"],
            ),
            Play::Puddle => (
                "水たまりで遊んだ。",
                "水たまりでたくさんはねた",
                &["水たまり"],
            ),
            Play::Snow => (
                "雪玉をころがして遊んだ。",
                "大きな雪玉をころがした",
                &["雪"],
            ),
            Play::Bugs => (
                "草むらで虫とりをした。",
                "草むらで虫とりをした",
                &["虫", "草むら"],
            ),
        }
    }

    /// 用意したひとこと。
    pub fn lines(self, who: Who) -> [&'static str; 2] {
        let [mochi, sora, tsumugi, nami] = match self {
            Play::Swing => [
                [
                    "ゆらゆら、ねむくなるんだも。",
                    "おしりが、ちょっときついんだも。",
                ],
                ["もっと高く、こいじゃうよ。", "風になったみたいだね。"],
                [
                    "ゆれるのは、きらいじゃないにゃ。",
                    "空が、ちかくなったにゃ。",
                ],
                ["そっと、こいでみます。", "少し高くて、どきどきします。"],
            ],
            Play::Sand => [
                ["おだんごみたいに、まるめるんだも。", "すなのケーキだも。"],
                [
                    "大きなお城ができるよ。",
                    "トンネル、つながるかな、楽しみだね。",
                ],
                ["ほるのは、とくいにゃ。", "すなの上は、あったかいにゃ。"],
                [
                    "お城のかたちを、ととのえます。",
                    "かべが、くずれないか心配です。",
                ],
            ],
            Play::Ball => [
                [
                    "ボール、おまんじゅうみたいだも。",
                    "ころころ、まってほしいんだも。",
                ],
                [
                    "見て見て、じょうずでしょうよ。",
                    "もっと高く、はずませるよ。",
                ],
                [
                    "まるいものは、おいかけるにゃ。",
                    "ボールは、わたさないにゃ。",
                ],
                [
                    "落とさないように、がんばります。",
                    "ころがっていかないか、心配です。",
                ],
            ],
            Play::Music => [
                [
                    "どんどこ、たのしいんだも。",
                    "たいこは、おなかにひびくんだも。",
                ],
                [
                    "しゃんしゃん、おどりたくなるよ。",
                    "みんなも、いっしょにうたおうよ。",
                ],
                ["気まぐれな曲を、ひくにゃ。", "いい音が、出たにゃ。"],
                ["ゆっくりの曲を、ふきます。", "きれいな音が、出ましたね。"],
            ],
            Play::Read => [
                [
                    "おやつの本が、すきなんだも。",
                    "つづきは、おひるねしてからだも。",
                ],
                [
                    "次のページ、どうなるのかな、気になるよ。",
                    "ぼうけんのお話、わくわくするね。",
                ],
                ["本の上で、ねたくなるにゃ。", "お魚の絵が、おいしそうにゃ。"],
                [
                    "もう一ページだけ、読みます。",
                    "このお話は、なんども読みました。",
                ],
            ],
            Play::Puddle => [
                [
                    "ぴちゃぴちゃ、つめたいんだも。",
                    "おなかまで、ぬれちゃったんだも。",
                ],
                ["それっ、大きくとぶよ。", "ばしゃんって、いい音だね。"],
                ["しかたなく、とんであげるにゃ。", "足だけ、ぬらすにゃ。"],
                ["長ぐつなら、へいきです。", "水のわが、ひろがりますね。"],
            ],
            Play::Snow => [
                ["おもちみたいな、雪だも。", "ころころ、大きくなったんだも。"],
                ["大きな雪だまにするよ。", "雪って、ふわふわだね。"],
                ["手が、つめたいにゃ。", "だれかに、ぽいっとなげるにゃ。"],
                [
                    "雪だるまの頭に、ちょうどいいです。",
                    "まんまるに、ととのえます。",
                ],
            ],
            Play::Bugs => [
                ["虫さん、どこにいるんだも。", "そうっと、あるくんだも。"],
                [
                    "どんな虫がいるかな、わくわくするね。",
                    "葉っぱのうら、見てみるよ。",
                ],
                [
                    "うごくものは、見のがさないにゃ。",
                    "しずかに、しのびよるにゃ。",
                ],
                ["見たら、にがしてあげます。", "草のかげを、さがしてみます。"],
            ],
        };
        [mochi, sora, tsumugi, nami][who as usize]
    }
}
