//! 言語モデルへの頼み方、返事の検査、用意した文、話す間合い。
use crate::{
    island::Work,
    memory::Memory,
    season::{festival, season},
    villager::{Action, Gear, Place, Who},
    world::{Event, EventKind, Rng, Weather, World},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Topic {
    /// ひとりごと。
    Mutter(Who),
    /// `heard` があれば、それへの返事。
    Chat {
        from: Who,
        to: Who,
        heard: Option<String>,
    },
    /// 書く子と、書く日。
    Diary(Who, i32),
}

impl Topic {
    pub fn who(&self) -> Who {
        match self {
            Topic::Mutter(who) | Topic::Diary(who, _) | Topic::Chat { from: who, .. } => *who,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub system: String,
    /// 見本のやりとり。
    pub examples: Vec<(String, String)>,
    pub user: String,
    /// 出してよい文字と長さ (GBNF)。
    pub grammar: String,
    /// 出してよい文字と長さを、ことばで書いたもの (Claude に使う)。
    pub rules: String,
    pub diary: bool,
}

/// 文に使ってよい文字。英語や記号の混ざった文を出させない。
const LETTERS: &str = "[ぁ-ゖァ-ヺー一-龠々〜、！？…]";
/// ひとことの長さ (文末の決まり文句を除く)。
const LINE: (usize, usize) = (4, 24);
const SENTENCE: (usize, usize) = (6, 34);

impl Who {
    /// 文の終わり方。
    fn endings(self) -> &'static [&'static str] {
        match self {
            Who::Mochi => &["だも。"],
            Who::Sora => &["だよ。", "だね。", "よ。", "ね。"],
            Who::Tsumugi => &["にゃ。"],
            Who::Nami => &[
                "です。",
                "ます。",
                "ました。",
                "ですね。",
                "ますね。",
                "ましたね。",
            ],
        }
    }

    fn character(self) -> &'static str {
        match self {
            Who::Mochi => "くまの「もち」。のんびり屋で、食べることと昼寝が好き",
            Who::Sora => "うさぎの「そら」。元気で知りたがり。散歩と花が好き",
            Who::Tsumugi => "ねこの「つむぎ」。気まぐれで、日なたぼっこが好き",
            Who::Nami => "ペンギンの「なみ」。まじめで少し心配性。釣りと畑が好き",
        }
    }

    /// 場面と、それに合うせりふ。
    fn examples(self) -> [(&'static str, &'static str); 3] {
        match self {
            Who::Mochi => [
                (
                    "朝。家の前で日なたぼっこをしている。",
                    "ぽかぽかで、もう眠くなってきただも。",
                ),
                (
                    "昼。畑でトマトがとれた。",
                    "まっかなトマト、おいしそうだも。",
                ),
                (
                    "夕方。そらが「きれいな花を見つけたよ。」と言った。",
                    "いいにおいの花、見てみたいんだも。",
                ),
            ],
            Who::Sora => [
                (
                    "朝。広場でちょうちょを見つけた。",
                    "わあ、きいろい羽がきれいだね。",
                ),
                ("昼。畑でトマトがとれた。", "見て見て、まっかなトマトだよ。"),
                (
                    "夕方。もちが「いっしょに昼寝するだも。」と言った。",
                    "いいね、木のかげがすずしいよ。",
                ),
            ],
            Who::Tsumugi => [
                (
                    "朝。広場でちょうちょを見つけた。",
                    "ひらひら、つかまえたくなるにゃ。",
                ),
                (
                    "昼。木のかげでごろごろしている。",
                    "今日はもう、なにもしないにゃ。",
                ),
                (
                    "夕方。なみが「魚が釣れました。」と言った。",
                    "そのお魚、ひとくちほしいにゃ。",
                ),
            ],
            Who::Nami => [
                ("朝。畑に水をやっている。", "芽が出ているか、少し心配です。"),
                (
                    "昼。池で釣りをしている。",
                    "うきが動くまで、じっと待ちます。",
                ),
                (
                    "夕方。そらが「いっしょに走ろうよ。」と言った。",
                    "ころばないように、気をつけますね。",
                ),
            ],
        }
    }
}

fn time_word(hour: f32) -> &'static str {
    match hour {
        h if h < 5. => "夜中",
        h if h < 10. => "朝",
        h if h < 15. => "昼",
        h if h < 18.5 => "夕方",
        _ => "夜",
    }
}

/// していることか、いる場所。
fn plainly(who: Who, action: Action, place: Place) -> &'static str {
    match (action, place) {
        (Action::Nap, _) => "うとうとしている",
        (Action::Fish, _) => "池で釣りをしている",
        (Action::Farm, _) | (_, Place::Field) => "畑のそばにいる",
        (Action::Eat, Place::Home(_)) => "家でごはんを食べている",
        (Action::Eat, _) => "広場でおやつを食べている",
        (Action::Sunbathe, _) => "日なたぼっこをしている",
        (Action::Walk, _) => "島を散歩している",
        (Action::Play(play), _) => play.doing(who),
        (_, Place::Pond) => "池のそばにいる",
        (_, Place::Tree) => "大きな木の下にいる",
        (_, Place::Home(_)) => "家の前にいる",
        (_, Place::Plaza | Place::Site(_)) => "広場にいる",
        (_, Place::Swing) => "ブランコのそばにいる",
        (_, Place::Sandbox) => "砂場のそばにいる",
        (_, Place::Meadow) => "草むらにいる",
    }
}

/// 今の場面を短く言う。
fn scene(who: Who, world: &World) -> String {
    let v = world.get(who);
    let doing = match (v.action, v.place) {
        (Action::Farm, _) => match v.harvest {
            Some((_, crop)) => format!("畑で{}をとっている", crop.name()),
            None => "畑で野菜を育てている".into(),
        },
        (Action::Build, Place::Site(work)) => format!("{}を作っている", work.name()),
        (Action::Idle, Place::Site(work)) => format!("{}のそばにいる", work.name()),
        _ => plainly(who, v.action, v.place).into(),
    };
    let sky = match world.weather {
        Weather::Sunny => "晴れた",
        Weather::Cloudy => "くもりの",
        Weather::Rain => "雨の",
        Weather::Snow => "雪の降る",
    };
    let gear = match v.gear(world.weather.wet()) {
        Gear::None => "",
        Gear::Umbrella => "かさをさして、",
        Gear::Raincoat => "カッパを着て、",
    };
    let (day, hour) = (world.clock.day, world.clock.hour);
    let season = season(day).name();
    let mut text = format!("{season}の{sky}{}。{gear}{doing}。", time_word(hour));
    // 行事の話ばかりにならないように、1 分おきに伝える
    if let Some(festival) = festival(day)
        && ((hour * 60.) as u32).is_multiple_of(2)
    {
        text += &format!("島は{}。", festival.sight());
    }
    text
}

/// 日記の材料と、用意した文、書かれているべき語。
fn story(who: Who, kind: EventKind) -> (String, String, Vec<&'static str>) {
    let (fact, plain, words): (String, &str, &[&'static str]) = match kind {
        EventKind::Woke => (
            "朝、早く起きた。".into(),
            "朝は気持ちよく起きた",
            &["朝", "起き"],
        ),
        EventKind::Overslept => (
            "朝、ねぼうした。".into(),
            "朝はすっかりねぼうした",
            &["朝", "ねぼう", "寝"],
        ),
        EventKind::Fished(true) => (
            "池で魚を釣った。".into(),
            "池で大きな魚が釣れた",
            &["釣", "魚", "池"],
        ),
        EventKind::Fished(false) => (
            "池で釣りをしたが、釣れなかった。".into(),
            "池で釣りをしたけれど、だめだった",
            &["釣", "魚", "池"],
        ),
        EventKind::Farmed => (
            "畑の世話をした。".into(),
            "畑の野菜に水をやった",
            &["畑", "野菜", "水や"],
        ),
        EventKind::Ate => (
            "おいしいごはんを食べた。".into(),
            "ごはんがとてもおいしかった",
            &["食べ", "ごはん", "おいし"],
        ),
        EventKind::Napped => (
            "木の下で昼寝をした。".into(),
            "木の下でぐっすり昼寝をした",
            &["寝", "眠", "木の"],
        ),
        EventKind::Sunbathed => (
            "日なたぼっこをした。".into(),
            "日なたぼっこでぽかぽかした",
            &["日なた", "ぽかぽか"],
        ),
        EventKind::Enjoyed(f) => {
            let (fact, plain, words) = f.story();
            (fact.into(), plain, words)
        }
        EventKind::Played(play) => {
            let (fact, plain, words) = play.story();
            (fact.into(), plain, words)
        }
        EventKind::Harvested(crop) => {
            let name = crop.name();
            let plain = format!("畑で{name}がたくさんとれた");
            let fact = format!("畑で{name}をしゅうかくした。");
            return (fact, ending(who, &plain), vec![name, "畑", "とれ"]);
        }
        EventKind::Helped(work) => {
            let name = work.name();
            let plain = format!("{name}を作るのを手伝った");
            let fact = format!("みんなで{name}を作っている。その手伝いをした。");
            return (fact, ending(who, &plain), vec![name, "作", "手伝"]);
        }
        EventKind::Built(work) => {
            let name = work.name();
            let plain = format!("みんなで作った{name}が完成した");
            let fact = format!("みんなで作っていた{name}が完成した。");
            return (fact, ending(who, &plain), vec![name, "完成", "作"]);
        }
        EventKind::Caught(Some(bug)) => {
            let name = bug.name();
            let plain = format!("草むらで{name}をつかまえた");
            let fact = format!("草むらで{name}をつかまえて、にがしてあげた。");
            return (fact, ending(who, &plain), vec![name, "虫", "草むら"]);
        }
        EventKind::Caught(None) => (
            "草むらで虫とりをしたが、にげられた。".into(),
            "虫とりをしたけれど、にげられた",
            &["虫", "にげ"],
        ),
        EventKind::Saw(visit) => {
            let (fact, plain, words) = visit.story();
            (fact.into(), plain, words)
        }
        EventKind::RainStarted => ("雨が降った。".into(), "とちゅうで雨が降ってきた", &["雨"]),
        EventKind::SnowStarted => ("雪が降った。".into(), "とちゅうで雪が降ってきた", &["雪"]),
        EventKind::Walked => (
            "島を散歩した。".into(),
            "島をのんびり歩いた",
            &["歩", "散歩", "島"],
        ),
        EventKind::Chatted(other) => {
            let fact = format!("{}とおしゃべりをした。", other.name());
            let plain = format!("{}とたくさんおしゃべりをした", other.name());
            return (
                fact,
                ending(who, &plain),
                vec![other.name(), "話", "しゃべ"],
            );
        }
    };
    (fact, ending(who, plain), words.to_vec())
}

/// 「〜した」で終わる文を、その子の言い方にする。
fn ending(who: Who, plain: &str) -> String {
    match who {
        Who::Mochi => format!("{plain}んだも。"),
        Who::Sora => format!("{plain}よ。"),
        Who::Tsumugi => format!("{plain}にゃ。"),
        Who::Nami => format!("{plain}のです。"),
    }
}

/// 日記に書くできごと。めずらしいものを先にして 3 つまで、起きた順に並べる。
fn highlights<'a>(events: &[&'a Event]) -> Vec<&'a Event> {
    let rank = |kind: EventKind| match kind {
        EventKind::Fished(true) | EventKind::Caught(Some(_)) | EventKind::Saw(_) => 0,
        EventKind::Enjoyed(_) | EventKind::Built(_) | EventKind::Harvested(_) => 0,
        EventKind::Chatted(_) => 1,
        EventKind::Overslept => 2,
        EventKind::Played(_) | EventKind::Helped(_) => 2,
        EventKind::Fished(false) | EventKind::Caught(None) | EventKind::Farmed => 3,
        EventKind::RainStarted | EventKind::SnowStarted => 4,
        EventKind::Napped | EventKind::Sunbathed => 5,
        EventKind::Walked | EventKind::Ate => 6,
        EventKind::Woke => 7,
    };
    let mut list = events.to_vec();
    list.sort_by_key(|e| rank(e.kind));
    list.truncate(3);
    list.sort_by(|a, b| a.hour.total_cmp(&b.hour));
    list
}

pub fn prompt(topic: &Topic, world: &World, memory: &Memory) -> Prompt {
    let who = topic.who();
    let endings = who.endings().map_quoted();
    let ending_hint = who.endings()[0].trim_end_matches('。');
    if let Topic::Diary(_, day) = topic {
        let today = memory.today(who, *day);
        let facts: String = highlights(&today)
            .iter()
            .map(|e| story(who, e.kind).0)
            .collect();
        let example = format!(
            "{}{}",
            story(who, EventKind::Farmed).1,
            match who {
                Who::Mochi => "そらと食べたパンが、とてもおいしかったんだも。",
                Who::Sora => "もちと食べたパンが、とってもおいしかったよ。",
                Who::Tsumugi => "そらにもらったパンが、なかなかおいしかったにゃ。",
                Who::Nami => "もちと食べたパンが、とてもおいしかったです。",
            }
        );
        let (low, high) = SENTENCE;
        return Prompt {
            system: format!(
                "あなたは島でくらす、{}。文の終わりは「{ending_hint}」。今日のできごとだけを使って、短い日記を2文で書く。",
                who.character()
            ),
            examples: vec![("畑の世話をした。友だちとパンを食べた。".into(), example)],
            user: facts,
            grammar: format!("root ::= s s\ns ::= c{{{low},{high}}} ({endings})\nc ::= {LETTERS}"),
            rules: rules(who, 2, high),
            diary: true,
        };
    }
    let mut user = scene(who, world);
    if let Topic::Chat { to, heard, .. } = topic {
        user = match heard {
            Some(line) => format!("{user}{}が「{line}」と言った。返事をする。", to.name()),
            None => format!("{user}{}に話しかける。", to.name()),
        };
    }
    let (low, high) = LINE;
    Prompt {
        system: format!(
            "あなたは島でくらす、{}。文の終わりは「{ending_hint}」。場面に合うせりふを1つだけ、短く言う。",
            who.character()
        ),
        examples: who.examples().map(|(q, a)| (q.into(), a.into())).to_vec(),
        user,
        grammar: format!("root ::= c{{{low},{high}}} ({endings})\nc ::= {LETTERS}"),
        rules: rules(who, 1, high),
        diary: false,
    }
}

fn rules(who: Who, sentences: usize, high: usize) -> String {
    let endings: Vec<_> = who.endings().iter().map(|e| format!("「{e}」")).collect();
    // 検査の上限ちょうどは捨てられるので、余裕を持たせる
    format!(
        "書く文はちょうど{sentences}つ。1つの文は{}文字まで。どの文も必ず{}で終える。\
         「。」は文の終わりだけに使う。ひらがな、カタカナ、漢字、「、」だけで書き、数字、英字、かぎかっこ、改行は使わない。\
         小さな子も見る、おだやかな島の話にする。説明や前置きは付けず、本文だけを答える。",
        high - 4,
        endings.join("か")
    )
}

trait Quoted {
    fn map_quoted(self) -> String;
}

impl Quoted for &[&str] {
    fn map_quoted(self) -> String {
        let list: Vec<_> = self.iter().map(|e| format!("\"{e}\"")).collect();
        list.join(" | ")
    }
}

fn letter(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ヺ' | 'ー' | '一'..='龠' | '々' | '〜' | '、' | '！' | '？' | '…' | '。')
}

/// 意味の通らない繰り返しがあるか。
fn stutters(text: &str) -> bool {
    let c: Vec<char> = text.chars().collect();
    let again = |n: usize, times: usize| {
        (0..c.len().saturating_sub(n * times - 1))
            .any(|i| (n..n * times).all(|k| c[i + k] == c[i + k % n]))
    };
    let odd = [
        "をを",
        "がが",
        "にに",
        "へへ",
        "でで",
        "だだ",
        "、、",
        "てを",
        "しくを",
        "んんん",
        "のの",
    ];
    again(1, 3) || again(2, 3) || again(3, 3) || odd.iter().any(|w| text.contains(w))
}

/// のんびりした島に合わない、暗い話や現実の話のことば。
const UNFIT: &[&str] = &[
    "死", "殺", "病", "血", "葬", "墓", "戦", "銃", "爆", "暴", "襲", "苦し", "絶望", "意識",
    "事故", "事件", "警察", "犯", "政治", "会社", "会議", "事業", "社長", "借金", "自殺", "酒",
    "薬",
];

/// 使える文なら整えて返す。`events` はその日のできごとで、日記のときだけ使う。
pub fn accept(topic: &Topic, raw: &str, events: &[&Event]) -> Option<String> {
    let who = topic.who();
    let text = raw.split("</s>").next()?.trim();
    let unfit = UNFIT.iter().any(|w| text.contains(w));
    if !text.chars().all(letter) || stutters(text) || unfit {
        return None;
    }
    let sentences: Vec<&str> = text.split_inclusive('。').collect();
    let (count, (low, high)) = match topic {
        Topic::Diary(..) => (2, SENTENCE),
        _ => (1, LINE),
    };
    if sentences.len() != count {
        return None;
    }
    for sentence in &sentences {
        // 長さの上限まで続いた文は、途中で打ち切られて意味が通らないことが多い
        let body = who
            .endings()
            .iter()
            .filter_map(|e| sentence.strip_suffix(e))
            .max_by_key(|b| b.len())?;
        // 助詞や記号のすぐ後に決まり文句が付くのは、言いかけの文
        if body.ends_with("だり")
            || body.ends_with(['を', 'に', 'が', 'は', 'へ', 'と', '、', '！', '？', '…'])
        {
            return None;
        }
        let body_length = body.chars().count();
        if body == who.name() || !(low..=high).contains(&body_length) || body_length == high {
            return None;
        }
    }
    if let Topic::Diary(..) = topic {
        let told = |e: &&Event| story(who, e.kind).2.iter().any(|w| text.contains(w));
        if sentences[0] == sentences[1] || !highlights(events).iter().any(told) {
            return None;
        }
    } else if who.examples().iter().any(|(_, line)| *line == text) {
        return None;
    }
    Some(text.into())
}

/// 言語モデルを使わずに答える、用意した文。
pub fn fallback(topic: &Topic, world: &World, memory: &Memory, seed: u64) -> String {
    let who = topic.who();
    let mut rng = Rng::new(seed ^ 0x5eed);
    rng.next();
    if let Topic::Mutter(_) = topic
        && let Some(festival) = festival(world.clock.day)
        && rng.next() < 0.5
    {
        return festival.lines(who)[(rng.next() * 2.) as usize].into();
    }
    if let (Topic::Mutter(_), Action::Play(play)) = (topic, world.get(who).action) {
        return play.lines(who)[(rng.next() * 2.) as usize].into();
    }
    if let (Topic::Mutter(_), Action::Build) = (topic, world.get(who).action) {
        return Work::lines(who)[(rng.next() * 3.) as usize % 3].into();
    }
    let mut pick = |list: &[&str]| list[(rng.next() * list.len() as f32) as usize].to_string();
    match topic {
        Topic::Diary(_, day) => {
            let today = memory.today(who, *day);
            let list = highlights(&today);
            let mut lines: Vec<_> = list.iter().map(|e| story(who, e.kind).1).collect();
            lines.dedup();
            lines.truncate(2);
            while lines.len() < 2 {
                lines.push(
                    match (who, lines.len()) {
                        (Who::Mochi, 0) => "島でのんびりすごしたんだも。",
                        (Who::Mochi, _) => "あしたもゆっくりしたいんだも。",
                        (Who::Sora, 0) => "島でげんきにすごしたよ。",
                        (Who::Sora, _) => "あしたもたのしみだね。",
                        (Who::Tsumugi, 0) => "島できままにすごしたにゃ。",
                        (Who::Tsumugi, _) => "あしたのことは、あした考えるにゃ。",
                        (Who::Nami, 0) => "島でおだやかにすごしました。",
                        (Who::Nami, _) => "あしたもていねいにくらします。",
                    }
                    .into(),
                );
            }
            lines.concat()
        }
        Topic::Chat { heard: Some(_), .. } => pick(match who {
            Who::Mochi => &[
                "それはいい考えだも。",
                "うんうん、わかるんだも。",
                "のんびりいくのがいいんだも。",
                "あとでおやつにするんだも。",
            ],
            Who::Sora => &[
                "ほんと、いっしょに行こうよ。",
                "それ、すごくいいね。",
                "もっと聞かせてほしいよ。",
                "わくわくしてきたね。",
            ],
            Who::Tsumugi => &[
                "ふうん、わるくないにゃ。",
                "気がむいたら行くにゃ。",
                "それより、ねむたいにゃ。",
                "まあ、そうかもにゃ。",
            ],
            Who::Nami => &[
                "なるほど、そうなのですね。",
                "わたしも、そう思います。",
                "むりはしないでほしいです。",
                "教えてくれて、うれしいです。",
            ],
        }),
        Topic::Chat { heard: None, .. } => pick(match who {
            Who::Mochi => &[
                "今日はなにを食べるんだも。",
                "いっしょにひと休みするんだも。",
                "いい風がふいているんだも。",
            ],
            Who::Sora => &[
                "ねえ、今日はなにをしたの、気になるよ。",
                "あっちに花がさいていたよ。",
                "会えてうれしいよ。",
            ],
            Who::Tsumugi => &[
                "となり、あいているにゃ。",
                "なにかおもしろいことないかにゃ。",
                "ひまだから話してあげるにゃ。",
            ],
            Who::Nami => &[
                "お元気そうで、安心しました。",
                "畑の野菜が、よく育っています。",
                "足もとに気をつけてほしいです。",
            ],
        }),
        Topic::Mutter(_) => {
            let action = world.get(who).action;
            let list: [&str; 3] = match (who, action) {
                (Who::Mochi, Action::Fish) => [
                    "お魚さん、まだかなあだも。",
                    "待つのはとくいなんだも。",
                    "水がきらきらしてるんだも。",
                ],
                (Who::Mochi, Action::Farm) => [
                    "大きなおいもになるんだも。",
                    "土のいいにおいがするんだも。",
                    "とれたら、すぐ食べるんだも。",
                ],
                (Who::Mochi, Action::Eat) => [
                    "もぐもぐ、しあわせだも。",
                    "おかわりがほしいんだも。",
                    "あまくておいしいんだも。",
                ],
                (Who::Mochi, Action::Nap) => [
                    "むにゃむにゃ、もう少しだも。",
                    "ゆめでもおやつだも。",
                    "すやすや、いい気持ちだも。",
                ],
                (Who::Sora, Action::Fish) => [
                    "あっ、いま動いたかもだよ。",
                    "お魚の顔が見えたよ。",
                    "じっとするの、むずかしいね。",
                ],
                (Who::Sora, Action::Farm) => [
                    "ちいさな芽が出てるよ。",
                    "てんとう虫を見つけたよ。",
                    "お水、おいしいかな、どうだろうね。",
                ],
                (Who::Sora, Action::Eat) => [
                    "いただきます、おいしいね。",
                    "にんじん、さいこうだね。",
                    "外で食べると楽しいね。",
                ],
                (Who::Sora, Action::Nap) => [
                    "ちょっとだけ、おやすみだよ。",
                    "まだ遊びたいけど、ねむいよ。",
                    "葉っぱの音がやさしいね。",
                ],
                (Who::Tsumugi, Action::Fish) => [
                    "お魚、はやく来るにゃ。",
                    "水はちょっとにがてにゃ。",
                    "釣れたら、ひとりじめにゃ。",
                ],
                (Who::Tsumugi, Action::Farm) => [
                    "土で手がよごれるにゃ。",
                    "少しだけ手伝うにゃ。",
                    "ふかふかで、ねころびたいにゃ。",
                ],
                (Who::Tsumugi, Action::Eat) => [
                    "これはわたしのぶんにゃ。",
                    "まあまあ、おいしいにゃ。",
                    "あつあつは、ちょっと待つにゃ。",
                ],
                (Who::Tsumugi, Action::Nap) => [
                    "おこしたら、だめにゃ。",
                    "ここは特等席にゃ。",
                    "ごろごろ、ねむいにゃ。",
                ],
                (Who::Nami, Action::Fish) => [
                    "そろそろ釣れる気がします。",
                    "うきが、ちょっとゆれました。",
                    "しずかに待つのが、大事です。",
                ],
                (Who::Nami, Action::Farm) => [
                    "元気に育ってほしいです。",
                    "草も、ていねいにぬきます。",
                    "もうすぐ、しゅうかくですね。",
                ],
                (who, _) => match (who, world.weather) {
                    (Who::Mochi, Weather::Snow) => [
                        "雪は、わたあめみたいだも。",
                        "あったかいスープがいいんだも。",
                        "ふわふわ、しずかだも。",
                    ],
                    (Who::Mochi, Weather::Rain) => [
                        "雨の音は、ねむくなるんだも。",
                        "おうちでおやつにしたいんだも。",
                        "ぽつぽつ、しずかだも。",
                    ],
                    (Who::Mochi, _) => [
                        "おひるねびよりだも。",
                        "おなかがなってきたんだも。",
                        "ゆっくり、ゆっくりだも。",
                    ],
                    (Who::Sora, Weather::Snow) => [
                        "わあ、雪だよ。",
                        "足あとをつけに行こうよ。",
                        "雪だるま、作りたいね。",
                    ],
                    (Who::Sora, Weather::Rain) => [
                        "水たまり、とびこえるよ。",
                        "かえるさん、いるかな、さがすよ。",
                        "にじが出るといいね。",
                    ],
                    (Who::Sora, _) => [
                        "今日はどこまで行こうかな、楽しみだね。",
                        "風がきもちいいね。",
                        "あっちに花がさいてるよ。",
                    ],
                    (Who::Tsumugi, Weather::Snow) => [
                        "さむいのは、にがてにゃ。",
                        "雪の日は、まるくなるにゃ。",
                        "鼻のさきが、つめたいにゃ。",
                    ],
                    (Who::Tsumugi, Weather::Rain) => [
                        "ぬれるのは、ごめんにゃ。",
                        "雨の日は、まるくなるにゃ。",
                        "ひげがしめっぽいにゃ。",
                    ],
                    (Who::Tsumugi, _) => [
                        "日なたをさがしているにゃ。",
                        "きょうは、きままにすごすにゃ。",
                        "だれか、なでてもいいにゃ。",
                    ],
                    (Who::Nami, Weather::Snow) => [
                        "雪は、なつかしい感じがします。",
                        "畑が、白くなっていきます。",
                        "足もとに、気をつけます。",
                    ],
                    (Who::Nami, Weather::Rain) => [
                        "雨は、すきです。",
                        "畑には、めぐみの雨ですね。",
                        "かさを、わすれないようにします。",
                    ],
                    (Who::Nami, _) => [
                        "今日も、いい日になりそうです。",
                        "みんな、元気でしょうか、気になります。",
                        "ひとつずつ、すすめていきます。",
                    ],
                },
            };
            pick(&list)
        }
    }
}

/// いつ誰に話させるかを決める。
pub struct Director {
    rng: Rng,
    /// 次に話してよい時刻 (秒)。
    ready: f64,
    /// 会話の続き。(返す子, 話した子, 聞いたせりふ, 返す時刻)
    reply: Option<(Who, Who, String, f64)>,
    /// 今の会話でもう話し始めた子。
    talking: Option<Who>,
    diaries: Vec<(i32, Who)>,
}

/// 続けて頼まない秒数。Pi を熱くしすぎない。
const GAP: f64 = 60.;

impl Director {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed ^ 0xd1ec),
            ready: 8.,
            reply: None,
            talking: None,
            diaries: vec![],
        }
    }

    /// `from` が `to` に話したので、少し後で返事をさせる。
    pub fn heard(&mut self, from: Who, to: Who, line: String, now: f64) {
        self.reply = Some((to, from, line, now + 3.5));
    }

    pub fn next(&mut self, world: &World, memory: &Memory, now: f64) -> Option<Topic> {
        let chatting = |a: Who, b: Who| world.get(a).action == Action::Chat(b);
        if let Some((from, to, _, due)) = &self.reply {
            if !chatting(*from, *to) {
                self.reply = None;
            } else if now >= *due {
                let (from, to, line, _) = self.reply.take()?;
                let heard = Some(line);
                return Some(Topic::Chat { from, to, heard });
            }
        }
        if let Some(who) = self.talking
            && !matches!(world.get(who).action, Action::Chat(_))
        {
            self.talking = None;
        }
        if now < self.ready {
            return None;
        }
        let topic = self.choose(world, memory)?;
        self.ready = now + GAP + f64::from(self.rng.next()) * 50.;
        Some(topic)
    }

    fn choose(&mut self, world: &World, memory: &Memory) -> Option<Topic> {
        let day = world.clock.day;
        if world.clock.hour >= 21. {
            for who in Who::ALL {
                let written = memory.diary(who).iter().any(|p| p.day == day);
                let asked = self.diaries.contains(&(day, who));
                if !written && !asked && !memory.today(who, day).is_empty() {
                    self.diaries.retain(|d| d.0 == day);
                    self.diaries.push((day, who));
                    return Some(Topic::Diary(who, day));
                }
            }
        }
        if self.talking.is_none() {
            let pair = world.villagers.iter().find_map(|v| match v.action {
                Action::Chat(to) => Some((v.who, to)),
                _ => None,
            });
            if let Some((from, to)) = pair {
                self.talking = Some(from);
                let heard = None;
                return Some(Topic::Chat { from, to, heard });
            }
        }
        let quiet = |a: Action| !matches!(a, Action::Sleep | Action::Chat(_));
        let able: Vec<_> = world
            .villagers
            .iter()
            .filter(|v| quiet(v.action) && !v.indoors() && v.catch.is_none())
            .collect();
        let i = (self.rng.next() * able.len() as f32) as usize;
        able.get(i).map(|v| Topic::Mutter(v.who))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Clock;
    use crate::{
        bug::Bug, island::Crop, play::Play, season::Festival, villager::Catch, visit::Visit,
    };

    const KINDS: [EventKind; 25] = [
        EventKind::Caught(Some(Bug::Ladybug)),
        EventKind::Caught(None),
        EventKind::Saw(Visit::Birds),
        EventKind::Saw(Visit::Whale),
        EventKind::Saw(Visit::Dolphins),
        EventKind::Harvested(Crop::Corn),
        EventKind::Helped(Work::Bench),
        EventKind::Built(Work::Lanterns),
        EventKind::Played(Play::Swing),
        EventKind::Played(Play::Puddle),
        EventKind::Enjoyed(Festival::Christmas),
        EventKind::Woke,
        EventKind::Overslept,
        EventKind::Fished(true),
        EventKind::Fished(false),
        EventKind::Farmed,
        EventKind::Ate,
        EventKind::Napped,
        EventKind::Sunbathed,
        EventKind::Chatted(Who::Mochi),
        EventKind::Chatted(Who::Sora),
        EventKind::Chatted(Who::Tsumugi),
        EventKind::RainStarted,
        EventKind::SnowStarted,
        EventKind::Walked,
    ];

    fn world(hour: f32) -> World {
        World::new(Clock { day: 7, hour }, 1)
    }

    fn event(who: Who, kind: EventKind) -> Event {
        Event {
            day: 7,
            hour: 12.,
            who,
            kind,
        }
    }

    const MUTTER: Topic = Topic::Mutter(Who::Mochi);

    #[test]
    fn strips_the_end_marker() {
        let raw = " 雨音が静かで、とても落ち着くだも。</s>\n";
        let clean = accept(&MUTTER, raw, &[]);
        assert_eq!(clean.as_deref(), Some("雨音が静かで、とても落ち着くだも。"));
    }

    #[test]
    fn rejects_nonsense() {
        for raw in [
            "",
            "。",
            "</s>",
            "だもだもだもだも。",
            "おお、big な魚だも。",
            "もちだも。",
            "雨の音をを聞きながら、のんびりだも。",
            "ぽかぽかで、もう眠くなって",
            "木陰で見つけた花の香りをだも。",
            "とても楽しい一日だった！だも。",
            "私の好きな日なたのの音だも。",
            "とてもとてもとても長い話をいつまでもいつまでも続けていて終わらないだも。",
        ] {
            assert_eq!(accept(&MUTTER, raw, &[]), None, "{raw}");
        }
    }

    #[test]
    fn rejects_lines_that_do_not_belong_on_the_island() {
        for raw in [
            "事業の終わりが近いのか、意識が薄れていくだも。",
            "会社の会議に、遅れてしまうだも。",
            "このまま死んでしまいそうだも。",
            "のどかで、心が安らいだりだも。",
        ] {
            assert_eq!(accept(&MUTTER, raw, &[]), None, "{raw}");
        }
        let calm = "一日の終わりは、夕日がきれいだも。";
        assert!(accept(&MUTTER, calm, &[]).is_some());
    }

    #[test]
    fn everyone_keeps_their_own_way_of_speaking() {
        let line = |who| accept(&Topic::Mutter(who), "ぽかぽかで、いい気持ちだも。", &[]);
        assert!(line(Who::Mochi).is_some());
        for who in [Who::Sora, Who::Tsumugi, Who::Nami] {
            assert_eq!(line(who), None, "{who:?}");
        }
    }

    #[test]
    fn nami_may_speak_softly() {
        let topic = Topic::Mutter(Who::Nami);
        for raw in ["空がだんだん赤くなってきましたね。", "ゆっくり育ちますね。"]
        {
            assert!(accept(&topic, raw, &[]).is_some(), "{raw}");
        }
    }

    #[test]
    fn rejects_copied_examples() {
        let w = world(12.);
        for who in Who::ALL {
            let topic = Topic::Mutter(who);
            for (_, line) in prompt(&topic, &w, &Memory::default()).examples {
                assert_eq!(accept(&topic, &line, &[]), None, "{line}");
            }
        }
    }

    #[test]
    fn diary_must_mention_the_day() {
        let topic = Topic::Diary(Who::Nami, 7);
        let fished = event(Who::Nami, EventKind::Fished(true));
        let good = "池で大きな魚が釣れました。とてもうれしかったです。";
        let vague = "静かな時間を楽しみました。心がおだやかになったです。";
        assert_eq!(accept(&topic, good, &[&fished]).as_deref(), Some(good));
        assert_eq!(accept(&topic, vague, &[&fished]), None);
        assert_eq!(accept(&topic, "池で魚が釣れました。", &[&fished]), None);
    }

    #[test]
    fn diary_about_something_else_is_rejected() {
        let topic = Topic::Diary(Who::Tsumugi, 7);
        let sun = event(Who::Tsumugi, EventKind::Sunbathed);
        let wrong = "今日は電車で会社へ行ったにゃ。社長にほめられたにゃ。";
        assert_eq!(accept(&topic, wrong, &[&sun]), None);
    }

    #[test]
    fn fallback_always_passes_accept() {
        for who in Who::ALL {
            for hour in [6.5, 9., 12., 17.5, 20.] {
                for weather in [
                    Weather::Sunny,
                    Weather::Cloudy,
                    Weather::Rain,
                    Weather::Snow,
                ] {
                    let mut w = world(hour);
                    w.weather = weather;
                    for action in [
                        Action::Idle,
                        Action::Walk,
                        Action::Nap,
                        Action::Fish,
                        Action::Farm,
                        Action::Build,
                        Action::Eat,
                        Action::Sunbathe,
                    ] {
                        w.villagers[who as usize].action = action;
                        for seed in 0..12 {
                            let m = Memory::default();
                            let to = Who::ALL[(who as usize + 1) % 4];
                            for heard in [None, Some("いい天気だね。".to_string())] {
                                let chat = Topic::Chat {
                                    from: who,
                                    to,
                                    heard,
                                };
                                let line = fallback(&chat, &w, &m, seed);
                                assert_eq!(accept(&chat, &line, &[]), Some(line));
                            }
                            let mutter = Topic::Mutter(who);
                            let line = fallback(&mutter, &w, &m, seed);
                            assert_eq!(accept(&mutter, &line, &[]), Some(line));
                        }
                    }
                }
            }
            for a in KINDS {
                for b in KINDS {
                    let (mut m, w) = (Memory::default(), world(21.));
                    let events = [event(who, a), event(who, b)];
                    events.iter().for_each(|e| m.record(e));
                    let topic = Topic::Diary(who, 7);
                    let page = fallback(&topic, &w, &m, 1);
                    let accepted = accept(&topic, &page, &m.today(who, 7));
                    assert_eq!(accepted, Some(page), "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn festival_lines_and_stories_always_pass_accept() {
        for f in Festival::ALL {
            for who in Who::ALL {
                for line in f.lines(who) {
                    let topic = Topic::Mutter(who);
                    assert_eq!(
                        accept(&topic, line, &[]).as_deref(),
                        Some(line),
                        "{f:?} {who:?}"
                    );
                }
                let told = event(who, EventKind::Enjoyed(f));
                let raw = format!(
                    "{}{}",
                    story(who, told.kind).1,
                    story(who, EventKind::Ate).1
                );
                let page = accept(&Topic::Diary(who, 7), &raw, &[&told]);
                assert_eq!(page, Some(raw), "{f:?} {who:?}");
            }
        }
    }

    #[test]
    fn island_lines_and_stories_always_pass_accept() {
        for who in Who::ALL {
            let mut lines: Vec<String> = Crop::ALL.iter().map(|c| c.line(who)).collect();
            lines.extend(Work::ALL.iter().map(|w| w.line(who)));
            for line in lines {
                let said = accept(&Topic::Mutter(who), &line, &[]);
                assert_eq!(said, Some(line), "{who:?}");
            }
            let kinds = Crop::ALL.map(EventKind::Harvested).into_iter();
            let kinds = kinds.chain(Work::ALL.map(EventKind::Helped));
            for kind in kinds.chain(Work::ALL.map(EventKind::Built)) {
                let told = event(who, kind);
                let raw = format!("{}{}", story(who, kind).1, story(who, EventKind::Ate).1);
                let page = accept(&Topic::Diary(who, 7), &raw, &[&told]);
                assert_eq!(page, Some(raw), "{kind:?} {who:?}");
            }
        }
    }

    #[test]
    fn the_scene_tells_what_is_made_and_picked() {
        let mut w = world(12.);
        let v = &mut w.villagers[0];
        (v.action, v.place) = (Action::Build, Place::Site(Work::Pier));
        assert!(scene(Who::Mochi, &w).contains("さんばしを作っている"));
        let v = &mut w.villagers[0];
        (v.action, v.harvest) = (Action::Farm, Some((1, Crop::Pumpkin)));
        assert!(scene(Who::Mochi, &w).contains("畑でかぼちゃをとっている"));
    }

    #[test]
    fn bug_and_visitor_lines_always_pass_accept() {
        for who in Who::ALL {
            let mut lines: Vec<String> = Bug::ALL.iter().map(|b| b.line(who)).collect();
            lines.push(Bug::lost(who).into());
            lines.extend(Visit::ALL.iter().flat_map(|v| v.lines(who)).map(Into::into));
            for line in lines {
                let said = accept(&Topic::Mutter(who), &line, &[]);
                assert_eq!(said, Some(line), "{who:?}");
            }
            let kinds = Bug::ALL.map(|b| EventKind::Caught(Some(b))).into_iter();
            for kind in kinds.chain(Visit::ALL.map(EventKind::Saw)) {
                let told = event(who, kind);
                let raw = format!("{}{}", story(who, kind).1, story(who, EventKind::Ate).1);
                let page = accept(&Topic::Diary(who, 7), &raw, &[&told]);
                assert_eq!(page, Some(raw), "{kind:?} {who:?}");
            }
        }
    }

    #[test]
    fn fishing_lines_always_pass_accept() {
        for who in Who::ALL {
            for line in [Catch::Landed(0), Catch::Escaped]
                .iter()
                .flat_map(|c| c.lines(who))
            {
                let said = accept(&Topic::Mutter(who), line, &[]);
                assert_eq!(said.as_deref(), Some(line), "{who:?}");
            }
        }
    }

    #[test]
    fn play_lines_and_stories_always_pass_accept() {
        for play in Play::ALL {
            for who in Who::ALL {
                for line in play.lines(who) {
                    let topic = Topic::Mutter(who);
                    assert_eq!(
                        accept(&topic, line, &[]).as_deref(),
                        Some(line),
                        "{play:?} {who:?}"
                    );
                }
                let told = event(who, EventKind::Played(play));
                let raw = format!(
                    "{}{}",
                    story(who, told.kind).1,
                    story(who, EventKind::Ate).1
                );
                let page = accept(&Topic::Diary(who, 7), &raw, &[&told]);
                assert_eq!(page, Some(raw), "{play:?} {who:?}");
                let mut w = world(12.);
                // 行事のない日
                w.step(
                    0.1,
                    Clock {
                        day: 110,
                        hour: 12.,
                    },
                );
                w.villagers[who as usize].action = Action::Play(play);
                let line = fallback(&Topic::Mutter(who), &w, &Memory::default(), 3);
                assert!(
                    play.lines(who).contains(&line.as_str()),
                    "{play:?} {who:?} {line}"
                );
            }
        }
    }

    #[test]
    fn the_scene_tells_the_festival_and_the_umbrella() {
        // 1970 年 1 月 8 日は何もない日、2 日はお正月
        let mut w = world(12.);
        w.fixed = Some(Weather::Rain);
        w.step(0.1, w.clock);
        let text = scene(Who::Sora, &w);
        assert!(text.contains("冬") && text.contains("かさ"), "{text}");
        assert!(!text.contains("正月"), "{text}");
        w.step(0.1, Clock { day: 1, hour: 12. });
        let text = scene(Who::Sora, &w);
        assert!(text.contains("お正月"), "{text}");
        let lines: Vec<_> = (0..40)
            .map(|seed| fallback(&Topic::Mutter(Who::Sora), &w, &Memory::default(), seed))
            .collect();
        let festive = Festival::NewYear.lines(Who::Sora);
        let count = lines
            .iter()
            .filter(|l| festive.contains(&l.as_str()))
            .count();
        assert!((8..32).contains(&count), "{count}");
    }

    #[test]
    fn diary_is_asked_once_a_night() {
        let (mut d, mut m, mut w) = (Director::new(1), Memory::default(), world(20.));
        for who in Who::ALL {
            m.record(&event(who, EventKind::Farmed));
        }
        let mut asked = vec![];
        for i in 0..4000 {
            // 23 時に 1 時間戻る
            let hour = 20. + i as f32 / 1000.;
            w.clock.hour = if hour >= 23. { hour - 1. } else { hour };
            if let Some(Topic::Diary(who, 7)) = d.next(&w, &m, i as f64 * 4.) {
                assert!(w.clock.hour >= 21.);
                asked.push(who);
            }
        }
        asked.sort();
        assert_eq!(asked, Who::ALL);
    }

    #[test]
    fn topics_are_at_least_60s_apart_except_replies() {
        let (mut d, m, mut w) = (Director::new(2), Memory::default(), world(10.));
        let (mut last, mut mutters, mut replies) = (-100., 0, 0);
        for i in 0..36_000 {
            let now = f64::from(i) * 0.1;
            w.step(0.1, w.clock);
            match d.next(&w, &m, now) {
                Some(Topic::Chat { heard: Some(_), .. }) => replies += 1,
                Some(topic) => {
                    assert!(now - last >= 60., "{now} {last}");
                    last = now;
                    if let Topic::Chat { from, to, .. } = topic {
                        d.heard(from, to, "いい天気だね。".into(), now);
                    } else {
                        mutters += 1;
                    }
                }
                None => {}
            }
        }
        assert!(mutters > 10 && replies > 3, "{mutters} {replies}");
    }

    #[test]
    fn prompt_prefix_is_stable() {
        let (morning, night) = (world(9.), world(20.));
        for who in Who::ALL {
            let a = prompt(&Topic::Mutter(who), &morning, &Memory::default());
            let b = prompt(&Topic::Mutter(who), &night, &Memory::default());
            assert_eq!((&a.system, &a.examples), (&b.system, &b.examples));
            assert_ne!(a.user, b.user);
        }
    }
}
