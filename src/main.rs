mod config;
mod integrations;
mod scenes;
mod theme;
mod ui;

use config::BrumeConfig;
use integrations::audio::{AudioMonitor, AudioSnapshot};
use integrations::kitty::{clear_kitty_id, clear_kitty_images, draw_kitty_png, draw_kitty_rgba, prepare_cover_png};
use integrations::lyrics::{spawn_lyrics_worker, TrackLyrics};
use integrations::netinfo::{spawn_net_thread, NetSnap};
use integrations::notes::NotesPad;
use integrations::procs::{spawn_procs_thread, AppPlanet};
use integrations::sysinfo::{spawn_sysinfo_thread, SysMetrics};
use integrations::weather::{spawn_weather_thread, WeatherInfo, WeatherKind};
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::Show;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    MouseButton, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::layout::Rect;
use ratatui::{Frame, Terminal};
use scenes::stage::StageScene;
use scenes::{SceneEngine, SceneKind};
use std::io::{self, stdout, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use theme::{spawn_theme_watcher, Palette, ThemeState};
use ui::cat::{render_cat_rgba, CatController, CatVisualKey, CAT_H, CAT_W};

struct TermGuard;
impl Drop for TermGuard {
    fn drop(&mut self) {
        clear_kitty_images();
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture, Show);
    }
}

fn scene_for_weather(kind: WeatherKind) -> SceneKind {
    match kind {
        WeatherKind::Rain | WeatherKind::Snow => SceneKind::Rain,
        WeatherKind::Night => SceneKind::Fireflies,
        WeatherKind::Clear | WeatherKind::Cloudy => SceneKind::Waves,
    }
}

fn playerctl_cmd(args: &[&str]) {
    let _ = Command::new("playerctl").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn launch_silq() -> &'static str {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let silq_bin = home.join(".local/bin/silq");
    if !silq_bin.exists() { return "silq not found in ~/.local/bin"; }
    let cmd = format!("{} --window || {} --region", silq_bin.display(), silq_bin.display());
    let _ = Command::new("sh").args(["-c", &cmd]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    "opened in silq"
}

fn split_utf8_progress(line: &str, prog: f64) -> (String, String, String) {
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    if n == 0 { return (String::new(), String::new(), String::new()); }
    let step = ((prog * 12.0).floor() as usize).min(11);
    let i1 = (step * n) / 12;
    let i2 = (((step + 1) * n) / 12).max(i1 + 1).min(n);
    (
        chars[..i1].iter().collect(),
        chars[i1..i2].iter().collect(),
        chars[i2..].iter().collect(),
    )
}

fn print_help() {
    println!(
        "brume 1.0.0-stable - interactive generative Braille TUI, cozy lofi & physics studio\n\
         Usage: brume [OPTIONS]\n\n\
         Options:\n\
         \x20 --scene <name>   rain, flies, waves, garden, stars, sand, aurora, pulse,\n\
         \x20                  sonic, jelly, orbit, warp, prism, slime, flock, chaos,\n\
         \x20                  stage, cosmos, net, koi, lofi, sakura, ferro\n\
         \x20 --studio         start in 4-panel Studio split mode\n\
         \x20 --focus [mins]   start focus tree timer\n\
         \x20 --clock          show large center digital clock\n\
         \x20 --lyrics         show live synced lyrics\n\
         \x20 --zen            hide HUD on startup\n\
         \x20 --screensaver    fullscreen zen mode\n\
         \x20 --check          verify palette & exit\n\
         \x20 -h, --help       show this help\n\
         \x20 -v, --version    show version"
    );
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut cli_scene: Option<SceneKind> = None;
    let mut cli_zen = false;
    let mut cli_clock = false;
    let mut cli_lyrics = false;
    let mut cli_studio = false;
    let mut screensaver = false;
    let mut cli_focus_mins: Option<u32> = None;

    let mut idx = 1usize;
    while idx < args.len() {
        match args[idx].as_str() {
            "-h" | "--help" => { print_help(); return Ok(()); }
            "-v" | "--version" => { println!("brume 1.0.0-stable"); return Ok(()); }
            "--check" => { println!("brume 1.0.0-stable ok (accent1={})", Palette::load().accent1.to_hex()); return Ok(()); }
            "--zen" => cli_zen = true,
            "--clock" => cli_clock = true,
            "--lyrics" => cli_lyrics = true,
            "--studio" => cli_studio = true,
            "--screensaver" => { screensaver = true; cli_zen = true; }
            "--scene" => { if let Some(val) = args.get(idx + 1) { cli_scene = SceneKind::from_arg(val); idx += 1; } }
            "--focus" => {
                let mins = args.get(idx + 1).and_then(|v| v.parse::<u32>().ok()).inspect(|_| idx += 1).unwrap_or(25);
                cli_focus_mins = Some(mins);
            }
            _ => {}
        }
        idx += 1;
    }

    let orig_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        clear_kitty_images();
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture, Show);
        orig_hook(info);
    }));

    enable_raw_mode()?;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen, EnableMouseCapture)?;
    let _guard = TermGuard;
    let mut terminal = Terminal::new(CrosstermBackend::new(out))?;
    terminal.clear()?;
    terminal.hide_cursor()?;

    let mut cfg = BrumeConfig::load();
    let mut theme = ThemeState::new();
    let mut notes = NotesPad::load();
    let mut engine = SceneEngine::new();
    engine.active = cfg.scene;
    engine.blend = cfg.blend;
    engine.audio_mode = cfg.audio_mode;
    engine.stage.vis_style = cfg.stage_vis;
    engine.garden.focus_duration = (cfg.focus_mins as f64) * 60.0;

    let mut auto_mode = cfg.auto_weather && cli_scene.is_none() && cli_focus_mins.is_none();
    if let Some(s) = cli_scene { engine.active = s; }
    if let Some(mins) = cli_focus_mins { engine.active = SceneKind::Garden; engine.garden.start_with_minutes(mins); }

    let mut bg_started = false;
    let mut _theme_watcher = None;
    let mut theme_rx: Option<mpsc::Receiver<()>> = None;
    let mut weather_state = None;
    let mut sys_state = None;
    let mut procs_state = None;
    let mut net_state = None;
    let mut audio_mon: Option<AudioMonitor> = None;

    let (lyr_req_tx, lyr_res_rx) = spawn_lyrics_worker();
    let (art_req_tx, art_req_rx) = mpsc::channel::<String>();
    let (art_res_tx, art_res_rx) = mpsc::channel::<(String, Option<Vec<u8>>)>();
    thread::spawn(move || {
        while let Ok(url) = art_req_rx.recv() {
            let png = prepare_cover_png(&url);
            let _ = art_res_tx.send((url, png));
        }
    });

    // HD non-ASCII Lyric Renderer (Japanese/Arabic/etc. via brume-glyph)
    let home_dir = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let glyph_bin = home_dir.join(".local/bin/brume-glyph");
    let (gl_req_tx, gl_req_rx) = mpsc::channel::<(String, u32, u32, String, String, String, String, String, String)>();
    let (gl_res_tx, gl_res_rx) = mpsc::channel::<(String, u32, u32, Vec<u8>)>();
    thread::spawn(move || {
        while let Ok(mut req) = gl_req_rx.recv() {
            while let Ok(newer) = gl_req_rx.try_recv() { req = newer; }
            let (key, w, h, c1, c2, c3, s1, s2, s3) = req;
            if !glyph_bin.exists() { continue; }
            if let Ok(o) = Command::new(&glyph_bin)
                .args([&w.to_string(), &h.to_string(), &c1, &c2, &c3, &s1, &s2, &s3])
                .stdin(Stdio::null()).stderr(Stdio::null()).output()
            {
                if o.status.success() && o.stdout.len() == (w * h * 4) as usize {
                    let _ = gl_res_tx.send((key, w, h, o.stdout));
                }
            }
        }
    });

    let mut cur_lyr_key = String::new();
    let mut lyr_fetched_key = String::new();
    let mut lyr_searching = false;
    let mut cur_lyrics = TrackLyrics::default();

    let mut cur_art_url = String::new();
    let mut cur_png: Option<Vec<u8>> = None;
    let mut last_art_rect = Rect::default();
    let mut needs_kitty_redraw = false;
    let mut kitty_drawn = false;

    let mut cat_ctrl = CatController::new();
    cat_ctrl.set_calm_toast(cfg.cat_calm);
    let mut last_cat_rect = Rect::default();
    let mut last_cat_key: Option<CatVisualKey> = None;
    let mut last_cat_cols = (theme.current.accent1, theme.current.accent2, theme.current.accent3, theme.current.fg_main);
    let mut needs_cat_redraw = true;
    let mut cat_drawn = false;

    let mut req_glyph_key = String::new();
    let mut cur_glyph: Option<(String, u32, u32, Vec<u8>)> = None;
    let mut last_glyph_drawn_key = String::new();
    let mut last_glyph_rect = Rect::default();
    let mut glyph_drawn = false;

    let mut smooth_pos = 0.0f64;
    let mut last_polled_pos = -1.0f64;

    let mut show_hud = !cli_zen;
    let mut show_clock = cfg.show_clock || cli_clock;
    let mut show_lyrics = cfg.show_lyrics || cli_lyrics;
    let mut show_sys = cfg.show_sys;
    let mut studio_mode = cfg.studio_mode || cli_studio;
    let mut show_cat = cfg.show_cat;
    let mut show_palette = false;
    let mut show_help = false;
    let mut cmd_open = false;
    let mut cmd_buf = String::new();
    let mut mouse_pos: Option<(f64, f64)> = None;
    let mut mouse_down = false;
    let mut ss_anchor: Option<(u16, u16)> = None;
    let ss_start = Instant::now();
    let mut toast: Option<(String, Instant)> = None;
    let mut last_tick = Instant::now();
    let mut frame_num = 0u64;

    loop {
        let now = Instant::now();
        let dt = (now - last_tick).as_secs_f64().clamp(0.001, 0.05);
        last_tick = now;

        if let Some(rx) = &theme_rx {
            let mut reloaded = false;
            while rx.try_recv().is_ok() { reloaded = true; }
            if reloaded { theme.reload(); }
        }
        theme.step(dt);
        cat_ctrl.update(dt);

        let weather_snap = weather_state.as_ref().and_then(|w: &std::sync::Arc<std::sync::Mutex<WeatherInfo>>| w.lock().ok().map(|g| g.clone())).unwrap_or_default();
        let sys_snap = sys_state.as_ref().and_then(|s: &std::sync::Arc<std::sync::Mutex<SysMetrics>>| s.lock().ok().map(|g| g.clone())).unwrap_or_default();
        let procs_snap: Vec<AppPlanet> = procs_state.as_ref().and_then(|p: &std::sync::Arc<std::sync::Mutex<Vec<AppPlanet>>>| p.lock().ok().map(|g| g.clone())).unwrap_or_default();
        let net_snap: NetSnap = net_state.as_ref().and_then(|n: &std::sync::Arc<std::sync::Mutex<NetSnap>>| n.lock().ok().map(|g| g.clone())).unwrap_or_default();

        if bg_started && auto_mode && !engine.garden.focus_started {
            engine.active = scene_for_weather(weather_snap.kind);
        }

        let audio_snap = audio_mon.as_ref().map(|a| a.snapshot()).unwrap_or_else(AudioSnapshot::default);
        let tinfo = audio_mon.as_ref().map(|a| a.track_info()).unwrap_or_default();
        let track = tinfo.display_name();

        if (tinfo.pos_sec - last_polled_pos).abs() > 0.8 || !tinfo.playing {
            smooth_pos = tinfo.pos_sec;
            last_polled_pos = tinfo.pos_sec;
        } else if tinfo.playing {
            smooth_pos += dt;
        }

        let need_lyrics = show_lyrics || studio_mode || engine.active == SceneKind::Stage;
        let lyr_key = format!("{}|{}", tinfo.artist, tinfo.title);
        if lyr_key != cur_lyr_key {
            cur_lyr_key = lyr_key;
            cur_lyrics = TrackLyrics::default();
            lyr_searching = false;
        }
        if need_lyrics && !tinfo.title.is_empty() && lyr_fetched_key != cur_lyr_key {
            lyr_fetched_key = cur_lyr_key.clone();
            lyr_searching = true;
            let _ = lyr_req_tx.send((tinfo.artist.clone(), tinfo.title.clone()));
        }
        while let Ok((rkey, lyr)) = lyr_res_rx.try_recv() {
            if rkey == cur_lyr_key {
                cur_lyrics = lyr;
                lyr_searching = false;
            }
        }

        if !cur_lyrics.synced.is_empty() {
            let mut cidx = 0usize;
            for (i, l) in cur_lyrics.synced.iter().enumerate() { if l.time_sec <= smooth_pos + 0.25 { cidx = i; } else { break; } }
            engine.stage.sync_lyric_idx(cidx);
        } else if !cur_lyrics.plain.is_empty() {
            let ratio = if tinfo.len_sec > 1.0 { (smooth_pos / tinfo.len_sec).clamp(0.0, 1.0) } else { 0.0 };
            let cidx = ((ratio * cur_lyrics.plain.len() as f64) as usize).min(cur_lyrics.plain.len().saturating_sub(1));
            engine.stage.sync_lyric_idx(cidx);
        }

        if tinfo.art_url != cur_art_url {
            cur_art_url = tinfo.art_url.clone();
            cur_png = None;
            needs_kitty_redraw = false;
            if kitty_drawn { clear_kitty_id(42); kitty_drawn = false; }
            if !cur_art_url.is_empty() { let _ = art_req_tx.send(cur_art_url.clone()); }
        }
        while let Ok((rurl, png)) = art_res_rx.try_recv() {
            if rurl == cur_art_url {
                cur_png = png;
                needs_kitty_redraw = cur_png.is_some();
            }
        }

        let term_size = terminal.size()?;
        let cur_w = term_size.width.max(1) as f64;
        let cur_h = term_size.height.max(1) as f64;
        let stage_area = Rect { x: 0, y: 1, width: term_size.width, height: term_size.height.saturating_sub(2) };
        let planned_art = StageScene::compute_art_rect(stage_area, show_cat);
        engine.stage.show_cat = show_cat;
        engine.stage.has_art = cur_png.is_some() && planned_art.width > 0;
        engine.stage.art_bounds = if engine.stage.has_art {
            Some((
                (planned_art.x as f64 / cur_w) * 100.0,
                (1.0 - ((planned_art.y + planned_art.height) as f64 / cur_h)) * 100.0,
                ((planned_art.x + planned_art.width) as f64 / cur_w) * 100.0,
                (1.0 - (planned_art.y as f64 / cur_h)) * 100.0,
            ))
        } else { None };

        let no_popups = !notes.open && !show_help && !show_palette && !cmd_open;
        let show_stage_art = !studio_mode && engine.active == SceneKind::Stage && no_popups;

        // Check HD non-ASCII lyric rendering (Japanese/Arabic/etc.)
        let lyric_rect = if show_stage_art { StageScene::compute_lyric_rect(stage_area) } else { Rect::default() };
        let mut want_hd_lyric = false;
        if show_stage_art && lyric_rect.width >= 16 && lyric_rect.height >= 5 {
            if let Some((line_txt, _, _, prog)) = StageScene::active_lyric_parts(&cur_lyrics, smooth_pos, tinfo.len_sec) {
                if !StageScene::normalize_ascii_punct(line_txt).is_ascii() {
                    want_hd_lyric = true;
                    let (s1, s2, s3) = split_utf8_progress(line_txt, prog);
                    let gw = ((lyric_rect.width as u32) * 10).clamp(160, 1100);
                    let gh = ((lyric_rect.height as u32) * 20).clamp(80, 340);
                    let c1 = theme.target.accent1.to_hex();
                    let c2 = theme.target.fg_main.to_hex();
                    let c3 = theme.target.fg_muted1.to_hex();
                    let gkey = format!("{}|{}|{}|{}|{}|{}|{}|{}|{}", gw, gh, c1, c2, c3, s1, s2, s3, line_txt);
                    if gkey != req_glyph_key {
                        req_glyph_key = gkey.clone();
                        let _ = gl_req_tx.send((gkey, gw, gh, c1, c2, c3, s1, s2, s3));
                    }
                }
            }
        }
        while let Ok((k, w, h, rgba)) = gl_res_rx.try_recv() {
            if k == req_glyph_key { cur_glyph = Some((k, w, h, rgba)); }
        }
        if !want_hd_lyric {
            cur_glyph = None;
            req_glyph_key.clear();
        }
        engine.stage.has_hd_lyric = want_hd_lyric && cur_glyph.is_some();

        let lofi_cat_rect = if !studio_mode && engine.active == SceneKind::Lofi && show_cat && no_popups && term_size.width >= 44 && term_size.height >= 16 {
            let sill_row = ((1.0 - 0.15) * cur_h).round() as u16;
            if sill_row >= 5 { Rect { x: (0.37 * cur_w).round() as u16, y: sill_row.saturating_sub(4), width: 10, height: 4 } }
            else { Rect::default() }
        } else { Rect::default() };

        engine.lofi.cat_bounds = if lofi_cat_rect.width > 0 {
            Some((
                (lofi_cat_rect.x as f64 / cur_w) * 100.0,
                (1.0 - ((lofi_cat_rect.y + lofi_cat_rect.height) as f64 / cur_h)) * 100.0,
                ((lofi_cat_rect.x + lofi_cat_rect.width) as f64 / cur_w) * 100.0,
                (1.0 - (lofi_cat_rect.y as f64 / cur_h)) * 100.0,
            ))
        } else { None };

        let sand_drag = if mouse_down { mouse_pos } else { None };
        engine.update(dt, &audio_snap, mouse_pos, sand_drag, show_clock, tinfo.playing, &procs_snap, &sys_snap);

        if engine.garden.take_completed() {
            let _ = Command::new("notify-send").args(["-a", "brume", "brume", "focus session complete!"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            toast = Some((format!("focus complete! (total 🌱 {})", engine.garden.sessions), Instant::now() + Duration::from_secs(4)));
        }
        if let Some((_, exp)) = &toast { if Instant::now() >= *exp { toast = None; } }

        let active_toast = toast.as_ref().map(|(m, _)| m.as_str());
        let focus_info = if engine.active == SceneKind::Garden || engine.garden.focus_started {
            Some((engine.garden.remaining_text(), engine.garden.focus_running, engine.garden.sessions))
        } else { None };
        let sand_el = if engine.active == SceneKind::Sand { Some(engine.sand.element.name()) } else { None };
        let warp_mode = if engine.active == SceneKind::Warp { Some(engine.warp.mode.name()) } else { None };
        let orbit_sel = if engine.active == SceneKind::Orbit { procs_snap.get(engine.orbit.selected) } else { None };
        let clock_opt = if show_clock { Some(weather_snap.clock_hhmm.as_str()) } else { None };

        let mut art_rect = Rect::default();
        terminal.draw(|frame: &mut Frame| {
            let area = frame.area();
            if studio_mode {
                ui::studio::render_studio(frame, area, &theme.current, &engine, &audio_snap, &sys_snap, &procs_snap, &net_snap, &weather_snap, &tinfo, &cur_lyrics, smooth_pos, &notes, clock_opt);
            } else {
                engine.render(frame, area, &theme.current, &audio_snap, &sys_snap, &procs_snap, &net_snap, clock_opt);
                if engine.active == SceneKind::Stage {
                    let stage_rect = Rect { x: area.x, y: area.y + 1, width: area.width, height: area.height.saturating_sub(2) };
                    art_rect = engine.stage.render_overlay(frame, stage_rect, &theme.current, &tinfo, &cur_lyrics, smooth_pos, &audio_snap, lyr_searching);
                }
            }
            if show_hud {
                let f_ref = focus_info.as_ref().map(|(s, r, c)| (s.as_str(), *r, *c));
                ui::hud::render_hud(
                    frame, area, &theme.current, engine.active, engine.blend, auto_mode,
                    engine.audio_mode, studio_mode, show_sys, show_lyrics, &cur_lyrics, smooth_pos,
                    sand_el, warp_mode, orbit_sel, &weather_snap, &sys_snap, &track,
                    audio_snap.level, f_ref, active_toast,
                );
            }
            if show_palette { ui::palette_lab::render_palette_lab(frame, area, &theme.current); }
            if show_help { ui::hud::render_help_popup(frame, area, &theme.current); }
            if notes.open { notes.render(frame, area, &theme.current); }
            if cmd_open { ui::cmd::render_command_bar(frame, area, &theme.current, &cmd_buf); }
        })?;
        let _ = stdout().flush();

        if show_stage_art && art_rect.width > 0 && art_rect.height > 0 {
            if let Some(png_bytes) = &cur_png {
                if needs_kitty_redraw || art_rect != last_art_rect {
                    draw_kitty_png(art_rect.x, art_rect.y, art_rect.width, art_rect.height, png_bytes);
                    last_art_rect = art_rect;
                    needs_kitty_redraw = false;
                    kitty_drawn = true;
                }
            }
        } else if kitty_drawn {
            clear_kitty_id(42);
            kitty_drawn = false;
            needs_kitty_redraw = cur_png.is_some();
        }

        if want_hd_lyric && lyric_rect.width > 0 {
            if let Some((ref gk, gw, gh, ref rgba)) = cur_glyph {
                if gk != &last_glyph_drawn_key || lyric_rect != last_glyph_rect {
                    let moved = lyric_rect != last_glyph_rect;
                    draw_kitty_rgba(
                        101, lyric_rect.x, lyric_rect.y, lyric_rect.width, lyric_rect.height,
                        gw, gh, rgba, moved && glyph_drawn,
                    );
                    last_glyph_drawn_key = gk.clone();
                    last_glyph_rect = lyric_rect;
                    glyph_drawn = true;
                }
            }
        } else if glyph_drawn {
            clear_kitty_id(101);
            glyph_drawn = false;
            last_glyph_drawn_key.clear();
        }

        let cat_rect = if show_stage_art && show_cat && engine.stage.has_art {
            StageScene::compute_cat_rect(stage_area, art_rect)
        } else if lofi_cat_rect.width > 0 {
            lofi_cat_rect
        } else {
            Rect::default()
        };
        if cat_rect.width > 0 && cat_rect.height > 0 {
            let cat_time = if engine.active == SceneKind::Lofi { engine.time } else { engine.stage.time };
            let vk = cat_ctrl.visual_key(cat_time, audio_snap.bass, tinfo.playing);
            let cur_cols = (theme.current.accent1, theme.current.accent2, theme.current.accent3, theme.current.fg_main);
            let target_cols = (theme.target.accent1, theme.target.accent2, theme.target.accent3, theme.target.fg_main);
            let cols_changed = cur_cols != last_cat_cols && (cur_cols == target_cols || frame_num % 4 == 0);
            if needs_cat_redraw || last_cat_key != Some(vk) || cat_rect != last_cat_rect || cols_changed {
                let moved = cat_rect != last_cat_rect;
                let rgba = render_cat_rgba(&vk, &theme.current);
                draw_kitty_rgba(
                    100, cat_rect.x, cat_rect.y, cat_rect.width, cat_rect.height,
                    CAT_W, CAT_H, &rgba, moved && cat_drawn,
                );
                last_cat_rect = cat_rect;
                last_cat_key = Some(vk);
                last_cat_cols = cur_cols;
                needs_cat_redraw = false;
                cat_drawn = true;
            }
        } else if cat_drawn {
            clear_kitty_id(100);
            cat_drawn = false;
            needs_cat_redraw = true;
        }

        if frame_num == 0 {
            let (tx, rx) = mpsc::channel();
            _theme_watcher = spawn_theme_watcher(tx);
            theme_rx = Some(rx);
            weather_state = Some(spawn_weather_thread(cfg.city.clone()));
            sys_state = Some(spawn_sysinfo_thread());
            procs_state = Some(spawn_procs_thread());
            net_state = Some(spawn_net_thread());
            audio_mon = Some(AudioMonitor::spawn());
            bg_started = true;
        }
        frame_num = frame_num.saturating_add(1);

        if event::poll(Duration::from_millis(16))? {
            for _ in 0..16 {
                match event::read()? {
                    Event::Resize(_, _) => {
                        needs_kitty_redraw = cur_png.is_some();
                        needs_cat_redraw = true;
                        last_glyph_drawn_key.clear();
                    }
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        if screensaver && ss_start.elapsed() > Duration::from_millis(350) { return Ok(()); }
                        if cmd_open {
                            if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) { return Ok(()); }
                            match key.code {
                                KeyCode::Esc => { cmd_open = false; cmd_buf.clear(); }
                                KeyCode::Backspace => { if cmd_buf.is_empty() { cmd_open = false; } else { cmd_buf.pop(); } }
                                KeyCode::Enter => {
                                    let raw = cmd_buf.trim().trim_start_matches(':').trim_start_matches('/').to_lowercase();
                                    cmd_open = false; cmd_buf.clear();
                                    if !raw.is_empty() {
                                        let parts: Vec<&str> = raw.split_whitespace().collect();
                                        let mut cfg_dirty = false;
                                        match parts[0] {
                                            "q" | "quit" | "exit" => return Ok(()),
                                            "wave" | "shockwave" | "morph" => { engine.trigger_shockwave(); toast = Some(("color wave".into(), Instant::now() + Duration::from_secs(2))); }
                                            "cat" | "kitty" => {
                                                show_cat = !show_cat;
                                                toast = Some((if show_cat { "cat: on" } else { "cat: off" }.into(), Instant::now() + Duration::from_secs(2)));
                                                cfg_dirty = true;
                                            }
                                            "vis" => {
                                                if let Some(arg) = parts.get(1) {
                                                    engine.stage.vis_style = match *arg { "bars" | "1" => 1, "mist" | "2" => 2, _ => 0 };
                                                } else {
                                                    engine.stage.cycle_vis();
                                                }
                                                toast = Some((format!("vis: {}", engine.stage.vis_name()), Instant::now() + Duration::from_secs(2)));
                                                cfg_dirty = true;
                                            }
                                            "toast" | "loaf" | "calm" | "stop" => {
                                                cat_ctrl.set_calm_toast(!cat_ctrl.calm_toast);
                                                toast = Some((if cat_ctrl.calm_toast { "cat: toast loaf" } else { "cat: playful" }.into(), Instant::now() + Duration::from_secs(2)));
                                                cfg_dirty = true;
                                            }
                                            "studio" => { studio_mode = !studio_mode; cfg_dirty = true; }
                                            "clock" => { show_clock = !show_clock; cfg_dirty = true; }
                                            "lyrics" => { show_lyrics = !show_lyrics; cfg_dirty = true; }
                                            "sys" => { show_sys = !show_sys; cfg_dirty = true; }
                                            "hud" | "zen" => { show_hud = !show_hud; }
                                            "notes" => { notes.open = true; }
                                            "pal" | "palette" => { show_palette = !show_palette; }
                                            "silq" => { toast = Some((launch_silq().into(), Instant::now() + Duration::from_secs(2))); }
                                            "blend" => if let Some(arg) = parts.get(1) {
                                                if *arg == "off" || *arg == "none" { engine.blend = None; cfg_dirty = true; }
                                                else if let Some(s) = SceneKind::from_arg(arg) { engine.blend = Some(s); cfg_dirty = true; }
                                            },
                                            "audio" => {
                                                if let Some(arg) = parts.get(1) { engine.audio_mode = match *arg { "off" | "0" => 0, "hyper" | "boost" | "2" => 2, _ => 1 }; }
                                                else { engine.cycle_audio_mode(); }
                                                cfg_dirty = true;
                                            }
                                            "focus" => {
                                                let mins = parts.get(1).and_then(|v| v.parse::<u32>().ok()).unwrap_or(25);
                                                auto_mode = false; engine.active = SceneKind::Garden; engine.garden.start_with_minutes(mins);
                                            }
                                            "scene" => if let Some(arg) = parts.get(1).and_then(|a| SceneKind::from_arg(a)) { auto_mode = false; engine.active = arg; cfg_dirty = true; },
                                            other => if let Some(s) = SceneKind::from_arg(other) { auto_mode = false; engine.active = s; cfg_dirty = true; }
                                                else { toast = Some((format!("unknown cmd: {}", other), Instant::now() + Duration::from_secs(2))); }
                                        }
                                        if cfg_dirty {
                                            cfg.scene = engine.active; cfg.blend = engine.blend; cfg.auto_weather = auto_mode;
                                            cfg.show_clock = show_clock; cfg.show_lyrics = show_lyrics; cfg.show_sys = show_sys;
                                            cfg.studio_mode = studio_mode; cfg.show_cat = show_cat; cfg.cat_calm = cat_ctrl.calm_toast;
                                            cfg.stage_vis = engine.stage.vis_style; cfg.audio_mode = engine.audio_mode; cfg.save();
                                        }
                                    }
                                }
                                KeyCode::Char(c) => cmd_buf.push(c),
                                _ => {}
                            }
                        } else if notes.open {
                            if key.modifiers.contains(KeyModifiers::CONTROL) {
                                match key.code {
                                    KeyCode::Char('c') | KeyCode::Char('C') => { notes.save(); return Ok(()); }
                                    KeyCode::Char('t') | KeyCode::Char('T') => notes.insert_todo(),
                                    KeyCode::Char('x') | KeyCode::Char('X') => notes.toggle_todo(),
                                    KeyCode::Char('d') | KeyCode::Char('D') => notes.delete_line(),
                                    KeyCode::Char('s') | KeyCode::Char('S') => { notes.save(); toast = Some(("notes saved".into(), Instant::now() + Duration::from_secs(2))); }
                                    _ => {}
                                }
                            } else {
                                match key.code {
                                    KeyCode::Esc => { notes.open = false; notes.save(); toast = Some(("notes saved".into(), Instant::now() + Duration::from_secs(2))); }
                                    KeyCode::Tab => notes.toggle_todo(),
                                    KeyCode::Enter => notes.newline(),
                                    KeyCode::Backspace => notes.backspace(),
                                    KeyCode::Left => notes.move_left(),
                                    KeyCode::Right => notes.move_right(),
                                    KeyCode::Up => notes.move_up(),
                                    KeyCode::Down => notes.move_down(),
                                    KeyCode::Char(c) => notes.insert_char(c),
                                    _ => {}
                                }
                            }
                        } else if show_help {
                            if matches!(key.code, KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')) { show_help = false; }
                        } else if show_palette {
                            if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) { return Ok(()); }
                            match key.code {
                                KeyCode::Esc | KeyCode::Char('p') | KeyCode::Char('P') => show_palette = false,
                                KeyCode::Char(c @ '1'..='8') => if let Some(hex) = ui::palette_lab::copy_swatch_hex((c as usize) - ('1' as usize), &theme.current) {
                                    toast = Some((format!("copied {}", hex), Instant::now() + Duration::from_secs(2)));
                                },
                                _ => {}
                            }
                        } else {
                            if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) { return Ok(()); }
                            let mut cfg_dirty = false;
                            match key.code {
                                KeyCode::Char('q') | KeyCode::Char('Q') => return Ok(()),
                                KeyCode::Char(':') | KeyCode::Char('/') => { cmd_open = true; cmd_buf.clear(); }
                                KeyCode::Char('j') | KeyCode::Char('J') => {
                                    show_cat = !show_cat;
                                    toast = Some((if show_cat { "cat: on" } else { "cat: off" }.into(), Instant::now() + Duration::from_secs(2)));
                                    cfg_dirty = true;
                                }
                                KeyCode::Char('k') | KeyCode::Char('K') => {
                                    if engine.active == SceneKind::Orbit {
                                        if let Some(name) = engine.orbit.kill_selected(&procs_snap) { toast = Some((format!("sent SIGTERM -> {}", name), Instant::now() + Duration::from_secs(2))); }
                                    } else {
                                        cat_ctrl.set_calm_toast(!cat_ctrl.calm_toast);
                                        toast = Some((if cat_ctrl.calm_toast { "cat: toast loaf (no pat)" } else { "cat: playful" }.into(), Instant::now() + Duration::from_secs(2)));
                                        cfg_dirty = true;
                                    }
                                }
                                KeyCode::Char('D') => {
                                    studio_mode = !studio_mode;
                                    toast = Some((if studio_mode { "studio: on" } else { "studio: off" }.into(), Instant::now() + Duration::from_secs(2)));
                                    cfg_dirty = true;
                                }
                                KeyCode::Char('S') => { toast = Some((launch_silq().into(), Instant::now() + Duration::from_secs(2))); }
                                KeyCode::Char('a') | KeyCode::Char('A') => {
                                    let lbl = match engine.cycle_audio_mode() { 0 => "off", 1 => "normal", _ => "hyper" };
                                    toast = Some((format!("audio-react: {}", lbl), Instant::now() + Duration::from_secs(2)));
                                    cfg_dirty = true;
                                }
                                KeyCode::Char('1') => { auto_mode = false; engine.active = SceneKind::Rain; cfg_dirty = true; }
                                KeyCode::Char('2') => { auto_mode = false; engine.active = SceneKind::Fireflies; cfg_dirty = true; }
                                KeyCode::Char('3') => { auto_mode = false; engine.active = SceneKind::Waves; cfg_dirty = true; }
                                KeyCode::Char('4') => { auto_mode = false; engine.active = SceneKind::Garden; cfg_dirty = true; }
                                KeyCode::Char('5') => { auto_mode = false; engine.active = SceneKind::Constellation; cfg_dirty = true; }
                                KeyCode::Char('6') => { auto_mode = false; engine.active = SceneKind::Sand; cfg_dirty = true; }
                                KeyCode::Char('7') => { auto_mode = false; engine.active = SceneKind::Aurora; cfg_dirty = true; }
                                KeyCode::Char('8') => { auto_mode = false; engine.active = SceneKind::Pulse; cfg_dirty = true; }
                                KeyCode::Char('9') => { auto_mode = false; engine.active = SceneKind::Sonic; cfg_dirty = true; }
                                KeyCode::Char('0') => { auto_mode = false; engine.active = SceneKind::Jelly; cfg_dirty = true; }
                                KeyCode::Char('o') | KeyCode::Char('O') => { auto_mode = false; engine.active = SceneKind::Orbit; cfg_dirty = true; }
                                KeyCode::Char('w') | KeyCode::Char('W') => { auto_mode = false; engine.active = SceneKind::Warp; cfg_dirty = true; }
                                KeyCode::Char('i') | KeyCode::Char('I') => { auto_mode = false; engine.active = SceneKind::Prism; cfg_dirty = true; }
                                KeyCode::Char('s') => { auto_mode = false; engine.active = SceneKind::Slime; cfg_dirty = true; }
                                KeyCode::Char('d') => { auto_mode = false; engine.active = SceneKind::Flock; cfg_dirty = true; }
                                KeyCode::Char('u') | KeyCode::Char('U') => { auto_mode = false; engine.active = SceneKind::Chaos; cfg_dirty = true; }
                                KeyCode::Char('y') | KeyCode::Char('Y') => { auto_mode = false; engine.active = SceneKind::Stage; cfg_dirty = true; }
                                KeyCode::Char('g') | KeyCode::Char('G') => { auto_mode = false; engine.active = SceneKind::Cosmos; cfg_dirty = true; }
                                KeyCode::Char('z') | KeyCode::Char('Z') => { auto_mode = false; engine.active = SceneKind::Net; cfg_dirty = true; }
                                KeyCode::Char('f') => { auto_mode = false; engine.active = SceneKind::Garden; engine.garden.toggle_focus(); }
                                KeyCode::Char('F') => { auto_mode = false; engine.active = SceneKind::Koi; cfg_dirty = true; }
                                KeyCode::Char('L') => { auto_mode = false; engine.active = SceneKind::Lofi; cfg_dirty = true; }
                                KeyCode::Char('R') => { auto_mode = false; engine.active = SceneKind::Sakura; cfg_dirty = true; }
                                KeyCode::Char('E') => { auto_mode = false; engine.active = SceneKind::Ferro; cfg_dirty = true; }
                                KeyCode::Right | KeyCode::Tab => { auto_mode = false; engine.active = engine.active.next(); cfg_dirty = true; }
                                KeyCode::Left | KeyCode::BackTab => { auto_mode = false; engine.active = engine.active.prev(); cfg_dirty = true; }
                                KeyCode::Up => if engine.active == SceneKind::Orbit { engine.orbit.move_sel(-1, procs_snap.len()); },
                                KeyCode::Down => if engine.active == SceneKind::Orbit { engine.orbit.move_sel(1, procs_snap.len()); },
                                KeyCode::Char('v') | KeyCode::Char('V') => {
                                    if engine.active == SceneKind::Stage {
                                        let vn = engine.stage.cycle_vis();
                                        toast = Some((format!("vis: {}", vn), Instant::now() + Duration::from_secs(2)));
                                        cfg_dirty = true;
                                    } else if engine.active == SceneKind::Warp {
                                        toast = Some((format!("warp: {}", engine.warp.toggle_mode().name()), Instant::now() + Duration::from_secs(2)));
                                    }
                                }
                                KeyCode::Char('b') => {
                                    let nb = engine.cycle_blend();
                                    toast = Some((nb.map(|s| format!("blend: +{}", s.name())).unwrap_or_else(|| "blend: off".into()), Instant::now() + Duration::from_secs(2)));
                                    cfg_dirty = true;
                                }
                                KeyCode::Char('B') => { engine.blend = None; toast = Some(("blend: off".into(), Instant::now() + Duration::from_secs(2))); cfg_dirty = true; }
                                KeyCode::Char('l') => {
                                    show_lyrics = !show_lyrics;
                                    toast = Some((if show_lyrics { "synced lyrics: on" } else { "synced lyrics: off" }.into(), Instant::now() + Duration::from_secs(2)));
                                    cfg_dirty = true;
                                }
                                KeyCode::Char('e') => {
                                    if engine.active == SceneKind::Sand { toast = Some((format!("element: {}", engine.sand.cycle_element().name()), Instant::now() + Duration::from_secs(2))); }
                                    else if engine.active == SceneKind::Chaos { engine.chaos.randomize(); toast = Some(("chaos: new release".into(), Instant::now() + Duration::from_secs(2))); }
                                    else if engine.active == SceneKind::Lofi {
                                        engine.lofi.lamp_on = !engine.lofi.lamp_on;
                                        toast = Some((if engine.lofi.lamp_on { "lamp: on" } else { "lamp: off" }.into(), Instant::now() + Duration::from_secs(2)));
                                    }
                                }
                                KeyCode::Char('x') | KeyCode::Char('X') => {
                                    if engine.active == SceneKind::Sand { engine.sand.clear(); toast = Some(("canvas cleared".into(), Instant::now() + Duration::from_secs(2))); }
                                    else if engine.active == SceneKind::Cosmos { engine.cosmos.reseed(); toast = Some(("cosmos: reset".into(), Instant::now() + Duration::from_secs(2))); }
                                    else if engine.active == SceneKind::Koi { let (mx, my) = mouse_pos.unwrap_or((50.0, 50.0)); engine.koi.scatter(mx, my); toast = Some(("koi: splash!".into(), Instant::now() + Duration::from_secs(2))); }
                                }
                                KeyCode::Char('m') | KeyCode::Char('M') => { auto_mode = !auto_mode; cfg_dirty = true; }
                                KeyCode::Char('t') | KeyCode::Char('T') => { show_sys = !show_sys; cfg_dirty = true; }
                                KeyCode::Char('c') | KeyCode::Char('C') => { show_clock = !show_clock; cfg_dirty = true; }
                                KeyCode::Char(' ') => {
                                    if engine.active == SceneKind::Stage || studio_mode { playerctl_cmd(&["play-pause"]); }
                                    else if engine.active == SceneKind::Garden { engine.garden.toggle_focus(); }
                                    else { let (mx, my) = mouse_pos.unwrap_or((50.0, 50.0)); engine.on_click(mx, my); }
                                }
                                KeyCode::Char('<') | KeyCode::Char(',') => if engine.active == SceneKind::Stage || studio_mode { playerctl_cmd(&["previous"]); },
                                KeyCode::Char('>') | KeyCode::Char('.') => if engine.active == SceneKind::Stage || studio_mode { playerctl_cmd(&["next"]); },
                                KeyCode::Char('[') => if engine.active == SceneKind::Stage || studio_mode { playerctl_cmd(&["position", "5-"]); },
                                KeyCode::Char(']') => if engine.active == SceneKind::Stage || studio_mode { playerctl_cmd(&["position", "5+"]); },
                                KeyCode::Char('+') | KeyCode::Char('=') => {
                                    if engine.active == SceneKind::Garden { engine.garden.adjust_minutes(5); cfg.focus_mins = (engine.garden.focus_duration / 60.0).round() as u32; cfg_dirty = true; }
                                    else if engine.active == SceneKind::Stage { playerctl_cmd(&["position", "5+"]); }
                                }
                                KeyCode::Char('-') => {
                                    if engine.active == SceneKind::Garden { engine.garden.adjust_minutes(-5); cfg.focus_mins = (engine.garden.focus_duration / 60.0).round() as u32; cfg_dirty = true; }
                                    else if engine.active == SceneKind::Stage { playerctl_cmd(&["position", "5-"]); }
                                }
                                KeyCode::Char('r') => {
                                    if engine.active == SceneKind::Garden { engine.garden.reset_focus(); }
                                    else if engine.active == SceneKind::Slime { engine.slime.reseed(); toast = Some(("slime: reseeded".into(), Instant::now() + Duration::from_secs(2))); }
                                    else if engine.active == SceneKind::Chaos { engine.chaos.randomize(); }
                                    else if engine.active == SceneKind::Cosmos { engine.cosmos.reseed(); toast = Some(("cosmos: reset".into(), Instant::now() + Duration::from_secs(2))); }
                                    else if engine.active == SceneKind::Koi { let (mx, my) = mouse_pos.unwrap_or((50.0, 50.0)); engine.koi.scatter(mx, my); toast = Some(("koi: splash!".into(), Instant::now() + Duration::from_secs(2))); }
                                    else if engine.active == SceneKind::Sakura { engine.sakura.kick(30.0, 70.0); }
                                }
                                KeyCode::Char('n') | KeyCode::Char('N') => notes.open = true,
                                KeyCode::Char('p') | KeyCode::Char('P') => show_palette = !show_palette,
                                KeyCode::Char('h') | KeyCode::Char('H') => show_hud = !show_hud,
                                KeyCode::Char('?') => show_help = !show_help,
                                _ => {}
                            }
                            if cfg_dirty {
                                cfg.scene = engine.active; cfg.blend = engine.blend; cfg.auto_weather = auto_mode;
                                cfg.show_clock = show_clock; cfg.show_lyrics = show_lyrics; cfg.show_sys = show_sys;
                                cfg.studio_mode = studio_mode; cfg.show_cat = show_cat; cfg.cat_calm = cat_ctrl.calm_toast;
                                cfg.stage_vis = engine.stage.vis_style; cfg.audio_mode = engine.audio_mode; cfg.save();
                            }
                        }
                    }
                    Event::Mouse(m) => {
                        if screensaver && ss_start.elapsed() > Duration::from_millis(400) {
                            match m.kind {
                                MouseEventKind::Down(_) => return Ok(()),
                                MouseEventKind::Moved => {
                                    if let Some((ax, ay)) = ss_anchor { if m.column.abs_diff(ax) > 3 || m.row.abs_diff(ay) > 2 { return Ok(()); } }
                                    else { ss_anchor = Some((m.column, m.row)); }
                                }
                                _ => {}
                            }
                        }
                        let eff_w = if studio_mode && cur_w >= 58.0 { cur_w * 0.56 } else { cur_w };
                        let cx = (((m.column as f64) / eff_w) * 100.0).clamp(0.0, 100.0);
                        let cy = (1.0 - ((m.row as f64) / cur_h)) * 100.0;
                        match m.kind {
                            MouseEventKind::Moved => {
                                mouse_pos = Some((cx, cy)); mouse_down = false;
                                if cat_drawn {
                                    let ct = if engine.active == SceneKind::Lofi { engine.time } else { engine.stage.time };
                                    cat_ctrl.on_mouse_move(m.column, m.row, last_cat_rect, ct);
                                }
                            }
                            MouseEventKind::Drag(MouseButton::Left) => {
                                mouse_pos = Some((cx, cy)); mouse_down = true;
                                if cat_drawn { cat_ctrl.on_mouse_drag(m.column, m.row, last_cat_rect); }
                                if engine.active == SceneKind::Cosmos && no_popups { engine.cosmos.update_drag(cx, cy); }
                            }
                            MouseEventKind::Down(MouseButton::Left) => {
                                mouse_pos = Some((cx, cy)); mouse_down = true;
                                if no_popups {
                                    if cat_drawn {
                                        let ct = if engine.active == SceneKind::Lofi { engine.time } else { engine.stage.time };
                                        if let Some(msg) = cat_ctrl.on_mouse_click(m.column, m.row, last_cat_rect, false, ct) {
                                            toast = Some((msg.into(), Instant::now() + Duration::from_secs(2)));
                                        }
                                    }
                                    if engine.active == SceneKind::Cosmos { engine.cosmos.start_drag(cx, cy); }
                                    else { engine.on_click(cx, cy); }
                                }
                            }
                            MouseEventKind::Up(MouseButton::Left) => {
                                mouse_down = false;
                                if engine.active == SceneKind::Cosmos && no_popups { engine.cosmos.release_drag(cx, cy); }
                            }
                            MouseEventKind::Down(MouseButton::Right) => {
                                if no_popups {
                                    if cat_drawn {
                                        let ct = if engine.active == SceneKind::Lofi { engine.time } else { engine.stage.time };
                                        if let Some(msg) = cat_ctrl.on_mouse_click(m.column, m.row, last_cat_rect, true, ct) {
                                            toast = Some((msg.into(), Instant::now() + Duration::from_secs(2)));
                                        }
                                    }
                                    if engine.active == SceneKind::Sand { toast = Some((format!("element: {}", engine.sand.cycle_element().name()), Instant::now() + Duration::from_secs(2))); }
                                    else if engine.active == SceneKind::Warp { toast = Some((format!("warp: {}", engine.warp.toggle_mode().name()), Instant::now() + Duration::from_secs(2))); }
                                    else if engine.active == SceneKind::Chaos { engine.chaos.randomize(); }
                                    else if engine.active == SceneKind::Slime { engine.slime.reseed(); }
                                    else if engine.active == SceneKind::Cosmos { engine.cosmos.reseed(); }
                                    else if engine.active == SceneKind::Koi { engine.koi.scatter(cx, cy); }
                                    else if engine.active == SceneKind::Sakura { engine.sakura.kick(cx, cy); }
                                    else if engine.active == SceneKind::Lofi { engine.lofi.lamp_on = !engine.lofi.lamp_on; }
                                    else if engine.active == SceneKind::Orbit {
                                        if let Some(name) = engine.orbit.kill_selected(&procs_snap) { toast = Some((format!("sent SIGTERM -> {}", name), Instant::now() + Duration::from_secs(2))); }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
                if !event::poll(Duration::from_millis(0))? { break; }
            }
        }
    }
}
