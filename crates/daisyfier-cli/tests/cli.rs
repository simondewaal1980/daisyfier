use std::fs;
use std::path::Path;
use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_daisyfier-cli"))
}

fn ensure_ffmpeg() {
    let ok = Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    assert!(ok, "ffmpeg is nodig voor deze CLI-test");
}

#[test]
fn help_and_check() {
    let out = cli().arg("--help").output().expect("CLI starten");
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("DAISY 2.02"));
    assert!(text.contains("--validate"));

    ensure_ffmpeg();
    let out = cli().arg("--check").output().expect("CLI starten");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("libmp3lame"));
}

#[test]
fn cli_converts_validates_and_handles_existing_output() {
    ensure_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let wav = tmp.path().join("bron.wav");
    let status = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i"])
        .arg("sine=frequency=440:duration=1.3")
        .args(["-c:a", "pcm_s16le"])
        .arg(&wav)
        .status()
        .expect("ffmpeg starten");
    assert!(status.success());

    let output_dir = tmp.path().join("uit");
    let run = |extra: &[&str]| {
        let mut cmd = cli();
        cmd.arg(&wav)
            .arg("--output")
            .arg(&output_dir)
            .arg("--title")
            .arg("CLI Boek")
            .arg("--author")
            .arg("Tester")
            .arg("--zip")
            .arg("--quiet");
        cmd.args(extra);
        cmd.output().expect("CLI starten")
    };

    let first = run(&[]);
    assert!(
        first.status.success(),
        "CLI mislukt: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let printed = String::from_utf8_lossy(&first.stdout).trim().to_string();
    assert!(printed.ends_with("cli-boek"), "onverwachte uitvoer: {printed}");
    let book = output_dir.join("cli-boek");
    assert!(book.join("ncc.html").is_file());
    assert!(book.join("ch001.mp3").is_file());
    assert!(output_dir.join("cli-boek.zip").is_file());

    let validate = cli()
        .arg("--validate")
        .arg(&book)
        .output()
        .expect("CLI starten");
    assert!(validate.status.success());
    assert!(String::from_utf8_lossy(&validate.stdout).contains("Validatie geslaagd"));

    // Tweede keer zonder --overwrite: nooit stil overschrijven.
    let second = run(&[]);
    assert!(second.status.success());
    let printed = String::from_utf8_lossy(&second.stdout).trim().to_string();
    assert!(printed.ends_with("cli-boek-2"), "onverwachte uitvoer: {printed}");
    assert!(book.is_dir());
    assert!(output_dir.join("cli-boek-2").is_dir());

    // Wel expliciet overschrijven.
    fs::write(book.join("oud.txt"), "weg").unwrap();
    let third = run(&["--overwrite"]);
    assert!(third.status.success());
    let printed = String::from_utf8_lossy(&third.stdout).trim().to_string();
    assert!(printed.ends_with("cli-boek"), "onverwachte uitvoer: {printed}");
    assert!(!Path::new(&printed).join("oud.txt").exists());
    assert!(Path::new(&printed).join("ncc.html").is_file());

    let validate = cli().arg("--validate").arg(&book).output().unwrap();
    assert!(validate.status.success());
}
