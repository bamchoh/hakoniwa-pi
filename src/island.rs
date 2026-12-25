//! 日をまたいで残る、島の育ち具合。畑の野菜と、みんなで作る物。
use serde::{Deserialize, Serialize};

use crate::{season::Season, villager::Who};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Crop {
    #[default]
    Daikon,
    Carrot,
    Cabbage,
    Strawberry,
    Tomato,
    Corn,
    SweetPotato,
    Pumpkin,
}

impl Crop {
    pub const ALL: [Crop; 8] = [
        Crop::Daikon,
        Crop::Carrot,
        Crop::Cabbage,
        Crop::Strawberry,
        Crop::Tomato,
        Crop::Corn,
        Crop::SweetPotato,
        Crop::Pumpkin,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Crop::Daikon => "大根",
            Crop::Carrot => "にんじん",
            Crop::Cabbage => "キャベツ",
            Crop::Strawberry => "いちご",
            Crop::Tomato => "トマト",
            Crop::Corn => "とうもろこし",
            Crop::SweetPotato => "さつまいも",
            Crop::Pumpkin => "かぼちゃ",
        }
    }

    /// 世話をしないときに、実るまでの日数。毎日世話をすると 3 分の 2 になる。
    fn days(self) -> f64 {
        match self {
            Crop::Carrot | Crop::Strawberry => 5.,
            Crop::Daikon | Crop::Tomato | Crop::Cabbage => 6.,
            Crop::Corn | Crop::SweetPotato | Crop::Pumpkin => 8.,
        }
    }

    /// 季節の野菜。
    fn of(season: Season) -> [Crop; 3] {
        match season {
            Season::Spring => [Crop::Strawberry, Crop::Carrot, Crop::Cabbage],
            Season::Summer => [Crop::Tomato, Crop::Corn, Crop::Carrot],
            Season::Autumn => [Crop::SweetPotato, Crop::Pumpkin, Crop::Carrot],
            Season::Winter => [Crop::Daikon, Crop::Carrot, Crop::Cabbage],
        }
    }

    pub fn line(self, who: Who) -> String {
        let name = self.name();
        match who {
            Who::Mochi => format!("{name}、おいしそうなんだも。"),
            Who::Sora => format!("見て見て、{name}がとれたよ。"),
            Who::Tsumugi => format!("{name}、とってあげたにゃ。"),
            Who::Nami => format!("{name}が、りっぱに育ちました。"),
        }
    }
}

/// みんなで作る物。この順に作る。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Work {
    FlowerBed,
    Bench,
    Birdhouse,
    Pier,
    Lanterns,
}

impl Work {
    pub const ALL: [Work; 5] = [
        Work::FlowerBed,
        Work::Bench,
        Work::Birdhouse,
        Work::Pier,
        Work::Lanterns,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Work::FlowerBed => "花だん",
            Work::Bench => "ベンチ",
            Work::Birdhouse => "鳥の巣箱",
            Work::Pier => "さんばし",
            Work::Lanterns => "小道のあかり",
        }
    }

    /// できあがるまでの、のべ作業時間 (秒)。
    fn seconds(self) -> f32 {
        match self {
            Work::FlowerBed => 18_000.,
            Work::Bench => 24_000.,
            Work::Birdhouse => 28_000.,
            Work::Pier | Work::Lanterns => 40_000.,
        }
    }

    /// できあがったときのひとこと。
    pub fn line(self, who: Who) -> String {
        let name = self.name();
        match who {
            Who::Mochi => format!("{name}が、できたんだも。"),
            Who::Sora => format!("やったあ、{name}ができたよ。"),
            Who::Tsumugi => format!("{name}、わるくないにゃ。"),
            Who::Nami => format!("{name}が、完成しました。"),
        }
    }

    /// 作っているときのひとこと。
    pub fn lines(who: Who) -> [&'static str; 3] {
        match who {
            Who::Mochi => [
                "とんとん、つくるんだも。",
                "できたら、おやつにするんだも。",
                "ゆっくり、つくるんだも。",
            ],
            Who::Sora => [
                "とんとん、いい音だね。",
                "できあがるのが、楽しみだね。",
                "もうちょっと、がんばるよ。",
            ],
            Who::Tsumugi => [
                "しかたなく、てつだうにゃ。",
                "つめを、はさまないようにするにゃ。",
                "なかなか、いいできにゃ。",
            ],
            Who::Nami => [
                "まっすぐに、ならべます。",
                "けがをしないように、気をつけます。",
                "少しずつ、形になってきました。",
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Row {
    crop: Crop,
    /// 植えた時 (通算の日)。
    planted: f64,
    /// 世話をして早まった日数。
    extra: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Island {
    rows: [Row; 3],
    /// 最後に水をもらった日。
    tended: i32,
    /// これまでに収穫した数。
    picked: u32,
    /// できあがった物の数。
    built: usize,
    /// 作りかけの物に使った時間 (秒)。
    work: f32,
}

impl Island {
    /// 芽、葉、実のなりかけの畑から始まる。
    pub fn new(now: f64, season: Season) -> Self {
        let mut i = 0.;
        let rows = Crop::of(season).map(|crop| {
            i += 1.;
            Row {
                crop,
                planted: now - crop.days() * i * 0.25,
                extra: 0.,
            }
        });
        Self {
            rows,
            tended: i32::MIN,
            picked: 0,
            built: 0,
            work: 0.,
        }
    }

    /// 植わっている物と、育ち具合。0 植えたて、1 芽、2 葉、3 実のなりかけ、4 食べごろ。
    pub fn field(&self, now: f64) -> [(Crop, u8); 3] {
        self.rows.map(|r| {
            let grown = (now - r.planted + r.extra) / r.crop.days();
            (r.crop, (grown.clamp(0., 1.) * 4. + 1e-6) as u8)
        })
    }

    /// 日付が戻ったときも、そこから育つようにする。
    pub fn settle(&mut self, now: f64) {
        for row in &mut self.rows {
            row.planted = row.planted.min(now);
        }
    }

    /// 水をやるか、雨が降った。1 日に 1 度だけ効く。
    pub fn tend(&mut self, day: i32) {
        if self.tended != day {
            self.tended = day;
            for row in &mut self.rows {
                row.extra += 0.5;
            }
        }
    }

    /// `row` を収穫して、次を植える。
    pub fn pick(&mut self, row: usize, now: f64, season: Season) {
        self.picked += 1;
        let list = Crop::of(season);
        let now_growing = self.rows.map(|r| r.crop);
        // ほかの畝にない物を先に植える
        let from = self.picked as usize;
        let next = (0..3).map(|i| list[(from + i) % 3]);
        let crop = next
            .clone()
            .find(|c| !now_growing.contains(c))
            .unwrap_or(list[from % 3]);
        self.rows[row] = Row {
            crop,
            planted: now,
            extra: 0.,
        };
    }

    /// 今作っている物。
    pub fn making(&self) -> Option<Work> {
        Work::ALL.get(self.built).copied()
    }

    /// 作業を進める。できあがったら、それを返す。
    pub fn build(&mut self, seconds: f32) -> Option<Work> {
        let work = self.making()?;
        self.work += seconds;
        if self.work < work.seconds() {
            return None;
        }
        self.work = 0.;
        self.built += 1;
        Some(work)
    }

    /// 0 まだない、1〜3 作りかけ、4 完成。
    pub fn progress(&self) -> [u8; 5] {
        std::array::from_fn(|i| match self.making() {
            _ if i < self.built => 4,
            Some(work) if i == self.built && self.work > 0. => {
                1 + (self.work / work.seconds() * 3.).min(2.) as u8
            }
            _ => 0,
        })
    }

    pub fn done(&self, work: Work) -> bool {
        (work as usize) < self.built
    }

    /// よく育っている方。同じなら `self`。
    pub fn or_better(self, other: Self) -> Self {
        let rank = |i: &Self| (i.built, i.work, i.picked);
        if rank(&other) > rank(&self) {
            other
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn island() -> Island {
        Island::new(100., Season::Winter)
    }

    fn stages(i: &Island, now: f64) -> [u8; 3] {
        i.field(now).map(|f| f.1)
    }

    #[test]
    fn vegetables_grow_by_the_day_and_never_die() {
        let i = island();
        assert_eq!(stages(&i, 100.), [1, 2, 3]);
        let mut before = [0; 3];
        for hour in 0..24 * 30 {
            let now = stages(&i, 100. + f64::from(hour) / 24.);
            assert!(now.iter().zip(before).all(|(a, b)| *a >= b));
            before = now;
        }
        assert_eq!(before, [4; 3]);
        // 何年たっても待っている
        assert_eq!(stages(&i, 2000.), [4; 3]);
    }

    #[test]
    fn care_helps_once_a_day() {
        let (mut a, mut b, c) = (island(), island(), island());
        let ripe = |i: &Island| {
            (0..2000)
                .map(|h| 100. + f64::from(h) / 24.)
                .find(|t| i.field(*t)[0].1 == 4)
                .unwrap()
        };
        for day in 100..102 {
            a.tend(day);
            for _ in 0..5 {
                b.tend(day);
            }
        }
        assert!(ripe(&a) < ripe(&c) - 0.8);
        assert_eq!(ripe(&a), ripe(&b));
    }

    #[test]
    fn picking_plants_something_of_the_season() {
        let mut i = island();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..6 {
            i.pick(1, 180., Season::Summer);
            let (crop, stage) = i.field(180.)[1];
            assert_eq!(stage, 0);
            assert!(Crop::of(Season::Summer).contains(&crop));
            seen.insert(crop);
        }
        assert!(seen.len() >= 2);
        // ほかの畝は、そのまま
        assert_eq!(i.field(180.)[0], (Crop::Daikon, 4));
    }

    #[test]
    fn a_clock_that_goes_back_does_not_stop_the_field() {
        let mut i = island();
        i.settle(20.);
        assert_eq!(stages(&i, 20.), [0; 3]);
        assert_eq!(stages(&i, 40.), [4; 3]);
    }

    #[test]
    fn works_are_finished_one_by_one() {
        let mut i = island();
        assert_eq!(i.progress(), [0; 5]);
        let (mut done, mut seen) = (vec![], vec![]);
        for _ in 0..20_000 {
            let making = i.making();
            if let Some(work) = i.build(10.) {
                assert_eq!(making, Some(work));
                assert!(i.done(work));
                done.push(work);
            }
            if seen.last() != Some(&i.progress()) {
                seen.push(i.progress());
            }
        }
        assert_eq!(done, Work::ALL);
        assert_eq!(i.progress(), [4; 5]);
        assert_eq!(i.making(), None);
        assert_eq!(
            &seen[..5],
            [
                [1, 0, 0, 0, 0],
                [2, 0, 0, 0, 0],
                [3, 0, 0, 0, 0],
                [4, 0, 0, 0, 0],
                [4, 1, 0, 0, 0],
            ]
        );
    }

    #[test]
    fn the_better_island_is_kept() {
        let (fresh, mut old) = (Island::new(150., Season::Spring), island());
        assert_eq!(old.clone().or_better(fresh.clone()), old);
        old.build(50.);
        assert_eq!(old.clone().or_better(fresh.clone()), old);
        assert_eq!(fresh.or_better(old.clone()), old);
    }
}
