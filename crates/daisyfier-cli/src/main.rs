//! Opdrachtregelversie van Daisyfier: dunne CLI rond de kernbibliotheek.

use std::cell::RefCell;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use daisyfier_core::{
    check_tools, format_hms, plan_book_with_progress, validate_daisy_dir, write_book,
    AudioPreset, BookMetadata, CancelToken, CoreError, ExistingOutputPolicy, Phase, PlanOptions,
    ProgressEvent, Tools,
};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum PresetArg {
    Speech,
    Music,
    Custom,
}

#[derive(Debug, Parser)]
#[command(
    name = "daisyfier-cli",
    version,
    about = "Zet audiobestanden om naar DAISY 2.02 audioNcc-boeken"
)]
struct Cli {
    /// Audiobestanden, mappen en/of .m3u-playlists (in volgorde van verwerking).
    #[arg(value_name = "INVOER")]
    inputs: Vec<PathBuf>,

    /// Doelmap waarin de boekmap (en eventueel ZIP) wordt gemaakt.
    #[arg(short, long, value_name = "MAP", default_value = ".")]
    output: PathBuf,

    /// Boektitel (overschrijft tag).
    #[arg(long)]
    title: Option<String>,
    /// Auteur (overschrijft tag).
    #[arg(long)]
    author: Option<String>,
    /// Verteller (overschrijft tag).
    #[arg(long)]
    narrator: Option<String>,
    /// Taalcode, bijvoorbeeld nl of en (overschrijft tag).
    #[arg(long)]
    language: Option<String>,
    /// Uitgever (overschrijft tag).
    #[arg(long)]
    publisher: Option<String>,
    /// Datum (JJJJ-MM-DD).
    #[arg(long)]
    date: Option<String>,
    /// Identifier (standaard een UUID).
    #[arg(long)]
    identifier: Option<String>,
    /// Omschrijving.
    #[arg(long)]
    description: Option<String>,
    /// Onderwerp/genre.
    #[arg(long)]
    subject: Option<String>,
    /// Rechten.
    #[arg(long)]
    rights: Option<String>,
    /// Bron/ISBN.
    #[arg(long)]
    source: Option<String>,

    /// Kwaliteitspreset.
    #[arg(long, value_enum, default_value_t = PresetArg::Speech)]
    preset: PresetArg,
    /// Kanaalaantal voor --preset custom (1 of 2).
    #[arg(long, default_value_t = 1)]
    channels: u8,
    /// Bemonsteringsfrequentie voor --preset custom (22050 of 44100).
    #[arg(long, default_value_t = 44100)]
    sample_rate: u32,
    /// Bitrate in kbps voor --preset custom (16-320).
    #[arg(long, default_value_t = 64)]
    bitrate: u32,

    /// Maak ook een ZIP-archief naast de boekmap.
    #[arg(long)]
    zip: bool,
    /// Bestaande boekmap/ZIP overschrijven in plaats van een unieke naam kiezen.
    #[arg(long, conflicts_with = "unique")]
    overwrite: bool,
    /// Kies altijd een unieke naam (standaard).
    #[arg(long)]
    unique: bool,

    /// Controleer alleen of ffmpeg, ffprobe en libmp3lame beschikbaar zijn.
    #[arg(long)]
    check: bool,
    /// Valideer alleen een bestaande DAISY-boekmap.
    #[arg(long, value_name = "BOEKMAP")]
    validate: Option<PathBuf>,
    /// Onderdruk voortgangsregels.
    #[arg(short, long)]
    quiet: bool,
}

struct Reporter {
    quiet: bool,
    is_tty: bool,
    last_line: String,
    last_phase: Option<Phase>,
    last_section: usize,
    printed_any: bool,
}

impl Reporter {
    fn new(quiet: bool) -> Self {
        Reporter {
            quiet,
            is_tty: std::io::stdout().is_terminal(),
            last_line: String::new(),
            last_phase: None,
            last_section: 0,
            printed_any: false,
        }
    }

    fn report(&mut self, event: &ProgressEvent) {
        if self.quiet {
            return;
        }
        let percent = (event.fraction * 100.0).round() as u32;
        let line = format!("[{percent:>3}%] {}: {}", event.phase.label(), event.message);
        if self.is_tty {
            print!("\r\x1b[2K{line}");
            let _ = std::io::stdout().flush();
            self.last_line = line;
            self.printed_any = true;
            return;
        }
        let new_phase = self.last_phase != Some(event.phase);
        let new_section = event.section_index != self.last_section && event.section_index != 0;
        let important = matches!(event.phase, Phase::WritingDaisy | Phase::Validating | Phase::Done);
        if new_phase || new_section || important {
            println!("{line}");
            self.last_line = line;
            self.printed_any = true;
        }
        self.last_phase = Some(event.phase);
        self.last_section = event.section_index;
    }

    fn finish_line(&mut self) {
        if self.is_tty && self.printed_any && !self.quiet {
            if !self.last_line.is_empty() {
                print!("\r\x1b[2K{}\n", self.last_line);
                let _ = std::io::stdout().flush();
                self.last_line.clear();
            }
        }
    }
}

fn apply_metadata(metadata: &mut BookMetadata, cli: &Cli) {
    if let Some(v) = &cli.title {
        metadata.title = v.clone();
    }
    if let Some(v) = &cli.author {
        metadata.creator = Some(v.clone());
    }
    if let Some(v) = &cli.narrator {
        metadata.narrator = Some(v.clone());
    }
    if let Some(v) = &cli.language {
        metadata.language = v.clone();
    }
    if let Some(v) = &cli.publisher {
        metadata.publisher = v.clone();
    }
    if let Some(v) = &cli.date {
        metadata.date = v.clone();
    }
    if let Some(v) = &cli.identifier {
        metadata.identifier = v.clone();
    }
    if let Some(v) = &cli.description {
        metadata.description = Some(v.clone());
    }
    if let Some(v) = &cli.subject {
        metadata.subject = Some(v.clone());
    }
    if let Some(v) = &cli.rights {
        metadata.rights = Some(v.clone());
    }
    if let Some(v) = &cli.source {
        metadata.source = Some(v.clone());
    }
}

fn build_preset(cli: &Cli) -> AudioPreset {
    match cli.preset {
        PresetArg::Speech => AudioPreset::Speech,
        PresetArg::Music => AudioPreset::Music,
        PresetArg::Custom => AudioPreset::Custom {
            channels: cli.channels,
            sample_rate: cli.sample_rate,
            bitrate_kbps: cli.bitrate,
        },
    }
}

fn run(
    cli: &Cli,
    tools: &Tools,
    cancel: &CancelToken,
    reporter: &RefCell<Reporter>,
) -> Result<(), CoreError> {
    if let Some(dir) = &cli.validate {
        let report = validate_daisy_dir(dir)?;
        if report.is_valid() {
            println!("Validatie geslaagd: {}", dir.display());
            return Ok(());
        }
        eprintln!("Validatie mislukt voor {}:", dir.display());
        for issue in report.error_messages() {
            eprintln!("  - {issue}");
        }
        return Err(CoreError::Other("validatie mislukt".to_string()));
    }

    if cli.inputs.is_empty() {
        return Err(CoreError::InvalidPlan(
            "geef minstens één audiobestand, map of playlist op (of gebruik --check of --validate)".to_string(),
        ));
    }

    let options = PlanOptions {
        preset: build_preset(cli),
        output_dir: cli.output.clone(),
        create_zip: cli.zip,
        default_language: "nl".to_string(),
        today: None,
    };

    // Plan met analyse-voortgang.
    let on_progress = |event: ProgressEvent| reporter.borrow_mut().report(&event);
    let mut plan = plan_book_with_progress(&cli.inputs, &options, tools, &on_progress, cancel)?;
    apply_metadata(&mut plan.metadata, cli);
    let policy = if cli.overwrite {
        ExistingOutputPolicy::Overwrite
    } else {
        ExistingOutputPolicy::UniqueName
    };
    let result = write_book(&plan, tools, policy, &on_progress, cancel)?;
    reporter.borrow_mut().finish_line();
    if cli.quiet {
        // Alleen het resultaatpad voor scripting.
        println!("{}", result.book_dir.display());
    } else {
        println!();
        println!("Boek gemaakt: {}", result.book_dir.display());
        if let Some(zip) = &result.zip_path {
            println!("ZIP-archief:  {}", zip.display());
        }
        println!("Titel:        {}", result.title);
        println!("Hoofdstukken: {}", result.section_count);
        println!("Duur:         {}", format_hms(result.total_duration));
        println!(
            "Grootte:      {} bytes ({} KiB)",
            result.total_bytes,
            result.total_bytes.div_ceil(1024)
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let tools = Tools::default();

    if cli.check {
        let status = check_tools(&tools);
        println!("{}", status.details);
        if let Some(version) = &status.ffmpeg_version {
            println!("{version}");
        }
        return if status.is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }

    let cancel = CancelToken::new();
    {
        let cancel = cancel.clone();
        let _ = ctrlc::set_handler(move || {
            if cancel.is_cancelled() {
                eprintln!("\nNogmaals annuleren: bewerking wordt afgebroken...");
            } else {
                eprintln!("\nAnnuleren gevraagd; ffmpeg wordt gestopt en staging opgeruimd...");
            }
            cancel.cancel();
        });
    }

    let reporter = RefCell::new(Reporter::new(cli.quiet));
    let result = run(&cli, &tools, &cancel, &reporter);
    reporter.borrow_mut().finish_line();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(CoreError::Cancelled) => {
            eprintln!("Geannuleerd; tijdelijke bestanden zijn opgeruimd.");
            ExitCode::from(130)
        }
        Err(err) => {
            eprintln!("Fout: {err}");
            ExitCode::from(1)
        }
    }
}
