//! 本当の天気。Open-Meteo (https://open-meteo.com, CC BY 4.0) に、だいたいの場所の今の天気を聞く。
use std::{
    path::Path,
    sync::mpsc::{Receiver, channel},
    thread,
    time::Duration,
};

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
        "{URL}?latitude={latitude:.1}&longitude={longitude:.1}&current=weather_code,temperature_2m"
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    // 場所の入った URL をログに残さない
    let text = runtime
        .block_on(async {
            let client = reqwest::Client::builder().timeout(PATIENCE).build()?;
            let reply = client.get(url).send().await?.error_for_status()?;
            reply.text().await
        })
        .map_err(|e: reqwest::Error| e.without_url().to_string())?;
    let value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    read(&value).ok_or_else(|| "odd reply".into())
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
        };
        assert_eq!(read(&reply), Some(rain));
        assert_eq!(read(&json!({"error": true})), None);
    }

    #[test]
    fn old_news_is_dropped() {
        let (tell, news) = channel();
        let mut sky = Sky::with(news);
        assert_eq!(sky.now(0.), None);
        let now = Now {
            weather: Weather::Snow,
            celsius: -1.,
        };
        tell.send(now).unwrap();
        assert_eq!(sky.now(10.), Some(now));
        assert_eq!(sky.now(STALE), Some(now));
        assert_eq!(sky.now(STALE + 11.), None);
    }
}
