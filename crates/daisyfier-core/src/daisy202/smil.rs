//! Genereren van SMIL 1.0-bestanden: `title.smil`, `chNNN.smil` en `master.smil`.

use crate::model::{BookMetadata, Section};
use crate::util::{format_hms, format_npt, format_secs, xml_escape};

use super::ncc::{
    audio_id, chapter_smil_name, heading_id, paragraph_id, text_id, GENERATOR_NAME,
    TITLE_HEADING_ID, TITLE_PAR_ID, TITLE_TEXT_ID,
};

const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
const SMIL_DOCTYPE: &str = "<!DOCTYPE smil PUBLIC \"-//W3C//DTD SMIL 1.0//EN\" \"http://www.w3.org/TR/REC-smil/SMIL10.dtd\">\n";

fn meta_line(indent: &str, name: &str, content: &str) -> String {
    format!(
        "{indent}<meta name=\"{}\" content=\"{}\" />\n",
        xml_escape(name),
        xml_escape(content)
    )
}

fn head_start(out: &mut String, md: &BookMetadata) {
    out.push_str("  <head>\n");
    out.push_str(&meta_line("    ", "dc:format", "Daisy 2.02"));
    out.push_str(&meta_line("    ", "dc:title", &md.title));
    out.push_str(&meta_line("    ", "dc:identifier", &md.identifier));
}

fn head_end(out: &mut String, title: &str) {
    out.push_str(&meta_line("    ", "ncc:generator", GENERATOR_NAME));
    out.push_str(&format!("    <title>{}</title>\n", xml_escape(title)));
    out.push_str("    <layout>\n      <region id=\"txtView\" />\n    </layout>\n");
    out.push_str("  </head>\n");
}

/// Rendert `title.smil`: één `<par>` met alleen een tekstverwijzing naar de
/// titelkop in `ncc.html` (geen audio), zodat de titelsectie eerst komt.
pub fn render_title_smil(metadata: &BookMetadata) -> String {
    let md = metadata.normalized();
    let mut out = String::new();
    out.push_str(XML_DECL);
    out.push_str(SMIL_DOCTYPE);
    out.push_str("<smil>\n");
    head_start(&mut out, &md);
    head_end(&mut out, &md.title);
    out.push_str("  <body>\n");
    out.push_str("    <seq dur=\"0.000s\">\n");
    out.push_str(&format!(
        "      <par endsync=\"last\" id=\"{TITLE_PAR_ID}\">\n"
    ));
    out.push_str(&format!(
        "        <text src=\"ncc.html#{TITLE_HEADING_ID}\" id=\"{TITLE_TEXT_ID}\" />\n"
    ));
    out.push_str("      </par>\n");
    out.push_str("    </seq>\n");
    out.push_str("  </body>\n");
    out.push_str("</smil>\n");
    out
}

/// Rendert `chNNN.smil` voor één sectie.
pub fn render_chapter_smil(
    metadata: &BookMetadata,
    index_zero_based: usize,
    section: &Section,
    elapsed_before_seconds: f64,
) -> String {
    let md = metadata.normalized();
    let section_title = if section.title.trim().is_empty() {
        format!("Hoofdstuk {}", index_zero_based + 1)
    } else {
        section.title.trim().to_string()
    };
    let duration = section.effective_duration();
    let audio_file = section
        .output_file
        .clone()
        .unwrap_or_else(|| super::ncc::chapter_mp3_name(index_zero_based));
    let mut out = String::new();
    out.push_str(XML_DECL);
    out.push_str(SMIL_DOCTYPE);
    out.push_str("<smil>\n");
    head_start(&mut out, &md);
    out.push_str(&meta_line(
        "    ",
        "ncc:totalElapsedTime",
        &format_hms(elapsed_before_seconds),
    ));
    out.push_str(&meta_line(
        "    ",
        "ncc:timeInThisSmil",
        &format_hms(duration),
    ));
    head_end(&mut out, &section_title);
    out.push_str("  <body>\n");
    out.push_str(&format!("    <seq dur=\"{}\">\n", format_secs(duration)));
    out.push_str(&format!(
        "      <par endsync=\"last\" id=\"{}\">\n",
        paragraph_id(index_zero_based)
    ));
    out.push_str(&format!(
        "        <text src=\"ncc.html#{}\" id=\"{}\" />\n",
        heading_id(index_zero_based),
        text_id(index_zero_based)
    ));
    out.push_str(&format!(
        "        <audio src=\"{}\" id=\"{}\" clip-begin=\"{}\" clip-end=\"{}\" />\n",
        xml_escape(&audio_file),
        audio_id(index_zero_based),
        format_npt(0.0),
        format_npt(duration)
    ));
    out.push_str("      </par>\n");
    out.push_str("    </seq>\n");
    out.push_str("  </body>\n");
    out.push_str("</smil>\n");
    out
}

/// Rendert `master.smil` met een `<ref>` naar elk SMIL-bestand in leesvolgorde.
pub fn render_master_smil(
    metadata: &BookMetadata,
    section_count: usize,
    total_time_seconds: f64,
) -> String {
    let md = metadata.normalized();
    let mut out = String::new();
    out.push_str(XML_DECL);
    out.push_str(SMIL_DOCTYPE);
    out.push_str("<smil>\n");
    out.push_str("  <head>\n");
    out.push_str(&meta_line("    ", "dc:title", &md.title));
    out.push_str(&meta_line("    ", "dc:identifier", &md.identifier));
    out.push_str(&meta_line("    ", "dc:format", "Daisy 2.02"));
    out.push_str(&meta_line(
        "    ",
        "ncc:timeInThisSmil",
        &format_hms(total_time_seconds),
    ));
    out.push_str(&meta_line("    ", "ncc:generator", GENERATOR_NAME));
    out.push_str(&format!("    <title>{}</title>\n", xml_escape(&md.title)));
    out.push_str("  </head>\n");
    out.push_str("  <body>\n");
    out.push_str("    <seq>\n");
    out.push_str("      <ref src=\"title.smil\" />\n");
    for i in 0..section_count {
        out.push_str(&format!(
            "      <ref src=\"{}\" />\n",
            chapter_smil_name(i)
        ));
    }
    out.push_str("    </seq>\n");
    out.push_str("  </body>\n");
    out.push_str("</smil>\n");
    out
}
