//! Invoerverzameling, metadata-extractie en hoofdstukindeling.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::error::{CoreError, Result};
use crate::model::{
    AudioPreset, BookMetadata, BookPlan, CancelToken, OutputOptions, Phase, ProgressEvent, Section,
    Tools,
};
use crate::probe::{probe_file, MediaInfo};
use crate::util::{clean_title_from_filename, natural_cmp, sort_paths_natural};

/// Bestandsextensies die bij het scannen van mappen als audio worden meegenomen.
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "mp2", "mpga", "mp4", "m4a", "m4b", "m4p", "aac", "flac", "ogg", "oga", "opus", "wav",
    "wave", "wma", "mkv", "webm", "aif", "aiff", "aifc", "alac", "ape", "wv", "mka", "amr",
    "ac3", "dts", "caf", "3gp", "aax", "aa", "pya",
];

const PLAYLIST_EXTENSIONS: &[&str] = &["m3u", "m3u8"];

/// Minimale duur van een sectie; kortere secties worden samengevoegd.
pub const MIN_SECTION_SECONDS: f64 = 1.0;

/// Opties voor het opstellen van een boekplan.
#[derive(Debug, Clone)]
pub struct PlanOptions {
    pub preset: AudioPreset,
    pub output_dir: PathBuf,
    pub create_zip: bool,
    /// Standaardtaal als er geen taaltag is (standaard "nl").
    pub default_language: String,
    /// Vaste datum (JJJJ-MM-DD) voor deterministische tests; anders vandaag.
    pub today: Option<String>,
}

impl Default for PlanOptions {
    fn default() -> Self {
        PlanOptions {
            preset: AudioPreset::Speech,
            output_dir: PathBuf::from("."),
            create_zip: false,
            default_language: "nl".to_string(),
            today: None,
        }
    }
}

fn extension_lower(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn is_audio_extension(path: &Path) -> bool {
    let ext = extension_lower(path);
    AUDIO_EXTENSIONS.contains(&ext.as_str())
}

pub fn is_playlist_extension(path: &Path) -> bool {
    let ext = extension_lower(path);
    PLAYLIST_EXTENSIONS.contains(&ext.as_str())
}

/// Verzamelt invoerbestanden uit bestanden, mappen en m3u-playlists.
///
/// - Mappen worden (ook in submappen) doorzocht op audio-extensies; verborgen
///   bestanden en mappen worden overgeslagen.
/// - `.m3u`/`.m3u8`-playlists worden gelezen; relatieve paden zijn relatief aan
///   de playlist.
/// - Dubbele bestanden worden verwijderd.
/// - Het resultaat wordt natuurlijk gesorteerd op bestandsnaam.
pub fn collect_inputs(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    let push_unique = |path: PathBuf, found: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>| {
        let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if seen.insert(key) {
            found.push(path);
        }
    };

    for input in paths {
        if !input.exists() {
            return Err(CoreError::NotFound {
                path: input.clone(),
            });
        }
        if input.is_dir() {
            let mut dir_files = Vec::new();
            let walker = WalkDir::new(input).follow_links(false).into_iter();
            for entry in walker.filter_entry(|e| {
                !e.file_name()
                    .to_string_lossy()
                    .starts_with('.')
            }) {
                let entry = match entry {
                    Ok(e) => e,
                    Err(e) => {
                        return Err(CoreError::io(
                            format!("doorzoeken van map '{}'", input.display()),
                            e.into(),
                        ))
                    }
                };
                if entry.file_type().is_file() && is_audio_extension(entry.path()) {
                    dir_files.push(entry.into_path());
                }
            }
            sort_paths_natural(&mut dir_files);
            for file in dir_files {
                push_unique(file, &mut found, &mut seen);
            }
        } else if is_playlist_extension(input) {
            for file in parse_playlist(input)? {
                push_unique(file, &mut found, &mut seen);
            }
        } else {
            push_unique(input.clone(), &mut found, &mut seen);
        }
    }

    if found.is_empty() {
        return Err(CoreError::InvalidPlan(
            "geen invoerbestanden gevonden".to_string(),
        ));
    }
    sort_paths_natural(&mut found);
    Ok(found)
}

fn parse_playlist(playlist: &Path) -> Result<Vec<PathBuf>> {
    let text = std::fs::read_to_string(playlist).map_err(|e| {
        CoreError::io(
            format!("lezen van playlist '{}'", playlist.display()),
            e,
        )
    })?;
    let base = playlist.parent().unwrap_or_else(|| Path::new("."));
    let mut out = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cleaned = line.trim_matches('"');
        if cleaned.starts_with("http://")
            || cleaned.starts_with("https://")
            || cleaned.starts_with("rtsp://")
        {
            return Err(CoreError::UnsupportedInput {
                path: playlist.to_path_buf(),
                reason: format!("playlist-URL's worden niet ondersteund: {cleaned}"),
            });
        }
        let candidate = PathBuf::from(cleaned);
        let resolved = if candidate.is_absolute() {
            candidate
        } else {
            base.join(candidate)
        };
        if !resolved.exists() {
            return Err(CoreError::NotFound { path: resolved });
        }
        out.push(resolved);
    }
    Ok(out)
}

fn parse_track_number(raw: &str) -> Option<u32> {
    let first = raw.trim().split('/').next()?.trim();
    let number: u32 = first.parse().ok()?;
    if number > 0 {
        Some(number)
    } else {
        None
    }
}

fn track_from_info(info: &MediaInfo) -> Option<u32> {
    ["track", "tracknumber", "track_number"]
        .iter()
        .find_map(|key| info.tag(key).and_then(parse_track_number))
}

fn info_title(info: &MediaInfo) -> Option<String> {
    info.tag("title")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Sorteert geanalyseerde bestanden: op tracknummer als alle bestanden een
/// bruikbaar, uniek tracknummer hebben; anders natuurlijk op bestandsnaam.
fn sort_infos(infos: &mut [MediaInfo]) {
    let tracks: Vec<Option<u32>> = infos.iter().map(track_from_info).collect();
    let all_tracks = !infos.is_empty() && tracks.iter().all(|t| t.is_some());
    if all_tracks {
        let unique: HashSet<u32> = tracks.iter().flatten().copied().collect();
        if unique.len() == tracks.len() {
            infos.sort_by(|a, b| {
                let ta = track_from_info(a).unwrap_or(u32::MAX);
                let tb = track_from_info(b).unwrap_or(u32::MAX);
                ta.cmp(&tb).then_with(|| {
                    natural_cmp(
                        &a.path.file_name().unwrap_or_default().to_string_lossy(),
                        &b.path.file_name().unwrap_or_default().to_string_lossy(),
                    )
                })
            });
            return;
        }
    }
    infos.sort_by(|a, b| {
        let an = a.path.file_name().unwrap_or_default().to_string_lossy();
        let bn = b.path.file_name().unwrap_or_default().to_string_lossy();
        natural_cmp(&an, &bn).then_with(|| a.path.cmp(&b.path))
    });
}

fn first_tag(infos: &[MediaInfo], keys: &[&str]) -> Option<String> {
    for key in keys {
        for info in infos {
            if let Some(value) = info.tag(key) {
                let trimmed = value.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

/// Normaliseert een datum- of jaartag naar JJJJ-MM-DD.
fn normalize_tag_date(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 8 {
        let year = &digits[0..4];
        let month = &digits[4..6];
        let day = &digits[6..8];
        if let (Ok(y), Ok(m), Ok(d)) = (
            year.parse::<u32>(),
            month.parse::<u32>(),
            day.parse::<u32>(),
        ) {
            if (1000..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
                return Some(format!("{y:04}-{m:02}-{d:02}"));
            }
        }
    }
    if digits.len() >= 4 {
        if let Ok(year) = digits[0..4].parse::<u32>() {
            if (1000..=9999).contains(&year) {
                return Some(format!("{year:04}-01-01"));
            }
        }
    }
    None
}

fn build_metadata(infos: &[MediaInfo], options: &PlanOptions) -> BookMetadata {
    let first = &infos[0];
    let fallback_title = clean_title_from_filename(&first.path);
    // Bij één bestand is de titeltag de boektitel; bij meerdere bestanden is
    // het album (indien aanwezig) de boektitel en anders de titel van het
    // eerste bestand.
    let title_keys: &[&str] = if infos.len() > 1 {
        &["album", "title"]
    } else {
        &["title", "album"]
    };
    let title = first_tag(infos, title_keys).unwrap_or(fallback_title);

    let creator = first_tag(
        infos,
        &["album_artist", "albumartist", "artist", "author", "composer"],
    );
    let narrator = first_tag(infos, &["narrator", "reader", "voiced_by"]);
    let language = first_tag(infos, &["language"])
        .unwrap_or_else(|| options.default_language.trim().to_string());
    let language = if language.is_empty() {
        "nl".to_string()
    } else {
        language
    };
    let publisher = first_tag(infos, &["publisher", "label", "organization"])
        .unwrap_or_else(|| "Onbekend".to_string());
    let date = first_tag(infos, &["date", "year", "originaldate", "original_year"])
        .and_then(|d| normalize_tag_date(&d))
        .or_else(|| options.today.clone())
        .unwrap_or_else(|| chrono::Local::now().date_naive().format("%Y-%m-%d").to_string());
    let identifier = first_tag(infos, &["identifier"])
        .unwrap_or_else(|| format!("urn:uuid:{}", uuid::Uuid::new_v4()));
    let description = first_tag(infos, &["description", "comment", "summary", "long_description"]);
    let subject = first_tag(infos, &["genre", "subject"]);
    let rights = first_tag(infos, &["rights", "copyright", "license"]);
    let source = first_tag(infos, &["source", "isbn"]);

    BookMetadata {
        title,
        creator,
        narrator,
        language,
        publisher,
        date,
        identifier,
        description,
        subject,
        rights,
        source,
    }
}

fn sections_from_chapters(info: &MediaInfo) -> Option<Vec<Section>> {
    let duration = info.duration;
    if !(duration.is_finite() && duration > 0.0) {
        return None;
    }
    let mut chapters: Vec<(f64, String)> = Vec::new();
    for chapter in &info.chapters {
        if !chapter.start.is_finite() || chapter.end.is_finite() && chapter.end <= 0.0 {
            continue;
        }
        let start = chapter.start.max(0.0);
        if start >= duration {
            continue;
        }
        let title = chapter.title.trim().to_string();
        if let Some((last_start, last_title)) = chapters.last_mut() {
            if (start - *last_start).abs() < 0.0005 {
                // Dubbele starttijd: gebruik de eerste niet-lege titel.
                if last_title.is_empty() && !title.is_empty() {
                    *last_title = title;
                }
                continue;
            }
        }
        chapters.push((start, title));
    }
    if chapters.is_empty() {
        return None;
    }
    chapters.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Ruwe segmenten: elk hoofdstuk loopt tot de start van het volgende
    // (of het einde van het bestand). Daarmee worden gaten en overlappen
    // opgevuld en is alle audio gedekt.
    let mut raw: Vec<(f64, f64, String)> = Vec::new();
    for (i, (start, title)) in chapters.iter().enumerate() {
        let seg_start = if i == 0 { 0.0 } else { *start };
        let seg_end = chapters
            .get(i + 1)
            .map(|(next, _)| *next)
            .unwrap_or(duration)
            .min(duration);
        if seg_end - seg_start > 1e-6 {
            raw.push((seg_start, seg_end, title.clone()));
        }
    }
    if raw.is_empty() {
        return None;
    }

    // Voeg zeer korte secties samen met de buur, zodat er geen flinters ontstaan.
    let mut merged: Vec<(f64, f64, String)> = Vec::new();
    for (start, end, title) in raw {
        let dur = end - start;
        if let Some(last) = merged.last_mut() {
            let last_dur = last.1 - last.0;
            if dur < MIN_SECTION_SECONDS {
                last.1 = end;
                continue;
            }
            if last_dur < MIN_SECTION_SECONDS {
                last.1 = end;
                if !title.is_empty() {
                    last.2 = title;
                }
                continue;
            }
        }
        merged.push((start, end, title));
    }
    while merged.len() > 1 {
        let last = merged.last().unwrap();
        if last.1 - last.0 < MIN_SECTION_SECONDS {
            let popped = merged.pop().unwrap();
            merged.last_mut().unwrap().1 = popped.1;
        } else {
            break;
        }
    }
    if merged.is_empty() {
        return None;
    }
    merged[0].0 = 0.0;
    merged.last_mut().unwrap().1 = duration;

    let mut sections = Vec::with_capacity(merged.len());
    let track = track_from_info(info);
    for (i, (start, end, title)) in merged.into_iter().enumerate() {
        let effective_title = if title.is_empty() {
            format!("Hoofdstuk {}", i + 1)
        } else {
            title
        };
        let mut section = Section::new(effective_title, info.path.clone(), start, end - start);
        section.track = track;
        sections.push(section);
    }
    Some(sections)
}

fn sections_for_info(info: &MediaInfo) -> Vec<Section> {
    let fallback_title = info_title(info).unwrap_or_else(|| clean_title_from_filename(&info.path));
    if let Some(sections) = sections_from_chapters(info) {
        return sections;
    }
    let mut section = Section::new(
        fallback_title,
        info.path.clone(),
        0.0,
        info.duration.max(0.0),
    );
    section.track = track_from_info(info);
    vec![section]
}

/// Stelt een boekplan op uit invoerpaden (bestanden, mappen en playlists).
pub fn plan_book(inputs: &[PathBuf], options: &PlanOptions, tools: &Tools) -> Result<BookPlan> {
    let cancel = CancelToken::new();
    plan_book_with_progress(inputs, options, tools, &|_| {}, &cancel)
}

/// Als [`plan_book`], met voortgangsmeldingen en annulering tijdens de analyse.
pub fn plan_book_with_progress(
    inputs: &[PathBuf],
    options: &PlanOptions,
    tools: &Tools,
    progress: &dyn Fn(ProgressEvent),
    cancel: &CancelToken,
) -> Result<BookPlan> {
    let _ = options.preset.spec()?;
    if inputs.is_empty() {
        return Err(CoreError::InvalidPlan(
            "voeg minstens één audiobestand toe".to_string(),
        ));
    }
    let files = collect_inputs(inputs)?;
    let count = files.len();
    let mut infos = Vec::with_capacity(count);
    for (i, file) in files.iter().enumerate() {
        cancel.check()?;
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| file.display().to_string());
        progress(
            ProgressEvent::new(
                Phase::Analysing,
                (i as f32) / (count as f32),
                format!("Analyseren van bestand {}/{}: {}", i + 1, count, name),
            )
            .with_sections(i + 1, count),
        );
        let info = probe_file(file, tools)?;
        infos.push(info);
    }
    cancel.check()?;
    progress(
        ProgressEvent::new(Phase::Analysing, 1.0, "Analyse voltooid.")
            .with_sections(count, count),
    );

    sort_infos(&mut infos);
    let metadata = build_metadata(&infos, options);
    let mut sections = Vec::new();
    for info in &infos {
        sections.extend(sections_for_info(info));
    }
    if sections.is_empty() {
        return Err(CoreError::InvalidPlan(
            "er konden geen secties uit de invoer worden gemaakt".to_string(),
        ));
    }

    Ok(BookPlan {
        metadata,
        sections,
        preset: options.preset.clone(),
        output: OutputOptions {
            output_dir: options.output_dir.clone(),
            create_zip: options.create_zip,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::Chapter;
    use std::collections::BTreeMap;

    fn info(path: &str, duration: f64, tags: &[(&str, &str)], chapters: Vec<Chapter>) -> MediaInfo {
        MediaInfo {
            path: PathBuf::from(path),
            duration,
            format_name: "mp3".to_string(),
            audio_streams: 1,
            has_video: false,
            tags: tags
                .iter()
                .map(|(k, v)| (k.to_lowercase(), v.to_string()))
                .collect::<BTreeMap<_, _>>(),
            chapters,
        }
    }

    #[test]
    fn natural_sort_without_tracks() {
        let mut infos = vec![
            info("/b/10 - tien.mp3", 2.0, &[], vec![]),
            info("/b/2 - twee.mp3", 2.0, &[], vec![]),
            info("/b/1 - een.mp3", 2.0, &[], vec![]),
        ];
        sort_infos(&mut infos);
        let names: Vec<_> = infos
            .iter()
            .map(|i| i.path.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["1 - een.mp3", "2 - twee.mp3", "10 - tien.mp3"]);
    }

    #[test]
    fn track_tags_override_names() {
        let mut infos = vec![
            info("/b/a.mp3", 2.0, &[("track", "3/10")], vec![]),
            info("/b/b.mp3", 2.0, &[("TRACK", "1/10")], vec![]),
            info("/b/c.mp3", 2.0, &[("tracknumber", "2")], vec![]),
        ];
        sort_infos(&mut infos);
        let names: Vec<_> = infos
            .iter()
            .map(|i| i.path.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["b.mp3", "c.mp3", "a.mp3"]);
    }

    #[test]
    fn duplicate_tracks_fall_back_to_natural() {
        let mut infos = vec![
            info("/b/10.mp3", 2.0, &[("track", "1")], vec![]),
            info("/b/2.mp3", 2.0, &[("track", "1")], vec![]),
        ];
        sort_infos(&mut infos);
        assert_eq!(infos[0].path, PathBuf::from("/b/2.mp3"));
        assert_eq!(infos[1].path, PathBuf::from("/b/10.mp3"));
    }

    #[test]
    fn chapters_fill_gaps_and_edges() {
        let media = info(
            "/b/book.m4b",
            20.0,
            &[],
            vec![
                Chapter { start: 2.0, end: 6.0, title: "Eerste".into() },
                Chapter { start: 8.0, end: 12.0, title: "Tweede".into() },
                Chapter { start: 15.0, end: 18.0, title: "Derde".into() },
            ],
        );
        let sections = sections_for_info(&media);
        assert_eq!(sections.len(), 3);
        assert_eq!(sections[0].start, 0.0);
        assert_eq!(sections[0].duration, 8.0);
        assert_eq!(sections[1].start, 8.0);
        assert_eq!(sections[1].duration, 7.0);
        assert_eq!(sections[2].start, 15.0);
        assert_eq!(sections[2].duration, 5.0);
        assert_eq!(sections[2].end(), 20.0);
        assert_eq!(sections[0].title, "Eerste");
    }

    #[test]
    fn chapters_merge_tiny_sections_and_clamp() {
        let media = info(
            "/b/book.m4b",
            10.0,
            &[],
            vec![
                Chapter { start: -3.0, end: 0.3, title: "Kort".into() },
                Chapter { start: 0.3, end: 4.0, title: "Lang".into() },
                Chapter { start: 4.0, end: 4.4, title: "Flinter".into() },
                Chapter { start: 4.4, end: 9.0, title: "Slot".into() },
                Chapter { start: 50.0, end: 60.0, title: "Voorbij einde".into() },
            ],
        );
        let sections = sections_for_info(&media);
        assert!(sections.len() >= 2);
        assert_eq!(sections[0].start, 0.0);
        assert_eq!(sections[0].title, "Lang");
        assert_eq!(sections.last().unwrap().end(), 10.0);
        let total: f64 = sections.iter().map(|s| s.duration).sum();
        assert!((total - 10.0).abs() < 1e-9);
        for s in &sections {
            assert!(s.duration >= MIN_SECTION_SECONDS - 1e-9 || sections.len() == 1);
        }
    }

    #[test]
    fn empty_chapter_titles_get_fallback() {
        let media = info(
            "/b/book.mp3",
            12.0,
            &[],
            vec![
                Chapter { start: 0.0, end: 6.0, title: "".into() },
                Chapter { start: 6.0, end: 12.0, title: "  ".into() },
            ],
        );
        let sections = sections_for_info(&media);
        assert_eq!(sections[0].title, "Hoofdstuk 1");
        assert_eq!(sections[1].title, "Hoofdstuk 2");
    }

    #[test]
    fn metadata_mapping_and_defaults() {
        let infos = vec![
            info(
                "/b/01.mp3",
                5.0,
                &[
                    ("TITLE", "Track titel"),
                    ("album", "Het Grote Boek"),
                    ("ARTIST", "A. Schrijver"),
                    ("album_artist", "Album Artiest"),
                    ("Narrator", "N. Lezer"),
                    ("language", "nl"),
                    ("DATE", "2021-05-04"),
                    ("publisher", "Uitgeverij X"),
                    ("genre", "Roman"),
                    ("description", "Een beschrijving"),
                    ("copyright", "(c) 2021"),
                    ("isbn", "9780123456789"),
                    ("identifier", "id-123"),
                ],
                vec![],
            ),
            info("/b/02.mp3", 5.0, &[("title", "Tweede")], vec![]),
        ];
        let opts = PlanOptions {
            today: Some("2025-01-02".into()),
            ..Default::default()
        };
        let md = build_metadata(&infos, &opts);
        assert_eq!(md.title, "Het Grote Boek");
        assert_eq!(md.creator.as_deref(), Some("Album Artiest"));
        assert_eq!(md.narrator.as_deref(), Some("N. Lezer"));
        assert_eq!(md.language, "nl");
        assert_eq!(md.publisher, "Uitgeverij X");
        assert_eq!(md.date, "2021-05-04");
        assert_eq!(md.identifier, "id-123");
        assert_eq!(md.subject.as_deref(), Some("Roman"));
        assert_eq!(md.rights.as_deref(), Some("(c) 2021"));
        assert_eq!(md.source.as_deref(), Some("9780123456789"));
        assert_eq!(md.description.as_deref(), Some("Een beschrijving"));
    }

    #[test]
    fn metadata_defaults() {
        let infos = vec![info("/b/Café verhaal.mp3", 5.0, &[("year", "2019")], vec![])];
        let opts = PlanOptions {
            today: Some("2025-01-02".into()),
            ..Default::default()
        };
        let md = build_metadata(&infos, &opts);
        assert_eq!(md.title, "Café verhaal");
        assert_eq!(md.creator, None);
        assert_eq!(md.language, "nl");
        assert_eq!(md.publisher, "Onbekend");
        assert_eq!(md.date, "2019-01-01");
        assert!(md.identifier.starts_with("urn:uuid:"));
    }

    #[test]
    fn metadata_single_prefers_title_and_falls_back_to_album() {
        let infos = vec![info(
            "/b/x.mp3",
            5.0,
            &[("title", "Titel"), ("album", "Boek"), ("artist", "Auteur")],
            vec![],
        )];
        let md = build_metadata(&infos, &PlanOptions::default());
        assert_eq!(md.title, "Titel");
        assert_eq!(md.creator.as_deref(), Some("Auteur"));

        let infos = vec![info("/b/x.mp3", 5.0, &[("album", "Boek")], vec![])];
        let md = build_metadata(&infos, &PlanOptions::default());
        assert_eq!(md.title, "Boek");
    }

    #[test]
    fn normalize_dates() {
        assert_eq!(normalize_tag_date("2020-03-04").as_deref(), Some("2020-03-04"));
        assert_eq!(normalize_tag_date("2020").as_deref(), Some("2020-01-01"));
        assert_eq!(normalize_tag_date("20200304").as_deref(), Some("2020-03-04"));
        assert_eq!(normalize_tag_date("onbekend"), None);
    }
}
