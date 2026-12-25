//! 2 匹の会話。片方ずつではなく、短い台本としてまとめて作る。
//!
//! 台本は 1 行に 1 つのせりふで、「名前：せりふ」と書く。
use crate::{
    memory::Memory,
    season::festival,
    talk::{CHAT, Prompt, scene, sound_words, story},
    villager::Who,
    world::{EventKind, Rng, Weather, World},
};

pub type Script = Vec<(Who, String)>;

/// 1 つのせりふの長さ。
const LINE: (usize, usize) = (2, 28);
const COUNT: (usize, usize) = (3, 5);

const ANY: &[&str] = &[
    "そら：ねえ、あの雲、なにに見える？|もち：おっきなパンだも。|そら：もちにも、ちょっと似てるよ。|もち：じゃあ、パンを食べてるもちだも。",
    "もち：おなかがすいただも。|そら：さっき、食べたばかりだよね？|もち：さっきは、さっきだも。",
    "そら：かけっこしようよ！|もち：ゴールに、おやつはあるだも？|そら：ないよ。|もち：じゃあ、ここで応援するだも。",
    "もち：いいにおいがするだも。|そら：あ、さっき花のそばを通ったよ。|もち：食べられる花だも？|そら：見るだけの花だよ！",
    "そら：もちは、なんでそんなにのんびりなの？|もち：いそぐと、おなかがへるだも。|そら：のんびりでも、へってるよね？|もち：ばれただも。",
    "つむぎ：そこ、いちばん日が当たるにゃ。|もち：半分こ、するだも？|つむぎ：…しっぽの分だけ、ゆずるにゃ。",
    "もち：つむぎは、いつ起きてるだも？|つむぎ：今、起きてるにゃ。|もち：目が、しまってるだも。",
    "もち：おやつ、ひとつあげるだも。|つむぎ：べつに、ほしくないにゃ。|もち：じゃあ、食べちゃうだも。|つむぎ：…やっぱり、もらうにゃ。",
    "つむぎ：ひまにゃ。|もち：いっしょに、ごろごろするだも？|つむぎ：それは、いそがしくなるにゃ。",
    "もち：つむぎのひげ、りっぱだも。|つむぎ：今ごろ気づいたにゃ？|もち：パンくずが、ついてるだも。|つむぎ：早く言うにゃ！",
    "なみ：もちさん、朝ごはんは食べましたか？|もち：三回、食べただも。|なみ：それは、朝ごはんではない分もありますね。",
    "もち：野菜は、いつ食べられるだも？|なみ：まだ、育っているところです。|もち：応援したら、早くなるだも？|なみ：水やりなら、早くなるかもしれません。",
    "なみ：もちさん、そこはぬれていますよ。|もち：どうりで、ひんやりするだも。|なみ：先に、立ちましょうか。",
    "もち：なみは、心配ごとがあるだも？|なみ：はい、心配ごとがないのが心配です。|もち：おやつを食べると、なおるだも。",
    "なみ：池の魚と、目が合いました。|もち：なんて言ってただも？|なみ：たぶん、食べないで、です。|もち：…聞かなかったことにするだも。",
    "そら：つむぎ、いっしょに走ろう！|つむぎ：走る理由がないにゃ。|そら：あ、ちょうちょ！|つむぎ：どこにゃ！",
    "つむぎ：今のは、ころんだんじゃないにゃ。|そら：え、ころんだの？|つむぎ：…見てなかったなら、いいにゃ。",
    "そら：つむぎは、なにがいちばん好き？|つむぎ：ひとりの時間にゃ。|そら：じゃあ、またあとでね。|つむぎ：…もう少し、いてもいいにゃ。",
    "そら：四つ葉、見つけたよ！|つむぎ：これ、三つ葉が重なってるにゃ。|そら：じゃあ、二倍うれしいね。",
    "つむぎ：そらの耳は、よく聞こえるにゃ？|そら：うん、おなかの音も聞こえるよ。|つむぎ：…今のは、忘れるにゃ。",
    "そら：なみ、あっちまで競走しよう！|なみ：準備運動は、しましたか？|そら：えっ、今から？|なみ：十分ほど、かかります。",
    "なみ：ペンギンは、空を飛べないのです。|そら：でも、水の中では飛んでるよね？|なみ：…その考えは、すてきですね。",
    "そら：海の向こうには、なにがあるの？|なみ：たぶん、べつの海があります。|そら：その向こうは？|なみ：…とても、遠いと思います。",
    "なみ：そらさん、葉っぱがついています。|そら：これは、かざりだよ！|なみ：では、もう一枚つけましょうか。",
    "そら：なみの心配ごとって、いくつあるの？|なみ：今日は、三つだけです。|そら：少ないね！|なみ：四つめは、それが少ないことです。",
    "つむぎ：魚は、いつ釣れるにゃ？|なみ：待っていれば、そのうちです。|つむぎ：待つのは、まかせるにゃ。|なみ：食べるのは、まかせないのですね。",
    "なみ：つむぎさん、そこは通り道です。|つむぎ：通れば、いいにゃ。|なみ：では、またいで失礼します。",
    "つむぎ：なみは、なんでまじめにゃ？|なみ：まじめに考えたことが、ありません。|つむぎ：それは、まじめじゃないにゃ。",
    "なみ：少し、寒くないですか？|つむぎ：ペンギンが言うことじゃないにゃ。|なみ：つむぎさんが、心配なのです。|つむぎ：…となり、来てもいいにゃ。",
    "つむぎ：なでても、いいにゃ。|なみ：では、三回なでますね。|つむぎ：数えなくて、いいにゃ。",
];
const RAIN: &[&str] = &[
    "そら：水たまり、どっちが遠くまでとべるかな？|もち：まん中に入るのは、得意だも。|そら：それは、落ちてるだけだよ！",
    "つむぎ：雨は、きらいにゃ。|もち：雨の音は、よく眠れるだも。|つむぎ：…それは、そうにゃ。",
    "もち：雨は、どんな味だも？|なみ：飲んではいけませんよ。|もち：もう、飲んじゃっただも。",
    "そら：かえるの声、聞こえる？|つむぎ：おなかの音かもしれないにゃ。|そら：だれの？|つむぎ：…かえるのにゃ。",
    "なみ：畑には、うれしい雨ですね。|そら：じゃあ、野菜は今、わらってる？|なみ：はい、葉っぱがゆれています。",
    "なみ：かさは、持ちましたか？|つむぎ：なみのに、入れてもらうにゃ。|なみ：では、少し寄ってください。",
];
const SNOW: &[&str] = &[
    "そら：雪だるま、作ろう！|もち：頭は、おにぎりがいいだも。|そら：とけたら、どうするの？|もち：とける前に、食べるだも。",
    "もち：雪が、わたあめに見えるだも。|つむぎ：冷たいだけにゃ。|もち：ほんとに、味がしないだも。",
    "なみ：雪道は、小またで歩くのです。|もち：いつも、その歩き方だも。|なみ：…生まれつきです。",
    "そら：見て、足あとがついたよ！|つむぎ：こっちは、ついてないにゃ。|そら：まだ、一歩も歩いてないからだね。",
    "なみ：雪は、少しなつかしいです。|そら：なみの生まれた所にも、あったの？|なみ：見わたすかぎり、ありました。",
    "つむぎ：なみは、寒くないにゃ？|なみ：ちょうどいいくらいです。|つむぎ：じゃあ、風よけになるにゃ。",
];

/// 台本を読む。知らない名前や、形のちがう行があれば `None`。
pub fn read(text: &str) -> Option<Script> {
    text.split(['\n', '|'])
        .map(|line| {
            let (name, said) = line.trim().split_once('：')?;
            let who = Who::ALL.into_iter().find(|w| w.name() == name.trim())?;
            Some((who, said.trim().to_string()))
        })
        .collect()
}

fn cast(script: &Script, a: Who, b: Who) -> bool {
    let both = [a, b]
        .iter()
        .all(|who| script.iter().any(|line| line.0 == *who));
    both && script.windows(2).all(|w| w[0].0 != w[1].0)
        && script.iter().all(|line| [a, b].contains(&line.0))
}

/// その子らしい話し方か。
fn in_character(who: Who, said: &str) -> bool {
    let Some(body) = said.strip_suffix(['。', '？', '！', '…']) else {
        return false;
    };
    let body = body.trim_end_matches(['。', '？', '！', '…']);
    let ends = |list: &[&str]| list.iter().any(|e| body.ends_with(e));
    const POLITE: &[&str] = &[
        "です",
        "ます",
        "ました",
        "でした",
        "ません",
        "でしょう",
        "ましょう",
        "ください",
    ];
    match who {
        Who::Mochi => ends(&["だも"]),
        Who::Tsumugi => ends(&["にゃ"]),
        Who::Sora => !ends(&["だも", "にゃ"]) && !ends(POLITE),
        Who::Nami => {
            let body = body.trim_end_matches(['ね', 'よ', 'か', 'が']);
            POLITE.iter().any(|e| body.ends_with(e))
        }
    }
}

/// 使える台本か。1 つでも変なせりふがあれば、全部やめる。
pub fn accept(a: Who, b: Who, raw: &str) -> Option<String> {
    let script = read(raw.trim())?;
    let (low, high) = LINE;
    let good = |(who, said): &(Who, String)| {
        (low..=high).contains(&said.chars().count())
            && sound_words(said)
            && in_character(*who, said)
    };
    let fits = (COUNT.0..=COUNT.1).contains(&script.len());
    let fresh = (1..script.len()).all(|i| script[..i].iter().all(|old| old.1 != script[i].1));
    (fits && fresh && cast(&script, a, b) && script.iter().all(good)).then(|| write(&script))
}

fn write(script: &Script) -> String {
    let lines: Vec<_> = script
        .iter()
        .map(|(who, said)| format!("{}：{said}", who.name()))
        .collect();
    lines.join("\n")
}

/// 用意した台本。
pub(crate) fn prepared(a: Who, b: Who, world: &World, rng: &mut Rng) -> String {
    let weather = match world.weather {
        Weather::Rain => RAIN,
        Weather::Snow => SNOW,
        _ => &[],
    };
    let list: Vec<_> = weather
        .iter()
        .chain(ANY)
        .filter_map(|text| read(text))
        .filter(|script| cast(script, a, b))
        .collect();
    let i = (rng.next() * list.len() as f32) as usize;
    write(&list[i.min(list.len() - 1)])
}

fn character(who: Who) -> &'static str {
    match who {
        Who::Mochi => {
            "もち (くま): のんびり屋で食いしんぼう。どんな話も、食べ物か昼寝にたどりつく。やさしい。どのせりふも「だも。」「だも？」「だも！」で終える。例:「それ、おいしいだも？」"
        }
        Who::Sora => {
            "そら (うさぎ): 元気で知りたがり。よく質問し、少し早とちり。自分のことを「ぼく」や「わたし」と言わない。「〜だよ。」「〜だね。」「〜かな？」「〜しよう！」のような、くだけた話し方。"
        }
        Who::Tsumugi => {
            "つむぎ (ねこ): 気まぐれでそっけないが、本当はうれしがり。自分のことは「わたし」と言う。どのせりふも「にゃ。」「にゃ？」「にゃ！」で終える。例:「べつに、待ってないにゃ。」"
        }
        Who::Nami => {
            "なみ (ペンギン): まじめで心配性。まじめすぎて少しずれている。自分のことは「わたし」と言う。相手を「もちさん」のように呼ぶ。どのせりふも「です」「ます」「ました」「ません」「ですね」「ますか？」のような、ていねいな形で終える。"
        }
    }
}

/// 今日のできごと。お客さんは、何度目かも伝える。
fn today(who: Who, world: &World, memory: &Memory) -> Vec<String> {
    let events = memory.today(who, world.clock.day);
    events
        .iter()
        .map(|e| {
            let fact = story(who, e.kind).0;
            match e.kind {
                EventKind::Saw(visit) => match memory.sight(who, visit).times {
                    0 | 1 => format!("{fact}(見たのは、はじめて)"),
                    n => format!("{fact}(見たのは、{n}回目)"),
                },
                _ => fact,
            }
        })
        .collect()
}

/// 話のきっかけ。毎回ちがう話になるように、1 つだけ選ぶ。
fn spark(a: Who, b: Who, world: &World, memory: &Memory) -> String {
    let (a_name, b_name) = (a.name(), b.name());
    let mut list = vec![
        format!("{a_name}が、今ここで見つけた小さなものを{b_name}に見せる"),
        format!("{a_name}が、ふと気になった小さなふしぎを{b_name}に聞く"),
        format!("{a_name}が、{b_name}のいつものくせについて話す"),
        format!("{a_name}が、あとでいっしょにしたいことにさそう"),
        "今の天気や季節で、したくなること".to_string(),
    ];
    // その日のできごとを、多めに話す
    for (who, other) in [(a, b), (b, a)] {
        for fact in today(who, world, memory) {
            list.push(format!(
                "{}の今日のできごと「{fact}」について、{}が聞くか、つっこむ",
                who.name(),
                other.name()
            ));
        }
    }
    if let Some(festival) = festival(world.clock.day) {
        list.push(format!("{}のこと", festival.name()));
    }
    if let Some(work) = world.island.making() {
        list.push(format!("みんなで作っている{}のこと", work.name()));
    }
    let minute = f64::from(world.clock.day) * 1440. + f64::from(world.clock.hour) * 60.;
    let mut rng = Rng::new(minute as u64 ^ 0x5a17);
    rng.next();
    let i = (rng.next() * list.len() as f32) as usize;
    list.swap_remove(i.min(list.len() - 1))
}

pub fn prompt(a: Who, b: Who, world: &World, memory: &Memory) -> Prompt {
    let system = format!(
        "小さな島でのんびりくらす動物たちの、短い会話の台本を書く。眺めている人が、くすっと笑うか、ほっとする会話にする。\n\n\
         登場するのは、この2匹だけ。\n- {}\n- {}\n\n\
         会話の作り方:\n\
         - 2匹が交互に話す。せりふは全部で3つか4つ。\n\
         - どのせりふも、すぐ前のせりふに直接こたえる。質問には答え、答えには反応する。話を急に変えない。\n\
         - 話すことは1つだけ。最後のせりふは、性格の出た小さなおちか、あたたかい一言にする。\n\
         - ありきたりな感想だけにせず、目に見える具体的なものを出す。\n\
         - 声に出して自然な日本語にする。意味のはっきりしない言い回しは使わない。\n\
         - 渡した「今日のできごと」にないことを、今日あったことのように言わない。",
        character(a),
        character(b)
    );
    let rules = "書き方の決まり: 1つのせりふは25文字まで。ひらがな、カタカナ、漢字、「、」「。」「？」「！」「…」だけで書き、\
                 数字、英字、かぎかっこは使わない。どのせりふも「。」「？」「！」のどれかで終える。小さな子も見る、おだやかな話にする。"
        .to_string();
    // この 2 匹とはちがう組の会話を見せて、写させない
    let examples = [
        "もち：おやつ、ひとつあげるだも。|つむぎ：べつに、ほしくないにゃ。|もち：じゃあ、食べちゃうだも。|つむぎ：…やっぱり、もらうにゃ。",
        "そら：なみの心配ごとって、いくつあるの？|なみ：今日は、三つだけです。|そら：少ないね！|なみ：四つめは、それが少ないことです。",
        "なみ：池の魚と、目が合いました。|もち：なんて言ってただも？|なみ：たぶん、食べないで、です。|もち：…聞かなかったことにするだも。",
    ]
    .iter()
    .filter_map(|text| read(text))
    .filter(|script| !cast(script, a, b))
    .map(|script| ("別の2匹の会話".to_string(), write(&script)))
    .take(2)
    .collect();
    let mut user = format!("今の場面: {}", scene(a, world));
    for who in [a, b] {
        let facts = today(who, world, memory);
        let facts = if facts.is_empty() {
            "まだ何もない。".to_string()
        } else {
            facts.concat()
        };
        user += &format!("\n{}の今日のできごと: {facts}", who.name());
    }
    let close = match memory.friendship(a, b) {
        0..=39 => "少しずつ仲良くなっているところ",
        40..=69 => "仲良し",
        _ => "とても仲良し",
    };
    user += &format!(
        "\n2匹の仲: {close}\n話のきっかけ: {}\n{}から話し始める。",
        spark(a, b, world, memory),
        a.name()
    );
    Prompt {
        system,
        examples,
        user,
        grammar: String::new(),
        rules,
        diary: false,
        cast: Some([a, b]),
        model: CHAT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        visit::Visit,
        world::{Clock, Event},
    };
    use std::collections::HashSet;

    fn world(weather: Weather) -> World {
        let mut w = World::new(Clock { day: 7, hour: 12. }, 1);
        w.weather = weather;
        w
    }

    fn pairs() -> impl Iterator<Item = (Who, Who)> {
        let all = Who::ALL.into_iter().flat_map(|a| Who::ALL.map(|b| (a, b)));
        all.filter(|(a, b)| a != b)
    }

    #[test]
    fn every_prepared_script_passes_accept() {
        for text in ANY.iter().chain(RAIN).chain(SNOW) {
            let script = read(text).expect(text);
            let (a, b) = (script[0].0, script[1].0);
            assert_eq!(accept(a, b, text), Some(write(&script)), "{text}");
        }
    }

    #[test]
    fn every_pair_has_many_prepared_scripts() {
        for (a, b) in pairs() {
            for weather in [Weather::Sunny, Weather::Rain, Weather::Snow] {
                let (w, mut rng) = (world(weather), Rng::new(3));
                let seen: HashSet<_> = (0..200).map(|_| prepared(a, b, &w, &mut rng)).collect();
                let count = if weather.wet() { 6 } else { 5 };
                assert_eq!(seen.len(), count, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn one_bad_line_spoils_the_script() {
        let ok = |text: &str| accept(Who::Mochi, Who::Nami, text).is_some();
        assert!(ok(
            "なみ：雲が出てきました。\nもち：パンみたいだも？\nなみ：雨の雲ですよ。"
        ));
        for bad in [
            // 続かない
            "なみ：雲が出てきました。\nもち：パンみたいだも。",
            // 同じ子が続けて話す
            "なみ：雲が出てきました。\nなみ：雨です。\nもち：パンみたいだも。",
            // ほかの子が出てくる
            "なみ：雲が出てきました。\nもち：パンだも。\nそら：ほんとだね。",
            // 話し方がちがう
            "なみ：雲が出てきたよ。\nもち：パンみたいだも。\nなみ：雨の雲ですよ。",
            "なみ：雲が出てきました。\nもち：パンみたいだね。\nなみ：雨の雲ですよ。",
            // 同じことを言う
            "なみ：雲が出てきました。\nもち：パンだも。\nなみ：雲が出てきました。",
            // 使えない文字、暗い話
            "なみ：雲がAです。\nもち：パンだも。\nなみ：雨ですよ。",
            "なみ：事故がありました。\nもち：パンだも。\nなみ：雨ですよ。",
            "雲が出てきました。",
            "",
        ] {
            assert!(!ok(bad), "{bad}");
        }
    }

    #[test]
    fn the_writer_is_told_about_both() {
        let (w, mut m) = (world(Weather::Sunny), Memory::default());
        let mut saw = |day, who, kind| {
            m.record(&Event {
                day,
                hour: 9.,
                who,
                kind,
            });
        };
        saw(5, Who::Nami, EventKind::Saw(Visit::Whale));
        saw(7, Who::Nami, EventKind::Saw(Visit::Whale));
        saw(7, Who::Mochi, EventKind::Overslept);
        let p = prompt(Who::Mochi, Who::Nami, &w, &m);
        assert_eq!(p.cast, Some([Who::Mochi, Who::Nami]));
        assert!(p.system.contains("くま") && p.system.contains("ペンギン"));
        assert!(
            p.user.contains("ねぼう") && p.user.contains("2回目"),
            "{}",
            p.user
        );
        for (_, text) in &p.examples {
            assert!(!cast(&read(text).unwrap(), Who::Mochi, Who::Nami));
        }
    }

    #[test]
    fn what_they_talk_about_changes() {
        let m = Memory::default();
        let mut w = world(Weather::Sunny);
        let mut seen = HashSet::new();
        for i in 0..40 {
            w.clock.hour = 8. + i as f32 * 0.2;
            seen.insert(spark(Who::Sora, Who::Mochi, &w, &m));
        }
        assert!(seen.len() >= 5, "{}", seen.len());
    }
}
