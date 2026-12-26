#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use daisyfier_core::{validate_daisy_dir, Tools};

pub fn ffmpeg_available() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn require_ffmpeg() {
    assert!(
        ffmpeg_available(),
        "ffmpeg is nodig voor deze integratietests"
    );
}

pub fn tools() -> Tools {
    Tools::default()
}

pub fn run_ffmpeg(args: &[String]) {
    require_ffmpeg();
    let output = Command::new("ffmpeg")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .args(args)
        .output()
        .expect("ffmpeg moet kunnen starten");
    if !output.status.success() {
        panic!(
            "ffmpeg mislukt: {}\nargs: {:?}",
            String::from_utf8_lossy(&output.stderr),
            args
        );
    }
}

fn s(v: &str) -> String {
    v.to_string()
}

fn sink(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

pub fn gen_wav(path: &Path, seconds: f64, freq: u32) {
    let input = format!("sine=frequency={freq}:duration={seconds}");
    let args = vec![s("-f"), s("lavfi"), s("-i"), input, s("-c:a"), s("pcm_s16le"), sink(path)];
    run_ffmpeg(&args);
}

pub fn gen_mp3(path: &Path, seconds: f64, freq: u32, tags: &[(&str, &str)]) {
    let input = format!("sine=frequency={freq}:duration={seconds}");
    let mut args = vec![
        s("-f"),
        s("lavfi"),
        s("-i"),
        input,
        s("-id3v2_version"),
        s("3"),
    ];
    for (k, v) in tags {
        args.push(s("-metadata"));
        args.push(format!("{k}={v}"));
    }
    args.extend([s("-c:a"), s("libmp3lame"), s("-b:a"), s("96k"), sink(path)]);
    run_ffmpeg(&args);
}

pub fn gen_flac(path: &Path, seconds: f64, freq: u32, tags: &[(&str, &str)]) {
    let input = format!("sine=frequency={freq}:duration={seconds}");
    let mut args = vec![s("-f"), s("lavfi"), s("-i"), input];
    for (k, v) in tags {
        args.push(s("-metadata"));
        args.push(format!("{k}={v}"));
    }
    args.extend([s("-c:a"), s("flac"), sink(path)]);
    run_ffmpeg(&args);
}

pub fn gen_ogg(path: &Path, seconds: f64, freq: u32, tags: &[(&str, &str)]) {
    let input = format!("sine=frequency={freq}:duration={seconds}");
    let mut args = vec![s("-f"), s("lavfi"), s("-i"), input];
    for (k, v) in tags {
        args.push(s("-metadata"));
        args.push(format!("{k}={v}"));
    }
    args.extend([s("-c:a"), s("libvorbis"), s("-q:a"), s("3"), sink(path)]);
    run_ffmpeg(&args);
}

pub fn gen_mp4_video_audio(path: &Path, seconds: f64, tags: &[(&str, &str)]) {
    let video = format!("testsrc=size=160x120:rate=10:duration={seconds}");
    let audio = format!("sine=frequency=660:duration={seconds}");
    let mut args = vec![
        s("-f"),
        s("lavfi"),
        s("-i"),
        video,
        s("-f"),
        s("lavfi"),
        s("-i"),
        audio,
        s("-map"),
        s("0:v"),
        s("-map"),
        s("1:a"),
        s("-c:v"),
        s("mpeg4"),
        s("-q:v"),
        s("5"),
        s("-c:a"),
        s("aac"),
        s("-b:a"),
        s("96k"),
    ];
    for (k, v) in tags {
        args.push(s("-metadata"));
        args.push(format!("{k}={v}"));
    }
    args.push(sink(path));
    run_ffmpeg(&args);
}

/// Genereert een m4b-bestand met AAC-audio en ingebedde hoofdstukken (start, eind, titel).
pub fn gen_m4b_with_chapters(
    path: &Path,
    total_seconds: f64,
    chapters: &[(f64, f64, &str)],
    extra_tags: &[(&str, &str)],
) {
    let meta_path = path.with_extension("ffmeta.txt");
    let mut meta = String::from(";FFMETADATA1\n");
    for (k, v) in extra_tags {
        meta.push_str(&format!("{k}={v}\n"));
    }
    for (start, end, title) in chapters {
        meta.push_str("[CHAPTER]\nTIMEBASE=1/1000\n");
        meta.push_str(&format!("START={}\n", (start * 1000.0).round() as i64));
        meta.push_str(&format!("END={}\n", (end * 1000.0).round() as i64));
        meta.push_str(&format!("title={title}\n"));
    }
    fs::write(&meta_path, meta).expect("ffmetadata schrijven");
    let input = format!("sine=frequency=330:duration={total_seconds}");
    let args = vec![
        s("-f"),
        s("lavfi"),
        s("-i"),
        input,
        s("-i"),
        sink(&meta_path),
        s("-map"),
        s("0:a"),
        s("-map_metadata"),
        s("1"),
        s("-map_chapters"),
        s("1"),
        s("-c:a"),
        s("aac"),
        s("-b:a"),
        s("96k"),
        s("-f"),
        s("ipod"),
        sink(path),
    ];
    run_ffmpeg(&args);
    let _ = fs::remove_file(&meta_path);
}

pub fn ffprobe_json(path: &Path) -> serde_json::Value {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            "-show_chapters",
        ])
        .arg(path)
        .output()
        .expect("ffprobe starten");
    assert!(
        output.status.success(),
        "ffprobe mislukt: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("geldige JSON van ffprobe")
}

pub fn assert_valid(book_dir: &Path) {
    let report = validate_daisy_dir(book_dir).expect("validator uitvoeren");
    assert!(
        report.is_valid(),
        "validatie mislukt voor {}:\n{}",
        book_dir.display(),
        report.error_messages().join("\n")
    );
}

pub fn assert_no_staging_leftovers(output_dir: &Path) {
    let leftovers: Vec<PathBuf> = fs::read_dir(output_dir)
        .expect("doelmap lezen")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().starts_with(".daisyfier-"))
                .unwrap_or(false)
        })
        .collect();
    assert!(
        leftovers.is_empty(),
        "stagingresten gevonden: {:?}",
        leftovers
    );
}

pub fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("map lezen")
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}
