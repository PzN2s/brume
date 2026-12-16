use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherKind {
    Clear,
    Night,
    Rain,
    Cloudy,
    Snow,
}

#[derive(Clone, Debug)]
pub struct WeatherInfo {
    pub kind: WeatherKind,
    pub temp: String,
    pub clock_hhmm: String,
}

impl Default for WeatherInfo {
    fn default() -> Self {
        Self {
            kind: WeatherKind::Night,
            temp: "--°C".to_string(),
            clock_hhmm: "--:--".to_string(),
        }
    }
}

fn read_clock_and_hour() -> (String, u32) {
    let out = Command::new("date")
        .arg("+%H:%M|%H")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    if let Ok(o) = out {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout);
            let mut parts = s.trim().split('|');
            let hhmm = parts.next().unwrap_or("--:--").to_string();
            let hr = parts.next().and_then(|h| h.parse::<u32>().ok()).unwrap_or(20);
            return (hhmm, hr);
        }
    }
    ("--:--".to_string(), 20)
}

fn fetch_wttr(hour: u32, city: &str) -> Option<(WeatherKind, String)> {
    let clean_city = city.trim().replace(' ', "+");
    let url = if clean_city.is_empty() {
        "https://wttr.in/?format=%C|%t".to_string()
    } else {
        format!("https://wttr.in/{}?format=%C|%t", clean_city)
    };
    let out = Command::new("curl")
        .args(["-sf", "--connect-timeout", "3", "--max-time", "5", &url])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let mut parts = raw.splitn(2, '|');
    let cond = parts.next()?.trim().to_lowercase();
    let mut temp = parts.next()?.trim().to_string();
    if temp.starts_with('+') {
        temp.remove(0);
    }
    if temp.is_empty() || temp.len() > 12 || !temp.chars().any(|c| c.is_ascii_digit()) {
        temp = "--°C".to_string();
    }

    let kind = if cond.contains("rain") || cond.contains("drizzle") || cond.contains("shower") || cond.contains("thunder") {
        WeatherKind::Rain
    } else if cond.contains("snow") || cond.contains("sleet") || cond.contains("ice") {
        WeatherKind::Snow
    } else if cond.contains("cloud") || cond.contains("overcast") || cond.contains("mist") || cond.contains("fog") {
        WeatherKind::Cloudy
    } else if !(6..18).contains(&hour) {
        WeatherKind::Night
    } else {
        WeatherKind::Clear
    };

    Some((kind, temp))
}

pub fn spawn_weather_thread(city: String) -> Arc<Mutex<WeatherInfo>> {
    let state = Arc::new(Mutex::new(WeatherInfo::default()));
    let shared = Arc::clone(&state);

    thread::spawn(move || {
        let mut ticks_until_weather = 0u32;
        loop {
            let (hhmm, hour) = read_clock_and_hour();
            if let Ok(mut g) = shared.lock() {
                g.clock_hhmm = hhmm;
            }
            if ticks_until_weather == 0 {
                if let Some((kind, temp)) = fetch_wttr(hour, &city) {
                    if let Ok(mut g) = shared.lock() {
                        g.kind = kind;
                        g.temp = temp;
                    }
                } else if let Ok(mut g) = shared.lock() {
                    g.kind = if (6..18).contains(&hour) {
                        WeatherKind::Clear
                    } else {
                        WeatherKind::Night
                    };
                }
                ticks_until_weather = 900;
            } else {
                ticks_until_weather -= 1;
            }
            thread::sleep(Duration::from_secs(1));
        }
    });

    state
}
