use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const FFT_N: usize = 256;
pub const BANDS: usize = 24;

#[derive(Clone, Debug, Default)]
pub struct TrackInfo {
    pub playing: bool,
    pub artist: String,
    pub title: String,
    pub album: String,
    pub art_url: String,
    pub pos_sec: f64,
    pub len_sec: f64,
}

impl TrackInfo {
    pub fn display_name(&self) -> String {
        if !self.playing || self.title.is_empty() {
            String::new()
        } else if self.artist.is_empty() {
            self.title.clone()
        } else {
            format!("{} - {}", self.artist, self.title)
        }
    }
}

#[derive(Clone, Debug)]
pub struct AudioSnapshot {
    pub level: f32,
    pub bass: f32,
    pub mids: f32,
    pub highs: f32,
    pub bands: [f32; BANDS],
}

impl Default for AudioSnapshot {
    fn default() -> Self {
        Self { level: 0.0, bass: 0.0, mids: 0.0, highs: 0.0, bands: [0.0; BANDS] }
    }
}

#[derive(Clone)]
pub struct AudioMonitor {
    level_bits: Arc<AtomicU32>,
    band_bits: Arc<[AtomicU32; BANDS]>,
    track: Arc<Mutex<TrackInfo>>,
}

fn wpctl_default_sink_name() -> Option<String> {
    let out = Command::new("wpctl").args(["inspect", "@DEFAULT_AUDIO_SINK@"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !out.status.success() { return None; }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(pos) = line.find("node.name") {
            if let Some(q1) = line[pos..].find('"') {
                let after = &line[pos + q1 + 1..];
                if let Some(q2) = after.find('"') {
                    let name = &after[..q2];
                    if !name.is_empty() { return Some(name.to_string()); }
                }
            }
        }
    }
    None
}

fn pactl_default_monitor() -> Option<String> {
    let out = Command::new("pactl").arg("get-default-sink").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !out.status.success() { return None; }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(format!("{}.monitor", s)) }
}

fn spawn_capture_by_idx(idx: usize) -> Option<Child> {
    match idx {
        0 => {
            let t = wpctl_default_sink_name()?;
            Command::new("pw-cat").args(["--record", "--raw", "--target", &t, "-P", "{ \"stream.capture.sink\": true }", "--rate=16000", "--channels=1", "--format=s16", "-"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()
        }
        1 => Command::new("pw-cat").args(["--record", "--raw", "-P", "{ \"stream.capture.sink\": true }", "--rate=16000", "--channels=1", "--format=s16", "-"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok(),
        2 => Command::new("pw-record").args(["--raw", "-P", "{ \"stream.capture.sink\": true }", "--rate=16000", "--channels=1", "--format=s16", "-"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok(),
        3 => {
            let m = pactl_default_monitor()?;
            Command::new("parec").args([&format!("--device={}", m), "--format=s16le", "--rate=16000", "--channels=1", "--latency-msec=25"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()
        }
        _ => Command::new("parec").args(["--device=@DEFAULT_MONITOR@", "--format=s16le", "--rate=16000", "--channels=1", "--latency-msec=25"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok(),
    }
}

impl AudioMonitor {
    pub fn spawn() -> Self {
        let level_bits = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let band_bits: Arc<[AtomicU32; BANDS]> = Arc::new(std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())));
        let track = Arc::new(Mutex::new(TrackInfo::default()));
        let lv = Arc::clone(&level_bits);
        let bb = Arc::clone(&band_bits);

        thread::spawn(move || {
            let sr = 16000.0f32;
            let mut cos_tab = vec![[0.0f32; FFT_N]; BANDS];
            let mut sin_tab = vec![[0.0f32; FFT_N]; BANDS];
            for b in 0..BANDS {
                let freq = 55.0 * (6500.0f32 / 55.0).powf(b as f32 / (BANDS - 1) as f32);
                let w = std::f32::consts::TAU * freq / sr;
                for i in 0..FFT_N {
                    let hann = 0.5 * (1.0 - (std::f32::consts::TAU * i as f32 / (FFT_N - 1) as f32).cos());
                    cos_tab[b][i] = (w * i as f32).cos() * hann;
                    sin_tab[b][i] = (w * i as f32).sin() * hann;
                }
            }
            let mut ring = [0.0f32; FFT_N];
            let mut ring_pos = 0usize;
            let mut smooth_lv = 0.0f32;
            let mut smooth_bands = [0.0f32; BANDS];
            let mut agc_peak = 2.0f32;
            let mut backend_idx = 0usize;

            loop {
                if let Some(mut proc) = spawn_capture_by_idx(backend_idx) {
                    if let Some(mut stdout) = proc.stdout.take() {
                        let mut buf = [0u8; 512];
                        while stdout.read_exact(&mut buf).is_ok() {
                            let mut sum_sq = 0.0f64;
                            for chunk in buf.chunks_exact(2) {
                                let s = i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0;
                                ring[ring_pos] = s;
                                ring_pos = (ring_pos + 1) % FFT_N;
                                sum_sq += (s as f64) * (s as f64);
                            }
                            let rms = (sum_sq / (FFT_N as f64)).sqrt() as f32;
                            let norm = (rms * 5.5).clamp(0.0, 1.0);
                            let alpha_lv = if norm > smooth_lv { 0.60 } else { 0.22 };
                            smooth_lv = smooth_lv * (1.0 - alpha_lv) + norm * alpha_lv;
                            lv.store(smooth_lv.to_bits(), Ordering::Relaxed);

                            let mut raw_bands = [0.0f32; BANDS];
                            let mut frame_max = 0.001f32;
                            for b in 0..BANDS {
                                let mut re = 0.0f32;
                                let mut im = 0.0f32;
                                for i in 0..FFT_N {
                                    let sample = ring[(ring_pos + i) % FFT_N];
                                    re += sample * cos_tab[b][i];
                                    im += sample * sin_tab[b][i];
                                }
                                let raw_mag = (re * re + im * im).sqrt() * (1.0 + (b as f32 / BANDS as f32) * 1.6);
                                raw_bands[b] = raw_mag;
                                if raw_mag > frame_max { frame_max = raw_mag; }
                            }
                            agc_peak = if rms > 0.0015 { (agc_peak * 0.992).max(frame_max).max(0.6) } else { (agc_peak * 0.995).max(1.8) };
                            for b in 0..BANDS {
                                let mag = (raw_bands[b] / agc_peak).clamp(0.0, 1.0);
                                let alpha = if mag > smooth_bands[b] { 0.65 } else { 0.22 };
                                smooth_bands[b] = smooth_bands[b] * (1.0 - alpha) + mag * alpha;
                                bb[b].store(smooth_bands[b].to_bits(), Ordering::Relaxed);
                            }
                        }
                    }
                    let _ = proc.kill();
                    let _ = proc.wait();
                }
                lv.store(0.0f32.to_bits(), Ordering::Relaxed);
                for b in 0..BANDS { bb[b].store(0.0f32.to_bits(), Ordering::Relaxed); }
                backend_idx = (backend_idx + 1) % 5;
                thread::sleep(Duration::from_millis(if backend_idx == 0 { 4000 } else { 80 }));
            }
        });

        let tr = Arc::clone(&track);
        thread::spawn(move || loop {
            let mut next = TrackInfo::default();
            if let Ok(o) = Command::new("playerctl")
                .args(["metadata", "--format", "{{status}}|{{artist}}|{{title}}|{{album}}|{{position}}|{{mpris:length}}|{{mpris:artUrl}}"])
                .stdin(Stdio::null()).stderr(Stdio::null()).output()
            {
                if o.status.success() {
                    let raw = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    let p: Vec<&str> = raw.splitn(7, '|').collect();
                    if p.len() >= 7 {
                        next.playing = p[0].trim() == "Playing";
                        next.artist = p[1].trim().to_string();
                        next.title = p[2].trim().to_string();
                        next.album = p[3].trim().to_string();
                        next.pos_sec = p[4].trim().parse::<f64>().unwrap_or(0.0) / 1_000_000.0;
                        next.len_sec = p[5].trim().parse::<f64>().unwrap_or(0.0) / 1_000_000.0;
                        next.art_url = p[6].trim().to_string();
                    }
                }
            }
            if let Ok(mut g) = tr.lock() { *g = next; }
            thread::sleep(Duration::from_millis(500));
        });

        Self { level_bits, band_bits, track }
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        let level = f32::from_bits(self.level_bits.load(Ordering::Relaxed));
        let mut bands = [0.0f32; BANDS];
        for i in 0..BANDS { bands[i] = f32::from_bits(self.band_bits[i].load(Ordering::Relaxed)); }
        AudioSnapshot {
            level,
            bass: (bands[0] + bands[1] + bands[2] + bands[3]) * 0.25,
            mids: bands[4..14].iter().sum::<f32>() / 10.0,
            highs: bands[14..24].iter().sum::<f32>() / 10.0,
            bands,
        }
    }

    pub fn track_info(&self) -> TrackInfo {
        self.track.lock().map(|g| g.clone()).unwrap_or_default()
    }
}
