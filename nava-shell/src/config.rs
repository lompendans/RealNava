use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_WALLPAPER: &str = "/usr/share/backgrounds/nava/default.png";

/// Pastel swatches (name, swatch, strong accent used for selection/sliders).
pub const ACCENTS: &[(&str, &str, &str)] = &[
    ("ice", "#a9c8f2", "#6f86ee"),
    ("rose", "#f3c1cd", "#e47a9a"),
    ("peach", "#f6d4b0", "#e8995e"),
    ("lilac", "#cfc4f1", "#9a7fe6"),
    ("sage", "#cbd8c5", "#64a67f"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub accent: String,
    pub wallpaper: String,
    pub dark: bool,
    pub night_light: bool,
    /// Show the lock-screen greeting when the session starts.
    pub greeter: bool,
    /// Pinned dock apps: (icon key, desktop id).
    pub dock: Vec<(String, String)>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            accent: "ice".into(),
            wallpaper: DEFAULT_WALLPAPER.into(),
            dark: false,
            night_light: false,
            greeter: true,
            dock: [
                ("files", "org.gnome.Nautilus.desktop"),
                ("browser", "firefox-esr.desktop"),
                ("mail", "thunderbird.desktop"),
                ("calendar", "org.gnome.Calendar.desktop"),
                ("photos", "org.gnome.Loupe.desktop"),
                ("terminal", "os.nava.Terminal.desktop"),
                ("settings", "os.nava.Settings.desktop"),
            ]
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect(),
        }
    }
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("nava/shell.toml")
}

pub fn load() -> Config {
    let user = std::fs::read_to_string(path()).ok();
    let system = std::fs::read_to_string("/etc/nava/shell.toml").ok();
    user.or(system)
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(c: &Config) {
    let p = path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(s) = toml::to_string_pretty(c) {
        let _ = std::fs::write(p, s);
    }
}

pub fn accent_color(name: &str) -> &'static str {
    ACCENTS.iter().find(|a| a.0 == name).map(|a| a.2).unwrap_or(ACCENTS[0].2)
}
