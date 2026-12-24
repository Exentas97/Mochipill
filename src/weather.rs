use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::core::Result;

use crate::http::Request;

// open-meteo.com, free and without an account
const PLACES: &str = "geocoding-api.open-meteo.com";
const FORECAST: &str = "api.open-meteo.com";
const EVERY: Duration = Duration::from_secs(30 * 60);
const AFTER_AN_ERROR: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Thunder,
}

impl Sky {
    // the wmo numbers for weather
    fn from_code(code: u32) -> Self {
        match code {
            0 | 1 => Self::Clear,
            2 => Self::Partly,
            45 | 48 => Self::Fog,
            51..=67 | 80..=82 => Self::Rain,
            71..=77 | 85 | 86 => Self::Snow,
            95..=99 => Self::Thunder,
            _ => Self::Cloudy,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Partly => "Partly cloudy",
            Self::Cloudy => "Cloudy",
            Self::Fog => "Fog",
            Self::Rain => "Rain",
            Self::Snow => "Snow",
            Self::Thunder => "Thunderstorm",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    pub celsius: f32,
    pub sky: Sky,
    pub day: bool,
}

pub struct Forecast {
    now: Arc<Mutex<Option<Weather>>>,
    place: Sender<Option<Place>>,
}

impl Forecast {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let now = Arc::new(Mutex::new(None));
        let (place, places) = channel::<Option<Place>>();
        let shared = now.clone();
        std::thread::spawn(move || {
            let mut place = None;
            let mut wait = EVERY;
            loop {
                // sleeps for good while no city is chosen
                let changed = match place {
                    Some(_) => places.recv_timeout(wait),
                    None => places.recv().map_err(|_| RecvTimeoutError::Disconnected),
                };
                match changed {
                    Ok(new) => {
                        place = new;
                        *shared.lock().unwrap() = None;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                wait = EVERY;
                if let Some(place) = &place {
                    match look(place) {
                        Ok(weather) => *shared.lock().unwrap() = weather,
                        Err(_) => wait = AFTER_AN_ERROR,
                    }
                }
                wake();
            }
        });
        Self { now, place }
    }

    pub fn follow(&self, place: Option<Place>) {
        let _ = self.place.send(place);
    }

    pub fn now(&self) -> Option<Weather> {
        *self.now.lock().unwrap()
    }
}

fn look(place: &Place) -> Result<Option<Weather>> {
    // two decimals are about a kilometre, no need to tell more
    let path = format!(
        "/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,weather_code,is_day",
        place.latitude, place.longitude
    );
    let body = Request::send(FORECAST, &path, true)?.body()?;
    Ok(parse_weather(&String::from_utf8_lossy(&body)))
}

pub fn find(city: &str) -> Result<Option<Place>> {
    let path = format!("/v1/search?name={}&count=1", encoded(city.trim()));
    let body = Request::send(PLACES, &path, true)?.body()?;
    Ok(parse_place(&String::from_utf8_lossy(&body)))
}

fn parse_weather(json: &str) -> Option<Weather> {
    let now = json.split_once("\"current\":")?.1;
    let number = |key| value(now, key)?.parse::<f32>().ok();
    Some(Weather {
        celsius: number("temperature_2m")?,
        sky: Sky::from_code(number("weather_code")? as u32),
        day: number("is_day")? > 0.0,
    })
}

fn parse_place(json: &str) -> Option<Place> {
    let found = json.split_once("\"results\":")?.1;
    let name = value(found, "name")?.replace('=', " ");
    Some(Place {
        name: name.replace(['\r', '\n'], " "),
        latitude: value(found, "latitude")?.parse().ok()?,
        longitude: value(found, "longitude")?.parse().ok()?,
    })
}

// enough json for these two answers: the first value with this name
fn value<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let rest = json.split_once(&format!("\"{key}\":"))?.1.trim_start();
    match rest.strip_prefix('"') {
        Some(text) => Some(text.split_once('"')?.0),
        None => rest.split([',', '}', ']']).next().map(str::trim),
    }
}

fn encoded(text: &str) -> String {
    let byte = |b: u8| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => char::from(b).to_string(),
        _ => format!("%{b:02X}"),
    };
    text.bytes().map(byte).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_weather() {
        let json = r#"{"current_units":{"temperature_2m":"C","weather_code":"wmo code","is_day":""},
            "current":{"time":"2026-12-24T22:30","temperature_2m":-3.6,"weather_code":73,"is_day":0}}"#;
        let expected = Weather {
            celsius: -3.6,
            sky: Sky::Snow,
            day: false,
        };
        assert_eq!(parse_weather(json), Some(expected));
        assert_eq!(parse_weather(r#"{"error":true}"#), None);
    }

    #[test]
    fn reads_a_city() {
        let json = r#"{"results":[{"id":1,"name":"S\u00e3o","latitude":-23.5,"longitude":-46.6}]}"#
            .replace("\\u00e3", "\u{e3}");
        let place = parse_place(&json).unwrap();
        assert_eq!(place.name, "S\u{e3}o");
        assert_eq!((place.latitude, place.longitude), (-23.5, -46.6));
        assert_eq!(parse_place(r#"{"generationtime_ms":0.1}"#), None);
        assert_eq!(encoded("New York \u{e9}"), "New%20York%20%C3%A9");
    }
}
