use std::collections::HashMap;
use std::fs;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct NetNode {
    pub label: String,
    pub port: u16,
    pub count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct NetSnap {
    pub nodes: Vec<NetNode>,
    pub total_conns: usize,
}

fn clean_name(raw: &str) -> String {
    let s = raw.trim().trim_start_matches('.');
    let s = s.strip_suffix("-wrapped").unwrap_or(s);
    let s = s.strip_suffix("-wrappe").unwrap_or(s);
    if s.starts_with("Isolated Web") || s.starts_with("Web Content") { "firefox".to_string() }
    else if s.starts_with("chrome") || s.starts_with("chromium") { "chromium".to_string() }
    else { s.to_lowercase() }
}

fn build_inode_map() -> HashMap<u64, String> {
    let mut map = HashMap::new();
    let Ok(entries) = fs::read_dir("/proc") else { return map; };
    for ent in entries.flatten() {
        if ent.file_name().to_string_lossy().parse::<u32>().is_err() { continue; }
        let pdir = ent.path();
        let Ok(fds) = fs::read_dir(pdir.join("fd")) else { continue; };
        let mut comm: Option<String> = None;
        for fd in fds.flatten() {
            let Ok(target) = fs::read_link(fd.path()) else { continue; };
            let ts = target.to_string_lossy();
            if let Some(rest) = ts.strip_prefix("socket:[") {
                if let Some(num) = rest.strip_suffix(']') {
                    if let Ok(ino) = num.parse::<u64>() {
                        let name = comm.get_or_insert_with(|| {
                            fs::read_to_string(pdir.join("comm")).map(|c| clean_name(&c)).unwrap_or_else(|_| "net".into())
                        });
                        map.insert(ino, name.clone());
                    }
                }
            }
        }
    }
    map
}

fn read_tcp_file(path: &str, inodes: &HashMap<u64, String>, out: &mut Vec<(String, u16)>) {
    let Ok(txt) = fs::read_to_string(path) else { return; };
    for line in txt.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 { continue; }
        let st = cols[3];
        if st == "0A" || st == "00" { continue; }
        let rem_port = cols[2].split_once(':').and_then(|(_, p)| u16::from_str_radix(p, 16).ok()).unwrap_or(0);
        if rem_port == 0 { continue; }
        let ino = cols[9].parse::<u64>().unwrap_or(0);
        let name = inodes.get(&ino).cloned().unwrap_or_else(|| format!(":{}", rem_port));
        out.push((name, rem_port));
    }
}

pub fn spawn_net_thread() -> Arc<Mutex<NetSnap>> {
    let shared = Arc::new(Mutex::new(NetSnap::default()));
    let bg = Arc::clone(&shared);
    thread::spawn(move || loop {
        let inodes = build_inode_map();
        let mut raw = Vec::new();
        read_tcp_file("/proc/net/tcp", &inodes, &mut raw);
        read_tcp_file("/proc/net/tcp6", &inodes, &mut raw);
        let total_conns = raw.len();

        let mut grouped: HashMap<String, (u16, usize)> = HashMap::new();
        for (name, port) in raw {
            let e = grouped.entry(name).or_insert((port, 0));
            e.1 += 1;
        }
        let mut nodes: Vec<NetNode> = grouped.into_iter().map(|(label, (port, count))| NetNode { label, port, count }).collect();
        nodes.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));
        nodes.truncate(10);

        if let Ok(mut g) = bg.lock() {
            g.nodes = nodes;
            g.total_conns = total_conns;
        }
        thread::sleep(Duration::from_millis(1400));
    });
    shared
}
