use serde_json::Value;
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Clone, Debug)]
pub struct LyricLine { pub time_sec: f64, pub text: String }

#[derive(Clone, Debug, Default)]
pub struct TrackLyrics { pub synced: Vec<LyricLine>, pub plain: Vec<String> }

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut rest = line.trim();
        let mut times = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                if let Some((mm, ss)) = rest[1..end].split_once(':') {
                    if let (Ok(m), Ok(s)) = (mm.parse::<f64>(), ss.parse::<f64>()) { times.push(m * 60.0 + s); }
                }
                rest = rest[end + 1..].trim_start();
            } else { break; }
        }
        let text = rest.trim().to_string();
        if !times.is_empty() && !text.is_empty() {
            for t in times { out.push(LyricLine { time_sec: t, text: text.clone() }); }
        }
    }
    out.sort_by(|a, b| a.time_sec.partial_cmp(&b.time_sec).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn extract_from_json(v: &Value) -> Option<TrackLyrics> {
    let synced = v.get("syncedLyrics").and_then(|x| x.as_str()).map(parse_lrc).unwrap_or_default();
    let plain: Vec<String> = v.get("plainLyrics").and_then(|x| x.as_str())
        .map(|p| p.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default();
    if !synced.is_empty() || !plain.is_empty() { Some(TrackLyrics { synced, plain }) } else { None }
}

fn curl_json(url: &str) -> Option<Value> {
    let o = Command::new("curl")
        .args(["-sfL", "--connect-timeout", "4", "--max-time", "6", url])
        .stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !o.status.success() { return None; }
    serde_json::from_slice::<Value>(&o.stdout).ok()
}

fn title_variants(title: &str) -> Vec<String> {
    let mut v = Vec::new();
    let t0 = title.trim();
    if !t0.is_empty() { v.push(t0.to_string()); }
    let t1 = t0.split(" (").next().unwrap_or(t0).split(" [").next().unwrap_or(t0).trim();
    if !t1.is_empty() && !v.iter().any(|x| x == t1) { v.push(t1.to_string()); }
    let t2 = t1.split(" - ").next().unwrap_or(t1).trim();
    if !t2.is_empty() && !v.iter().any(|x| x == t2) { v.push(t2.to_string()); }
    v
}

fn artist_variants(artist: &str) -> Vec<String> {
    let mut v = Vec::new();
    let a0 = artist.trim();
    if !a0.is_empty() { v.push(a0.to_string()); }
    let a1 = a0.split(',').next().unwrap_or(a0)
        .split(" feat").next().unwrap_or(a0)
        .split(" & ").next().unwrap_or(a0).trim();
    if !a1.is_empty() && !v.iter().any(|x| x == a1) { v.push(a1.to_string()); }
    v
}

fn fetch_synced(artist: &str, title: &str) -> TrackLyrics {
    let titles = title_variants(title);
    if titles.is_empty() { return TrackLyrics::default(); }
    let artists = artist_variants(artist);

    for t in &titles {
        for a in &artists {
            let url = format!("https://lrclib.net/api/get?artist_name={}&track_name={}", url_encode(a), url_encode(t));
            if let Some(v) = curl_json(&url) {
                if let Some(tl) = extract_from_json(&v) { return tl; }
            }
        }
    }

    for t in &titles {
        let q = if let Some(a) = artists.last() { format!("{} {}", a, t) } else { t.clone() };
        let surl = format!("https://lrclib.net/api/search?q={}", url_encode(&q));
        if let Some(Value::Array(arr)) = curl_json(&surl) {
            let mut plain_fb: Option<TrackLyrics> = None;
            for item in &arr {
                if let Some(tl) = extract_from_json(item) {
                    if !tl.synced.is_empty() { return tl; }
                    if plain_fb.is_none() { plain_fb = Some(tl); }
                }
            }
            if let Some(fb) = plain_fb { return fb; }
        }
    }
    TrackLyrics::default()
}

pub fn spawn_lyrics_worker() -> (Sender<(String, String)>, Receiver<(String, TrackLyrics)>) {
    let (req_tx, req_rx) = mpsc::channel::<(String, String)>();
    let (res_tx, res_rx) = mpsc::channel::<(String, TrackLyrics)>();
    thread::spawn(move || {
        let mut cache: HashMap<String, TrackLyrics> = HashMap::new();
        while let Ok((artist, title)) = req_rx.recv() {
            let key = format!("{}|{}", artist, title);
            let lyr = if let Some(hit) = cache.get(&key) {
                hit.clone()
            } else {
                let fetched = fetch_synced(&artist, &title);
                if cache.len() >= 128 { cache.clear(); }
                cache.insert(key.clone(), fetched.clone());
                fetched
            };
            let _ = res_tx.send((key, lyr));
        }
    });
    (req_tx, res_rx)
}
