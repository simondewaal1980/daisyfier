//! Analyse van audiobestanden en beschikbaarheid van tools via ffprobe/ffmpeg.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::error::{not_found, CoreError, Result};
use crate::model::{ToolStatus, Tools};

/// Ingebed hoofdstuk uit een mediabestand.
#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    pub start: f64,
    pub end: f64,
    pub title: String,
}

/// Resultaat van ffprobe voor één bestand.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaInfo {
    pub path: std::path::PathBuf,
    pub duration: f64,
    pub format_name: String,
    pub audio_streams: usize,
    pub has_video: bool,
    /// Tags met kleine letters als sleutel.
    pub tags: BTreeMap<String, String>,
    pub chapters: Vec<Chapter>,
}

impl MediaInfo {
    pub fn tag(&self, key: &str) -> Option<&str> {
        self.tags.get(&key.to_lowercase()).map(|s| s.as_str())
    }
}

fn is_drm_extension(path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    matches!(ext.as_str(), "aax" | "aa" | "m4p" | "pya")
}

fn looks_like_drm(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "drm",
        "encrypted",
        "encryption",
        "widevine",
        "fairplay",
        "playready",
        "cenc",
        "protected content",
        "digital rights",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn parse_duration_str(value: Option<&Value>) -> Option<f64> {
    let v = value?;
    let parsed = match v {
        Value::String(s) => s.trim().parse::<f64>().ok(),
        Value::Number(n) => n.as_f64(),
        _ => None,
    }?;
    if parsed.is_finite() && parsed > 0.0 {
        Some(parsed)
    } else {
        None
    }
}

fn parse_tags(object: Option<&Value>, out: &mut BTreeMap<String, String>, overwrite: bool) {
    let Some(obj) = object.and_then(|v| v.as_object()) else {
        return;
    };
    for (key, value) in obj {
        let text = match value {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => continue,
        };
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let mut key = key.trim().to_lowercase();
        if let Some(stripped) = key.strip_prefix("tag:") {
            key = stripped.to_string();
        }
        if overwrite || !out.contains_key(&key) {
            out.insert(key, text.to_string());
        }
    }
}

fn command_failure(program: &str, err: std::io::Error) -> CoreError {
    if err.kind() == std::io::ErrorKind::NotFound {
        CoreError::ToolMissing {
            tool: program.to_string(),
        }
    } else {
        CoreError::io(format!("starten van {program}"), err)
    }
}

/// Analyseert één mediabestand met ffprobe.
pub fn probe_file(path: &Path, tools: &Tools) -> Result<MediaInfo> {
    if !path.exists() {
        return Err(not_found(path));
    }
    if is_drm_extension(path) {
        return Err(CoreError::Drm {
            path: path.to_path_buf(),
        });
    }
    if path.is_dir() {
        return Err(CoreError::UnsupportedInput {
            path: path.to_path_buf(),
            reason: "dit is een map, geen audiobestand".to_string(),
        });
    }

    let ffprobe_name = tools.ffprobe.to_string_lossy().to_string();
    let output = Command::new(&tools.ffprobe)
        .arg("-v")
        .arg("error")
        .arg("-print_format")
        .arg("json")
        .arg("-show_format")
        .arg("-show_streams")
        .arg("-show_chapters")
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| command_failure(&ffprobe_name, e))?;

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() {
        if looks_like_drm(&stderr) || is_drm_extension(path) {
            return Err(CoreError::Drm {
                path: path.to_path_buf(),
            });
        }
        return Err(CoreError::ProbeFailed {
            path: path.to_path_buf(),
            stderr: if stderr.is_empty() {
                format!("ffprobe stopte met status {}", output.status)
            } else {
                stderr
            },
        });
    }

    let json: Value = serde_json::from_slice(&output.stdout).map_err(|e| CoreError::ProbeFailed {
        path: path.to_path_buf(),
        stderr: format!("ongeldige JSON van ffprobe: {e}"),
    })?;

    let format = json.get("format").cloned().unwrap_or(Value::Null);
    let format_name = format
        .get("format_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let streams = json
        .get("streams")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut audio_streams = 0usize;
    let mut has_video = false;
    let mut encrypted_stream = false;
    let mut stream_duration = 0.0_f64;

    for stream in &streams {
        let codec_type = stream.get("codec_type").and_then(|v| v.as_str()).unwrap_or("");
        if codec_type == "audio" {
            audio_streams += 1;
        } else if codec_type == "video" {
            // Cover-art-achtige bijlagen (attached_pic) zijn geen echte videosporen.
            let attached_pic = stream
                .get("disposition")
                .and_then(|d| d.get("attached_pic"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
                == 1;
            if !attached_pic {
                has_video = true;
            }
        }
        let tag = stream
            .get("codec_tag_string")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        if tag.starts_with("enca") || tag.starts_with("encv") {
            encrypted_stream = true;
        }
        if let Some(d) = parse_duration_str(stream.get("duration")) {
            stream_duration = stream_duration.max(d);
        }
    }

    if audio_streams == 0 {
        if encrypted_stream {
            return Err(CoreError::Drm {
                path: path.to_path_buf(),
            });
        }
        return Err(CoreError::NoAudioStream {
            path: path.to_path_buf(),
        });
    }

    if encrypted_stream || looks_like_drm(&format_name) {
        return Err(CoreError::Drm {
            path: path.to_path_buf(),
        });
    }

    // Tags: eerst formaat-tags, daarna ontbrekende tags uit audiosporen aanvullen.
    let mut tags = BTreeMap::new();
    parse_tags(format.get("tags"), &mut tags, true);
    for stream in &streams {
        if stream.get("codec_type").and_then(|v| v.as_str()) == Some("audio") {
            parse_tags(stream.get("tags"), &mut tags, false);
        }
    }

    let chapters_json = json
        .get("chapters")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut chapters = Vec::new();
    for chapter in &chapters_json {
        let start = parse_duration_str(chapter.get("start_time")).unwrap_or(0.0);
        let end = parse_duration_str(chapter.get("end_time")).unwrap_or(start);
        let title = chapter
            .get("tags")
            .and_then(|t| t.as_object())
            .and_then(|obj| {
                obj.iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("title"))
                    .and_then(|(_, v)| v.as_str())
                    .map(|s| s.trim().to_string())
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_default();
        chapters.push(Chapter { start, end, title });
    }
    chapters.sort_by(|a, b| a.start.total_cmp(&b.start));

    let chapter_end_max = chapters.iter().map(|c| c.end).fold(0.0_f64, f64::max);
    let duration = parse_duration_str(format.get("duration"))
        .or_else(|| if stream_duration > 0.0 { Some(stream_duration) } else { None })
        .or_else(|| if chapter_end_max > 0.0 { Some(chapter_end_max) } else { None })
        .ok_or_else(|| CoreError::UnsupportedInput {
            path: path.to_path_buf(),
            reason: "geen geldige duur gevonden in het bestand".to_string(),
        })?;

    Ok(MediaInfo {
        path: path.to_path_buf(),
        duration,
        format_name,
        audio_streams,
        has_video,
        tags,
        chapters,
    })
}

/// Bepaalt de duur van een mediabestand (met name de gegenereerde MP3) via ffprobe.
pub fn probe_duration(path: &Path, tools: &Tools) -> Result<f64> {
    if !path.exists() {
        return Err(not_found(path));
    }
    let ffprobe_name = tools.ffprobe.to_string_lossy().to_string();
    let output = Command::new(&tools.ffprobe)
        .arg("-v")
        .arg("error")
        .arg("-print_format")
        .arg("json")
        .arg("-show_format")
        .arg("-show_streams")
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| command_failure(&ffprobe_name, e))?;
    if !output.status.success() {
        return Err(CoreError::ProbeFailed {
            path: path.to_path_buf(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    let json: Value = serde_json::from_slice(&output.stdout).map_err(|e| CoreError::ProbeFailed {
        path: path.to_path_buf(),
        stderr: format!("ongeldige JSON van ffprobe: {e}"),
    })?;
    let format_duration = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|v| match v {
            Value::String(s) => s.parse::<f64>().ok(),
            Value::Number(n) => n.as_f64(),
            _ => None,
        });
    let mut duration = format_duration.filter(|d| d.is_finite() && *d > 0.0);
    if duration.is_none() {
        if let Some(streams) = json.get("streams").and_then(|v| v.as_array()) {
            for stream in streams {
                if stream.get("codec_type").and_then(|v| v.as_str()) == Some("audio") {
                    if let Some(d) = parse_duration_str(stream.get("duration")) {
                        duration = Some(duration.map_or(d, |old: f64| old.max(d)));
                    }
                }
            }
        }
    }
    duration.ok_or_else(|| CoreError::ProbeFailed {
        path: path.to_path_buf(),
        stderr: "geen duur gevonden in ffprobe-uitvoer".to_string(),
    })
}

/// Controleert of ffmpeg, ffprobe en de encoder libmp3lame beschikbaar zijn.
pub fn check_tools(tools: &Tools) -> ToolStatus {
    let mut status = ToolStatus {
        ffmpeg_ok: false,
        ffprobe_ok: false,
        libmp3lame_ok: false,
        ffmpeg_version: None,
        details: String::new(),
    };
    let mut lines: Vec<String> = Vec::new();

    match Command::new(&tools.ffmpeg)
        .arg("-version")
        .stdin(Stdio::null())
        .output()
    {
        Ok(out) if out.status.success() => {
            status.ffmpeg_ok = true;
            let text = String::from_utf8_lossy(&out.stdout);
            let first = text.lines().next().unwrap_or("").trim().to_string();
            if !first.is_empty() {
                lines.push(first.clone());
                status.ffmpeg_version = Some(first);
            }
        }
        Ok(out) => {
            lines.push(format!(
                "ffmpeg is aanwezig maar kon niet worden uitgevoerd (status {}).",
                out.status
            ));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            lines.push("ffmpeg is niet gevonden. Installeer het met: sudo apt install ffmpeg".to_string());
        }
        Err(e) => {
            lines.push(format!("ffmpeg kon niet worden gestart: {e}"));
        }
    }

    if status.ffmpeg_ok {
        let out = Command::new(&tools.ffmpeg)
            .args(["-hide_banner", "-encoders"])
            .stdin(Stdio::null())
            .output();
        match out {
            Ok(out) => {
                let mut text = String::from_utf8_lossy(&out.stdout).to_string();
                text.push_str(&String::from_utf8_lossy(&out.stderr));
                if text.contains("libmp3lame") {
                    status.libmp3lame_ok = true;
                    lines.push("libmp3lame is beschikbaar.".to_string());
                } else {
                    lines.push(
                        "De MP3-encoder libmp3lame ontbreekt in deze ffmpeg. Installeer een volledige ffmpeg (bijv. sudo apt install ffmpeg)."
                            .to_string(),
                    );
                }
            }
            Err(e) => {
                lines.push(format!("kon de encoders van ffmpeg niet opvragen: {e}"));
            }
        }
    }

    match Command::new(&tools.ffprobe)
        .arg("-version")
        .stdin(Stdio::null())
        .output()
    {
        Ok(out) if out.status.success() => {
            status.ffprobe_ok = true;
        }
        Ok(out) => lines.push(format!(
            "ffprobe is aanwezig maar kon niet worden uitgevoerd (status {}).",
            out.status
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            lines.push("ffprobe is niet gevonden. Installeer het met: sudo apt install ffmpeg".to_string());
        }
        Err(e) => lines.push(format!("ffprobe kon niet worden gestart: {e}")),
    }

    if status.is_ok() {
        status.details = "ffmpeg, ffprobe en libmp3lame zijn beschikbaar.".to_string();
    } else {
        status.details = format!(
            "{}\nInstalleer of herstel ffmpeg met: sudo apt install ffmpeg",
            lines.join("\n")
        );
    }
    status
}
