use std::collections::VecDeque;
use std::fs;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct SysMetrics {
    pub cpu_pct: f64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub ram_pct: f64,
    pub temp_c: Option<f64>,
    pub bat_pct: Option<u8>,
    pub bat_charging: bool,
    pub rx_kbps: f64,
    pub tx_kbps: f64,
    pub uptime_str: String,
    pub hostname: String,
    pub kernel: String,
    pub cpu_hist: Vec<f64>,
    pub net_hist: Vec<f64>,
}

impl Default for SysMetrics {
    fn default() -> Self {
        Self {
            cpu_pct: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            ram_pct: 0.0,
            temp_c: None,
            bat_pct: None,
            bat_charging: false,
            rx_kbps: 0.0,
            tx_kbps: 0.0,
            uptime_str: "0m".to_string(),
            hostname: "linux".to_string(),
            kernel: String::new(),
            cpu_hist: vec![0.0; 60],
            net_hist: vec![0.0; 60],
        }
    }
}

fn read_cpu_times() -> Option<(u64, u64)> {
    let txt = fs::read_to_string("/proc/stat").ok()?;
    let line = txt.lines().next()?;
    let nums: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if nums.len() < 4 {
        return None;
    }
    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    let total: u64 = nums.iter().sum();
    Some((idle, total))
}

fn read_meminfo() -> (f64, f64, f64) {
    let Ok(txt) = fs::read_to_string("/proc/meminfo") else {
        return (0.0, 0.0, 0.0);
    };
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for line in txt.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        }
    }
    if total_kb == 0 {
        return (0.0, 0.0, 0.0);
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    let total_gb = total_kb as f64 / 1048576.0;
    let used_gb = used_kb as f64 / 1048576.0;
    let pct = (used_kb as f64 / total_kb as f64) * 100.0;
    (used_gb, total_gb, pct)
}

fn read_cpu_temp() -> Option<f64> {
    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for ent in entries.flatten() {
            let p = ent.path();
            let name = fs::read_to_string(p.join("name")).unwrap_or_default();
            let n = name.trim().to_lowercase();
            if n.contains("k10temp") || n.contains("coretemp") || n.contains("zenpower") || n.contains("cpu") {
                if let Ok(raw) = fs::read_to_string(p.join("temp1_input")) {
                    if let Ok(mv) = raw.trim().parse::<f64>() {
                        let c = mv / 1000.0;
                        if (15.0..=115.0).contains(&c) {
                            return Some(c);
                        }
                    }
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir("/sys/class/thermal") {
        for ent in entries.flatten() {
            let p = ent.path();
            if let Ok(raw) = fs::read_to_string(p.join("temp")) {
                if let Ok(mv) = raw.trim().parse::<f64>() {
                    let c = if mv > 1000.0 { mv / 1000.0 } else { mv };
                    if (15.0..=115.0).contains(&c) {
                        return Some(c);
                    }
                }
            }
        }
    }
    None
}

fn read_battery() -> (Option<u8>, bool) {
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for ent in entries.flatten() {
            let name = ent.file_name().to_string_lossy().to_string();
            if name.starts_with("BAT") {
                let p = ent.path();
                let pct = fs::read_to_string(p.join("capacity"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u8>().ok());
                let chg = fs::read_to_string(p.join("status"))
                    .map(|s| {
                        let st = s.trim();
                        st.eq_ignore_ascii_case("Charging") || st.eq_ignore_ascii_case("Full")
                    })
                    .unwrap_or(false);
                if pct.is_some() {
                    return (pct, chg);
                }
            }
        }
    }
    (None, false)
}

fn read_net_bytes() -> (u64, u64) {
    let Ok(txt) = fs::read_to_string("/proc/net/dev") else {
        return (0, 0);
    };
    let mut rx = 0u64;
    let mut tx = 0u64;
    for line in txt.lines().skip(2) {
        let Some((iface, stats)) = line.split_once(':') else {
            continue;
        };
        if iface.trim() == "lo" {
            continue;
        }
        let cols: Vec<u64> = stats
            .split_whitespace()
            .filter_map(|s| s.parse::<u64>().ok())
            .collect();
        if cols.len() >= 9 {
            rx = rx.saturating_add(cols[0]);
            tx = tx.saturating_add(cols[8]);
        }
    }
    (rx, tx)
}

fn read_uptime() -> String {
    let Ok(txt) = fs::read_to_string("/proc/uptime") else {
        return "0m".to_string();
    };
    let secs = txt
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;
    let mins = secs / 60;
    let h = mins / 60;
    let m = mins % 60;
    if h > 0 {
        format!("{}h {}m", h, m)
    } else {
        format!("{}m", m)
    }
}

pub fn spawn_sysinfo_thread() -> Arc<Mutex<SysMetrics>> {
    let hostname = fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "linux".to_string());
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| {
            s.trim()
                .split('-')
                .next()
                .unwrap_or(s.trim())
                .to_string()
        })
        .unwrap_or_default();

    let init = SysMetrics {
        hostname,
        kernel,
        ..Default::default()
    };
    let shared = Arc::new(Mutex::new(init));
    let bg = Arc::clone(&shared);

    thread::spawn(move || {
        let mut prev_cpu = read_cpu_times();
        let mut prev_net = read_net_bytes();
        let mut cpu_q: VecDeque<f64> = VecDeque::from(vec![0.0; 60]);
        let mut net_q: VecDeque<f64> = VecDeque::from(vec![0.0; 60]);

        loop {
            thread::sleep(Duration::from_millis(500));

            let mut cpu_pct = 0.0;
            if let Some((idle, total)) = read_cpu_times() {
                if let Some((pi, pt)) = prev_cpu {
                    let d_tot = total.saturating_sub(pt);
                    let d_idle = idle.saturating_sub(pi);
                    if d_tot > 0 {
                        cpu_pct = ((d_tot - d_idle) as f64 / d_tot as f64) * 100.0;
                    }
                }
                prev_cpu = Some((idle, total));
            }

            let (rx_now, tx_now) = read_net_bytes();
            let rx_kbps = (rx_now.saturating_sub(prev_net.0) as f64) / 1024.0 / 0.5;
            let tx_kbps = (tx_now.saturating_sub(prev_net.1) as f64) / 1024.0 / 0.5;
            prev_net = (rx_now, tx_now);

            let net_norm = ((rx_kbps + tx_kbps) / 512.0 * 100.0).clamp(0.0, 100.0);

            cpu_q.pop_front();
            cpu_q.push_back(cpu_pct.clamp(0.0, 100.0));
            net_q.pop_front();
            net_q.push_back(net_norm);

            let (ram_used, ram_total, ram_pct) = read_meminfo();
            let temp_c = read_cpu_temp();
            let (bat_pct, bat_chg) = read_battery();
            let uptime_str = read_uptime();

            if let Ok(mut g) = bg.lock() {
                g.cpu_pct = cpu_pct;
                g.ram_used_gb = ram_used;
                g.ram_total_gb = ram_total;
                g.ram_pct = ram_pct;
                g.temp_c = temp_c;
                g.bat_pct = bat_pct;
                g.bat_charging = bat_chg;
                g.rx_kbps = rx_kbps;
                g.tx_kbps = tx_kbps;
                g.uptime_str = uptime_str;
                g.cpu_hist = cpu_q.iter().copied().collect();
                g.net_hist = net_q.iter().copied().collect();
            }
        }
    });

    shared
}
