//! Titanium Tamper Test: a one-time test window for the Guard security features.
//!
//! It can run as administrator or as a standard user, safely change Guard files,
//! make files missing, add extra files or folders, rename a file or folder,
//! change several things at once and send an untrusted request to the Titanium
//! system manager pipe. Every change is put back after a short time, when the
//! window closes, or with Restore now.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

#[path = "../payload.rs"]
mod payload;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{self, Color32, RichText};

const BG: Color32 = Color32::from_rgb(13, 24, 38);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const DANGER: Color32 = Color32::from_rgb(251, 146, 60);
const OK: Color32 = Color32::from_rgb(74, 222, 128);
const RESTORE_AFTER: Duration = Duration::from_secs(45);

enum RestoreAction {
    RestoreFile { path: PathBuf, bytes: Vec<u8> },
    RemoveFile(PathBuf),
    RemoveDir(PathBuf),
    Rename { from: PathBuf, to: PathBuf },
}

struct Pending {
    label: String,
    actions: Vec<RestoreAction>,
    at: Instant,
}

impl Pending {
    fn restore(&self) {
        for action in &self.actions {
            match action {
                RestoreAction::RestoreFile { path, bytes } => {
                    if let Some(parent) = path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let _ = fs::write(path, bytes);
                }
                RestoreAction::RemoveFile(path) => {
                    let _ = fs::remove_file(path);
                }
                RestoreAction::RemoveDir(path) => {
                    let _ = fs::remove_dir_all(path);
                }
                RestoreAction::Rename { from, to } => {
                    if let Some(parent) = to.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let _ = fs::rename(from, to);
                }
            }
        }
    }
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

#[cfg(windows)]
fn relaunch_as_admin() -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let exe = std::env::current_exe().map_err(|e| format!("cannot find tamper.exe: {e}"))?;
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = exe
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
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
    if result as isize > 32 {
        Ok(())
    } else {
        Err("the administrator prompt was cancelled or could not open".to_string())
    }
}

#[cfg(not(windows))]
fn relaunch_as_admin() -> Result<(), String> {
    Err("administrator mode is only supported on Windows".to_string())
}

#[cfg(windows)]
fn open_as_standard_user() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe().map_err(|e| format!("cannot find tamper.exe: {e}"))?;
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let explorer = root.join("explorer.exe");
    Command::new(&explorer)
        .arg(&exe)
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| format!("could not ask Explorer to open a copy: {e}"))?;
    Ok(())
}

#[cfg(not(windows))]
fn open_as_standard_user() -> Result<(), String> {
    Err("standard-user mode is only supported on Windows".to_string())
}

fn guard_running() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let output = Command::new(root.join("System32").join("tasklist.exe"))
            .args(["/FI", "IMAGENAME eq TitaniumGuard.exe", "/NH"])
            .creation_flags(0x0800_0000)
            .output();
        if let Ok(out) = output {
            let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            return text.contains("titaniumguard.exe");
        }
    }
    false
}

fn write_check_flag() -> Result<(), String> {
    let dir = brand::data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    fs::write(dir.join("tamper-test.flag"), b"check")
        .map_err(|e| format!("cannot ask Guard to check now: {e}"))
}

fn targets() -> Vec<(String, PathBuf)> {
    let mut list: Vec<(String, PathBuf)> = Vec::new();
    let machine = brand::machine_install_dir();
    if machine.is_dir() {
        list.push(("All users install".to_string(), machine));
    }
    let user = brand::user_install_dir();
    if user.is_dir() && !list.iter().any(|(_, d)| brand::same_dir(d, &user)) {
        list.push(("This user install".to_string(), user));
    }
    let running = brand::exe_dir();
    if !running.as_os_str().is_empty()
        && running.is_dir()
        && !list.iter().any(|(_, d)| brand::same_dir(d, &running))
    {
        list.push(("Folder with tamper.exe".to_string(), running));
    }
    list
}

fn test_file_in(target: &Path) -> Option<(&'static str, Vec<u8>)> {
    payload::PAYLOAD
        .iter()
        .filter(|(rel, _)| target.join(rel).is_file())
        .min_by_key(|(_, bytes)| bytes.len())
        .and_then(|(rel, _)| fs::read(target.join(rel)).ok().map(|bytes| (*rel, bytes)))
}

/// Pick an expected folder that holds shipped files. A nested folder is used
/// when one exists, so the test changes the layout without moving the whole
/// assets or fonts folder.
fn test_folder_in(target: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for (rel, _) in payload::PAYLOAD {
        let Some(parent) = Path::new(rel).parent() else {
            continue;
        };
        if parent.as_os_str().is_empty() {
            continue;
        }
        let dir = target.join(parent);
        if dir.is_dir() && !candidates.iter().any(|c| c == &dir) {
            candidates.push(dir);
        }
    }
    candidates.sort_by_key(|d| {
        d.strip_prefix(target)
            .map(|r| r.components().count())
            .unwrap_or(0)
    });
    candidates.pop()
}

fn test_untrusted_manager_request() -> String {
    let pipe_name = brand::system_manager_pipe();
    match fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&pipe_name)
    {
        Ok(mut pipe) => {
            if pipe.write_all(b"PING\n").and_then(|()| pipe.flush()).is_err() {
                return "Could not send the test request to the system manager.".to_string();
            }
            let mut buf = [0u8; 128];
            let n = pipe.read(&mut buf).unwrap_or(0);
            let reply = String::from_utf8_lossy(&buf[..n]).trim().to_string();
            format!(
                "The system manager answered \"{}\". An untrusted caller must be refused, and Guard should show the security alert.",
                if reply.is_empty() { "no reply" } else { &reply }
            )
        }
        Err(e) => format!(
            "Could not open {pipe_name}: {e}. Turn on \"Use the Titanium system manager\" in Guard first."
        ),
    }
}

/// Run as a small helper process started by the threat-action test. It sends
/// the untrusted SYSTEM manager request, then waits so Guard can identify it
/// and the user can press Terminate program or Quarantine program on the alert.
fn run_threat_agent() -> ! {
    let _ = test_untrusted_manager_request();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(180) {
        std::thread::sleep(Duration::from_millis(250));
    }
    std::process::exit(0);
}

/// Copy tamper.exe to a temporary helper file and start it in the background.
/// The main tamper.exe stays open, and Terminate or Quarantine acts on the copy.
fn spawn_threat_helper() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot find tamper.exe: {e}"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join("TitaniumTamperThreat");
    fs::create_dir_all(&dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    let helper = dir.join(format!("tamper-threat-{}-{stamp}.exe", std::process::id()));
    fs::copy(&exe, &helper)
        .map_err(|e| format!("cannot copy the helper to {}: {e}", helper.display()))?;
    let mut cmd = Command::new(&helper);
    cmd.arg("--threat-agent");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn()
        .map_err(|e| format!("cannot start the helper {}: {e}", helper.display()))?;
    Ok(helper)
}

struct TamperApp {
    target_index: usize,
    targets: Vec<(String, PathBuf)>,
    pending: Option<Pending>,
    status: String,
    status_color: Color32,
    file_report: String,
    file_ok: bool,
    guard_running: bool,
    log: Vec<String>,
}

impl TamperApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(36, 56, 80);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(36, 56, 80);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, ACCENT);
        visuals.widgets.active.bg_fill = Color32::from_rgb(30, 62, 92);
        visuals.widgets.active.weak_bg_fill = Color32::from_rgb(30, 62, 92);
        visuals.selection.bg_fill = Color32::from_rgb(30, 62, 92);
        cc.egui_ctx.set_visuals(visuals);

        let target_list = targets();
        let mut app = Self {
            target_index: 0,
            targets: target_list,
            pending: None,
            status: "Choose a test. Every file change is restored automatically.".to_string(),
            status_color: MUTED,
            file_report: "Press Check files now to compare the folder.".to_string(),
            file_ok: true,
            guard_running: guard_running(),
            log: Vec::new(),
        };
        app.refresh_check();
        app
    }

    fn target(&self) -> Option<PathBuf> {
        self.targets.get(self.target_index).map(|(_, d)| d.clone())
    }

    fn refresh_targets(&mut self) {
        let old = self.target();
        self.targets = targets();
        self.target_index = old
            .and_then(|old| self.targets.iter().position(|(_, d)| brand::same_dir(d, &old)))
            .unwrap_or(0);
    }

    fn refresh_check(&mut self) {
        self.guard_running = guard_running();
        self.refresh_targets();
        if let Some(target) = self.target() {
            let check = payload::integrity_check(&target);
            self.file_ok = check.clean();
            self.file_report = if check.clean() {
                format!(
                    "Clean: {} files and {} folders match the expected hashes and layout.",
                    check.checked_files, check.checked_dirs
                )
            } else {
                check.describe()
            };
        } else {
            self.file_ok = false;
            self.file_report = "No Guard install folder was found. Install Guard first.".to_string();
        }
    }

    fn note(&mut self, text: impl Into<String>, color: Color32) {
        let text = text.into();
        self.status = text.clone();
        self.status_color = color;
        self.log.insert(0, text);
        self.log.truncate(12);
    }

    fn restore_now(&mut self) {
        if let Some(pending) = self.pending.take() {
            pending.restore();
            self.note(format!("Restored: {}.", pending.label), OK);
            self.refresh_check();
        }
    }

    fn apply_test<F>(&mut self, label: &str, actions: Vec<RestoreAction>, change: F)
    where
        F: FnOnce() -> Result<(), String>,
    {
        if self.pending.is_some() {
            self.note(
                "Restore the current test first, or wait for the 45 second timer.",
                DANGER,
            );
            return;
        }
        if self.target().is_none() {
            self.note("Install Guard first. No install folder was found.", DANGER);
            return;
        }
        match change() {
            Ok(()) => {
                let flag = write_check_flag();
                self.pending = Some(Pending {
                    label: label.to_string(),
                    actions,
                    at: Instant::now(),
                });
                let wait = if self.guard_running {
                    "Guard should show its full-screen security alert and play the sound within a few seconds."
                } else {
                    "Guard is not running. Start it, and the startup check will show the alert."
                };
                let text = match flag {
                    Ok(()) => format!("Test applied: {label}. {wait}"),
                    Err(e) => format!("Test applied: {label}, but {e}."),
                };
                self.note(text, ACCENT);
            }
            Err(e) => {
                let text = format!(
                    "The change was denied: {e}. That is the protection working for this account."
                );
                self.note(text, OK);
            }
        }
    }

    fn test_modify_file(&mut self) {
        let Some(target) = self.target() else { return };
        let Some((rel, original)) = test_file_in(&target) else {
            self.note(
                "No installed Guard file was found to change. Install Guard first.",
                DANGER,
            );
            return;
        };
        let path = target.join(rel);
        let backup = path.clone();
        self.apply_test(
            &format!("changed file {rel}"),
            vec![RestoreAction::RestoreFile {
                path: backup,
                bytes: original,
            }],
            || {
                fs::write(&path, b"TITANIUM TAMPER TEST - changed by tamper.exe\n")
                    .map_err(|e| format!("Windows denied writing {}: {e}", path.display()))
            },
        );
    }

    fn test_missing_file(&mut self) {
        let Some(target) = self.target() else { return };
        let Some((rel, original)) = test_file_in(&target) else {
            self.note(
                "No installed Guard file was found to remove. Install Guard first.",
                DANGER,
            );
            return;
        };
        let path = target.join(rel);
        let backup = path.clone();
        self.apply_test(
            &format!("missing file {rel}"),
            vec![RestoreAction::RestoreFile {
                path: backup,
                bytes: original,
            }],
            || {
                fs::remove_file(&path)
                    .map_err(|e| format!("Windows denied removing {}: {e}", path.display()))
            },
        );
    }

    fn test_rename_file(&mut self) {
        let Some(target) = self.target() else { return };
        let Some((rel, original)) = test_file_in(&target) else {
            self.note(
                "No installed Guard file was found to rename. Install Guard first.",
                DANGER,
            );
            return;
        };
        let path = target.join(rel);
        let renamed_name = format!("{rel}.tamper-test");
        let renamed = target.join(&renamed_name);
        let backup = path.clone();
        self.apply_test(
            &format!("renamed file {rel}"),
            vec![
                RestoreAction::RemoveFile(renamed.clone()),
                RestoreAction::RestoreFile {
                    path: backup,
                    bytes: original,
                },
            ],
            || {
                fs::rename(&path, &renamed)
                    .map_err(|e| format!("Windows denied renaming {}: {e}", path.display()))
            },
        );
    }

    fn test_extra_file(&mut self) {
        let Some(target) = self.target() else { return };
        let folder = target.join("assets");
        let path = if folder.is_dir() {
            folder.join("tamper-test-extra.txt")
        } else {
            target.join("tamper-test-extra.txt")
        };
        let remove = path.clone();
        self.apply_test(
            "added an extra file",
            vec![RestoreAction::RemoveFile(remove)],
            || {
                fs::write(&path, b"unexpected file made by tamper.exe\n")
                    .map_err(|e| format!("Windows denied writing {}: {e}", path.display()))
            },
        );
    }

    fn test_extra_folder(&mut self) {
        let Some(target) = self.target() else { return };
        for name in ["TamperTestExtraFolder", "assets\\TamperTestExtraFolder"] {
            let path = target.join(name);
            if path.exists() {
                let _ = fs::remove_dir_all(&path);
            }
        }
        let path = target.join("TamperTestExtraFolder");
        let remove = path.clone();
        self.apply_test(
            "added an extra folder",
            vec![RestoreAction::RemoveDir(remove)],
            || {
                fs::create_dir_all(&path)
                    .map_err(|e| format!("Windows denied creating {}: {e}", path.display()))
            },
        );
    }

    fn test_rename_folder(&mut self) {
        let Some(target) = self.target() else { return };
        let Some(folder) = test_folder_in(&target) else {
            self.note("No installed Guard folder was found to rename. Install Guard first.", DANGER);
            return;
        };
        let name = folder
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "folder".to_string());
        let renamed = folder.with_file_name(format!("{name}.tamper-test"));
        let original = folder.clone();
        let from = renamed.clone();
        self.apply_test(
            &format!("renamed folder {name}"),
            vec![RestoreAction::Rename {
                from,
                to: original,
            }],
            || {
                fs::rename(&folder, &renamed)
                    .map_err(|e| format!("Windows denied renaming {}: {e}", folder.display()))
            },
        );
    }

    fn test_multiple_changes(&mut self) {
        let Some(target) = self.target() else { return };
        let files: Vec<(&'static str, Vec<u8>)> = payload::PAYLOAD
            .iter()
            .filter_map(|(rel, _)| {
                let path = target.join(rel);
                if path.is_file() {
                    fs::read(&path).ok().map(|bytes| (*rel, bytes))
                } else {
                    None
                }
            })
            .take(2)
            .collect();
        if files.len() < 2 {
            self.note("Two installed Guard files are needed for this test. Install Guard first.", DANGER);
            return;
        }
        let (rel1, orig1) = files[0].clone();
        let (rel2, orig2) = files[1].clone();
        let path1 = target.join(rel1);
        let path2 = target.join(rel2);
        let assets = target.join("assets");
        let extra = if assets.is_dir() {
            assets.join("tamper-test-extra-multi.txt")
        } else {
            target.join("tamper-test-extra-multi.txt")
        };
        let actions = vec![
            RestoreAction::RestoreFile {
                path: path1.clone(),
                bytes: orig1.clone(),
            },
            RestoreAction::RestoreFile {
                path: path2.clone(),
                bytes: orig2.clone(),
            },
            RestoreAction::RemoveFile(extra.clone()),
        ];
        self.apply_test(
            &format!("changed {rel1} and {rel2} and added an extra file"),
            actions,
            || {
                fs::write(&path1, b"TITANIUM TAMPER TEST - changed by tamper.exe\n")
                    .map_err(|e| format!("Windows denied writing {}: {e}", path1.display()))?;
                if let Err(e) = fs::write(&path2, b"TITANIUM TAMPER TEST - changed by tamper.exe\n") {
                    let _ = fs::write(&path1, &orig1);
                    return Err(format!("Windows denied writing {}: {e}", path2.display()));
                }
                if let Err(e) = fs::write(&extra, b"unexpected file made by tamper.exe\n") {
                    let _ = fs::write(&path1, &orig1);
                    let _ = fs::write(&path2, &orig2);
                    return Err(format!("Windows denied writing {}: {e}", extra.display()));
                }
                Ok(())
            },
        );
    }

    fn test_manager_pipe(&mut self) {
        let reply = test_untrusted_manager_request();
        let color = if reply.contains("ERR DENIED") || reply.contains("refused") {
            ACCENT
        } else {
            DANGER
        };
        self.note(reply, color);
    }

    fn test_threat_actions(&mut self) {
        match spawn_threat_helper() {
            Ok(helper) => {
                let name = helper
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "helper.exe".to_string());
                self.note(
                    format!(
                        "Started safe helper {name} in the temp folder. It sent an untrusted request to the SYSTEM manager. Guard should show a security alert with Terminate program and Quarantine program enabled for that helper. This tamper.exe stays open. If no alert appears, turn on the Titanium system manager in Guard first."
                    ),
                    ACCENT,
                );
            }
            Err(e) => self.note(format!("Could not start the action helper: {e}"), DANGER),
        }
    }
}

impl Drop for TamperApp {
    fn drop(&mut self) {
        if let Some(pending) = self.pending.take() {
            pending.restore();
        }
    }
}

impl eframe::App for TamperApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(pending) = &self.pending {
            if pending.at.elapsed() >= RESTORE_AFTER {
                self.restore_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(24.0, 20.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(RichText::new("Titanium Tamper Test").size(27.0).strong());
                    ui.label(RichText::new(format!(
                        "A one-time test tool for the {} security features. Version {}.",
                        brand::NAME,
                        env!("CARGO_PKG_VERSION")
                    )).color(MUTED));
                    ui.add_space(10.0);

                    card(ui, "MODE AND TARGET", |ui| {
                        let admin = is_elevated();
                        ui.label(
                            RichText::new(if admin {
                                "Running as Administrator"
                            } else {
                                "Running as a standard user (not administrator)"
                            })
                            .strong()
                            .color(if admin { ACCENT } else { OK }),
                        );
                        ui.label(gray(
                            "An administrator can change Program Files, so Guard must detect the change. A standard user must be denied writing to Program Files.",
                        ));
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(!admin, egui::Button::new("Restart as Administrator").rounding(5.0))
                                .clicked()
                            {
                                match relaunch_as_admin() {
                                    Ok(()) => {
                                        self.note("Opened the administrator copy. This window will close.", MUTED);
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                    Err(e) => self.note(e, DANGER),
                                }
                            }
                            if ui
                                .add_enabled(admin, egui::Button::new("Open a standard-user copy").rounding(5.0))
                                .clicked()
                            {
                                match open_as_standard_user() {
                                    Ok(()) => self.note(
                                        "Asked Explorer to open a copy without administrator rights.",
                                        MUTED,
                                    ),
                                    Err(e) => self.note(e, DANGER),
                                }
                            }
                            if ui.button("Refresh status").clicked() {
                                self.refresh_check();
                                self.note("Status and file check refreshed.", MUTED);
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(if self.guard_running {
                                "Guard is running."
                            } else {
                                "Guard is not running."
                            })
                            .color(if self.guard_running { OK } else { DANGER }),
                        );
                        ui.add_space(4.0);
                        let target_list = self.targets.clone();
                        for (i, (label, dir)) in target_list.iter().enumerate() {
                            if ui
                                .radio_value(&mut self.target_index, i, format!("{label}: {}", dir.display()))
                                .changed()
                            {
                                self.refresh_check();
                            }
                        }
                        if self.targets.is_empty() {
                            ui.label(RichText::new("No Guard install folder was found. Install Guard first.").color(DANGER));
                        }
                    });

                    ui.add_space(10.0);

                    card(ui, "TEST OPTIONS", |ui| {
                        ui.label(gray(
                            "These tests ask Guard to check now. Guard should show its security alert and play the warning sound. Every change is restored after 45 seconds, on Restore now, or when this window closes.",
                        ));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            let busy = self.pending.is_some();
                            if ui.add_enabled(!busy, egui::Button::new("Test modify a Guard file").rounding(5.0)).clicked() {
                                self.test_modify_file();
                            }
                            if ui.add_enabled(!busy, egui::Button::new("Test missing file").rounding(5.0)).clicked() {
                                self.test_missing_file();
                            }
                            if ui.add_enabled(!busy, egui::Button::new("Test renamed file").rounding(5.0)).clicked() {
                                self.test_rename_file();
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            let busy = self.pending.is_some();
                            if ui.add_enabled(!busy, egui::Button::new("Test renamed folder").rounding(5.0)).clicked() {
                                self.test_rename_folder();
                            }
                            if ui.add_enabled(!busy, egui::Button::new("Test several changes at once").rounding(5.0)).clicked() {
                                self.test_multiple_changes();
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            let busy = self.pending.is_some();
                            if ui.add_enabled(!busy, egui::Button::new("Test extra file").rounding(5.0)).clicked() {
                                self.test_extra_file();
                            }
                            if ui.add_enabled(!busy, egui::Button::new("Test extra folder").rounding(5.0)).clicked() {
                                self.test_extra_folder();
                            }
                            if ui.button("Test untrusted SYSTEM request").clicked() {
                                self.test_manager_pipe();
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Test terminate / quarantine actions").clicked() {
                                self.test_threat_actions();
                            }
                        });
                        if let Some(pending) = &self.pending {
                            let left = RESTORE_AFTER
                                .saturating_sub(pending.at.elapsed())
                                .as_secs();
                            ui.add_space(5.0);
                            ui.label(
                                RichText::new(format!(
                                    "Change is live: {}. Restores in about {left} seconds.",
                                    pending.label
                                ))
                                .color(DANGER)
                                .strong(),
                            );
                            if ui.button("Restore now").clicked() {
                                self.restore_now();
                            }
                        }
                    });

                    ui.add_space(10.0);

                    card(ui, "FILE AND FOLDER CHECK", |ui| {
                        ui.label(
                            RichText::new(if self.file_ok {
                                "Files match this build."
                            } else {
                                "Files or folder structure changed."
                            })
                            .color(if self.file_ok { OK } else { DANGER })
                            .strong(),
                        );
                        ui.label(RichText::new(&self.file_report).color(MUTED));
                        if ui.button("Check files now").clicked() {
                            self.refresh_check();
                            self.note("File and folder check finished.", MUTED);
                        }
                        ui.label(gray(
                            "The check hashes every shipped file with SHA-256 and checks names, folders and structure. tamper.exe is safe: it only changes payload files and restores them.",
                        ));
                    });

                    ui.add_space(10.0);

                    card(ui, "STATUS", |ui| {
                        ui.label(RichText::new(&self.status).color(self.status_color).strong());
                        if !self.log.is_empty() {
                            ui.separator();
                            for line in &self.log {
                                ui.label(RichText::new(line).size(12.0).color(MUTED));
                            }
                        }
                    });
                });
            });
    }
}

fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(CARD)
        .rounding(8.0)
        .inner_margin(14.0)
        .stroke(egui::Stroke::new(1.0_f32, LINE))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(13.0).strong().color(ACCENT));
            ui.add_space(4.0);
            add(ui);
        });
}

fn gray(text: &str) -> RichText {
    RichText::new(text).size(12.5).color(MUTED)
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--threat-agent") {
        run_threat_agent();
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 860.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Titanium Tamper Test",
        options,
        Box::new(|cc| Ok(Box::new(TamperApp::new(cc)))),
    )
}
