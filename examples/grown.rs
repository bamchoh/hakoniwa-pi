//! 島の育った様子の見本を作る。 cargo run --example grown FOLDER
use hakoniwa::{
    app::{App, Options},
    island::{Island, Work},
    season::season,
    shell,
    villager::{Action, Place},
    world::Weather,
};

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("FOLDER"));
    // (名前, 日付, 時刻, 天気, できた物の数, 作りかけの割合)。畑は g1 から先が食べごろ
    for (name, date, hour, weather, built, part) in [
        ("g0", "2026-12-25", 10., Weather::Cloudy, 0, 0.1),
        ("g1", "2027-01-08", 13., Weather::Sunny, 2, 0.5),
        ("g2", "2027-05-20", 15., Weather::Sunny, 5, 0.),
        ("g3", "2027-07-20", 19.5, Weather::Sunny, 5, 0.),
    ] {
        let options = Options {
            hour: Some(hour),
            date: Some(date.parse().unwrap()),
            weather: Some(weather),
            seed: Some(4),
            ..Default::default()
        };
        let clock = App::clock(options.date, options.hour, 0.);
        let mut app = App::new(options, clock);
        if built > 0 {
            // 何日か前に植えた畑にする
            app.world.island = Island::new(clock.time() - 4., season(clock.day));
        }
        while app.world.island.making().map_or(5, |w| w as usize) < built {
            app.world.island.build(10.);
        }
        if let Some(work) = app.world.island.making() {
            while f32::from(app.world.island.progress()[work as usize]) < 1. + part * 3. {
                app.world.island.build(10.);
            }
        }
        let busy = |app: &App| {
            let v = &app.world.villagers;
            v.iter().any(|v| v.harvest.is_some())
                || v.iter().filter(|v| v.action == Action::Build).count() > 1
                || v.iter().any(|v| {
                    matches!(v.place, Place::Site(Work::Pier | Work::Bench))
                        && v.action == Action::Idle
                })
        };
        for i in 0..100_000 {
            app.tick(f64::from(i) * 0.1, clock);
            if i > 300 && busy(&app) {
                break;
            }
        }
        shell::snapshot(app, &folder.join(format!("{name}.png"))).unwrap();
    }
}
