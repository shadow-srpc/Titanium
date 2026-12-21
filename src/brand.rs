//! Branding and every path that depends on it.
//!
//! All values come from `brand.toml` through `build.rs`, so one file plus a
//! rebuild renames the app everywhere: install folder, exe, shortcuts, the
//! Settings > Apps entry, the tamper-protection task, the single-instance lock,
//! the taskbar identity, log folders and the updater.

// Shared by the app, the installer and the uninstaller; each binary uses only
// part of it, so the rest is expected to be unused per target.
#![allow(dead_code)]

use std::path::PathBuf;

/// Shown in windows, shortcuts, notifications and Settings > Apps.
pub const NAME: &str = env!("PG_BRAND_NAME");
/// Installed file name, e.g. `powerguard.exe`.
pub const EXE: &str = env!("PG_BRAND_EXE");
/// Name the setup program ships under, e.g. `PowerGuard Installer.exe`.
pub const INSTALLER_NAME: &str = concat!(env!("PG_BRAND_NAME"), " Installer.exe");
/// Name the downloadable uninstaller, e.g. `PowerGuard Uninstaller.exe`. The
/// installed helper is always `uninstaller.exe`.
pub const UNINSTALLER_NAME: &str = concat!(env!("PG_BRAND_NAME"), " Uninstaller.exe");
/// Name the downloadable app, e.g. `TitaniumGuard.exe`.
pub const APP_NAME_EXE: &str = env!("PG_BRAND_EXE");
/// The shared suite folder under Program Files and %APPDATA%.
pub const SUITE: &str = "Titanium Apps";
/// The app manager installed beside Guard and in the suite root.
pub const MANAGER_EXE: &str = "Titanium.exe";
/// Each suite app's folder inside the suite and its installed exe name.
pub const NOTES_DIR: &str = "Titanium Notes";
pub const NOTES_EXE: &str = "TitaniumNotes.exe";
pub const CALCULATOR_DIR: &str = "Titanium Calculator";
pub const CALCULATOR_EXE: &str = "TitaniumCalculator.exe";
pub const PLAYER_DIR: &str = "Titanium Player";
pub const PLAYER_EXE: &str = "TitaniumPlayer.exe";
pub const PACK_DIR: &str = "Titanium Pack";
pub const PACK_EXE: &str = "TitaniumPack.exe";
pub const PHOTOS_DIR: &str = "Titanium Photos";
pub const PHOTOS_EXE: &str = "TitaniumPhotos.exe";
/// The name Guard used before the Titanium rename.
pub const LEGACY_NAME: &str = "PowerGuard";
pub const LEGACY_EXE: &str = "powerguard.exe";
/// Company shown in Settings > Apps.
pub const PUBLISHER: &str = env!("PG_BRAND_PUBLISHER");
/// Taskbar identity, e.g. `PowerGuard.BatteryMonitor`.
pub const APP_ID: &str = env!("PG_BRAND_APP_ID");
/// GitHub repository updates come from, as owner/repo.
pub const REPO: &str = env!("PG_BRAND_REPO");
/// Windows logon task used by tamper protection.
pub const TASK: &str = env!("PG_BRAND_TASK");
/// Boot task that starts the restricted system manager for the pre-sign-in option.
pub fn system_task_name() -> String {
    format!("{} System", NAME)
}

/// Local named pipe that the user app uses to ask the SYSTEM manager for a
/// fixed set of privileged actions.
pub fn system_manager_pipe() -> String {
    format!(r"\\.\pipe\{}-manager", slug())
}

/// The restricted UPDATE request to that pipe.
pub const MANAGER_UPDATE_REQUEST: &str = "UPDATE";
/// The safe connectivity check. It changes nothing.
pub const MANAGER_PING_REQUEST: &str = "PING";
/// The expected reply to PING.
pub const MANAGER_PONG: &str = "PONG";
/// Registry key under `...\CurrentVersion\Uninstall\`.
pub const KEY: &str = env!("PG_BRAND_KEY");
/// Earlier brand names whose settings should be carried over (comma separated).
const PREVIOUS: &str = env!("PG_BRAND_PREVIOUS");
/// Base64 X25519 public key that encrypts report and suggestion details.
pub const REPORT_KEY: &str = env!("PG_BRAND_REPORT_KEY");
/// Base64 Ed25519 public key that `update.json` signatures must match. Empty
/// means the build trusts the release repository alone.
pub const SIGNING_KEY: &str = env!("PG_BRAND_SIGNING_KEY");
/// Base64 X25519 private key that sealed `execute_command.txt` files are sealed
/// to. Empty means this build also accepts a plain command file.
pub const COMMAND_BOX_PRIVATE: &str = env!("PG_COMMAND_BOX_PRIVATE");
/// Base64 Ed25519 public key that a sealed command file must be signed with.
pub const COMMAND_SIGN_PUBLIC: &str = env!("PG_COMMAND_SIGN_PUBLIC");

/// A lower-case, file-name-safe form of the brand, for log and export names.
pub fn slug() -> String {
    NAME.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

/// `%APPDATA%`, the per-user roaming folder.
pub fn roaming() -> PathBuf {
    std::env::var_os("APPDATA")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `C:\Program Files\Titanium Apps` (this is a 64-bit build): the shared
/// install folder that every account on the PC uses. Guard and the manager
/// live at the root; each other app lives in its own named folder.
pub fn machine_install_dir() -> PathBuf {
    let base = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    base.join(SUITE)
}

/// `%LOCALAPPDATA%\Programs\<name>`: a per-user install that needs no
/// administrator rights.
pub fn user_install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(|| roaming().join("Local"));
    base.join("Programs").join(SUITE)
}

/// Old PowerGuard folders, kept only so a 0.42.0 install can move itself into
/// the Titanium Apps layout without losing settings.
pub fn legacy_machine_install_dir() -> PathBuf {
    let base = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    base.join(LEGACY_NAME)
}

pub fn legacy_user_install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(|| roaming().join("Local"));
    base.join("Programs").join(LEGACY_NAME)
}

pub fn legacy_data_root() -> PathBuf {
    roaming().join(LEGACY_NAME)
}

/// Install folder for one suite app. Guard is at the root of the suite.
pub fn app_install_dir(app: &str) -> PathBuf {
    install_dir().join(app)
}

/// Data folder for one suite app under `%APPDATA%\Titanium Apps\<app>`.
/// Guard's own data stays at the root of `%APPDATA%\Titanium Apps`.
pub fn app_data_dir(app: &str) -> PathBuf {
    data_root().join(app)
}

pub fn manager_exe() -> PathBuf {
    install_dir().join(MANAGER_EXE)
}

pub fn notes_exe() -> PathBuf {
    install_dir().join(NOTES_DIR).join(NOTES_EXE)
}

/// The install folder for the chosen scope: machine-wide for all users, or
/// per-user for this Windows account only.
pub fn install_dir_for(all_users: bool) -> PathBuf {
    if all_users {
        machine_install_dir()
    } else {
        user_install_dir()
    }
}

/// The install folder this copy belongs to. The running exe's own folder wins,
/// so an app started from the per-user folder (even when it later runs as
/// administrator) still resolves the per-user files. Otherwise an existing
/// install is used, and with none yet the account rights pick the default.
pub fn install_dir() -> PathBuf {
    let machine = machine_install_dir();
    let user = user_install_dir();
    let here = exe_dir();
    if same_dir(&here, &machine) {
        return machine;
    }
    if same_dir(&here, &user) {
        return user;
    }
    let machine_here = machine.join(EXE).is_file()
        || machine.join("uninstaller.exe").is_file()
        || machine.join(MANAGER_EXE).is_file();
    let user_here = user.join(EXE).is_file()
        || user.join("uninstaller.exe").is_file()
        || user.join(MANAGER_EXE).is_file();
    if machine_here {
        return machine;
    }
    if user_here {
        return user;
    }
    if elevated() {
        machine
    } else {
        user
    }
}

/// True when this process runs with administrator rights.
#[cfg(windows)]
fn elevated() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = std::mem::zeroed();
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
fn elevated() -> bool {
    false
}

pub fn installed_exe() -> PathBuf {
    install_dir().join(EXE)
}

/// True when two folders name the same place, ignoring case and a trailing
/// separator: Windows paths are case-insensitive, so `C:\Program Files\X` and
/// `c:\program files\x\` are the same folder.
pub fn same_dir(a: &std::path::Path, b: &std::path::Path) -> bool {
    fn key(path: &std::path::Path) -> String {
        let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        resolved
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    }
    !a.as_os_str().is_empty() && !b.as_os_str().is_empty() && key(a) == key(b)
}

/// True when the running copy lives in the install folder, where updates,
/// shortcuts and the uninstaller expect it to be.
pub fn in_install_dir() -> bool {
    same_dir(&exe_dir(), &install_dir())
}

/// The folder holding everything this suite owns: `%APPDATA%\Titanium Apps`.
/// Guard's data, settings and logs sit at the root; each other app gets its
/// own named folder inside it.
pub fn data_root() -> PathBuf {
    roaming().join(SUITE)
}

/// Settings, history and events live together in `data`.
pub fn data_dir() -> PathBuf {
    data_root().join("data")
}

/// Shared machine-wide data, such as the system task marker and log.
pub fn machine_data_root() -> PathBuf {
    let base = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join(SUITE)
}

/// Folder name for a version's data backup: 0.40.0 becomes 0-40-0.
pub fn version_folder(version: &str) -> String {
    let raw = version
        .trim()
        .strip_prefix('v')
        .or_else(|| version.trim().strip_prefix('V'))
        .unwrap_or_else(|| version.trim());
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let clean = out.trim_matches('-').to_string();
    if clean.is_empty() {
        "unknown".to_string()
    } else {
        clean
    }
}

/// Every version's saved data lives in `%APPDATA%\\<name>\\backups`.
pub fn backups_dir() -> PathBuf {
    data_root().join("backups")
}

/// The data backup folder for one version, e.g. `backups\\0-40-0`.
pub fn data_backup_dir(version: &str) -> PathBuf {
    backups_dir().join(version_folder(version))
}

/// Marker written only after a data backup finishes. A half-copied backup has
/// no marker, so a rollback never loads incomplete data.
pub fn data_backup_ready(version: &str) -> PathBuf {
    backups_dir().join(format!("{}.ready", version_folder(version)))
}

/// Logs and the update staging folder sit beside `data`, not inside it.
pub fn logs_dir() -> PathBuf {
    data_root().join("logs")
}

/// `%APPDATA%` folders used by earlier brand names, so a rebrand keeps the
/// user's alarms and history.
pub fn previous_roots() -> Vec<PathBuf> {
    PREVIOUS
        .split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case(NAME))
        .map(|n| roaming().join(n))
        .collect()
}

/// The folder the running exe lives in.
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_default()
}

/// A sub-folder beside the exe (`assets`, `fonts`), when it exists.
pub fn beside_exe(name: &str) -> Option<PathBuf> {
    let dir = exe_dir().join(name);
    dir.is_dir().then_some(dir)
}

/// A file beside the exe, when it exists: the installed copy is editable by an
/// update, and the embedded copy is the fallback.
pub fn beside_exe_file(dir: &str, file: &str) -> Option<PathBuf> {
    beside_exe(dir).map(|d| d.join(file)).filter(|p| p.is_file())
}

/// A file from `assets/` beside the exe, looking in its sub-folders too, since
/// the payload keeps them in `assets/Logos`, `assets/Animations` and so on.
pub fn asset_beside_exe(file: &str) -> Option<PathBuf> {
    fn walk(dir: &std::path::Path, file: &str, depth: u32) -> Option<PathBuf> {
        if depth > 4 {
            return None;
        }
        let entries = std::fs::read_dir(dir).ok()?;
        let mut dirs = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path
                .file_name()
                .map(|n| n.eq_ignore_ascii_case(file))
                .unwrap_or(false)
            {
                return Some(path);
            }
        }
        dirs.sort();
        dirs.into_iter().find_map(|d| walk(&d, file, depth + 1))
    }
    walk(&beside_exe("assets")?, file, 0)
}
