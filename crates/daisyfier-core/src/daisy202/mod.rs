//! Schrijven van een DAISY 2.02 audioNcc-boek: conversie, DAISY-bestanden,
//! validatie, optionele ZIP en atomaire plaatsing in de doelmap.

pub mod ncc;
pub mod package;
pub mod smil;

use std::path::{Path, PathBuf};

use crate::convert::convert_section;
use crate::error::{CoreError, Result};
use crate::model::{
    BookPlan, CancelToken, ExistingOutputPolicy, Phase, ProgressEvent, Tools, WriteResult,
};
use crate::util::{format_hms, slugify};
use crate::validate::validate_daisy_dir_with_tools;

pub use package::kbyte_size;

/// Gewicht van de conversiefase in de totale voortgang (0.0–0.85).
const CONVERT_WEIGHT: f64 = 0.85;
const WRITE_FRACTION: f32 = 0.85;
const VALIDATE_START_FRACTION: f32 = 0.90;
const VALIDATE_END_FRACTION: f32 = 0.95;
const ZIP_START_FRACTION: f32 = 0.95;

/// Ruimt stagingmappen en tijdelijke ZIP-bestanden op als het schrijven faalt.
struct CleanupGuard {
    paths: Vec<PathBuf>,
    armed: bool,
}

impl CleanupGuard {
    fn new(paths: Vec<PathBuf>) -> Self {
        CleanupGuard { paths, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for CleanupGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        for path in &self.paths {
            remove_path_quietly(path);
        }
    }
}

fn remove_path_quietly(path: &Path) {
    if path.is_dir() {
        let _ = std::fs::remove_dir_all(path);
    } else {
        let _ = std::fs::remove_file(path);
    }
}

fn candidate_name(slug: &str, index: usize) -> String {
    if index <= 1 {
        slug.to_string()
    } else {
        format!("{slug}-{index}")
    }
}

fn name_is_taken(output_dir: &Path, name: &str, create_zip: bool) -> bool {
    output_dir.join(name).exists()
        || (create_zip && output_dir.join(format!("{name}.zip")).exists())
}

/// Bepaalt de vrije of te overschrijven boeknaam in `output_dir`.
fn resolve_final_name(
    output_dir: &Path,
    slug: &str,
    create_zip: bool,
    policy: ExistingOutputPolicy,
) -> Result<String> {
    match policy {
        ExistingOutputPolicy::Overwrite => Ok(slug.to_string()),
        ExistingOutputPolicy::UniqueName => {
            for index in 1..=100_000 {
                let candidate = candidate_name(slug, index);
                if !name_is_taken(output_dir, &candidate, create_zip) {
                    return Ok(candidate);
                }
            }
            Err(CoreError::Other(format!(
                "kon geen vrije uitvoernaam vinden voor '{slug}'"
            )))
        }
    }
}

fn restore_backups(backups: &[(PathBuf, PathBuf)]) {
    for (backup, original) in backups.iter().rev() {
        let _ = std::fs::rename(backup, original);
    }
}

fn commit_staging(
    output_dir: &Path,
    staging_dir: &Path,
    staging_zip: Option<&Path>,
    final_dir: &Path,
    final_zip: Option<&Path>,
    policy: ExistingOutputPolicy,
    token: &str,
) -> Result<()> {
    if policy == ExistingOutputPolicy::UniqueName
        && (final_dir.exists() || final_zip.map(|p| p.exists()).unwrap_or(false))
    {
        return Err(CoreError::OutputExists {
            path: if final_dir.exists() {
                final_dir.to_path_buf()
            } else {
                final_zip.unwrap_or(final_dir).to_path_buf()
            },
        });
    }

    let mut backups: Vec<(PathBuf, PathBuf)> = Vec::new();

    if final_dir.exists() {
        let backup = output_dir.join(format!(".daisyfier-backup-{token}-boek"));
        if let Err(e) = std::fs::rename(final_dir, &backup) {
            return Err(CoreError::io(
                format!("reserveren van bestaande map '{}'", final_dir.display()),
                e,
            ));
        }
        backups.push((backup, final_dir.to_path_buf()));
    }
    if let Some(zip_path) = final_zip {
        if zip_path.exists() {
            let backup = output_dir.join(format!(".daisyfier-backup-{token}-zip"));
            if let Err(e) = std::fs::rename(zip_path, &backup) {
                restore_backups(&backups);
                return Err(CoreError::io(
                    format!("reserveren van bestaand archief '{}'", zip_path.display()),
                    e,
                ));
            }
            backups.push((backup, zip_path.to_path_buf()));
        }
    }

    if let Err(e) = std::fs::rename(staging_dir, final_dir) {
        restore_backups(&backups);
        return Err(CoreError::io(
            format!(
                "verplaatsen van stagingmap naar '{}'",
                final_dir.display()
            ),
            e,
        ));
    }

    if let (Some(zip_path), Some(staged_zip)) = (final_zip, staging_zip) {
        if let Err(e) = std::fs::rename(staged_zip, zip_path) {
            // Boekmap terugzetten zodat de staging-opruiming alles kan verwijderen,
            // en daarna de oude uitvoer herstellen.
            let _ = std::fs::rename(final_dir, staging_dir);
            restore_backups(&backups);
            return Err(CoreError::io(
                format!("verplaatsen van ZIP-archief naar '{}'", zip_path.display()),
                e,
            ));
        }
    }

    for (backup, _) in &backups {
        remove_path_quietly(backup);
    }
    Ok(())
}

fn check_plan(plan: &BookPlan, metadata: &crate::model::BookMetadata) -> Result<()> {
    if metadata.title.trim().is_empty() {
        return Err(CoreError::InvalidPlan(
            "de boektitel mag niet leeg zijn".to_string(),
        ));
    }
    if plan.sections.is_empty() {
        return Err(CoreError::InvalidPlan(
            "het boek bevat geen secties".to_string(),
        ));
    }
    for (i, section) in plan.sections.iter().enumerate() {
        if !section.source.is_file() {
            return Err(CoreError::NotFound {
                path: section.source.clone(),
            });
        }
        if !section.source.exists() {
            return Err(CoreError::NotFound {
                path: section.source.clone(),
            });
        }
        if !section.start.is_finite() || section.start < 0.0 {
            return Err(CoreError::InvalidPlan(format!(
                "sectie {} ('{}') heeft een ongeldige starttijd",
                i + 1,
                section.title
            )));
        }
        if !section.duration.is_finite() || section.duration <= 0.0 {
            return Err(CoreError::InvalidPlan(format!(
                "sectie {} ('{}') heeft geen geldige duur",
                i + 1,
                section.title
            )));
        }
    }
    Ok(())
}

/// Converteert een volledig boekplan naar een DAISY 2.02-boek in `output_dir`.
///
/// Het boek wordt eerst in een verborgen stagingmap in `output_dir` opgebouwd,
/// gevalideerd en pas daarna atomair naar de definitieve boekmap verplaatst.
/// Bij een fout of annulering wordt de stagingmap altijd opgeruimd.
pub fn write_book(
    plan: &BookPlan,
    tools: &Tools,
    policy: ExistingOutputPolicy,
    progress: &dyn Fn(ProgressEvent),
    cancel: &CancelToken,
) -> Result<WriteResult> {
    cancel.check()?;
    let metadata = plan.metadata.normalized();
    check_plan(plan, &metadata)?;
    let spec = plan.preset.spec()?;

    let mut sections = plan.sections.clone();
    for (i, section) in sections.iter_mut().enumerate() {
        section.title = section.title.trim().to_string();
        if section.title.is_empty() {
            section.title = format!("Hoofdstuk {}", i + 1);
        }
        section.output_file = None;
        section.output_duration = None;
        let _ = i;
    }

    let output_dir = if plan.output.output_dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        plan.output.output_dir.clone()
    };
    if output_dir.exists() && !output_dir.is_dir() {
        return Err(CoreError::InvalidPlan(format!(
            "doelmap '{}' is geen map",
            output_dir.display()
        )));
    }
    std::fs::create_dir_all(&output_dir).map_err(|e| {
        CoreError::io(
            format!("aanmaken van doelmap '{}'", output_dir.display()),
            e,
        )
    })?;
    let output_dir = std::fs::canonicalize(&output_dir).unwrap_or(output_dir);

    let slug = slugify(&metadata.title);
    let create_zip = plan.output.create_zip;
    let final_name = resolve_final_name(&output_dir, &slug, create_zip, policy)?;

    // Ruimtecontrole vóór het zware werk.
    let estimated_audio: u64 = sections
        .iter()
        .map(|s| plan.preset.estimate_mp3_bytes(s.duration))
        .sum();
    let factor = if create_zip { 2.2 } else { 1.1 };
    let needed = ((estimated_audio as f64) * factor).ceil() as u64 + 2 * 1024 * 1024;
    if let Ok(available) = fs2::available_space(&output_dir) {
        if available < needed {
            return Err(CoreError::InsufficientSpace {
                dir: output_dir.clone(),
                needed,
                available,
            });
        }
    }

    let token = uuid::Uuid::new_v4().simple().to_string();
    let staging_dir = output_dir.join(format!(".daisyfier-staging-{slug}-{token}"));
    let staging_zip = output_dir.join(format!(".daisyfier-staging-{slug}-{token}.zip"));
    std::fs::create_dir(&staging_dir).map_err(|e| {
        CoreError::io(
            format!("aanmaken van stagingmap '{}'", staging_dir.display()),
            e,
        )
    })?;
    let mut cleanup = CleanupGuard::new(vec![staging_dir.clone(), staging_zip.clone()]);

    let section_count = sections.len();
    let total_source: f64 = sections
        .iter()
        .map(|s| s.duration)
        .sum::<f64>()
        .max(0.001);

    // 1. Conversie per sectie naar CBR-MP3.
    let mut completed_source = 0.0_f64;
    for i in 0..section_count {
        cancel.check()?;
        let base = completed_source;
        let section_duration = sections[i].duration;
        let section_title = sections[i].title.clone();
        let output_file = ncc::chapter_mp3_name(i);
        let output_path = staging_dir.join(&output_file);
        progress(
            ProgressEvent::new(
                Phase::Converting,
                (CONVERT_WEIGHT * (base / total_source)) as f32,
                format!(
                    "Converteren van hoofdstuk {}/{}: {}",
                    i + 1,
                    section_count,
                    section_title
                ),
            )
            .with_sections(i + 1, section_count),
        );
        let out_duration = {
            let mut on_local = |local: f64| {
                let done = base + local.clamp(0.0, 1.0) * section_duration;
                let fraction = CONVERT_WEIGHT * (done / total_source).clamp(0.0, 1.0);
                progress(
                    ProgressEvent::new(
                        Phase::Converting,
                        fraction as f32,
                        format!(
                            "Converteren van hoofdstuk {}/{}: {}",
                            i + 1,
                            section_count,
                            section_title
                        ),
                    )
                    .with_sections(i + 1, section_count),
                );
            };
            convert_section(
                &sections[i],
                &output_path,
                &spec,
                tools,
                cancel,
                &mut on_local,
            )?
        };
        let out_duration =
            ((out_duration * 1000.0).round() / 1000.0).max(0.001);
        sections[i].output_duration = Some(out_duration);
        sections[i].output_file = Some(output_file);
        completed_source += section_duration;
    }
    cancel.check()?;

    let total_output_duration: f64 = sections.iter().map(|s| s.effective_duration()).sum();

    // 2. DAISY 2.02-bestanden schrijven.
    progress(ProgressEvent::new(
        Phase::WritingDaisy,
        WRITE_FRACTION,
        "DAISY 2.02-bestanden schrijven...",
    ));
    let title_smil = smil::render_title_smil(&metadata);
    std::fs::write(staging_dir.join("title.smil"), title_smil)
        .map_err(|e| CoreError::io("schrijven van title.smil", e))?;

    let mut elapsed = 0.0_f64;
    for (i, section) in sections.iter().enumerate() {
        let chapter_smil = smil::render_chapter_smil(&metadata, i, section, elapsed);
        let file_name = ncc::chapter_smil_name(i);
        std::fs::write(staging_dir.join(&file_name), chapter_smil)
            .map_err(|e| CoreError::io(format!("schrijven van {file_name}"), e))?;
        elapsed += section.effective_duration();
    }
    let master_smil = smil::render_master_smil(&metadata, section_count, total_output_duration);
    std::fs::write(staging_dir.join("master.smil"), master_smil)
        .map_err(|e| CoreError::io("schrijven van master.smil", e))?;

    // ncc.html bevat zijn eigen bestandsgrootte in kByteSize. Daarom itereren
    // tot de opgegeven grootte overeenkomt met de werkelijke bestandsgrootte.
    let other_bytes = package::directory_bytes(&staging_dir)?;
    let mut kbytes = 0_u64;
    let mut ncc_content;
    let mut iterations = 0;
    loop {
        iterations += 1;
        ncc_content = ncc::render_ncc(&metadata, &sections, total_output_duration, kbytes);
        let total_bytes = other_bytes + ncc_content.len() as u64;
        let computed = kbyte_size(total_bytes);
        if computed == kbytes || iterations > 16 {
            break;
        }
        kbytes = computed;
    }
    std::fs::write(staging_dir.join("ncc.html"), ncc_content)
        .map_err(|e| CoreError::io("schrijven van ncc.html", e))?;
    progress(ProgressEvent::new(
        Phase::WritingDaisy,
        VALIDATE_START_FRACTION,
        format!(
            "DAISY 2.02-bestanden geschreven ({} secties, duur {}).",
            section_count,
            format_hms(total_output_duration)
        ),
    ));

    // 3. Validatie vóór plaatsing en vóór zippen.
    cancel.check()?;
    progress(ProgressEvent::new(
        Phase::Validating,
        VALIDATE_START_FRACTION,
        "DAISY-uitvoer valideren...",
    ));
    let report = validate_daisy_dir_with_tools(&staging_dir, tools)?;
    if !report.is_valid() {
        return Err(CoreError::ValidationFailed(
            report.error_messages().join("\n"),
        ));
    }
    progress(ProgressEvent::new(
        Phase::Validating,
        VALIDATE_END_FRACTION,
        "Validatie van de DAISY-uitvoer geslaagd.",
    ));

    // 4. Optioneel ZIP-archief met de inhoud van de boekmap in de root.
    if create_zip {
        cancel.check()?;
        let zip_name = format!("{final_name}.zip");
        progress(ProgressEvent::new(
            Phase::Zipping,
            ZIP_START_FRACTION,
            format!("ZIP-archief maken: {zip_name}"),
        ));
        let on_zip_progress = |local: f32| {
            let fraction = ZIP_START_FRACTION + (1.0 - ZIP_START_FRACTION) * local.clamp(0.0, 1.0);
            progress(ProgressEvent::new(
                Phase::Zipping,
                fraction,
                format!("ZIP-archief maken: {zip_name}"),
            ));
        };
        package::write_book_zip(&staging_dir, &staging_zip, &on_zip_progress, cancel)?;
    }
    cancel.check()?;

    let final_bytes = package::directory_bytes(&staging_dir)?;

    // 5. Atomaire plaatsing.
    let final_dir = output_dir.join(&final_name);
    let final_zip = if create_zip {
        Some(output_dir.join(format!("{final_name}.zip")))
    } else {
        None
    };
    commit_staging(
        &output_dir,
        &staging_dir,
        if create_zip { Some(&staging_zip) } else { None },
        &final_dir,
        final_zip.as_deref(),
        policy,
        &token,
    )?;
    cleanup.disarm();

    progress(ProgressEvent::new(
        Phase::Done,
        1.0,
        format!(
            "Klaar: '{}' ({} secties, duur {}).",
            metadata.title,
            section_count,
            format_hms(total_output_duration)
        ),
    ));

    Ok(WriteResult {
        book_dir: final_dir,
        zip_path: final_zip,
        title: metadata.title,
        total_duration: total_output_duration,
        total_bytes: final_bytes,
        section_count,
    })
}

/// Genereert een DAISY-boek met standaard-tools en zonder voortgangscallback.
pub fn write_book_simple(
    plan: &BookPlan,
    policy: ExistingOutputPolicy,
) -> Result<WriteResult> {
    let cancel = CancelToken::new();
    write_book(plan, &Tools::default(), policy, &|_| {}, &cancel)
}
