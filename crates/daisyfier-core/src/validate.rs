//! Interne validatie van de DAISY 2.02-uitvoer.
//!
//! Controleert de map tegen de eisen uit het plan: XML-welgevormdheid,
//! verplichte metadata, unieke id's, koppelingen tussen NCC en SMIL,
//! kopniveau's, bestandsgroottes, audioverwijzingen en clipduren.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};

use crate::error::Result;
use crate::model::Tools;
use crate::probe::probe_duration;
use crate::util::{format_hms, natural_cmp};

const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// Eén validatiebevinding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub file: String,
    pub message: String,
}

impl ValidationIssue {
    fn new(file: impl Into<String>, message: impl Into<String>) -> Self {
        ValidationIssue {
            file: file.into(),
            message: message.into(),
        }
    }
}

/// Rapport van de validatie.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationReport {
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn error_messages(&self) -> Vec<String> {
        self.issues
            .iter()
            .map(|i| format!("{}: {}", i.file, i.message))
            .collect()
    }
}

#[derive(Debug, Clone)]
struct Heading {
    tag: String,
    id: String,
    href_file: String,
    href_fragment: String,
}

struct Ctx {
    dir: PathBuf,
    tools: Tools,
    issues: Vec<ValidationIssue>,
}

impl Ctx {
    fn issue(&mut self, file: &str, message: impl Into<String>) {
        self.issues.push(ValidationIssue::new(file, message));
    }

    fn read(&mut self, file: &str) -> Option<String> {
        let path = self.dir.join(file);
        match std::fs::read_to_string(&path) {
            Ok(s) => Some(s),
            Err(err) => {
                self.issue(file, format!("kan bestand niet lezen: {err}"));
                None
            }
        }
    }
}

fn attr_value<'a>(node: Node<'a, 'a>, qname: &str) -> Option<&'a str> {
    if let Some(v) = node.attribute(qname) {
        return Some(v);
    }
    let (prefix, local) = qname.split_once(':')?;
    let ns = if prefix == "xml" { XML_NS } else { return None };
    node.attributes()
        .find(|a| a.name() == local && a.namespace() == Some(ns))
        .map(|a| a.value())
}

fn parse_doc<'a>(ctx: &mut Ctx, file: &str, text: &'a str) -> Option<Document<'a>> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    match Document::parse_with_options(text, options) {
        Ok(doc) => Some(doc),
        Err(err) => {
            ctx.issue(file, format!("XML is niet welgevormd: {err}"));
            None
        }
    }
}

fn collect_meta(doc: &Document<'_>) -> BTreeMap<String, String> {
    let mut metas = BTreeMap::new();
    for node in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "meta") {
        let name = node.attribute("name").map(str::trim).unwrap_or("");
        let content = node.attribute("content").unwrap_or("");
        if !name.is_empty() && !metas.contains_key(name) {
            metas.insert(name.to_string(), content.trim().to_string());
        }
    }
    metas
}

fn check_get_meta(
    ctx: &mut Ctx,
    file: &str,
    metas: &BTreeMap<String, String>,
    name: &str,
) -> Option<String> {
    match metas.get(name) {
        Some(v) if !v.is_empty() => Some(v.clone()),
        _ => {
            ctx.issue(file, format!("verplicht metadataveld '{name}' ontbreekt of is leeg"));
            None
        }
    }
}

fn check_unique_ids(ctx: &mut Ctx, file: &str, doc: &Document<'_>) {
    let mut seen: HashSet<&str> = HashSet::new();
    for node in doc.descendants().filter(|n| n.is_element()) {
        if let Some(id) = node.attribute("id") {
            if id.trim().is_empty() {
                ctx.issue(file, "element heeft een lege id");
            } else if !seen.insert(id) {
                ctx.issue(file, format!("dubbele id '{id}'"));
            }
        }
    }
}

fn parse_hms(value: &str) -> Option<u64> {
    let parts: Vec<&str> = value.trim().split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    if parts[0].is_empty() || parts[0].len() < 2 || parts[1].len() != 2 || parts[2].len() != 2 {
        return None;
    }
    let h: u64 = parts[0].parse().ok()?;
    let m: u64 = parts[1].parse().ok()?;
    let s: u64 = parts[2].parse().ok()?;
    if m >= 60 || s >= 60 {
        return None;
    }
    Some(h * 3600 + m * 60 + s)
}

fn parse_duration_attr(value: &str) -> Option<f64> {
    let v = value.trim().strip_suffix('s')?;
    let parsed: f64 = v.parse().ok()?;
    if parsed.is_finite() && parsed >= 0.0 {
        Some(parsed)
    } else {
        None
    }
}

fn parse_clip_attr(value: &str) -> Option<f64> {
    let v = value.trim();
    let v = v.strip_prefix("npt=")?;
    parse_duration_attr(v)
}

fn split_ref(src: &str) -> Option<(&str, &str)> {
    let (file, frag) = src.trim().split_once('#')?;
    if file.is_empty() || frag.is_empty() {
        None
    } else {
        Some((file, frag))
    }
}

fn validate_smil_head(
    ctx: &mut Ctx,
    file: &str,
    doc: &Document<'_>,
    layout_required: bool,
) -> BTreeMap<String, String> {
    let metas = collect_meta(doc);
    if let Some(format) = check_get_meta(ctx, file, &metas, "dc:format") {
        if format != "Daisy 2.02" {
            ctx.issue(file, format!("dc:format moet 'Daisy 2.02' zijn, gevonden '{format}'"));
        }
    }
    check_get_meta(ctx, file, &metas, "dc:title");
    check_get_meta(ctx, file, &metas, "dc:identifier");
    check_get_meta(ctx, file, &metas, "ncc:generator");

    let root = doc.root_element();
    let head = root.children().find(|n| n.is_element() && n.tag_name().name() == "head");
    let Some(head) = head else {
        ctx.issue(file, "SMIL mist een <head>-element");
        return metas;
    };
    match head.children().find(|n| n.is_element() && n.tag_name().name() == "title") {
        Some(title) => {
            if title.text().map(str::trim).unwrap_or("").is_empty() {
                ctx.issue(file, "<title> is leeg");
            }
        }
        None => ctx.issue(file, "SMIL mist een <title>-element in <head>"),
    }
    if layout_required {
        let has_region = head
            .descendants()
            .any(|n| n.is_element() && n.tag_name().name() == "region" && n.attribute("id") == Some("txtView"));
        if !has_region {
            ctx.issue(file, "SMIL mist <layout><region id=\"txtView\" /></layout>");
        }
    }
    metas
}

fn validate_doc_root(ctx: &mut Ctx, file: &str, doc: &Document<'_>, expected_root: &str) {
    if doc.root_element().tag_name().name() != expected_root {
        ctx.issue(
            file,
            format!(
                "hoofdelement moet <{expected_root}> zijn, gevonden <{}>",
                doc.root_element().tag_name().name()
            ),
        );
    }
    check_unique_ids(ctx, file, doc);
}

struct NccInfo {
    headings: Vec<Heading>,
    metas: BTreeMap<String, String>,
}

fn validate_ncc(ctx: &mut Ctx, text: &str) -> Option<NccInfo> {
    let file = "ncc.html";
    let doc = parse_doc(ctx, file, text)?;
    if doc.root_element().tag_name().name() != "html" {
        ctx.issue(file, "hoofdelement moet <html> zijn");
        return None;
    }
    check_unique_ids(ctx, file, &doc);
    let root = doc.root_element();
    let lang = attr_value(root, "xml:lang");
    let lang_attr = root.attribute("lang");
    if lang.map(str::trim).unwrap_or("").is_empty() {
        ctx.issue(file, "html mist xml:lang");
    }
    if lang_attr.map(str::trim).unwrap_or("").is_empty() {
        ctx.issue(file, "html mist lang");
    }
    if let (Some(a), Some(b)) = (lang, lang_attr) {
        if a.trim() != b.trim() {
            ctx.issue(file, "xml:lang en lang verschillen van elkaar");
        }
    }

    let metas = collect_meta(&doc);
    let title = check_get_meta(ctx, file, &metas, "dc:title");
    let date = check_get_meta(ctx, file, &metas, "dc:date");
    let format = check_get_meta(ctx, file, &metas, "dc:format");
    let identifier = check_get_meta(ctx, file, &metas, "dc:identifier");
    let language = check_get_meta(ctx, file, &metas, "dc:language");
    let publisher = check_get_meta(ctx, file, &metas, "dc:publisher");
    let charset = check_get_meta(ctx, file, &metas, "ncc:charset");
    let total_time = check_get_meta(ctx, file, &metas, "ncc:totalTime");
    let toc_items = check_get_meta(ctx, file, &metas, "ncc:tocItems");
    let depth = check_get_meta(ctx, file, &metas, "ncc:depth");
    let multimedia = check_get_meta(ctx, file, &metas, "ncc:multimediaType");
    let files = check_get_meta(ctx, file, &metas, "ncc:files");
    let kbytes = check_get_meta(ctx, file, &metas, "ncc:kByteSize");
    let generator = check_get_meta(ctx, file, &metas, "ncc:generator");

    if format.as_deref() != Some("Daisy 2.02") {
        ctx.issue(file, "dc:format moet 'Daisy 2.02' zijn");
    }
    if charset.as_deref().map(str::to_lowercase).as_deref() != Some("utf-8") {
        ctx.issue(file, "ncc:charset moet 'utf-8' zijn");
    }
    if multimedia.as_deref() != Some("audioNcc") {
        ctx.issue(file, "ncc:multimediaType moet 'audioNcc' zijn");
    }
    if depth.as_deref() != Some("2") {
        ctx.issue(file, "ncc:depth moet 2 zijn");
    }
    for key in ["ncc:pageFront", "ncc:pageNormal", "ncc:pageSpecial", "ncc:maxPageNormal"] {
        match metas.get(key) {
            Some(v) if v == "0" => {}
            Some(v) => ctx.issue(file, format!("{key} moet 0 zijn, gevonden '{v}'")),
            None => ctx.issue(file, format!("verplicht metadataveld '{key}' ontbreekt")),
        }
    }
    for key in ["ncc:prodNotes", "ncc:footnotes", "ncc:sidebars"] {
        if let Some(v) = metas.get(key) {
            if v != "0" {
                ctx.issue(file, format!("{key} moet 0 zijn, gevonden '{v}'"));
            }
        }
    }
    if let Some(t) = &total_time {
        if parse_hms(t).is_none() {
            ctx.issue(file, format!("ncc:totalTime heeft ongeldig formaat: '{t}'"));
        }
    }
    if let Some(g) = &generator {
        if !g.starts_with("Daisyfier ") {
            ctx.issue(file, format!("ncc:generator moet met 'Daisyfier ' beginnen, gevonden '{g}'"));
        }
    }
    if let Some(v) = &language {
        if let Some(l) = lang {
            if l.trim() != v.as_str() {
                ctx.issue(file, "dc:language en xml:lang verschillen van elkaar");
            }
        }
    }
    if let Some(t) = &title {
        if let Some(ht) = doc
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "title")
            .and_then(|n| n.text())
        {
            if ht.trim() != t.as_str() {
                ctx.issue(file, "HTML <title> en dc:title verschillen");
            }
        }
    }
    let _ = (date, identifier, publisher, language);

    // Body en koppen.
    let body = root.children().find(|n| n.is_element() && n.tag_name().name() == "body");
    let Some(body) = body else {
        ctx.issue(file, "ncc.html mist een <body>-element");
        return Some(NccInfo { headings: Vec::new(), metas });
    };
    let first_element = body.children().find(|n| n.is_element());
    match first_element {
        Some(el) if el.tag_name().name() == "h1" && has_class(el, "title") => {}
        _ => ctx.issue(file, "eerste element in <body> moet <h1 class=\"title\"> zijn"),
    }

    let mut headings = Vec::new();
    let mut h1_count = 0usize;
    for node in body.descendants().filter(|n| n.is_element()) {
        let tag = node.tag_name().name();
        if !matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
            continue;
        }
        let id = node.attribute("id").unwrap_or("").trim().to_string();
        if id.is_empty() {
            ctx.issue(file, format!("<{tag}> mist een id"));
        }
        if tag == "h1" {
            h1_count += 1;
            if headings.iter().any(|h: &Heading| h.tag == "h2") {
                ctx.issue(file, "h1 mag niet na een h2 komen");
            }
            if !has_class(node, "title") {
                ctx.issue(file, "h1 moet class=\"title\" hebben");
            }
        } else if tag == "h2" {
            if h1_count != 1 {
                ctx.issue(file, "h2 zonder voorafgaande h1");
            }
        } else {
            ctx.issue(file, format!("ongeldige kop <{tag}>: alleen h1 (titel) en h2 (hoofdstukken) zijn toegestaan"));
        }
        let anchor = node.children().find(|n| n.is_element() && n.tag_name().name() == "a");
        let Some(anchor) = anchor else {
            ctx.issue(file, format!("<{tag}> id='{id}' mist een <a href>-verwijzing"));
            continue;
        };
        let href = anchor.attribute("href").unwrap_or("").trim();
        let Some((href_file, href_fragment)) = split_ref(href) else {
            ctx.issue(file, format!("<{tag}> id='{id}' heeft een ongeldige href '{href}'"));
            continue;
        };
        let text = anchor.text().unwrap_or("").trim().to_string();
        if text.is_empty() {
            ctx.issue(file, format!("<{tag}> id='{id}' heeft geen linktekst"));
        }
        if tag == "h1" && href_file != "title.smil" {
            ctx.issue(file, "h1 moet naar title.smil verwijzen");
        }
        if tag == "h2" && href_file == "title.smil" {
            ctx.issue(file, "h2 mag niet naar title.smil verwijzen");
        }
        headings.push(Heading {
            tag: tag.to_string(),
            id,
            href_file: href_file.to_string(),
            href_fragment: href_fragment.to_string(),
        });
    }
    if h1_count != 1 {
        ctx.issue(file, format!("ncc.html moet precies één h1 hebben, gevonden {h1_count}"));
    }
    if headings.first().map(|h| h.tag.as_str()) != Some("h1") {
        ctx.issue(file, "het eerste NCC-item moet de titel (h1.title) zijn");
    }
    if headings.len() <= 1 {
        ctx.issue(file, "ncc.html bevat geen hoofdstukken (h2)");
    }
    let toc = headings.len();
    let declared_toc = toc_items.as_deref().and_then(|v| v.parse::<usize>().ok());
    match declared_toc {
        Some(v) if v == toc => {}
        Some(v) => ctx.issue(file, format!("ncc:tocItems is {v}, maar er zijn {toc} koppen")),
        None if toc_items.is_some() => ctx.issue(file, "ncc:tocItems is geen geldig getal"),
        None => {}
    }
    let section_count = toc.saturating_sub(1);
    let expected_files = 3 + 2 * section_count;
    let declared_files = files.as_deref().and_then(|v| v.parse::<usize>().ok());
    match declared_files {
        Some(v) if v == expected_files => {}
        Some(v) => ctx.issue(
            file,
            format!("ncc:files is {v}, maar 3 + 2×{section_count} = {expected_files}"),
        ),
        None if files.is_some() => ctx.issue(file, "ncc:files is geen geldig getal"),
        None => {}
    }
    if let Some(v) = kbytes.as_deref() {
        if v.parse::<u64>().is_err() {
            ctx.issue(file, "ncc:kByteSize is geen geldig getal");
        }
    }

    // Bestanden en groottes in de boekmap.
    match list_regular_files(&ctx.dir) {
        Ok(list) => {
            let count = list.len();
            let bytes: u64 = list
                .iter()
                .filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len()))
                .sum();
            let expected_kb = bytes.div_ceil(1024);
            if let Some(v) = files.as_deref().and_then(|v| v.parse::<usize>().ok()) {
                if v != count {
                    ctx.issue(
                        file,
                        format!("ncc:files is {v}, maar de map bevat {count} bestanden"),
                    );
                }
            }
            if let Some(v) = kbytes.as_deref().and_then(|v| v.parse::<u64>().ok()) {
                if v != expected_kb {
                    ctx.issue(
                        file,
                        format!("ncc:kByteSize is {v}, maar {bytes} bytes komt neer op {expected_kb} KiB"),
                    );
                }
            }
        }
        Err(err) => ctx.issue(file, format!("kan boekmap niet opsommen: {err}")),
    }

    Some(NccInfo { headings, metas })
}

fn has_class(node: Node<'_, '_>, class: &str) -> bool {
    node.attribute("class")
        .map(|c| c.split_whitespace().any(|part| part == class))
        .unwrap_or(false)
}

fn list_regular_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.path().is_file() {
            files.push(entry.path());
        }
    }
    files.sort_by(|a, b| {
        natural_cmp(
            &a.file_name().unwrap_or_default().to_string_lossy(),
            &b.file_name().unwrap_or_default().to_string_lossy(),
        )
    });
    Ok(files)
}

fn validate_title_smil(ctx: &mut Ctx, ncc: &NccInfo) -> Option<()> {
    let file = "title.smil";
    let text = ctx.read(file)?;
    let doc = parse_doc(ctx, file, &text)?;
    validate_doc_root(ctx, file, &doc, "smil");
    validate_smil_head(ctx, file, &doc, true);

    let title_heading = ncc.headings.iter().find(|h| h.tag == "h1")?;
    if title_heading.href_file != "title.smil" {
        ctx.issue("ncc.html", "h1 verwijst niet naar title.smil");
    }

    if doc.descendants().any(|n| n.is_element() && n.tag_name().name() == "audio") {
        ctx.issue(file, "title.smil mag geen <audio> bevatten");
    }
    let seq = doc
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "seq");
    let Some(seq) = seq else {
        ctx.issue(file, "title.smil mist een <seq>");
        return Some(());
    };
    match seq.attribute("dur").and_then(parse_duration_attr) {
        Some(d) if d.abs() < 1e-9 => {}
        Some(d) => ctx.issue(file, format!("title.smil <seq dur> moet 0.000s zijn, gevonden {d}")),
        None => ctx.issue(file, "title.smil <seq> mist een geldige dur"),
    }
    let first_par = seq.children().find(|n| n.is_element() && n.tag_name().name() == "par");
    let Some(par) = first_par else {
        ctx.issue(file, "title.smil mist een <par>");
        return Some(());
    };
    if par.attribute("endsync") != Some("last") {
        ctx.issue(file, "title.smil <par> moet endsync=\"last\" hebben");
    }
    let par_id = par.attribute("id").unwrap_or("");
    if par_id != title_heading.href_fragment {
        ctx.issue(
            file,
            format!(
                "title.smil par-id '{par_id}' komt niet overeen met ncc.html#{} href-fragment '{}'",
                title_heading.id, title_heading.href_fragment
            ),
        );
    }
    let texts: Vec<Node<'_, '_>> = par
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "text")
        .collect();
    if texts.len() != 1 {
        ctx.issue(file, "title.smil <par> moet precies één <text> bevatten");
    }
    for t in texts {
        let src = t.attribute("src").unwrap_or("");
        match split_ref(src) {
            Some(("ncc.html", frag)) if frag == title_heading.id => {}
            Some((target, frag)) => ctx.issue(
                file,
                format!(
                    "title.smil <text src='{src}'> moet naar ncc.html#{} verwijzen (doel: {target}#{frag})",
                    title_heading.id
                ),
            ),
            None => ctx.issue(file, format!("title.smil <text> heeft ongeldige src '{src}'")),
        }
    }
    Some(())
}

fn validate_chapter_smil(
    ctx: &mut Ctx,
    file: &str,
    heading: &Heading,
    expected_elapsed_seconds: f64,
) -> Option<f64> {
    let text = ctx.read(file)?;
    let doc = parse_doc(ctx, file, &text)?;
    validate_doc_root(ctx, file, &doc, "smil");
    let metas = validate_smil_head(ctx, file, &doc, true);
    let time_in = check_get_meta(ctx, file, &metas, "ncc:timeInThisSmil");
    let elapsed = check_get_meta(ctx, file, &metas, "ncc:totalElapsedTime");

    let seq = doc
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "seq");
    let Some(seq) = seq else {
        ctx.issue(file, "hoofdstuk-SMIL mist een <seq>");
        return None;
    };
    let seq_dur = seq.attribute("dur").and_then(parse_duration_attr);
    if seq_dur.is_none() {
        ctx.issue(file, "hoofdstuk-SMIL <seq> mist een geldige dur");
    }
    let par = seq.children().find(|n| n.is_element() && n.tag_name().name() == "par");
    let Some(par) = par else {
        ctx.issue(file, "hoofdstuk-SMIL mist een <par>");
        return None;
    };
    if par.attribute("endsync") != Some("last") {
        ctx.issue(file, "hoofdstuk-SMIL <par> moet endsync=\"last\" hebben");
    }
    let par_id = par.attribute("id").unwrap_or("").to_string();
    if par_id != heading.href_fragment {
        ctx.issue(
            file,
            format!(
                "par-id '{par_id}' komt niet overeen met href-fragment '{}' in ncc.html",
                heading.href_fragment
            ),
        );
    }
    let texts: Vec<Node<'_, '_>> = par
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "text")
        .collect();
    let audios: Vec<Node<'_, '_>> = par
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "audio")
        .collect();
    if texts.is_empty() {
        ctx.issue(file, "hoofdstuk-SMIL <par> mist een <text>");
    }
    if audios.is_empty() {
        ctx.issue(file, "hoofdstuk-SMIL <par> mist een <audio>");
    }
    for t in &texts {
        let src = t.attribute("src").unwrap_or("");
        match split_ref(src) {
            Some(("ncc.html", frag)) if frag == heading.id => {}
            _ => ctx.issue(
                file,
                format!("<text src='{src}'> moet naar ncc.html#{} verwijzen", heading.id),
            ),
        }
    }
    let mut clip_duration: Option<f64> = None;
    for a in &audios {
        let src = a.attribute("src").unwrap_or("");
        if src.is_empty() || src.contains('/') || src.contains('\\') {
            ctx.issue(file, format!("ongeldige audio-src '{src}'"));
        } else {
            let audio_path = ctx.dir.join(src);
            if !audio_path.is_file() {
                ctx.issue(file, format!("audiobestand '{src}' bestaat niet"));
            } else {
                let begin = a.attribute("clip-begin").and_then(parse_clip_attr);
                let end = a.attribute("clip-end").and_then(parse_clip_attr);
                match (begin, end) {
                    (Some(b), Some(e)) if e > b && b >= 0.0 => {
                        clip_duration = Some(clip_duration.map_or(e - b, |d: f64| d.max(e - b)));
                        match probe_duration(&audio_path, &ctx.tools) {
                            Ok(actual) => {
                                if e > actual + 0.002 {
                                    ctx.issue(
                                        file,
                                        format!(
                                            "clip-end {e:.3}s is langer dan de audioduur {actual:.3}s van '{src}'"
                                        ),
                                    );
                                }
                                if (e - actual).abs() > 0.25 {
                                    ctx.issue(
                                        file,
                                        format!(
                                            "clip-end {e:.3}s wijkt te veel af van de audioduur {actual:.3}s van '{src}'"
                                        ),
                                    );
                                }
                            }
                            Err(err) => ctx.issue(
                                file,
                                format!("kon de duur van '{src}' niet bepalen: {err}"),
                            ),
                        }
                    }
                    _ => ctx.issue(file, "ongeldige of ontbrekende clip-begin/clip-end"),
                }
            }
        }
    }
    let duration = clip_duration.unwrap_or(0.0);
    if let Some(sd) = seq_dur {
        if (sd - duration).abs() > 0.01 {
            ctx.issue(
                file,
                format!("seq dur {sd:.3}s komt niet overeen met clipduur {duration:.3}s"),
            );
        }
    }
    if let Some(t) = time_in {
        if parse_hms(&t) != Some(duration.round() as u64) {
            ctx.issue(
                file,
                format!(
                    "ncc:timeInThisSmil '{t}' komt niet overeen met de duur ({}), verwacht {}",
                    duration,
                    format_hms(duration)
                ),
            );
        }
    }
    if let Some(t) = elapsed {
        if parse_hms(&t) != Some(expected_elapsed_seconds.round() as u64) {
            ctx.issue(
                file,
                format!(
                    "ncc:totalElapsedTime '{t}' komt niet overeen met de som van vorige secties ({}), verwacht {}",
                    expected_elapsed_seconds,
                    format_hms(expected_elapsed_seconds)
                ),
            );
        }
    }
    Some(duration)
}

fn validate_master_smil(
    ctx: &mut Ctx,
    ncc: &NccInfo,
    expected_refs: &[String],
    total_time: f64,
) -> Option<()> {
    let file = "master.smil";
    let text = ctx.read(file)?;
    let doc = parse_doc(ctx, file, &text)?;
    validate_doc_root(ctx, file, &doc, "smil");
    let metas = validate_smil_head(ctx, file, &doc, false);
    let time_in = check_get_meta(ctx, file, &metas, "ncc:timeInThisSmil");
    if let Some(t) = time_in {
        if parse_hms(&t) != Some(total_time.round() as u64) {
            ctx.issue(
                file,
                format!(
                    "ncc:timeInThisSmil '{t}' komt niet overeen met de totale duur ({})",
                    format_hms(total_time)
                ),
            );
        }
    }
    let refs: Vec<String> = doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "ref")
        .map(|n| n.attribute("src").unwrap_or("").to_string())
        .collect();
    for r in &refs {
        if r.is_empty() || !ctx.dir.join(r).is_file() {
            ctx.issue(file, format!("<ref src='{r}'> verwijst naar een niet-bestaand bestand"));
        }
    }
    if refs != expected_refs {
        ctx.issue(
            file,
            format!(
                "refs komen niet overeen met de leesvolgorde; verwacht {:?}, gevonden {:?}",
                expected_refs, refs
            ),
        );
    }
    let _ = &ncc.headings;
    Some(())
}

/// Valideert een DAISY 2.02-boekmap met de standaard ffprobe-locatie.
pub fn validate_daisy_dir(dir: &Path) -> Result<ValidationReport> {
    validate_daisy_dir_with_tools(dir, &Tools::default())
}

/// Valideert een DAISY 2.02-boekmap met expliciete toolpaden.
pub fn validate_daisy_dir_with_tools(dir: &Path, tools: &Tools) -> Result<ValidationReport> {
    let mut ctx = Ctx {
        dir: dir.to_path_buf(),
        tools: tools.clone(),
        issues: Vec::new(),
    };
    if !dir.is_dir() {
        ctx.issue(".", format!("map '{}' bestaat niet", dir.display()));
        return Ok(ValidationReport { issues: ctx.issues });
    }
    for required in ["ncc.html", "master.smil", "title.smil"] {
        if !dir.join(required).is_file() {
            ctx.issue(required, "verplicht bestand ontbreekt");
        }
    }

    let ncc_text = ctx.read("ncc.html");
    let Some(ncc_text) = ncc_text else {
        return Ok(ValidationReport { issues: ctx.issues });
    };
    let Some(ncc) = validate_ncc(&mut ctx, &ncc_text) else {
        return Ok(ValidationReport { issues: ctx.issues });
    };
    if ncc.headings.is_empty() {
        return Ok(ValidationReport { issues: ctx.issues });
    }

    validate_title_smil(&mut ctx, &ncc);

    // Hoofdstukken in NCC-volgorde valideren.
    let mut expected_refs: Vec<String> = vec!["title.smil".to_string()];
    let mut seen_h2: HashSet<String> = HashSet::new();
    let mut elapsed = 0.0_f64;
    for heading in ncc.headings.iter().filter(|h| h.tag == "h2") {
        let smil = &heading.href_file;
        expected_refs.push(smil.clone());
        if !seen_h2.insert(smil.clone()) {
            ctx.issue("ncc.html", format!("hoofdstuk-SMIL '{smil}' wordt meerdere keren genoemd"));
            continue;
        }
        if !smil.ends_with(".smil") || smil.contains('/') || smil.contains('\\') {
            ctx.issue("ncc.html", format!("ongeldige SMIL-verwijzing '{smil}'"));
            continue;
        }
        if !dir.join(smil).is_file() {
            ctx.issue(smil, "bestand waarnaar ncc.html verwijst ontbreekt");
            continue;
        }
        let Some(duration) = validate_chapter_smil(&mut ctx, smil, heading, elapsed) else {
            continue;
        };
        elapsed += duration;
    }

    // SMIL-bestanden die niet in ncc.html voorkomen.
    if let Ok(files) = list_regular_files(dir) {
        for path in &files {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            if name.starts_with("ch") && name.ends_with(".smil") && !seen_h2.contains(&name) {
                ctx.issue(&name, "hoofdstuk-SMIL wordt niet genoemd in ncc.html");
            }
            if name.starts_with("ch")
                && name.ends_with(".mp3")
                && !files.iter().any(|p| {
                    let n = p.file_name().unwrap_or_default().to_string_lossy();
                    n == format!("{}.smil", &name[..name.len() - 4])
                })
            {
                ctx.issue(&name, "hoofdstuk-MP3 heeft geen bijbehorende SMIL");
            }
        }
    }

    let total_time_seconds = elapsed;
    if let Some(total) = ncc.metas.get("ncc:totalTime").and_then(|t| parse_hms(t)) {
        if total != total_time_seconds.round() as u64 {
            ctx.issue(
                "ncc.html",
                format!(
                    "ncc:totalTime is {}, maar de som van hoofdstukduren is {} ({:.3}s)",
                    ncc.metas.get("ncc:totalTime").map(String::as_str).unwrap_or(""),
                    format_hms(total_time_seconds),
                    total_time_seconds
                ),
            );
        }
    }

    validate_master_smil(&mut ctx, &ncc, &expected_refs, total_time_seconds);

    Ok(ValidationReport { issues: ctx.issues })
}
