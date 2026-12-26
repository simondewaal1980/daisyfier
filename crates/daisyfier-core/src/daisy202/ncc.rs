//! Genereren van `ncc.html` (DAISY 2.02 NCC / XHTML 1.0 Transitional).

use crate::model::{BookMetadata, Section};
use crate::util::{format_hms, xml_escape};

pub const TITLE_HEADING_ID: &str = "titel";
pub const TITLE_PAR_ID: &str = "titel-par";
pub const TITLE_TEXT_ID: &str = "titel-txt";
pub const GENERATOR_NAME: &str = concat!("Daisyfier ", env!("CARGO_PKG_VERSION"));

/// Naam van het hoofdstukbestand zonder extensie, bijv. `ch001`.
pub fn chapter_stem(index_zero_based: usize) -> String {
    format!("ch{:03}", index_zero_based + 1)
}

/// Naam van het hoofdstukbestand met extensie, bijv. `ch001.mp3`.
pub fn chapter_mp3_name(index_zero_based: usize) -> String {
    format!("{}.mp3", chapter_stem(index_zero_based))
}

/// Naam van het SMIL-bestand, bijv. `ch001.smil`.
pub fn chapter_smil_name(index_zero_based: usize) -> String {
    format!("{}.smil", chapter_stem(index_zero_based))
}

pub fn heading_id(index_zero_based: usize) -> String {
    format!("sec-{:03}", index_zero_based + 1)
}

pub fn paragraph_id(index_zero_based: usize) -> String {
    format!("par-{:03}", index_zero_based + 1)
}

pub fn text_id(index_zero_based: usize) -> String {
    format!("txt-{:03}", index_zero_based + 1)
}

pub fn audio_id(index_zero_based: usize) -> String {
    format!("aud-{:03}", index_zero_based + 1)
}

/// Aantal bestanden in het boek volgens de DAISY-specificatie:
/// ncc.html + master.smil + title.smil + 2 per hoofdstuk.
pub fn ncc_files_count(section_count: usize) -> usize {
    3 + 2 * section_count
}

fn meta(name: &str, content: &str, indent: &str) -> String {
    format!(
        "{indent}<meta name=\"{}\" content=\"{}\" />\n",
        xml_escape(name),
        xml_escape(content)
    )
}

fn optional_meta(name: &str, content: &Option<String>, indent: &str) -> String {
    match content.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(value) => meta(name, value, indent),
        None => String::new(),
    }
}

/// Rendert de volledige inhoud van `ncc.html`.
///
/// `sections` moet de definitieve outputduur bevatten (via
/// [`Section::effective_duration`]); `total_time_seconds` is de som daarvan.
pub fn render_ncc(
    metadata: &BookMetadata,
    sections: &[Section],
    total_time_seconds: f64,
    kbyte_size: u64,
) -> String {
    let md = metadata.normalized();
    let lang = xml_escape(&md.language);
    let title = xml_escape(&md.title);
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Transitional//EN\" \"http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd\">\n");
    out.push_str(&format!(
        "<html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"{lang}\" lang=\"{lang}\">\n"
    ));
    out.push_str("<head>\n");
    out.push_str("  <meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\" />\n");
    out.push_str(&meta("dc:title", &md.title, "  "));
    if let Some(creator) = &md.creator {
        out.push_str(&meta("dc:creator", creator, "  "));
    }
    out.push_str(&meta("dc:date", &md.date, "  "));
    out.push_str(&meta("dc:format", "Daisy 2.02", "  "));
    out.push_str(&meta("dc:identifier", &md.identifier, "  "));
    out.push_str(&meta("dc:language", &md.language, "  "));
    out.push_str(&meta("dc:publisher", &md.publisher, "  "));
    out.push_str(&optional_meta("dc:description", &md.description, "  "));
    out.push_str(&optional_meta("dc:subject", &md.subject, "  "));
    out.push_str(&optional_meta("dc:rights", &md.rights, "  "));
    out.push_str(&optional_meta("dc:source", &md.source, "  "));
    out.push_str(&optional_meta("ncc:narrator", &md.narrator, "  "));
    out.push_str(&meta("ncc:charset", "utf-8", "  "));
    out.push_str(&meta("ncc:pageFront", "0", "  "));
    out.push_str(&meta("ncc:pageNormal", "0", "  "));
    out.push_str(&meta("ncc:pageSpecial", "0", "  "));
    out.push_str(&meta("ncc:maxPageNormal", "0", "  "));
    out.push_str(&meta(
        "ncc:tocItems",
        &(1 + sections.len()).to_string(),
        "  ",
    ));
    out.push_str(&meta("ncc:depth", "2", "  "));
    out.push_str(&meta("ncc:totalTime", &format_hms(total_time_seconds), "  "));
    out.push_str(&meta("ncc:multimediaType", "audioNcc", "  "));
    out.push_str(&meta(
        "ncc:files",
        &ncc_files_count(sections.len()).to_string(),
        "  ",
    ));
    out.push_str(&meta("ncc:kByteSize", &kbyte_size.to_string(), "  "));
    out.push_str(&meta("ncc:generator", GENERATOR_NAME, "  "));
    out.push_str(&meta("ncc:prodNotes", "0", "  "));
    out.push_str(&meta("ncc:footnotes", "0", "  "));
    out.push_str(&meta("ncc:sidebars", "0", "  "));
    out.push_str(&format!("  <title>{title}</title>\n"));
    out.push_str("</head>\n");
    out.push_str("<body>\n");
    out.push_str(&format!(
        "  <h1 class=\"title\" id=\"{TITLE_HEADING_ID}\"><a href=\"title.smil#{TITLE_PAR_ID}\">{title}</a></h1>\n"
    ));
    for (i, section) in sections.iter().enumerate() {
        let section_title = if section.title.trim().is_empty() {
            format!("Hoofdstuk {}", i + 1)
        } else {
            section.title.trim().to_string()
        };
        out.push_str(&format!(
            "  <h2 id=\"{}\"><a href=\"{}#{}\">{}</a></h2>\n",
            heading_id(i),
            chapter_smil_name(i),
            paragraph_id(i),
            xml_escape(&section_title)
        ));
    }
    out.push_str("</body>\n");
    out.push_str("</html>\n");
    out
}
