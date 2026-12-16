#![allow(dead_code)]
pub mod aurora;
pub mod chaos;
pub mod constellation;
pub mod cosmos;
pub mod ferro;
pub mod fireflies;
pub mod flock;
pub mod garden;
pub mod jelly;
pub mod koi;
pub mod lofi;
pub mod net;
pub mod orbit;
pub mod prism;
pub mod pulse;
pub mod rain;
pub mod sakura;
pub mod sand;
pub mod slime;
pub mod sonic;
pub mod stage;
pub mod warp;
pub mod waves;

use crate::integrations::audio::AudioSnapshot;
use crate::integrations::netinfo::NetSnap;
use crate::integrations::procs::AppPlanet;
use crate::integrations::sysinfo::SysMetrics;
use crate::theme::Palette;
use ratatui::layout::Rect;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Canvas, Context, Points};
use ratatui::Frame;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneKind {
    Rain, Fireflies, Waves, Garden, Constellation, Sand, Aurora, Pulse,
    Sonic, Jelly, Orbit, Warp, Prism, Slime, Flock, Chaos, Stage, Cosmos,
    Net, Koi, Lofi, Sakura, Ferro,
}

impl SceneKind {
    pub const ALL: [SceneKind; 23] = [
        SceneKind::Rain, SceneKind::Fireflies, SceneKind::Waves, SceneKind::Garden,
        SceneKind::Constellation, SceneKind::Sand, SceneKind::Aurora, SceneKind::Pulse,
        SceneKind::Sonic, SceneKind::Jelly, SceneKind::Orbit, SceneKind::Warp,
        SceneKind::Prism, SceneKind::Slime, SceneKind::Flock, SceneKind::Chaos,
        SceneKind::Stage, SceneKind::Cosmos, SceneKind::Net, SceneKind::Koi,
        SceneKind::Lofi, SceneKind::Sakura, SceneKind::Ferro,
    ];

    pub const BLENDS: [Option<SceneKind>; 12] = [
        None, Some(SceneKind::Rain), Some(SceneKind::Fireflies), Some(SceneKind::Constellation),
        Some(SceneKind::Waves), Some(SceneKind::Aurora), Some(SceneKind::Prism),
        Some(SceneKind::Slime), Some(SceneKind::Flock), Some(SceneKind::Koi),
        Some(SceneKind::Sakura), Some(SceneKind::Ferro),
    ];

    pub fn key_label(self) -> &'static str {
        match self {
            SceneKind::Rain => "1", SceneKind::Fireflies => "2", SceneKind::Waves => "3",
            SceneKind::Garden => "4", SceneKind::Constellation => "5", SceneKind::Sand => "6",
            SceneKind::Aurora => "7", SceneKind::Pulse => "8", SceneKind::Sonic => "9",
            SceneKind::Jelly => "0", SceneKind::Orbit => "o", SceneKind::Warp => "w",
            SceneKind::Prism => "i", SceneKind::Slime => "s", SceneKind::Flock => "d",
            SceneKind::Chaos => "u", SceneKind::Stage => "y", SceneKind::Cosmos => "g",
            SceneKind::Net => "z", SceneKind::Koi => "F", SceneKind::Lofi => "L",
            SceneKind::Sakura => "R", SceneKind::Ferro => "E",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SceneKind::Rain => "rain", SceneKind::Fireflies => "flies", SceneKind::Waves => "waves",
            SceneKind::Garden => "garden", SceneKind::Constellation => "stars", SceneKind::Sand => "sand",
            SceneKind::Aurora => "aurora", SceneKind::Pulse => "pulse", SceneKind::Sonic => "sonic",
            SceneKind::Jelly => "jelly", SceneKind::Orbit => "orbit", SceneKind::Warp => "warp",
            SceneKind::Prism => "prism", SceneKind::Slime => "slime", SceneKind::Flock => "flock",
            SceneKind::Chaos => "chaos", SceneKind::Stage => "stage", SceneKind::Cosmos => "cosmos",
            SceneKind::Net => "net", SceneKind::Koi => "koi", SceneKind::Lofi => "lofi",
            SceneKind::Sakura => "sakura", SceneKind::Ferro => "ferro",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn from_arg(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "rain" => Some(Self::Rain), "fireflies" | "flies" => Some(Self::Fireflies),
            "waves" => Some(Self::Waves), "garden" | "focus" => Some(Self::Garden),
            "stars" | "constellation" => Some(Self::Constellation), "sand" | "powder" => Some(Self::Sand),
            "aurora" => Some(Self::Aurora), "pulse" | "sys" | "system" => Some(Self::Pulse),
            "sonic" | "music" | "audio" | "spectrum" => Some(Self::Sonic), "jelly" | "jellyfish" => Some(Self::Jelly),
            "orbit" | "procs" | "solar" => Some(Self::Orbit), "warp" | "3d" | "lorenz" | "tunnel" => Some(Self::Warp),
            "prism" | "refract" | "light" => Some(Self::Prism), "slime" | "physarum" | "mold" | "neural" => Some(Self::Slime),
            "flock" | "boids" | "birds" => Some(Self::Flock), "chaos" | "pendulum" | "double" => Some(Self::Chaos),
            "stage" | "lyrics" | "song" | "jukebox" => Some(Self::Stage),
            "cosmos" | "gravity" | "blackhole" | "space" => Some(Self::Cosmos),
            "net" | "radar" | "network" => Some(Self::Net),
            "koi" | "pond" | "fish" | "lotus" => Some(Self::Koi),
            "lofi" | "window" | "room" | "coffee" => Some(Self::Lofi),
            "sakura" | "lantern" | "blossom" => Some(Self::Sakura),
            "ferro" | "magnet" | "fluid" => Some(Self::Ferro),
            _ => None,
        }
    }
}

pub struct SceneEngine {
    pub active: SceneKind,
    pub blend: Option<SceneKind>,
    pub audio_mode: u8,
    pub shockwave: Option<f64>,
    pub time: f64,
    pub rain: rain::RainScene,
    pub fireflies: fireflies::FirefliesScene,
    pub waves: waves::WavesScene,
    pub garden: garden::GardenScene,
    pub constellation: constellation::ConstellationScene,
    pub sand: sand::SandScene,
    pub aurora: aurora::AuroraScene,
    pub pulse: pulse::PulseScene,
    pub sonic: sonic::SonicScene,
    pub jelly: jelly::JellyScene,
    pub orbit: orbit::OrbitScene,
    pub warp: warp::WarpScene,
    pub prism: prism::PrismScene,
    pub slime: slime::SlimeScene,
    pub flock: flock::FlockScene,
    pub chaos: chaos::ChaosScene,
    pub stage: stage::StageScene,
    pub cosmos: cosmos::CosmosScene,
    pub net: net::NetScene,
    pub koi: koi::KoiScene,
    pub lofi: lofi::LofiScene,
    pub sakura: sakura::SakuraScene,
    pub ferro: ferro::FerroScene,
}

impl SceneEngine {
    pub fn new() -> Self {
        Self {
            active: SceneKind::Fireflies, blend: None, audio_mode: 1, shockwave: None, time: 0.0,
            rain: rain::RainScene::new(), fireflies: fireflies::FirefliesScene::new(),
            waves: waves::WavesScene::new(), garden: garden::GardenScene::new(),
            constellation: constellation::ConstellationScene::new(), sand: sand::SandScene::new(),
            aurora: aurora::AuroraScene::new(), pulse: pulse::PulseScene::new(),
            sonic: sonic::SonicScene::new(), jelly: jelly::JellyScene::new(),
            orbit: orbit::OrbitScene::new(), warp: warp::WarpScene::new(),
            prism: prism::PrismScene::new(), slime: slime::SlimeScene::new(),
            flock: flock::FlockScene::new(), chaos: chaos::ChaosScene::new(),
            stage: stage::StageScene::new(), cosmos: cosmos::CosmosScene::new(),
            net: net::NetScene::new(), koi: koi::KoiScene::new(),
            lofi: lofi::LofiScene::new(), sakura: sakura::SakuraScene::new(),
            ferro: ferro::FerroScene::new(),
        }
    }

    pub fn trigger_shockwave(&mut self) { self.shockwave = Some(0.0); }
    pub fn cycle_audio_mode(&mut self) -> u8 { self.audio_mode = (self.audio_mode + 1) % 3; self.audio_mode }
    pub fn cycle_blend(&mut self) -> Option<SceneKind> {
        let cur_i = SceneKind::BLENDS.iter().position(|&b| b == self.blend).unwrap_or(0);
        self.blend = SceneKind::BLENDS[(cur_i + 1) % SceneKind::BLENDS.len()];
        self.blend
    }

    fn effective_audio(&self, kind: SceneKind, raw: &AudioSnapshot) -> AudioSnapshot {
        if kind == SceneKind::Sonic || kind == SceneKind::Stage { return raw.clone(); }
        match self.audio_mode {
            0 => AudioSnapshot::default(),
            1 => raw.clone(),
            _ => {
                let mut b = raw.clone();
                b.level = (raw.level * 2.2).clamp(0.0, 1.0);
                b.bass = (raw.bass * 2.3).clamp(0.0, 1.0);
                b.mids = (raw.mids * 2.1).clamp(0.0, 1.0);
                b.highs = (raw.highs * 2.1).clamp(0.0, 1.0);
                for x in &mut b.bands { *x = (*x * 2.2).clamp(0.0, 1.0); }
                b
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn update_one(&mut self, kind: SceneKind, dt: f64, raw_audio: &AudioSnapshot, mouse: Option<(f64, f64)>, mouse_drag: Option<(f64, f64)>, show_clock: bool, playing: bool, procs: &[AppPlanet], sys: &SysMetrics) {
        let audio = self.effective_audio(kind, raw_audio);
        match kind {
            SceneKind::Rain => self.rain.update(dt, audio.level, mouse, show_clock),
            SceneKind::Fireflies => self.fireflies.update(dt, audio.level, mouse),
            SceneKind::Waves => self.waves.update(dt, audio.level, mouse),
            SceneKind::Garden => self.garden.update(dt, audio.level, mouse),
            SceneKind::Constellation => self.constellation.update(dt, audio.level, mouse),
            SceneKind::Sand => self.sand.update(dt, audio.level, mouse_drag, show_clock),
            SceneKind::Aurora => self.aurora.update(dt, audio.level, mouse),
            SceneKind::Pulse => self.pulse.update(dt),
            SceneKind::Sonic => self.sonic.update(dt, &audio, mouse),
            SceneKind::Jelly => self.jelly.update(dt, &audio, mouse),
            SceneKind::Orbit => self.orbit.update(dt, procs, mouse),
            SceneKind::Warp => self.warp.update(dt, &audio, mouse),
            SceneKind::Prism => self.prism.update(dt, &audio, mouse),
            SceneKind::Slime => self.slime.update(dt, audio.level, mouse, show_clock),
            SceneKind::Flock => self.flock.update(dt, audio.level, mouse, show_clock),
            SceneKind::Chaos => self.chaos.update(dt, &audio),
            SceneKind::Stage => self.stage.update(dt, &audio, playing),
            SceneKind::Cosmos => self.cosmos.update(dt, &audio),
            SceneKind::Net => self.net.update(dt, sys),
            SceneKind::Koi => self.koi.update(dt, &audio, mouse, show_clock),
            SceneKind::Lofi => self.lofi.update(dt, &audio),
            SceneKind::Sakura => self.sakura.update(dt, &audio, mouse),
            SceneKind::Ferro => self.ferro.update(dt, &audio, mouse),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, dt: f64, audio: &AudioSnapshot, mouse: Option<(f64, f64)>, mouse_drag: Option<(f64, f64)>, show_clock: bool, playing: bool, procs: &[AppPlanet], sys: &SysMetrics) {
        self.time += dt;
        let mut clear_sw = false;
        if let Some(ref mut age) = self.shockwave {
            *age += dt;
            if *age > 1.25 { clear_sw = true; }
        }
        if clear_sw { self.shockwave = None; }
        self.update_one(self.active, dt, audio, mouse, mouse_drag, show_clock, playing, procs, sys);
        if let Some(b) = self.blend {
            if b != self.active { self.update_one(b, dt, audio, mouse, None, show_clock, playing, procs, sys); }
        }
    }

    pub fn on_click(&mut self, x: f64, y: f64) {
        match self.active {
            SceneKind::Rain => self.rain.on_click(x, y),
            SceneKind::Fireflies => self.fireflies.on_click(x, y),
            SceneKind::Waves => self.waves.on_click(x, y),
            SceneKind::Garden => self.garden.on_click(x, y),
            SceneKind::Constellation => self.constellation.on_click(x, y),
            SceneKind::Sand => self.sand.on_click(x, y),
            SceneKind::Aurora => self.aurora.on_click(x, y),
            SceneKind::Pulse => self.pulse.on_click(x, y),
            SceneKind::Sonic => self.sonic.on_click(x, y),
            SceneKind::Jelly => self.jelly.on_click(x, y),
            SceneKind::Warp => self.warp.on_click(x, y),
            SceneKind::Prism => self.prism.on_click(x, y),
            SceneKind::Slime => self.slime.on_click(x, y),
            SceneKind::Flock => self.flock.on_click(x, y),
            SceneKind::Chaos => self.chaos.on_click(x, y),
            SceneKind::Koi => self.koi.on_click(x, y),
            SceneKind::Lofi => self.lofi.on_click(x, y),
            SceneKind::Sakura => self.sakura.kick(x, y),
            SceneKind::Ferro => self.ferro.on_click(x, y),
            SceneKind::Orbit | SceneKind::Stage | SceneKind::Cosmos | SceneKind::Net => {}
        }
    }

    fn draw_kind(&self, kind: SceneKind, ctx: &mut Context<'_>, pal: &Palette, raw_audio: &AudioSnapshot, sys: &SysMetrics, procs: &[AppPlanet], net: &NetSnap) {
        let audio = self.effective_audio(kind, raw_audio);
        match kind {
            SceneKind::Rain => self.rain.draw_on(ctx, pal),
            SceneKind::Fireflies => self.fireflies.draw_on(ctx, pal, audio.level),
            SceneKind::Waves => self.waves.draw_on(ctx, pal, audio.level),
            SceneKind::Garden => self.garden.draw_on(ctx, pal, audio.level),
            SceneKind::Constellation => self.constellation.draw_on(ctx, pal, audio.level),
            SceneKind::Sand => self.sand.draw_on(ctx, pal),
            SceneKind::Aurora => self.aurora.draw_on(ctx, pal, audio.level),
            SceneKind::Pulse => self.pulse.draw_on(ctx, pal, sys, audio.level),
            SceneKind::Sonic => self.sonic.draw_on(ctx, pal, &audio),
            SceneKind::Jelly => self.jelly.draw_on(ctx, pal, &audio),
            SceneKind::Orbit => self.orbit.draw_on(ctx, pal, procs, &audio),
            SceneKind::Warp => self.warp.draw_on(ctx, pal, &audio),
            SceneKind::Prism => self.prism.draw_on(ctx, pal, &audio),
            SceneKind::Slime => self.slime.draw_on(ctx, pal),
            SceneKind::Flock => self.flock.draw_on(ctx, pal),
            SceneKind::Chaos => self.chaos.draw_on(ctx, pal),
            SceneKind::Stage => self.stage.draw_on(ctx, pal, &audio),
            SceneKind::Cosmos => self.cosmos.draw_on(ctx, pal, &audio),
            SceneKind::Net => self.net.draw_on(ctx, pal, net, sys, &audio),
            SceneKind::Koi => self.koi.draw_on(ctx, pal, &audio),
            SceneKind::Lofi => self.lofi.draw_on(ctx, pal, &audio),
            SceneKind::Sakura => self.sakura.draw_on(ctx, pal, &audio),
            SceneKind::Ferro => self.ferro.draw_on(ctx, pal, &audio),
        }
    }

    fn draw_shockwave(&self, ctx: &mut Context<'_>, pal: &Palette) {
        let Some(age) = self.shockwave else { return; };
        for (rad, col) in [(age * 62.0, pal.accent1.to_color()), ((age - 0.09).max(0.0) * 62.0, pal.accent2.to_color()), ((age - 0.18).max(0.0) * 62.0, pal.accent3.to_color())] {
            if rad <= 0.5 { continue; }
            let mut pts = Vec::with_capacity(64);
            for k in 0..64 {
                let a = (k as f64 / 64.0) * std::f64::consts::TAU;
                let px = 50.0 + a.cos() * rad;
                let py = 50.0 + a.sin() * (rad * 0.85);
                if (0.5..=99.5).contains(&px) && (1.0..=99.0).contains(&py) { pts.push((px, py)); }
            }
            ctx.draw(&Points { coords: &pts, color: col });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(&self, frame: &mut Frame, area: Rect, pal: &Palette, audio: &AudioSnapshot, sys: &SysMetrics, procs: &[AppPlanet], net: &NetSnap, clock: Option<&str>) {
        if self.blend.is_none() && self.active == SceneKind::Pulse {
            let eff = self.effective_audio(SceneKind::Pulse, audio);
            self.pulse.render(frame, area, pal, sys, eff.level, clock);
            return;
        }
        let canvas = Canvas::default()
            .background_color(pal.bg_deep.to_color())
            .marker(Marker::Braille)
            .x_bounds([0.0, 100.0])
            .y_bounds([0.0, 100.0])
            .paint(|ctx| {
                self.draw_kind(self.active, ctx, pal, audio, sys, procs, net);
                if let Some(b) = self.blend {
                    if b != self.active { self.draw_kind(b, ctx, pal, audio, sys, procs, net); }
                }
                if let Some(hhmm) = clock { crate::ui::clock::draw_canvas_clock(ctx, pal, hhmm, self.time); }
                self.draw_shockwave(ctx, pal);
            });
        frame.render_widget(canvas, area);
    }
}
