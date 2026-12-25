//! 海と空のお客さんの見本を作る。 cargo run --example guests FOLDER
use hakoniwa::{
    app::{App, Options},
    shell,
    visit::{Guest, Visit},
    world::Weather,
};

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("FOLDER"));
    for (name, date, visit, age, left) in [
        ("v0", "2026-12-26", Visit::Whale, 5.2, false),
        ("v1", "2026-12-26", Visit::Whale, 25., true),
        ("v2", "2026-12-26", Visit::Birds, 12., true),
        ("v3", "2027-05-20", Visit::Birds, 12., false),
        ("v4", "2026-10-08", Visit::Birds, 12., true),
        ("v5", "2027-07-20", Visit::Dolphins, 5.3, false),
    ] {
        let options = Options {
            hour: Some(14.),
            date: Some(date.parse().unwrap()),
            weather: Some(Weather::Sunny),
            seed: Some(4),
            sound: Some("none".into()),
            ..Default::default()
        };
        let clock = App::clock(options.date, options.hour, 0.);
        let mut app = App::new(options, clock);
        for i in 0..900 {
            app.tick(f64::from(i) * 0.1, clock);
        }
        app.world.guest = Some(Guest { visit, age, left });
        shell::snapshot(app, &folder.join(format!("{name}.png"))).unwrap();
    }
}
