//! Conversie van één sectie naar CBR-MP3 via ffmpeg, met voortgang en annulering.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::error::{CoreError, Result};
use crate::model::{AudioSpec, CancelToken, Section, Tools};
use crate::probe::probe_duration;

/// Stelt de ffmpeg-argumenten samen volgens het vaste conversieprofiel.
///
/// Volgorde: `-ss <start> -t <duur> -i <bron> -map 0:a:0 -vn -sn -dn
/// -map_metadata -1 -ac <kanalen> -ar <samplerate> -c:a libmp3lame
/// -b:a <bitrate>k -write_id3v1 0 -id3v2_version 0 -progress pipe:1 -nostats
/// -loglevel error <out>.mp3`.
pub fn ffmpeg_arguments(section: &Section, spec: &AudioSpec, output: &Path) -> Vec<OsString> {
    fn push(args: &mut Vec<OsString>, value: impl Into<OsString>) {
        args.push(value.into());
    }
    let mut args: Vec<OsString> = Vec::new();
    push(&mut args, "-hide_banner");
    push(&mut args, "-nostdin");
    push(&mut args, "-y");
    push(&mut args, "-ss");
    push(&mut args, format!("{:.3}", section.start.max(0.0)));
    push(&mut args, "-t");
    push(&mut args, format!("{:.3}", section.duration.max(0.0)));
    push(&mut args, "-i");
    push(&mut args, section.source.as_os_str().to_os_string());
    push(&mut args, "-map");
    push(&mut args, "0:a:0");
    push(&mut args, "-vn");
    push(&mut args, "-sn");
    push(&mut args, "-dn");
    push(&mut args, "-map_metadata");
    push(&mut args, "-1");
    push(&mut args, "-ac");
    push(&mut args, spec.channels.to_string());
    push(&mut args, "-ar");
    push(&mut args, spec.sample_rate.to_string());
    push(&mut args, "-c:a");
    push(&mut args, "libmp3lame");
    push(&mut args, "-b:a");
    push(&mut args, format!("{}k", spec.bitrate_kbps));
    push(&mut args, "-write_id3v1");
    push(&mut args, "0");
    push(&mut args, "-id3v2_version");
    push(&mut args, "0");
    push(&mut args, "-progress");
    push(&mut args, "pipe:1");
    push(&mut args, "-nostats");
    push(&mut args, "-loglevel");
    push(&mut args, "error");
    push(&mut args, output.as_os_str().to_os_string());
    args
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
        "digital rights",
    ]
    .iter()
    .any(|n| lower.contains(n))
}

fn parse_hms_time(value: &str) -> Option<f64> {
    let parts: Vec<&str> = value.trim().split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let s: f64 = parts[2].parse().ok()?;
    let total = h * 3600.0 + m * 60.0 + s;
    if total.is_finite() {
        Some(total)
    } else {
        None
    }
}

/// Verwerkt één regel uit `ffmpeg -progress pipe:1` en geeft de verstreken
/// decodeertijd in seconden terug (indien aanwezig).
fn parse_progress_line(line: &str) -> Option<f64> {
    let (key, value) = line.trim().split_once('=')?;
    match key.trim() {
        "out_time_us" | "out_time_ms" => {
            let micros: i64 = value.trim().parse().ok()?;
            Some((micros.max(0) as f64) / 1_000_000.0)
        }
        "out_time" => parse_hms_time(value),
        _ => None,
    }
}

/// Converteert één sectie naar een CBR-MP3-bestand.
///
/// `progress` krijgt de lokale voortgang (0.0–1.0) van deze sectie.
/// Bij annulering wordt het ffmpeg-proces beëindigd en wordt
/// [`CoreError::Cancelled`] teruggegeven. Het uitvoerbestand wordt bij een
/// fout verwijderd.
pub fn convert_section(
    section: &Section,
    output: &Path,
    spec: &AudioSpec,
    tools: &Tools,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(f64),
) -> Result<f64> {
    cancel.check()?;
    if !section.source.exists() {
        return Err(CoreError::NotFound {
            path: section.source.clone(),
        });
    }
    if section.duration <= 0.0 || !section.duration.is_finite() {
        return Err(CoreError::InvalidPlan(format!(
            "sectie '{}' heeft geen geldige duur",
            section.title
        )));
    }

    let args = ffmpeg_arguments(section, spec, output);
    let ffmpeg_name = tools.ffmpeg.to_string_lossy().to_string();
    let mut command = Command::new(&tools.ffmpeg);
    command
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            CoreError::ToolMissing {
                tool: ffmpeg_name.clone(),
            }
        } else {
            CoreError::io(format!("starten van {ffmpeg_name}"), e)
        }
    })?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (line_tx, line_rx) = mpsc::channel::<String>();
    let stdout_thread = thread::spawn(move || {
        if let Some(stdout) = stdout {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if line_tx.send(line.clone()).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    });
    let stderr_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut stderr) = stderr {
            let _ = stderr.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).to_string()
    });

    let source_duration = section.duration.max(0.001);
    let mut last_fraction = 0.0_f64;
    let mut status: Option<std::process::ExitStatus> = None;
    let mut wait_error: Option<std::io::Error> = None;
    let mut was_cancelled = false;

    loop {
        if cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            was_cancelled = true;
            break;
        }
        match line_rx.recv_timeout(Duration::from_millis(80)) {
            Ok(line) => {
                if let Some(seconds) = parse_progress_line(&line) {
                    let fraction = (seconds / source_duration).clamp(0.0, 1.0);
                    if fraction > last_fraction + 0.0005 || (fraction >= 1.0 && last_fraction < 1.0) {
                        last_fraction = last_fraction.max(fraction);
                        progress(last_fraction);
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                match child.try_wait() {
                    Ok(Some(exit_status)) => {
                        status = Some(exit_status);
                        break;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        wait_error = Some(e);
                        break;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                match child.wait() {
                    Ok(exit_status) => status = Some(exit_status),
                    Err(e) => wait_error = Some(e),
                }
                break;
            }
        }
    }

    let _ = stdout_thread.join();
    let stderr_text = stderr_thread.join().unwrap_or_default();
    if was_cancelled || cancel.is_cancelled() {
        remove_quietly(output);
        return Err(CoreError::Cancelled);
    }
    if let Some(e) = wait_error {
        remove_quietly(output);
        return Err(CoreError::io("wachten op ffmpeg", e));
    }
    let status = match status {
        Some(s) => s,
        None => {
            remove_quietly(output);
            return Err(CoreError::other("ffmpeg eindigde zonder exitstatus"));
        }
    };
    if !status.success() {
        remove_quietly(output);
        let stderr_trimmed = stderr_text.trim().to_string();
        if looks_like_drm(&stderr_trimmed) {
            return Err(CoreError::Drm {
                path: section.source.clone(),
            });
        }
        return Err(CoreError::FfmpegFailed {
            path: section.source.clone(),
            code: status.code().unwrap_or(-1),
            stderr: if stderr_trimmed.is_empty() {
                "onbekende ffmpeg-fout".to_string()
            } else {
                stderr_trimmed
            },
        });
    }

    progress(1.0);
    if !output.exists() {
        return Err(CoreError::FfmpegFailed {
            path: section.source.clone(),
            code: 0,
            stderr: "ffmpeg meldde succes maar er is geen uitvoerbestand gemaakt".to_string(),
        });
    }
    let duration = probe_duration(output, tools)?;
    cancel.check()?;
    Ok(duration)
}

fn remove_quietly(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AudioPreset;
    use std::path::PathBuf;

    #[test]
    fn arguments_match_profile() {
        let section = Section::new("Test", "/tmp/in.mp3", 12.5, 3.25);
        let spec = AudioPreset::Speech.spec().unwrap();
        let args = ffmpeg_arguments(&section, &spec, Path::new("/tmp/out.mp3"));
        let args: Vec<String> = args
            .into_iter()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        let expected = vec![
            "-hide_banner", "-nostdin", "-y", "-ss", "12.500", "-t", "3.250", "-i", "/tmp/in.mp3",
            "-map", "0:a:0", "-vn", "-sn", "-dn", "-map_metadata", "-1", "-ac", "1", "-ar",
            "44100", "-c:a", "libmp3lame", "-b:a", "64k", "-write_id3v1", "0", "-id3v2_version",
            "0", "-progress", "pipe:1", "-nostats", "-loglevel", "error", "/tmp/out.mp3",
        ];
        assert_eq!(args, expected);
    }

    #[test]
    fn progress_line_parsing() {
        assert_eq!(parse_progress_line("out_time_us=1500000\n"), Some(1.5));
        assert_eq!(parse_progress_line("out_time_ms=2500000"), Some(2.5));
        assert_eq!(parse_progress_line("out_time=00:01:02.500000"), Some(62.5));
        assert_eq!(parse_progress_line("progress=continue"), None);
    }

    #[test]
    fn section_paths() {
        let s = Section::new("T", PathBuf::from("x.mp3"), 0.0, 2.0);
        assert_eq!(s.end(), 2.0);
    }
}
