//! 本当のニュースの見出し。RSS を読み、画面の下に流す。
//!
//! 見出しは外から来た文なので、描くか読み上げるだけにする。住人にも言語モデルにも渡さない。
use std::{
    collections::VecDeque,
    sync::mpsc::{Receiver, channel},
    thread,
    time::Duration,
};

use crate::{
    scene::{NEWS, Strip},
    sky::fetch,
};

/// 聞く間隔。
const EVERY: Duration = Duration::from_secs(900);
/// 聞けなかったら、早めに聞き直す。
const RETRY: Duration = Duration::from_secs(120);
/// 聞けないままこの秒数がたったら、流すのをやめる。
const STALE: f64 = 3. * 3600.;
/// 1 度に流す見出しの数。
const MOST: usize = 12;
/// 見出しの長さの上限 (文字)。
const LONG: usize = 60;
/// くわしい文の長さの上限 (文字)。
const DETAIL: usize = 400;
/// 1 秒に進む点の数。
const SPEED: f64 = 60.;
/// 見出しの間。
const GAP: f32 = 110.;

/// 見出しと、くわしい文。
#[derive(Clone, Debug, PartialEq)]
pub struct Story {
    pub title: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Headlines {
    pub from: String,
    pub stories: Vec<Story>,
}

/// 1 行にして、長すぎる分を切る。
fn tidy(text: &str, long: usize) -> Option<String> {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let text: String = text.chars().map(|c| if odd(c) { ' ' } else { c }).collect();
    let mut line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > long {
        line = line.chars().take(long - 1).collect::<String>() + "…";
    }
    (!line.is_empty()).then_some(line)
}

fn read(rss: &str) -> Option<Headlines> {
    let tree = roxmltree::Document::parse(rss).ok()?;
    let channel = tree.descendants().find(|n| n.has_tag_name("channel"))?;
    let part = |node: roxmltree::Node, name: &str, long: usize| {
        let part = node.children().find(|n| n.has_tag_name(name))?;
        tidy(part.text()?, long)
    };
    let items = channel.children().filter(|n| n.has_tag_name("item"));
    let mut stories: Vec<Story> = vec![];
    for item in items {
        let Some(title) = part(item, "title", LONG) else {
            continue;
        };
        if stories.iter().all(|s| s.title != title) {
            let detail = part(item, "description", DETAIL).unwrap_or_default();
            stories.push(Story { title, detail });
        }
    }
    stories.truncate(MOST);
    let from = part(channel, "title", LONG).unwrap_or_else(|| "ニュース".into());
    (!stories.is_empty()).then_some(Headlines { from, stories })
}

/// 見出しが取るおよその幅。描かずに決められるように、広めに見積もる。
fn width(line: &str) -> f32 {
    let em: f32 = line
        .chars()
        .map(|c| if c.is_ascii() { 0.7 } else { 1. })
        .sum();
    em * Strip::SIZE
}

pub struct News {
    news: Receiver<Headlines>,
    latest: Option<(Headlines, f64)>,
    from: String,
    /// 流れている見出しと、右の端に出てきた時刻。
    flowing: VecDeque<(String, f64)>,
    /// 次に出す見出し。
    next: usize,
}

impl News {
    /// `url` は RSS のアドレス。
    pub fn start(url: String) -> Self {
        let (tell, news) = channel();
        thread::spawn(move || {
            loop {
                let reply = fetch(&url);
                let wait = match reply.and_then(|text| read(&text).ok_or("odd reply".into())) {
                    Ok(headlines) => {
                        log::info!("news {} from {}", headlines.stories.len(), headlines.from);
                        if tell.send(headlines).is_err() {
                            return;
                        }
                        EVERY
                    }
                    Err(error) => {
                        log::warn!("news: {error}");
                        RETRY
                    }
                };
                thread::sleep(wait);
            }
        });
        Self::with(news)
    }

    pub fn with(news: Receiver<Headlines>) -> Self {
        Self {
            news,
            latest: None,
            from: String::new(),
            flowing: VecDeque::new(),
            next: 0,
        }
    }

    /// 今の見出し。古くなっていれば空。
    pub fn stories(&self, now: f64) -> &[Story] {
        let fresh = self.latest.as_ref().filter(|(_, at)| now - at <= STALE);
        fresh.map_or(&[], |(headlines, _)| &headlines.stories)
    }

    /// `now` 秒に見える見出し。新しい見出しは、流れているものの後に続ける。
    pub fn strip(&mut self, now: f64) -> Option<Strip> {
        if let Some(headlines) = self.news.try_iter().last() {
            if self.latest.as_ref().map(|l| &l.0.stories) != Some(&headlines.stories) {
                self.next = 0;
            }
            self.from.clone_from(&headlines.from);
            self.latest = Some((headlines, now));
        }
        let place = |since: f64| NEWS.x + NEWS.w - ((now - since) * SPEED) as f32;
        self.flowing
            .retain(|(line, since)| place(*since) + width(line) > NEWS.x);
        let fresh = self.latest.as_ref().filter(|(_, at)| now - at <= STALE);
        let room = self
            .flowing
            .back()
            .is_none_or(|(line, since)| place(*since) + width(line) + GAP <= NEWS.x + NEWS.w);
        if let Some((headlines, _)) = fresh
            && room
        {
            let line = headlines.stories[self.next % headlines.stories.len()]
                .title
                .clone();
            self.next += 1;
            self.flowing.push_back((line, now));
        }
        (!self.flowing.is_empty()).then(|| Strip {
            from: self.from.clone(),
            lines: self
                .flowing
                .iter()
                .map(|(line, since)| (place(*since).round(), line.clone()))
                .collect(),
        })
    }
}

#[cfg(test)]
impl News {
    /// もう見出しが届いているニュース。
    pub fn told(stories: Vec<Story>) -> Self {
        let mut news = Self::with(channel().1);
        let from = "しま新聞".into();
        news.latest = Some((Headlines { from, stories }, 0.));
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headlines(lines: &[&str]) -> Headlines {
        Headlines {
            from: "しま新聞".into(),
            stories: lines.iter().map(|l| story(l, "")).collect(),
        }
    }

    fn story(title: &str, detail: &str) -> Story {
        Story {
            title: title.into(),
            detail: detail.into(),
        }
    }

    #[test]
    fn reads_the_feed() {
        let rss = "<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>しま新聞</title>\
            <item><title>りんご &amp; みかん</title><description>x</description></item>\
            <item><title><![CDATA[雨の\n あと]]></title></item>\
            <item><title> </title></item><item><link>y</link></item>\
            <item><title>雨の あと</title></item></channel></rss>";
        let mut expected = headlines(&["りんご & みかん", "雨の あと"]);
        expected.stories[0].detail = "x".into();
        assert_eq!(read(rss), Some(expected));
        for bad in [
            "",
            "<html>",
            "<rss><channel><title>a</title></channel></rss>",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn long_or_odd_headlines_are_tidied() {
        let long = tidy(&"あ".repeat(500), LONG).unwrap();
        assert_eq!(long.chars().count(), LONG);
        assert!(long.ends_with('…'));
        assert_eq!(tidy("a\u{202e}b\tc\u{0}", LONG), Some("a b c".into()));
    }

    #[test]
    fn headlines_flow_without_touching() {
        let (tell, news) = channel();
        let mut news = News::with(news);
        assert_eq!(news.strip(0.), None);
        let long = "な".repeat(60);
        tell.send(headlines(&["みじかい", &long, "ABC 123"]))
            .unwrap();
        let mut seen = vec![];
        for i in 0..6000 {
            let strip = news.strip(f64::from(i) / 30.).unwrap();
            for pair in strip.lines.windows(2) {
                assert!(pair[0].0 + width(&pair[0].1) < pair[1].0);
            }
            for (_, line) in strip.lines {
                if seen.last() != Some(&line) && !seen.iter().rev().take(2).any(|l| *l == line) {
                    seen.push(line);
                }
            }
        }
        // 終わりまで行ったら、はじめに戻る
        assert_eq!(seen[..4], ["みじかい", &long, "ABC 123", "みじかい"]);
    }

    #[test]
    fn new_headlines_follow_and_old_ones_stop() {
        let (tell, news) = channel();
        let mut news = News::with(news);
        tell.send(headlines(&["きのう"])).unwrap();
        news.strip(0.);
        assert_eq!(news.stories(1.), [story("きのう", "")]);
        tell.send(headlines(&["きょう"])).unwrap();
        let strip = news.strip(10.).unwrap();
        let lines: Vec<_> = strip.lines.iter().map(|l| l.1.as_str()).collect();
        assert_eq!(lines, ["きのう", "きょう"]);
        // 聞けないままなら、流れ終わってから帯をしまう
        assert!(news.strip(10. + STALE).is_some());
        news.strip(11. + STALE);
        assert_eq!(news.strip(100. + STALE), None);
        assert_eq!(news.stories(100. + STALE), []);
    }
}
