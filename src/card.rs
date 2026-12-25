//! 住人をクリックすると出るカード。気分、仲の良さ、日記。
use crate::{
    chara::Pose,
    memory::Memory,
    paint::{Align, Face, Painter, Rect, color, rect},
    villager::{Action, Who},
    world::World,
};

pub const AREA: Rect = rect(1436., 60., 456., 960.);

/// 表示する内容。同じ値なら同じ絵になる。
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub who: Who,
    mood: &'static str,
    doing: &'static str,
    bonds: Vec<(Who, u8)>,
    /// 新しい順の (見出し, 折り返した本文)。
    pub pages: Vec<(String, Vec<String>)>,
    pose: Pose,
}

fn wrap(text: &str, columns: usize) -> Vec<String> {
    let mut lines = vec![];
    for sentence in text.split_inclusive('。') {
        let mut rest: Vec<char> = sentence.chars().collect();
        while !rest.is_empty() {
            let mut at = columns.min(rest.len());
            if rest.get(at).is_some_and(|c| "。、".contains(*c)) {
                at += 1;
            }
            lines.push(rest.drain(..at).collect());
        }
    }
    lines
}

impl Card {
    pub fn new(who: Who, world: &World, memory: &Memory) -> Self {
        let v = world.get(who);
        let doing = match v.action {
            Action::Idle => "ひとやすみ",
            Action::Walk => "おさんぽ",
            Action::Nap => "おひるね",
            Action::Sleep => "ぐっすり",
            Action::Fish => "つり",
            Action::Farm => "はたけしごと",
            Action::Build => "ものづくり",
            Action::Eat => "もぐもぐ",
            Action::Sunbathe => "日なたぼっこ",
            Action::Chat(_) => "おしゃべり",
            Action::Play(play) => play.name(),
        };
        let mood = if v.action == Action::Sleep {
            "すやすや"
        } else {
            v.needs.mood()
        };
        let today = world.clock.day;
        let pages = memory.diary(who).iter().rev().take(4).map(|page| {
            let title = match today - page.day {
                0 => "今日".into(),
                1 => "きのう".into(),
                n if n > 1 => format!("{n}日前"),
                _ => "いつかの日".into(),
            };
            (title, wrap(&page.text, 15))
        });
        let mut still = v.clone();
        still.pos = (AREA.x + 100., AREA.y + 190.);
        still.facing_left = false;
        still.action = if v.action == Action::Sleep {
            Action::Nap
        } else {
            Action::Idle
        };
        Self {
            who,
            mood,
            doing,
            bonds: Who::ALL
                .into_iter()
                .filter(|other| *other != who)
                .map(|other| (other, memory.friendship(who, other)))
                .collect(),
            pages: pages.collect(),
            pose: Pose::new(&still, 1.),
        }
    }

    pub fn draw(&self, p: &mut Painter) {
        let (ink, soft) = (color(0x5a4a44, 1.), color(0x9a8a80, 1.));
        let a = AREA;
        p.rect(
            rect(a.x + 4., a.y + 6., a.w - 4., a.h - 6.),
            30.,
            color(0x2a2430, 0.18),
        );
        p.rect(
            rect(a.x, a.y, a.w - 6., a.h - 8.),
            30.,
            color(0xfffaf0, 0.97),
        );
        p.rect(
            rect(a.x + 24., a.y + 24., 152., 180.),
            24.,
            color(0xdcecd2, 1.),
        );
        self.pose.draw(p, [1.; 3]);
        let x = a.x + 200.;
        p.text(
            x,
            a.y + 34.,
            44.,
            Face::Bold,
            Align::Left,
            ink,
            self.who.name(),
        );
        p.text(
            x,
            a.y + 106.,
            25.,
            Face::Regular,
            Align::Left,
            ink,
            self.mood,
        );
        p.text(
            x,
            a.y + 148.,
            22.,
            Face::Regular,
            Align::Left,
            soft,
            self.doing,
        );

        let mut y = a.y + 234.;
        for (other, value) in &self.bonds {
            p.text(
                a.x + 32.,
                y,
                24.,
                Face::Regular,
                Align::Left,
                ink,
                other.name(),
            );
            let bar = rect(a.x + 130., y + 12., 280., 12.);
            p.rect(bar, 6., color(0xeadfce, 1.));
            let w = (bar.w * f32::from(*value) / 100.).max(12.);
            p.rect(rect(bar.x, bar.y, w, bar.h), 6., color(0xef9a9a, 1.));
            y += 42.;
        }
        y += 20.;
        p.text(a.x + 32., y, 26., Face::Bold, Align::Left, ink, "日記");
        y += 48.;
        if self.pages.is_empty() {
            p.text(
                a.x + 32.,
                y,
                22.,
                Face::Regular,
                Align::Left,
                soft,
                "夜になったら書くみたい。",
            );
        }
        for (title, lines) in &self.pages {
            let height = 34. + lines.len() as f32 * 34. + 14.;
            if y + height > a.y + a.h - 20. {
                break;
            }
            p.text(a.x + 32., y, 19., Face::Regular, Align::Left, soft, title);
            y += 32.;
            for line in lines {
                p.text(a.x + 32., y, 24., Face::Regular, Align::Left, ink, line);
                y += 34.;
            }
            y += 16.;
        }
    }
}
