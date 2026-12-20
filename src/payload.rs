//! The code-side `payload/` folder, mirrored into the install folder.
//!
//! `build.rs` embeds every file under `payload/` (artwork, fonts and anything
//! else added there) into the program, so the installer can recreate the same
//! folder tree in `C:\Program Files\<name>` without a hard-coded list of files.

// Shared by all three binaries, so some helpers are unused in each target.
#![allow(dead_code)]

use std::fs;
use std::path::Path;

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
}
