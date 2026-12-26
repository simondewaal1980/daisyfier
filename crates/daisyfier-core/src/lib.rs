//! Daisyfier-kern: zet audiobestanden om naar DAISY 2.02 audioNcc-boeken.
//!
//! De kern is volledig los van Qt te gebruiken en te testen. De belangrijkste
//! stappen zijn:
//!
//! 1. [`planner::plan_book`] analyseert invoer met ffprobe en maakt een [`BookPlan`].
//! 2. De gebruiker kan het plan (metadata, secties, preset, uitvoer) aanpassen.
//! 3. [`daisy202::write_book`] converteert naar CBR-MP3, schrijft de DAISY-bestanden,
//!    valideert, zipt optioneel en plaatst het resultaat atomair in de doelmap.

pub mod convert;
pub mod daisy202;
pub mod error;
pub mod model;
pub mod planner;
pub mod probe;
pub mod util;
pub mod validate;

pub use convert::{convert_section, ffmpeg_arguments};
pub use daisy202::{write_book, write_book_simple};
pub use error::{CoreError, Result};
pub use model::*;
pub use planner::{
    collect_inputs, plan_book, plan_book_with_progress, PlanOptions, AUDIO_EXTENSIONS,
    MIN_SECTION_SECONDS,
};
pub use probe::{check_tools, probe_duration, probe_file, Chapter, MediaInfo};
pub use util::{clean_title_from_filename, format_hms, natural_cmp, slugify};
pub use validate::{
    validate_daisy_dir, validate_daisy_dir_with_tools, ValidationIssue, ValidationReport,
};

/// Versie van de Daisyfier-kern.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
