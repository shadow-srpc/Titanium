//! The code-side `payload/` folder, mirrored into the install folder.
//!
//! `build.rs` embeds every file under `payload/` (artwork, fonts and anything
//! else added there) into the program, so the installer can recreate the same
//! folder tree in `C:\Program Files\<name>` without a hard-coded list of files.

// Shared by all three binaries, so some helpers are unused in each target.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use sha2::{Digest, Sha256};

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

/// How many files the build bundled from `payload/`.
pub fn file_count() -> usize {
    PAYLOAD.len()
}

/// Write every payload file under `dest`, creating the folders it needs.
/// Existing files are replaced, so a reinstall refreshes the shipped files.
pub fn write_all(dest: &Path) -> Result<(), String> {
    for (rel, bytes) in PAYLOAD {
        let path = dest.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        fs::write(&path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// How many payload files sit under `prefix`, for example `extension/`.
pub fn prefix_count(prefix: &str) -> usize {
    PAYLOAD
        .iter()
        .filter(|(rel, _)| rel.starts_with(prefix))
        .count()
}

/// Write only the payload files under `prefix`, so the setup program can put
/// the browser extension in place without the program or the artwork. Returns
/// how many files were written.
pub fn write_prefix(dest: &Path, prefix: &str) -> Result<usize, String> {
    let mut written = 0;
    for (rel, bytes) in PAYLOAD {
        if !rel.starts_with(prefix) {
            continue;
        }
        let path = dest.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        fs::write(&path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        written += 1;
    }
    if written == 0 {
        return Err(format!("this build has no {prefix} files"));
    }
    Ok(written)
}

/// The embedded bytes for one payload file.
pub fn bytes(rel: &str) -> Option<&'static [u8]> {
    PAYLOAD
        .iter()
        .find(|(name, _)| *name == rel)
        .map(|(_, bytes)| *bytes)
}

/// Write one payload file under `dest`, creating its folders first.
pub fn write_one(dest: &Path, rel: &str) -> Result<(), String> {
    let Some(bytes) = bytes(rel) else {
        return Err(format!("{rel} is not part of the payload"));
    };
    let path = dest.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    fs::write(&path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn hash_bytes(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// The SHA-256 of every file built into this exe, calculated once per run.
fn expected_hashes() -> &'static HashMap<&'static str, [u8; 32]> {
    static HASHES: OnceLock<HashMap<&'static str, [u8; 32]>> = OnceLock::new();
    HASHES.get_or_init(|| {
        PAYLOAD
            .iter()
            .map(|(rel, bytes)| (*rel, hash_bytes(bytes)))
            .collect()
    })
}

/// The files and folders a full integrity check compares against the build.
pub struct TreeCheck {
    pub checked_files: usize,
    pub checked_dirs: usize,
    pub changed: Vec<String>,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
    pub missing_dirs: Vec<String>,
    pub extra_dirs: Vec<String>,
}

impl TreeCheck {
    pub fn clean(&self) -> bool {
        self.changed.is_empty()
            && self.missing.is_empty()
            && self.extra.is_empty()
            && self.missing_dirs.is_empty()
            && self.extra_dirs.is_empty()
    }

    fn sample(names: &[String]) -> String {
        let shown: Vec<&str> = names.iter().take(4).map(String::as_str).collect();
        let more = names.len().saturating_sub(shown.len());
        if more > 0 {
            format!("{} and {more} more", shown.join(", "))
        } else {
            shown.join(", ")
        }
    }

    /// A short line for the security alert. It names the kinds of damage and
    /// gives examples, so the user knows what changed.
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !self.changed.is_empty() {
            parts.push(format!(
                "{} changed file{}: {}",
                self.changed.len(),
                if self.changed.len() == 1 { "" } else { "s" },
                Self::sample(&self.changed)
            ));
        }
        if !self.missing.is_empty() {
            parts.push(format!(
                "{} missing file{}: {}",
                self.missing.len(),
                if self.missing.len() == 1 { "" } else { "s" },
                Self::sample(&self.missing)
            ));
        }
        if !self.extra.is_empty() {
            parts.push(format!(
                "{} unexpected file{}: {}",
                self.extra.len(),
                if self.extra.len() == 1 { "" } else { "s" },
                Self::sample(&self.extra)
            ));
        }
        if !self.missing_dirs.is_empty() {
            parts.push(format!(
                "{} missing folder{}: {}",
                self.missing_dirs.len(),
                if self.missing_dirs.len() == 1 { "" } else { "s" },
                Self::sample(&self.missing_dirs)
            ));
        }
        if !self.extra_dirs.is_empty() {
            parts.push(format!(
                "{} unexpected folder{}: {}",
                self.extra_dirs.len(),
                if self.extra_dirs.len() == 1 { "" } else { "s" },
                Self::sample(&self.extra_dirs)
            ));
        }
        format!(
            "{} files and {} folders checked. {}",
            self.checked_files,
            self.checked_dirs,
            parts.join("; ")
        )
    }
}

fn expected_layout() -> (HashSet<String>, HashSet<String>) {
    let mut files = HashSet::new();
    let mut dirs = HashSet::new();
    for (rel, _) in PAYLOAD {
        files.insert(rel.to_string());
        let mut parts: Vec<&str> = rel.split('/').collect();
        parts.pop();
        let mut cur = String::new();
        for part in parts {
            if !cur.is_empty() {
                cur.push('/');
            }
            cur.push_str(part);
            dirs.insert(cur.clone());
        }
    }
    dirs.insert("assets".to_string());
    dirs.insert("fonts".to_string());
    (files, dirs)
}

fn scan_tree(
    dest: &Path,
    rel_dir: &str,
    expected_files: &HashSet<String>,
    expected_dirs: &HashSet<String>,
    top_dirs: &HashSet<String>,
    extra: &mut Vec<String>,
    extra_dirs: &mut Vec<String>,
) {
    let dir = if rel_dir.is_empty() {
        dest.to_path_buf()
    } else {
        dest.join(rel_dir)
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let rel = if rel_dir.is_empty() {
            name.clone()
        } else {
            format!("{rel_dir}/{name}")
        };
        let path = entry.path();
        if path.is_dir() {
            if rel_dir.is_empty() {
                if top_dirs.contains(&name) {
                    if expected_dirs.contains(&name) {
                        scan_tree(dest, &rel, expected_files, expected_dirs, top_dirs, extra, extra_dirs);
                    }
                } else {
                    extra_dirs.push(rel);
                }
            } else if expected_dirs.contains(&rel) {
                scan_tree(dest, &rel, expected_files, expected_dirs, top_dirs, extra, extra_dirs);
            } else {
                extra_dirs.push(rel);
            }
            continue;
        }
        if rel_dir.is_empty() {
            let lower = name.to_ascii_lowercase();
            let program = lower.ends_with(".exe") || lower.ends_with(".old");
            if !expected_files.contains(&rel) && !program {
                extra.push(rel);
            }
        } else if !expected_files.contains(&rel) {
            let user_font = rel.starts_with("fonts/") && is_user_font(&path);
            if !user_font {
                extra.push(rel);
            }
        }
    }
}

/// Compare every shipped file by SHA-256 and check the folder layout: missing,
/// changed and unexpected files, plus missing and unexpected folders. Extra
/// user fonts, programs, suite app folders and the versions folder are allowed.
pub fn integrity_check(dest: &Path) -> TreeCheck {
    let hashes = expected_hashes();
    let (expected_files, expected_dirs) = expected_layout();
    let mut result = TreeCheck {
        checked_files: hashes.len(),
        checked_dirs: expected_dirs.len(),
        changed: Vec::new(),
        missing: Vec::new(),
        extra: Vec::new(),
        missing_dirs: Vec::new(),
        extra_dirs: Vec::new(),
    };
    for (rel, expected) in hashes {
        match fs::read(dest.join(rel)) {
            Ok(bytes) => {
                if hash_bytes(&bytes) != *expected {
                    result.changed.push((*rel).to_string());
                }
            }
            Err(_) => result.missing.push((*rel).to_string()),
        }
    }
    for rel in &expected_dirs {
        if !dest.join(rel).is_dir() {
            result.missing_dirs.push(rel.clone());
        }
    }
    let mut top_dirs: HashSet<String> = expected_dirs
        .iter()
        .filter(|rel| !rel.contains('/'))
        .cloned()
        .collect();
    for name in [
        "versions",
        crate::brand::NOTES_DIR,
        crate::brand::CALCULATOR_DIR,
        crate::brand::PLAYER_DIR,
        crate::brand::PHOTOS_DIR,
        crate::brand::PACK_DIR,
    ] {
        top_dirs.insert(name.to_string());
    }
    scan_tree(
        dest,
        "",
        &expected_files,
        &expected_dirs,
        &top_dirs,
        &mut result.extra,
        &mut result.extra_dirs,
    );
    result.changed.sort();
    result.missing.sort();
    result.extra.sort();
    result.missing_dirs.sort();
    result.extra_dirs.sort();
    result
}

/// Payload files under `dest` that are missing, unreadable or no longer match
/// the copy built into this exe (so a half-written or damaged file counts).
pub fn damaged(dest: &Path) -> Vec<String> {
    PAYLOAD
        .iter()
        .filter(|(rel, bytes)| {
            fs::read(dest.join(rel))
                .map(|on_disk| on_disk != *bytes)
                .unwrap_or(true)
        })
        .map(|(rel, _)| (*rel).to_string())
        .collect()
}

/// What a repair pass found and did.
pub struct Repair {
    /// How many payload files this build ships.
    pub checked: usize,
    /// Files that were missing, truncated or changed, and are back in place.
    pub restored: Vec<String>,
    /// Files that are still wrong, with the reason each one could not be written.
    pub failed: Vec<(String, String)>,
}

impl Repair {
    /// True when nothing had to be restored and nothing failed: the folder
    /// already matched this build file for file.
    pub fn clean(&self) -> bool {
        self.restored.is_empty() && self.failed.is_empty()
    }

    /// True when every file is in place now, even if this pass restored some.
    /// A successful repair is healthy and must not be reported as an error.
    pub fn healthy(&self) -> bool {
        self.failed.is_empty()
    }
}

/// Compare every payload file with the copy built into this exe and rewrite the
/// ones that are missing, truncated or changed. Each file is checked and
/// written on its own, so one locked or read-only file does not stop the rest,
/// and every file that came back is named in the result.
pub fn repair(dest: &Path) -> Repair {
    let mut report = Repair {
        checked: PAYLOAD.len(),
        restored: Vec::new(),
        failed: Vec::new(),
    };
    for (rel, bytes) in PAYLOAD {
        let path = dest.join(rel);
        if fs::read(&path).map(|disk| disk == *bytes).unwrap_or(false) {
            continue;
        }
        let written = write_one(dest, rel).and_then(|()| {
            fs::read(&path)
                .map_err(|e| format!("cannot read it back: {e}"))
                .and_then(|disk| {
                    if disk == *bytes {
                        Ok(())
                    } else {
                        Err("the file on disk still differs".to_string())
                    }
                })
        });
        match written {
            Ok(()) => report.restored.push((*rel).to_string()),
            Err(e) => report.failed.push(((*rel).to_string(), e)),
        }
    }
    report
}

/// Remove extra files and folders that do not belong in the install folder.
/// This keeps programs, update leftovers and user fonts, the same rules as the
/// integrity check. Used by Repair after an alert about tampering.
/// Returns the paths that were removed.
pub fn remove_extra_tree(dest: &Path) -> Vec<String> {
    let check = integrity_check(dest);
    let mut removed = Vec::new();
    for rel in check.extra.iter().chain(check.extra_dirs.iter()) {
        let path = dest.join(rel);
        if path.is_dir() {
            if fs::remove_dir_all(&path).is_ok() {
                removed.push(format!("{rel}/"));
            }
        } else if fs::remove_file(&path).is_ok() {
            removed.push(rel.clone());
        }
    }
    removed
}

/// Name of the record, kept in the app's data folder, of the payload files this
/// app has put in the install folder.
pub const RECORD_NAME: &str = "payload-files.txt";

/// Write the list of payload files this build ships, so a later build knows
/// which files it may remove from the install folder.
pub fn write_record(record: &Path) -> Result<(), String> {
    let mut text = String::with_capacity(PAYLOAD.len() * 32);
    for (rel, _) in PAYLOAD {
        text.push_str(rel);
        text.push('\n');
    }
    if let Some(parent) = record.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    fs::write(record, text).map_err(|e| format!("cannot write {}: {e}", record.display()))
}

/// Programs and update leftovers at the top of the install folder, which the
/// payload does not ship and the mirror must not delete.
fn is_program_file(path: &Path) -> bool {
    path.extension()
        .map(|e| matches!(e.to_string_lossy().to_ascii_lowercase().as_str(), "exe" | "old"))
        .unwrap_or(false)
}

/// A font the user dropped into `fonts/`. The payload's own fonts are mirrored;
/// extra ones stay, so custom fonts keep working.
fn is_user_font(path: &Path) -> bool {
    path.extension()
        .map(|e| matches!(e.to_string_lossy().to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc"))
        .unwrap_or(false)
}

/// Delete everything in one payload folder that the payload does not ship, and
/// remove the folders that leaves empty.
fn mirror_dir(dir: &Path, dest: &Path, shipped: &[&str], removed: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            mirror_dir(&path, dest, shipped, removed);
            let _ = fs::remove_dir(&path);
            continue;
        }
        let Ok(rel) = path.strip_prefix(dest) else {
            continue;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if shipped.contains(&rel.as_str()) {
            continue;
        }
        let in_fonts = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|name| name.eq_ignore_ascii_case("fonts"))
            .unwrap_or(false);
        if in_fonts && is_user_font(&path) {
            continue;
        }
        if fs::remove_file(&path).is_ok() {
            removed.push(rel);
        }
    }
}

/// Make `dest` the same as the payload: delete files it does not ship, then
/// record the shipped list. Programs and update leftovers at the top of the
/// folder are kept, and so are extra `.ttf`/`.otf`/`.ttc` fonts in `fonts/`.
pub fn mirror(dest: &Path, record: &Path) -> Vec<String> {
    let shipped: Vec<&str> = PAYLOAD.iter().map(|(rel, _)| *rel).collect();
    let previous = fs::read_to_string(record).unwrap_or_default();
    let mut removed = Vec::new();

    // Every top-level folder the payload writes into is mirrored, so an old
    // artwork tree or a leftover file in fonts/ cannot survive.
    let mut roots: Vec<&str> = Vec::new();
    for rel in &shipped {
        if let Some((top, _)) = rel.split_once('/') {
            if !roots.contains(&top) {
                roots.push(top);
            }
        }
    }
    for top in roots {
        mirror_dir(&dest.join(top), dest, &shipped, &mut removed);
    }

    // At the top of the install folder: the payload's own files, the programs,
    // and nothing else.
    if let Ok(entries) = fs::read_dir(dest) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() || is_program_file(&path) {
                continue;
            }
            let Ok(rel) = path.strip_prefix(dest) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            if shipped.contains(&rel.as_str()) {
                continue;
            }
            if fs::remove_file(&path).is_ok() {
                removed.push(rel);
            }
        }
    }

    // Anything an older build recorded that sits outside those folders.
    for rel in previous.lines().map(str::trim).filter(|rel| !rel.is_empty()) {
        if shipped.contains(&rel) {
            continue;
        }
        // Plain relative paths only: a tampered record cannot reach outside.
        if rel.starts_with('/')
            || rel.contains(':')
            || rel
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
        {
            continue;
        }
        let path = dest.join(rel);
        if fs::remove_file(&path).is_ok() {
            if !removed.iter().any(|r| r == rel) {
                removed.push(rel.to_string());
            }
            // Drop folders this file was the last thing in, but never the install
            // folder itself.
            let mut parent = path.parent();
            while let Some(dir) = parent {
                if dir == dest || fs::remove_dir(dir).is_err() {
                    break;
                }
                parent = dir.parent();
            }
        }
    }
    let _ = write_record(record);
    removed
}

/// Restore every damaged payload file from the embedded copy. Returns how many
/// files were rewritten.
pub fn restore_damaged(dest: &Path) -> Result<usize, String> {
    let report = repair(dest);
    if let Some((rel, why)) = report.failed.first() {
        return Err(format!("cannot restore {rel}: {why}"));
    }
    Ok(report.restored.len())
}

/// Write only the payload files `dest` is missing, so a fresh install, an older
/// updater that replaced just the exe, or a release that added files to
/// `payload/` all end up with the full tree. Returns how many files were added.
pub fn write_missing(dest: &Path) -> usize {
    let mut written = 0;
    for (rel, bytes) in PAYLOAD {
        let path = dest.join(rel);
        if path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            if fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        if fs::write(&path, bytes).is_ok() {
            written += 1;
        }
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_the_payload_tree_into_an_empty_folder() {
        let dir = std::env::temp_dir().join(format!(
            "powerguard-payload-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        assert!(file_count() > 0, "the build embedded no payload files");
        write_all(&dir).expect("write the payload");
        for (rel, bytes) in PAYLOAD {
            let path = dir.join(rel);
            assert!(path.is_file(), "{} was not written", path.display());
            assert_eq!(fs::read(&path).unwrap(), *bytes);
        }
        let added = write_missing(&dir);
        assert_eq!(added, 0, "an already complete folder needs no repair");
        assert!(damaged(&dir).is_empty());

        // A truncated file and a deleted one both count as damage and come back.
        let (first, first_bytes) = PAYLOAD[0];
        fs::write(dir.join(first), &first_bytes[..4]).unwrap();
        let (second, _) = PAYLOAD[PAYLOAD.len() - 1];
        fs::remove_file(dir.join(second)).unwrap();
        let mut expected = vec![first.to_string()];
        if second != first {
            expected.push(second.to_string());
        }
        let found = damaged(&dir);
        assert_eq!(found, expected);
        assert_eq!(restore_damaged(&dir).unwrap(), expected.len());
        assert!(damaged(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    /// The extension-only install writes the browser files and nothing else.
    #[test]
    fn a_prefix_write_puts_only_that_folder_in_place() {
        let dir = std::env::temp_dir().join(format!(
            "powerguard-payload-prefix-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let written = write_prefix(&dir, "extension/").expect("write the extension");
        assert_eq!(written, prefix_count("extension/"));
        assert!(written > 0);
        assert!(dir.join("extension/manifest.json").is_file());
        assert!(!dir.join("fonts").exists(), "no app artwork is written");
        let _ = fs::remove_dir_all(&dir);
    }

    /// A file an earlier build installed but this build no longer ships is
    /// removed, while a file the user added by hand stays.
    #[test]
    fn mirror_removes_files_this_build_dropped() {
        let dir = std::env::temp_dir().join(format!(
            "powerguard-payload-mirror-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        write_all(&dir).unwrap();
        let record = dir.join("record.txt");
        fs::create_dir_all(dir.join("legacy")).unwrap();
        fs::write(dir.join("legacy/gone.txt"), "old").unwrap();
        fs::create_dir_all(dir.join("assets")).unwrap();
        fs::write(dir.join("assets/old-logo.png"), "old").unwrap();
        fs::create_dir_all(dir.join("fonts")).unwrap();
        fs::write(dir.join("fonts/Personal.ttf"), "mine").unwrap();
        fs::write(dir.join("fonts/README.txt"), "old").unwrap();
        fs::write(dir.join("info.txt"), "old").unwrap();
        fs::write(dir.join("uninstaller.exe"), "exe").unwrap();
        fs::write(&record, "legacy/gone.txt\n../outside.txt\n").unwrap();

        let removed = mirror(&dir, &record);
        for rel in [
            "legacy/gone.txt",
            "assets/old-logo.png",
            "fonts/README.txt",
            "info.txt",
        ] {
            assert!(
                removed.iter().any(|r| r == rel),
                "{rel} was not removed: {removed:?}"
            );
            assert!(!dir.join(rel).exists(), "{rel} is still there");
        }
        assert!(dir.join("fonts/Personal.ttf").is_file(), "a user font stays");
        assert!(dir.join("uninstaller.exe").is_file(), "the program stays");
        assert!(!dir.join("legacy").exists(), "the empty folder goes too");
        let text = fs::read_to_string(&record).unwrap();
        assert!(text.contains(PAYLOAD[0].0));
        assert!(!text.contains("gone.txt"));
        let _ = fs::remove_dir_all(&dir);
    }

    /// A full pass names every file it put back, and a file that cannot be
    /// written is reported without stopping the rest.
    #[test]
    fn reports_each_file_it_repairs_and_each_file_it_cannot() {
        let dir = std::env::temp_dir().join(format!(
            "powerguard-payload-repair-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // An empty folder: everything comes back and is named.
        let report = repair(&dir);
        assert_eq!(report.checked, PAYLOAD.len());
        assert_eq!(report.restored.len(), PAYLOAD.len());
        assert!(report.failed.is_empty());
        assert!(!report.clean());
        assert!(report.healthy(), "a repaired folder is healthy");
        assert!(repair(&dir).clean(), "a complete folder needs no repair");

        // A folder where a file belongs cannot be written; the others are
        // still checked, and the reason is kept for the window.
        let (first, _) = PAYLOAD[0];
        fs::remove_file(dir.join(first)).unwrap();
        fs::create_dir_all(dir.join(first)).unwrap();
        let report = repair(&dir);
        assert!(report.restored.is_empty());
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.failed[0].0, first);
        assert!(!report.failed[0].1.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn integrity_check_finds_changed_missing_and_extra_items() {
        let dir = std::env::temp_dir().join(format!(
            "powerguard-integrity-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("assets")).unwrap();
        fs::create_dir_all(dir.join("fonts")).unwrap();
        write_all(&dir).unwrap();
        assert!(
            integrity_check(&dir).clean(),
            "a freshly written folder is clean: {}",
            integrity_check(&dir).describe()
        );

        let (first, _) = PAYLOAD[0];
        fs::write(dir.join(first), b"changed").unwrap();
        let (second, _) = PAYLOAD[PAYLOAD.len() - 1];
        fs::remove_file(dir.join(second)).unwrap();
        fs::write(dir.join("assets/extra.bin"), b"x").unwrap();
        fs::create_dir_all(dir.join("unexpected")).unwrap();
        let check = integrity_check(&dir);
        assert!(check.changed.contains(&first.to_string()));
        assert!(check.missing.contains(&second.to_string()));
        assert!(check.extra.contains(&"assets/extra.bin".to_string()));
        assert!(check.extra_dirs.contains(&"unexpected".to_string()));
        assert!(!check.clean());
        let removed = remove_extra_tree(&dir);
        assert!(removed.iter().any(|r| r == "assets/extra.bin"));
        assert!(removed.iter().any(|r| r == "unexpected/"));
        assert!(!dir.join("unexpected").exists());
        assert!(!dir.join("assets/extra.bin").exists());
        let report = repair(&dir);
        assert!(report.failed.is_empty(), "repair failed: {:?}", report.failed);
        assert!(
            integrity_check(&dir).clean(),
            "repair cleans the folder: {}",
            integrity_check(&dir).describe()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
