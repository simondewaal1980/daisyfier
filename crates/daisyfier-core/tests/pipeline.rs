//! Integratietests met on-the-fly gegenereerde audiobestanden.

mod common;

use std::fs::{self, File};
use std::io::Read;
use std::sync::Mutex;

use common::*;
use daisyfier_core::{
    check_tools, plan_book, validate_daisy_dir, write_book, AudioPreset, BookPlan, CancelToken,
    CoreError, ExistingOutputPolicy, Phase, PlanOptions, ProgressEvent, Tools,
};

fn plan_with(
    inputs: &[std::path::PathBuf],
    output_dir: &std::path::Path,
    preset: AudioPreset,
    zip: bool,
) -> BookPlan {
    let opts = PlanOptions {
        preset,
        output_dir: output_dir.to_path_buf(),
        create_zip: zip,
        default_language: "nl".to_string(),
        today: Some("2025-01-02".to_string()),
    };
    plan_book(inputs, &opts, &tools()).expect("plan_book moet slagen")
}

fn write_with_events(
    plan: &BookPlan,
    policy: ExistingOutputPolicy,
) -> (daisyfier_core::WriteResult, Vec<ProgressEvent>) {
    let cancel = CancelToken::new();
    let events: Mutex<Vec<ProgressEvent>> = Mutex::new(Vec::new());
    let result = write_book(
        plan,
        &tools(),
        policy,
        &|event| events.lock().unwrap().push(event),
        &cancel,
    )
    .expect("write_book moet slagen");
    let events = events.into_inner().unwrap();
    (result, events)
}

fn mp3_stream_info(path: &std::path::Path) -> (String, u64, String, String) {
    let json = ffprobe_json(path);
    let stream = &json["streams"][0];
    let format = &json["format"];
    let bit_rate = stream["bit_rate"]
        .as_str()
        .or_else(|| format["bit_rate"].as_str())
        .unwrap_or("")
        .to_string();
    (
        stream["codec_name"].as_str().unwrap_or("").to_string(),
        stream["channels"].as_u64().unwrap_or(0),
        stream["sample_rate"].as_str().unwrap_or("").to_string(),
        bit_rate,
    )
}

#[test]
fn pipeline_mp3_single_with_tags_zip_and_progress() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("bron.mp3");
    gen_mp3(
        &src,
        4.0,
        440,
        &[
            ("title", "Mijn Luisterboek"),
            ("artist", "A. Auteur"),
            ("album", "Mijn Album"),
            ("narrator", "V. Verteller"),
            ("date", "2024-05-06"),
            ("genre", "Roman"),
            ("comment", "Een beschrijving"),
            ("publisher", "Uitgeverij"),
            ("track", "1"),
        ],
    );
    let out = tmp.path().join("uit");
    let plan = plan_with(&[src], &out, AudioPreset::Speech, true);

    assert_eq!(plan.metadata.title, "Mijn Luisterboek");
    assert_eq!(plan.metadata.creator.as_deref(), Some("A. Auteur"));
    assert_eq!(plan.metadata.language, "nl");
    assert_eq!(plan.metadata.publisher, "Uitgeverij");
    assert_eq!(plan.sections.len(), 1);
    assert_eq!(plan.sections[0].title, "Mijn Luisterboek");
    assert!((plan.sections[0].duration - 4.0).abs() < 0.15);

    let (result, events) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
    let base = out.canonicalize().unwrap();
    assert_eq!(result.book_dir, base.join("mijn-luisterboek"));
    assert_eq!(result.zip_path, Some(base.join("mijn-luisterboek.zip")));
    assert_eq!(result.section_count, 1);
    assert_eq!(result.title, "Mijn Luisterboek");
    assert!((result.total_duration - 4.0).abs() < 0.2);
    assert!(result.total_bytes > 0);

    assert_eq!(
        file_names(&result.book_dir),
        vec!["ch001.mp3", "ch001.smil", "master.smil", "ncc.html", "title.smil"]
    );
    assert_valid(&result.book_dir);
    assert_no_staging_leftovers(&base);

    // Voortgang: fases aanwezig, niet dalend en eindigt op 1.0.
    let phases: Vec<Phase> = events.iter().map(|e| e.phase).collect();
    for expected in [
        Phase::Converting,
        Phase::WritingDaisy,
        Phase::Validating,
        Phase::Zipping,
        Phase::Done,
    ] {
        assert!(phases.contains(&expected), "fase {expected:?} ontbreekt: {phases:?}");
    }
    for pair in events.windows(2) {
        assert!(
            pair[1].fraction + 1e-6 >= pair[0].fraction,
            "voortgang daalt: {:?} -> {:?}",
            pair[0],
            pair[1]
        );
    }
    assert_eq!(events.last().unwrap().phase, Phase::Done);
    assert!((events.last().unwrap().fraction - 1.0).abs() < 1e-6);
    let converting: Vec<&ProgressEvent> = events
        .iter()
        .filter(|e| e.phase == Phase::Converting)
        .collect();
    assert!(converting.iter().any(|e| e.section_index == 1 && e.section_count == 1));

    // Output-MP3: CBR 64 kbps mono 44,1 kHz en geen ID3-tags.
    let (codec, channels, sample_rate, bit_rate) = mp3_stream_info(&result.book_dir.join("ch001.mp3"));
    assert_eq!(codec, "mp3");
    assert_eq!(channels, 1);
    assert_eq!(sample_rate, "44100");
    assert_eq!(bit_rate, "64000");
    let mut first_bytes = [0u8; 3];
    File::open(result.book_dir.join("ch001.mp3"))
        .unwrap()
        .read_exact(&mut first_bytes)
        .unwrap();
    assert_ne!(&first_bytes, b"ID3", "output-MP3 mag geen ID3v2-header hebben");
    let json = ffprobe_json(&result.book_dir.join("ch001.mp3"));
    if let Some(tags) = json["format"].get("tags").and_then(|t| t.as_object()) {
        assert!(!tags.keys().any(|k| k.eq_ignore_ascii_case("title")));
        assert!(!tags.keys().any(|k| k.eq_ignore_ascii_case("artist")));
    }

    // ncc.html: berekende waarden kloppen met de bestanden.
    let ncc = fs::read_to_string(result.book_dir.join("ncc.html")).unwrap();
    assert!(ncc.contains("<html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"nl\" lang=\"nl\">"));
    assert!(ncc.contains("<meta name=\"ncc:files\" content=\"5\" />"));
    assert!(ncc.contains("<meta name=\"ncc:tocItems\" content=\"2\" />"));
    assert!(ncc.contains("<meta name=\"ncc:multimediaType\" content=\"audioNcc\" />"));
    let total_bytes: u64 = file_names(&result.book_dir)
        .iter()
        .map(|n| fs::metadata(result.book_dir.join(n)).unwrap().len())
        .sum();
    let expected_kb = total_bytes.div_ceil(1024);
    assert!(
        ncc.contains(&format!("<meta name=\"ncc:kByteSize\" content=\"{expected_kb}\" />")),
        "kByteSize klopt niet; verwacht {expected_kb}\n{ncc}"
    );

    // ZIP: inhoud staat in de root, ncc.html eerst.
    let zip_path = result.zip_path.clone().unwrap();
    let mut archive = zip::ZipArchive::new(File::open(&zip_path).unwrap()).unwrap();
    let mut names = Vec::new();
    for i in 0..archive.len() {
        names.push(archive.by_index(i).unwrap().name().to_string());
    }
    assert_eq!(
        names,
        vec!["ncc.html", "master.smil", "title.smil", "ch001.mp3", "ch001.smil"]
    );
    let mut zipped_ncc = String::new();
    archive.by_name("ncc.html").unwrap().read_to_string(&mut zipped_ncc).unwrap();
    assert_eq!(zipped_ncc, ncc);
    assert_no_staging_leftovers(&base);
}

#[test]
fn pipeline_m4b_embedded_chapters() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("boek.m4b");
    gen_m4b_with_chapters(
        &src,
        9.0,
        &[(0.0, 3.0, "Begin"), (3.0, 7.0, "Midden"), (7.0, 9.0, "Einde")],
        &[
            ("title", "Het Hoofdstukboek"),
            ("artist", "B. Schrijver"),
            ("album", "Het Hoofdstukboek"),
            ("album_artist", "B. Schrijver"),
            ("date", "2023-04-05"),
            ("genre", "Spanning"),
            ("description", "Een spannend verhaal"),
        ],
    );
    let out = tmp.path().join("uit");
    let plan = plan_with(&[src], &out, AudioPreset::Speech, false);

    assert_eq!(plan.metadata.title, "Het Hoofdstukboek");
    assert_eq!(plan.metadata.creator.as_deref(), Some("B. Schrijver"));
    assert_eq!(plan.metadata.date, "2023-04-05");
    assert_eq!(plan.metadata.subject.as_deref(), Some("Spanning"));
    assert_eq!(plan.metadata.description.as_deref(), Some("Een spannend verhaal"));
    assert_eq!(plan.metadata.publisher, "Onbekend");
    assert_eq!(plan.sections.len(), 3);
    let titles: Vec<&str> = plan.sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, vec!["Begin", "Midden", "Einde"]);
    assert!((plan.sections[0].start - 0.0).abs() < 1e-6);
    assert!((plan.sections[1].start - 3.0).abs() < 0.05);
    assert!((plan.sections[2].start - 7.0).abs() < 0.05);
    assert!((plan.sections.iter().map(|s| s.duration).sum::<f64>() - 9.0).abs() < 0.1);

    let (result, _events) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
    assert_eq!(result.book_dir.file_name().unwrap(), "het-hoofdstukboek");
    assert!(result.zip_path.is_none());
    assert_eq!(
        file_names(&result.book_dir),
        vec![
            "ch001.mp3", "ch001.smil", "ch002.mp3", "ch002.smil", "ch003.mp3", "ch003.smil",
            "master.smil", "ncc.html", "title.smil"
        ]
    );
    assert_valid(&result.book_dir);
    assert!((result.total_duration - 9.0).abs() < 0.5);
    let ncc = fs::read_to_string(result.book_dir.join("ncc.html")).unwrap();
    assert!(ncc.contains("<meta name=\"ncc:files\" content=\"9\" />"));
    assert!(ncc.contains("<meta name=\"ncc:tocItems\" content=\"4\" />"));
    assert!(ncc.contains(">Begin</a></h2>"));
    assert!(ncc.contains(">Midden</a></h2>"));
    assert!(ncc.contains(">Einde</a></h2>"));
    let ch2 = fs::read_to_string(result.book_dir.join("ch002.smil")).unwrap();
    assert!(ch2.contains("<text src=\"ncc.html#sec-002\" id=\"txt-002\" />"));
    assert!(ch2.contains("src=\"ch002.mp3\""));
    assert_no_staging_leftovers(&out.canonicalize().unwrap());
}

#[test]
fn pipeline_multiple_formats_natural_sort_and_metadata() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src_dir = tmp.path().join("bronnen");
    fs::create_dir_all(&src_dir).unwrap();
    gen_wav(&src_dir.join("1 - Eerste.wav"), 1.5, 440);
    gen_flac(
        &src_dir.join("2 - Tweede.flac"),
        2.0,
        550,
        &[("title", "Tweede FLAC")],
    );
    gen_ogg(
        &src_dir.join("3 - Derde.ogg"),
        2.5,
        660,
        &[("title", "Derde OGG")],
    );
    gen_mp3(
        &src_dir.join("10 - Tiende.mp3"),
        2.0,
        770,
        &[
            ("title", "Tiende MP3"),
            ("album", "Verhalenbundel"),
            ("album_artist", "C. Bundel"),
            ("artist", "Wisselend"),
            ("date", "2022-02-03"),
            ("genre", "Verhalen"),
            ("comment", "Bundel omschrijving"),
            ("publisher", "Bundelpers"),
            ("language", "nl"),
        ],
    );
    fs::write(src_dir.join("notitie.txt"), "geen audio").unwrap();

    let out = tmp.path().join("uit");
    let plan = plan_with(&[src_dir], &out, AudioPreset::Speech, true);
    assert_eq!(plan.metadata.title, "Verhalenbundel");
    assert_eq!(plan.metadata.creator.as_deref(), Some("C. Bundel"));
    assert_eq!(plan.metadata.publisher, "Bundelpers");
    assert_eq!(plan.metadata.date, "2022-02-03");
    assert_eq!(plan.metadata.subject.as_deref(), Some("Verhalen"));
    assert_eq!(plan.metadata.description.as_deref(), Some("Bundel omschrijving"));
    assert_eq!(plan.metadata.language, "nl");

    let titles: Vec<&str> = plan.sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, vec!["Eerste", "Tweede FLAC", "Derde OGG", "Tiende MP3"]);
    let durations: Vec<f64> = plan.sections.iter().map(|s| s.duration).collect();
    assert!((durations[0] - 1.5).abs() < 0.05);
    assert!((durations[1] - 2.0).abs() < 0.05);
    assert!((durations[2] - 2.45).abs() < 0.08);
    assert!((durations[3] - 2.0).abs() < 0.1);

    let (result, _) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
    assert_eq!(result.book_dir.file_name().unwrap(), "verhalenbundel");
    assert!(result.zip_path.is_some());
    assert_eq!(result.section_count, 4);
    assert_eq!(file_names(&result.book_dir).len(), 11);
    assert_valid(&result.book_dir);
    let ncc = fs::read_to_string(result.book_dir.join("ncc.html")).unwrap();
    assert!(ncc.contains("<meta name=\"ncc:files\" content=\"11\" />"));
    assert!(ncc.contains("<meta name=\"ncc:tocItems\" content=\"5\" />"));
    assert!(ncc.contains(">Eerste</a></h2>"));
    assert!(ncc.contains(">Tweede FLAC</a></h2>"));
    assert!(ncc.contains(">Derde OGG</a></h2>"));
    assert!(ncc.contains(">Tiende MP3</a></h2>"));
    assert!(result.book_dir.join("ch004.mp3").is_file());
}

#[test]
fn pipeline_mp4_video_plus_aac_ignores_video() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("film.mp4");
    gen_mp4_video_audio(
        &src,
        3.0,
        &[("title", "Film Met Geluid"), ("artist", "D. Regisseur")],
    );
    let probe = ffprobe_json(&src);
    assert!(probe["streams"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["codec_type"] == "video"));
    let out = tmp.path().join("uit");
    let plan = plan_with(&[src], &out, AudioPreset::Speech, false);
    assert_eq!(plan.metadata.title, "Film Met Geluid");
    assert_eq!(plan.metadata.creator.as_deref(), Some("D. Regisseur"));
    assert_eq!(plan.sections.len(), 1);
    assert!((plan.sections[0].duration - 3.0).abs() < 0.2);

    let (result, _) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
    assert_eq!(result.book_dir.file_name().unwrap(), "film-met-geluid");
    assert_eq!(
        file_names(&result.book_dir),
        vec!["ch001.mp3", "ch001.smil", "master.smil", "ncc.html", "title.smil"]
    );
    assert_valid(&result.book_dir);
    let out_probe = ffprobe_json(&result.book_dir.join("ch001.mp3"));
    assert!(out_probe["streams"]
        .as_array()
        .unwrap()
        .iter()
        .all(|s| s["codec_type"] == "audio"));
    assert_eq!(out_probe["streams"][0]["codec_name"], "mp3");
}

#[test]
fn presets_use_expected_mp3_parameters_and_reject_invalid_values() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("toon.wav");
    gen_wav(&src, 2.2, 440);

    let cases: Vec<(AudioPreset, u64, &str, &str)> = vec![
        (AudioPreset::Speech, 1, "44100", "64000"),
        (AudioPreset::Music, 2, "44100", "128000"),
        (
            AudioPreset::Custom {
                channels: 1,
                sample_rate: 22050,
                bitrate_kbps: 32,
            },
            1,
            "22050",
            "32000",
        ),
    ];
    let mut outputs = Vec::new();
    for (preset, channels, rate, bitrate) in cases {
        let out = tmp.path().join(format!("uit-{}", outputs.len()));
        let plan = plan_with(&[src.clone()], &out, preset.clone(), false);
        let (result, _) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
        assert_valid(&result.book_dir);
        let (codec, ch, sr, br) = mp3_stream_info(&result.book_dir.join("ch001.mp3"));
        assert_eq!(codec, "mp3");
        assert_eq!(ch, channels, "preset {preset:?} kanalen");
        assert_eq!(sr, rate, "preset {preset:?} samplerate");
        assert_eq!(br, bitrate, "preset {preset:?} bitrate");
        outputs.push(result.book_dir);
    }

    // Ongeldige aangepaste presets worden geweigerd.
    for bad in [
        AudioPreset::Custom { channels: 3, sample_rate: 44100, bitrate_kbps: 64 },
        AudioPreset::Custom { channels: 1, sample_rate: 44100, bitrate_kbps: 8 },
        AudioPreset::Custom { channels: 1, sample_rate: 12345, bitrate_kbps: 64 },
    ] {
        assert!(bad.spec().is_err());
        let opts = PlanOptions {
            preset: bad.clone(),
            output_dir: tmp.path().join("fout"),
            ..Default::default()
        };
        let err = plan_book(&[src.clone()], &opts, &tools()).unwrap_err();
        assert!(matches!(err, CoreError::InvalidSetting(_)), "kreeg {err:?}");
    }
}

#[test]
fn existing_output_unique_and_overwrite_never_silent() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("verhaal.wav");
    gen_wav(&src, 1.2, 440);
    let out = tmp.path().join("uit");

    let mut plan = plan_with(&[src], &out, AudioPreset::Speech, true);
    plan.metadata.title = "Bestaand Boek".to_string();

    let (first, _) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
    assert_eq!(first.book_dir.file_name().unwrap(), "bestaand-boek");
    assert_eq!(first.zip_path.as_ref().unwrap().file_name().unwrap(), "bestaand-boek.zip");

    // Tweede keer met UniqueName: nooit stil overschrijven, maar -2.
    let (second, _) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
    assert_eq!(second.book_dir.file_name().unwrap(), "bestaand-boek-2");
    assert_eq!(second.zip_path.as_ref().unwrap().file_name().unwrap(), "bestaand-boek-2.zip");
    assert!(first.book_dir.is_dir());
    assert_valid(&first.book_dir);
    assert_valid(&second.book_dir);

    // Extra bestand in de oude map; Overwrite moet de map volledig vervangen.
    fs::write(first.book_dir.join("oud-extra.txt"), "weg").unwrap();
    let (overwritten, _) = write_with_events(&plan, ExistingOutputPolicy::Overwrite);
    assert_eq!(overwritten.book_dir, first.book_dir);
    assert_eq!(overwritten.zip_path, first.zip_path);
    assert!(!overwritten.book_dir.join("oud-extra.txt").exists());
    assert_valid(&overwritten.book_dir);
    assert_valid(&second.book_dir);
    assert_no_staging_leftovers(&out.canonicalize().unwrap());
}

#[test]
fn cancellation_cleans_staging_and_partial_output() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("lang.wav");
    gen_wav(&src, 2.5, 440);
    let out = tmp.path().join("uit");
    let plan = plan_with(&[src], &out, AudioPreset::Speech, true);
    let cancel = CancelToken::new();
    let result = write_book(
        &plan,
        &tools(),
        ExistingOutputPolicy::UniqueName,
        &|event| {
            if event.phase == Phase::Converting && event.fraction > 0.0 {
                cancel.cancel();
            }
        },
        &cancel,
    );
    assert!(matches!(result, Err(CoreError::Cancelled)), "kreeg {result:?}");
    let base = out.canonicalize().unwrap();
    let leftovers: Vec<_> = fs::read_dir(&base)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with(".daisyfier-") || n == "toon" || n == "toon.zip")
        .collect();
    assert!(leftovers.is_empty(), "resten na annulering: {leftovers:?}");
}

#[test]
fn failure_midway_cleans_staging_directory() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let first = tmp.path().join("1 - Eerste.wav");
    let second = tmp.path().join("2 - Tweede.wav");
    gen_wav(&first, 1.2, 440);
    gen_wav(&second, 1.2, 550);
    let out = tmp.path().join("uit");
    let plan = plan_with(&[first.clone(), second.clone()], &out, AudioPreset::Speech, true);

    // Maak het tweede bronbestand kapot nadat het plan is opgesteld: de eerste
    // sectie converteert nog wel, de tweede faalt tijdens de conversie.
    fs::write(&second, b"kapot").unwrap();
    let cancel = CancelToken::new();
    let events: Mutex<Vec<ProgressEvent>> = Mutex::new(Vec::new());
    let result = write_book(
        &plan,
        &tools(),
        ExistingOutputPolicy::UniqueName,
        &|event| events.lock().unwrap().push(event),
        &cancel,
    );
    assert!(result.is_err(), "conversie had moeten falen");
    let base = out.canonicalize().unwrap();
    let leftovers: Vec<String> = fs::read_dir(&base)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(leftovers.is_empty(), "resten na fout: {leftovers:?}");
}

#[test]
fn drm_and_invalid_input_give_clear_errors() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let aax = tmp.path().join("beveiligd.aax");
    fs::write(&aax, b"nep versleuteld bestand").unwrap();
    let err = plan_book(&[aax.clone()], &PlanOptions::default(), &tools()).unwrap_err();
    match &err {
        CoreError::Drm { path } => assert_eq!(path, &aax),
        other => panic!("verwachtte Drm, kreeg {other:?}"),
    }
    assert!(err.to_string().contains("DRM"));

    let m4p = tmp.path().join("beveiligd.m4p");
    fs::write(&m4p, b"x").unwrap();
    assert!(matches!(
        plan_book(&[m4p], &PlanOptions::default(), &tools()),
        Err(CoreError::Drm { .. })
    ));

    let broken = tmp.path().join("kapot.mp3");
    fs::write(&broken, b"dit is geen mp3").unwrap();
    let err = plan_book(&[broken], &PlanOptions::default(), &tools()).unwrap_err();
    match err {
        CoreError::ProbeFailed { .. } | CoreError::UnsupportedInput { .. } => {}
        other => panic!("onverwachte fout voor kapot bestand: {other:?}"),
    }

    // Video zonder audiospoor.
    let video_only = tmp.path().join("stil.mp4");
    run_ffmpeg(&[
        "-f".into(),
        "lavfi".into(),
        "-i".into(),
        "testsrc=size=160x120:rate=10:duration=1".into(),
        "-c:v".into(),
        "mpeg4".into(),
        "-an".into(),
        video_only.to_string_lossy().to_string(),
    ]);
    let err = plan_book(&[video_only.clone()], &PlanOptions::default(), &tools()).unwrap_err();
    assert!(matches!(err, CoreError::NoAudioStream { .. }), "kreeg {err:?}");

    let missing = tmp.path().join("bestaat-niet.mp3");
    let err = plan_book(&[missing.clone()], &PlanOptions::default(), &tools()).unwrap_err();
    assert!(matches!(err, CoreError::NotFound { .. }));
}

#[test]
fn missing_tools_are_reported_with_install_hint() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("toon.wav");
    gen_wav(&src, 1.2, 440);
    let bad_tools = Tools::new("daisyfier-ffmpeg-bestaat-niet", "daisyfier-ffprobe-bestaat-niet");
    let status = check_tools(&bad_tools);
    assert!(!status.is_ok());
    assert!(!status.ffmpeg_ok);
    assert!(!status.ffprobe_ok);
    assert!(status.details.contains("sudo apt install ffmpeg"), "{}", status.details);

    let good_status = check_tools(&tools());
    assert!(good_status.is_ok(), "{}", good_status.details);
    assert!(good_status.libmp3lame_ok);

    let err = plan_book(&[src.clone()], &PlanOptions::default(), &bad_tools).unwrap_err();
    assert!(matches!(err, CoreError::ToolMissing { .. }), "kreeg {err:?}");
    assert!(err.to_string().contains("sudo apt install ffmpeg"));

    // Plan met goede tools, maar conversie met ontbrekende ffmpeg.
    let out = tmp.path().join("uit");
    let plan = plan_with(&[src], &out, AudioPreset::Speech, false);
    let cancel = CancelToken::new();
    let err = write_book(&plan, &bad_tools, ExistingOutputPolicy::UniqueName, &|_| {}, &cancel).unwrap_err();
    assert!(matches!(err, CoreError::ToolMissing { tool } if tool.contains("ffmpeg")));
    let leftovers: Vec<_> = fs::read_dir(out.canonicalize().unwrap())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(leftovers.is_empty(), "staging niet opgeruimd: {leftovers:?}");
}

fn copy_book(src: &std::path::Path, dst: &std::path::Path) {
    fs::create_dir_all(dst).unwrap();
    for name in file_names(src) {
        fs::copy(src.join(&name), dst.join(&name)).unwrap();
    }
}

fn replace_once(path: &std::path::Path, from: &str, to: &str) {
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "tekst '{from}' niet gevonden in {}", path.display());
    fs::write(path, text.replacen(from, to, 1)).unwrap();
}

#[test]
fn validator_catches_broken_books() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("toon.wav");
    gen_wav(&src, 1.5, 440);
    let out = tmp.path().join("uit");
    let mut plan = plan_with(&[src], &out, AudioPreset::Speech, false);
    plan.metadata.title = "Validatieboek".to_string();
    let (result, _) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
    assert_valid(&result.book_dir);

    // 1. Verwijzing naar ontbrekende SMIL.
    let broken = tmp.path().join("geen-smil");
    copy_book(&result.book_dir, &broken);
    replace_once(&broken.join("ncc.html"), "ch001.smil#par-001", "ch999.smil#par-999");
    let report = validate_daisy_dir(&broken).unwrap();
    assert!(!report.is_valid());
    assert!(report.issue_text().contains("ch999.smil"), "{:?}", report.error_messages());

    // 2. Verkeerde kByteSize.
    let broken = tmp.path().join("kbytes");
    copy_book(&result.book_dir, &broken);
    let ncc = fs::read_to_string(broken.join("ncc.html")).unwrap();
    let start = ncc.find("name=\"ncc:kByteSize\" content=\"").unwrap();
    let value_start = start + "name=\"ncc:kByteSize\" content=\"".len();
    let value_end = ncc[value_start..].find('"').unwrap() + value_start;
    let wrong = ncc[..value_start].to_string() + "999999" + &ncc[value_end..];
    fs::write(broken.join("ncc.html"), wrong).unwrap();
    let report = validate_daisy_dir(&broken).unwrap();
    assert!(!report.is_valid());
    assert!(report.issue_text().contains("kByteSize"), "{:?}", report.error_messages());

    // 3. Dubbele id in title.smil.
    let broken = tmp.path().join("dubbele-id");
    copy_book(&result.book_dir, &broken);
    replace_once(
        &broken.join("title.smil"),
        "id=\"titel-txt\"",
        "id=\"titel-par\"",
    );
    let report = validate_daisy_dir(&broken).unwrap();
    assert!(!report.is_valid());
    assert!(report.issue_text().contains("dubbele id"), "{:?}", report.error_messages());

    // 4. clip-end voorbij de audioduur.
    let broken = tmp.path().join("clip-te-lang");
    copy_book(&result.book_dir, &broken);
    let smil = fs::read_to_string(broken.join("ch001.smil")).unwrap();
    let clip_start = smil.find("clip-end=\"").unwrap();
    let val_start = clip_start + "clip-end=\"".len();
    let val_end = smil[val_start..].find('"').unwrap() + val_start;
    let wrong = smil[..val_start].to_string() + "npt=99.000s" + &smil[val_end..];
    fs::write(broken.join("ch001.smil"), wrong).unwrap();
    let report = validate_daisy_dir(&broken).unwrap();
    assert!(!report.is_valid());
    assert!(report.issue_text().contains("langer dan de audioduur"), "{:?}", report.error_messages());

    // 5. Ontbrekend audiobestand.
    let broken = tmp.path().join("geen-audio");
    copy_book(&result.book_dir, &broken);
    fs::remove_file(broken.join("ch001.mp3")).unwrap();
    let report = validate_daisy_dir(&broken).unwrap();
    assert!(!report.is_valid());
    assert!(report.issue_text().contains("bestaat niet"), "{:?}", report.error_messages());

    // 6. Niet-welgevormde XML.
    let broken = tmp.path().join("kapot-xml");
    copy_book(&result.book_dir, &broken);
    fs::write(broken.join("ncc.html"), "<html><body>").unwrap();
    let report = validate_daisy_dir(&broken).unwrap();
    assert!(!report.is_valid());
    assert!(report.issue_text().contains("niet welgevormd"), "{:?}", report.error_messages());

    // 7. Verwijderde verplichte metadata.
    let broken = tmp.path().join("geen-titel");
    copy_book(&result.book_dir, &broken);
    replace_once(&broken.join("ncc.html"), "<meta name=\"dc:title\" content=\"Validatieboek\" />", "");
    // Verwijder ook de titeltekst niet; alleen het metadataveld ontbreekt.
    let report = validate_daisy_dir(&broken).unwrap();
    assert!(!report.is_valid());
    assert!(report.issue_text().contains("dc:title"), "{:?}", report.error_messages());
}

trait ReportText {
    fn issue_text(&self) -> String;
}
impl ReportText for daisyfier_core::ValidationReport {
    fn issue_text(&self) -> String {
        self.error_messages().join("\n")
    }
}

#[test]
fn unicode_and_xml_special_titles() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("toon.wav");
    gen_wav(&src, 1.2, 440);
    let out = tmp.path().join("uit");
    let mut plan = plan_with(&[src], &out, AudioPreset::Speech, false);
    plan.metadata.title = "Café déjà vu — 日本語 🎧 & <Zo>!".to_string();
    plan.metadata.creator = Some("Zoë & Co <test>".to_string());
    plan.sections[0].title = "Hoofdstuk \"één\" & <twee>".to_string();
    let (result, _) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
    let name = result.book_dir.file_name().unwrap().to_string_lossy().to_string();
    assert!(name.starts_with("cafe-deja-vu"), "onverwachte slug: {name}");
    assert!(name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'));
    assert_valid(&result.book_dir);
    let ncc = fs::read_to_string(result.book_dir.join("ncc.html")).unwrap();
    assert!(ncc.contains("Café déjà vu — 日本語 🎧 &amp; &lt;Zo&gt;!"));
    assert!(ncc.contains("Zoë &amp; Co &lt;test&gt;"));
    assert!(ncc.contains("Hoofdstuk &quot;één&quot; &amp; &lt;twee&gt;"));
    let ch1 = fs::read_to_string(result.book_dir.join("ch001.smil")).unwrap();
    assert!(ch1.contains("<title>Hoofdstuk &quot;één&quot; &amp; &lt;twee&gt;</title>"));
}

#[test]
fn playlist_and_directory_collection() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("muziek");
    fs::create_dir_all(root.join("sub")).unwrap();
    for rel in ["2 - Twee.wav", "10 - Tien.wav", "sub/1 - Een.wav", ".verborgen.wav"] {
        fs::write(root.join(rel), b"x").unwrap();
    }
    fs::write(root.join("notitie.txt"), b"x").unwrap();
    let m3u = root.join("lijst.m3u");
    fs::write(&m3u, "\u{feff}#EXTM3U\n#EXTINF:1,Twee\n2 - Twee.wav\nsub/1 - Een.wav\n\n").unwrap();

    let found = daisyfier_core::collect_inputs(&[root.clone()]).unwrap();
    let names: Vec<String> = found
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    assert_eq!(names, vec!["1 - Een.wav", "2 - Twee.wav", "10 - Tien.wav"]);

    // Playlist plus map: deduplicatie en natuurlijke sortering.
    let found = daisyfier_core::collect_inputs(&[m3u.clone(), root.clone()]).unwrap();
    let names: Vec<String> = found
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    assert_eq!(names, vec!["1 - Een.wav", "2 - Twee.wav", "10 - Tien.wav"]);

    // Onbestaand bestand in playlist geeft duidelijke fout.
    let bad_m3u = root.join("stuk.m3u");
    fs::write(&bad_m3u, "bestaat-niet.wav\n").unwrap();
    let err = daisyfier_core::collect_inputs(&[bad_m3u]).unwrap_err();
    assert!(matches!(err, CoreError::NotFound { .. }));

    // Lege map.
    let leeg = tmp.path().join("leeg");
    fs::create_dir_all(&leeg).unwrap();
    assert!(matches!(
        daisyfier_core::collect_inputs(&[leeg]),
        Err(CoreError::InvalidPlan(_))
    ));
}

#[test]
fn long_book_with_thirty_chapters() {
    require_ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src_dir = tmp.path().join("lang");
    fs::create_dir_all(&src_dir).unwrap();
    let base = tmp.path().join("basis.wav");
    gen_wav(&base, 1.2, 440);
    for i in 1..=30 {
        let name = format!("{i:02} - Hoofdstuk {i:02}.wav");
        fs::copy(&base, src_dir.join(name)).unwrap();
    }
    let out = tmp.path().join("uit");
    let mut plan = plan_with(&[src_dir], &out, AudioPreset::Speech, false);
    assert_eq!(plan.sections.len(), 30);
    assert_eq!(plan.sections[0].title, "Hoofdstuk 01");
    assert_eq!(plan.sections[29].title, "Hoofdstuk 30");
    plan.metadata.title = "Lang Boek".to_string();
    let (result, _) = write_with_events(&plan, ExistingOutputPolicy::UniqueName);
    assert_eq!(result.book_dir.file_name().unwrap(), "lang-boek");
    assert_eq!(result.section_count, 30);
    assert_eq!(file_names(&result.book_dir).len(), 63);
    assert!(result.book_dir.join("ch030.mp3").is_file());
    assert!(result.book_dir.join("ch030.smil").is_file());
    assert_valid(&result.book_dir);
    let ncc = fs::read_to_string(result.book_dir.join("ncc.html")).unwrap();
    assert!(ncc.contains("<meta name=\"ncc:files\" content=\"63\" />"));
    assert!(ncc.contains("<meta name=\"ncc:tocItems\" content=\"31\" />"));
    assert!(ncc.contains("id=\"sec-030\""));
    assert!(ncc.contains("ch030.smil#par-030"));
}
