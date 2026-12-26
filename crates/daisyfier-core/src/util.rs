//! Hulpfuncties: slugs, natuurlijke sortering, tijdsformattering en XML-escaping.

use std::cmp::Ordering;
use std::path::Path;

/// Maakt een veilige ASCII-slug met alleen `[a-z0-9_-]`.
///
/// Niet-ASCII tekens worden getranslitereerd (bijv. `Café` → `cafe`). Spaties en
/// leestekens worden samengevoegd tot streepjes. Een lege uitkomst wordt `boek`.
pub fn slugify(input: &str) -> String {
    let ascii = deunicode::deunicode(input).to_lowercase();
    let mut out = String::new();
    let mut pending_separator = false;
    for ch in ascii.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            if pending_separator && !out.is_empty() {
                out.push('-');
            }
            pending_separator = false;
            out.push(ch);
        } else {
            pending_separator = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.len() > 80 {
        out.truncate(80);
        while out.ends_with('-') {
            out.pop();
        }
    }
    if out.is_empty() {
        "boek".to_string()
    } else {
        out
    }
}

/// Maakt een bestandsnaam veilig: alleen `[a-z0-9._-]`, zonder paden.
pub fn safe_file_name(input: &str) -> String {
    let slug = slugify(input);
    if slug.is_empty() {
        "bestand".to_string()
    } else {
        slug
    }
}

/// Vergelijkt twee teksten "natuurlijk": `2` komt voor `10`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.char_indices().peekable();
    let mut bi = b.char_indices().peekable();
    let mut a_case_insensitive_tie = Ordering::Equal;

    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return a_case_insensitive_tie,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some((_, ac)), Some((_, bc))) => {
                if ac.is_ascii_digit() && bc.is_ascii_digit() {
                    let (a_num, a_next) = take_digits(a, ai);
                    let (b_num, b_next) = take_digits(b, bi);
                    // Leidende nullen tellen niet mee voor de numerieke waarde.
                    let a_trim = a_num.trim_start_matches('0');
                    let b_trim = b_num.trim_start_matches('0');
                    let ord = a_trim
                        .len()
                        .cmp(&b_trim.len())
                        .then_with(|| a_trim.cmp(b_trim));
                    if ord != Ordering::Equal {
                        return ord;
                    }
                    // Bij gelijke waarde: minder leidende nullen eerst.
                    let ord = a_num.len().cmp(&b_num.len());
                    if ord != Ordering::Equal {
                        return ord;
                    }
                    ai = a_next;
                    bi = b_next;
                } else {
                    let a_low = ac.to_lowercase().next().unwrap_or(ac);
                    let b_low = bc.to_lowercase().next().unwrap_or(bc);
                    match a_low.cmp(&b_low) {
                        Ordering::Equal => {
                            if a_case_insensitive_tie == Ordering::Equal {
                                a_case_insensitive_tie = ac.cmp(&bc);
                            }
                            ai.next();
                            bi.next();
                        }
                        other => return other,
                    }
                }
            }
        }
    }
}

fn take_digits<'a>(
    s: &'a str,
    mut iter: std::iter::Peekable<std::str::CharIndices<'a>>,
) -> (&'a str, std::iter::Peekable<std::str::CharIndices<'a>>) {
    let start = match iter.peek() {
        Some((idx, _)) => *idx,
        None => return ("", iter),
    };
    let mut end = start;
    while let Some((idx, ch)) = iter.peek().copied() {
        if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
            iter.next();
        } else {
            break;
        }
    }
    (&s[start..end], iter)
}

/// Sorteert paden natuurlijk op bestandsnaam.
pub fn sort_paths_natural(paths: &mut [std::path::PathBuf]) {
    paths.sort_by(|a, b| {
        let an = a.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let bn = b.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        natural_cmp(&an, &bn).then_with(|| a.cmp(b))
    });
}

/// Formatteert seconden als `uu:mm:ss` (afgerond op hele seconden).
pub fn format_hms(seconds: f64) -> String {
    let total = if seconds.is_finite() && seconds > 0.0 {
        seconds.round() as u64
    } else {
        0
    };
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

/// Formatteert seconden met drie decimalen en een `s`-achtervoegsel voor SMIL.
pub fn format_secs(seconds: f64) -> String {
    let v = sanitize_seconds(seconds);
    format!("{v:.3}s")
}

/// Formatteert een SMIL `clip-begin`/`clip-end`-waarde.
pub fn format_npt(seconds: f64) -> String {
    let v = sanitize_seconds(seconds);
    format!("npt={v:.3}s")
}

fn sanitize_seconds(seconds: f64) -> f64 {
    if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        0.0
    }
}

/// Escapet tekst voor gebruik in XML-tekstinhoud en attributen.
pub fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // XML 1.0 staat sommige stuurtekens niet toe; vervang ze door een spatie.
            c if (c as u32) < 0x20 && c != '\n' && c != '\r' && c != '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Maakt een titel schoon die uit een bestandsnaam komt.
///
/// Verwijdert een voorloopnummer (`01 - `, `02. `, `03_`) en vervangt liggende
/// streepjes door spaties. De oorspronkelijke tekens (inclusief Unicode) blijven behouden.
pub fn clean_title_from_filename(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let trimmed = stem.trim();
    let stripped = strip_track_prefix(trimmed).unwrap_or_else(|| trimmed.to_string());
    let mut title = stripped.replace('_', " ");
    title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        stem
    } else {
        title
    }
}

fn strip_track_prefix(s: &str) -> Option<String> {
    let digits_end = s.find(|c: char| !c.is_ascii_digit())?;
    if digits_end == 0 {
        return None;
    }
    let rest = &s[digits_end..];
    let sep_count = rest
        .chars()
        .take_while(|c| matches!(c, ' ' | '-' | '.' | '_') || c.is_whitespace())
        .count();
    if sep_count == 0 {
        return None;
    }
    let rest: String = rest.chars().skip(sep_count).collect();
    let cleaned = rest.trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_basic() {
        assert_eq!(slugify("De Reis van Café & Co!"), "de-reis-van-cafe-co");
        assert_eq!(slugify("  Mijn_Boek--1  "), "mijn-boek-1");
        assert_eq!(slugify("!!!"), "boek");
        assert_eq!(slugify("ÄÖÜ ß æøå"), "aou-ss-aeoa");
    }

    #[test]
    fn slug_truncates_at_80() {
        let s = slugify(&"a".repeat(200));
        assert_eq!(s.len(), 80);
    }

    #[test]
    fn natural_sorting() {
        let mut v = vec!["hoofdstuk 10.mp3", "hoofdstuk 2.mp3", "hoofdstuk 1.mp3", "Hoofdstuk 2.mp3"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v[0], "hoofdstuk 1.mp3");
        assert_eq!(v[3], "hoofdstuk 10.mp3");
        assert_eq!(natural_cmp("a2", "a10"), Ordering::Less);
        assert_eq!(natural_cmp("02", "2"), Ordering::Greater);
        assert_eq!(natural_cmp("a", "a"), Ordering::Equal);
    }

    #[test]
    fn hms() {
        assert_eq!(format_hms(0.0), "00:00:00");
        assert_eq!(format_hms(59.4), "00:00:59");
        assert_eq!(format_hms(59.6), "00:01:00");
        assert_eq!(format_hms(3661.0), "01:01:01");
    }

    #[test]
    fn xml_escaping() {
        assert_eq!(xml_escape("a & b < c > d \"e\" 'f'"), "a &amp; b &lt; c &gt; d &quot;e&quot; &apos;f&apos;");
        assert_eq!(xml_escape("naam\nregel"), "naam\nregel");
    }

    #[test]
    fn track_prefix() {
        assert_eq!(clean_title_from_filename(Path::new("01 - Inleiding.mp3")), "Inleiding");
        assert_eq!(clean_title_from_filename(Path::new("02_Derde_hoofdstuk.mp3")), "Derde hoofdstuk");
        assert_eq!(clean_title_from_filename(Path::new("1984.mp3")), "1984");
        assert_eq!(clean_title_from_filename(Path::new("03 - .mp3")), "03 -");
        assert_eq!(clean_title_from_filename(Path::new("Café ünïcode.mp3")), "Café ünïcode");
    }
}
