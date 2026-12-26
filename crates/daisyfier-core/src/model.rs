//! Datamodel voor boeken, secties, presets en voortgang.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::util::{format_hms, slugify};

/// Eén van de kwaliteitspresets voor de MP3-conversie.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AudioPreset {
    /// Spraak: mono, 44,1 kHz, 64 kbps CBR (standaard).
    Speech,
    /// Muziek: stereo, 44,1 kHz, 128 kbps CBR.
    Music,
    /// Aangepaste instellingen.
    Custom {
        channels: u8,
        sample_rate: u32,
        bitrate_kbps: u32,
    },
}

impl Default for AudioPreset {
    fn default() -> Self {
        AudioPreset::Speech
    }
}

/// Concrete audiogegevens die uit een preset volgen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSpec {
    pub channels: u8,
    pub sample_rate: u32,
    pub bitrate_kbps: u32,
}

impl AudioPreset {
    pub fn name(&self) -> &'static str {
        match self {
            AudioPreset::Speech => "Spraak",
            AudioPreset::Music => "Muziek",
            AudioPreset::Custom { .. } => "Aangepast",
        }
    }

    /// Zet de preset om naar concrete parameters en controleert de grenzen.
    pub fn spec(&self) -> crate::Result<AudioSpec> {
        let spec = match *self {
            AudioPreset::Speech => AudioSpec {
                channels: 1,
                sample_rate: 44_100,
                bitrate_kbps: 64,
            },
            AudioPreset::Music => AudioSpec {
                channels: 2,
                sample_rate: 44_100,
                bitrate_kbps: 128,
            },
            AudioPreset::Custom {
                channels,
                sample_rate,
                bitrate_kbps,
            } => AudioSpec {
                channels,
                sample_rate,
                bitrate_kbps,
            },
        };
        if !(1..=2).contains(&spec.channels) {
            return Err(crate::CoreError::InvalidSetting(format!(
                "kanaal aantal moet 1 of 2 zijn, niet {}",
                spec.channels
            )));
        }
        if !matches!(spec.sample_rate, 22_050 | 44_100) {
            return Err(crate::CoreError::InvalidSetting(format!(
                "bemonsteringsfrequentie {} Hz wordt niet ondersteund; kies 22050 of 44100 Hz",
                spec.sample_rate
            )));
        }
        if !(16..=320).contains(&spec.bitrate_kbps) {
            return Err(crate::CoreError::InvalidSetting(format!(
                "bitrate {} kbps valt buiten het bereik 16-320 kbps",
                spec.bitrate_kbps
            )));
        }
        Ok(spec)
    }

    /// Ruwe schatting van de MP3-grootte in bytes voor een bepaalde duur.
    pub fn estimate_mp3_bytes(&self, duration_seconds: f64) -> u64 {
        let spec = self.spec().unwrap_or(AudioSpec {
            channels: 1,
            sample_rate: 44_100,
            bitrate_kbps: 64,
        });
        let seconds = duration_seconds.max(0.0);
        (seconds * (spec.bitrate_kbps as f64) * 1000.0 / 8.0).ceil() as u64
    }
}

/// Metagegevens van het boek, zoals gebruikt in ncc.html en de SMIL-bestanden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookMetadata {
    pub title: String,
    pub creator: Option<String>,
    pub narrator: Option<String>,
    pub language: String,
    pub publisher: String,
    /// Datum in ISO-notatie (JJJJ-MM-DD).
    pub date: String,
    pub identifier: String,
    pub description: Option<String>,
    pub subject: Option<String>,
    pub rights: Option<String>,
    pub source: Option<String>,
}

impl Default for BookMetadata {
    fn default() -> Self {
        let today = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();
        BookMetadata {
            title: String::new(),
            creator: None,
            narrator: None,
            language: "nl".to_string(),
            publisher: "Onbekend".to_string(),
            date: today,
            identifier: format!("urn:uuid:{}", uuid::Uuid::new_v4()),
            description: None,
            subject: None,
            rights: None,
            source: None,
        }
    }
}

impl BookMetadata {
    /// Vult lege verplichte velden aan met veilige standaardwaarden.
    pub fn normalized(&self) -> BookMetadata {
        let mut out = self.clone();
        out.title = clean_optional(&out.title).unwrap_or_else(|| "Zonder titel".to_string());
        out.language = clean_optional(&out.language).unwrap_or_else(|| "nl".to_string());
        out.publisher = clean_optional(&out.publisher).unwrap_or_else(|| "Onbekend".to_string());
        out.date = clean_optional(&out.date).unwrap_or_else(|| {
            chrono::Local::now().date_naive().format("%Y-%m-%d").to_string()
        });
        out.identifier = clean_optional(&out.identifier)
            .unwrap_or_else(|| format!("urn:uuid:{}", uuid::Uuid::new_v4()));
        out.creator = clean_optional_opt(&out.creator);
        out.narrator = clean_optional_opt(&out.narrator);
        out.description = clean_optional_opt(&out.description);
        out.subject = clean_optional_opt(&out.subject);
        out.rights = clean_optional_opt(&out.rights);
        out.source = clean_optional_opt(&out.source);
        out
    }
}

fn clean_optional(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn clean_optional_opt(value: &Option<String>) -> Option<String> {
    value.as_deref().and_then(clean_optional)
}

/// Eén sectie (hoofdstuk) in het boekplan.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub title: String,
    /// Pad naar het bronbestand.
    pub source: PathBuf,
    /// Starttijd in het bronbestand in seconden.
    pub start: f64,
    /// Duur in seconden.
    pub duration: f64,
    /// Optioneel tracknummer uit de tags.
    pub track: Option<u32>,
    /// Bestandsnaam van de gegenereerde MP3 (bijv. `ch001.mp3`), gevuld door de schrijver.
    pub output_file: Option<String>,
    /// Duur van de gegenereerde MP3 volgens ffprobe, gevuld door de schrijver.
    pub output_duration: Option<f64>,
}

impl Section {
    pub fn new(title: impl Into<String>, source: impl Into<PathBuf>, start: f64, duration: f64) -> Self {
        Section {
            title: title.into(),
            source: source.into(),
            start: start.max(0.0),
            duration: duration.max(0.0),
            track: None,
            output_file: None,
            output_duration: None,
        }
    }

    pub fn end(&self) -> f64 {
        self.start + self.duration
    }

    /// Duur die in de DAISY-uitvoer wordt gebruikt: de gemeten outputduur, anders de brondduur.
    pub fn effective_duration(&self) -> f64 {
        self.output_duration.unwrap_or(self.duration)
    }
}

/// Uitvoeropties die bij het boekplan horen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputOptions {
    /// Doelmap (de bovenliggende map waarin de boekmap en eventueel de ZIP komen).
    pub output_dir: PathBuf,
    /// Maak ook een ZIP-archief met de inhoud van de boekmap in de root.
    pub create_zip: bool,
}

impl Default for OutputOptions {
    fn default() -> Self {
        OutputOptions {
            output_dir: PathBuf::from("."),
            create_zip: false,
        }
    }
}

/// Volledig boekplan: metadata, secties, preset en uitvoeropties.
#[derive(Debug, Clone, PartialEq)]
pub struct BookPlan {
    pub metadata: BookMetadata,
    pub sections: Vec<Section>,
    pub preset: AudioPreset,
    pub output: OutputOptions,
}

impl BookPlan {
    pub fn total_duration(&self) -> f64 {
        self.sections.iter().map(|s| s.effective_duration()).sum()
    }

    /// Bestandsnaam (zonder extensie) die voor boekmap en ZIP wordt gebruikt.
    pub fn slug(&self) -> String {
        slugify(&self.metadata.title)
    }

    pub fn estimated_output_bytes(&self) -> u64 {
        self.sections
            .iter()
            .map(|s| self.preset.estimate_mp3_bytes(s.duration))
            .sum()
    }

    pub fn total_source_bytes(&self) -> u64 {
        let mut sources: Vec<&Path> = self.sections.iter().map(|s| s.source.as_path()).collect();
        sources.sort();
        sources.dedup();
        sources
            .into_iter()
            .filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len()))
            .sum()
    }
}

/// Wat te doen als de beoogde uitvoermap al bestaat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExistingOutputPolicy {
    /// Bestaande boekmap en ZIP vervangen (nooit stil: de aanroeper koos hiervoor).
    Overwrite,
    /// Een vrije naam kiezen (`slug`, `slug-2`, ...).
    UniqueName,
}

impl Default for ExistingOutputPolicy {
    fn default() -> Self {
        ExistingOutputPolicy::UniqueName
    }
}

/// Resultaat van een geslaagde conversie.
#[derive(Debug, Clone, PartialEq)]
pub struct WriteResult {
    pub book_dir: PathBuf,
    pub zip_path: Option<PathBuf>,
    pub title: String,
    pub total_duration: f64,
    pub total_bytes: u64,
    pub section_count: usize,
}

/// Fase van het conversieproces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Analysing,
    Converting,
    WritingDaisy,
    Validating,
    Zipping,
    Done,
}

impl Phase {
    /// Nederlandse naam voor weergave in de GUI en CLI.
    pub fn label(self) -> &'static str {
        match self {
            Phase::Analysing => "Analyseren",
            Phase::Converting => "Converteren",
            Phase::WritingDaisy => "DAISY schrijven",
            Phase::Validating => "Valideren",
            Phase::Zipping => "Zippen",
            Phase::Done => "Klaar",
        }
    }
}

/// Voortgangsbericht van de kern naar de GUI of CLI.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressEvent {
    pub phase: Phase,
    /// Totale voortgang tussen 0.0 en 1.0.
    pub fraction: f32,
    /// 1-gebaseerd sectienummer (0 als niet van toepassing).
    pub section_index: usize,
    pub section_count: usize,
    pub message: String,
}

impl ProgressEvent {
    pub fn new(phase: Phase, fraction: f32, message: impl Into<String>) -> Self {
        ProgressEvent {
            phase,
            fraction: fraction.clamp(0.0, 1.0),
            section_index: 0,
            section_count: 0,
            message: message.into(),
        }
    }

    pub fn with_sections(mut self, index: usize, count: usize) -> Self {
        self.section_index = index;
        self.section_count = count;
        self
    }
}

/// Toestand van de beschikbare externe programma's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolStatus {
    pub ffmpeg_ok: bool,
    pub ffprobe_ok: bool,
    pub libmp3lame_ok: bool,
    pub ffmpeg_version: Option<String>,
    pub details: String,
}

impl ToolStatus {
    pub fn is_ok(&self) -> bool {
        self.ffmpeg_ok && self.ffprobe_ok && self.libmp3lame_ok
    }
}

/// Paden naar de externe tools (ffmpeg en ffprobe).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

impl Default for Tools {
    fn default() -> Self {
        Tools {
            ffmpeg: std::env::var_os("DAISYFIER_FFMPEG")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("ffmpeg")),
            ffprobe: std::env::var_os("DAISYFIER_FFPROBE")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("ffprobe")),
        }
    }
}

impl Tools {
    pub fn new(ffmpeg: impl Into<PathBuf>, ffprobe: impl Into<PathBuf>) -> Self {
        Tools {
            ffmpeg: ffmpeg.into(),
            ffprobe: ffprobe.into(),
        }
    }
}

/// Annuleerbaarheidstoken dat veilig tussen threads gedeeld kan worden.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub fn reset(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }

    pub(crate) fn check(&self) -> crate::Result<()> {
        if self.is_cancelled() {
            Err(crate::CoreError::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// Hulp voor het formatteren van een duur als `uu:mm:ss` voor foutmeldingen en GUI.
pub fn format_duration(seconds: f64) -> String {
    format_hms(seconds)
}
