//! Titanium: the app manager for the Titanium Apps suite.
//!
//! It lists every Titanium app, installs or removes the ones the user wants,
//! opens them and checks GitHub for updates to each app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

#[path = "../github_public.rs"]
mod github_public;

#[path = "../shell.rs"]
mod shell;

use eframe::egui::{self, Color32, RichText, Stroke};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

// The same Blue theme as Titanium Guard.
const BG: Color32 = Color32::from_rgb(13, 24, 38);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const OK: Color32 = Color32::from_rgb(74, 222, 128);
const RED: Color32 = Color32::from_rgb(248, 113, 113);
const SELECTED: Color32 = Color32::from_rgb(27, 45, 68);
const INK: Color32 = Color32::from_rgb(12, 18, 28);

#[derive(Clone, Copy)]
struct AppDef {
    id: &'static str,
    name: &'static str,
    dir: Option<&'static str>,
    exe: &'static str,
    assets: &'static [&'static str],
    description: &'static str,
    shortcut: Option<&'static str>,
}

const APPS: &[AppDef] = &[
    AppDef {
        id: "guard",
        name: "Titanium Guard",
        dir: None,
        exe: brand::EXE,
        assets: &["TitaniumGuard.exe", "PowerGuard.exe"],
        description: "Battery monitor, alarms and reminders.",
        shortcut: Some(brand::NAME),
    },
    AppDef {
        id: "notes",
        name: "Titanium Notes",
        dir: Some(brand::NOTES_DIR),
        exe: brand::NOTES_EXE,
        assets: &["TitaniumNotes.exe", "Titanium Notes.exe"],
        description: "A tabbed notepad with themes, fonts and text wrap.",
        shortcut: Some(brand::NOTES_DIR),
    },
    AppDef {
        id: "calculator",
        name: "Titanium Calculator",
        dir: Some(brand::CALCULATOR_DIR),
        exe: brand::CALCULATOR_EXE,
        assets: &["TitaniumCalculator.exe", "Titanium Calculator.exe"],
        description: "A scientific-style calculator with history.",
        shortcut: Some(brand::CALCULATOR_DIR),
    },
    AppDef {
        id: "player",
        name: "Titanium Player",
        dir: Some(brand::PLAYER_DIR),
        exe: brand::PLAYER_EXE,
        assets: &["TitaniumPlayer.exe", "Titanium Player.exe"],
        description: "Plays music and opens video files in a playlist.",
        shortcut: Some(brand::PLAYER_DIR),
    },
    AppDef {
        id: "photos",
        name: "Titanium Photos",
        dir: Some(brand::PHOTOS_DIR),
        exe: brand::PHOTOS_EXE,
        assets: &["TitaniumPhotos.exe", "Titanium Photos.exe"],
        description: "Views photos, JPG, PNG, SVG, GIF and more.",
        shortcut: Some(brand::PHOTOS_DIR),
    },
    AppDef {
        id: "pack",
        name: "Titanium Pack",
        dir: Some(brand::PACK_DIR),
        exe: brand::PACK_EXE,
        assets: &["TitaniumPack.exe", "Titanium Pack.exe"],
        description: "Extracts and creates ZIP, TAR, GZIP and BZIP2 archives, with ZIP passwords.",
        shortcut: Some(brand::PACK_DIR),
    },
];

fn suite_dir() -> PathBuf {
    brand::install_dir()
}

fn app_path(app: &AppDef) -> PathBuf {
    match app.dir {
        Some(dir) => suite_dir().join(dir).join(app.exe),
        None => suite_dir().join(app.exe),
    }
}

fn is_installed(app: &AppDef) -> bool {
    app_path(app).is_file()
}

static MANAGER_AGENT_RUNNING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
fn manager_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn manager_system32(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(name)
}

#[cfg(windows)]
fn manager_log(line: &str) {
    use std::io::Write;
    let dir = brand::machine_data_root().join("logs");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("system-manager.log"))
    {
        let _ = writeln!(file, "{line}");
    }
}

/// Lock the machine data folder to SYSTEM and Administrators. A standard user
/// must not be able to replace the manager's staging files or marker.
#[cfg(windows)]
fn manager_lock_down(root: &Path) {
    let _ = fs::create_dir_all(root);
    let icacls = manager_system32("icacls.exe");
    let takeown = manager_system32("takeown.exe");
    let reset_ok = Command::new(&icacls)
        .arg(root)
        .args(["/reset", "/T", "/C"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !reset_ok {
        let _ = Command::new(&takeown)
            .arg("/F")
            .arg(root)
            .args(["/R", "/A", "/D", "Y"])
            .output();
        let _ = Command::new(&icacls)
            .arg(root)
            .args(["/reset", "/T", "/C"])
            .output();
    }
    // Keep the inheritance removal on the root only, so files still inherit
    // the fixed ACEs instead of ending up with an empty permission list.
    let _ = Command::new(&icacls)
        .arg(root)
        .args(["/inheritance:r", "/grant:r"])
        .arg("*S-1-5-18:(OI)(CI)F")
        .arg("*S-1-5-32-544:(OI)(CI)F")
        .arg("*S-1-5-32-545:(OI)(CI)RX")
        .output();
}

#[cfg(windows)]
fn manager_token_sid(token: windows_sys::Win32::Foundation::HANDLE) -> Option<String> {
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenUser};
    unsafe {
        let mut needed = 0u32;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut needed);
        if needed == 0 {
            return None;
        }
        let mut buf = vec![0u8; needed as usize];
        if GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr() as *mut c_void,
            needed,
            &mut needed,
        ) == 0
        {
            return None;
        }
        let sid = *(buf.as_ptr() as *const *mut c_void);
        let mut wide: *mut u16 = null_mut();
        if ConvertSidToStringSidW(sid, &mut wide) == 0 || wide.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *wide.add(len) != 0 {
            len += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(wide, len));
        LocalFree(wide as *mut c_void);
        Some(text)
    }
}

#[cfg(windows)]
fn manager_process_sid() -> Option<String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), 0x0008, &mut token) == 0 {
            return None;
        }
        let sid = manager_token_sid(token);
        CloseHandle(token);
        sid
    }
}

/// Start Titanium Guard as the signed-in user in their own desktop. This is the
/// only process the manager opens for the user, and it runs with the user's
/// own token and settings, already hidden in the tray.
#[cfg(windows)]
fn manager_launch_guard(session: u32, exe: &Path) -> Result<u32, String> {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
    use windows_sys::Win32::Security::{
        DuplicateTokenEx, SecurityImpersonation, TokenPrimary, TOKEN_ALL_ACCESS,
    };
    use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
    use windows_sys::Win32::System::RemoteDesktop::WTSQueryUserToken;
    use windows_sys::Win32::System::Threading::{
        CreateProcessAsUserW, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTUPINFOW,
    };
    unsafe {
        let mut user_token = null_mut();
        if WTSQueryUserToken(session, &mut user_token) == 0 {
            return Err(format!("no signed-in user token (error {})", GetLastError()));
        }
        let mut env: *mut c_void = null_mut();
        if CreateEnvironmentBlock(&mut env, user_token, 0) == 0 {
            let err = GetLastError();
            CloseHandle(user_token);
            return Err(format!("could not read the user environment (error {err})"));
        }
        let result = (|| -> Result<u32, String> {
            let mut primary = null_mut();
            if DuplicateTokenEx(
                user_token,
                TOKEN_ALL_ACCESS,
                null(),
                SecurityImpersonation,
                TokenPrimary,
                &mut primary,
            ) == 0
            {
                let err = GetLastError();
                return Err(format!("could not copy the user token (error {err})"));
            }
            let app = manager_wide(&exe.to_string_lossy());
            let command = format!("\"{}\" --background --managed", exe.display());
            let mut cmd = manager_wide(&command);
            let desktop = manager_wide("winsta0\\default");
            let current = exe
                .parent()
                .map(|dir| manager_wide(&dir.to_string_lossy()));
            let mut startup: STARTUPINFOW = zeroed();
            startup.cb = size_of::<STARTUPINFOW>() as u32;
            startup.lpDesktop = desktop.as_ptr() as *mut u16;
            let mut info: PROCESS_INFORMATION = zeroed();
            let created = CreateProcessAsUserW(
                primary,
                app.as_ptr(),
                cmd.as_mut_ptr(),
                null(),
                null(),
                0,
                CREATE_UNICODE_ENVIRONMENT,
                env as *const c_void,
                current.as_ref().map(|p| p.as_ptr()).unwrap_or(null()),
                &startup,
                &mut info,
            );
            if created == 0 {
                let err = GetLastError();
                CloseHandle(primary);
                return Err(format!("could not start Guard in session {session} (error {err})"));
            }
            let pid = info.dwProcessId;
            CloseHandle(info.hThread);
            CloseHandle(info.hProcess);
            CloseHandle(primary);
            Ok(pid)
        })();
        DestroyEnvironmentBlock(env as *const c_void);
        CloseHandle(user_token);
        result
    }
}

#[cfg(windows)]
fn manager_copy_agent_and_run() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let guard = brand::machine_install_dir().join(brand::EXE);
    if !guard.is_file() {
        return Err("Titanium Guard is not installed".to_string());
    }
    let agent_dir = brand::machine_data_root().join("Manager");
    fs::create_dir_all(&agent_dir).map_err(|e| format!("cannot make the agent folder: {e}"))?;
    manager_lock_down(&brand::machine_data_root());
    let agent = agent_dir.join("agent.exe");
    fs::copy(&guard, &agent).map_err(|e| format!("cannot copy the update agent: {e}"))?;
    let mut child = Command::new(&agent)
        .arg("--system-update-agent")
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| format!("cannot start the update agent: {e}"))?;
    thread::spawn(move || {
        let _ = child.wait();
        MANAGER_AGENT_RUNNING.store(false, std::sync::atomic::Ordering::SeqCst);
    });
    Ok(())
}

/// True only when the pipe client is the machine-installed Titanium Guard.
/// Another script or program cannot ask the SYSTEM manager to do anything.
#[cfg(windows)]
fn manager_caller_is_guard(pipe: windows_sys::Win32::Foundation::HANDLE) -> bool {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Pipes::GetNamedPipeClientProcessId;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW};
    unsafe {
        let mut pid = 0u32;
        if GetNamedPipeClientProcessId(pipe, &mut pid) == 0 || pid == 0 {
            return false;
        }
        let process = OpenProcess(0x1000, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return false;
        }
        let caller = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
        let guard = brand::machine_install_dir().join(brand::EXE);
        match (caller.canonicalize(), guard.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    }
}

/// The process id and start time of the pipe caller, so Guard can tell which
/// program made an untrusted request and close it only if it is still the same
/// process. The start time is a Windows FILETIME.
#[cfg(windows)]
fn manager_caller_info(pipe: windows_sys::Win32::Foundation::HANDLE) -> Option<(u32, Option<u64>)> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Pipes::GetNamedPipeClientProcessId;
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let mut pid = 0u32;
        if GetNamedPipeClientProcessId(pipe, &mut pid) == 0 || pid == 0 {
            return None;
        }
        let mut start = None;
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !process.is_null() {
            let mut created = FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            };
            let mut exited = FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            };
            let mut kernel = FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            };
            let mut user = FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            };
            if GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) != 0 {
                let ft = ((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64;
                if ft > 0 {
                    start = Some(ft);
                }
            }
            CloseHandle(process);
        }
        Some((pid, start))
    }
}

/// The fixed local pipe. Only PING and UPDATE are accepted, and only from the
/// machine-installed Titanium Guard. No paths, URLs, scripts or settings come
/// from the caller.
#[cfg(windows)]
fn manager_serve_pipe() {
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    use windows_sys::Win32::Storage::FileSystem::{
        FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };
    let pipe_name = manager_wide(&brand::system_manager_pipe());
    let sddl = manager_wide("D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;IU)");
    let mut sd: *mut c_void = null_mut();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1 as u32,
            &mut sd,
            null_mut(),
        )
    } != 0;
    if !ok {
        manager_log("manager: could not build the pipe security settings");
        return;
    }
    let mut sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    loop {
        let pipe = unsafe {
            CreateNamedPipeW(
                pipe_name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                1024,
                0,
                &mut sa,
            )
        };
        if pipe == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            thread::sleep(Duration::from_secs(1));
            continue;
        }
        let connected = unsafe { ConnectNamedPipe(pipe, null_mut()) } != 0
            || unsafe { GetLastError() } == 535;
        if !connected {
            unsafe { CloseHandle(pipe) };
            continue;
        }
        let mut buf = [0u8; 256];
        let mut got = 0u32;
        let read_ok = unsafe {
            ReadFile(
                pipe,
                buf.as_mut_ptr(),
                (buf.len() - 1) as u32,
                &mut got,
                null_mut(),
            )
        } != 0;
        let request = if read_ok {
            String::from_utf8_lossy(&buf[..got as usize]).trim().to_string()
        } else {
            String::new()
        };
        if !manager_caller_is_guard(pipe) {
            let line = match manager_caller_info(pipe) {
                Some((pid, Some(start))) => format!(
                    "manager: refused a request from an untrusted process (pid {pid}, start {start})"
                ),
                Some((pid, None)) => {
                    format!("manager: refused a request from an untrusted process (pid {pid})")
                }
                None => "manager: refused a request from an untrusted process".to_string(),
            };
            manager_log(&line);
            let bytes = b"ERR DENIED";
            let mut sent = 0u32;
            unsafe {
                WriteFile(pipe, bytes.as_ptr(), bytes.len() as u32, &mut sent, null_mut());
                FlushFileBuffers(pipe);
                DisconnectNamedPipe(pipe);
                CloseHandle(pipe);
            }
            continue;
        }
        let reply = match request.as_str() {
            r if r == brand::MANAGER_PING_REQUEST => {
                format!("{} {}", brand::MANAGER_PONG, VERSION)
            }
            r if r == brand::MANAGER_UPDATE_REQUEST => {
                if MANAGER_AGENT_RUNNING.swap(true, Ordering::SeqCst) {
                    "OK BUSY".to_string()
                } else {
                    match manager_copy_agent_and_run() {
                        Ok(()) => {
                            manager_log("manager: update request accepted");
                            "OK UPDATE".to_string()
                        }
                        Err(e) => {
                            MANAGER_AGENT_RUNNING.store(false, Ordering::SeqCst);
                            manager_log(&format!("manager: could not start the update agent: {e}"));
                            "ERR UPDATE".to_string()
                        }
                    }
                }
            }
            _ => "ERR UNKNOWN".to_string(),
        };
        let bytes = reply.as_bytes();
        let mut sent = 0u32;
        unsafe {
            WriteFile(
                pipe,
                bytes.as_ptr(),
                bytes.len() as u32,
                &mut sent,
                null_mut(),
            );
            FlushFileBuffers(pipe);
            DisconnectNamedPipe(pipe);
            CloseHandle(pipe);
        }
    }
}

#[cfg(windows)]
fn system_manager() {
    use std::collections::HashSet;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::RemoteDesktop::{WTSGetActiveConsoleSessionId, WTSQueryUserToken};
    if manager_process_sid().as_deref() != Some("S-1-5-18") {
        manager_log("manager stopped: this mode must run as SYSTEM");
        return;
    }
    let expected = brand::machine_install_dir().join(brand::MANAGER_EXE);
    let current = std::env::current_exe().ok();
    let trusted = match (expected.canonicalize(), current.and_then(|p| p.canonicalize().ok())) {
        (Ok(a), Some(b)) => a == b && a.is_file(),
        _ => false,
    };
    if !trusted {
        manager_log("manager stopped: it must run from the machine-wide install folder");
        return;
    }
    manager_lock_down(&brand::machine_data_root());
    // Also repair the install folder ACL in case an older build granted a
    // standard user Modify access there.
    manager_lock_down(&brand::machine_install_dir());
    let marker = brand::machine_data_root().join("system-task.txt");
    if !marker.is_file() {
        let _ = fs::write(&marker, "1");
    }
    manager_log("manager started");
    thread::spawn(manager_serve_pipe);
    let guard = brand::machine_install_dir().join(brand::EXE);
    let mut launched: HashSet<String> = HashSet::new();
    loop {
        if !marker.is_file() {
            manager_log("manager stopped: the system task was turned off");
            return;
        }
        let session = unsafe { WTSGetActiveConsoleSessionId() };
        if session == u32::MAX || session == 0 {
            launched.clear();
            thread::sleep(Duration::from_secs(1));
            continue;
        }
        let mut token = null_mut();
        if unsafe { WTSQueryUserToken(session, &mut token) } == 0 || token.is_null() {
            launched.clear();
            thread::sleep(Duration::from_secs(1));
            continue;
        }
        let sid = manager_token_sid(token);
        unsafe { CloseHandle(token) };
        let Some(sid) = sid else {
            thread::sleep(Duration::from_secs(1));
            continue;
        };
        let key = format!("{session}:{sid}");
        if !launched.contains(&key) {
            thread::sleep(Duration::from_millis(1500));
            match manager_launch_guard(session, &guard) {
                Ok(pid) => {
                    launched.insert(key);
                    manager_log(&format!(
                        "started {} as the signed-in user in session {session} (pid {pid})",
                        brand::NAME
                    ));
                }
                Err(e) => {
                    manager_log(&format!("could not start Guard: {e}"));
                    thread::sleep(Duration::from_secs(5));
                }
            }
        }
        thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(not(windows))]
fn system_manager() {}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--system-manager") {
        system_manager();
        return Ok(());
    }
    // Check for updates as the manager opens, unless started with --no-check.
    let auto_check = !std::env::args().any(|a| a == "--no-check");
    let title = "Titanium".to_string();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([720.0, 780.0])
        .with_min_inner_size([600.0, 560.0]);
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
            Ok(Box::new(ManagerApp::new(cc.egui_ctx.clone(), auto_check)))
        }),
    )
}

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
    Some(ctx.load_texture("titanium-icon", image, egui::TextureOptions::LINEAR))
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
        egui::FontData::from_static(include_bytes!(
            "../../payload/fonts/Ubuntu-Light.ttf"
        )),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "ubuntu-light".to_owned());
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.button_padding = egui::vec2(12.0, 7.0);
    });
}

fn accent_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(13.0).strong().color(INK))
        .fill(ACCENT)
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(88.0, 32.0))
}

fn normal_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(12.5))
        .fill(CONTROL)
        .stroke(Stroke::new(1.0_f32, LINE))
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(76.0, 32.0))
}

fn danger_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(12.5).strong().color(Color32::WHITE))
        .fill(Color32::from_rgb(127, 29, 29))
        .stroke(Stroke::new(1.0_f32, RED))
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(76.0, 32.0))
}

fn badge(ui: &mut egui::Ui, text: &str, colour: Color32) {
    egui::Frame::none()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, colour))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(8.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(colour));
        });
}

#[derive(Clone)]
struct Asset {
    name: String,
    url: String,
}

struct ReleaseInfo {
    tag: String,
    assets: Vec<Asset>,
}

/// Numeric version parts plus an optional pre-release label such as beta.1.
fn parse_version(text: &str) -> (Vec<u64>, Option<(String, u64)>) {
    let clean = text.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.splitn(2, '-');
    let base = parts.next().unwrap_or(clean);
    let nums = base
        .split('.')
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect();
    let pre = parts.next().map(|p| {
        let mut it = p.split('.');
        let label = it.next().unwrap_or("").to_ascii_lowercase();
        let n = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        (label, n)
    });
    (nums, pre)
}

fn is_newer(remote: &str, local: &str) -> bool {
    let (rn, rp) = parse_version(remote);
    let (ln, lp) = parse_version(local);
    for i in 0..rn.len().max(ln.len()) {
        let a = rn.get(i).copied().unwrap_or(0);
        let b = ln.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    match (rp, lp) {
        (None, Some(_)) => true,
        (Some(_), None) => false,
        (None, None) => false,
        (Some((rl, rnum)), Some((ll, lnum))) => rl > ll || (rl == ll && rnum > lnum),
    }
}

fn fetch_latest() -> Result<ReleaseInfo, String> {
    let ua = format!("{}-manager", brand::NAME);
    let token = std::env::var("GITHUB_TOKEN").ok();
    let allow_beta = VERSION.contains('-');
    let tags = github_public::tags_for_channel(brand::REPO, allow_beta, &ua, token.as_deref())?;
    let mut best: Option<String> = None;
    for tag in tags {
        if !allow_beta && tag.trim_start_matches(['v', 'V']).contains('-') {
            continue;
        }
        if best.as_ref().map_or(true, |current| is_newer(&tag, current)) {
            best = Some(tag);
        }
    }
    let tag = best.ok_or_else(|| "GitHub has no published release.".to_string())?;
    let release = github_public::release_for_tag(brand::REPO, &tag, &ua, token.as_deref())?;
    Ok(ReleaseInfo {
        tag,
        assets: release
            .assets
            .into_iter()
            .map(|a| Asset {
                name: a.name,
                url: a.url,
            })
            .collect(),
    })
}

fn download_asset(asset: &Asset, dest: &Path) -> Result<(), String> {
    use std::io::Read;
    let resp = ureq::get(&asset.url)
        .set("User-Agent", &format!("{}-manager", brand::NAME))
        .set("Accept", "application/octet-stream")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(c, _) => format!("GitHub returned HTTP {c}."),
            ureq::Error::Transport(t) => format!("Network error: {t}"),
        })?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("transfer interrupted: {e}"))?;
    if bytes.len() < 100_000 || !bytes.starts_with(b"MZ") {
        return Err("the downloaded file is not a Windows program".to_string());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    fs::write(dest, &bytes).map_err(|e| format!("cannot write {}: {e}", dest.display()))
}

fn user_shortcut(app_name: &str) -> PathBuf {
    brand::roaming()
        .join(r"Microsoft\Windows\Start Menu\Programs")
        .join(brand::SUITE)
        .join(format!("{app_name}.lnk"))
}

fn remember_version(dir: &Path) -> Result<(), String> {
    fs::write(dir.join("version.txt"), VERSION)
        .map_err(|e| format!("cannot write the version file: {e}"))
}

fn release_asset_for<'a>(release: &'a ReleaseInfo, app: &AppDef) -> Option<&'a Asset> {
    release.assets.iter().find(|a| {
        app.assets
            .iter()
            .any(|want| a.name.eq_ignore_ascii_case(want) || github_public::same_asset(&a.name, want))
    })
}

fn install_with_release(app: &AppDef, release: &ReleaseInfo) -> Result<String, String> {
    let asset = release_asset_for(release, app)
        .ok_or_else(|| format!("release {} has no {} file", release.tag, app.assets[0]))?;
    let dest = app_path(app);
    if app.id != "guard" {
        let _ = Command::new("taskkill.exe")
            .args(["/IM", app.exe, "/F"])
            .status();
    }
    download_asset(asset, &dest).map_err(|e| {
        if app.id == "guard" {
            format!("{e}. Close {} and try again.", app.name)
        } else {
            e
        }
    })?;
    if let Some(dir) = dest.parent() {
        let _ = remember_version(dir);
    }
    if let Some(name) = app.shortcut {
        let _ = shell::create_shortcut(&user_shortcut(name), &dest);
    }
    shell::refresh_icons();
    Ok(format!(
        "{} is installed from {} (v{}).",
        app.name,
        release.tag,
        VERSION
    ))
}

fn install_or_update(app: &AppDef) -> Result<String, String> {
    let release = fetch_latest()?;
    install_with_release(app, &release)
}

fn check_updates() -> Result<(String, String), String> {
    let release = fetch_latest()?;
    let tag = release.tag.clone();
    let newer = is_newer(&release.tag, VERSION);
    let mut installed_count = 0;
    for app in APPS {
        if is_installed(app) {
            installed_count += 1;
        }
    }
    if newer {
        Ok((
            format!(
                "Update {} is available. Press Update on an app, or select installed apps and press Update selected.",
                tag
            ),
            tag,
        ))
    } else if installed_count == 0 {
        Ok((
            format!("Latest release is {tag}. No apps are installed yet."),
            tag,
        ))
    } else {
        Ok((
            format!("All installed apps are up to date (v{VERSION})."),
            tag,
        ))
    }
}

#[derive(Clone, Copy)]
enum BatchOp {
    Install(AppDef),
    Uninstall(AppDef),
}

impl BatchOp {
    fn app(self) -> AppDef {
        match self {
            BatchOp::Install(app) | BatchOp::Uninstall(app) => app,
        }
    }
}

fn run_batch(
    ops: Vec<BatchOp>,
    tx: &mpsc::Sender<Msg>,
    ctx: &egui::Context,
) -> Result<String, String> {
    let needs_release = ops.iter().any(|op| matches!(op, BatchOp::Install(_)));
    let release = if needs_release {
        let release = fetch_latest()?;
        let _ = tx.send(Msg::Latest(release.tag.clone()));
        Some(release)
    } else {
        None
    };
    let total = ops.len();
    let mut done = 0usize;
    let mut failed: Vec<String> = Vec::new();
    for (index, op) in ops.iter().enumerate() {
        let app = op.app();
        let verb = match op {
            BatchOp::Install(_) => "Installing",
            BatchOp::Uninstall(_) => "Removing",
        };
        let _ = tx.send(Msg::Status(format!(
            "{verb} {} ({}/{})...",
            app.name,
            index + 1,
            total
        )));
        ctx.request_repaint();
        let result = match op {
            BatchOp::Install(app) => match release.as_ref() {
                Some(release) => install_with_release(app, release),
                None => Err("No release was loaded.".to_string()),
            },
            BatchOp::Uninstall(app) => uninstall_app(app),
        };
        match result {
            Ok(_) => done += 1,
            Err(e) => failed.push(format!("{}: {e}", app.name)),
        }
    }
    if failed.is_empty() {
        Ok(format!("Finished {done} of {total} selected app actions."))
    } else if done == 0 {
        Err(failed.join("; "))
    } else {
        Ok(format!(
            "Finished {done} of {total}. Some failed: {}",
            failed.join("; ")
        ))
    }
}

enum Msg {
    Status(String),
    Latest(String),
    Done(Result<String, String>),
}

enum Job {
    Check,
    Install(AppDef),
    Uninstall(AppDef),
    Open(AppDef),
    Batch(Vec<BatchOp>),
}

struct ManagerApp {
    status: String,
    status_error: bool,
    busy: bool,
    rx: Option<Receiver<Msg>>,
    icon: Option<egui::TextureHandle>,
    ctx: egui::Context,
    auto_check: bool,
    selected: Vec<bool>,
    filter: String,
    latest: Option<String>,
}

impl ManagerApp {
    fn new(ctx: egui::Context, auto_check: bool) -> Self {
        let icon = icon_texture(&ctx);
        Self {
            status: format!("Titanium app manager - v{VERSION}"),
            status_error: false,
            busy: false,
            rx: None,
            icon,
            ctx,
            auto_check,
            selected: vec![false; APPS.len()],
            filter: String::new(),
            latest: None,
        }
    }

    fn start(&mut self, job: Job) {
        if self.busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.busy = true;
        self.status_error = false;
        let ctx = self.ctx.clone();
        self.status = match &job {
            Job::Check => "Checking GitHub for updates...".to_string(),
            Job::Install(app) => format!("Installing {}...", app.name),
            Job::Uninstall(app) => format!("Removing {}...", app.name),
            Job::Open(app) => format!("Opening {}...", app.name),
            Job::Batch(ops) => format!("Working on {} selected app actions...", ops.len()),
        };
        thread::spawn(move || {
            let result = match job {
                Job::Check => match check_updates() {
                    Ok((message, tag)) => {
                        let _ = tx.send(Msg::Latest(tag));
                        Ok(message)
                    }
                    Err(e) => Err(e),
                },
                Job::Install(app) => {
                    let _ = tx.send(Msg::Status(format!("Downloading {}...", app.name)));
                    ctx.request_repaint();
                    install_or_update(&app)
                }
                Job::Uninstall(app) => uninstall_app(&app),
                Job::Open(app) => open_app(&app),
                Job::Batch(ops) => run_batch(ops, &tx, &ctx),
            };
            let _ = tx.send(Msg::Done(result));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        let mut finished = None;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    Msg::Status(text) => {
                        self.status = text;
                        self.status_error = false;
                    }
                    Msg::Latest(tag) => self.latest = Some(tag),
                    Msg::Done(result) => finished = Some(result),
                }
            }
        }
        if let Some(result) = finished {
            self.rx = None;
            self.busy = false;
            self.status_error = result.is_err();
            self.status = match result {
                Ok(text) => text,
                Err(e) => format!("Could not finish: {e}"),
            };
        }
    }
}

fn open_app(app: &AppDef) -> Result<String, String> {
    let exe = app_path(app);
    if !exe.is_file() {
        return Err(format!("{} is not installed.", app.name));
    }
    Command::new(&exe)
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", app.name))?;
    Ok(format!("Opened {}.", app.name))
}

fn uninstall_app(app: &AppDef) -> Result<String, String> {
    if app.id == "guard" {
        let uninstaller = suite_dir().join("uninstaller.exe");
        if !uninstaller.is_file() {
            return Err("The uninstaller is not installed.".to_string());
        }
        Command::new(&uninstaller)
            .spawn()
            .map_err(|e| format!("cannot start the uninstaller: {e}"))?;
        return Ok("The uninstaller is open. Follow its window to remove the suite.".to_string());
    }
    let _ = Command::new("taskkill.exe")
        .args(["/IM", app.exe, "/F"])
        .status();
    if let Some(name) = app.shortcut {
        let _ = fs::remove_file(user_shortcut(name));
    }
    let folder = match app.dir {
        Some(dir) => suite_dir().join(dir),
        None => app_path(app),
    };
    if folder.is_dir() {
        fs::remove_dir_all(&folder)
            .map_err(|e| format!("cannot remove {}: {e}", folder.display()))?;
    } else if folder.is_file() {
        let _ = fs::remove_file(&folder);
    }
    shell::refresh_icons();
    Ok(format!("{} was removed. Its saved data was kept.", app.name))
}

impl eframe::App for ManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if self.auto_check {
            self.auto_check = false;
            self.start(Job::Check);
        }
        if self.busy {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        let busy = self.busy;
        let status = self.status.clone();
        let status_error = self.status_error;
        let latest = self.latest.clone();
        let update_ready = latest
            .as_ref()
            .map_or(false, |tag| is_newer(tag, VERSION));
        let installed: Vec<bool> = APPS.iter().map(is_installed).collect();
        let installed_count = installed.iter().filter(|v| **v).count();
        let selected_count = self.selected.iter().filter(|v| **v).count();
        let all_selected = !APPS.is_empty() && self.selected.iter().all(|v| *v);
        let filter = self.filter.trim().to_ascii_lowercase();
        let visible: Vec<usize> = APPS
            .iter()
            .enumerate()
            .filter(|(_, app)| {
                filter.is_empty()
                    || app.name.to_ascii_lowercase().contains(&filter)
                    || app.description.to_ascii_lowercase().contains(&filter)
            })
            .map(|(i, _)| i)
            .collect();
        let install_targets: Vec<usize> = APPS
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected[*i] && !installed[*i])
            .map(|(i, _)| i)
            .collect();
        let update_targets: Vec<usize> = APPS
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected[*i] && installed[*i])
            .map(|(i, _)| i)
            .collect();
        let uninstall_targets = update_targets.clone();

        let mut action: Option<(usize, &'static str)> = None;
        let mut batch: Option<Vec<BatchOp>> = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(18.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon {
                        ui.add(egui::Image::new((tex.id(), egui::vec2(44.0, 44.0))));
                    }
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Titanium")
                                .size(24.0)
                                .strong()
                                .color(ACCENT),
                        );
                        ui.label(
                            RichText::new(format!("App manager v{VERSION}"))
                                .size(12.0)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(normal_button("Close")).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui
                            .add_enabled(!busy, accent_button("Check for updates"))
                            .on_hover_text("Ask GitHub for the latest release of every app")
                            .clicked()
                        {
                            action = Some((usize::MAX, "check"));
                        }
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    badge(ui, &format!("{installed_count} installed"), OK);
                    if selected_count > 0 {
                        badge(ui, &format!("{selected_count} selected"), ACCENT);
                    } else {
                        badge(ui, "0 selected", MUTED);
                    }
                    if let Some(tag) = &latest {
                        if update_ready {
                            badge(ui, &format!("Update {tag} available"), ACCENT);
                        } else {
                            badge(ui, &format!("Latest {tag}"), MUTED);
                        }
                    }
                });
                ui.add_space(8.0);
                egui::Frame::none()
                    .fill(CARD)
                    .rounding(egui::Rounding::same(8.0))
                    .stroke(Stroke::new(
                        1.0_f32,
                        if status_error { RED } else { LINE },
                    ))
                    .inner_margin(egui::Margin::symmetric(12.0, 7.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&status)
                                .size(12.0)
                                .color(if status_error { RED } else { MUTED }),
                        );
                    });
                ui.add_space(8.0);

                egui::Frame::none()
                    .fill(CARD)
                    .rounding(egui::Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.filter)
                                    .hint_text("Search apps...")
                                    .desired_width(210.0),
                            );
                            if ui
                                .add_enabled(!all_selected, normal_button("Select all"))
                                .clicked()
                            {
                                for selected in &mut self.selected {
                                    *selected = true;
                                }
                            }
                            if ui
                                .add_enabled(selected_count > 0, normal_button("Clear selection"))
                                .clicked()
                            {
                                for selected in &mut self.selected {
                                    *selected = false;
                                }
                            }
                            ui.label(
                                RichText::new(format!(
                                    "{} of {} selected",
                                    selected_count,
                                    APPS.len()
                                ))
                                .size(11.5)
                                .color(if selected_count > 0 { ACCENT } else { MUTED }),
                            );
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    !busy && !install_targets.is_empty(),
                                    accent_button(&format!(
                                        "Install selected ({})",
                                        install_targets.len()
                                    )),
                                )
                                .on_hover_text("Install every selected app that is not installed yet")
                                .clicked()
                            {
                                batch = Some(
                                    install_targets
                                        .iter()
                                        .map(|i| BatchOp::Install(APPS[*i]))
                                        .collect(),
                                );
                            }
                            if ui
                                .add_enabled(
                                    !busy && !update_targets.is_empty(),
                                    normal_button(&format!(
                                        "Update selected ({})",
                                        update_targets.len()
                                    )),
                                )
                                .on_hover_text("Download every selected installed app again")
                                .clicked()
                            {
                                batch = Some(
                                    update_targets
                                        .iter()
                                        .map(|i| BatchOp::Install(APPS[*i]))
                                        .collect(),
                                );
                            }
                            if ui
                                .add_enabled(
                                    !busy && !uninstall_targets.is_empty(),
                                    danger_button(&format!(
                                        "Uninstall selected ({})",
                                        uninstall_targets.len()
                                    )),
                                )
                                .on_hover_text("Remove every selected installed app")
                                .clicked()
                            {
                                let mut ops: Vec<BatchOp> = uninstall_targets
                                    .iter()
                                    .map(|i| BatchOp::Uninstall(APPS[*i]))
                                    .collect();
                                // Guard opens the full uninstaller, so do it last.
                                ops.sort_by_key(|op| {
                                    matches!(op, BatchOp::Uninstall(app) if app.id == "guard")
                                });
                                batch = Some(ops);
                            }
                        });
                        ui.label(
                            RichText::new("Tick apps below, then use a selected action. Actions run one at a time.")
                                .size(10.5)
                                .color(MUTED),
                        );
                    });
                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .id_salt("titanium_apps_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if visible.is_empty() {
                            ui.label(RichText::new("No apps match your search.").color(MUTED));
                        }
                        for &i in &visible {
                            let app = &APPS[i];
                            let is_selected = self.selected[i];
                            let is_installed_now = installed[i];
                            let frame_fill = if is_selected { SELECTED } else { CARD };
                            let frame_stroke = if is_selected {
                                Stroke::new(1.5_f32, ACCENT)
                            } else {
                                Stroke::new(1.0_f32, LINE)
                            };
                            egui::Frame::none()
                                .fill(frame_fill)
                                .rounding(egui::Rounding::same(10.0))
                                .stroke(frame_stroke)
                                .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(&mut self.selected[i], "");
                                        let short = app
                                            .name
                                            .strip_prefix("Titanium ")
                                            .unwrap_or(app.name);
                                        let initial = short
                                            .chars()
                                            .next()
                                            .unwrap_or('T')
                                            .to_string();
                                        egui::Frame::none()
                                            .fill(CONTROL)
                                            .stroke(Stroke::new(1.0_f32, LINE))
                                            .rounding(egui::Rounding::same(10.0))
                                            .inner_margin(egui::Margin::symmetric(11.0, 8.0))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(initial)
                                                        .size(18.0)
                                                        .strong()
                                                        .color(ACCENT),
                                                );
                                            });
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(app.name).size(16.0).strong());
                                            ui.label(
                                                RichText::new(app.description)
                                                    .size(12.0)
                                                    .color(MUTED),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if is_installed_now {
                                                    if ui
                                                        .add_enabled(!busy, normal_button("Uninstall"))
                                                        .clicked()
                                                    {
                                                        action = Some((i, "uninstall"));
                                                    }
                                                    if ui
                                                        .add_enabled(!busy, normal_button("Update"))
                                                        .on_hover_text("Download this app again from the latest release")
                                                        .clicked()
                                                    {
                                                        action = Some((i, "update"));
                                                    }
                                                    if ui
                                                        .add_enabled(!busy, accent_button("Open"))
                                                        .clicked()
                                                    {
                                                        action = Some((i, "open"));
                                                    }
                                                } else if ui
                                                    .add_enabled(!busy, accent_button("Install"))
                                                    .clicked()
                                                {
                                                    action = Some((i, "install"));
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        badge(
                                            ui,
                                            if is_installed_now {
                                                "Installed"
                                            } else {
                                                "Not installed"
                                            },
                                            if is_installed_now { OK } else { MUTED },
                                        );
                                        if is_installed_now && update_ready {
                                            badge(ui, "Update available", ACCENT);
                                        }
                                        ui.label(
                                            RichText::new(format!(
                                                "Folder: {}",
                                                app_path(app).display()
                                            ))
                                            .size(10.5)
                                            .color(MUTED),
                                        );
                                    });
                                });
                            ui.add_space(8.0);
                        }
                    });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Suite folder: {}", suite_dir().display()))
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("Showing {}", visible.len()))
                                .size(11.0)
                                .color(MUTED),
                        );
                    });
                });
            });

        if let Some(ops) = batch {
            if !ops.is_empty() {
                self.start(Job::Batch(ops));
            }
        } else if let Some((index, what)) = action {
            match what {
                "check" => self.start(Job::Check),
                "install" | "update" => self.start(Job::Install(APPS[index])),
                "uninstall" => self.start(Job::Uninstall(APPS[index])),
                "open" => self.start(Job::Open(APPS[index])),
                _ => {}
            }
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [13.0 / 255.0, 24.0 / 255.0, 38.0 / 255.0, 1.0]
    }
}
