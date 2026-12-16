use std::collections::HashMap;
use std::fs;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct AppPlanet {
    pub name: String,
    pub pids: Vec<i32>,
    pub cpu_pct: f64,
    pub ram_mb: f64,
}

fn total_cpu_ticks() -> u64 {
    let Ok(txt) = fs::read_to_string("/proc/stat") else {
        return 0;
    };
    let Some(line) = txt.lines().next() else {
        return 0;
    };
    line.split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse::<u64>().ok())
        .sum()
}

fn clean_proc_name(raw: &str) -> String {
    let s = raw.trim().trim_start_matches('.');
    let s = s.strip_suffix("-wrapped").unwrap_or(s);
    let s = s.strip_suffix("-wrappe").unwrap_or(s);
    if s.starts_with("Isolated Web") || s.starts_with("Web Content") {
        "firefox".to_string()
    } else if s.starts_with("chrome") || s.starts_with("chromium") {
        "chromium".to_string()
    } else {
        s.to_lowercase()
    }
}

fn is_ignored_proc(name: &str) -> bool {
    matches!(
        name,
        "brume" | "systemd" | "dbus-daemon" | "wireplumber" | "pipewire"
            | "xdg-desktop-por" | "sd-pam" | "fish" | "bash" | "zsh"
    ) || name.starts_with("kworker")
        || name.starts_with("ksoftirqd")
        || name.starts_with("migration")
}

fn read_all_pids() -> HashMap<i32, (String, u64, f64)> {
    let mut map = HashMap::new();
    let my_pid = std::process::id() as i32;
    let Ok(entries) = fs::read_dir("/proc") else {
        return map;
    };
    for ent in entries.flatten() {
        let fname = ent.file_name();
        let Ok(pid) = fname.to_string_lossy().parse::<i32>() else {
            continue;
        };
        if pid <= 2 || pid == my_pid {
            continue;
        }
        let pdir = ent.path();
        let Ok(stat_txt) = fs::read_to_string(pdir.join("stat")) else {
            continue;
        };
        let Some(rparen) = stat_txt.rfind(')') else {
            continue;
        };
        let Some(lparen) = stat_txt.find('(') else {
            continue;
        };
        if rparen <= lparen {
            continue;
        }
        let comm_raw = &stat_txt[lparen + 1..rparen];
        let name = clean_proc_name(comm_raw);
        if is_ignored_proc(&name) {
            continue;
        }

        let rest: Vec<&str> = stat_txt[rparen + 1..].split_whitespace().collect();
        if rest.len() <= 12 {
            continue;
        }
        let utime: u64 = rest[11].parse().unwrap_or(0);
        let stime: u64 = rest[12].parse().unwrap_or(0);

        let ram_mb = fs::read_to_string(pdir.join("statm"))
            .ok()
            .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
            .map(|pages| (pages as f64) * 4096.0 / 1_048_576.0)
            .unwrap_or(0.0);

        map.insert(pid, (name, utime + stime, ram_mb));
    }
    map
}

pub fn spawn_procs_thread() -> Arc<Mutex<Vec<AppPlanet>>> {
    let shared = Arc::new(Mutex::new(Vec::new()));
    let bg = Arc::clone(&shared);
    let ncpu = thread::available_parallelism().map(|n| n.get() as f64).unwrap_or(4.0);

    thread::spawn(move || {
        let mut prev_total = total_cpu_ticks();
        let mut prev_procs = read_all_pids();

        loop {
            thread::sleep(Duration::from_millis(1400));
            let cur_total = total_cpu_ticks();
            let cur_procs = read_all_pids();
            let d_tot = cur_total.saturating_sub(prev_total).max(1) as f64;

            let mut grouped: HashMap<String, AppPlanet> = HashMap::new();
            for (&pid, (name, ticks, ram)) in &cur_procs {
                let d_proc = prev_procs
                    .get(&pid)
                    .map(|(_, pt, _)| ticks.saturating_sub(*pt))
                    .unwrap_or(0) as f64;
                let cpu = ((d_proc / d_tot) * 100.0 * ncpu).clamp(0.0, 999.0);

                let entry = grouped.entry(name.clone()).or_insert_with(|| AppPlanet {
                    name: name.clone(),
                    pids: Vec::new(),
                    cpu_pct: 0.0,
                    ram_mb: 0.0,
                });
                entry.pids.push(pid);
                entry.cpu_pct += cpu;
                entry.ram_mb += *ram;
            }

            let mut list: Vec<AppPlanet> = grouped
                .into_values()
                .filter(|p| p.ram_mb >= 6.0 || p.cpu_pct >= 0.3)
                .collect();
            list.sort_by(|a, b| {
                let sa = a.cpu_pct * 3.0 + a.ram_mb / 64.0;
                let sb = b.cpu_pct * 3.0 + b.ram_mb / 64.0;
                sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
            });
            list.truncate(8);

            if let Ok(mut g) = bg.lock() {
                *g = list;
            }
            prev_total = cur_total;
            prev_procs = cur_procs;
        }
    });

    shared
}

pub fn terminate_app(pids: &[i32]) {
    if pids.is_empty() {
        return;
    }
    let mut cmd = Command::new("kill");
    cmd.arg("-TERM");
    for pid in pids {
        cmd.arg(pid.to_string());
    }
    let _ = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
