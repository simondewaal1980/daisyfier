//! Eenvoudige configuratieopslag in `~/.config/daisyfier/config.toml`.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub output_dir: String,
    pub preset: String,
    pub custom_channels: u8,
    pub custom_sample_rate: u32,
    pub custom_bitrate: u32,
    pub create_zip: bool,
    pub theme: String,
}

pub const DEFAULT_THEME: &str = "systeem";

/// Geeft een geldige themawaarde terug ("systeem", "licht" of "donker").
pub fn normalize_theme(value: &str) -> String {
    match value.trim() {
        "licht" | "donker" | "systeem" => value.trim().to_string(),
        _ => DEFAULT_THEME.to_string(),
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            output_dir: default_output_dir(),
            preset: "spraak".to_string(),
            custom_channels: 1,
            custom_sample_rate: 44_100,
            custom_bitrate: 64,
            create_zip: false,
            theme: DEFAULT_THEME.to_string(),
        }
    }
}

pub fn default_output_dir() -> String {
    match std::env::var_os("HOME") {
        Some(home) if !home.is_empty() => PathBuf::from(home).join("Boeken").to_string_lossy().to_string(),
        _ => ".".to_string(),
    }
}

pub fn config_path() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("daisyfier").join("config.toml"));
        }
    }
    std::env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".config")
            .join("daisyfier")
            .join("config.toml")
    })
}

fn parse_toml_string(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        Some(out)
    } else if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
        Some(trimmed[1..trimmed.len() - 1].to_string())
    } else {
        None
    }
}

fn escape_toml_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Parseert de inhoud van het configuratiebestand.
pub fn parse_config(text: &str) -> AppConfig {
    let mut cfg = AppConfig::default();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "output_dir" => {
                if let Some(s) = parse_toml_string(value) {
                    if !s.trim().is_empty() {
                        cfg.output_dir = s;
                    }
                }
            }
            "preset" => {
                if let Some(s) = parse_toml_string(value) {
                    if matches!(s.as_str(), "spraak" | "muziek" | "aangepast") {
                        cfg.preset = s;
                    }
                }
            }
            "custom_channels" => {
                if let Ok(v) = value.parse::<u8>() {
                    if (1..=2).contains(&v) {
                        cfg.custom_channels = v;
                    }
                }
            }
            "custom_sample_rate" => {
                if let Ok(v) = value.parse::<u32>() {
                    if matches!(v, 22_050 | 44_100) {
                        cfg.custom_sample_rate = v;
                    }
                }
            }
            "custom_bitrate" => {
                if let Ok(v) = value.parse::<u32>() {
                    if (16..=320).contains(&v) {
                        cfg.custom_bitrate = v;
                    }
                }
            }
            "create_zip" => {
                if let Ok(v) = value.parse::<bool>() {
                    cfg.create_zip = v;
                }
            }
            "theme" => {
                if let Some(s) = parse_toml_string(value) {
                    if matches!(s.as_str(), "systeem" | "licht" | "donker") {
                        cfg.theme = s;
                    }
                }
            }
            _ => {}
        }
    }
    cfg
}

/// Serialiseert de configuratie naar TOML.
pub fn serialize_config(cfg: &AppConfig) -> String {
    format!(
        "# Daisyfier-configuratie\noutput_dir = \"{}\"\npreset = \"{}\"\ncustom_channels = {}\ncustom_sample_rate = {}\ncustom_bitrate = {}\ncreate_zip = {}\ntheme = \"{}\"\n",
        escape_toml_string(&cfg.output_dir),
        escape_toml_string(&cfg.preset),
        cfg.custom_channels,
        cfg.custom_sample_rate,
        cfg.custom_bitrate,
        cfg.create_zip,
        escape_toml_string(&normalize_theme(&cfg.theme))
    )
}

pub fn load_config() -> AppConfig {
    let Some(path) = config_path() else {
        return AppConfig::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => parse_config(&text),
        Err(_) => AppConfig::default(),
    }
}

pub fn save_config(cfg: &AppConfig) -> std::io::Result<()> {
    let Some(path) = config_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("toml.tmp");
    std::fs::write(&temp, serialize_config(cfg))?;
    std::fs::rename(&temp, &path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_invalid_values() {
        let cfg = AppConfig {
            output_dir: "/home/test/Mijn \"Boeken\"\\map".to_string(),
            preset: "aangepast".to_string(),
            custom_channels: 2,
            custom_sample_rate: 22_050,
            custom_bitrate: 96,
            create_zip: true,
            theme: "donker".to_string(),
        };
        let parsed = parse_config(&serialize_config(&cfg));
        assert_eq!(parsed, cfg);

        let parsed = parse_config(
            "output_dir = \"/tmp/uit\"\npreset = \"onbekend\"\ncustom_channels = 7\ncustom_sample_rate = 12345\ncustom_bitrate = 999\ncreate_zip = ja\ntheme = \"paars\"\n",
        );
        assert_eq!(parsed.output_dir, "/tmp/uit");
        assert_eq!(parsed.preset, "spraak");
        assert_eq!(parsed.custom_channels, 1);
        assert_eq!(parsed.custom_sample_rate, 44_100);
        assert_eq!(parsed.custom_bitrate, 64);
        assert!(!parsed.create_zip);
        assert_eq!(parsed.theme, "systeem");

        assert_eq!(parse_config("theme = \"licht\"\n").theme, "licht");
        assert_eq!(parse_config("theme = \"donker\"\n").theme, "donker");
        assert_eq!(parse_config("").theme, "systeem");
        assert_eq!(normalize_theme("onbekend"), "systeem");
    }
}
