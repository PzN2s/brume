use crate::scenes::SceneKind;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct BrumeConfig {
    pub scene: SceneKind,
    pub blend: Option<SceneKind>,
    pub auto_weather: bool,
    pub show_clock: bool,
    pub show_lyrics: bool,
    pub show_sys: bool,
    pub studio_mode: bool,
    pub show_cat: bool,
    pub cat_calm: bool,
    pub stage_vis: u8,
    pub focus_mins: u32,
    pub audio_mode: u8,
    pub city: String,
}

impl Default for BrumeConfig {
    fn default() -> Self {
        Self {
            scene: SceneKind::Fireflies,
            blend: None,
            auto_weather: true,
            show_clock: false,
            show_lyrics: false,
            show_sys: false,
            studio_mode: false,
            show_cat: true,
            cat_calm: false,
            stage_vis: 0,
            focus_mins: 25,
            audio_mode: 1,
            city: String::new(),
        }
    }
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join(".config/brume");
    let _ = fs::create_dir_all(&dir);
    dir.join("config.toml")
}

impl BrumeConfig {
    pub fn load() -> Self {
        let mut cfg = Self::default();
        let Ok(txt) = fs::read_to_string(config_path()) else { cfg.save(); return cfg; };
        for line in txt.lines() {
            let ln = line.trim();
            if ln.is_empty() || ln.starts_with('#') { continue; }
            let Some((k, v)) = ln.split_once('=') else { continue; };
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            match key {
                "scene" => if let Some(s) = SceneKind::from_arg(val) { cfg.scene = s; },
                "blend" => cfg.blend = if val.eq_ignore_ascii_case("none") || val.is_empty() { None } else { SceneKind::from_arg(val) },
                "auto_weather" => cfg.auto_weather = val == "true" || val == "1",
                "show_clock" => cfg.show_clock = val == "true" || val == "1",
                "show_lyrics" => cfg.show_lyrics = val == "true" || val == "1",
                "show_sys" => cfg.show_sys = val == "true" || val == "1",
                "studio_mode" => cfg.studio_mode = val == "true" || val == "1",
                "show_cat" => cfg.show_cat = val == "true" || val == "1",
                "cat_calm" => cfg.cat_calm = val == "true" || val == "1",
                "stage_vis" => if let Ok(m) = val.parse::<u8>() { cfg.stage_vis = m.min(2); },
                "focus_mins" => if let Ok(m) = val.parse::<u32>() { cfg.focus_mins = m.clamp(5, 180); },
                "audio_mode" => if let Ok(m) = val.parse::<u8>() { cfg.audio_mode = m.min(2); },
                "city" => cfg.city = val.to_string(),
                _ => {}
            }
        }
        cfg
    }

    pub fn save(&self) {
        let blend_name = self.blend.map(|b| b.name()).unwrap_or("none");
        let out = format!(
            "# brume configuration\nscene = \"{}\"\nblend = \"{}\"\nauto_weather = {}\nshow_clock = {}\nshow_lyrics = {}\nshow_sys = {}\nstudio_mode = {}\nshow_cat = {}\ncat_calm = {}\nstage_vis = {}\nfocus_mins = {}\naudio_mode = {}\ncity = \"{}\"\n",
            self.scene.name(), blend_name, self.auto_weather, self.show_clock,
            self.show_lyrics, self.show_sys, self.studio_mode, self.show_cat,
            self.cat_calm, self.stage_vis, self.focus_mins, self.audio_mode,
            self.city.replace('"', "")
        );
        let _ = fs::write(config_path(), out);
    }
}
