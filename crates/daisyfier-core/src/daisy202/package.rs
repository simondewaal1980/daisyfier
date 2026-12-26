//! ZIP-verpakking en bestandsgroottes voor het DAISY-boek.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::error::{CoreError, Result};
use crate::model::CancelToken;

/// Berekent `ncc:kByteSize`: de som van alle boekbestanden in KiB, naar boven afgerond.
pub fn kbyte_size(total_bytes: u64) -> u64 {
    total_bytes.div_ceil(1024)
}

/// Geeft alle bestanden in de boekmap in de gewenste ZIP-volgorde terug:
/// eerst `ncc.html`, dan `master.smil`, dan `title.smil`, daarna de rest.
pub fn book_files(book_dir: &Path) -> Result<Vec<PathBuf>> {
    let entries = std::fs::read_dir(book_dir)
        .map_err(|e| CoreError::io(format!("lezen van map '{}'", book_dir.display()), e))?;
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| {
            CoreError::io(format!("lezen van map '{}'", book_dir.display()), e)
        })?;
        let path = entry.path();
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort_by(|a, b| {
        let rank = |p: &Path| -> u8 {
            match p.file_name().and_then(|n| n.to_str()).unwrap_or("") {
                "ncc.html" => 0,
                "master.smil" => 1,
                "title.smil" => 2,
                _ => 3,
            }
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.file_name().cmp(&b.file_name()))
    });
    Ok(files)
}

/// Som van de bestandsgroottes van alle bestanden in de boekmap.
pub fn directory_bytes(book_dir: &Path) -> Result<u64> {
    let mut total = 0u64;
    for file in book_files(book_dir)? {
        let meta = std::fs::metadata(&file)
            .map_err(|e| CoreError::io(format!("lezen van '{}'", file.display()), e))?;
        total += meta.len();
    }
    Ok(total)
}

/// Schrijft een ZIP-archief met de inhoud van `book_dir` in de root van het archief.
///
/// `progress` krijgt de lokale voortgang (0.0–1.0). Bij annulering of een fout
/// wordt het gedeeltelijke ZIP-bestand verwijderd.
pub fn write_book_zip(
    book_dir: &Path,
    zip_path: &Path,
    progress: &dyn Fn(f32),
    cancel: &CancelToken,
) -> Result<u64> {
    match write_book_zip_inner(book_dir, zip_path, progress, cancel) {
        Ok(size) => Ok(size),
        Err(err) => {
            let _ = std::fs::remove_file(zip_path);
            Err(err)
        }
    }
}

fn write_book_zip_inner(
    book_dir: &Path,
    zip_path: &Path,
    progress: &dyn Fn(f32),
    cancel: &CancelToken,
) -> Result<u64> {
    cancel.check()?;
    let files = book_files(book_dir)?;
    let total_bytes: u64 = files
        .iter()
        .map(|f| std::fs::metadata(f).map(|m| m.len()).unwrap_or(0))
        .sum();
    let total_bytes = total_bytes.max(1);

    let file = File::create(zip_path)
        .map_err(|e| CoreError::io(format!("maken van '{}'", zip_path.display()), e))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);

    let mut written_source_bytes = 0u64;
    let mut buf = vec![0u8; 64 * 1024];
    for path in &files {
        cancel.check()?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "bestand".to_string());
        zip.start_file(name.as_str(), options)
            .map_err(|e| CoreError::other(format!("ZIP-item '{name}' starten: {e}")))?;
        let mut input = File::open(path)
            .map_err(|e| CoreError::io(format!("openen van '{}'", path.display()), e))?;
        loop {
            cancel.check()?;
            let n = input
                .read(&mut buf)
                .map_err(|e| CoreError::io(format!("lezen van '{}'", path.display()), e))?;
            if n == 0 {
                break;
            }
            zip.write_all(&buf[..n])
                .map_err(|e| CoreError::io(format!("schrijven van ZIP '{}'", zip_path.display()), e))?;
            written_source_bytes += n as u64;
            progress((written_source_bytes as f32 / total_bytes as f32).clamp(0.0, 1.0));
        }
    }
    cancel.check()?;
    let finished = zip
        .finish()
        .map_err(|e| CoreError::other(format!("ZIP-archief afronden: {e}")))?;
    finished
        .sync_all()
        .map_err(|e| CoreError::io(format!("synchroniseren van '{}'", zip_path.display()), e))?;
    let zip_size = std::fs::metadata(zip_path)
        .map_err(|e| CoreError::io(format!("statistiek van '{}'", zip_path.display()), e))?
        .len();
    progress(1.0);
    Ok(zip_size)
}

/// Telt de bestanden in een boekmap (handig voor tests en rapportage).
pub fn count_book_files(book_dir: &Path) -> Result<usize> {
    Ok(book_files(book_dir)?.len())
}
