//! One-time repair tool for a broken Titanium Guard install.
//!
//! It restores every installed exe from a release folder beside `repair.exe`
//! (or `--source <dir>`), or downloads missing files from the matching public
//! GitHub release when the folder has none. It also restores the embedded
//! payload files and points the Guard shortcuts at the repaired exe again.

#[path = "../brand.rs"]
mod brand;

#[path = "../github_public.rs"]
mod github_public;

#[path = "../payload.rs"]
mod payload;

#[path = "../shell.rs"]
mod shell;

#[path = "../setup_shared.rs"]
mod setup_shared;

use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use sha2::{Digest, Sha256};

struct TargetFile {
    dest: PathBuf,
    names: Vec<&'static str>,
    label: &'static str,
}

struct OnlineRelease {
    tag: String,
    assets: Vec<github_public::PublicAsset>,
    temp_dir: PathBuf,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h" || a == "/?") {
        print_help();
        return;
    }
    let no_wait = args.iter().any(|a| a == "--no-wait");
    let target = resolve_target(&args);
    let target = absolute_path(&target);
    if needs_elevation(&target) {
        match relaunch_elevated(&args, &target) {
            Ok(()) => return,
            Err(e) => {
                eprintln!("Could not ask for administrator rights: {e}");
                eprintln!("Right-click repair.exe and choose Run as administrator.");
                wait_for_enter(no_wait);
                std::process::exit(1);
            }
        }
    }
    let code = run_repair(&args, &target);
    wait_for_enter(no_wait);
    std::process::exit(code);
}

fn print_help() {
    println!("{} repair", brand::NAME);
    println!();
    println!("Restores the installed exes, payload files and Guard shortcuts.");
    println!();
    println!("Options:");
    println!("  --source <dir>   Use release files from this folder");
    println!("  --target <dir>   Repair this install folder");
    println!("  --no-wait        Close at the end without waiting for Enter");
    println!("  --help           Show this help");
    println!();
    println!("Without --source, repair.exe looks for release exes beside itself.");
    println!("If they are not there, it downloads them from the public release.");
    println!("Put [skip] in release notes to keep the updater from installing it.");
}

fn arg_value(args: &[String], flag: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            if let Some(value) = args.get(i + 1) {
                if !value.starts_with("--") {
                    return Some(value.clone());
                }
            }
        } else if let Some(rest) = args[i].strip_prefix(&format!("{flag}=")) {
            if !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
        i += 1;
    }
    None
}

fn directory_has_any_file(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
}

fn resolve_target(args: &[String]) -> PathBuf {
    if let Some(value) = arg_value(args, "--target") {
        return PathBuf::from(value);
    }
    let machine = brand::machine_install_dir();
    let user = brand::user_install_dir();
    if machine.is_dir() && (directory_has_any_file(&machine) || !user.is_dir()) {
        return machine;
    }
    if user.is_dir() {
        return user;
    }
    brand::install_dir()
}

fn absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|dir| dir.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

fn is_real_install(target: &Path) -> bool {
    brand::same_dir(target, &brand::machine_install_dir())
        || brand::same_dir(target, &brand::user_install_dir())
}

#[cfg(windows)]
fn is_elevated() -> bool {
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
fn is_elevated() -> bool {
    false
}

fn needs_elevation(target: &Path) -> bool {
    if is_elevated() {
        return false;
    }
    if brand::same_dir(target, &brand::machine_install_dir()) {
        return true;
    }
    let target_low = target.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
    let machine_low = brand::machine_install_dir()
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    target_low == machine_low
        || target_low.starts_with(&(machine_low.trim_end_matches('\\').to_string() + "\\"))
}

fn quote_arg(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\\\""))
}

#[cfg(windows)]
fn relaunch_elevated(args: &[String], target: &Path) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let exe = std::env::current_exe().map_err(|e| format!("cannot find repair.exe: {e}"))?;
    // Rebuild the arguments so relative paths still work in the new process.
    let mut pass: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--target" => {
                pass.push("--target".to_string());
                pass.push(target.to_string_lossy().to_string());
                i += 2;
            }
            "--source" => {
                if let Some(value) = args.get(i + 1) {
                    let source = absolute_path(Path::new(value));
                    pass.push("--source".to_string());
                    pass.push(source.to_string_lossy().to_string());
                }
                i += 2;
            }
            other => {
                if let Some(rest) = other.strip_prefix("--source=") {
                    let source = absolute_path(Path::new(rest));
                    pass.push(format!("--source={}", source.to_string_lossy()));
                } else if other.starts_with("--target=") {
                    pass.push(format!("--target={}", target.to_string_lossy()));
                } else {
                    pass.push(other.to_string());
                }
                i += 1;
            }
        }
    }
    let params = pass
        .iter()
        .map(|a| quote_arg(a))
        .collect::<Vec<_>>()
        .join(" ");
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = exe
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let params_wide: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params_wide.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err("the administrator prompt was cancelled or could not open".to_string())
    }
}

#[cfg(not(windows))]
fn relaunch_elevated(_args: &[String], _target: &Path) -> Result<(), String> {
    Err("elevation is only supported on Windows".to_string())
}

fn wait_for_enter(no_wait: bool) {
    if no_wait {
        return;
    }
    println!();
    println!("Press Enter to close...");
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
}

fn is_skipped_text(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    for marker in [
        "[skip]",
        "[skip update]",
        "[blocked]",
        "[do not install]",
        "skip: true",
        "skip: yes",
        "blocked: true",
        "blocked: yes",
        "do not install this update",
        "skip this update",
    ] {
        if lower.contains(marker) {
            return true;
        }
    }
    false
}

fn valid_exe(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() < 16 * 1024 {
        return false;
    }
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut mz = [0u8; 2];
    if file.read_exact(&mut mz).is_err() || &mz != b"MZ" {
        return false;
    }
    if file.seek(SeekFrom::Start(0x3c)).is_err() {
        return false;
    }
    let mut offset = [0u8; 4];
    if file.read_exact(&mut offset).is_err() {
        return false;
    }
    let pe_at = u32::from_le_bytes(offset) as u64;
    if pe_at < 0x40 || pe_at + 4 > meta.len() {
        return false;
    }
    if file.seek(SeekFrom::Start(pe_at)).is_err() {
        return false;
    }
    let mut sig = [0u8; 4];
    file.read_exact(&mut sig).is_ok() && &sig == b"PE\0\0"
}

fn find_local_exe(root: &Path, names: &[&str]) -> Option<PathBuf> {
    for name in names {
        let path = root.join(name);
        if valid_exe(&path) {
            return Some(path);
        }
    }
    None
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn download_file(url: &str, dest: &Path) -> Result<(), String> {
    let resp = ureq::get(url)
        .set("User-Agent", &format!("{}-repair", brand::NAME))
        .set("Accept", "application/octet-stream")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(c, _) => format!("GitHub returned HTTP {c}."),
            ureq::Error::Transport(t) => format!("Network error: {t}"),
        })?;
    let mut reader = resp.into_reader();
    let mut file = fs::File::create(dest)
        .map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("transfer interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
    }
    Ok(())
}

fn find_online_asset<'a>(
    assets: &'a [github_public::PublicAsset],
    names: &[&str],
) -> Option<&'a github_public::PublicAsset> {
    for want in names {
        if let Some(asset) = assets.iter().find(|a| {
            a.name.eq_ignore_ascii_case(want) || github_public::same_asset(&a.name, want)
        }) {
            return Some(asset);
        }
    }
    None
}

fn load_online_release(temp_dir: &Path) -> Result<OnlineRelease, String> {
    let ua = format!("{}-repair", brand::NAME);
    let feed = github_public::feed_releases(brand::REPO, &ua, None)?;
    let wanted = format!("v{}", env!("CARGO_PKG_VERSION"));
    let mut chosen: Option<String> = None;
    for entry in &feed {
        let beta = entry.prerelease || entry.tag.trim_start_matches(['v', 'V']).contains('-');
        if beta {
            continue;
        }
        if is_skipped_text(&entry.name) || is_skipped_text(&entry.body) {
            continue;
        }
        if entry.tag.eq_ignore_ascii_case(&wanted) {
            chosen = Some(entry.tag.clone());
            break;
        }
        if chosen.is_none() {
            chosen = Some(entry.tag.clone());
        }
    }
    let tag = chosen.ok_or_else(|| {
        "GitHub has no normal release without a skip marker for that repository.".to_string()
    })?;
    let release = github_public::release_for_tag(brand::REPO, &tag, &ua, None)?;
    if is_skipped_text(&release.name) || is_skipped_text(&release.body) {
        return Err(format!("Release {tag} is marked skip."));
    }
    Ok(OnlineRelease {
        tag,
        assets: release.assets,
        temp_dir: temp_dir.to_path_buf(),
    })
}

fn build_target_list(target: &Path, local_root: Option<&Path>) -> Vec<TargetFile> {
    let mut files = Vec::new();
    let mut push = |dest: PathBuf, names: Vec<&'static str>, label: &'static str| {
        files.push(TargetFile { dest, names, label });
    };
    push(
        target.join(brand::EXE),
        vec![
            brand::APP_NAME_EXE,
            brand::EXE,
            "powerguard.exe",
            "PowerGuard.exe",
        ],
        "Titanium Guard",
    );
    push(
        target.join(brand::MANAGER_EXE),
        vec!["Titanium.exe", "titanium.exe"],
        "Titanium Manager",
    );
    push(
        target.join("updater.exe"),
        vec!["updater.exe"],
        "Updater",
    );
    push(
        target.join("rollback.exe"),
        vec!["rollback.exe"],
        "Rollback",
    );
    push(
        target.join("uninstaller.exe"),
        vec![
            "uninstaller.exe",
            brand::UNINSTALLER_NAME,
            "installer.exe",
            brand::INSTALLER_NAME,
        ],
        "Uninstaller",
    );
    let suite: [(&str, &str, &[&str], &str); 5] = [
        (
            brand::NOTES_DIR,
            brand::NOTES_EXE,
            &["TitaniumNotes.exe", "Titanium Notes.exe", "titaniumnotes.exe"],
            "Titanium Notes",
        ),
        (
            brand::CALCULATOR_DIR,
            brand::CALCULATOR_EXE,
            &[
                "TitaniumCalculator.exe",
                "Titanium Calculator.exe",
                "titaniumcalculator.exe",
            ],
            "Titanium Calculator",
        ),
        (
            brand::PLAYER_DIR,
            brand::PLAYER_EXE,
            &["TitaniumPlayer.exe", "Titanium Player.exe", "titaniumplayer.exe"],
            "Titanium Player",
        ),
        (
            brand::PHOTOS_DIR,
            brand::PHOTOS_EXE,
            &["TitaniumPhotos.exe", "Titanium Photos.exe", "titaniumphotos.exe"],
            "Titanium Photos",
        ),
        (
            brand::PACK_DIR,
            brand::PACK_EXE,
            &["TitaniumPack.exe", "Titanium Pack.exe", "titaniumpack.exe"],
            "Titanium Pack",
        ),
    ];
    for (dir, exe, names, label) in suite {
        let folder = target.join(dir);
        let dest = folder.join(exe);
        let local_has = local_root
            .map(|root| find_local_exe(root, names).is_some())
            .unwrap_or(false);
        if folder.exists() || dest.exists() || local_has {
            push(dest, names.to_vec(), label);
        }
    }
    files
}

fn copy_replace(src: &Path, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    if let Ok(meta) = fs::metadata(dest) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            let _ = fs::set_permissions(dest, perms);
        }
    }
    let mut last = String::new();
    for attempt in 0..20 {
        match fs::copy(src, dest) {
            Ok(_) => return Ok(()),
            Err(e) => {
                last = e.to_string();
                if attempt == 4 {
                    let _ = fs::remove_file(dest);
                }
                thread::sleep(Duration::from_millis(250));
            }
        }
    }
    Err(last)
}

#[cfg(windows)]
fn stop_running_apps() {
    use std::os::windows::process::CommandExt;
    let names = [
        brand::EXE,
        brand::MANAGER_EXE,
        brand::NOTES_EXE,
        brand::CALCULATOR_EXE,
        brand::PLAYER_EXE,
        brand::PHOTOS_EXE,
        brand::PACK_EXE,
        "updater.exe",
        "rollback.exe",
        "uninstaller.exe",
    ];
    for name in names {
        let _ = Command::new("taskkill.exe")
            .args(["/IM", name, "/F"])
            .creation_flags(0x0800_0000)
            .output();
    }
    thread::sleep(Duration::from_millis(400));
}

#[cfg(not(windows))]
fn stop_running_apps() {}

fn log_line(real: bool, text: &str) {
    println!("{text}");
    if !real {
        return;
    }
    let path = brand::data_root().join("logs").join("repair.log");
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{text}");
    }
}

fn run_repair(args: &[String], target: &Path) -> i32 {
    let real = is_real_install(target);
    println!("{} repair", brand::NAME);
    println!("Install folder: {}", target.display());
    if let Err(e) = fs::create_dir_all(target) {
        eprintln!("Cannot create {}: {e}", target.display());
        return 1;
    }

    if is_elevated() && brand::same_dir(target, &brand::machine_install_dir()) {
        log_line(real, "Fixing install folder permissions...");
        setup_shared::lock_down_folder(target);
    }
    let explicit_source = arg_value(args, "--source").map(PathBuf::from);
    let source = match explicit_source {
        Some(dir) => absolute_path(&dir),
        None => brand::exe_dir(),
    };
    if !source.is_dir() {
        eprintln!("Source folder not found: {}", source.display());
        return 1;
    }
    // Never use the broken install folder itself as the source of exes.
    let local_root = if brand::same_dir(&source, target) {
        None
    } else {
        Some(source.as_path())
    };
    let local_has_guard = local_root
        .and_then(|root| find_local_exe(root, &[brand::APP_NAME_EXE, brand::EXE]))
        .is_some();
    if local_has_guard {
        log_line(
            real,
            &format!("Using release files from {}", source.display()),
        );
    } else {
        log_line(real, "No usable release files beside repair.exe; will use GitHub.");
    }
    let local_root = if local_has_guard { local_root } else { None };

    let files = build_target_list(target, local_root);
    let mut local_sources: Vec<Option<PathBuf>> = files
        .iter()
        .map(|file| local_root.and_then(|root| find_local_exe(root, &file.names)))
        .collect();
    let need_online = local_sources.iter().any(|src| src.is_none());
    let temp_dir = std::env::temp_dir().join(format!("titanium-repair-{}", std::process::id()));
    let online = if need_online {
        match load_online_release(&temp_dir) {
            Ok(release) => {
                log_line(real, &format!("Using GitHub release {}", release.tag));
                Some(release)
            }
            Err(e) => {
                if local_sources.iter().all(|src| src.is_none()) {
                    eprintln!("Could not get release files from GitHub: {e}");
                    eprintln!("Put the release exes beside repair.exe or pass --source <dir>.");
                    let _ = fs::remove_dir_all(&temp_dir);
                    return 1;
                }
                log_line(
                    real,
                    &format!("GitHub release unavailable ({e}); using local files only."),
                );
                None
            }
        }
    } else {
        None
    };

    if real {
        log_line(real, "Closing running Titanium apps...");
        stop_running_apps();
    }
    let mut failures: Vec<String> = Vec::new();
    let mut copied = 0usize;
    for (index, file) in files.iter().enumerate() {
        let label = file.label;
        let src = if let Some(path) = local_sources[index].take() {
            Some(path)
        } else if let Some(online) = online.as_ref() {
            let Some(asset) = find_online_asset(&online.assets, &file.names) else {
                failures.push(format!("{label}: not in release {}", online.tag));
                continue;
            };
            if let Err(e) = fs::create_dir_all(&online.temp_dir) {
                failures.push(format!("{label}: cannot create temp folder: {e}"));
                continue;
            }
            let temp_file = online.temp_dir.join(
                asset
                    .name
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
                    .collect::<String>(),
            );
            let _ = fs::remove_file(&temp_file);
            if let Err(e) = download_file(&asset.url, &temp_file) {
                failures.push(format!("{label}: download failed: {e}"));
                continue;
            }
            if let Some(expected) = asset.digest.as_deref().filter(|d| !d.trim().is_empty()) {
                let expected = expected.trim().trim_start_matches("sha256:").to_ascii_lowercase();
                match sha256_file(&temp_file) {
                    Ok(got) if got.eq_ignore_ascii_case(&expected) => {}
                    Ok(_) => {
                        let _ = fs::remove_file(&temp_file);
                        failures.push(format!("{label}: SHA-256 check failed"));
                        continue;
                    }
                    Err(e) => {
                        failures.push(format!("{label}: {e}"));
                        continue;
                    }
                }
            }
            if !valid_exe(&temp_file) {
                let _ = fs::remove_file(&temp_file);
                failures.push(format!("{label}: downloaded file is not a valid program"));
                continue;
            }
            Some(temp_file)
        } else {
            None
        };
        let Some(src) = src else {
            failures.push(format!("{label}: no source file available"));
            continue;
        };
        match copy_replace(&src, &file.dest) {
            Ok(()) => {
                copied += 1;
                log_line(real, &format!("Restored {label} -> {}", file.dest.display()));
            }
            Err(e) => failures.push(format!("{label}: could not copy: {e}")),
        }
    }

    // Restore embedded payload files (artwork, fonts and other shipped files).
    let report = payload::repair(target);
    for rel in &report.restored {
        log_line(real, &format!("Restored payload {rel}"));
    }
    for (rel, why) in &report.failed {
        failures.push(format!("payload {rel}: {why}"));
    }
    for folder in ["assets", "fonts"] {
        let path = target.join(folder);
        if let Err(e) = fs::create_dir_all(&path) {
            failures.push(format!("{}: {e}", path.display()));
        }
    }
    if real {
        let _ = payload::write_record(&brand::data_dir().join(payload::RECORD_NAME));
    }

    if real {
        let target_exe = target.join(brand::EXE);
        let repaired_shortcuts = shell::repoint_shortcuts(&target_exe);
        for lnk in repaired_shortcuts {
            log_line(real, &format!("Fixed shortcut {}", lnk.display()));
        }
        let start_lnk = if brand::same_dir(target, &brand::machine_install_dir()) {
            shell::start_menu_shortcut()
        } else {
            shell::user_start_menu_shortcut().unwrap_or_else(shell::start_menu_shortcut)
        };
        if !start_lnk.is_file() {
            match shell::create_shortcut(&start_lnk, &target_exe) {
                Ok(()) => log_line(real, &format!("Created shortcut {}", start_lnk.display())),
                Err(e) => failures.push(format!("Start menu shortcut: {e}")),
            }
        }
        if let Some(desktop) = shell::desktop_shortcut() {
            if !desktop.is_file() {
                match shell::create_shortcut(&desktop, &target_exe) {
                    Ok(()) => log_line(real, &format!("Created shortcut {}", desktop.display())),
                    Err(e) => failures.push(format!("Desktop shortcut: {e}")),
                }
            }
        }
    }
    let _ = fs::remove_dir_all(&temp_dir);

    println!();
    println!(
        "Restored {copied} program file{} and {} payload file{}.",
        if copied == 1 { "" } else { "s" },
        report.restored.len(),
        if report.restored.len() == 1 { "" } else { "s" }
    );
    if failures.is_empty() {
        println!("Repair finished. You can start {} again.", brand::NAME);
        if real {
            log_line(real, "Repair finished with no failures.");
        }
        0
    } else {
        println!("Repair finished with {} problem{}:", failures.len(), if failures.len() == 1 { "" } else { "s" });
        for failure in &failures {
            println!("  - {failure}");
        }
        if real {
            log_line(real, &format!("Repair finished with {} problems.", failures.len()));
        }
        1
    }
}
