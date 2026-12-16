use ratatui::crossterm::cursor::MoveTo;
use ratatui::crossterm::execute;
use std::fs;
use std::io::{self, Write};
use std::process::{Command, Stdio};

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 { B64[((triple >> 6) & 0x3F) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[(triple & 0x3F) as usize] as char } else { '=' });
    }
    out
}

fn decode_percent(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(val) = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|hx| u8::from_str_radix(hx, 16).ok())
                .ok_or(())
            {
                out.push(val);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn clear_kitty_images() {
    let mut out = io::stdout();
    let _ = out.write_all(b"\x1b_Ga=d,d=A,q=2\x1b\\");
    let _ = out.flush();
}

pub fn clear_kitty_id(id: u32) {
    let mut out = io::stdout();
    let seq = format!("\x1b_Ga=d,d=I,i={},q=2\x1b\\", id);
    let _ = out.write_all(seq.as_bytes());
    let _ = out.flush();
}

fn send_kitty_chunks(col: u16, row: u16, header_prefix: &str, payload: &[u8]) {
    let b64 = encode_base64(payload);
    let mut out = io::stdout();
    let _ = execute!(out, MoveTo(col, row));

    let bytes = b64.as_bytes();
    let chunk_sz = 3072usize;
    let total_chunks = (bytes.len() + chunk_sz - 1) / chunk_sz;
    for (idx, chunk) in bytes.chunks(chunk_sz).enumerate() {
        let more = if idx + 1 < total_chunks { 1 } else { 0 };
        let hdr = if idx == 0 {
            format!("{},m={};", header_prefix, more)
        } else {
            format!("\x1b_Gm={},q=2;", more)
        };
        let _ = out.write_all(hdr.as_bytes());
        let _ = out.write_all(chunk);
        let _ = out.write_all(b"\x1b\\");
    }
    let _ = out.flush();
}

pub fn draw_kitty_png(col: u16, row: u16, cols: u16, rows: u16, png_bytes: &[u8]) {
    if png_bytes.is_empty() || cols == 0 || rows == 0 {
        return;
    }
    clear_kitty_id(42);
    let hdr = format!("\x1b_Ga=T,f=100,i=42,p=1,c={},r={},C=1,q=2", cols, rows);
    send_kitty_chunks(col, row, &hdr, png_bytes);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_kitty_rgba(
    id: u32,
    col: u16,
    row: u16,
    cols: u16,
    rows: u16,
    w: u32,
    h: u32,
    rgba: &[u8],
    clear_first: bool,
) {
    if rgba.is_empty() || cols == 0 || rows == 0 {
        return;
    }
    if clear_first {
        clear_kitty_id(id);
    }
    let hdr = format!(
        "\x1b_Ga=T,f=32,s={},v={},i={},p=1,c={},r={},C=1,q=2",
        w, h, id, cols, rows
    );
    send_kitty_chunks(col, row, &hdr, rgba);
}

pub fn prepare_cover_png(art_url: &str) -> Option<Vec<u8>> {
    if art_url.trim().is_empty() {
        return None;
    }
    let raw_path = "/tmp/brume_raw_art";
    let png_path = "/tmp/brume_cover.png";

    if let Some(local) = art_url.strip_prefix("file://") {
        let decoded = decode_percent(local);
        if fs::copy(&decoded, raw_path).is_err() {
            fs::copy(local, raw_path).ok()?;
        }
    } else if art_url.starts_with("http://") || art_url.starts_with("https://") {
        let st = Command::new("curl")
            .args(["-sfL", "--connect-timeout", "4", "--max-time", "8", "-o", raw_path, art_url])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().ok()?;
        if !st.success() { return None; }
    } else if fs::metadata(art_url).is_ok() {
        fs::copy(art_url, raw_path).ok()?;
    } else {
        return None;
    }

    let vf_rounded = "scale=320:320:force_original_aspect_ratio=increase,crop=320:320,format=rgba,geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='if(lte(hypot(max(abs(X-160)-132,0),max(abs(Y-160)-132,0)),28),255,0)'";
    let ok = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i", raw_path, "-vf", vf_rounded, png_path])
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()
        .map(|s| s.success()).unwrap_or(false);

    if !ok {
        let _ = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-i", raw_path, "-vf", "scale=320:320:force_original_aspect_ratio=increase,crop=320:320", png_path])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    fs::read(png_path).ok()
}
