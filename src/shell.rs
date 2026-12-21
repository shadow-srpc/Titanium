//! Windows shell helpers shared by the app, the installer and the uninstaller:
//! shortcuts, and asking Explorer to reload its icon cache.

// Shared by all three binaries, so some helpers are unused in each target.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::brand;

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let out = Command::new(program)
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn ignore(program: &str, args: &[&str]) {
    let _ = run(program, args);
}

fn machine_programs_dir() -> PathBuf {
    let base = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join(r"Microsoft\Windows\Start Menu\Programs")
}

fn user_programs_dir() -> PathBuf {
    brand::roaming().join(r"Microsoft\Windows\Start Menu\Programs")
}

/// Shortcut names the suite owns. Older builds put these directly under the
/// Programs folder; new builds put them in the Titanium Apps folder.
fn suite_shortcut_names() -> [&'static str; 7] {
    [
        brand::NAME,
        "Titanium",
        brand::NOTES_DIR,
        brand::CALCULATOR_DIR,
        brand::PLAYER_DIR,
        brand::PHOTOS_DIR,
        brand::PACK_DIR,
    ]
}

/// Where the Start menu shortcut for the current brand lives.
pub fn start_menu_shortcut() -> PathBuf {
    machine_programs_dir()
        .join(brand::SUITE)
        .join(format!("{}.lnk", brand::NAME))
}

pub fn user_start_menu_shortcut() -> Option<PathBuf> {
    Some(
        user_programs_dir()
            .join(brand::SUITE)
            .join(format!("{}.lnk", brand::NAME)),
    )
}

/// Start menu shortcuts from older builds, stored directly under Programs.
pub fn legacy_start_menu_shortcuts() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for programs in [machine_programs_dir(), user_programs_dir()] {
        for name in suite_shortcut_names() {
            paths.push(programs.join(format!("{name}.lnk")));
        }
    }
    paths
}

/// Remove the Titanium Apps Start menu folders when they hold no shortcuts.
pub fn remove_empty_start_menu_folders() {
    for programs in [machine_programs_dir(), user_programs_dir()] {
        let _ = fs::remove_dir(programs.join(brand::SUITE));
    }
}

/// Remove old shortcuts that sit directly under Programs after a new shortcut
/// in the Titanium Apps folder is created.
fn cleanup_legacy_start_menu_shortcuts(lnk: &Path) {
    let Some(parent) = lnk.parent() else {
        return;
    };
    if parent.file_name().and_then(|name| name.to_str()) != Some(brand::SUITE) {
        return;
    }
    let Some(programs) = parent.parent() else {
        return;
    };
    for name in suite_shortcut_names() {
        let old = programs.join(format!("{name}.lnk"));
        if old != lnk && old.is_file() {
            let _ = fs::remove_file(old);
        }
    }
}

pub fn desktop_shortcut() -> Option<PathBuf> {
    dirs::desktop_dir().map(|d| d.join(format!("{}.lnk", brand::NAME)))
}

/// Every shortcut path this brand may have left on the machine.
pub fn shortcut_paths() -> Vec<PathBuf> {
    let mut paths = vec![start_menu_shortcut()];
    if let Some(p) = user_start_menu_shortcut() {
        paths.push(p);
    }
    if let Some(p) = desktop_shortcut() {
        paths.push(p);
    }
    paths
}

/// Ask Explorer to drop its cached icons, so a replaced exe and its shortcuts
/// show the new artwork instead of the old one.
pub fn refresh_icons() {
    ignore("ie4uinit.exe", &["-show"]);
}

fn ps_quote(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

/// Create or update a Windows shell shortcut pointing at `target`.
pub fn create_shortcut(lnk: &Path, target: &Path) -> Result<(), String> {
    if let Some(parent) = lnk.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let working = target.parent().unwrap_or_else(|| Path::new(r"C:\"));
    let script = format!(
        "$ErrorActionPreference='Stop';\
         $w=New-Object -ComObject WScript.Shell;\
         $s=$w.CreateShortcut('{}');\
         $s.TargetPath='{}';\
         $s.WorkingDirectory='{}';\
         $s.IconLocation='{},0';\
         $s.Description='{} battery monitor and alarms';\
         $s.Save();",
        ps_quote(lnk),
        ps_quote(target),
        ps_quote(working),
        ps_quote(target),
        brand::NAME
    );
    let result = run(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ],
    )
    .map(|_| ());
    if result.is_ok() {
        cleanup_legacy_start_menu_shortcuts(lnk);
    }
    result
}

/// Point any shortcut this brand already has at `target`. Used after an update
/// that renamed the exe, so the desktop and Start menu entries keep working.
/// Returns the shortcuts that were rewritten.
pub fn repoint_shortcuts(target: &Path) -> Vec<PathBuf> {
    let mut done = Vec::new();
    for lnk in shortcut_paths() {
        if lnk.is_file() && create_shortcut(&lnk, target).is_ok() {
            done.push(lnk);
        }
    }
    if !done.is_empty() {
        refresh_icons();
    }
    done
}
