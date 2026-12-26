//! Qt/CXX-Qt-backend van Daisyfier.
//!
//! Alle zware analyse- en conversiewerk gebeurt in [`crate::worker`] op een
//! achtergrondthread. De QML-interface roept invokables aan en pollt periodiek
//! `pollEvents()`; gebeurtenissen worden daar op de Qt-hoofdthread verwerkt en
//! als QObject-properties met notify-signalen beschikbaar gesteld.

use std::path::PathBuf;
use std::pin::Pin;
use std::process::{Command, Stdio};

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList, QUrl};
use daisyfier_core::{
    check_tools, format_hms, slugify, AudioPreset, BookMetadata, BookPlan, CancelToken,
    ExistingOutputPolicy, OutputOptions, Phase, PlanOptions, ProgressEvent, Section, Tools,
    WriteResult,
};
use serde_json::json;

use crate::config::{self, AppConfig};
use crate::worker::{Worker, WorkerCommand, WorkerEvent};

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, title)]
        #[qproperty(QString, creator)]
        #[qproperty(QString, narrator)]
        #[qproperty(QString, language)]
        #[qproperty(QString, publisher)]
        #[qproperty(QString, date)]
        #[qproperty(QString, identifier)]
        #[qproperty(QString, description)]
        #[qproperty(QString, subject)]
        #[qproperty(QString, rights)]
        #[qproperty(QString, source)]
        #[qproperty(QString, sections_json, cxx_name = "sectionsJson")]
        #[qproperty(QString, files_json, cxx_name = "filesJson")]
        #[qproperty(i32, section_count, cxx_name = "sectionCount")]
        #[qproperty(bool, has_sections, cxx_name = "hasSections")]
        #[qproperty(QString, total_duration_text, cxx_name = "totalDurationText")]
        #[qproperty(QString, estimated_size_text, cxx_name = "estimatedSizeText")]
        #[qproperty(QString, slug_preview, cxx_name = "slugPreview")]
        #[qproperty(QString, destination_preview, cxx_name = "destinationPreview")]
        #[qproperty(QString, preset)]
        #[qproperty(i32, custom_channels, cxx_name = "customChannels")]
        #[qproperty(i32, custom_sample_rate, cxx_name = "customSampleRate")]
        #[qproperty(i32, custom_bitrate, cxx_name = "customBitrate")]
        #[qproperty(QString, output_dir, cxx_name = "outputDir")]
        #[qproperty(bool, create_zip, cxx_name = "createZip")]
        #[qproperty(QString, theme)]
        #[qproperty(bool, tools_ok, cxx_name = "toolsOk")]
        #[qproperty(QString, tools_message, cxx_name = "toolsMessage")]
        #[qproperty(QString, ffmpeg_version, cxx_name = "ffmpegVersion")]
        #[qproperty(bool, busy)]
        #[qproperty(bool, analyzing)]
        #[qproperty(bool, converting)]
        #[qproperty(QString, phase)]
        #[qproperty(QString, status_message, cxx_name = "statusMessage")]
        #[qproperty(f64, progress)]
        #[qproperty(QString, section_progress_text, cxx_name = "sectionProgressText")]
        #[qproperty(QString, log_text, cxx_name = "logText")]
        #[qproperty(QString, last_error, cxx_name = "lastError")]
        #[qproperty(bool, conflict_visible, cxx_name = "conflictVisible")]
        #[qproperty(QString, conflict_message, cxx_name = "conflictMessage")]
        #[qproperty(bool, has_result, cxx_name = "hasResult")]
        #[qproperty(QString, result_book_dir, cxx_name = "resultBookDir")]
        #[qproperty(QString, result_zip_path, cxx_name = "resultZipPath")]
        #[qproperty(QString, result_title, cxx_name = "resultTitle")]
        #[qproperty(QString, result_summary, cxx_name = "resultSummary")]
        #[qproperty(bool, smoke_test, cxx_name = "smokeTest")]
        #[qproperty(QString, smoke_input, cxx_name = "smokeInput")]
        #[qproperty(QString, smoke_output, cxx_name = "smokeOutput")]
        #[qproperty(QString, app_version, cxx_name = "appVersion")]
        type Backend = super::BackendRust;

        #[qinvokable]
        #[rust_name = "add_urls"]
        fn addUrls(self: Pin<&mut Backend>, urls: &QStringList);
        #[qinvokable]
        #[rust_name = "remove_section"]
        fn removeSection(self: Pin<&mut Backend>, index: i32);
        #[qinvokable]
        #[rust_name = "rename_section"]
        fn renameSection(self: Pin<&mut Backend>, index: i32, title: &QString);
        #[qinvokable]
        #[rust_name = "move_section"]
        fn moveSection(self: Pin<&mut Backend>, index: i32, delta: i32);
        #[qinvokable]
        #[rust_name = "clear_files"]
        fn clearFiles(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "new_book"]
        fn newBook(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "request_convert"]
        fn requestConvert(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "confirm_overwrite"]
        fn confirmOverwrite(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "confirm_unique"]
        fn confirmUnique(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "cancel_conflict"]
        fn cancelConflict(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "cancel_operation"]
        fn cancelOperation(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "recheck_tools"]
        fn recheckTools(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "open_folder"]
        fn openFolder(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "save_config"]
        fn saveConfig(self: &Backend);
        #[qinvokable]
        #[rust_name = "clear_error"]
        fn clearError(self: Pin<&mut Backend>);
        #[qinvokable]
        #[rust_name = "poll_events"]
        fn pollEvents(self: Pin<&mut Backend>);
    }
}

/// Rust-deel van het QObject; de Q_PROPERTY's zijn velden van deze struct.
pub struct BackendRust {
    // Metadata (gebonden in QML)
    title: QString,
    creator: QString,
    narrator: QString,
    language: QString,
    publisher: QString,
    date: QString,
    identifier: QString,
    description: QString,
    subject: QString,
    rights: QString,
    source: QString,

    // Weergave van secties/bestanden
    sections_json: QString,
    files_json: QString,
    section_count: i32,
    has_sections: bool,
    total_duration_text: QString,
    estimated_size_text: QString,
    slug_preview: QString,
    destination_preview: QString,

    // Uitvoerinstellingen
    preset: QString,
    custom_channels: i32,
    custom_sample_rate: i32,
    custom_bitrate: i32,
    output_dir: QString,
    create_zip: bool,
    theme: QString,

    // Tools
    tools_ok: bool,
    tools_message: QString,
    ffmpeg_version: QString,

    // Voortgang
    busy: bool,
    analyzing: bool,
    converting: bool,
    phase: QString,
    status_message: QString,
    progress: f64,
    section_progress_text: QString,
    log_text: QString,
    last_error: QString,
    conflict_visible: bool,
    conflict_message: QString,

    // Afronding
    has_result: bool,
    result_book_dir: QString,
    result_zip_path: QString,
    result_title: QString,
    result_summary: QString,

    // Rooktest / info
    smoke_test: bool,
    smoke_input: QString,
    smoke_output: QString,
    app_version: QString,

    // Interne toestand (geen Q_PROPERTY)
    sections: Vec<Section>,
    worker: Worker,
    job_id: u64,
    cancel_token: CancelToken,
    replace_metadata_on_analysis: bool,
    log_lines: Vec<String>,
    last_logged_phase: String,
    last_logged_section: usize,
    tools: Tools,
}

impl Default for BackendRust {
    fn default() -> Self {
        let cfg = config::load_config();
        let tools = Tools::default();
        let status = check_tools(&tools);
        let md = BookMetadata::default();
        let smoke_test = std::env::var("DAISYFIER_SMOKE_TEST")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let smoke_input = std::env::var("DAISYFIER_SMOKE_INPUT").unwrap_or_default();
        let smoke_output = std::env::var("DAISYFIER_SMOKE_OUTPUT").unwrap_or_default();
        let version = env!("CARGO_PKG_VERSION");
        let mut log_lines = vec![format!("Daisyfier {version} gestart.")];
        if !status.is_ok() {
            log_lines.push(status.details.clone());
        }
        let log_text = log_lines.join("\n");
        let ffmpeg_version = status.ffmpeg_version.clone().unwrap_or_default();
        let slug = slugify(&md.title);
        BackendRust {
            title: QString::from(&md.title),
            creator: QString::from(""),
            narrator: QString::from(""),
            language: QString::from(&md.language),
            publisher: QString::from(&md.publisher),
            date: QString::from(&md.date),
            identifier: QString::from(&md.identifier),
            description: QString::from(""),
            subject: QString::from(""),
            rights: QString::from(""),
            source: QString::from(""),
            sections_json: QString::from("[]"),
            files_json: QString::from("[]"),
            section_count: 0,
            has_sections: false,
            total_duration_text: QString::from("00:00:00"),
            estimated_size_text: QString::from("—"),
            slug_preview: QString::from(&slug),
            destination_preview: QString::from(""),
            preset: QString::from(&cfg.preset),
            custom_channels: cfg.custom_channels as i32,
            custom_sample_rate: cfg.custom_sample_rate as i32,
            custom_bitrate: cfg.custom_bitrate as i32,
            output_dir: QString::from(&cfg.output_dir),
            create_zip: cfg.create_zip,
            theme: QString::from(&cfg.theme),
            tools_ok: status.is_ok(),
            tools_message: QString::from(&status.details),
            ffmpeg_version: QString::from(&ffmpeg_version),
            busy: false,
            analyzing: false,
            converting: false,
            phase: QString::from("Gereed"),
            status_message: QString::from("Voeg audiobestanden of een map toe om te beginnen."),
            progress: 0.0,
            section_progress_text: QString::from(""),
            log_text: QString::from(&log_text),
            last_error: QString::from(""),
            conflict_visible: false,
            conflict_message: QString::from(""),
            has_result: false,
            result_book_dir: QString::from(""),
            result_zip_path: QString::from(""),
            result_title: QString::from(""),
            result_summary: QString::from(""),
            smoke_test,
            smoke_input: QString::from(&smoke_input),
            smoke_output: QString::from(&smoke_output),
            app_version: QString::from(&format!("Daisyfier {version}")),
            sections: Vec::new(),
            worker: Worker::spawn(),
            job_id: 0,
            cancel_token: CancelToken::new(),
            replace_metadata_on_analysis: false,
            log_lines,
            last_logged_phase: String::new(),
            last_logged_section: 0,
            tools,
        }
    }
}

// ---------------------------------------------------------------------------
// Pure hulpfuncties
// ---------------------------------------------------------------------------

fn qs(value: &QString) -> String {
    String::from(value)
}

fn optional_nonempty(value: String) -> Option<String> {
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn expand_tilde(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed == "~" {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home);
        }
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(trimmed)
}

fn format_size(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= MIB {
        format!("{:.1} MB", b / MIB).replace('.', ",")
    } else if b >= KIB {
        format!("{:.0} kB", b / KIB)
    } else {
        format!("{bytes} bytes")
    }
}

fn preset_from_props(key: &str, channels: i32, sample_rate: i32, bitrate: i32) -> AudioPreset {
    match key {
        "muziek" => AudioPreset::Music,
        "aangepast" => AudioPreset::Custom {
            channels: channels.clamp(1, 2) as u8,
            sample_rate: sample_rate.max(0) as u32,
            bitrate_kbps: bitrate.max(0) as u32,
        },
        _ => AudioPreset::Speech,
    }
}

fn file_name_of(path: &str) -> String {
    PathBuf::from(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

fn source_path_string(section: &Section) -> String {
    section.source.to_string_lossy().to_string()
}

fn url_to_path(value: &QString) -> Option<PathBuf> {
    let text = qs(value);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("file:") {
        let url = QUrl::from_user_input(value, &QString::default());
        url.to_local_file()
            .map(|p| PathBuf::from(String::from(&p)))
    } else {
        Some(expand_tilde(trimmed))
    }
}

// ---------------------------------------------------------------------------
// Methoden van het QObject
// ---------------------------------------------------------------------------

impl ffi::Backend {
    fn metadata_from_props(&self) -> BookMetadata {
        let nonempty = |v: &QString| optional_nonempty(qs(v));
        BookMetadata {
            title: qs(self.title()).trim().to_string(),
            creator: nonempty(self.creator()),
            narrator: nonempty(self.narrator()),
            language: qs(self.language()).trim().to_string(),
            publisher: qs(self.publisher()).trim().to_string(),
            date: qs(self.date()).trim().to_string(),
            identifier: qs(self.identifier()).trim().to_string(),
            description: nonempty(self.description()),
            subject: nonempty(self.subject()),
            rights: nonempty(self.rights()),
            source: nonempty(self.source()),
        }
    }

    fn set_metadata_props(mut self: Pin<&mut Self>, md: &BookMetadata) {
        self.as_mut().set_title(QString::from(&md.title));
        self.as_mut()
            .set_creator(QString::from(md.creator.as_deref().unwrap_or("")));
        self.as_mut()
            .set_narrator(QString::from(md.narrator.as_deref().unwrap_or("")));
        self.as_mut().set_language(QString::from(&md.language));
        self.as_mut().set_publisher(QString::from(&md.publisher));
        self.as_mut().set_date(QString::from(&md.date));
        self.as_mut().set_identifier(QString::from(&md.identifier));
        self.as_mut()
            .set_description(QString::from(md.description.as_deref().unwrap_or("")));
        self.as_mut()
            .set_subject(QString::from(md.subject.as_deref().unwrap_or("")));
        self.as_mut()
            .set_rights(QString::from(md.rights.as_deref().unwrap_or("")));
        self.as_mut()
            .set_source(QString::from(md.source.as_deref().unwrap_or("")));
    }

    fn preset_value(&self) -> AudioPreset {
        preset_from_props(
            &qs(self.preset()),
            *self.custom_channels(),
            *self.custom_sample_rate(),
            *self.custom_bitrate(),
        )
    }

    fn current_config(&self) -> AppConfig {
        AppConfig {
            output_dir: qs(self.output_dir()),
            preset: qs(self.preset()),
            custom_channels: (*self.custom_channels()).clamp(1, 2) as u8,
            custom_sample_rate: (*self.custom_sample_rate()).max(0) as u32,
            custom_bitrate: (*self.custom_bitrate()).clamp(16, 320) as u32,
            create_zip: (*self.create_zip()),
            theme: config::normalize_theme(&qs(self.theme())),
        }
    }

    fn log(mut self: Pin<&mut Self>, message: impl Into<String>) {
        let line = format!(
            "[{}] {}",
            chrono::Local::now().format("%H:%M:%S"),
            message.into()
        );
        {
            let mut me = self.as_mut().rust_mut();
            me.log_lines.push(line);
            if me.log_lines.len() > 600 {
                let excess = me.log_lines.len() - 600;
                me.log_lines.drain(0..excess);
            }
        }
        let text = self.log_lines.join("\n");
        self.as_mut().set_log_text(QString::from(text));
    }

    fn set_error(mut self: Pin<&mut Self>, message: impl Into<String>) {
        let message = message.into();
        self.as_mut().set_last_error(QString::from(&message));
        self.as_mut().log(format!("Fout: {message}"));
    }

    fn refresh_derived(mut self: Pin<&mut Self>) {
        let title = qs(self.title());
        let output_dir = qs(self.output_dir());
        let preset_key = qs(self.preset());
        let create_zip = *self.create_zip();
        let preset = preset_from_props(
            &preset_key,
            *self.custom_channels(),
            *self.custom_sample_rate(),
            *self.custom_bitrate(),
        );
        let sections = &self.sections;
        let total_seconds: f64 = sections.iter().map(|s| s.effective_duration()).sum();
        let section_count = sections.len();
        let total_duration_text = format_hms(total_seconds);
        let (estimated_size_text, slug, destination) = if section_count == 0 {
            let slug = slugify(&title);
            let destination = if output_dir.trim().is_empty() {
                "Geen doelmap gekozen".to_string()
            } else {
                let expanded = expand_tilde(&output_dir);
                let base = expanded.to_string_lossy().trim_end_matches('/').to_string();
                let book = format!("{base}/{slug}");
                if create_zip {
                    format!("{book}/ + {book}.zip")
                } else {
                    format!("{book}/")
                }
            };
            ("—".to_string(), slug, destination)
        } else {
            let audio_bytes: u64 = sections
                .iter()
                .map(|s| preset.estimate_mp3_bytes(s.duration))
                .sum();
            let overhead = 8 * 1024 + 512 * section_count as u64;
            let estimated = audio_bytes.saturating_add(overhead);
            let slug = slugify(&title);
            let destination = if output_dir.trim().is_empty() {
                "Geen doelmap gekozen".to_string()
            } else {
                let expanded = expand_tilde(&output_dir);
                let base = expanded.to_string_lossy().trim_end_matches('/').to_string();
                let book = format!("{base}/{slug}");
                if create_zip {
                    format!("{book}/ + {book}.zip")
                } else {
                    format!("{book}/")
                }
            };
            (
                format!("ca. {} MP3 + DAISY", format_size(estimated)),
                slug,
                destination,
            )
        };

        if qs(self.total_duration_text()) != total_duration_text {
            self.as_mut()
                .set_total_duration_text(QString::from(&total_duration_text));
        }
        if qs(self.estimated_size_text()) != estimated_size_text {
            self.as_mut()
                .set_estimated_size_text(QString::from(&estimated_size_text));
        }
        if qs(self.slug_preview()) != slug {
            self.as_mut().set_slug_preview(QString::from(&slug));
        }
        if qs(self.destination_preview()) != destination {
            self.as_mut()
                .set_destination_preview(QString::from(&destination));
        }
    }

    fn refresh_sections_properties(mut self: Pin<&mut Self>) {
        let sections = self.sections.clone();
        let section_values: Vec<serde_json::Value> = sections
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let path = source_path_string(s);
                json!({
                    "index": i,
                    "title": s.title,
                    "duration": (s.duration * 1000.0).round() / 1000.0,
                    "durationText": format_hms(s.duration),
                    "sourceName": file_name_of(&path),
                    "sourcePath": path,
                })
            })
            .collect();
        let sections_json = serde_json::Value::Array(section_values).to_string();

        // Bestandenlijst: unieke bronbestanden in volgorde van eerste voorkomen.
        struct FileEntry {
            path: String,
            name: String,
            count: usize,
            duration: f64,
        }
        let mut entries: Vec<FileEntry> = Vec::new();
        for section in &sections {
            let path = source_path_string(section);
            if let Some(entry) = entries.iter_mut().find(|e| e.path == path) {
                entry.count += 1;
                entry.duration += section.duration;
            } else {
                entries.push(FileEntry {
                    name: file_name_of(&path),
                    path,
                    count: 1,
                    duration: section.duration,
                });
            }
        }
        let file_values: Vec<serde_json::Value> = entries
            .iter()
            .map(|e| {
                json!({
                    "name": e.name,
                    "path": e.path,
                    "count": e.count,
                    "status": format!("{} sectie(s)", e.count),
                    "durationText": format_hms(e.duration),
                })
            })
            .collect();
        let files_json = serde_json::Value::Array(file_values).to_string();
        let count = sections.len() as i32;
        let has_sections = !sections.is_empty();

        self.as_mut().set_sections_json(QString::from(&sections_json));
        self.as_mut().set_files_json(QString::from(&files_json));
        self.as_mut().set_section_count(count);
        self.as_mut().set_has_sections(has_sections);
        self.as_mut().refresh_derived();
    }

    fn start_analysis(mut self: Pin<&mut Self>, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let job_id = {
            let mut me = self.as_mut().rust_mut();
            me.job_id += 1;
            me.job_id
        };
        let cancel = CancelToken::new();
        {
            let mut me = self.as_mut().rust_mut();
            me.cancel_token = cancel.clone();
            me.replace_metadata_on_analysis = me.sections.is_empty();
            me.last_logged_phase.clear();
            me.last_logged_section = 0;
        }
        let options = PlanOptions {
            preset: self.preset_value(),
            output_dir: expand_tilde(&qs(self.output_dir())),
            create_zip: (*self.create_zip()),
            default_language: "nl".to_string(),
            today: None,
        };
        self.as_mut().set_busy(true);
        self.as_mut().set_analyzing(true);
        self.as_mut().set_converting(false);
        self.as_mut().set_phase(QString::from("Analyseren"));
        self.as_mut()
            .set_status_message(QString::from("Bestanden analyseren..."));
        self.as_mut().set_progress(0.0);
        self.as_mut().set_section_progress_text(QString::from(""));
        self.as_mut().set_last_error(QString::from(""));
        self.as_mut().set_conflict_visible(false);
        self.as_mut().log(format!(
            "Analyse gestart voor {} pad(en).",
            paths.len()
        ));
        let command = WorkerCommand::Analyze {
            job_id,
            paths,
            options,
            tools: self.tools.clone(),
            cancel,
        };
        if !self.worker.send(command) {
            self.as_mut().set_busy(false);
            self.as_mut().set_analyzing(false);
            self.as_mut().set_phase(QString::from("Gereed"));
            self.as_mut().set_error("De achtergrondtaak kon niet worden gestart.");
        }
    }

    fn start_conversion(mut self: Pin<&mut Self>, policy: ExistingOutputPolicy) {
        if *self.busy() {
            return;
        }
        let preset = self.preset_value();
        if let Err(err) = preset.spec() {
            self.as_mut().set_error(err.to_string());
            return;
        }
        let metadata = self.metadata_from_props();
        let output_dir_raw = qs(self.output_dir());
        let plan = BookPlan {
            metadata,
            sections: self.sections.clone(),
            preset,
            output: OutputOptions {
                output_dir: expand_tilde(&output_dir_raw),
                create_zip: (*self.create_zip()),
            },
        };
        let _ = config::save_config(&self.current_config());

        let job_id = {
            let mut me = self.as_mut().rust_mut();
            me.job_id += 1;
            me.job_id
        };
        let cancel = CancelToken::new();
        {
            let mut me = self.as_mut().rust_mut();
            me.cancel_token = cancel.clone();
            me.last_logged_phase.clear();
            me.last_logged_section = 0;
        }
        self.as_mut().set_busy(true);
        self.as_mut().set_analyzing(false);
        self.as_mut().set_converting(true);
        self.as_mut().set_has_result(false);
        self.as_mut().set_last_error(QString::from(""));
        self.as_mut().set_conflict_visible(false);
        self.as_mut().set_conflict_message(QString::from(""));
        self.as_mut().set_phase(QString::from("Converteren"));
        self.as_mut()
            .set_status_message(QString::from("Conversie voorbereiden..."));
        self.as_mut().set_progress(0.0);
        self.as_mut().set_section_progress_text(QString::from(""));
        self.as_mut().set_result_book_dir(QString::from(""));
        self.as_mut().set_result_zip_path(QString::from(""));
        self.as_mut().set_result_title(QString::from(""));
        self.as_mut().set_result_summary(QString::from(""));
        self.as_mut().log(format!(
            "Conversie gestart: '{}' ({} secties, preset {}, {}).",
            plan.metadata.title,
            plan.sections.len(),
            plan.preset.name(),
            if plan.output.create_zip {
                "met ZIP"
            } else {
                "zonder ZIP"
            }
        ));
        if policy == ExistingOutputPolicy::Overwrite {
            self.as_mut().log("Bestaande uitvoer wordt overschreven.");
        }
        let command = WorkerCommand::Convert {
            job_id,
            plan,
            policy,
            tools: self.tools.clone(),
            cancel,
        };
        if !self.worker.send(command) {
            self.as_mut().set_busy(false);
            self.as_mut().set_converting(false);
            self.as_mut().set_phase(QString::from("Gereed"));
            self.as_mut().set_error("De achtergrondtaak kon niet worden gestart.");
        }
    }

    fn handle_progress(
        mut self: Pin<&mut Self>,
        job_id: u64,
        event: ProgressEvent,
        converting: bool,
    ) {
        if job_id != self.job_id {
            return;
        }
        self.as_mut()
            .set_phase(QString::from(event.phase.label()));
        self.as_mut()
            .set_status_message(QString::from(&event.message));
        self.as_mut().set_progress(event.fraction as f64);
        if event.section_count > 0 && event.section_index > 0 {
            let prefix = if converting { "Hoofdstuk" } else { "Bestand" };
            self.as_mut().set_section_progress_text(QString::from(&format!(
                "{prefix} {}/{}",
                event.section_index, event.section_count
            )));
        } else {
            self.as_mut().set_section_progress_text(QString::from(""));
        }

        let phase_label = event.phase.label().to_string();
        let phase_changed = self.last_logged_phase != phase_label;
        if phase_changed {
            self.as_mut().log(event.message.clone());
            self.as_mut().rust_mut().last_logged_phase = phase_label;
        }
        if converting && event.phase == Phase::Converting && event.section_index > 0 {
            let section_changed = self.last_logged_section != event.section_index;
            if section_changed {
                self.as_mut().log(event.message.clone());
                self.as_mut().rust_mut().last_logged_section = event.section_index;
            }
        }
    }

    fn finish_analysis(mut self: Pin<&mut Self>, job_id: u64, plan: BookPlan) {
        if job_id != self.job_id {
            return;
        }
        let replace_metadata = self.replace_metadata_on_analysis;
        let new_sections_count = plan.sections.len();
        let mut new_sources: Vec<String> = plan
            .sections
            .iter()
            .map(|s| source_path_string(s))
            .collect();
        new_sources.sort();
        new_sources.dedup();
        let new_files_count = new_sources.len();
        if replace_metadata {
            self.as_mut().set_metadata_props(&plan.metadata);
        }
        {
            let mut me = self.as_mut().rust_mut();
            me.sections.extend(plan.sections);
            me.replace_metadata_on_analysis = false;
        }
        let total = self.sections.len();
        self.as_mut().set_busy(false);
        self.as_mut().set_analyzing(false);
        self.as_mut().set_converting(false);
        self.as_mut().set_phase(QString::from("Gereed"));
        self.as_mut().set_progress(0.0);
        self.as_mut().set_section_progress_text(QString::from(""));
        self.as_mut()
            .set_status_message(QString::from(&format!(
                "Analyse voltooid: {new_files_count} bestand(en), {new_sections_count} sectie(s) toegevoegd (totaal {total})."
            )));
        self.as_mut().refresh_sections_properties();
        self.as_mut().log(format!(
            "Analyse voltooid: {new_files_count} bronbestand(en), {new_sections_count} sectie(s) toegevoegd; totaal {total} sectie(s)."
        ));
    }

    fn finish_conversion(mut self: Pin<&mut Self>, job_id: u64, result: WriteResult) {
        if job_id != self.job_id {
            return;
        }
        let zip_path = result
            .zip_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let book_dir = result.book_dir.to_string_lossy().to_string();
        let summary = format!(
            "{} hoofdstuk(ken) · duur {} · {} bytes ({})",
            result.section_count,
            format_hms(result.total_duration),
            result.total_bytes,
            format_size(result.total_bytes)
        );
        self.as_mut().set_busy(false);
        self.as_mut().set_analyzing(false);
        self.as_mut().set_converting(false);
        self.as_mut().set_progress(1.0);
        self.as_mut().set_phase(QString::from("Klaar"));
        self.as_mut()
            .set_status_message(QString::from("Boek succesvol gemaakt."));
        self.as_mut().set_section_progress_text(QString::from(""));
        self.as_mut().set_last_error(QString::from(""));
        self.as_mut().set_result_book_dir(QString::from(&book_dir));
        self.as_mut().set_result_zip_path(QString::from(&zip_path));
        self.as_mut().set_result_title(QString::from(&result.title));
        self.as_mut().set_result_summary(QString::from(&summary));
        self.as_mut().set_has_result(true);
        self.as_mut().log(format!("Boek gemaakt: {book_dir}"));
        if !zip_path.is_empty() {
            self.as_mut().log(format!("ZIP-archief gemaakt: {zip_path}"));
        }
        self.as_mut().log(summary);
    }

    // ---- Invokables ----

    pub fn add_urls(mut self: Pin<&mut Self>, urls: &QStringList) {
        if *self.busy() {
            self.as_mut().log("Wacht tot de huidige bewerking klaar is voordat je bestanden toevoegt.");
            return;
        }
        let mut paths = Vec::new();
        for url in urls.iter() {
            if let Some(path) = url_to_path(url) {
                paths.push(path);
            }
        }
        if paths.is_empty() {
            self.as_mut().set_error("Er zijn geen geldige bestanden of mappen geselecteerd.");
            return;
        }
        self.as_mut().set_last_error(QString::from(""));
        self.start_analysis(paths);
    }

    pub fn remove_section(mut self: Pin<&mut Self>, index: i32) {
        if *self.busy() {
            return;
        }
        let idx = index as usize;
        if index < 0 || idx >= self.sections.len() {
            return;
        }
        let removed = {
            let mut me = self.as_mut().rust_mut();
            me.sections.remove(idx)
        };
        self.as_mut().refresh_sections_properties();
        let count = self.sections.len();
        self.as_mut().set_status_message(QString::from(&format!(
            "Sectie '{}' verwijderd. Nog {count} sectie(s).",
            removed.title
        )));
        self.as_mut().log(format!("Sectie verwijderd: '{}'.", removed.title));
    }

    pub fn rename_section(mut self: Pin<&mut Self>, index: i32, title: &QString) {
        if *self.busy() {
            return;
        }
        let idx = index as usize;
        if index < 0 || idx >= self.sections.len() {
            return;
        }
        let raw = qs(title);
        let trimmed = raw.trim();
        let new_title = if trimmed.is_empty() {
            format!("Hoofdstuk {}", idx + 1)
        } else {
            trimmed.to_string()
        };
        {
            let mut me = self.as_mut().rust_mut();
            me.sections[idx].title = new_title;
        }
        self.as_mut().refresh_sections_properties();
    }

    pub fn move_section(mut self: Pin<&mut Self>, index: i32, delta: i32) {
        if *self.busy() || index < 0 {
            return;
        }
        let idx = index as usize;
        let target = index + delta;
        if target < 0 || target as usize >= self.sections.len() || target == index {
            return;
        }
        {
            let mut me = self.as_mut().rust_mut();
            me.sections.swap(idx, target as usize);
        }
        self.as_mut().refresh_sections_properties();
    }

    pub fn clear_files(mut self: Pin<&mut Self>) {
        if *self.busy() {
            self.as_mut().log("Bestanden wissen kan niet tijdens een lopende bewerking.");
            return;
        }
        self.as_mut().rust_mut().sections.clear();
        self.as_mut().set_last_error(QString::from(""));
        self.as_mut().set_has_result(false);
        self.as_mut()
            .set_status_message(QString::from("Bestanden gewist."));
        self.as_mut().refresh_sections_properties();
        self.as_mut().log("Alle bestanden en secties gewist.");
    }

    pub fn new_book(mut self: Pin<&mut Self>) {
        if *self.busy() {
            self.cancel_token.cancel();
            let mut me = self.as_mut().rust_mut();
            me.job_id += 1;
        }
        let md = BookMetadata::default();
        {
            let mut me = self.as_mut().rust_mut();
            me.sections.clear();
            me.replace_metadata_on_analysis = false;
            me.log_lines.clear();
            me.cancel_token = CancelToken::new();
            me.last_logged_phase.clear();
            me.last_logged_section = 0;
        }
        self.as_mut().set_metadata_props(&md);
        self.as_mut().set_busy(false);
        self.as_mut().set_analyzing(false);
        self.as_mut().set_converting(false);
        self.as_mut().set_phase(QString::from("Gereed"));
        self.as_mut()
            .set_status_message(QString::from("Voeg audiobestanden of een map toe om te beginnen."));
        self.as_mut().set_progress(0.0);
        self.as_mut().set_section_progress_text(QString::from(""));
        self.as_mut().set_last_error(QString::from(""));
        self.as_mut().set_conflict_visible(false);
        self.as_mut().set_conflict_message(QString::from(""));
        self.as_mut().set_has_result(false);
        self.as_mut().set_result_book_dir(QString::from(""));
        self.as_mut().set_result_zip_path(QString::from(""));
        self.as_mut().set_result_title(QString::from(""));
        self.as_mut().set_result_summary(QString::from(""));
        self.as_mut().refresh_sections_properties();
        self.as_mut().log("Nieuw boek gestart.");
    }

    pub fn request_convert(mut self: Pin<&mut Self>) {
        if *self.busy() {
            return;
        }
        if !(*self.tools_ok()) {
            self.as_mut().set_error(
                "ffmpeg en/of ffprobe zijn niet beschikbaar. Installeer ffmpeg met: sudo apt install ffmpeg",
            );
            return;
        }
        if self.sections.is_empty() {
            self.as_mut().set_error("Voeg eerst audiobestanden of een map toe.");
            return;
        }
        // Verplichte metagegevens controleren.
        let required = [
            ("Titel", qs(self.title())),
            ("Taal", qs(self.language())),
            ("Uitgever", qs(self.publisher())),
            ("Datum", qs(self.date())),
            ("Identifier", qs(self.identifier())),
        ];
        for (label, value) in required {
            if value.trim().is_empty() {
                self.as_mut().set_error(format!("Vul het verplichte veld '{label}' in."));
                return;
            }
        }
        let preset = self.preset_value();
        if let Err(err) = preset.spec() {
            self.as_mut().set_error(err.to_string());
            return;
        }
        let output_raw = qs(self.output_dir());
        if output_raw.trim().is_empty() {
            self.as_mut().set_error("Kies een doelmap voordat je gaat converteren.");
            return;
        }
        let output_dir = expand_tilde(&output_raw);
        if output_dir.exists() && !output_dir.is_dir() {
            self.as_mut().set_error(format!(
                "De doelmap '{}' is geen map.",
                output_dir.display()
            ));
            return;
        }
        self.as_mut().set_last_error(QString::from(""));
        let slug = slugify(&qs(self.title()));
        let book_path = output_dir.join(&slug);
        let zip_path = output_dir.join(format!("{slug}.zip"));
        let book_exists = book_path.exists();
        let zip_exists = *self.create_zip() && zip_path.exists();
        if book_exists || zip_exists {
            let mut existing = Vec::new();
            if book_exists {
                existing.push(format!("map '{}'", book_path.display()));
            }
            if zip_exists {
                existing.push(format!("ZIP-archief '{}'", zip_path.display()));
            }
            let message = format!(
                "De uitvoer bestaat al: {}. Wil je overschrijven of een unieke naam gebruiken?",
                existing.join(" en ")
            );
            self.as_mut().set_conflict_message(QString::from(&message));
            self.as_mut().set_conflict_visible(true);
            self.as_mut().log(format!("Bestaande uitvoer gevonden: {}", existing.join(", ")));
            return;
        }
        self.start_conversion(ExistingOutputPolicy::UniqueName);
    }

    pub fn confirm_overwrite(mut self: Pin<&mut Self>) {
        self.as_mut().set_conflict_visible(false);
        if *self.busy() {
            return;
        }
        self.as_mut().set_last_error(QString::from(""));
        self.start_conversion(ExistingOutputPolicy::Overwrite);
    }

    pub fn confirm_unique(mut self: Pin<&mut Self>) {
        self.as_mut().set_conflict_visible(false);
        if *self.busy() {
            return;
        }
        self.as_mut().set_last_error(QString::from(""));
        self.start_conversion(ExistingOutputPolicy::UniqueName);
    }

    pub fn cancel_conflict(mut self: Pin<&mut Self>) {
        self.as_mut().set_conflict_visible(false);
        self.as_mut()
            .set_status_message(QString::from("Conversie geannuleerd; er is niets overschreven."));
        self.as_mut().log("Conversie geannuleerd bij bestaande uitvoer.");
    }

    pub fn cancel_operation(mut self: Pin<&mut Self>) {
        if !(*self.busy()) {
            return;
        }
        self.cancel_token.cancel();
        self.as_mut()
            .set_status_message(QString::from("Bezig met annuleren..."));
        self.as_mut().log("Annuleren gevraagd; lopende taak en tijdelijke bestanden worden opgeruimd.");
    }

    pub fn recheck_tools(mut self: Pin<&mut Self>) {
        let status = check_tools(&self.tools);
        self.as_mut().set_tools_ok(status.is_ok());
        self.as_mut()
            .set_tools_message(QString::from(&status.details));
        self.as_mut().set_ffmpeg_version(QString::from(
            status.ffmpeg_version.as_deref().unwrap_or(""),
        ));
        self.as_mut().log(format!("Toolcontrole: {}", status.details));
        if !status.is_ok() {
            self.as_mut()
                .set_last_error(QString::from(&status.details));
        } else if !self.last_error().is_empty() {
            self.as_mut().set_last_error(QString::from(""));
        }
    }

    pub fn open_folder(mut self: Pin<&mut Self>) {
        let dir = qs(self.result_book_dir());
        if dir.is_empty() {
            self.as_mut().set_error("Er is nog geen boekmap om te openen.");
            return;
        }
        let path = PathBuf::from(&dir);
        if !path.is_dir() {
            self.as_mut().set_error(format!("De boekmap '{}' bestaat niet (meer).", path.display()));
            return;
        }
        match Command::new("xdg-open")
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => self.as_mut().log(format!("Map geopend: {}", path.display())),
            Err(err) => self.as_mut().set_error(format!(
                "Kon de map niet openen met xdg-open: {err}"
            )),
        }
    }

    pub fn save_config(&self) {
        if let Err(err) = config::save_config(&self.current_config()) {
            eprintln!("Daisyfier: kon configuratie niet opslaan: {err}");
        }
    }

    pub fn clear_error(mut self: Pin<&mut Self>) {
        self.as_mut().set_last_error(QString::from(""));
    }

    pub fn poll_events(mut self: Pin<&mut Self>) {
        let events = self.worker.drain_events();
        for event in events {
            match event {
                WorkerEvent::AnalysisProgress { job_id, event } => {
                    self.as_mut().handle_progress(job_id, event, false);
                }
                WorkerEvent::AnalysisFinished { job_id, plan } => {
                    self.as_mut().finish_analysis(job_id, plan);
                }
                WorkerEvent::AnalysisFailed {
                    job_id,
                    message,
                    cancelled,
                } => {
                    if job_id != self.job_id {
                        continue;
                    }
                    self.as_mut().set_busy(false);
                    self.as_mut().set_analyzing(false);
                    self.as_mut().set_converting(false);
                    self.as_mut().set_progress(0.0);
                    self.as_mut().set_section_progress_text(QString::from(""));
                    self.as_mut().set_phase(QString::from("Gereed"));
                    if cancelled {
                        self.as_mut()
                            .set_status_message(QString::from("Analyse geannuleerd."));
                        self.as_mut().log("Analyse geannuleerd; er zijn geen wijzigingen toegevoegd.");
                    } else {
                        self.as_mut()
                            .set_status_message(QString::from("Analyse mislukt."));
                        self.as_mut().set_error(format!("Analyse mislukt: {message}"));
                    }
                }
                WorkerEvent::ConversionProgress { job_id, event } => {
                    self.as_mut().handle_progress(job_id, event, true);
                }
                WorkerEvent::ConversionFinished { job_id, result } => {
                    self.as_mut().finish_conversion(job_id, result);
                }
                WorkerEvent::ConversionFailed {
                    job_id,
                    message,
                    cancelled,
                } => {
                    if job_id != self.job_id {
                        continue;
                    }
                    self.as_mut().set_busy(false);
                    self.as_mut().set_analyzing(false);
                    self.as_mut().set_converting(false);
                    self.as_mut().set_progress(0.0);
                    self.as_mut().set_section_progress_text(QString::from(""));
                    self.as_mut().set_conflict_visible(false);
                    if cancelled {
                        self.as_mut().set_phase(QString::from("Gereed"));
                        self.as_mut()
                            .set_status_message(QString::from("Conversie geannuleerd."));
                        self.as_mut().set_last_error(QString::from(""));
                        self.as_mut().log("Conversie geannuleerd; tijdelijke bestanden zijn opgeruimd.");
                    } else {
                        self.as_mut().set_phase(QString::from("Mislukt"));
                        self.as_mut()
                            .set_status_message(QString::from("Conversie mislukt."));
                        self.as_mut().set_error(message);
                    }
                }
            }
        }
        // Houd afgeleide weergave (slug, schatting, doelpad) actueel wanneer de
        // gebruiker QML-properties zoals titel, preset of doelmap aanpast.
        self.as_mut().refresh_derived();
    }
}
