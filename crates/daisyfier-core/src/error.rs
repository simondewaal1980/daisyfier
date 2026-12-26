//! Fouten van de Daisyfier-kern, met begrijpelijke Nederlandstalige meldingen.

use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Benodigd programma '{tool}' is niet gevonden. Installeer ffmpeg (bijvoorbeeld: sudo apt install ffmpeg) en probeer het opnieuw.")]
    ToolMissing { tool: String },

    #[error("Bestand of map niet gevonden: {path}")]
    NotFound { path: PathBuf },

    #[error("Onbekende fout: {0}")]
    Other(String),

    #[error("Het bestand '{path}' lijkt beveiligd te zijn met DRM. Daisyfier omzeilt geen DRM; gebruik een DRM-vrij audiobestand.")]
    Drm { path: PathBuf },

    #[error("Geen audiospoor gevonden in '{path}'.")]
    NoAudioStream { path: PathBuf },

    #[error("Niet-ondersteunde of ongeldige invoer '{path}': {reason}")]
    UnsupportedInput { path: PathBuf, reason: String },

    #[error("ffprobe kon '{path}' niet analyseren: {stderr}")]
    ProbeFailed { path: PathBuf, stderr: String },

    #[error("Ongeldige instelling: {0}")]
    InvalidSetting(String),

    #[error("Ongeldig boekplan: {0}")]
    InvalidPlan(String),

    #[error("ffmpeg mislukt voor '{path}' (exitcode {code}): {stderr}")]
    FfmpegFailed {
        path: PathBuf,
        code: i32,
        stderr: String,
    },

    #[error("Onvoldoende schijfruimte in '{dir}': {needed} bytes nodig, {available} bytes beschikbaar.")]
    InsufficientSpace {
        dir: PathBuf,
        needed: u64,
        available: u64,
    },

    #[error("Validatie van de DAISY-uitvoer mislukt:\n{0}")]
    ValidationFailed(String),

    #[error("De bewerking is geannuleerd.")]
    Cancelled,

    #[error("I/O-fout bij {context}: {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },

    #[error("Uitvoermap bestaat al: {path}. Kies desgewenst overschrijven of een unieke naam.")]
    OutputExists { path: PathBuf },
}

impl CoreError {
    pub fn io(context: impl Into<String>, source: io::Error) -> Self {
        CoreError::Io {
            context: context.into(),
            source,
        }
    }

    pub fn other(message: impl Into<String>) -> Self {
        CoreError::Other(message.into())
    }

    pub fn is_cancelled(&self) -> bool {
        matches!(self, CoreError::Cancelled)
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;

/// Maakt een Nederlandse foutmelding voor een ontbrekend pad.
pub fn not_found(path: &Path) -> CoreError {
    CoreError::NotFound {
        path: path.to_path_buf(),
    }
}
