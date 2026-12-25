//! hakoniwa [--time 14.5] [--date 2026-12-25] [--weather sunny|cloudy|rain|snow] [--seed N] [--data DIR] [--llm DIR] [--claude KEYFILE] [--place FILE] [--news URL] [--voice DIR] [--sound DEVICE|auto|none] [--visit birds|whale|dolphins] [--snapshot FILE]
use std::path::PathBuf;

use hakoniwa::{
    app::{App, Options},
    shell,
    visit::Visit,
    world::Weather,
};

/// 1 秒に描く回数の上限。余りは言語モデルに使う。
const FPS: u32 = 30;

fn parse(mut args: impl Iterator<Item = String>) -> Result<(Options, Option<PathBuf>), String> {
    let (mut options, mut snapshot) = (Options::default(), None);
    while let Some(name) = args.next() {
        let value = args.next().ok_or(format!("{name} needs a value"))?;
        let bad = || format!("bad value for {name}: {value}");
        match name.as_str() {
            "--time" => {
                let hour = value.parse().ok().filter(|h| (0. ..24.).contains(h));
                options.hour = Some(hour.ok_or_else(bad)?);
            }
            "--date" => options.date = Some(value.parse().map_err(|_| bad())?),
            "--weather" => {
                options.weather = Some(match value.as_str() {
                    "sunny" => Weather::Sunny,
                    "cloudy" => Weather::Cloudy,
                    "rain" => Weather::Rain,
                    "snow" => Weather::Snow,
                    _ => return Err(bad()),
                });
            }
            "--seed" => options.seed = Some(value.parse().map_err(|_| bad())?),
            "--data" => options.data = Some(value.into()),
            "--llm" => options.llm = Some(value.into()),
            "--claude" => options.claude = Some(value.into()),
            "--place" => options.place = Some(value.into()),
            "--news" => options.news = Some(value),
            "--voice" => options.voice = Some(value.into()),
            "--sound" => options.sound = Some(value),
            "--visit" => {
                options.visit = Some(match value.as_str() {
                    "birds" => Visit::Birds,
                    "whale" => Visit::Whale,
                    "dolphins" => Visit::Dolphins,
                    _ => return Err(bad()),
                });
            }
            "--snapshot" => snapshot = Some(value.into()),
            _ => return Err(format!("unknown option: {name}")),
        }
    }
    Ok((options, snapshot))
}

fn main() {
    hakoniwa::init_log();
    let (options, snapshot) = parse(std::env::args().skip(1)).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });
    let clock = App::clock(options.date, options.hour, 0.);
    let mut app = App::new(options, clock);
    let Some(path) = snapshot else {
        shell::run(app, FPS);
    };
    // 少し暮らしてから撮る
    for i in 0..1200 {
        app.tick(f64::from(i) * 0.1, clock);
    }
    if let Err(error) = shell::snapshot(app, &path) {
        eprintln!("cannot write {}: {error}", path.display());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_checked() {
        let run = |line: &str| parse(line.split_whitespace().map(String::from));
        let (options, snapshot) =
            run("--time 14.5 --date 2026-10-31 --weather rain --snapshot a.png").unwrap();
        assert_eq!(
            (options.hour, options.weather),
            (Some(14.5), Some(Weather::Rain))
        );
        assert_eq!(options.date, Some(jiff::civil::date(2026, 10, 31)));
        assert_eq!(snapshot, Some("a.png".into()));
        for bad in [
            "--time 24",
            "--time NaN",
            "--date 2026-13-01",
            "--weather hail",
            "--visit ufo",
            "--seed",
            "--color 1",
        ] {
            assert!(run(bad).is_err(), "{bad}");
        }
    }
}
