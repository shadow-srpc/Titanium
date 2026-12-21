//! PowerGuard's own updater. PowerGuard writes the update script and starts
//! this program, through the Windows prompt when the install folder needs
//! administrator rights, so the swap never fails for lack of them. PowerGuard
//! that already runs as administrator starts it with the same rights, so that
//! update needs no prompt.
//!
//! It runs the script and writes every step to `logs\update.log`. The script
//! waits for PowerGuard to close, replaces the files and starts the new build.
//!
//! While it runs, it shows one small window: what the update is doing and how
//! far it has got. The script writes that line and a percentage to
//! `update\progress.txt`, so the window shows the real state of the work and
//! not a guess. A manual install shows the window. An automatic install passes
//! `--quiet` and gets no window at all.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

#[path = "../github_public.rs"]
mod github_public;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

/// The update log, shared with the app and the update script.
fn log_path() -> PathBuf {
    brand::data_root().join("logs").join("update.log")
}

/// Make sure the log file exists before a viewer opens it.
fn ensure_log_file() -> PathBuf {
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if !path.is_file() {
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path);
    }
    path
}

#[cfg(windows)]
fn open_log() {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let path = ensure_log_file();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
fn open_log() {
    let _ = ensure_log_file();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // tester-updater.exe is a copy of this program. A double-click shows the
    // window with a fake run, so the look can be checked without an update.
    if args.iter().any(|a| a == "--demo") || is_test_updater() {
        demo();
        return;
    }
    let quiet = args.iter().any(|a| a == "--quiet");
    if let Some(job) = value(&args, "--job").map(PathBuf::from) {
        if !allowed_privileged_path(&job) {
            log("updater: refused a job outside the protected manager folder");
            return;
        }
        run_chain_job(&job, quiet);
        return;
    }
    let Some(script) = value(&args, "--script").map(PathBuf::from) else {
        manual(args.iter().any(|a| a == "--local"));
        return;
    };
    if !allowed_privileged_path(&script) {
        log("updater: refused a script outside the protected manager folder");
        return;
    }
    if !script.is_file() {
        log(&format!(
            "updater: {} is missing, so the update did not start",
            script.display()
        ));
        return;
    }
    let admin = is_admin();
    log(&format!(
        "updater: running {} (administrator: {}, quiet: {})",
        script.display(),
        admin,
        quiet
    ));
    // PowerGuard that runs as administrator starts this program with the same
    // rights, so the swap needs no Windows prompt. Say which case this is, so
    // the log shows why the update did or did not ask for anything.
    if admin {
        log("updater: this program runs as administrator, so Windows asked nothing");
    } else {
        log("updater: this program has no administrator rights, so the swap can fail if the install folder needs them");
    }
    let progress = progress_file(&script);
    // An old line from an earlier update must not show up as this one's state.
    let _ = std::fs::remove_file(&progress);
    let child = match start_script(&script) {
        Some(child) => child,
        None => {
            log("updater: could not run the script");
            let _ = std::fs::remove_file(&script);
            return;
        }
    };
    #[cfg(windows)]
    {
        if ui_ready() && !quiet {
            window::run(child, &progress);
            let _ = std::fs::remove_file(&script);
            install_uninstaller_from_release();
            install_rollback_from_release();
            return;
        }
    }
    wait_hidden(child);
    install_uninstaller_from_release();
    install_rollback_from_release();
    // The script keeps its exit code until after it ends, then the helper
    // removes it. A batch file cannot reliably delete itself and report a code.
    let _ = std::fs::remove_file(&script);
}

/// One release in a chained update job.
#[derive(Clone)]
struct ChainStep {
    tag: String,
    version: String,
    script: PathBuf,
    exe_url: String,
    dest: PathBuf,
    sha256: Option<String>,
}

/// Run every release in one updater run. Each release is downloaded and its
/// script applied in order; intermediate versions are not started and the
/// final script opens the app once.
fn run_chain_job(job_path: &Path, quiet: bool) {
    let text = match std::fs::read_to_string(job_path) {
        Ok(text) => text,
        Err(e) => {
            log(&format!("updater: could not read {}: {e}", job_path.display()));
            return;
        }
    };
    let value: serde_json::Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(e) => {
            log(&format!("updater: could not read the chain job: {e}"));
            let _ = std::fs::remove_file(job_path);
            return;
        }
    };
    let mut steps: Vec<ChainStep> = Vec::new();
    if let Some(list) = value.get("steps").and_then(|v| v.as_array()) {
        for item in list {
            let tag = item.get("tag").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let version = item
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let script = item.get("script").and_then(|v| v.as_str()).unwrap_or("");
            let exe_url = item.get("exe_url").and_then(|v| v.as_str()).unwrap_or("");
            let dest = item.get("dest").and_then(|v| v.as_str()).unwrap_or("");
            let sha256 = item
                .get("sha256")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string);
            if script.is_empty() || exe_url.is_empty() || dest.is_empty() {
                continue;
            }
            steps.push(ChainStep {
                tag,
                version,
                script: PathBuf::from(script),
                exe_url: exe_url.to_string(),
                dest: PathBuf::from(dest),
                sha256,
            });
        }
    }
    if steps.is_empty() {
        log("updater: the chain job has no steps");
        let _ = std::fs::remove_file(job_path);
        return;
    }
    let staging = brand::data_root().join("update");
    let progress = value
        .get("progress")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| staging.join("chain-progress.txt"));
    let script_progress = value
        .get("script_progress")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| staging.join("progress.txt"));
    let current_exe = value
        .get("current_exe")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let scripts: Vec<PathBuf> = value
        .get("scripts")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_str())
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_else(|| steps.iter().map(|s| s.script.clone()).collect());
    let _ = std::fs::remove_file(&progress);
    log(&format!(
        "updater: running a chain of {} releases",
        steps.len()
    ));
    let worker_steps = steps.clone();
    let worker_progress = progress.clone();
    let worker_script_progress = script_progress.clone();
    let worker_current = current_exe.clone();
    let worker = std::thread::spawn(move || {
        run_chain_steps(
            &worker_steps,
            &worker_progress,
            &worker_script_progress,
            worker_current.as_deref(),
        )
    });
    let success = {
        #[cfg(windows)]
        {
            if ui_ready() && !quiet {
                window::run_worker(worker, &progress)
            } else {
                wait_worker(worker)
            }
        }
        #[cfg(not(windows))]
        {
            wait_worker(worker)
        }
    };
    for script in scripts {
        let _ = std::fs::remove_file(script);
    }
    let _ = std::fs::remove_file(job_path);
    let _ = std::fs::remove_file(&progress);
    let _ = std::fs::remove_file(&script_progress);
    let _ = std::fs::remove_dir_all(staging.join("chain"));
    if success {
        log("updater: the chain finished");
    } else {
        log("updater: the chain ended without finishing");
    }
    install_uninstaller_from_release();
    install_rollback_from_release();
}

/// Wait for the chain worker with no window and return whether it succeeded.
fn wait_worker(worker: std::thread::JoinHandle<bool>) -> bool {
    worker.join().unwrap_or(false)
}

/// Download one release exe, check it and report progress as an overall part.
fn download_chain_exe(
    step: &ChainStep,
    progress: &Path,
    base: f32,
    span: f32,
    index: usize,
    total: usize,
) -> Result<(), String> {
    use sha2::Digest;
    use std::io::{Read, Write};
    let resp = updater_get(&step.exe_url, "application/octet-stream")
        .call()
        .map_err(|e| format!("GitHub returned {e}"))?;
    let content_len: u64 = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    if let Some(parent) = step.dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let mut file = std::fs::File::create(&step.dest)
        .map_err(|e| format!("cannot write {}: {e}", step.dest.display()))?;
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done: u64 = 0;
    let mut hasher = sha2::Sha256::new();
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("transfer interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("cannot write {}: {e}", step.dest.display()))?;
        hasher.update(&buf[..n]);
        done += n as u64;
        let share = if content_len > 0 {
            done as f32 / content_len as f32
        } else {
            0.0
        };
        write_progress(
            progress,
            base + span * share.clamp(0.0, 1.0),
            format!(
                "Downloading {} (step {} of {}) {:.0}%",
                step.version,
                index + 1,
                total,
                share.clamp(0.0, 1.0) * 100.0
            ),
        );
    }
    drop(file);
    let bytes = std::fs::read(&step.dest)
        .map_err(|e| format!("cannot read {}: {e}", step.dest.display()))?;
    if bytes.len() < 500_000 || !bytes.starts_with(b"MZ") {
        let _ = std::fs::remove_file(&step.dest);
        return Err("the download is not a Windows program".to_string());
    }
    if let Some(want) = &step.sha256 {
        let got: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if !got.eq_ignore_ascii_case(want) {
            let _ = std::fs::remove_file(&step.dest);
            return Err("the downloaded program does not match its sha256".to_string());
        }
    }
    if !bytes_have_version(&bytes, &step.version) {
        let _ = std::fs::remove_file(&step.dest);
        return Err(format!(
            "the downloaded program is not version {}",
            step.version
        ));
    }
    Ok(())
}

/// True when the bytes name this exact version (not a longer version with the
/// same prefix).
fn bytes_have_version(bytes: &[u8], version: &str) -> bool {
    let needle = version.as_bytes();
    if needle.is_empty() {
        return true;
    }
    let continues = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'-';
    bytes.windows(needle.len()).enumerate().any(|(i, window)| {
        if window != needle {
            return false;
        }
        let before = i.checked_sub(1).and_then(|j| bytes.get(j)).copied();
        let after = bytes.get(i + needle.len()).copied();
        let before_ok = before.map_or(true, |b| !continues(b) || b == b'v' || b == b'V');
        let after_ok = after.map_or(true, |b| !continues(b));
        before_ok && after_ok
    })
}

/// A short time estimate a person can read at a glance.
fn human_eta(seconds: u64) -> String {
    if seconds <= 5 {
        "a few seconds".to_string()
    } else if seconds < 60 {
        format!("about {seconds} seconds")
    } else if seconds < 120 {
        "about 1 minute".to_string()
    } else {
        format!("about {} minutes", (seconds + 30) / 60)
    }
}

/// Estimated time left from the percentage and elapsed time.
fn eta_line(percent: u32, elapsed: std::time::Duration) -> String {
    if percent >= 100 {
        return "Finished".to_string();
    }
    if percent < 3 || elapsed.as_secs() < 1 {
        return "Estimating time left...".to_string();
    }
    let remaining = elapsed.as_secs_f64() * (100 - percent) as f64 / percent as f64;
    format!("About {} left", human_eta(remaining.ceil().max(1.0) as u64))
}

/// Write the two-line progress file the update window reads.
fn write_progress(path: &Path, percent: f32, text: String) {
    let value = percent.round().clamp(0.0, 100.0) as u32;
    let _ = std::fs::write(path, format!("{value}\r\n{text}\r\n"));
}

/// Read the two-line progress file written by a script.
fn read_progress_file(path: &Path) -> Option<(u32, String)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let percent: u32 = lines.next()?.trim().parse().ok()?;
    let step = lines.collect::<Vec<&str>>().join(" ").trim().to_string();
    Some((percent.min(100), step))
}

/// Install every chain step. Returns true only when all steps succeeded.
fn run_chain_steps(
    steps: &[ChainStep],
    progress: &Path,
    script_progress: &Path,
    current_exe: Option<&Path>,
) -> bool {
    let total = steps.len();
    let mut any_script_started = false;
    for (i, step) in steps.iter().enumerate() {
        let dl_base = if total > 0 {
            30.0 * i as f32 / total as f32
        } else {
            0.0
        };
        let dl_span = if total > 0 { 30.0 / total as f32 } else { 0.0 };
        write_progress(
            progress,
            dl_base,
            format!("Downloading {} (step {} of {})", step.version, i + 1, total),
        );
        if let Err(e) = download_chain_exe(step, progress, dl_base, dl_span, i, total) {
            log(&format!("updater: could not download {}: {e}", step.tag));
            write_progress(
                progress,
                100.0,
                format!("The download for {} failed.", step.version),
            );
            if !any_script_started {
                // Give the running copy time to finish closing before opening
                // it again.
                std::thread::sleep(std::time::Duration::from_millis(1200));
                if let Some(exe) = current_exe {
                    if exe.is_file() {
                        let _ = Command::new(exe).spawn();
                    }
                }
            }
            return false;
        }
        let _ = std::fs::remove_file(script_progress);
        let Some(mut child) = start_script(&step.script) else {
            log(&format!("updater: could not run the script for {}", step.tag));
            write_progress(
                progress,
                100.0,
                format!("The update to {} could not start.", step.version),
            );
            if !any_script_started {
                std::thread::sleep(std::time::Duration::from_millis(1200));
                if let Some(exe) = current_exe {
                    if exe.is_file() {
                        let _ = Command::new(exe).spawn();
                    }
                }
            }
            return false;
        };
        any_script_started = true;
        log(&format!(
            "updater: running step {} of {} ({})",
            i + 1,
            total,
            step.tag
        ));
        let base = 30.0 + 70.0 * i as f32 / total as f32;
        let span = 70.0 / total as f32;
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                if !status.success() {
                    log(&format!(
                        "updater: step {} ({}) ended without finishing",
                        i + 1,
                        step.tag
                    ));
                    write_progress(
                        progress,
                        100.0,
                        format!("The update to {} did not finish.", step.version),
                    );
                    return false;
                }
                break;
            }
            if let Some((p, text)) = read_progress_file(script_progress) {
                let overall = base + span * (p.min(100) as f32 / 100.0);
                write_progress(
                    progress,
                    overall,
                    format!(
                        "Installing {} (step {} of {}): {}",
                        step.version,
                        i + 1,
                        total,
                        text
                    ),
                );
            }
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
    }
    write_progress(
        progress,
        100.0,
        "Done. Titanium Guard is open again.".to_string(),
    );
    true
}

/// Read the GitHub token from a plain settings.json, only to authorise the
/// uninstaller download. The token is never written to the log or request.
fn updater_github_token() -> Option<String> {
    let text = std::fs::read_to_string(brand::data_dir().join("settings.json")).ok()?;
    if text.starts_with("pg-lock-v1:") {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value
        .get("github_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

fn updater_get(url: &str, accept: &str) -> ureq::Request {
    let req = ureq::get(url)
        .set("User-Agent", &format!("{}-updater", brand::NAME))
        .set("Accept", accept);
    match updater_github_token() {
        Some(token) => req.set("Authorization", &format!("Bearer {token}")),
        None => req,
    }
}

/// Find the uninstaller link from the public release page for `tag`. This
/// reads github.com pages only, not the API, so it spends no API quota.
fn release_uninstaller_url(repo: &str, tag: &str) -> Result<String, String> {
    let ua = format!("{}-updater", brand::NAME);
    let token = updater_github_token();
    let release = github_public::release_for_tag(repo, tag, &ua, token.as_deref())?;
    let assets = &release.assets;
    let named = |want: &str| {
        assets
            .iter()
            .find(|a| github_public::same_asset(&a.name, want))
    };
    let asset = named(brand::UNINSTALLER_NAME)
        .or_else(|| named("uninstaller.exe"))
        .or_else(|| named("uninstaller"))
        .or_else(|| named(brand::INSTALLER_NAME))
        .or_else(|| named("installer.exe"))
        .or_else(|| named("installer"))
        .or_else(|| {
            assets.iter().find(|a| {
                let lower = a.name.to_ascii_lowercase();
                lower.ends_with(".exe") && lower.contains("uninstall")
            })
        })
        .or_else(|| {
            assets.iter().find(|a| {
                let lower = a.name.to_ascii_lowercase();
                lower.ends_with(".exe")
                    && lower.contains("install")
                    && !lower.contains("uninstall")
                    && !lower.contains("update")
                    && !lower.contains("rollback")
            })
        })
        .ok_or_else(|| "the release has no uninstaller or installer".to_string())?;
    Ok(asset.url.clone())
}

fn download_uninstaller(url: &str, dest: &Path) -> Result<(), String> {
    let resp = updater_get(url, "application/octet-stream")
        .call()
        .map_err(|e| format!("GitHub returned {e}"))?;
    let mut file = std::fs::File::create(dest)
        .map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
    std::io::copy(&mut resp.into_reader(), &mut file)
        .map_err(|e| format!("transfer interrupted: {e}"))?;
    let bytes = std::fs::read(dest).map_err(|e| format!("cannot read {}: {e}", dest.display()))?;
    if bytes.len() < 100_000 || !bytes.starts_with(b"MZ") {
        let _ = std::fs::remove_file(dest);
        return Err("the download is not a Windows program".to_string());
    }
    Ok(())
}

/// Download uninstaller.exe from the release that this update came from and
/// copy it into the install folder. This runs after the script, so every
/// update refreshes the uninstaller even when an older PowerGuard wrote the
/// script without an uninstaller step.
fn install_uninstaller_from_release() {
    let staging = brand::data_root().join("update");
    let job_file = staging.join("updater-job.json");
    let mut tag = std::fs::read_to_string(staging.join("attempted-version.txt"))
        .map(|t| t.trim().to_string())
        .unwrap_or_default();
    let mut repo = load_update_prefs().repo;
    let mut url: Option<String> = None;
    let mut install_dir: Option<PathBuf> = None;
    if let Ok(text) = std::fs::read_to_string(&job_file) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(t) = value.get("tag").and_then(|v| v.as_str()) {
                tag = t.trim().to_string();
            }
            if let Some(r) = value.get("repo").and_then(|v| v.as_str()) {
                if let Some(r) = normalize_repo(r) {
                    repo = r;
                }
            }
            url = value
                .get("uninstaller_url")
                .and_then(|v| v.as_str())
                .filter(|u| !u.trim().is_empty())
                .map(str::to_string);
            install_dir = value
                .get("install_dir")
                .and_then(|v| v.as_str())
                .filter(|p| !p.trim().is_empty())
                .map(PathBuf::from);
        }
    }
    if url.is_none() {
        if tag.is_empty() {
            log("updater: no release tag, so uninstaller.exe was not checked");
            return;
        }
        match release_uninstaller_url(&repo, &tag) {
            Ok(found) => url = Some(found),
            Err(e) => {
                log(&format!(
                    "updater: could not find uninstaller.exe in {tag}: {e}"
                ));
                return;
            }
        }
    }
    let target_dir = install_dir
        .filter(|dir| dir.is_dir())
        .unwrap_or_else(brand::install_dir);
    let target = target_dir.join("uninstaller.exe");
    let temp = staging.join("uninstaller-update.exe");
    let _ = std::fs::remove_file(&temp);
    if let Err(e) = download_uninstaller(url.as_deref().unwrap_or(""), &temp) {
        log(&format!("updater: could not download uninstaller.exe: {e}"));
        let _ = std::fs::remove_file(&temp);
        return;
    }
    for attempt in 0..20 {
        match std::fs::copy(&temp, &target) {
            Ok(_) => {
                let _ = std::fs::remove_file(&temp);
                let _ = std::fs::remove_file(&job_file);
                log(&format!(
                    "updater: updated {} from release {tag}",
                    target.display()
                ));
                return;
            }
            Err(e) => {
                if attempt == 19 {
                    log(&format!(
                        "updater: could not write {}: {e}",
                        target.display()
                    ));
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            }
        }
    }
    let _ = std::fs::remove_file(&temp);
}

/// Find the rollback.exe link from the public release page for `tag`. The file
/// is optional: an install without it can still roll back through the prepared
/// script.
fn release_rollback_url(repo: &str, tag: &str) -> Result<String, String> {
    let ua = format!("{}-updater", brand::NAME);
    let token = updater_github_token();
    let release = github_public::release_for_tag(repo, tag, &ua, token.as_deref())?;
    let asset = release
        .assets
        .iter()
        .find(|a| {
            a.name.eq_ignore_ascii_case("rollback.exe")
                || a.name.eq_ignore_ascii_case("rollback")
                || github_public::same_asset(&a.name, "rollback.exe")
        })
        .ok_or_else(|| "the release has no rollback.exe".to_string())?;
    Ok(asset.url.clone())
}

/// Download rollback.exe from the release that this update came from and copy
/// it into the install folder. Every update refreshes it, like the uninstaller.
/// A release without rollback.exe is fine: the old one stays and the script
/// fallback still works.
fn install_rollback_from_release() {
    let staging = brand::data_root().join("update");
    let job_file = staging.join("updater-job.json");
    let mut tag = std::fs::read_to_string(staging.join("attempted-version.txt"))
        .map(|t| t.trim().to_string())
        .unwrap_or_default();
    let mut repo = load_update_prefs().repo;
    let mut url: Option<String> = None;
    let mut install_dir: Option<PathBuf> = None;
    if let Ok(text) = std::fs::read_to_string(&job_file) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(t) = value.get("tag").and_then(|v| v.as_str()) {
                tag = t.trim().to_string();
            }
            if let Some(r) = value.get("repo").and_then(|v| v.as_str()) {
                if let Some(r) = normalize_repo(r) {
                    repo = r;
                }
            }
            url = value
                .get("rollback_url")
                .and_then(|v| v.as_str())
                .filter(|u| !u.trim().is_empty())
                .map(str::to_string);
            install_dir = value
                .get("install_dir")
                .and_then(|v| v.as_str())
                .filter(|p| !p.trim().is_empty())
                .map(PathBuf::from);
        }
    }
    if url.is_none() {
        if tag.is_empty() {
            log("updater: no release tag, so rollback.exe was not checked");
            return;
        }
        match release_rollback_url(&repo, &tag) {
            Ok(found) => url = Some(found),
            Err(e) => {
                log(&format!("updater: no rollback.exe in {tag}: {e}"));
                return;
            }
        }
    }
    let target_dir = install_dir
        .filter(|dir| dir.is_dir())
        .unwrap_or_else(brand::install_dir);
    let target = target_dir.join("rollback.exe");
    let temp = staging.join("rollback-update.exe");
    let _ = std::fs::remove_file(&temp);
    if let Err(e) = download_uninstaller(url.as_deref().unwrap_or(""), &temp) {
        log(&format!("updater: could not download rollback.exe: {e}"));
        let _ = std::fs::remove_file(&temp);
        return;
    }
    for attempt in 0..20 {
        match std::fs::copy(&temp, &target) {
            Ok(_) => {
                let _ = std::fs::remove_file(&temp);
                log(&format!(
                    "updater: updated {} from release {tag}",
                    target.display()
                ));
                return;
            }
            Err(e) => {
                if attempt == 19 {
                    log(&format!(
                        "updater: could not write {}: {e}",
                        target.display()
                    ));
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            }
        }
    }
    let _ = std::fs::remove_file(&temp);
}

/// True when this file is the test copy, so a double-click shows the window
/// without changing anything.
fn is_test_updater() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().eq_ignore_ascii_case("tester-updater"))
        })
        .unwrap_or(false)
}

/// Show the update window with a fake progress run. It changes no files and
/// closes no programs; use it to check the window.
#[cfg(windows)]
fn demo() {
    let dir = std::env::temp_dir().join(format!(
        "{}-tester-updater-{}",
        brand::slug(),
        std::process::id()
    ));
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let script = dir.join("demo.cmd");
    let progress = progress_file(&script);
    let text = "@echo off\r\n\
         > \"%~dp0progress.txt\" echo 5\r\n\
         >> \"%~dp0progress.txt\" echo Waiting for Titanium Guard to close...\r\n\
         ping -n 2 127.0.0.1\r\n\
         > \"%~dp0progress.txt\" echo 25\r\n\
         >> \"%~dp0progress.txt\" echo Backing up data for the current version\r\n\
         ping -n 2 127.0.0.1\r\n\
         > \"%~dp0progress.txt\" echo 45\r\n\
         >> \"%~dp0progress.txt\" echo Copying the new program\r\n\
         ping -n 2 127.0.0.1\r\n\
         > \"%~dp0progress.txt\" echo 65\r\n\
         >> \"%~dp0progress.txt\" echo Updating uninstaller.exe\r\n\
         ping -n 2 127.0.0.1\r\n\
         > \"%~dp0progress.txt\" echo 85\r\n\
         >> \"%~dp0progress.txt\" echo Starting the new version\r\n\
         ping -n 2 127.0.0.1\r\n\
         > \"%~dp0progress.txt\" echo 100\r\n\
         >> \"%~dp0progress.txt\" echo Done. Titanium Guard is open again.\r\n\
         exit /b 0\r\n";
    if std::fs::write(&script, text).is_ok() {
        if let Some(child) = start_script(&script) {
            window::run_demo(child, &progress);
        }
    }
    let _ = std::fs::remove_file(&script);
    let _ = std::fs::remove_file(&progress);
    let _ = std::fs::remove_dir(&dir);
}

#[cfg(not(windows))]
fn demo() {
    log("updater: the test window only runs on Windows");
}

/// The installed copy first, then a build beside the helper. A plain hand run
/// must ask the installed copy, not an old build in a release folder.
fn app_candidates(installed: &Path, local: Option<PathBuf>) -> Vec<PathBuf> {
    let mut candidates = vec![installed.to_path_buf()];
    if let Some(local) = local {
        if local != installed {
            candidates.push(local);
        }
    }
    candidates
}

/// Update choices read from Settings > Updates. The token is never copied to
/// the request or the log; PowerGuard still reads it from its own settings.
#[derive(Clone, Debug, PartialEq)]
struct UpdatePrefs {
    repo: String,
    prerelease: bool,
    dev_beta: bool,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self {
            repo: brand::REPO.to_string(),
            prerelease: false,
            dev_beta: false,
        }
    }
}

/// Read owner/repo from an owner/repo string or a GitHub link.
fn normalize_repo(raw: &str) -> Option<String> {
    let raw = raw.trim().trim_end_matches('/');
    let cleaned = raw
        .strip_prefix("https://github.com/")
        .or_else(|| raw.strip_prefix("http://github.com/"))
        .or_else(|| raw.strip_prefix("github.com/"))
        .unwrap_or(raw)
        .trim_end_matches(".git");
    let mut parts = cleaned.split('/');
    let owner = parts.next().unwrap_or("");
    let name = parts.next().unwrap_or("");
    if owner.is_empty()
        || name.is_empty()
        || parts.next().is_some()
        || owner.chars().any(char::is_whitespace)
        || name.chars().any(char::is_whitespace)
    {
        return None;
    }
    Some(format!("{owner}/{name}"))
}

fn apply_update_settings(prefs: &mut UpdatePrefs, value: &serde_json::Value) {
    if let Some(repo) = value
        .get("repo")
        .or_else(|| value.get("update_repo"))
        .and_then(|v| v.as_str())
    {
        if let Some(repo) = normalize_repo(repo) {
            prefs.repo = repo;
        }
    }
    let dev = value
        .get("dev_beta")
        .or_else(|| value.get("update_dev_beta"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let pre = value
        .get("prerelease")
        .or_else(|| value.get("update_prerelease"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    prefs.dev_beta = dev;
    prefs.prerelease = pre || dev;
}

/// Look at Settings > Updates when updater.exe starts. A plain settings.json is
/// read first; while the app lock encrypts it, the non-secret mirror PowerGuard
/// keeps beside the update files is used instead.
fn load_update_prefs() -> UpdatePrefs {
    let mut prefs = UpdatePrefs::default();
    let settings = brand::data_dir().join("settings.json");
    if let Ok(text) = std::fs::read_to_string(&settings) {
        if !text.starts_with("pg-lock-v1:") {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                apply_update_settings(&mut prefs, &value);
                return prefs;
            }
        }
    }
    let mirror = brand::data_root().join("update").join("update-settings.json");
    if let Ok(text) = std::fs::read_to_string(&mirror) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            apply_update_settings(&mut prefs, &value);
        }
    }
    prefs
}

/// Make the update folder and leave the request a running PowerGuard checks.
/// The request carries the update settings updater.exe read, so PowerGuard can
/// install the current release of that channel (normal, beta or dev).
fn write_install_request(staging: &Path, prefs: &UpdatePrefs) -> Result<(), String> {
    std::fs::create_dir_all(staging)
        .map_err(|e| format!("cannot make {}: {e}", staging.display()))?;
    let text = format!(
        "install\r\nrepo={}\r\nprerelease={}\r\ndev={}\r\n",
        prefs.repo,
        if prefs.prerelease { 1 } else { 0 },
        if prefs.dev_beta { 1 } else { 0 }
    );
    std::fs::write(staging.join("manual-update-request.txt"), text)
        .map_err(|e| format!("cannot write the update request: {e}"))
}

/// Wait for the running copy to take the request file. A copy that is too old
/// to know the request leaves it in place, so the person gets an answer.
fn wait_for_request(request: &Path) -> bool {
    for _ in 0..50 {
        if !request.exists() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

/// Started by a person with no `--script`: resume a prepared update when one
/// is waiting, otherwise ask PowerGuard to check for and install the latest
/// release. Either way the helper keeps its window, so a manual run always
/// shows what is happening. `--local` installs the build beside the helper
/// instead, which is how a local build reaches the installed copy.
fn manual(local_build: bool) {
    log("updater: started by hand, so it looks for a Titanium Guard update");
    let staging = brand::data_root().join("update");
    let script = staging.join("apply-update.cmd");
    if script.is_file() {
        // Replacing files in the install folder needs administrator rights.
        // Ask for them here, before the script starts, so a hand-run updater
        // never fails halfway through the swap.
        #[cfg(windows)]
        if !is_admin() {
            log("updater: asking Windows for administrator rights for the prepared update");
            if relaunch_as_admin() {
                return;
            }
            message("Administrator rights are needed to replace the files in the install folder. The update did not start.");
            return;
        }
        log(&format!("updater: resuming {}", script.display()));
        if let Some(child) = start_script(&script) {
            #[cfg(windows)]
            {
                window::run(child, &progress_file(&script));
                let _ = std::fs::remove_file(&script);
                install_uninstaller_from_release();
                install_rollback_from_release();
                return;
            }
            #[cfg(not(windows))]
            {
                wait_hidden(child);
                let _ = std::fs::remove_file(&script);
                install_uninstaller_from_release();
                install_rollback_from_release();
                return;
            }
        }
        log("updater: could not run the prepared update script");
    }
    let installed = brand::install_dir().join(brand::EXE);
    let local = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(brand::EXE)));
    // Only `--local` installs the build beside the helper when an installed
    // copy exists. A plain run always asks for the latest release, so an old
    // release folder cannot downgrade the installed app. With no installed
    // copy, the build beside the helper is the only thing to install.
    let install_beside = local_build || !installed.is_file();
    if let Some(local) = local.as_ref().filter(|path| install_beside && path.is_file()) {
        let same = std::fs::canonicalize(local).ok() == std::fs::canonicalize(&installed).ok();
        if !same {
            log(&format!(
                "updater: installing the build beside updater.exe ({}) over {}",
                local.display(),
                installed.display()
            ));
            install_local(local, &installed);
            return;
        }
    }
    let candidates = app_candidates(&installed, local);
    if let Some(app) = candidates.into_iter().find(|path| path.is_file()) {
        // A running PowerGuard cannot be opened a second time, so leave a
        // request the running copy checks every second. It then installs the
        // same way the Install now button does, with the updater window.
        // Make the folder first: a fresh install has no update folder yet.
        let prefs = load_update_prefs();
        log(&format!(
            "updater: update settings: repo {}, pre-release {}, dev beta {}",
            prefs.repo, prefs.prerelease, prefs.dev_beta
        ));
        if let Err(e) = write_install_request(&staging, &prefs) {
            log(&format!("updater: {e}"));
            message("The update request could not be written. The update did not start.");
            return;
        }
        match Command::new(&app).arg("--install-update").spawn() {
            Ok(_) => {
                let request = staging.join("manual-update-request.txt");
                if wait_for_request(&request) {
                    log(&format!(
                        "updater: opened {} to install the latest update",
                        app.display()
                    ));
                } else {
                    log("updater: Titanium Guard did not pick up the update request");
                    message("Titanium Guard did not pick up the update request. Close Titanium Guard, then run updater.exe again.");
                }
                return;
            }
            Err(e) => {
                let _ = std::fs::remove_file(staging.join("manual-update-request.txt"));
                log(&format!(
                    "updater: could not open {}: {e}",
                    app.display()
                ));
            }
        }
    }
    message(
        "Titanium Guard was not found beside updater.exe. Open Titanium Guard and use Install now in Settings, Updates.",
    );
}

/// Replace the installed PowerGuard with the build that sits beside this
/// updater. It waits for the running app to close, copies the file, then opens
/// the new version. Administrator rights are asked for first, because the
/// install folder is usually under Program Files.
#[cfg(windows)]
fn install_local(local: &Path, installed: &Path) {
    if !is_admin() {
        log("updater: asking Windows for administrator rights to install the local build");
        if relaunch_as_admin() {
            return;
        }
        message("Administrator rights are needed to replace the installed Titanium Guard. The update did not start.");
        return;
    }
    let staging = brand::data_root().join("update");
    if std::fs::create_dir_all(&staging).is_err() {
        message("The update folder could not be made. The update did not start.");
        return;
    }
    let script = staging.join("apply-local.cmd");
    let progress = progress_file(&script);
    let _ = std::fs::remove_file(&progress);
    let text = format!(
        "@echo off\r\n\
         setlocal\r\n\
         > \"%~dp0progress.txt\" echo 5\r\n\
         >> \"%~dp0progress.txt\" echo Waiting for Titanium Guard to close...\r\n\
         taskkill /IM \"{exe}\" >nul 2>&1\r\n\
         set /a tries=0\r\n\
         :wait\r\n\
         tasklist /FI \"IMAGENAME eq {exe}\" 2>nul | find /I \"{exe}\" >nul\r\n\
         if errorlevel 1 goto copy\r\n\
         ping -n 2 127.0.0.1 >nul\r\n\
         set /a tries+=1\r\n\
         if %tries% geq 10 (\r\n\
           taskkill /F /IM \"{exe}\" >nul 2>&1\r\n\
           ping -n 2 127.0.0.1 >nul\r\n\
           goto copy\r\n\
         )\r\n\
         goto wait\r\n\
         :copy\r\n\
         > \"%~dp0progress.txt\" echo 55\r\n\
         >> \"%~dp0progress.txt\" echo Replacing Titanium Guard...\r\n\
         copy /Y \"{local}\" \"{installed}\" >nul\r\n\
         if errorlevel 1 goto failed\r\n\
         > \"%~dp0progress.txt\" echo 95\r\n\
         >> \"%~dp0progress.txt\" echo Starting the new version...\r\n\
         start \"\" \"{installed}\"\r\n\
         > \"%~dp0progress.txt\" echo 100\r\n\
         >> \"%~dp0progress.txt\" echo Done. Titanium Guard is open again.\r\n\
         exit /b 0\r\n\
         :failed\r\n\
         > \"%~dp0progress.txt\" echo 100\r\n\
         >> \"%~dp0progress.txt\" echo The file could not be replaced. Is Titanium Guard still open?\r\n\
         start \"\" \"{installed}\"\r\n\
         exit /b 1\r\n",
        exe = brand::EXE,
        local = local.display(),
        installed = installed.display()
    );
    if let Err(e) = std::fs::write(&script, text) {
        log(&format!("updater: could not write {}: {e}", script.display()));
        message("The update script could not be written. The update did not start.");
        return;
    }
    log(&format!("updater: running {}", script.display()));
    if let Some(child) = start_script(&script) {
        window::run(child, &progress);
    } else {
        log("updater: could not start the local install script");
    }
    let _ = std::fs::remove_file(&script);
}

#[cfg(not(windows))]
fn install_local(local: &Path, installed: &Path) {
    log(&format!(
        "updater: cannot install {} over {} on this system",
        local.display(),
        installed.display()
    ));
}

/// Start this program again through the Windows administrator prompt. True when
/// the elevated copy started; the caller then exits and lets it do the work.
#[cfg(windows)]
fn relaunch_as_admin() -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let file: Vec<u16> = exe
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let verb: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

/// A plain Windows message, for a manual start that cannot find PowerGuard.
#[cfg(windows)]
fn message(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, MB_ICONINFORMATION, MB_OK,
    };
    let body: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let title: Vec<u16> = format!("{} update", brand::NAME)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

#[cfg(not(windows))]
fn message(text: &str) {
    log(text);
}

/// Where the script writes what it is doing: beside the script, so the two
/// agree on the path without another argument.
fn progress_file(script: &Path) -> PathBuf {
    script
        .parent()
        .map(|dir| dir.join("progress.txt"))
        .unwrap_or_else(|| brand::data_root().join("update").join("progress.txt"))
}

/// Run the script with no console window of its own.
fn start_script(script: &Path) -> Option<Child> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd.exe")
            .arg("/c")
            .arg(script)
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .spawn()
            .ok()
    }
    #[cfg(not(windows))]
    {
        Command::new("cmd.exe").arg("/c").arg(script).spawn().ok()
    }
}

/// Wait for the script with nothing on screen, for an automatic install.
fn wait_hidden(mut child: Child) {
    match child.wait() {
        Ok(status) if status.success() => log("updater: the script finished"),
        Ok(status) => log(&format!(
            "updater: the script ended with {}",
            status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "no exit code".to_string())
        )),
        Err(e) => log(&format!("updater: could not wait for the script: {e}")),
    }
}

/// True when this build can make a window here.
#[cfg(windows)]
fn ui_ready() -> bool {
    true
}

#[cfg(not(windows))]
fn ui_ready() -> bool {
    false
}

/// The value after `flag` on the command line.
fn value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

/// Add a line to `logs\update.log`, the file the update script also writes to.
fn log(line: &str) {
    let dir = brand::data_root().join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("update.log"))
    else {
        return;
    };
    let _ = writeln!(file, "{line}");
}

/// When running as SYSTEM, only scripts and jobs in the protected ProgramData
/// manager folder are allowed. A user AppData script is never trusted there.
#[cfg(windows)]
fn running_as_system() -> bool {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), 0x0008, &mut token) == 0 {
            return false;
        }
        let mut needed = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut needed);
        let mut result = false;
        if needed > 0 {
            let mut buf = vec![0u8; needed as usize];
            if GetTokenInformation(
                token,
                TokenUser,
                buf.as_mut_ptr() as *mut c_void,
                needed,
                &mut needed,
            ) != 0
            {
                let sid = *(buf.as_ptr() as *const *mut c_void);
                let mut wide: *mut u16 = std::ptr::null_mut();
                if ConvertSidToStringSidW(sid, &mut wide) != 0 && !wide.is_null() {
                    let mut len = 0usize;
                    while *wide.add(len) != 0 {
                        len += 1;
                    }
                    let text = String::from_utf16_lossy(std::slice::from_raw_parts(wide, len));
                    LocalFree(wide as *mut c_void);
                    result = text.eq_ignore_ascii_case("S-1-5-18");
                }
            }
        }
        CloseHandle(token);
        result
    }
}

#[cfg(not(windows))]
fn running_as_system() -> bool {
    false
}

#[cfg(windows)]
fn allowed_privileged_path(path: &Path) -> bool {
    if !running_as_system() {
        return true;
    }
    let Ok(root) = brand::machine_data_root().canonicalize() else {
        return false;
    };
    path.canonicalize()
        .map(|p| p.starts_with(&root))
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn allowed_privileged_path(_path: &Path) -> bool {
    true
}

/// True when this program runs with administrator rights, which is what lets
/// it replace files in `C:\Program Files`.
#[cfg(windows)]
fn is_admin() -> bool {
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
fn is_admin() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_run_creates_the_update_folder_and_request() {
        let dir = std::env::temp_dir().join(format!("pg-request-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let prefs = UpdatePrefs {
            repo: "shadow-srpc/Titanium".to_string(),
            prerelease: true,
            dev_beta: true,
        };
        assert!(write_install_request(&dir, &prefs).is_ok());
        assert_eq!(
            std::fs::read_to_string(dir.join("manual-update-request.txt")).unwrap(),
            "install\r\nrepo=shadow-srpc/Titanium\r\nprerelease=1\r\ndev=1\r\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_settings_are_read_and_the_token_is_not_kept() {
        let mut prefs = UpdatePrefs::default();
        // settings.json uses update_repo; the non-secret mirror uses repo.
        let value = serde_json::json!({
            "update_repo": "https://github.com/owner/repo",
            "update_prerelease": true,
            "update_dev_beta": true,
            "github_token": "secret-token"
        });
        let mut mapped = value.clone();
        mapped["repo"] = mapped["update_repo"].clone();
        mapped["prerelease"] = mapped["update_prerelease"].clone();
        mapped["dev_beta"] = mapped["update_dev_beta"].clone();
        apply_update_settings(&mut prefs, &mapped);
        assert_eq!(prefs.repo, "owner/repo");
        assert!(prefs.prerelease);
        assert!(prefs.dev_beta);
        assert!(!format!("{prefs:?}").contains("secret-token"));
    }

    #[test]
    fn the_installed_copy_is_asked_before_a_local_build() {
        let installed = PathBuf::from(r"C:\Program Files\PowerGuard\powerguard.exe");
        let local = PathBuf::from(r"C:\build\PowerGuard.exe");
        let candidates = app_candidates(&installed, Some(local.clone()));
        assert_eq!(candidates[0], installed);
        assert_eq!(candidates[1], local);
    }

    #[test]
    fn a_request_is_taken_when_the_running_copy_removes_it() {
        let dir = std::env::temp_dir().join(format!("pg-request-wait-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(write_install_request(&dir, &UpdatePrefs::default()).is_ok());
        let request = dir.join("manual-update-request.txt");
        let path = request.clone();
        let taker = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let _ = std::fs::remove_file(path);
        });
        assert!(wait_for_request(&request));
        taker.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The window that shows the update while it runs.
#[cfg(windows)]
mod window {
    use super::*;
    use std::mem::zeroed;
    use std::ptr::null_mut;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
        FillRect, GetStockObject, InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor,
        UpdateWindow, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
        PAINTSTRUCT, PS_SOLID,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const WIDTH: i32 = 560;
    const HEIGHT: i32 = 320;
    const LOG_X: i32 = 404;
    const LOG_Y: i32 = 274;
    const LOG_W: i32 = 114;
    const LOG_H: i32 = 26;

    fn log_hit(x: i32, y: i32) -> bool {
        x >= LOG_X && x < LOG_X + LOG_W && y >= LOG_Y && y < LOG_Y + LOG_H
    }

    // Colours from PowerGuard's dark theme.
    const BG: (u8, u8, u8) = (18, 20, 28);
    const CARD: (u8, u8, u8) = (28, 31, 42);
    const PANEL: (u8, u8, u8) = (22, 25, 35);
    const PILL: (u8, u8, u8) = (32, 43, 60);
    const LINE: (u8, u8, u8) = (46, 52, 68);
    const TRACK: (u8, u8, u8) = (44, 51, 68);
    const ACCENT: (u8, u8, u8) = (96, 205, 255);
    const WHITE: (u8, u8, u8) = (245, 247, 250);
    const SOFT: (u8, u8, u8) = (200, 208, 220);
    const MUTED: (u8, u8, u8) = (146, 156, 172);
    const FAINT: (u8, u8, u8) = (104, 114, 132);
    const WARN: (u8, u8, u8) = (251, 146, 60);
    const INK: (u8, u8, u8) = (12, 18, 28);

    /// What the window shows. The paint code reads it; the loop writes it.
    static SHOWN: Mutex<(u32, String, String)> = Mutex::new((0, String::new(), String::new()));
    static FAILED: Mutex<bool> = Mutex::new(false);
    /// The bar eases towards the real percentage, so a step never looks stuck.
    static SMOOTH: Mutex<f32> = Mutex::new(0.0);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// One colour as Windows wants it: 0x00BBGGRR.
    fn rgb(c: (u8, u8, u8)) -> u32 {
        (c.2 as u32) << 16 | (c.1 as u32) << 8 | c.0 as u32
    }

    unsafe fn fill(hdc: *mut core::ffi::c_void, x: i32, y: i32, w: i32, h: i32, c: (u8, u8, u8)) {
        let brush = CreateSolidBrush(rgb(c));
        let rect = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        FillRect(hdc, &rect, brush);
        DeleteObject(brush);
    }

    /// A filled rounded rectangle with an optional border.
    unsafe fn round_fill(
        hdc: *mut core::ffi::c_void,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        c: (u8, u8, u8),
        border: Option<(u8, u8, u8)>,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let brush = CreateSolidBrush(rgb(c));
        let pen = match border {
            Some(bc) => CreatePen(PS_SOLID, 1, rgb(bc)),
            None => GetStockObject(8) as _, // NULL_PEN
        };
        let old_brush = SelectObject(hdc, brush);
        let old_pen = SelectObject(hdc, pen);
        RoundRect(hdc, x, y, x + w, y + h, radius, radius);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        if border.is_some() {
            DeleteObject(pen);
        }
        DeleteObject(brush);
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn text(
        hdc: *mut core::ffi::c_void,
        value: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        size: i32,
        weight: i32,
        colour: (u8, u8, u8),
        flags: u32,
    ) {
        let face = wide("Segoe UI");
        let font = CreateFontW(
            -size, // negative height: a point size in pixels that matches the app
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            face.as_ptr(),
        );
        let old = SelectObject(hdc, font);
        SetBkMode(hdc, 1); // TRANSPARENT
        SetTextColor(hdc, rgb(colour));
        let mut rect = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        let line = wide(value);
        DrawTextW(hdc, line.as_ptr(), -1, &mut rect, flags);
        SelectObject(hdc, old);
        DeleteObject(font);
    }

    /// Ask Windows 11 for rounded window corners, when dwmapi is there.
    unsafe fn round_window(hwnd: HWND) {
        type DwmSetWindowAttributeFn =
            unsafe extern "system" fn(HWND, u32, *const core::ffi::c_void, u32) -> i32;
        let lib = LoadLibraryW(wide("dwmapi.dll").as_ptr());
        if lib.is_null() {
            return;
        }
        if let Some(raw) = GetProcAddress(lib, b"DwmSetWindowAttribute\0".as_ptr()) {
            let f: DwmSetWindowAttributeFn = std::mem::transmute(raw);
            let pref: i32 = 2; // DWMWCP_ROUND
            f(
                hwnd,
                33, // DWMWA_WINDOW_CORNER_PREFERENCE
                &pref as *const i32 as *const core::ffi::c_void,
                4,
            );
        }
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1,
            WM_NCHITTEST => {
                let x = (lp & 0xffff) as i16 as i32;
                let y = ((lp >> 16) & 0xffff) as i16 as i32;
                let mut rect: RECT = zeroed();
                GetWindowRect(hwnd, &mut rect);
                if log_hit(x - rect.left, y - rect.top) {
                    1 // HTCLIENT: let the log button take the click
                } else {
                    2 // HTCAPTION: the rest of the card drags the window
                }
            }
            WM_LBUTTONUP => {
                let x = (lp & 0xffff) as i16 as i32;
                let y = ((lp >> 16) & 0xffff) as i16 as i32;
                if log_hit(x, y) {
                    super::open_log();
                }
                0
            }
            WM_CLOSE => 0,     // the update must finish; the window closes itself
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = zeroed();
                let hdc = BeginPaint(hwnd, &mut paint);
                let (percent, step, eta) = SHOWN.lock().map(|s| s.clone()).unwrap_or_default();
                let failed = *FAILED.lock().unwrap();
                let target = percent.min(100) as f32;
                let eased = {
                    let mut s = SMOOTH.lock().unwrap();
                    *s += (target - *s) * 0.22;
                    if (target - *s).abs() < 0.05 {
                        *s = target;
                    }
                    *s
                };

                fill(hdc, 0, 0, WIDTH, HEIGHT, BG);
                // The card, in the same shape as the app's rounded panels.
                round_fill(hdc, 12, 12, WIDTH - 24, HEIGHT - 24, 20, CARD, Some(LINE));
                // A soft accent strip across the top edge.
                round_fill(hdc, 34, 12, 84, 4, 2, ACCENT, None);

                // Shield badge, title and subtitle.
                round_fill(hdc, 34, 36, 44, 44, 14, ACCENT, None);
                text(
                    hdc,
                    "PG",
                    34,
                    36,
                    44,
                    44,
                    17,
                    700,
                    INK,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                text(
                    hdc,
                    &format!("{} update", brand::NAME),
                    92,
                    34,
                    300,
                    28,
                    22,
                    700,
                    WHITE,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                let version = format!("v{}", env!("CARGO_PKG_VERSION"));
                round_fill(hdc, WIDTH - 154, 38, 120, 26, 13, PILL, Some(LINE));
                text(
                    hdc,
                    &version,
                    WIDTH - 154,
                    38,
                    120,
                    26,
                    12,
                    600,
                    ACCENT,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                text(
                    hdc,
                    "Runs as administrator. Keep this window open.",
                    92,
                    62,
                    360,
                    18,
                    12,
                    400,
                    MUTED,
                    DT_LEFT | DT_SINGLELINE,
                );

                // A soft rule under the header.
                fill(hdc, 34, 96, WIDTH - 68, 1, LINE);

                // Step card: current step, big percentage, caption and bar.
                round_fill(hdc, 24, 110, WIDTH - 48, 126, 16, PANEL, Some(LINE));
                let step_text = if step.trim().is_empty() {
                    "Preparing the update...".to_string()
                } else {
                    step.trim().to_string()
                };
                text(
                    hdc,
                    &step_text,
                    42,
                    126,
                    WIDTH - 84,
                    24,
                    15,
                    600,
                    SOFT,
                    DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS,
                );

                // Big percentage on the left.
                text(
                    hdc,
                    &format!("{}%", percent.min(100)),
                    42,
                    152,
                    220,
                    52,
                    42,
                    700,
                    if failed { WARN } else { ACCENT },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                let caption = if failed {
                    "Not finished"
                } else if percent >= 100 {
                    "Complete"
                } else {
                    "Updating"
                };
                text(
                    hdc,
                    caption,
                    350,
                    166,
                    168,
                    24,
                    13,
                    600,
                    MUTED,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
                if !failed && percent < 100 && !eta.trim().is_empty() {
                    text(
                        hdc,
                        &eta,
                        248,
                        186,
                        270,
                        20,
                        11,
                        600,
                        FAINT,
                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }

                // Progress bar: rounded track and rounded accent fill.
                let bar_x = 42;
                let bar_y = 212;
                let bar_w = WIDTH - 84;
                let bar_h = 12;
                round_fill(hdc, bar_x, bar_y, bar_w, bar_h, bar_h, TRACK, None);
                let share = (eased / 100.0).clamp(0.0, 1.0);
                let done = (bar_w as f32 * share).round() as i32;
                if done > 0 {
                    let done = done.max(bar_h).min(bar_w);
                    let colour = if failed { WARN } else { ACCENT };
                    round_fill(hdc, bar_x, bar_y, done, bar_h, bar_h, colour, None);
                }

                // The note underneath says what happens next.
                let (note, colour) = if failed {
                    (
                        format!("The update stopped. {} is open again.", brand::NAME),
                        WARN,
                    )
                } else if percent >= 100 {
                    (
                        "The update is complete. This window closes by itself.".to_string(),
                        ACCENT,
                    )
                } else {
                    (
                        format!(
                            "{} closes, then opens again on the new version.",
                            brand::NAME
                        ),
                        MUTED,
                    )
                };
                text(
                    hdc,
                    &note,
                    42,
                    248,
                    WIDTH - 84,
                    22,
                    12,
                    400,
                    colour,
                    DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS,
                );

                // A quiet footer, with a button that opens the update log.
                text(
                    hdc,
                    &format!("{} updater", brand::NAME),
                    42,
                    280,
                    300,
                    18,
                    11,
                    400,
                    FAINT,
                    DT_LEFT | DT_SINGLELINE,
                );
                round_fill(hdc, LOG_X, LOG_Y, LOG_W, LOG_H, 13, PILL, Some(LINE));
                text(
                    hdc,
                    "View log",
                    LOG_X,
                    LOG_Y,
                    LOG_W,
                    LOG_H,
                    11,
                    600,
                    ACCENT,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );

                EndPaint(hwnd, &paint);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    /// The percentage and the line the script last wrote.
    fn read_progress(path: &Path) -> Option<(u32, String)> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut lines = text.lines();
        let percent: u32 = lines.next()?.trim().parse().ok()?;
        let step = lines.collect::<Vec<&str>>().join(" ").trim().to_string();
        Some((percent.min(100), step))
    }

    /// Follow either one script child or a chain worker thread.
    enum Runner {
        Child(Child),
        Worker {
            handle: Option<std::thread::JoinHandle<bool>>,
            result: Option<bool>,
        },
    }

    impl Runner {
        fn poll(&mut self) -> Option<bool> {
            match self {
                Runner::Child(child) => child
                    .try_wait()
                    .ok()
                    .flatten()
                    .map(|status| status.success()),
                Runner::Worker { handle, result } => {
                    if let Some(done) = *result {
                        return Some(done);
                    }
                    if handle.as_ref().map_or(true, |h| h.is_finished()) {
                        let done = handle.take().map(|h| h.join().unwrap_or(false))?;
                        *result = Some(done);
                        Some(done)
                    } else {
                        None
                    }
                }
            }
        }

        fn wait_hidden(self) -> bool {
            match self {
                Runner::Child(mut child) => child.wait().map(|s| s.success()).unwrap_or(false),
                Runner::Worker { handle, .. } => handle
                    .map(|h| h.join().unwrap_or(false))
                    .unwrap_or(false),
            }
        }
    }

    /// Show the window, follow the script, and close when it is over.
    pub fn run(child: Child, progress: &Path) {
        let _ = run_inner(Runner::Child(child), progress, true);
    }

    /// Follow a chained update worker and return whether it finished.
    pub fn run_worker(worker: std::thread::JoinHandle<bool>, progress: &Path) -> bool {
        run_inner(
            Runner::Worker {
                handle: Some(worker),
                result: None,
            },
            progress,
            true,
        )
    }

    /// The same window for tester-updater.exe, with no log lines.
    pub fn run_demo(child: Child, progress: &Path) {
        let _ = run_inner(Runner::Child(child), progress, false);
    }

    fn run_inner(mut runner: Runner, progress: &Path, log_events: bool) -> bool {
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class = wide(&format!("{}UpdateWindow", brand::slug()));
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
            let title = wide(&format!("{} update", brand::NAME));
            let (screen_w, screen_h) = (
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
            );
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_APPWINDOW,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_VISIBLE,
                (screen_w - WIDTH) / 2,
                (screen_h - HEIGHT) / 2,
                WIDTH,
                HEIGHT,
                null_mut(),
                null_mut(),
                instance,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                if log_events {
                    log("updater: Windows did not let the update window open, so it runs without one");
                }
                return runner.wait_hidden();
            }
            round_window(hwnd);
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
            let mut msg: MSG = zeroed();
            let mut last: Option<(u32, String, String)> = None;
            let mut done_at: Option<Instant> = None;
            let mut failed = false;
            let started = Instant::now();
            loop {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let (percent, step) = read_progress(progress).unwrap_or((0, String::new()));
                let eta = if done_at.is_some() {
                    String::new()
                } else {
                    eta_line(percent, started.elapsed())
                };
                let state = (percent, step, eta);
                if last.as_ref() != Some(&state) {
                    *SHOWN.lock().unwrap() = state.clone();
                    last = Some(state);
                }
                // Repaint on a steady beat so the bar eases instead of jumping.
                InvalidateRect(hwnd, std::ptr::null(), 0);
                UpdateWindow(hwnd);
                if let Some(success) = runner.poll() {
                    if !success {
                        failed = true;
                        if log_events {
                            log("updater: the update ended without finishing");
                        }
                    } else if log_events && done_at.is_none() {
                        log("updater: the script finished");
                    }
                    *FAILED.lock().unwrap() = failed;
                    // Give the window a moment to show the last step, then go.
                    let wait = if failed {
                        Duration::from_secs(4)
                    } else {
                        Duration::from_millis(1200)
                    };
                    if done_at.map_or(false, |t: Instant| t.elapsed() >= wait) {
                        break;
                    }
                    if done_at.is_none() {
                        done_at = Some(Instant::now());
                        let last_step = if failed {
                            "The update stopped. Titanium Guard is open again."
                        } else {
                            "Done. Titanium Guard is open again."
                        };
                        *SHOWN.lock().unwrap() = (100, last_step.to_string(), String::new());
                    }
                }
                // A script that hangs must not keep a window on screen for ever.
                if started.elapsed() > Duration::from_secs(1800) {
                    if log_events {
                        log("updater: the update took longer than 30 minutes, so the window closed");
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(70));
            }
            DestroyWindow(hwnd);
            !failed
        }
    }
}
