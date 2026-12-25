//! 本当の天気。Open-Meteo (https://open-meteo.com, CC BY 4.0) に、だいたいの場所の今の天気を聞く。
use std::{
    path::Path,
    sync::mpsc::{Receiver, channel},
    thread,
    time::Duration,
};

use jiff::civil::Date;
use serde_json::Value;

use crate::world::Weather;

const URL: &str = "https://api.open-meteo.com/v1/forecast";
/// 聞く間隔。天気の予測は 15 分ごとに変わる。
const EVERY: Duration = Duration::from_secs(900);
/// 聞けなかったら、早めに聞き直す。
const RETRY: Duration = Duration::from_secs(120);
const PATIENCE: Duration = Duration::from_secs(15);
/// 聞けないままこの秒数がたったら、島だけの天気に戻す。
const STALE: f64 = 3. * 3600.;

/// 今の天気と気温。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    pub weather: Weather,
    pub celsius: f32,
    /// 今日からの予報。
    pub days: [Option<Day>; 3],
}

/// 1 日の予報。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub date: Date,
    pub weather: Weather,
    pub high: f32,
    pub low: f32,
    /// 雨や雪の降る確率 (%)。
    pub chance: Option<u8>,
}

impl Now {
    /// `today` の次の日の予報。
    pub fn tomorrow(&self, today: Date) -> Option<Day> {
        let next = today.tomorrow().ok()?;
        self.days.into_iter().flatten().find(|d| d.date == next)
    }
}

/// 「緯度 経度」を読む。くわしい場所を送らないように、約 10km の細かさに丸める。
fn place(text: &str) -> Option<(f64, f64)> {
    let words = text.split([' ', ',', '\n', '\r', '\t']);
    let numbers: Vec<f64> = words
        .filter(|w| !w.is_empty())
        .map(|w| w.parse().ok())
        .collect::<Option<_>>()?;
    let &[latitude, longitude] = &numbers[..] else {
        return None;
    };
    let inside = latitude.abs() <= 90. && longitude.abs() <= 180.;
    let round = |v: f64| (v * 10.).round() / 10.;
    inside.then(|| (round(latitude), round(longitude)))
}

fn read(reply: &Value) -> Option<Now> {
    let current = &reply["current"];
    Some(Now {
        weather: weather(current["weather_code"].as_u64()?)?,
        celsius: current["temperature_2m"].as_f64()? as f32,
        // 予報だけ読めなくても、今の天気は使う
        days: std::array::from_fn(|i| day(&reply["daily"], i)),
    })
}

fn day(daily: &Value, i: usize) -> Option<Day> {
    let number = |name: &str| daily[name][i].as_f64();
    Some(Day {
        date: daily["time"][i].as_str()?.parse().ok()?,
        weather: weather(daily["weather_code"][i].as_u64()?)?,
        high: number("temperature_2m_max")? as f32,
        low: number("temperature_2m_min")? as f32,
        chance: number("precipitation_probability_max").map(|v| v as u8),
    })
}

/// 天気の番号 (WMO)。
fn weather(code: u64) -> Option<Weather> {
    Some(match code {
        0..=2 => Weather::Sunny,
        3 | 45 | 48 => Weather::Cloudy,
        51..=67 | 80..=82 | 95..=99 => Weather::Rain,
        71..=77 | 85 | 86 => Weather::Snow,
        _ => return None,
    })
}

pub struct Sky {
    news: Receiver<Now>,
    last: Option<(Now, f64)>,
}

impl Sky {
    /// `file` は「緯度 経度」を書いたファイル。
    pub fn start(file: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let bad = || format!("{}: write latitude and longitude", file.display());
        let at = place(&text).ok_or_else(bad)?;
        let (tell, news) = channel();
        thread::spawn(move || {
            loop {
                let wait = match ask(at) {
                    Ok(now) => {
                        log::info!("sky {:?} {}", now.weather, now.celsius);
                        if tell.send(now).is_err() {
                            return;
                        }
                        EVERY
                    }
                    Err(error) => {
                        log::warn!("sky: {error}");
                        RETRY
                    }
                };
                thread::sleep(wait);
            }
        });
        Ok(Self::with(news))
    }

    pub fn with(news: Receiver<Now>) -> Self {
        Self { news, last: None }
    }

    /// 今の天気。まだ聞けていないか、古くなっていれば `None`。
    pub fn now(&mut self, seconds: f64) -> Option<Now> {
        if let Some(now) = self.news.try_iter().last() {
            self.last = Some((now, seconds));
        }
        let (now, at) = self.last?;
        (seconds - at <= STALE).then_some(now)
    }
}

fn ask((latitude, longitude): (f64, f64)) -> Result<Now, String> {
    let url = format!(
        "{URL}?latitude={latitude:.1}&longitude={longitude:.1}&current=weather_code,temperature_2m\
        &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max\
        &forecast_days=3&timezone=auto"
    );
    let text = fetch(&url)?;
    let value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    read(&value).ok_or_else(|| "odd reply".into())
}

/// ネットから文を 1 つ取ってくる。
pub(crate) fn fetch(url: &str) -> Result<String, String> {
    let data = download(url, PATIENCE, 8_000_000)?;
    String::from_utf8(data).map_err(|e| e.to_string())
}

/// ネットから `most` バイトまでのデータを取ってくる。
pub(crate) fn download(url: &str, patience: Duration, most: usize) -> Result<Vec<u8>, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    // 場所の入った URL をログに残さない
    let data = runtime
        .block_on(async {
            let client = reqwest::Client::builder().timeout(patience).build()?;
            let mut reply = client.get(url).send().await?.error_for_status()?;
            let mut data = vec![];
            while let Some(part) = reply.chunk().await? {
                data.extend_from_slice(&part);
                if data.len() > most {
                    return Ok(None);
                }
            }
            Ok(Some(data))
        })
        .map_err(|e: reqwest::Error| e.without_url().to_string())?;
    data.ok_or_else(|| "too large".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_place_is_rounded_and_checked() {
        assert_eq!(place("35.6895, 139.6917\n"), Some((35.7, 139.7)));
        assert_eq!(place("-33.86 151.21"), Some((-33.9, 151.2)));
        for bad in ["", "35.7", "a b", "95 10", "10 200", "NaN 1", "1 2 3"] {
            assert_eq!(place(bad), None, "{bad}");
        }
    }

    #[test]
    fn codes_become_the_island_weather() {
        let of = |code| weather(code);
        for (codes, sky) in [
            (&[0, 1, 2][..], Weather::Sunny),
            (&[3, 45, 48], Weather::Cloudy),
            (&[51, 57, 61, 67, 80, 82, 95, 99], Weather::Rain),
            (&[71, 75, 77, 85, 86], Weather::Snow),
        ] {
            for code in codes {
                assert_eq!(of(*code), Some(sky), "{code}");
            }
        }
        assert_eq!(of(7), None);
    }

    #[test]
    fn reads_the_reply() {
        let reply = json!({"current": {"weather_code": 53, "temperature_2m": 5.4}});
        let rain = Now {
            weather: Weather::Rain,
            celsius: 5.4,
            days: [None; 3],
        };
        assert_eq!(read(&reply), Some(rain));
        assert_eq!(read(&json!({"error": true})), None);
    }

    #[test]
    fn tomorrow_is_found_by_its_date() {
        let reply = json!({
            "current": {"weather_code": 0, "temperature_2m": 5.},
            "daily": {
                "time": ["2026-12-30", "2026-12-31", "2027-01-01"],
                "weather_code": [0, 71, 63],
                "temperature_2m_max": [9.6, 4.2, 8.],
                "temperature_2m_min": [1., -1.4, 3.],
                "precipitation_probability_max": [0, 85, null],
            },
        });
        let now = read(&reply).unwrap();
        let on = |text: &str| now.tomorrow(text.parse().unwrap());
        let snow = Day {
            date: "2026-12-31".parse().unwrap(),
            weather: Weather::Snow,
            high: 4.2,
            low: -1.4,
            chance: Some(85),
        };
        assert_eq!(on("2026-12-30"), Some(snow));
        // 聞いた後に日付が変わっても、次の日を出す。年もまたぐ
        let next = on("2026-12-31").unwrap();
        assert_eq!((next.weather, next.chance), (Weather::Rain, None));
        assert_eq!(on("2027-01-01"), None);
    }

    #[test]
    fn old_news_is_dropped() {
        let (tell, news) = channel();
        let mut sky = Sky::with(news);
        assert_eq!(sky.now(0.), None);
        let now = Now {
            weather: Weather::Snow,
            celsius: -1.,
            days: [None; 3],
        };
        tell.send(now).unwrap();
        assert_eq!(sky.now(10.), Some(now));
        assert_eq!(sky.now(STALE), Some(now));
        assert_eq!(sky.now(STALE + 11.), None);
    }
}
