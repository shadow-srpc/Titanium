//! Titanium Pack: create and extract ZIP, TAR, GZIP and BZIP2 archives,
//! including password protected ZIP files, in the Titanium Apps suite.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

use eframe::egui::{self, Color32, RichText, Stroke};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression as GzCompression;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use zip::write::{FileOptions, SimpleFileOptions};
use zip::{AesMode, CompressionMethod, ZipArchive, ZipWriter};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Loopback port used to pass Open with file paths to a running copy.
const IPC_PORT: u16 = 47825;
const CANCELLED: &str = "Cancelled.";
const UNSUPPORTED: &str = "Titanium Pack cannot open this file type. Supported: .zip, .tar, .tar.gz/.tgz, .tar.bz2/.tbz2, .gz and .bz2.";

const OPEN_WITH_EXTS: &[&str] = &["zip", "tar", "gz", "tgz", "bz2", "tbz2"];

const BG: Color32 = Color32::from_rgb(13, 24, 38);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const TEXT: Color32 = Color32::from_rgb(242, 246, 252);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const ACTIVE_FILL: Color32 = Color32::from_rgb(20, 50, 74);
const INK: Color32 = Color32::from_rgb(12, 18, 28);
const WARN: Color32 = Color32::from_rgb(255, 176, 148);

// ---------------------------------------------------------------------------
// Archive formats and engine
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArchiveFormat {
    Zip,
    Tar,
    TarGz,
    TarBz2,
    Gzip,
    Bzip2,
    Unsupported,
}

impl ArchiveFormat {
    fn detect(path: &Path) -> Self {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
            ArchiveFormat::TarGz
        } else if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") || name.ends_with(".tbz") {
            ArchiveFormat::TarBz2
        } else if name.ends_with(".tar") {
            ArchiveFormat::Tar
        } else if name.ends_with(".zip") {
            ArchiveFormat::Zip
        } else if name.ends_with(".gz") {
            ArchiveFormat::Gzip
        } else if name.ends_with(".bz2") {
            ArchiveFormat::Bzip2
        } else {
            ArchiveFormat::Unsupported
        }
    }

    fn label(self) -> &'static str {
        match self {
            ArchiveFormat::Zip => "ZIP",
            ArchiveFormat::Tar => "TAR",
            ArchiveFormat::TarGz => "TAR.GZ",
            ArchiveFormat::TarBz2 => "TAR.BZ2",
            ArchiveFormat::Gzip => "GZIP",
            ArchiveFormat::Bzip2 => "BZIP2",
            ArchiveFormat::Unsupported => "Unknown",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            ArchiveFormat::Zip => "zip",
            ArchiveFormat::Tar => "tar",
            ArchiveFormat::TarGz => "tar.gz",
            ArchiveFormat::TarBz2 => "tar.bz2",
            ArchiveFormat::Gzip => "gz",
            ArchiveFormat::Bzip2 => "bz2",
            ArchiveFormat::Unsupported => "",
        }
    }

    fn can_create(self) -> bool {
        matches!(
            self,
            ArchiveFormat::Zip | ArchiveFormat::Tar | ArchiveFormat::TarGz | ArchiveFormat::TarBz2
        )
    }

    fn create_choices() -> [ArchiveFormat; 4] {
        [
            ArchiveFormat::Zip,
            ArchiveFormat::Tar,
            ArchiveFormat::TarGz,
            ArchiveFormat::TarBz2,
        ]
    }
}

#[derive(Clone, Debug)]
struct ArchiveEntry {
    name: String,
    size: u64,
    compressed: Option<u64>,
    is_dir: bool,
    encrypted: bool,
}

#[derive(Default, Debug)]
struct ExtractSummary {
    files: usize,
    dirs: usize,
    bytes: u64,
    skipped: usize,
}

#[derive(Default, Debug)]
struct CreateSummary {
    files: usize,
    dirs: usize,
    encrypted: bool,
}

fn strip_suffix_ci(text: &str, suffix: &str) -> Option<String> {
    if text.len() < suffix.len() {
        return None;
    }
    let split = text.len() - suffix.len();
    if !text.is_char_boundary(split) {
        return None;
    }
    if text[split..].eq_ignore_ascii_case(suffix) {
        Some(text[..split].to_string())
    } else {
        None
    }
}

fn strip_any_archive_suffix(name: &str) -> String {
    for suffix in [
        ".tar.gz", ".tar.bz2", ".tgz", ".tbz2", ".tbz", ".tar", ".zip", ".gz", ".bz2",
    ] {
        if let Some(stem) = strip_suffix_ci(name, suffix) {
            if !stem.is_empty() {
                return stem;
            }
        }
    }
    name.to_string()
}

fn archive_stem(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = strip_any_archive_suffix(&name);
    if stem.is_empty() {
        "Extracted".to_string()
    } else {
        stem
    }
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Accept only normal relative path components, so an archive cannot write
/// outside the folder the user picked.
fn safe_relative_path(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| {
        p.canonicalize()
            .unwrap_or_else(|_| p.to_path_buf())
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    key(a) == key(b)
}

fn zip_error(error: zip::result::ZipError, name: &str) -> String {
    match error {
        zip::result::ZipError::InvalidPassword => {
            format!("Incorrect password for {name}.")
        }
        zip::result::ZipError::UnsupportedArchive(message)
            if message.to_ascii_lowercase().contains("password") =>
        {
            format!("This ZIP is password protected. Enter the password to extract {name}.")
        }
        zip::result::ZipError::UnsupportedArchive(message) => {
            format!("{name} uses an unsupported ZIP feature ({message}).")
        }
        other => format!("Could not extract {name}: {other}"),
    }
}

fn password_io_error(error: io::Error, name: &str) -> String {
    let text = error.to_string();
    if text.to_ascii_lowercase().contains("password") {
        format!("Incorrect password for {name}.")
    } else {
        format!("Could not extract {name}: {text}")
    }
}

fn list_zip<R: Read + io::Seek>(archive: &mut ZipArchive<R>) -> Result<Vec<ArchiveEntry>, String> {
    let mut entries = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let file = archive
            .by_index_raw(i)
            .map_err(|e| format!("Could not read ZIP entry: {e}"))?;
        entries.push(ArchiveEntry {
            name: file.name().to_string(),
            size: file.size(),
            compressed: Some(file.compressed_size()),
            is_dir: file.is_dir(),
            encrypted: file.encrypted(),
        });
    }
    Ok(entries)
}

fn list_tar<R: Read>(reader: R) -> Result<Vec<ArchiveEntry>, String> {
    let mut archive = tar::Archive::new(reader);
    let mut entries = Vec::new();
    let list = archive
        .entries()
        .map_err(|e| format!("Could not read TAR archive: {e}"))?;
    for entry in list {
        let entry = entry.map_err(|e| format!("Could not read TAR entry: {e}"))?;
        let is_dir = entry.header().entry_type().is_dir();
        let path = entry
            .path()
            .map_err(|e| format!("Could not read a TAR path: {e}"))?;
        entries.push(ArchiveEntry {
            name: path.to_string_lossy().replace('\\', "/"),
            size: entry.size(),
            compressed: None,
            is_dir,
            encrypted: false,
        });
    }
    Ok(entries)
}

fn list_archive(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let format = ArchiveFormat::detect(path);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    match format {
        ArchiveFormat::Zip => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            let mut archive = ZipArchive::new(file).map_err(|e| {
                format!("Could not read {name}: {e}. It may be damaged or use unsupported encryption.")
            })?;
            list_zip(&mut archive)
        }
        ArchiveFormat::Tar => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            list_tar(BufReader::new(file))
        }
        ArchiveFormat::TarGz => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            list_tar(BufReader::new(GzDecoder::new(BufReader::new(file))))
        }
        ArchiveFormat::TarBz2 => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            list_tar(BufReader::new(bzip2::read::BzDecoder::new(BufReader::new(
                file,
            ))))
        }
        ArchiveFormat::Gzip | ArchiveFormat::Bzip2 => {
            let compressed = fs::metadata(path).map(|m| m.len()).ok();
            Ok(vec![ArchiveEntry {
                name: strip_any_archive_suffix(&name),
                size: 0,
                compressed,
                is_dir: false,
                encrypted: false,
            }])
        }
        ArchiveFormat::Unsupported => Err(UNSUPPORTED.to_string()),
    }
}

fn extract_zip<R: Read + io::Seek>(
    archive: &mut ZipArchive<R>,
    dest: &Path,
    password: Option<&str>,
    progress: &dyn Fn(f32, String),
    cancel: &AtomicBool,
) -> Result<ExtractSummary, String> {
    let len = archive.len();
    let mut total_bytes = 0u64;
    for i in 0..len {
        if let Ok(file) = archive.by_index_raw(i) {
            if !file.is_dir() {
                total_bytes = total_bytes.saturating_add(file.size());
            }
        }
    }
    let total_bytes = total_bytes.max(1);
    let mut summary = ExtractSummary::default();
    let mut done = 0u64;
    for i in 0..len {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.to_string());
        }
        let (encrypted, entry_name) = {
            let raw = archive
                .by_index_raw(i)
                .map_err(|e| format!("Could not read ZIP entry: {e}"))?;
            (raw.encrypted(), raw.name().to_string())
        };
        let mut file = if encrypted {
            let Some(pw) = password.filter(|p| !p.is_empty()) else {
                return Err(format!(
                    "This ZIP is password protected. Enter the password to extract {entry_name}."
                ));
            };
            archive
                .by_index_decrypt(i, pw.as_bytes())
                .map_err(|e| zip_error(e, &entry_name))?
        } else {
            archive
                .by_index(i)
                .map_err(|e| zip_error(e, &entry_name))?
        };
        if let Some(mode) = file.unix_mode() {
            if mode & 0o170000 == 0o120000 {
                summary.skipped += 1;
                continue;
            }
        }
        let name = file.name().to_string();
        let Some(rel) = file.enclosed_name() else {
            summary.skipped += 1;
            continue;
        };
        let out_path = dest.join(&rel);
        if file.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Could not create folder {}: {e}", out_path.display()))?;
            summary.dirs += 1;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create folder {}: {e}", parent.display()))?;
        }
        let mut out = File::create(&out_path)
            .map_err(|e| format!("Could not create {}: {e}", out_path.display()))?;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.to_string());
            }
            let read = file
                .read(&mut buffer)
                .map_err(|e| password_io_error(e, &name))?;
            if read == 0 {
                break;
            }
            out.write_all(&buffer[..read])
                .map_err(|e| format!("Could not write {}: {e}", out_path.display()))?;
            done = done.saturating_add(read as u64);
            summary.bytes = summary.bytes.saturating_add(read as u64);
            progress(
                (done as f32 / total_bytes as f32).min(0.99),
                format!("Extracting {name}"),
            );
        }
        summary.files += 1;
    }
    progress(1.0, "Extraction finished".to_string());
    Ok(summary)
}

fn extract_tar_stream<R: Read>(
    reader: R,
    dest: &Path,
    progress: &dyn Fn(f32, String),
    cancel: &AtomicBool,
) -> Result<ExtractSummary, String> {
    let mut archive = tar::Archive::new(reader);
    let entries = archive
        .entries()
        .map_err(|e| format!("Could not read TAR archive: {e}"))?;
    let mut summary = ExtractSummary::default();
    let mut done = 0u64;
    for entry in entries {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.to_string());
        }
        let mut entry = entry.map_err(|e| format!("Could not read TAR entry: {e}"))?;
        let entry_type = entry.header().entry_type();
        if !(entry_type.is_dir() || entry_type.is_file()) {
            summary.skipped += 1;
            continue;
        }
        let is_dir = entry_type.is_dir();
        let path = entry
            .path()
            .map_err(|e| format!("Could not read a TAR path: {e}"))?;
        let Some(rel) = safe_relative_path(&path) else {
            summary.skipped += 1;
            continue;
        };
        let out_path = dest.join(&rel);
        if is_dir {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Could not create folder {}: {e}", out_path.display()))?;
            summary.dirs += 1;
            continue;
        }
        let name = rel.to_string_lossy().replace('\\', "/");
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create folder {}: {e}", parent.display()))?;
        }
        let mut out = File::create(&out_path)
            .map_err(|e| format!("Could not create {}: {e}", out_path.display()))?;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.to_string());
            }
            let read = entry
                .read(&mut buffer)
                .map_err(|e| format!("Could not extract {name}: {e}"))?;
            if read == 0 {
                break;
            }
            out.write_all(&buffer[..read])
                .map_err(|e| format!("Could not write {}: {e}", out_path.display()))?;
            done = done.saturating_add(read as u64);
            summary.bytes = summary.bytes.saturating_add(read as u64);
            progress(
                -1.0,
                format!("Extracting {name} ({})", human_size(done)),
            );
        }
        summary.files += 1;
    }
    progress(1.0, "Extraction finished".to_string());
    Ok(summary)
}

fn extract_single<R: Read>(
    mut reader: R,
    archive_path: &Path,
    dest: &Path,
    progress: &dyn Fn(f32, String),
    cancel: &AtomicBool,
) -> Result<ExtractSummary, String> {
    let archive_name = archive_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut out_name = strip_any_archive_suffix(&archive_name);
    if out_name.is_empty() || out_name == archive_name {
        out_name = format!("{archive_name}.out");
    }
    let out_path = dest.join(&out_name);
    let mut out = File::create(&out_path)
        .map_err(|e| format!("Could not create {}: {e}", out_path.display()))?;
    let mut summary = ExtractSummary::default();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.to_string());
        }
        let read = reader
            .read(&mut buffer)
            .map_err(|e| format!("Could not decompress {archive_name}: {e}"))?;
        if read == 0 {
            break;
        }
        out.write_all(&buffer[..read])
            .map_err(|e| format!("Could not write {}: {e}", out_path.display()))?;
        summary.bytes = summary.bytes.saturating_add(read as u64);
        progress(
            -1.0,
            format!("Extracting {out_name} ({})", human_size(summary.bytes)),
        );
    }
    summary.files = 1;
    progress(1.0, "Extraction finished".to_string());
    Ok(summary)
}

fn extract_archive(
    path: &Path,
    dest: &Path,
    password: Option<&str>,
    progress: &dyn Fn(f32, String),
    cancel: &AtomicBool,
) -> Result<ExtractSummary, String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }
    if dest.as_os_str().is_empty() {
        return Err("Choose a folder to extract into.".to_string());
    }
    fs::create_dir_all(dest)
        .map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
    let format = ArchiveFormat::detect(path);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    match format {
        ArchiveFormat::Zip => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            let mut archive = ZipArchive::new(file)
                .map_err(|e| format!("Could not read {name}: {e}. It may be damaged or use unsupported encryption."))?;
            extract_zip(&mut archive, dest, password, progress, cancel)
        }
        ArchiveFormat::Tar => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            extract_tar_stream(BufReader::new(file), dest, progress, cancel)
        }
        ArchiveFormat::TarGz => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            extract_tar_stream(
                BufReader::new(GzDecoder::new(BufReader::new(file))),
                dest,
                progress,
                cancel,
            )
        }
        ArchiveFormat::TarBz2 => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            extract_tar_stream(
                BufReader::new(bzip2::read::BzDecoder::new(BufReader::new(file))),
                dest,
                progress,
                cancel,
            )
        }
        ArchiveFormat::Gzip => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            extract_single(
                GzDecoder::new(BufReader::new(file)),
                path,
                dest,
                progress,
                cancel,
            )
        }
        ArchiveFormat::Bzip2 => {
            let file = File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
            extract_single(
                bzip2::read::BzDecoder::new(BufReader::new(file)),
                path,
                dest,
                progress,
                cancel,
            )
        }
        ArchiveFormat::Unsupported => Err(UNSUPPORTED.to_string()),
    }
}

#[derive(Debug)]
struct SourceEntry {
    path: PathBuf,
    name: String,
    is_dir: bool,
    size: u64,
}

fn push_source_entry(
    out: &mut Vec<SourceEntry>,
    seen: &mut HashSet<String>,
    path: &Path,
    name: String,
    is_dir: bool,
    size: u64,
) {
    let key = name.to_ascii_lowercase();
    if seen.insert(key) {
        out.push(SourceEntry {
            path: path.to_path_buf(),
            name,
            is_dir,
            size,
        });
    }
}

fn walk_source_dir(
    dir: &Path,
    prefix: &str,
    out: &mut Vec<SourceEntry>,
    seen: &mut HashSet<String>,
    dest: &Path,
) -> Result<(), String> {
    let mut children: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("Could not read {}: {e}", dir.display()))?
        .flatten()
        .map(|entry| entry.path())
        .collect();
    children.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    });
    for child in children {
        let meta = fs::symlink_metadata(&child)
            .map_err(|e| format!("Could not read {}: {e}", child.display()))?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let Some(file_name) = child.file_name() else {
            continue;
        };
        let name = format!("{prefix}/{}", file_name.to_string_lossy());
        if meta.is_dir() {
            push_source_entry(out, seen, &child, name.clone(), true, 0);
            walk_source_dir(&child, &name, out, seen, dest)?;
        } else if meta.is_file() {
            if same_path(&child, dest) {
                continue;
            }
            push_source_entry(out, seen, &child, name, false, meta.len());
        }
    }
    Ok(())
}

fn collect_sources(sources: &[PathBuf], dest: &Path) -> Result<Vec<SourceEntry>, String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for source in sources {
        let meta = fs::symlink_metadata(source)
            .map_err(|e| format!("Could not read {}: {e}", source.display()))?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let Some(base) = source.file_name().map(|n| n.to_string_lossy().to_string()) else {
            return Err(format!("Unsupported source: {}", source.display()));
        };
        if meta.is_dir() {
            push_source_entry(&mut out, &mut seen, source, base.clone(), true, 0);
            walk_source_dir(source, &base, &mut out, &mut seen, dest)?;
        } else if meta.is_file() {
            if same_path(source, dest) {
                continue;
            }
            push_source_entry(&mut out, &mut seen, source, base, false, meta.len());
        } else {
            return Err(format!("Unsupported source: {}", source.display()));
        }
    }
    Ok(out)
}

fn append_tar_entries<W: Write>(
    builder: &mut tar::Builder<W>,
    entries: &[SourceEntry],
    progress: &dyn Fn(f32, String),
    cancel: &AtomicBool,
) -> Result<(usize, usize), String> {
    let total = entries.len().max(1);
    let mut files = 0usize;
    let mut dirs = 0usize;
    for (index, entry) in entries.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.to_string());
        }
        if entry.is_dir {
            builder
                .append_dir(entry.name.as_str(), &entry.path)
                .map_err(|e| format!("Could not add folder {}: {e}", entry.name))?;
            dirs += 1;
        } else {
            let mut file = File::open(&entry.path)
                .map_err(|e| format!("Could not open {}: {e}", entry.path.display()))?;
            builder
                .append_file(entry.name.as_str(), &mut file)
                .map_err(|e| format!("Could not add {}: {e}", entry.name))?;
            files += 1;
        }
        progress(
            ((index + 1) as f32 / total as f32).min(0.99),
            format!("Adding {}", entry.name),
        );
    }
    Ok((files, dirs))
}

fn create_archive(
    format: ArchiveFormat,
    dest: &Path,
    sources: &[PathBuf],
    password: Option<&str>,
    progress: &dyn Fn(f32, String),
    cancel: &AtomicBool,
) -> Result<CreateSummary, String> {
    if !format.can_create() {
        return Err("Titanium Pack can create ZIP, TAR, TAR.GZ and TAR.BZ2 archives.".to_string());
    }
    if sources.is_empty() {
        return Err("Add at least one file or folder to create an archive.".to_string());
    }
    let entries = collect_sources(sources, dest)?;
    if entries.is_empty() {
        return Err("The selected files and folders contain nothing to archive.".to_string());
    }
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
        }
    }
    let password = password.filter(|p| !p.is_empty());
    let total_bytes = entries
        .iter()
        .filter(|e| !e.is_dir)
        .map(|e| e.size)
        .sum::<u64>()
        .max(1);
    match format {
        ArchiveFormat::Zip => {
            let file = File::create(dest)
                .map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
            let mut writer = ZipWriter::new(file);
            let mut done = 0u64;
            let mut summary = CreateSummary {
                encrypted: password.is_some(),
                ..Default::default()
            };
            for entry in &entries {
                if cancel.load(Ordering::Relaxed) {
                    return Err(CANCELLED.to_string());
                }
                let mut options: FileOptions<'_, ()> = SimpleFileOptions::default()
                    .compression_method(if entry.is_dir {
                        CompressionMethod::Stored
                    } else {
                        CompressionMethod::Deflated
                    })
                    .compression_level(if entry.is_dir { None } else { Some(6) });
                if let Some(pw) = password {
                    if !entry.is_dir {
                        options = options.with_aes_encryption(AesMode::Aes256, pw);
                    }
                }
                if entry.is_dir {
                    writer
                        .add_directory(format!("{}/", entry.name.trim_end_matches('/')), options)
                        .map_err(|e| format!("Could not add folder {}: {e}", entry.name))?;
                    summary.dirs += 1;
                } else {
                    writer
                        .start_file(entry.name.as_str(), options)
                        .map_err(|e| format!("Could not add {}: {e}", entry.name))?;
                    let mut source = File::open(&entry.path)
                        .map_err(|e| format!("Could not open {}: {e}", entry.path.display()))?;
                    let mut buffer = [0u8; 64 * 1024];
                    loop {
                        if cancel.load(Ordering::Relaxed) {
                            return Err(CANCELLED.to_string());
                        }
                        let read = source
                            .read(&mut buffer)
                            .map_err(|e| format!("Could not read {}: {e}", entry.path.display()))?;
                        if read == 0 {
                            break;
                        }
                        writer
                            .write_all(&buffer[..read])
                            .map_err(|e| format!("Could not write {}: {e}", entry.name))?;
                        done = done.saturating_add(read as u64);
                        progress(
                            (done as f32 / total_bytes as f32).min(0.99),
                            format!("Compressing {}", entry.name),
                        );
                    }
                    summary.files += 1;
                }
            }
            let file = writer
                .finish()
                .map_err(|e| format!("Could not finish archive: {e}"))?;
            let _ = file.sync_all();
            progress(1.0, "Archive created".to_string());
            Ok(summary)
        }
        ArchiveFormat::Tar | ArchiveFormat::TarGz | ArchiveFormat::TarBz2 => {
            let file = File::create(dest)
                .map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
            let (files, dirs) = match format {
                ArchiveFormat::Tar => {
                    let mut builder = tar::Builder::new(BufWriter::new(file));
                    let counts = append_tar_entries(&mut builder, &entries, progress, cancel)?;
                    let mut inner = builder
                        .into_inner()
                        .map_err(|e| format!("Could not finish archive: {e}"))?;
                    inner
                        .flush()
                        .map_err(|e| format!("Could not finish archive: {e}"))?;
                    if let Ok(real) = inner.into_inner() {
                        let _ = real.sync_all();
                    }
                    counts
                }
                ArchiveFormat::TarGz => {
                    let encoder = GzEncoder::new(file, GzCompression::new(6));
                    let mut builder = tar::Builder::new(encoder);
                    let counts = append_tar_entries(&mut builder, &entries, progress, cancel)?;
                    let encoder = builder
                        .into_inner()
                        .map_err(|e| format!("Could not finish archive: {e}"))?;
                    let real = encoder
                        .finish()
                        .map_err(|e| format!("Could not finish archive: {e}"))?;
                    let _ = real.sync_all();
                    counts
                }
                ArchiveFormat::TarBz2 => {
                    let encoder = bzip2::write::BzEncoder::new(file, bzip2::Compression::new(6));
                    let mut builder = tar::Builder::new(encoder);
                    let counts = append_tar_entries(&mut builder, &entries, progress, cancel)?;
                    let encoder = builder
                        .into_inner()
                        .map_err(|e| format!("Could not finish archive: {e}"))?;
                    let real = encoder
                        .finish()
                        .map_err(|e| format!("Could not finish archive: {e}"))?;
                    let _ = real.sync_all();
                    counts
                }
                _ => unreachable!(),
            };
            progress(1.0, "Archive created".to_string());
            Ok(CreateSummary {
                files,
                dirs,
                encrypted: false,
            })
        }
        _ => Err("Titanium Pack can create ZIP, TAR, TAR.GZ and TAR.BZ2 archives.".to_string()),
    }
}

// ---------------------------------------------------------------------------
// Windows Open with registration (per account, never changes the default app)
// ---------------------------------------------------------------------------

fn current_exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from(brand::PACK_EXE))
}

fn prog_id() -> String {
    format!("{}.Archive", brand::PACK_EXE.trim_end_matches(".exe"))
}

fn app_key() -> String {
    format!("Software\\Classes\\Applications\\{}", brand::PACK_EXE)
}

fn prog_key() -> String {
    format!("Software\\Classes\\{}", prog_id())
}

fn caps_key() -> &'static str {
    "Software\\Titanium\\Titanium Pack\\Capabilities"
}

fn app_paths_key() -> String {
    format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}",
        brand::PACK_EXE
    )
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn set_reg_value(path: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    let subkey = wide(path);
    let mut key: HKEY = std::ptr::null_mut();
    let mut disposition: u32 = 0;
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut key,
            &mut disposition,
        )
    };
    if rc != 0 {
        return Err(format!(
            "Windows refused the registry key {path} (error {rc})."
        ));
    }
    let name_wide = name.map(wide);
    let name_ptr: *const u16 = name_wide
        .as_ref()
        .map_or(std::ptr::null(), |v| v.as_ptr());
    let data = wide(value);
    let rc = unsafe {
        RegSetValueExW(
            key,
            name_ptr,
            0,
            REG_SZ,
            data.as_ptr() as *const u8,
            (data.len() * 2) as u32,
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    if rc != 0 {
        return Err(format!(
            "Windows could not write the value under {path} (error {rc})."
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
fn set_reg_value(_path: &str, _name: Option<&str>, _value: &str) -> Result<(), String> {
    Err("Windows registry registration works only on Windows.".to_string())
}

#[cfg(windows)]
fn read_reg_value(path: &str, name: Option<&str>) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
        REG_SZ,
    };
    let subkey = wide(path);
    let mut key: HKEY = std::ptr::null_mut();
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        )
    } != 0
    {
        return None;
    }
    let name_wide = name.map(wide);
    let name_ptr: *const u16 = name_wide
        .as_ref()
        .map_or(std::ptr::null(), |v| v.as_ptr());
    let mut kind: u32 = 0;
    let mut size: u32 = 0;
    let rc = unsafe {
        RegQueryValueExW(
            key,
            name_ptr,
            std::ptr::null_mut(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if rc != 0 || kind != REG_SZ || size == 0 {
        unsafe {
            RegCloseKey(key);
        }
        return None;
    }
    let mut data = vec![0u16; (size as usize + 1) / 2];
    let mut got = size;
    let rc = unsafe {
        RegQueryValueExW(
            key,
            name_ptr,
            std::ptr::null_mut(),
            &mut kind,
            data.as_mut_ptr() as *mut u8,
            &mut got,
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    if rc != 0 {
        return None;
    }
    let len = data.iter().position(|&c| c == 0).unwrap_or(data.len());
    Some(String::from_utf16_lossy(&data[..len]))
}

#[cfg(not(windows))]
fn read_reg_value(_path: &str, _name: Option<&str>) -> Option<String> {
    None
}

#[cfg(windows)]
fn notify_shell_associations() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        );
    }
}

#[cfg(not(windows))]
fn notify_shell_associations() {}

fn register_open_with(exe: &Path) -> Result<(), String> {
    let exe_text = exe.to_string_lossy().to_string();
    let command = format!("\"{exe_text}\" \"%1\"");
    let icon = format!("\"{exe_text}\",0");
    let app = app_key();
    let prog = prog_id();
    let prog_path = prog_key();
    let caps = caps_key();
    set_reg_value(&app, None, "Titanium Pack")?;
    set_reg_value(&app, Some("FriendlyAppName"), "Titanium Pack")?;
    set_reg_value(&app, Some("ApplicationName"), "Titanium Pack")?;
    set_reg_value(&app, Some("ApplicationIcon"), &icon)?;
    set_reg_value(&format!("{app}\\DefaultIcon"), None, &icon)?;
    set_reg_value(&format!("{app}\\shell\\open\\command"), None, &command)?;
    set_reg_value(&prog_path, None, "Titanium Pack archive")?;
    set_reg_value(&prog_path, Some("FriendlyTypeName"), "Titanium Pack archive")?;
    set_reg_value(&format!("{prog_path}\\DefaultIcon"), None, &icon)?;
    set_reg_value(&format!("{prog_path}\\shell\\open\\command"), None, &command)?;
    for ext in OPEN_WITH_EXTS {
        let ext_key = format!(".{ext}");
        set_reg_value(&format!("{app}\\SupportedTypes"), Some(&ext_key), "")?;
        set_reg_value(
            &format!("Software\\Classes\\{ext_key}\\OpenWithProgids"),
            Some(&prog),
            "",
        )?;
        set_reg_value(&format!("{caps}\\FileAssociations"), Some(&ext_key), &prog)?;
    }
    set_reg_value(caps, Some("ApplicationName"), "Titanium Pack")?;
    set_reg_value(
        caps,
        Some("ApplicationDescription"),
        "Extract and create archives with Titanium Pack.",
    )?;
    set_reg_value(caps, Some("ApplicationIcon"), &icon)?;
    set_reg_value(
        "Software\\RegisteredApplications",
        Some("Titanium Pack"),
        caps,
    )?;
    let app_paths = app_paths_key();
    set_reg_value(&app_paths, None, &exe_text)?;
    let parent = exe
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    set_reg_value(&app_paths, Some("Path"), &parent)?;
    notify_shell_associations();
    Ok(())
}

fn unregister_open_with() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
            KEY_SET_VALUE,
        };
        for path in [app_key(), prog_key(), caps_key().to_string(), app_paths_key()] {
            let subkey = wide(&path);
            let rc = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, subkey.as_ptr()) };
            if rc != 0 && rc != 2 {
                return Err(format!("Windows could not remove {path} (error {rc})."));
            }
        }
        let prog = wide(&prog_id());
        for ext in OPEN_WITH_EXTS {
            let path = wide(&format!("Software\\Classes\\.{ext}\\OpenWithProgids"));
            let mut key: HKEY = std::ptr::null_mut();
            if unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    path.as_ptr(),
                    0,
                    KEY_SET_VALUE,
                    &mut key,
                )
            } == 0
            {
                unsafe {
                    RegDeleteValueW(key, prog.as_ptr());
                    RegCloseKey(key);
                }
            }
        }
        let root = wide("Software\\RegisteredApplications");
        let mut key: HKEY = std::ptr::null_mut();
        if unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                root.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut key,
            )
        } == 0
        {
            let name = wide("Titanium Pack");
            unsafe {
                RegDeleteValueW(key, name.as_ptr());
                RegCloseKey(key);
            }
        }
        notify_shell_associations();
    }
    Ok(())
}

fn integration_status(exe: &Path) -> (bool, String) {
    let exe_text = exe.to_string_lossy().to_string();
    let expected = format!("\"{exe_text}\" \"%1\"");
    let app = app_key();
    let command = read_reg_value(&format!("{app}\\shell\\open\\command"), None);
    let prog = prog_id();
    let complete = OPEN_WITH_EXTS.iter().all(|ext| {
        read_reg_value(
            &format!("Software\\Classes\\.{ext}\\OpenWithProgids"),
            Some(&prog),
        )
        .is_some()
            && read_reg_value(
                &format!("{}\\FileAssociations", caps_key()),
                Some(&format!(".{ext}")),
            )
            .is_some()
    });
    let app_path = read_reg_value(&app_paths_key(), None);
    let path_ok = app_path
        .as_deref()
        .map(|p| p.trim().eq_ignore_ascii_case(&exe_text))
        .unwrap_or(false);
    match command {
        Some(cmd) if cmd.trim().eq_ignore_ascii_case(&expected) && complete && path_ok => (
            true,
            "Registered for this copy. Right-click > Open with > Titanium Pack is available."
                .to_string(),
        ),
        Some(cmd) if cmd.trim().eq_ignore_ascii_case(&expected) => (
            false,
            "The command is registered, but the file types or App Paths entry are incomplete. Press Register / refresh to update them."
                .to_string(),
        ),
        Some(cmd) if !cmd.trim().is_empty() => (
            false,
            format!(
                "Registered to another copy: {cmd}. Press Register / refresh to update it for this copy."
            ),
        ),
        _ => (
            false,
            "Not registered. Press Register / refresh to add Titanium Pack to the right-click Open with menu."
                .to_string(),
        ),
    }
}

#[cfg(windows)]
fn open_default_apps() -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let verb = wide("open");
    let target = wide("ms-settings:defaultapps");
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

#[cfg(not(windows))]
fn open_default_apps() -> bool {
    false
}

// ---------------------------------------------------------------------------
// Single-instance forwarding
// ---------------------------------------------------------------------------

enum IpcRequest {
    Activate,
    Open(PathBuf),
}

fn initial_path() -> Option<PathBuf> {
    std::env::args_os()
        .skip(1)
        .filter_map(|arg| {
            let text = arg.to_string_lossy();
            if text.starts_with('-') {
                return None;
            }
            let path = PathBuf::from(&arg);
            path.exists().then_some(path)
        })
        .next()
}

fn forward_to_running(path: Option<&Path>) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], IPC_PORT));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) else {
        return false;
    };
    if let Some(path) = path {
        if writeln!(stream, "{}", path.to_string_lossy()).is_err() {
            return false;
        }
    }
    stream.flush().is_ok()
}

fn spawn_path_server(ctx: egui::Context, tx: Sender<IpcRequest>) {
    thread::spawn(move || {
        let addr = SocketAddr::from(([127, 0, 0, 1], IPC_PORT));
        let Ok(listener) = TcpListener::bind(addr) else {
            return;
        };
        for stream in listener.incoming().flatten() {
            let reader = BufReader::new(stream);
            let path: Option<PathBuf> = reader
                .lines()
                .map_while(Result::ok)
                .map(|line| line.trim().to_string())
                .find(|line| !line.is_empty())
                .map(PathBuf::from);
            let request = match path {
                Some(path) => IpcRequest::Open(path),
                None => IpcRequest::Activate,
            };
            if tx.send(request).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
}

// ---------------------------------------------------------------------------
// UI helpers
// ---------------------------------------------------------------------------

fn app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/shield.png"));
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let mut rgba = Vec::with_capacity((info.width * info.height * 4) as usize);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(&buf[..info.buffer_size()]),
        png::ColorType::Rgb => {
            for px in buf[..info.buffer_size()].chunks_exact(3) {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
        _ => return None,
    }
    Some(egui::IconData {
        rgba,
        width: info.width,
        height: info.height,
    })
}

fn icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let icon = app_icon()?;
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    Some(ctx.load_texture("pack-icon", image, egui::TextureOptions::LINEAR))
}

fn style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.override_text_color = Some(Color32::from_rgb(245, 246, 250));
    visuals.extreme_bg_color = Color32::from_rgb(10, 18, 30);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, LINE);
    visuals.widgets.noninteractive.bg_fill = BG;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, LINE);
    visuals.widgets.inactive.bg_fill = CONTROL;
    visuals.widgets.inactive.weak_bg_fill = CONTROL;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, LINE);
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, ACCENT);
    visuals.widgets.active.bg_fill = Color32::from_rgb(30, 62, 92);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(30, 62, 92);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.5_f32, ACCENT);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, Color32::BLACK);
    visuals.hyperlink_color = ACCENT;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        widget.rounding = egui::Rounding::same(6.0);
    }
    visuals.window_rounding = egui::Rounding::same(10.0);
    ctx.set_visuals(visuals);
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "ubuntu-light".to_owned(),
        egui::FontData::from_static(include_bytes!("../../payload/fonts/Ubuntu-Light.ttf")),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "ubuntu-light".to_owned());
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
    });
}

fn top_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(12.5))
        .fill(CONTROL)
        .stroke(Stroke::new(1.0_f32, LINE))
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 30.0))
}

fn accent_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(12.5).strong().color(INK))
        .fill(ACCENT)
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 30.0))
}

fn shorten(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

fn base_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

fn default_output_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(dirs::desktop_dir)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| brand::app_data_dir(brand::PACK_DIR))
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

fn with_format_extension(current: &str, format: ArchiveFormat) -> String {
    if !format.can_create() {
        return current.to_string();
    }
    let path = Path::new(current.trim());
    let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "archive".to_string());
    let stem = strip_any_archive_suffix(&name);
    let stem = if stem.is_empty() {
        "archive".to_string()
    } else {
        stem
    };
    let file_name = format!("{stem}.{}", format.extension());
    if dir.as_os_str().is_empty() {
        file_name
    } else {
        path_text(&dir.join(file_name))
    }
}

fn ensure_format_extension(path: &str, format: ArchiveFormat) -> PathBuf {
    let detected = ArchiveFormat::detect(Path::new(path));
    if detected == format {
        PathBuf::from(path)
    } else {
        PathBuf::from(with_format_extension(path, format))
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Extract,
    Create,
}

enum PackMsg {
    Progress(f32, String),
    Done(Result<String, String>),
}

struct BusyJob {
    title: String,
    progress: f32,
    message: String,
}

struct PackApp {
    tab: Tab,
    archive_path: String,
    archive_entries: Vec<ArchiveEntry>,
    archive_format: Option<ArchiveFormat>,
    archive_error: Option<String>,
    archive_info: String,
    extract_password: String,
    show_extract_password: bool,
    target_dir: String,
    create_path: String,
    create_format: ArchiveFormat,
    create_password: String,
    show_create_password: bool,
    sources: Vec<PathBuf>,
    selected_source: Option<usize>,
    status: String,
    busy: Option<BusyJob>,
    rx: Option<Receiver<PackMsg>>,
    cancel: Option<Arc<AtomicBool>>,
    show_settings: bool,
    registered: bool,
    integration_detail: String,
    incoming: Receiver<IpcRequest>,
    icon: Option<egui::TextureHandle>,
}

impl PackApp {
    fn new(ctx: egui::Context, initial: Option<PathBuf>, incoming: Receiver<IpcRequest>) -> Self {
        let exe = current_exe_path();
        let (registered, integration_detail) = integration_status(&exe);
        let output = default_output_dir();
        let create_path = output.join("archive.zip");
        let mut app = Self {
            tab: Tab::Extract,
            archive_path: String::new(),
            archive_entries: Vec::new(),
            archive_format: None,
            archive_error: None,
            archive_info: String::new(),
            extract_password: String::new(),
            show_extract_password: false,
            target_dir: String::new(),
            create_path: path_text(&create_path),
            create_format: ArchiveFormat::Zip,
            create_password: String::new(),
            show_create_password: false,
            sources: Vec::new(),
            selected_source: None,
            status: format!("Titanium Pack {VERSION}. Open an archive or create a new one."),
            busy: None,
            rx: None,
            cancel: None,
            show_settings: false,
            registered,
            integration_detail,
            incoming,
            icon: icon_texture(&ctx),
        };
        if let Some(path) = initial {
            app.open_path(&path);
        }
        app
    }

    fn open_path(&mut self, path: &Path) {
        if path.is_dir() {
            self.tab = Tab::Create;
            self.add_sources(vec![path.to_path_buf()]);
            self.status = format!("Added folder {} to the new archive.", base_name(path));
        } else {
            self.tab = Tab::Extract;
            self.set_archive(path);
        }
    }

    fn set_archive(&mut self, path: &Path) {
        self.archive_path = path_text(path);
        self.archive_entries.clear();
        self.archive_error = None;
        self.archive_format = Some(ArchiveFormat::detect(path));
        self.archive_info.clear();
        if let Some(parent) = path.parent() {
            let dest = parent.join(archive_stem(path));
            self.target_dir = path_text(&dest);
        }
        self.refresh_archive();
    }

    fn refresh_archive(&mut self) {
        let text = self.archive_path.trim().trim_matches('"').to_string();
        self.archive_entries.clear();
        self.archive_error = None;
        self.archive_info.clear();
        if text.is_empty() {
            self.archive_format = None;
            self.archive_error = Some("Choose an archive file to inspect.".to_string());
            return;
        }
        let path = PathBuf::from(&text);
        if !path.is_file() {
            self.archive_format = None;
            self.archive_error = Some(format!("File not found: {text}"));
            return;
        }
        let format = ArchiveFormat::detect(&path);
        self.archive_format = Some(format);
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        match list_archive(&path) {
            Ok(entries) => {
                let files = entries.iter().filter(|e| !e.is_dir).count();
                let dirs = entries.iter().filter(|e| e.is_dir).count();
                let locked = entries.iter().filter(|e| e.encrypted).count();
                let mut info = format!(
                    "{} archive | {} | {files} files, {dirs} folders",
                    format.label(),
                    human_size(size)
                );
                if locked > 0 {
                    info.push_str(&format!(" | {locked} password protected entries"));
                }
                self.archive_info = info;
                self.archive_entries = entries;
                self.status = format!("Opened {} ({} entries).", base_name(&path), self.archive_entries.len());
            }
            Err(e) => {
                self.archive_error = Some(e.clone());
                self.status = e;
            }
        }
    }

    fn open_archive_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                "Archive files",
                &["zip", "tar", "gz", "tgz", "bz2", "tbz2", "tbz", "7z", "rar"],
            )
            .add_filter("All files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            self.set_archive(&path);
        }
    }

    fn choose_target_dir(&mut self) {
        let start = Path::new(self.target_dir.trim());
        let mut dialog = rfd::FileDialog::new();
        if start.is_dir() {
            dialog = dialog.set_directory(start);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.target_dir = path_text(&folder);
        }
    }

    fn start_extract(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let archive = PathBuf::from(self.archive_path.trim().trim_matches('"'));
        if !archive.is_file() {
            self.status = "Choose an archive file first.".to_string();
            self.archive_error = Some(self.status.clone());
            return;
        }
        let dest_text = self.target_dir.trim().trim_matches('"').to_string();
        if dest_text.is_empty() {
            self.status = "Choose a folder to extract into.".to_string();
            return;
        }
        let dest = PathBuf::from(dest_text);
        let password = if self.extract_password.is_empty() {
            None
        } else {
            Some(self.extract_password.clone())
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = cancel.clone();
        let (tx, rx) = mpsc::channel();
        let worker_tx = tx.clone();
        thread::spawn(move || {
            let result = extract_archive(
                &archive,
                &dest,
                password.as_deref(),
                &|p, m| {
                    let _ = worker_tx.send(PackMsg::Progress(p, m));
                },
                &cancel_worker,
            );
            let message = match result {
                Ok(summary) => {
                    let mut text = format!(
                        "Extracted {} files ({}).",
                        summary.files,
                        human_size(summary.bytes)
                    );
                    if summary.skipped > 0 {
                        text.push_str(&format!(
                            " Skipped {} unsafe or special entries.",
                            summary.skipped
                        ));
                    }
                    Ok(format!("{text} Saved in {}", dest.display()))
                }
                Err(e) => Err(e),
            };
            let _ = worker_tx.send(PackMsg::Done(message));
        });
        self.rx = Some(rx);
        self.cancel = Some(cancel);
        self.busy = Some(BusyJob {
            title: "Extracting archive".to_string(),
            progress: 0.0,
            message: "Preparing...".to_string(),
        });
        self.status = "Extracting...".to_string();
    }

    fn add_sources(&mut self, paths: Vec<PathBuf>) {
        let mut added = 0;
        for path in paths {
            if path.exists() && !self.sources.iter().any(|p| same_path(p, &path)) {
                self.sources.push(path);
                added += 1;
            }
        }
        if added > 0 {
            self.status = format!("Added {added} item(s) to the new archive.");
        }
    }

    fn add_files_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("All files", &["*"])
            .pick_files();
        if let Some(paths) = picked {
            self.add_sources(paths);
        }
    }

    fn add_folder_dialog(&mut self) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.add_sources(vec![folder]);
        }
    }

    fn remove_selected_source(&mut self) {
        if let Some(index) = self.selected_source {
            if index < self.sources.len() {
                let removed = self.sources.remove(index);
                self.status = format!("Removed {} from the new archive.", base_name(&removed));
            }
            self.selected_source = if self.sources.is_empty() {
                None
            } else {
                Some(index.min(self.sources.len() - 1))
            };
        } else {
            self.status = "Select a file or folder in the list first.".to_string();
        }
    }

    fn clear_sources(&mut self) {
        self.sources.clear();
        self.selected_source = None;
        self.status = "Cleared the source list.".to_string();
    }

    fn browse_create_path(&mut self) {
        let current = PathBuf::from(self.create_path.trim());
        let mut dialog = rfd::FileDialog::new()
            .add_filter(self.create_format.label(), &[self.create_format.extension()])
            .add_filter("ZIP", &["zip"])
            .add_filter("TAR.GZ", &["tar.gz", "tgz"])
            .add_filter("TAR.BZ2", &["tar.bz2", "tbz2"])
            .add_filter("TAR", &["tar"]);
        if let Some(parent) = current.parent() {
            if parent.is_dir() {
                dialog = dialog.set_directory(parent);
            }
        }
        if let Some(name) = current.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy().to_string());
        }
        if let Some(path) = dialog.save_file() {
            let detected = ArchiveFormat::detect(&path);
            if detected.can_create() {
                self.create_format = detected;
                self.create_path = path_text(&path);
            } else {
                self.create_path = path_text(&path);
                self.create_path = with_format_extension(&self.create_path, self.create_format);
            }
        }
    }

    fn start_create(&mut self) {
        if self.busy.is_some() {
            return;
        }
        if self.sources.is_empty() {
            self.status = "Add files or folders before creating an archive.".to_string();
            return;
        }
        let raw = self.create_path.trim().trim_matches('"').to_string();
        if raw.is_empty() {
            self.status = "Choose where to save the new archive.".to_string();
            return;
        }
        let path = ensure_format_extension(&raw, self.create_format);
        self.create_path = path_text(&path);
        let format = self.create_format;
        let sources = self.sources.clone();
        let password = if format == ArchiveFormat::Zip && !self.create_password.is_empty() {
            Some(self.create_password.clone())
        } else {
            None
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = cancel.clone();
        let (tx, rx) = mpsc::channel();
        let worker_tx = tx.clone();
        thread::spawn(move || {
            let result = create_archive(
                format,
                &path,
                &sources,
                password.as_deref(),
                &|p, m| {
                    let _ = worker_tx.send(PackMsg::Progress(p, m));
                },
                &cancel_worker,
            );
            let message = match result {
                Ok(summary) => {
                    let mut text = format!("Created {} ({} files", path.display(), summary.files);
                    if summary.dirs > 0 {
                        text.push_str(&format!(", {} folders", summary.dirs));
                    }
                    text.push(')');
                    if summary.encrypted {
                        text.push_str(" with AES-256 password protection");
                    }
                    text.push('.');
                    Ok(text)
                }
                Err(e) => Err(e),
            };
            let _ = worker_tx.send(PackMsg::Done(message));
        });
        self.rx = Some(rx);
        self.cancel = Some(cancel);
        self.busy = Some(BusyJob {
            title: "Creating archive".to_string(),
            progress: 0.0,
            message: "Preparing...".to_string(),
        });
        self.status = "Creating archive...".to_string();
    }

    fn request_cancel(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Relaxed);
            if let Some(job) = &mut self.busy {
                job.message = "Cancelling...".to_string();
            }
        }
    }

    fn poll_job(&mut self) {
        let mut done: Option<Result<String, String>> = None;
        if let Some(rx) = &self.rx {
            while let Ok(message) = rx.try_recv() {
                match message {
                    PackMsg::Progress(p, m) => {
                        if let Some(job) = &mut self.busy {
                            job.progress = p;
                            job.message = m;
                        }
                    }
                    PackMsg::Done(result) => {
                        done = Some(result);
                    }
                }
            }
        }
        if let Some(result) = done {
            self.rx = None;
            self.cancel = None;
            self.busy = None;
            match result {
                Ok(text) => {
                    self.status = text;
                    self.archive_error = None;
                }
                Err(e) => {
                    if e == CANCELLED {
                        self.status = "Cancelled.".to_string();
                    } else {
                        self.status = e.clone();
                        if self.tab == Tab::Extract {
                            self.archive_error = Some(e);
                        }
                    }
                }
            }
        }
    }

    fn refresh_integration(&mut self) {
        let exe = current_exe_path();
        let (registered, detail) = integration_status(&exe);
        self.registered = registered;
        self.integration_detail = detail;
    }

    fn register_integration(&mut self) {
        match register_open_with(&current_exe_path()) {
            Ok(()) => {
                self.refresh_integration();
                self.status = "Windows Open with registration refreshed.".to_string();
            }
            Err(e) => {
                self.refresh_integration();
                self.integration_detail = format!("Open with registration failed: {e}");
                self.status = format!("Open with registration failed: {e}");
            }
        }
    }

    fn remove_integration(&mut self) {
        match unregister_open_with() {
            Ok(()) => {
                self.refresh_integration();
                self.status = "Removed the Open with entry for Titanium Pack.".to_string();
            }
            Err(e) => {
                self.refresh_integration();
                self.integration_detail = format!("Could not remove Open with registration: {e}");
                self.status = format!("Could not remove Open with registration: {e}");
            }
        }
    }

    fn open_manager(&mut self, check: bool) -> bool {
        let mut candidates = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join(brand::MANAGER_EXE));
                if let Some(parent) = dir.parent() {
                    candidates.push(parent.join(brand::MANAGER_EXE));
                }
            }
        }
        candidates.push(brand::machine_install_dir().join(brand::MANAGER_EXE));
        candidates.push(brand::user_install_dir().join(brand::MANAGER_EXE));
        let Some(manager) = candidates.into_iter().find(|p| p.is_file()) else {
            self.status = "Titanium.exe is not installed. Use the Titanium installer.".to_string();
            return false;
        };
        let mut cmd = Command::new(&manager);
        if check {
            cmd.arg("--check");
        }
        match cmd.spawn() {
            Ok(_) => {
                self.status = "Opened Titanium to manage apps and updates.".to_string();
                true
            }
            Err(e) => {
                self.status = format!("Could not open Titanium.exe: {e}");
                false
            }
        }
    }

    fn busy_row(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        let mut cancel_clicked = false;
        if let Some(job) = &self.busy {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&job.title)
                        .size(12.0)
                        .strong()
                        .color(ACCENT),
                );
                if job.progress >= 0.0 {
                    ui.add(
                        egui::ProgressBar::new(job.progress.clamp(0.0, 1.0))
                            .desired_width(220.0)
                            .fill(ACCENT),
                    );
                } else {
                    ui.spinner();
                }
                ui.label(
                    RichText::new(shorten(&job.message, 58))
                        .size(11.0)
                        .color(MUTED),
                );
                if ui
                    .add(top_button("Cancel"))
                    .on_hover_text("Stop the current job")
                    .clicked()
                {
                    cancel_clicked = true;
                }
            });
        }
        if cancel_clicked {
            self.request_cancel();
        }
    }

    fn extract_ui(&mut self, ui: &mut egui::Ui) {
        let mut refresh_clicked = false;
        let mut open_clicked = false;
        let mut pick_target = false;
        let mut extract_clicked = false;
        let width = ui.available_width();

        egui::Frame::none()
            .fill(CARD)
            .stroke(Stroke::new(1.0_f32, LINE))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
            .show(ui, |ui| {
                ui.set_width((width - 24.0).max(200.0));
                ui.label(
                    RichText::new("Extract an archive")
                        .size(13.0)
                        .strong()
                        .color(ACCENT),
                );
                ui.horizontal(|ui| {
                    let button_w = 108.0 + 78.0 + 16.0;
                    let field_w = (ui.available_width() - button_w).max(180.0);
                    ui.add_sized(
                        [field_w, 28.0],
                        egui::TextEdit::singleline(&mut self.archive_path)
                            .hint_text("Archive path: choose a .zip, .tar, .tar.gz, .tgz, .tar.bz2, .gz or .bz2 file"),
                    );
                    if ui.add(top_button("Open archive")).clicked() {
                        open_clicked = true;
                    }
                    if ui.add(top_button("Refresh")).clicked() {
                        refresh_clicked = true;
                    }
                });
                if !self.archive_info.is_empty() {
                    ui.label(RichText::new(&self.archive_info).size(11.0).color(MUTED));
                }
                if let Some(error) = &self.archive_error {
                    if !self.archive_entries.is_empty() {
                        ui.label(RichText::new(error).size(11.0).color(WARN));
                    }
                }
                if self.archive_info.is_empty() && self.archive_error.is_none() {
                    ui.label(
                        RichText::new(
                            "Supported: ZIP, TAR, TAR.GZ/TGZ, TAR.BZ2/TBZ2, GZ and BZ2. ZIP passwords are supported; 7Z and RAR are not.",
                        )
                        .size(10.5)
                        .color(MUTED),
                    );
                }
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Password").size(11.5).color(MUTED));
                    ui.add_sized(
                        [220.0, 26.0],
                        egui::TextEdit::singleline(&mut self.extract_password)
                            .password(!self.show_extract_password)
                            .hint_text("ZIP password, if protected"),
                    );
                    ui.checkbox(&mut self.show_extract_password, "Show");
                    ui.label(
                        RichText::new("Used only for password protected ZIP files")
                            .size(10.5)
                            .color(MUTED),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Extract to").size(11.5).color(MUTED));
                    let field_w = (ui.available_width() - 150.0).max(180.0);
                    ui.add_sized(
                        [field_w, 26.0],
                        egui::TextEdit::singleline(&mut self.target_dir)
                            .hint_text("Folder to extract into"),
                    );
                    if ui.add(top_button("Choose folder")).clicked() {
                        pick_target = true;
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .add(accent_button("Extract"))
                        .on_hover_text("Extract the archive into the folder above")
                        .clicked()
                    {
                        extract_clicked = true;
                    }
                    ui.label(
                        RichText::new(
                            "Files are written only inside the chosen folder. Unsafe paths and links are skipped.",
                        )
                        .size(10.5)
                        .color(MUTED),
                    );
                });
                self.busy_row(ui);
            });
        ui.add_space(8.0);

        let list_h = (ui.available_height() - 4.0).max(120.0);
        let list_w = ui.available_width();
        egui::Frame::none()
            .fill(CARD)
            .stroke(Stroke::new(1.0_f32, LINE))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                let inner_w = (list_w - 26.0).max(160.0);
                let inner_h = (list_h - 18.0).max(100.0);
                ui.set_min_size(egui::vec2(inner_w, inner_h));
                ui.set_max_size(egui::vec2(inner_w, inner_h));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Contents")
                            .size(13.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(
                        RichText::new(format!("- {} entries", self.archive_entries.len()))
                            .size(11.0)
                            .color(MUTED),
                    );
                });
                ui.add_space(4.0);
                let scroll_h = (inner_h - 30.0).max(48.0);
                egui::ScrollArea::vertical()
                    .id_salt("titanium_pack_entries")
                    .auto_shrink([false, false])
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        if self.archive_entries.is_empty() {
                            if let Some(error) = &self.archive_error {
                                ui.label(RichText::new(error).size(12.0).color(WARN));
                                return;
                            }
                            ui.label(
                                RichText::new(
                                    "No archive loaded yet. Press Open archive, paste a path, or drop an archive file on this window.",
                                )
                                .size(12.0)
                                .color(MUTED),
                            );
                            return;
                        }
                        for entry in &self.archive_entries {
                            let kind = if entry.is_dir { "FOLDER" } else { "FILE" };
                            let size = if entry.is_dir {
                                String::new()
                            } else if entry.size > 0 {
                                human_size(entry.size)
                            } else {
                                "--".to_string()
                            };
                            let locked = if entry.encrypted { "  [LOCKED]" } else { "" };
                            let label = format!(
                                "[{}] {}{}",
                                kind,
                                shorten(&entry.name, 92),
                                locked
                            );
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(label)
                                        .size(12.0)
                                        .color(if entry.encrypted { ACCENT } else { TEXT }),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if let Some(compressed) = entry.compressed {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} -> {}",
                                                    human_size(entry.size),
                                                    human_size(compressed)
                                                ))
                                                .size(10.0)
                                                .color(MUTED),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(size)
                                                .size(10.5)
                                                .color(MUTED),
                                        );
                                    },
                                );
                            });
                        }
                    });
            });

        if open_clicked {
            self.open_archive_dialog();
        }
        if refresh_clicked {
            self.refresh_archive();
        }
        if pick_target {
            self.choose_target_dir();
        }
        if extract_clicked {
            self.start_extract();
        }
    }

    fn create_ui(&mut self, ui: &mut egui::Ui) {
        let mut browse_clicked = false;
        let mut add_files = false;
        let mut add_folder = false;
        let mut remove_selected = false;
        let mut clear_sources = false;
        let mut create_clicked = false;
        let width = ui.available_width();

        egui::Frame::none()
            .fill(CARD)
            .stroke(Stroke::new(1.0_f32, LINE))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
            .show(ui, |ui| {
                ui.set_width((width - 24.0).max(200.0));
                ui.label(
                    RichText::new("Create a new archive")
                        .size(13.0)
                        .strong()
                        .color(ACCENT),
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Format").size(11.5).color(MUTED));
                    let mut chosen = self.create_format;
                    egui::ComboBox::from_id_salt("titanium_pack_format")
                        .selected_text(self.create_format.label())
                        .width(116.0)
                        .show_ui(ui, |ui| {
                            for format in ArchiveFormat::create_choices() {
                                ui.selectable_value(&mut chosen, format, format.label());
                            }
                        });
                    if chosen != self.create_format {
                        self.create_format = chosen;
                        self.create_path = with_format_extension(&self.create_path, chosen);
                    }
                    ui.label(
                        RichText::new("ZIP is the only format here with password protection")
                            .size(10.5)
                            .color(MUTED),
                    );
                });
                ui.horizontal(|ui| {
                    let button_w = 94.0 + 16.0;
                    let field_w = (ui.available_width() - button_w).max(180.0);
                    ui.add_sized(
                        [field_w, 28.0],
                        egui::TextEdit::singleline(&mut self.create_path)
                            .hint_text("Where to save the new archive"),
                    );
                    if ui.add(top_button("Browse...")).clicked() {
                        browse_clicked = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Password").size(11.5).color(MUTED));
                    let zip_selected = self.create_format == ArchiveFormat::Zip;
                    ui.add_enabled(
                        zip_selected,
                        egui::TextEdit::singleline(&mut self.create_password)
                            .password(!self.show_create_password)
                            .hint_text("Optional password for ZIP"),
                    );
                    ui.add_enabled_ui(zip_selected, |ui| {
                        ui.checkbox(&mut self.show_create_password, "Show");
                    });
                    let note = if zip_selected {
                        "ZIP files are protected with AES-256 encryption".to_string()
                    } else {
                        format!(
                            "{} does not support passwords; the password will not be used",
                            self.create_format.label()
                        )
                    };
                    ui.label(RichText::new(note).size(10.5).color(MUTED));
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    if ui.add(accent_button("Create archive")).clicked() {
                        create_clicked = true;
                    }
                    ui.label(
                        RichText::new(
                            "ZIP uses Deflate compression. TAR.GZ and TAR.BZ2 use compression level 6.",
                        )
                        .size(10.5)
                        .color(MUTED),
                    );
                });
                self.busy_row(ui);
            });
        ui.add_space(8.0);

        let list_h = (ui.available_height() - 4.0).max(140.0);
        let list_w = ui.available_width();
        egui::Frame::none()
            .fill(CARD)
            .stroke(Stroke::new(1.0_f32, LINE))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                let inner_w = (list_w - 26.0).max(160.0);
                let inner_h = (list_h - 18.0).max(110.0);
                ui.set_min_size(egui::vec2(inner_w, inner_h));
                ui.set_max_size(egui::vec2(inner_w, inner_h));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Files and folders to add")
                            .size(13.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(
                        RichText::new(format!("- {} items", self.sources.len()))
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if ui.add(top_button("Clear")).clicked() {
                                clear_sources = true;
                            }
                            if ui.add(top_button("Remove")).clicked() {
                                remove_selected = true;
                            }
                            if ui.add(top_button("Add folder")).clicked() {
                                add_folder = true;
                            }
                            if ui.add(top_button("Add files")).clicked() {
                                add_files = true;
                            }
                        },
                    );
                });
                ui.add_space(4.0);
                let scroll_h = (inner_h - 30.0).max(54.0);
                egui::ScrollArea::vertical()
                    .id_salt("titanium_pack_sources")
                    .auto_shrink([false, false])
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        if self.sources.is_empty() {
                            ui.label(
                                RichText::new(
                                    "Nothing added yet. Use Add files, Add folder, or drop files and folders on this window. Folders keep their names inside the archive.",
                                )
                                .size(12.0)
                                .color(MUTED),
                            );
                            return;
                        }
                        for (index, source) in self.sources.iter().enumerate() {
                            let selected = self.selected_source == Some(index);
                            let kind = if source.is_dir() { "FOLDER" } else { "FILE" };
                            let label = format!("[{}] {}", kind, shorten(&path_text(source), 96));
                            let resp = ui.selectable_label(
                                selected,
                                RichText::new(label)
                                    .size(12.0)
                                    .color(if selected { ACCENT } else { TEXT }),
                            );
                            if resp.clicked() {
                                self.selected_source = Some(index);
                            }
                        }
                    });
            });

        if browse_clicked {
            self.browse_create_path();
        }
        if add_files {
            self.add_files_dialog();
        }
        if add_folder {
            self.add_folder_dialog();
        }
        if remove_selected {
            self.remove_selected_source();
        }
        if clear_sources {
            self.clear_sources();
        }
        if create_clicked {
            self.start_create();
        }
    }
}

impl eframe::App for PackApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(request) = self.incoming.try_recv() {
            match request {
                IpcRequest::Activate => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                IpcRequest::Open(path) => {
                    self.open_path(&path);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }
        self.poll_job();

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            if self.tab == Tab::Extract {
                if let Some(first) = dropped.iter().find(|p| p.is_file()).cloned() {
                    self.set_archive(&first);
                } else if let Some(dir) = dropped.iter().find(|p| p.is_dir()).cloned() {
                    self.open_path(&dir);
                }
            } else {
                self.add_sources(dropped);
            }
        }

        let mut want_manager = false;
        let mut want_check = false;

        egui::TopBottomPanel::top("pack_header")
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(14.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon {
                        ui.add(egui::Image::new((tex.id(), egui::vec2(30.0, 30.0))));
                    }
                    ui.label(
                        RichText::new("Titanium Pack")
                            .size(18.0)
                            .strong()
                            .color(ACCENT),
                    );
                    egui::Frame::none()
                        .fill(CONTROL)
                        .stroke(Stroke::new(1.0_f32, LINE))
                        .rounding(egui::Rounding::same(6.0))
                        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("v{VERSION}"))
                                    .size(10.5)
                                    .color(MUTED),
                            );
                        });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(accent_button("Titanium Apps"))
                            .on_hover_text("Open Titanium to install or update apps")
                            .clicked()
                        {
                            want_manager = true;
                        }
                        if ui.add(top_button("Settings")).clicked() {
                            self.show_settings = true;
                        }
                    });
                });
            });

        egui::TopBottomPanel::bottom("pack_status")
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(14.0, 5.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(shorten(&self.status, 72))
                            .size(10.5)
                            .color(if self.busy.is_some() { ACCENT } else { MUTED }),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let reg = if self.registered {
                            "Open with: registered"
                        } else {
                            "Open with: not registered"
                        };
                        ui.label(
                            RichText::new(format!("{reg}  |  v{VERSION}"))
                                .size(10.5)
                                .color(if self.registered { ACCENT } else { MUTED }),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(12.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for tab in [Tab::Extract, Tab::Create] {
                        let label = match tab {
                            Tab::Extract => "Extract",
                            Tab::Create => "Create",
                        };
                        let active = self.tab == tab;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(label).size(13.0).strong().color(if active {
                                        ACCENT
                                    } else {
                                        Color32::from_rgb(206, 220, 238)
                                    }),
                                )
                                .fill(if active { ACTIVE_FILL } else { Color32::TRANSPARENT })
                                .stroke(if active {
                                    Stroke::new(1.0_f32, ACCENT)
                                } else {
                                    Stroke::NONE
                                })
                                .rounding(egui::Rounding::same(6.0))
                                .min_size(egui::vec2(88.0, 30.0)),
                            )
                            .clicked()
                        {
                            self.tab = tab;
                        }
                    }
                    ui.label(
                        RichText::new("ZIP  |  TAR  |  TAR.GZ  |  TAR.BZ2  |  GZ  |  BZ2")
                            .size(10.5)
                            .color(MUTED),
                    );
                });
                ui.add_space(8.0);
                match self.tab {
                    Tab::Extract => self.extract_ui(ui),
                    Tab::Create => self.create_ui(ui),
                }
            });

        if self.show_settings {
            let mut open = self.show_settings;
            let mut want_register = false;
            let mut want_unregister = false;
            let mut want_defaults = false;
            let detail = self.integration_detail.clone();
            let registered = self.registered;
            egui::Window::new("Titanium Pack settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(470.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Titanium Pack")
                            .size(17.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(format!("Version {VERSION}"));
                    ui.label(
                        RichText::new(
                            "Create and extract archives in one window. Extract: ZIP, TAR, TAR.GZ/TGZ, TAR.BZ2/TBZ2, GZ and BZ2. Create: ZIP, TAR, TAR.GZ and TAR.BZ2.",
                        )
                        .size(12.0)
                        .color(MUTED),
                    );
                    ui.label(
                        RichText::new(
                            "Passwords: ZIP files can be created with AES-256 password protection. ZIP files protected with AES or ZipCrypto can be extracted with the password. TAR, GZIP and BZIP2 have no standard password protection. 7Z, RAR and other formats are not supported.",
                        )
                        .size(11.0)
                        .color(MUTED),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Open with > Titanium Pack")
                            .size(13.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(
                        RichText::new(if registered {
                            format!("Status: registered for this account. {detail}")
                        } else {
                            format!("Status: not registered. {detail}")
                        })
                        .size(11.5)
                        .color(if registered { TEXT } else { MUTED }),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Formats: {}",
                            OPEN_WITH_EXTS
                                .iter()
                                .map(|e| format!(".{e}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                        .size(10.5)
                        .color(MUTED),
                    );
                    ui.label(
                        RichText::new(
                            "Registration is per account (HKCU) and does not change your default apps or take over file types. Windows may still ask which app to use the first time.",
                        )
                        .size(10.5)
                        .color(MUTED),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(accent_button("Register / refresh Open with"))
                            .clicked()
                        {
                            want_register = true;
                        }
                        if ui.add(top_button("Remove Open with")).clicked() {
                            want_unregister = true;
                        }
                        if ui.add(top_button("Default apps")).clicked() {
                            want_defaults = true;
                        }
                    });
                    ui.add_space(8.0);
                    if ui.add(accent_button("Open Titanium to manage apps")).clicked() {
                        want_manager = true;
                    }
                    if ui.add(top_button("Check for app updates")).clicked() {
                        want_check = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "App data folder: {}",
                            brand::app_data_dir(brand::PACK_DIR).display()
                        ))
                        .size(10.5)
                        .color(MUTED),
                    );
                });
            self.show_settings = open;
            if want_register {
                self.register_integration();
            }
            if want_unregister {
                self.remove_integration();
            }
            if want_defaults {
                if open_default_apps() {
                    self.status = "Opened Windows Default apps.".to_string();
                } else {
                    self.status = "Could not open Windows Default apps.".to_string();
                }
            }
        }

        if want_manager {
            self.open_manager(false);
        }
        if want_check {
            self.open_manager(true);
        }
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [13.0 / 255.0, 24.0 / 255.0, 38.0 / 255.0, 1.0]
    }
}

fn main() -> eframe::Result<()> {
    let title = "Titanium Pack".to_string();
    let initial = initial_path();
    if forward_to_running(initial.as_deref()) {
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([980.0, 720.0])
        .with_min_inner_size([760.0, 560.0]);
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            style(&cc.egui_ctx);
            let (incoming_tx, incoming_rx) = mpsc::channel();
            spawn_path_server(cc.egui_ctx.clone(), incoming_tx);
            Ok(Box::new(PackApp::new(
                cc.egui_ctx.clone(),
                initial,
                incoming_rx,
            )))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "titanium_pack_test_{name}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create test dir");
        dir
    }

    fn no_progress(_: f32, _: String) {}
    fn cancel_flag() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn detects_archive_formats() {
        assert_eq!(ArchiveFormat::detect(Path::new("a.ZIP")), ArchiveFormat::Zip);
        assert_eq!(ArchiveFormat::detect(Path::new("a.tar.gz")), ArchiveFormat::TarGz);
        assert_eq!(ArchiveFormat::detect(Path::new("a.TGZ")), ArchiveFormat::TarGz);
        assert_eq!(ArchiveFormat::detect(Path::new("a.tar.bz2")), ArchiveFormat::TarBz2);
        assert_eq!(ArchiveFormat::detect(Path::new("a.tbz2")), ArchiveFormat::TarBz2);
        assert_eq!(ArchiveFormat::detect(Path::new("a.tar")), ArchiveFormat::Tar);
        assert_eq!(ArchiveFormat::detect(Path::new("a.gz")), ArchiveFormat::Gzip);
        assert_eq!(ArchiveFormat::detect(Path::new("a.bz2")), ArchiveFormat::Bzip2);
        assert_eq!(
            ArchiveFormat::detect(Path::new("a.7z")),
            ArchiveFormat::Unsupported
        );
    }

    #[test]
    fn computes_archive_stems_and_extensions() {
        assert_eq!(archive_stem(Path::new("C:/x/My Files.tar.gz")), "My Files");
        assert_eq!(archive_stem(Path::new("song.mp3.gz")), "song.mp3");
        assert_eq!(strip_any_archive_suffix("photo.GZ"), "photo");
        assert_eq!(
            PathBuf::from(with_format_extension(
                "C:/Downloads/archive.zip",
                ArchiveFormat::TarGz
            )),
            PathBuf::from("C:/Downloads").join("archive.tar.gz")
        );
        assert_eq!(human_size(1536), "1.5 KB");
    }

    #[test]
    fn rejects_unsafe_relative_paths() {
        assert_eq!(
            safe_relative_path(Path::new("folder/file.txt")),
            Some(PathBuf::from("folder").join("file.txt"))
        );
        assert!(safe_relative_path(Path::new("../escape.txt")).is_none());
        assert!(safe_relative_path(Path::new("C:/Windows/evil.txt")).is_none());
        assert!(safe_relative_path(Path::new("/root/file")).is_none());
        assert!(safe_relative_path(Path::new("")).is_none());
    }

    #[test]
    fn creates_extracts_and_lists_zip_with_password() {
        let dir = test_dir("zip_password");
        let source = dir.join("source");
        fs::create_dir_all(source.join("docs")).unwrap();
        fs::write(source.join("docs").join("hello.txt"), b"hello pack").unwrap();
        fs::write(source.join("root.bin"), [1u8, 2, 3, 4, 5]).unwrap();
        let archive = dir.join("test.zip");
        let summary = create_archive(
            ArchiveFormat::Zip,
            &archive,
            &[source.clone()],
            Some("secret"),
            &no_progress,
            &cancel_flag(),
        )
        .expect("create zip");
        assert_eq!(summary.files, 2);
        assert!(summary.encrypted);
        let listed = list_archive(&archive).expect("list zip");
        assert!(listed.iter().all(|e| e.is_dir || e.encrypted));
        let dest = dir.join("out");
        let cancel = cancel_flag();
        assert!(extract_archive(&archive, &dest, None, &no_progress, &cancel).is_err());
        let wrong = extract_archive(&archive, &dest, Some("wrong"), &no_progress, &cancel);
        assert!(wrong.is_err());
        let ok = extract_archive(&archive, &dest, Some("secret"), &no_progress, &cancel)
            .expect("extract zip");
        assert_eq!(ok.files, 2);
        assert_eq!(fs::read(dest.join("source/docs/hello.txt")).unwrap(), b"hello pack");
        assert_eq!(fs::read(dest.join("source/root.bin")).unwrap(), vec![1, 2, 3, 4, 5]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn creates_and_extracts_plain_zip() {
        let dir = test_dir("zip_plain");
        let file = dir.join("note.txt");
        fs::write(&file, b"plain note").unwrap();
        let archive = dir.join("plain.zip");
        create_archive(
            ArchiveFormat::Zip,
            &archive,
            &[file.clone()],
            None,
            &no_progress,
            &cancel_flag(),
        )
        .expect("create plain zip");
        let listed = list_archive(&archive).expect("list plain zip");
        assert_eq!(listed.len(), 1);
        assert!(!listed[0].encrypted);
        let dest = dir.join("out");
        extract_archive(&archive, &dest, None, &no_progress, &cancel_flag())
            .expect("extract plain zip");
        assert_eq!(fs::read(dest.join("note.txt")).unwrap(), b"plain note");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn creates_and_extracts_tar_gz_and_bz2() {
        let dir = test_dir("tar_family");
        let folder = dir.join("folder");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.txt"), b"alpha").unwrap();
        for (format, file_name) in [
            (ArchiveFormat::Tar, "data.tar"),
            (ArchiveFormat::TarGz, "data.tar.gz"),
            (ArchiveFormat::TarBz2, "data.tar.bz2"),
        ] {
            let archive = dir.join(file_name);
            create_archive(
                format,
                &archive,
                &[folder.clone()],
                None,
                &no_progress,
                &cancel_flag(),
            )
            .unwrap_or_else(|e| panic!("create {}: {e}", format.label()));
            let listed = list_archive(&archive).unwrap_or_else(|e| panic!("list {}: {e}", format.label()));
            assert!(listed.iter().any(|e| e.name.ends_with("a.txt")));
            let dest = dir.join(format!("out_{}", format.label().replace('.', "_")));
            extract_archive(&archive, &dest, None, &no_progress, &cancel_flag())
                .unwrap_or_else(|e| panic!("extract {}: {e}", format.label()));
            assert_eq!(fs::read(dest.join("folder").join("a.txt")).unwrap(), b"alpha");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_single_gz_and_bz2() {
        let dir = test_dir("single_streams");
        let source = dir.join("notes.txt");
        fs::write(&source, b"single stream data").unwrap();
        let gz = dir.join("notes.txt.gz");
        {
            let mut encoder = GzEncoder::new(File::create(&gz).unwrap(), GzCompression::new(6));
            encoder.write_all(b"single stream data").unwrap();
            encoder.finish().unwrap();
        }
        let bz2 = dir.join("notes.txt.bz2");
        {
            let mut encoder =
                bzip2::write::BzEncoder::new(File::create(&bz2).unwrap(), bzip2::Compression::new(6));
            encoder.write_all(b"single stream data").unwrap();
            encoder.finish().unwrap();
        }
        let out_gz = dir.join("out_gz");
        extract_archive(&gz, &out_gz, None, &no_progress, &cancel_flag()).unwrap();
        assert_eq!(fs::read(out_gz.join("notes.txt")).unwrap(), b"single stream data");
        let out_bz2 = dir.join("out_bz2");
        extract_archive(&bz2, &out_bz2, None, &no_progress, &cancel_flag()).unwrap();
        assert_eq!(fs::read(out_bz2.join("notes.txt")).unwrap(), b"single stream data");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extraction_skips_path_traversal_entries() {
        let dir = test_dir("traversal");
        let archive = dir.join("evil.zip");
        {
            let file = File::create(&archive).unwrap();
            let mut writer = ZipWriter::new(file);
            writer
                .start_file("../escape.txt", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"bad").unwrap();
            writer.start_file("safe.txt", SimpleFileOptions::default()).unwrap();
            writer.write_all(b"good").unwrap();
            writer.finish().unwrap();
        }
        let dest = dir.join("out");
        let summary = extract_archive(&archive, &dest, None, &no_progress, &cancel_flag()).unwrap();
        assert_eq!(summary.files, 1);
        assert_eq!(summary.skipped, 1);
        assert!(dest.join("safe.txt").is_file());
        assert!(!dir.join("escape.txt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unsupported_archives_report_clear_error() {
        let dir = test_dir("unsupported");
        let path = dir.join("file.7z");
        fs::write(&path, b"not supported").unwrap();
        assert!(list_archive(&path).unwrap_err().contains("cannot open"));
        assert!(extract_archive(&path, &dir.join("out"), None, &no_progress, &cancel_flag())
            .unwrap_err()
            .contains("cannot open"));
        let _ = fs::remove_dir_all(&dir);
    }
}
