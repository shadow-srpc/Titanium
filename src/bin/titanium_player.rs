//! Titanium Player: embedded audio and video playback in a Windows Media
//! Player style layout, with an Open with entry in the Titanium Apps suite.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

use eframe::egui::{self, Color32, RichText, Stroke};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Loopback port used to pass Open with file paths to a running copy.
const IPC_PORT: u16 = 47824;

const BG: Color32 = Color32::from_rgb(13, 24, 38);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const STAGE: Color32 = Color32::from_rgb(8, 15, 26);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const TEXT: Color32 = Color32::from_rgb(242, 246, 252);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const ACTIVE_FILL: Color32 = Color32::from_rgb(20, 50, 74);
const INK: Color32 = Color32::from_rgb(12, 18, 28);
const WARN: Color32 = Color32::from_rgb(255, 176, 148);

const AUDIO_EXTS: &[&str] = &[
    "mp3", "wav", "ogg", "oga", "flac", "m4a", "aac", "opus", "wma", "aiff", "aif",
];
const VIDEO_EXTS: &[&str] = &[
    "mp4", "m4v", "mov", "mkv", "avi", "webm", "wmv", "mpg", "mpeg", "3gp", "ts", "m2ts", "flv",
    "vob", "ogv",
];
/// Extensions offered in the per-user Windows Open with menu.
const OPEN_WITH_EXTS: &[&str] = &[
    "mp3", "wav", "ogg", "flac", "m4a", "aac", "opus", "wma", "aiff", "aif", "mp4", "m4v", "mov",
    "mkv", "avi", "webm", "wmv", "mpg", "mpeg", "3gp", "ts", "flv",
];

fn main() -> eframe::Result<()> {
    let title = "Titanium Player".to_string();
    let initial = current_initial_paths();
    if forward_to_running(&initial) {
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([1120.0, 780.0])
        .with_min_inner_size([860.0, 580.0]);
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
            #[cfg(windows)]
            let hwnd = {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                cc.window_handle()
                    .ok()
                    .and_then(|handle| match handle.as_raw() {
                        RawWindowHandle::Win32(w) => {
                            Some(w.hwnd.get() as *mut std::ffi::c_void)
                        }
                        _ => None,
                    })
                    .unwrap_or(std::ptr::null_mut())
            };
            #[cfg(not(windows))]
            let hwnd = std::ptr::null_mut();
            let (incoming_tx, incoming_rx) = mpsc::channel();
            spawn_path_server(cc.egui_ctx.clone(), incoming_tx);
            Ok(Box::new(PlayerApp::new(
                cc.egui_ctx.clone(),
                hwnd,
                initial,
                incoming_rx,
            )))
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
    Some(ctx.load_texture("player-icon", image, egui::TextureOptions::LINEAR))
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

fn play_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(13.5).strong().color(INK))
        .fill(ACCENT)
        .rounding(egui::Rounding::same(8.0))
        .min_size(egui::vec2(84.0, 34.0))
}

fn toggle_chip(text: &str, active: bool) -> egui::Button<'static> {
    let fill = if active { ACTIVE_FILL } else { CONTROL };
    let stroke = if active {
        Stroke::new(1.0_f32, ACCENT)
    } else {
        Stroke::new(1.0_f32, LINE)
    };
    let color = if active {
        ACCENT
    } else {
        Color32::from_rgb(214, 226, 240)
    };
    egui::Button::new(RichText::new(text.to_owned()).size(12.0).color(color))
        .fill(fill)
        .stroke(stroke)
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 30.0))
}

fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_audio(path: &Path) -> bool {
    AUDIO_EXTS.contains(&extension_of(path).as_str())
}

fn is_video(path: &Path) -> bool {
    VIDEO_EXTS.contains(&extension_of(path).as_str())
}

fn is_media(path: &Path) -> bool {
    is_audio(path) || is_video(path)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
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

fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "00:00".to_string();
    }
    let total = seconds.floor() as u64;
    if total >= 3600 {
        format!("{}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
    } else {
        format!("{:02}:{:02}", total / 60, total % 60)
    }
}

fn wrap_lines(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > max_chars {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn js_str(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}

fn file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file:///");
    for byte in raw.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                out.push(*byte as char);
            }
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}

fn list_media(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && is_media(p))
                .collect()
        })
        .unwrap_or_default();
    files.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    });
    files
}

fn current_exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from(brand::PLAYER_EXE))
}

/// Files passed by Open with or the command line. Flags are ignored.
fn current_initial_paths() -> Vec<PathBuf> {
    std::env::args_os()
        .skip(1)
        .filter_map(|arg| {
            let text = arg.to_string_lossy();
            if text.starts_with('-') {
                return None;
            }
            let path = PathBuf::from(&arg);
            (path.is_file() && is_media(&path)).then_some(path)
        })
        .collect()
}

enum IpcRequest {
    Activate,
    Open(Vec<PathBuf>),
}

fn forward_to_running(paths: &[PathBuf]) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], IPC_PORT));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) else {
        return false;
    };
    for path in paths {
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
            let paths: Vec<PathBuf> = reader
                .lines()
                .map_while(Result::ok)
                .map(|line| line.trim().to_string())
                .filter(|line| !line.is_empty())
                .map(PathBuf::from)
                .collect();
            let request = if paths.is_empty() {
                IpcRequest::Activate
            } else {
                IpcRequest::Open(paths)
            };
            if tx.send(request).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
}

// ---------------------------------------------------------------------------
// Windows Open with registration (per account, never changes the default app)
// ---------------------------------------------------------------------------

fn prog_id() -> String {
    format!("{}.Media", brand::PLAYER_EXE.trim_end_matches(".exe"))
}

fn app_key() -> String {
    format!("Software\\Classes\\Applications\\{}", brand::PLAYER_EXE)
}

fn prog_key() -> String {
    format!("Software\\Classes\\{}", prog_id())
}

fn caps_key() -> &'static str {
    "Software\\Titanium\\Titanium Player\\Capabilities"
}

fn app_paths_key() -> String {
    format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}",
        brand::PLAYER_EXE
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
        return Err(format!("Windows refused the registry key {path} (error {rc})."));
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
    unsafe { RegCloseKey(key); }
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
        unsafe { RegCloseKey(key); }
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
    unsafe { RegCloseKey(key); }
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

/// Add Titanium Player to the per-account Open with menu. It never touches the
/// user's default app choice (UserChoice) or the default values of file types.
fn register_open_with(exe: &Path) -> Result<(), String> {
    let exe_text = exe.to_string_lossy().to_string();
    let command = format!("\"{exe_text}\" \"%1\"");
    let icon = format!("\"{exe_text}\",0");
    let app = app_key();
    let prog = prog_id();
    let prog_path = prog_key();
    let caps = caps_key();
    set_reg_value(&app, None, "Titanium Player")?;
    set_reg_value(&app, Some("FriendlyAppName"), "Titanium Player")?;
    set_reg_value(&app, Some("ApplicationName"), "Titanium Player")?;
    set_reg_value(&app, Some("ApplicationIcon"), &icon)?;
    set_reg_value(&format!("{app}\\DefaultIcon"), None, &icon)?;
    set_reg_value(
        &format!("{app}\\shell\\open\\command"),
        None,
        &command,
    )?;
    set_reg_value(&prog_path, None, "Titanium Player media")?;
    set_reg_value(&prog_path, Some("FriendlyTypeName"), "Titanium Player media")?;
    set_reg_value(&format!("{prog_path}\\DefaultIcon"), None, &icon)?;
    set_reg_value(
        &format!("{prog_path}\\shell\\open\\command"),
        None,
        &command,
    )?;
    for ext in OPEN_WITH_EXTS {
        let ext_key = format!(".{ext}");
        set_reg_value(&format!("{app}\\SupportedTypes"), Some(&ext_key), "")?;
        set_reg_value(
            &format!("Software\\Classes\\{ext_key}\\OpenWithProgids"),
            Some(&prog),
            "",
        )?;
        set_reg_value(
            &format!("{caps}\\FileAssociations"),
            Some(&ext_key),
            &prog,
        )?;
    }
    set_reg_value(caps, Some("ApplicationName"), "Titanium Player")?;
    set_reg_value(
        caps,
        Some("ApplicationDescription"),
        "Play audio and video with Titanium Player.",
    )?;
    set_reg_value(caps, Some("ApplicationIcon"), &icon)?;
    set_reg_value(
        "Software\\RegisteredApplications",
        Some("Titanium Player"),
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
            let name = wide("Titanium Player");
            unsafe {
                RegDeleteValueW(key, name.as_ptr());
                RegCloseKey(key);
            }
        }
        notify_shell_associations();
    }
    Ok(())
}

/// Whether this account has the Open with entry for this copy of the app.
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
            "Registered for this copy. Right-click > Open with > Titanium Player is available."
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
            "Not registered. Press Register / refresh to add Titanium Player to the right-click Open with menu."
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
// Embedded WebView2 media viewport
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod embedded {
    use eframe::egui;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{
        CoTaskMemPWSTR, CoreWebView2EnvironmentOptions,
        CreateCoreWebView2ControllerCompletedHandler,
        CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler,
        WebMessageReceivedEventHandler,
    };
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

    use super::{brand, file_url, fs, mpsc, Receiver, PAGE_HTML};

    pub struct EmbeddedView {
        controller: ICoreWebView2Controller,
        webview: ICoreWebView2,
        _handler: ICoreWebView2WebMessageReceivedEventHandler,
        last_bounds: Option<(i32, i32, i32, i32)>,
        last_visible: bool,
    }

    impl EmbeddedView {
        pub fn create(hwnd: *mut std::ffi::c_void) -> Result<(Self, Receiver<String>), String> {
            if hwnd.is_null() {
                return Err("Could not get the window handle for embedded playback.".to_string());
            }
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let data_dir = brand::app_data_dir(brand::PLAYER_DIR);
            let page_path = data_dir.join("player_page.html");
            let user_data = data_dir.join("webview2");
            fs::create_dir_all(&user_data).map_err(|e| {
                format!("Could not create the WebView2 data folder: {e}")
            })?;
            fs::write(&page_path, PAGE_HTML)
                .map_err(|e| format!("Could not write the embedded player page: {e}"))?;
            let page_url = file_url(&page_path);
            let raw_options = CoreWebView2EnvironmentOptions::default();
            unsafe {
                raw_options.set_additional_browser_arguments(
                    "--allow-file-access-from-files --autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-backgrounding-occluded-windows --disable-renderer-backgrounding"
                        .to_string(),
                );
            }
            let options: ICoreWebView2EnvironmentOptions = raw_options.into();
            let user_data_w: Vec<u16> = user_data
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let environment = {
                let (tx, rx) = mpsc::channel();
                CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
                    Box::new(move |handler| unsafe {
                        CreateCoreWebView2EnvironmentWithOptions(
                            PCWSTR::null(),
                            PCWSTR::from_raw(user_data_w.as_ptr()),
                            &options,
                            &handler,
                        )
                        .map_err(webview2_com::Error::WindowsError)
                    }),
                    Box::new(move |error_code, environment| {
                        error_code?;
                        tx.send(
                            environment
                                .ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_POINTER)),
                        )
                        .expect("send over mpsc channel");
                        Ok(())
                    }),
                )
                .map_err(|e| {
                    format!(
                        "Embedded playback needs the Microsoft Edge WebView2 Runtime. Install it to play audio and video in Titanium Player ({e})."
                    )
                })?;
                rx.recv()
                    .map_err(|_| "WebView2 environment callback failed.".to_string())?
                    .map_err(|e| format!("WebView2 runtime could not start: {e}."))?
            };
            let parent = HWND(hwnd);
            let controller = {
                let (tx, rx) = mpsc::channel();
                CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
                    Box::new(move |handler| unsafe {
                        environment
                            .CreateCoreWebView2Controller(parent, &handler)
                            .map_err(webview2_com::Error::WindowsError)
                    }),
                    Box::new(move |error_code, controller| {
                        error_code?;
                        tx.send(
                            controller
                                .ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_POINTER)),
                        )
                        .expect("send over mpsc channel");
                        Ok(())
                    }),
                )
                .map_err(|e| format!("WebView2 view could not be created: {e}."))?;
                rx.recv()
                    .map_err(|_| "WebView2 controller callback failed.".to_string())?
                    .map_err(|e| format!("WebView2 view could not be created: {e}."))?
            };
            let webview = unsafe { controller.CoreWebView2() }
                .map_err(|e| format!("WebView2 view is not available: {e}."))?;
            unsafe {
                if let Ok(settings) = webview.Settings() {
                    let _ = settings.SetAreDefaultContextMenusEnabled(false);
                    let _ = settings.SetAreDevToolsEnabled(false);
                    let _ = settings.SetIsStatusBarEnabled(false);
                    let _ = settings.SetIsZoomControlEnabled(false);
                    let _ = settings.SetIsBuiltInErrorPageEnabled(false);
                    let _ = settings.SetAreDefaultScriptDialogsEnabled(false);
                    let _ = settings.SetIsWebMessageEnabled(true);
                }
                let _ = controller.SetIsVisible(false);
            }
            let (tx, rx) = mpsc::channel::<String>();
            let handler = WebMessageReceivedEventHandler::create(Box::new(move |_webview, args| {
                if let Some(args) = args {
                    let mut value = PWSTR::null();
                    let received = unsafe { args.TryGetWebMessageAsString(&mut value) };
                    if received.is_ok() && !value.is_null() {
                        let text = CoTaskMemPWSTR::from(value).to_string();
                        let _ = tx.send(text);
                    }
                }
                Ok(())
            }));
            let mut token: i64 = 0;
            unsafe { webview.add_WebMessageReceived(&handler, &mut token) }
                .map_err(|e| format!("Could not listen to the embedded player: {e}."))?;
            let url_w: Vec<u16> = page_url
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            unsafe { webview.Navigate(PCWSTR::from_raw(url_w.as_ptr())) }
                .map_err(|e| format!("Could not load the embedded player page: {e}."))?;
            Ok((
                Self {
                    controller,
                    webview,
                    _handler: handler,
                    last_bounds: None,
                    last_visible: false,
                },
                rx,
            ))
        }

        pub fn execute(&self, js: &str) -> Result<(), String> {
            let wide: Vec<u16> = js.encode_utf16().chain(std::iter::once(0)).collect();
            let handler = ExecuteScriptCompletedHandler::create(Box::new(|_ok, _json| Ok(())));
            unsafe {
                self.webview
                    .ExecuteScript(PCWSTR::from_raw(wide.as_ptr()), &handler)
            }
            .map_err(|e| format!("Embedded player script error: {e}"))
        }

        pub fn set_bounds(&mut self, ppp: f32, rect: egui::Rect, visible: bool) {
            let scale = if ppp.is_finite() && ppp > 0.0 { ppp } else { 1.0 };
            let left = (rect.min.x * scale).round() as i32;
            let top = (rect.min.y * scale).round() as i32;
            let right = (rect.max.x * scale).round() as i32;
            let bottom = (rect.max.y * scale).round() as i32;
            if self.last_visible != visible {
                if unsafe { self.controller.SetIsVisible(visible) }.is_ok() {
                    self.last_visible = visible;
                }
            }
            let key = (left, top, right, bottom);
            if visible && self.last_bounds != Some(key) {
                let bounds = RECT {
                    left,
                    top,
                    right,
                    bottom,
                };
                if unsafe { self.controller.SetBounds(bounds) }.is_ok() {
                    self.last_bounds = Some(key);
                }
            }
        }
    }

    impl Drop for EmbeddedView {
        fn drop(&mut self) {
            unsafe {
                let _ = self.controller.Close();
            }
        }
    }
}

#[cfg(not(windows))]
mod embedded {
    use eframe::egui;
    use std::sync::mpsc::{self, Receiver};

    pub struct EmbeddedView;

    impl EmbeddedView {
        pub fn create(
            _hwnd: *mut std::ffi::c_void,
        ) -> Result<(Self, Receiver<String>), String> {
            let (_tx, _rx) = mpsc::channel();
            Err("Embedded playback needs Windows and the Microsoft Edge WebView2 Runtime.".to_string())
        }

        pub fn execute(&self, _js: &str) -> Result<(), String> {
            Ok(())
        }

        pub fn set_bounds(&mut self, _ppp: f32, _rect: egui::Rect, _visible: bool) {}
    }
}

const PAGE_HTML: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>Titanium Player embedded media</title>
<style>
html,body{margin:0;width:100%;height:100%;background:#080f1a;overflow:hidden;}
video{width:100%;height:100%;object-fit:contain;background:#000;display:none;outline:none;}
</style></head>
<body>
<video id="media" playsinline preload="auto"></video>
<script>
(function(){
  var media = document.getElementById('media');
  var currentPath = '';
  function post(obj){
    try { window.chrome.webview.postMessage(JSON.stringify(obj)); } catch(e){}
  }
  function state(type){
    post({type:type, time: media.currentTime || 0, duration: isFinite(media.duration) ? media.duration : 0,
      paused: !!media.paused, videoWidth: media.videoWidth || 0, videoHeight: media.videoHeight || 0});
  }
  function describeError(){
    var c = media.error ? media.error.code : 0;
    var codes = {1:'Playback was aborted.', 2:'The file could not be read.', 3:'The media could not be decoded.',
      4:'The container or codec is not supported by the embedded WebView2 engine.'};
    var msg = codes[c] || 'The embedded player could not play this file.';
    if (media.error && media.error.message) { msg += ' (' + media.error.message + ')'; }
    return msg;
  }
  window.playerLoad = function(path, isVideo, title, format){
    currentPath = path;
    try { media.pause(); } catch(e){}
    media.removeAttribute('src');
    try { media.load(); } catch(e){}
    media.style.display = isVideo ? 'block' : 'none';
    media.src = path;
    try { media.load(); } catch(e){}
    state('loading');
    var p = media.play();
    if (p && p.catch) {
      p.catch(function(err){
        if (!media.error) { post({type:'error', error:'Playback could not start: ' + String(err)}); }
      });
    }
  };
  window.playerPlay = function(){
    if (!media.src) { return; }
    var p = media.play();
    if (p && p.catch) {
      p.catch(function(err){
        if (!media.error) { post({type:'error', error:'Playback could not start: ' + String(err)}); }
      });
    }
  };
  window.playerPause = function(){ try { media.pause(); } catch(e){} state('state'); };
  window.playerStop = function(){
    try { media.pause(); media.currentTime = 0; } catch(e){}
    state('state');
  };
  window.playerSeek = function(t){
    try {
      if (isFinite(media.duration) && media.duration > 0) {
        media.currentTime = Math.max(0, Math.min(media.duration, t));
      }
    } catch(e){}
    state('state');
  };
  window.playerVolume = function(v){
    try { media.volume = Math.max(0, Math.min(1, v)); media.muted = (v <= 0.0001); } catch(e){}
  };
  var probeQueue = [];
  var probing = 0;
  function pumpProbe(){
    while (probing < 3 && probeQueue.length) {
      var item = probeQueue.shift();
      probing++;
      var el = document.createElement('video');
      el.preload = 'metadata';
      el.muted = true;
      el.style.display = 'none';
      document.body.appendChild(el);
      (function(it, element){
        var done = false;
        var timer = setTimeout(function(){ finish(0); }, 8000);
        function finish(dur){
          if (done) { return; }
          done = true;
          probing--;
          clearTimeout(timer);
          try { element.removeAttribute('src'); element.load(); element.remove(); } catch(e){}
          post({type:'duration', id: it.id, duration: dur});
          pumpProbe();
        }
        element.addEventListener('loadedmetadata', function(){
          finish(isFinite(element.duration) && element.duration > 0 ? element.duration : 0);
        });
        element.addEventListener('error', function(){ finish(0); });
        element.src = it.url;
        try { element.load(); } catch(e){}
      })(item, el);
    }
  }
  window.playerProbe = function(items){
    if (!Array.isArray(items)) { return; }
    for (var i = 0; i < items.length; i++) { probeQueue.push(items[i]); }
    pumpProbe();
  };
  media.addEventListener('loadedmetadata', function(){ state('metadata'); });
  media.addEventListener('durationchange', function(){ state('metadata'); });
  media.addEventListener('timeupdate', function(){ state('state'); });
  media.addEventListener('play', function(){ state('state'); });
  media.addEventListener('pause', function(){ state('state'); });
  media.addEventListener('ended', function(){ state('ended'); });
  media.addEventListener('error', function(){ post({type:'error', error: describeError()}); });
  setInterval(function(){ if (currentPath && media.src) { state('state'); } }, 400);
  post({type:'ready'});
})();
</script></body></html>"#;

// ---------------------------------------------------------------------------
// Player state and UI
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewMode {
    Home,
    Music,
    Video,
    Playlists,
}

impl ViewMode {
    fn label(self) -> &'static str {
        match self {
            ViewMode::Home => "Home",
            ViewMode::Music => "Music",
            ViewMode::Video => "Video",
            ViewMode::Playlists => "Playlists",
        }
    }

    fn shows(self, path: &Path) -> bool {
        match self {
            ViewMode::Home | ViewMode::Playlists => true,
            ViewMode::Music => is_audio(path),
            ViewMode::Video => is_video(path),
        }
    }
}

struct PlayerApp {
    playlist: Vec<PathBuf>,
    current: Option<usize>,
    playing: bool,
    paused: bool,
    media_ready: bool,
    position: f64,
    duration: f64,
    video_w: u32,
    video_h: u32,
    volume: f32,
    muted: bool,
    shuffle: bool,
    repeat: bool,
    scrubbing: bool,
    view: ViewMode,
    mini: bool,
    fullscreen: bool,
    saved_size: egui::Vec2,
    status: String,
    error: Option<String>,
    backend_error: Option<String>,
    show_settings: bool,
    web: Option<embedded::EmbeddedView>,
    web_rx: Receiver<String>,
    web_ready: bool,
    durations: HashMap<PathBuf, f64>,
    probed: HashSet<PathBuf>,
    incoming: Receiver<IpcRequest>,
    icon: Option<egui::TextureHandle>,
    media_rect: egui::Rect,
    registered: bool,
    integration_detail: String,
}

impl PlayerApp {
    fn new(
        ctx: egui::Context,
        hwnd: *mut std::ffi::c_void,
        initial: Vec<PathBuf>,
        incoming: Receiver<IpcRequest>,
    ) -> Self {
        let (web, web_rx, backend_error) = match embedded::EmbeddedView::create(hwnd) {
            Ok((view, rx)) => (Some(view), rx, None),
            Err(e) => {
                let (_tx, rx) = mpsc::channel();
                (None, rx, Some(e))
            }
        };
        let exe = current_exe_path();
        let (registered, integration_detail) = integration_status(&exe);
        let mut app = Self {
            playlist: Vec::new(),
            current: None,
            playing: false,
            paused: false,
            media_ready: false,
            position: 0.0,
            duration: 0.0,
            video_w: 0,
            video_h: 0,
            volume: 0.8,
            muted: false,
            shuffle: false,
            repeat: false,
            scrubbing: false,
            view: ViewMode::Home,
            mini: false,
            fullscreen: false,
            saved_size: egui::vec2(1120.0, 780.0),
            status: format!("Titanium Player {VERSION}. Open a file or folder to start."),
            error: None,
            backend_error,
            show_settings: false,
            web,
            web_rx,
            web_ready: false,
            durations: HashMap::new(),
            probed: HashSet::new(),
            incoming,
            icon: icon_texture(&ctx),
            media_rect: egui::Rect::NOTHING,
            registered,
            integration_detail,
        };
        if !initial.is_empty() {
            app.queue_paths(&initial);
        }
        app
    }

    fn current_path(&self) -> Option<PathBuf> {
        self.current.and_then(|i| self.playlist.get(i).cloned())
    }

    fn effective_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.volume
        }
    }

    fn send_js(&self, script: &str) -> Result<(), String> {
        match &self.web {
            Some(web) if self.web_ready => web.execute(script),
            _ => Ok(()),
        }
    }

    fn send_volume(&self) {
        let _ = self.send_js(&format!("window.playerVolume({:.3});", self.effective_volume()));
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
                self.status = "Removed the Open with entry for Titanium Player.".to_string();
            }
            Err(e) => {
                self.refresh_integration();
                self.integration_detail = format!("Could not remove Open with registration: {e}");
                self.status = format!("Could not remove Open with registration: {e}");
            }
        }
    }

    fn reset_playback_state(&mut self) {
        self.playing = false;
        self.paused = false;
        self.media_ready = false;
        self.position = 0.0;
        self.duration = 0.0;
        self.video_w = 0;
        self.video_h = 0;
    }

    fn queue_paths(&mut self, paths: &[PathBuf]) {
        let requested: Vec<PathBuf> = paths
            .iter()
            .filter(|p| p.is_file() && is_media(p))
            .cloned()
            .collect();
        if requested.is_empty() {
            if let Some(first) = paths.first() {
                let ext = extension_of(first).to_ascii_uppercase();
                let msg = if ext.is_empty() {
                    "That file type is not supported.".to_string()
                } else {
                    format!("Unsupported file type: .{ext}")
                };
                self.error = Some(msg.clone());
                self.status = msg;
            }
            return;
        }
        if let Some(first) = requested.first() {
            if let Some(folder) = first.parent() {
                let siblings = list_media(folder);
                if !siblings.is_empty() {
                    self.playlist = siblings;
                }
            }
        }
        for path in &requested {
            if !self.playlist.iter().any(|p| p == path) {
                self.playlist.push(path.clone());
            }
        }
        let first = requested[0].clone();
        if let Some(i) = self.playlist.iter().position(|p| p == &first) {
            self.current = Some(i);
            self.queue_probe();
            self.play_current();
        }
    }

    fn queue_probe(&mut self) {
        if !self.web_ready {
            return;
        }
        let mut items = Vec::new();
        for path in &self.playlist {
            if self.probed.contains(path) {
                continue;
            }
            items.push(format!(
                "{{\"id\":{},\"url\":{}}}",
                js_str(&path.to_string_lossy()),
                js_str(&file_url(path))
            ));
        }
        if items.is_empty() {
            return;
        }
        let script = format!("window.playerProbe([{}]);", items.join(","));
        let ok = self
            .web
            .as_ref()
            .map(|web| web.execute(&script).is_ok())
            .unwrap_or(false);
        if ok {
            for path in &self.playlist {
                self.probed.insert(path.clone());
            }
        }
    }

    fn play_current(&mut self) {
        let Some(i) = self.current else {
            self.status = "Choose a file first.".to_string();
            return;
        };
        let Some(path) = self.playlist.get(i).cloned() else {
            return;
        };
        if !path.is_file() {
            let msg = format!("File not found: {}", path.display());
            self.error = Some(msg.clone());
            self.status = msg;
            self.playing = false;
            self.paused = true;
            return;
        }
        if !is_media(&path) {
            let msg = format!("Unsupported file type: .{}", extension_of(&path));
            self.error = Some(msg.clone());
            self.status = msg;
            self.playing = false;
            self.paused = true;
            return;
        }
        self.reset_playback_state();
        self.error = None;
        self.playing = true;
        self.paused = false;
        self.media_ready = false;
        self.status = format!("Loading {}", file_name(&path));
        let Some(web) = &self.web else {
            let msg = self
                .backend_error
                .clone()
                .unwrap_or_else(|| "Embedded playback is not available.".to_string());
            self.error = Some(msg.clone());
            self.status = format!("Cannot play {}: {}", file_name(&path), msg);
            self.playing = false;
            self.paused = true;
            return;
        };
        if !self.web_ready {
            // The page reports ready in a moment; play_current runs again then.
            return;
        }
        let url = file_url(&path);
        let video = is_video(&path);
        let title = file_name(&path);
        let format_label = extension_of(&path).to_ascii_uppercase();
        let script = format!(
            "window.playerLoad({}, {}, {}, {}); window.playerVolume({:.3});",
            js_str(&url),
            video,
            js_str(&title),
            js_str(&format_label),
            self.effective_volume()
        );
        if let Err(e) = web.execute(&script) {
            self.error = Some(format!("Embedded player could not start: {e}"));
            self.status = format!("Cannot play {title}: {e}");
            self.playing = false;
            self.paused = true;
            return;
        }
        self.status = format!("Playing {title}");
    }

    fn toggle_play(&mut self) {
        if self.current.is_none() {
            if self.playlist.is_empty() {
                self.status = "Choose a file first.".to_string();
            } else {
                self.current = Some(0);
                self.play_current();
            }
            return;
        }
        if !self.playing || self.error.is_some() {
            self.play_current();
            return;
        }
        if self.paused {
            self.paused = false;
            self.status = "Playing".to_string();
            if let Err(e) = self.send_js("window.playerPlay();") {
                self.status = format!("Could not resume playback: {e}");
            }
        } else {
            self.paused = true;
            self.status = "Paused".to_string();
            if let Err(e) = self.send_js("window.playerPause();") {
                self.status = format!("Could not pause playback: {e}");
            }
        }
    }

    fn stop(&mut self) {
        let _ = self.send_js("window.playerStop();");
        self.playing = false;
        self.paused = true;
        self.media_ready = false;
        self.position = 0.0;
        self.error = None;
        self.status = "Stopped".to_string();
    }

    fn shuffle_index(&self, len: usize, current: usize) -> usize {
        if len <= 1 {
            return 0;
        }
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            ^ (current as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut x = seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let pick = (x % (len as u64 - 1)) as usize;
        if pick >= current { pick + 1 } else { pick }
    }

    fn step(&mut self, delta: i32) {
        let len = self.playlist.len();
        if len == 0 {
            return;
        }
        let cur = self.current.unwrap_or(0).min(len - 1);
        let next = if self.shuffle {
            self.shuffle_index(len, cur)
        } else {
            ((cur as i32 + delta).rem_euclid(len as i32)) as usize
        };
        self.current = Some(next);
        self.play_current();
    }

    fn on_track_ended(&mut self) {
        let len = self.playlist.len();
        let Some(cur) = self.current else {
            self.playing = false;
            return;
        };
        if len == 0 {
            self.playing = false;
            return;
        }
        if len == 1 && !self.repeat && self.shuffle {
            self.playing = false;
            self.paused = true;
            self.status = "Finished the playlist.".to_string();
            return;
        }
        let next = if self.shuffle {
            if len == 1 {
                if self.repeat {
                    Some(0)
                } else {
                    None
                }
            } else {
                Some(self.shuffle_index(len, cur.min(len - 1)))
            }
        } else if cur + 1 < len {
            Some(cur + 1)
        } else if self.repeat {
            Some(0)
        } else {
            None
        };
        if let Some(next) = next {
            self.current = Some(next);
            self.play_current();
        } else {
            self.playing = false;
            self.paused = true;
            self.status = "Finished the playlist.".to_string();
        }
    }

    fn add_file(&mut self, path: PathBuf) -> bool {
        if !path.is_file() || !is_media(&path) {
            return false;
        }
        if self.playlist.iter().any(|p| p == &path) {
            return false;
        }
        self.playlist.push(path);
        true
    }

    fn open_files(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                "Media files",
                &[
                    "mp3", "wav", "ogg", "oga", "flac", "m4a", "aac", "opus", "wma", "aiff",
                    "aif", "mp4", "m4v", "mov", "mkv", "avi", "webm", "wmv", "mpg", "mpeg",
                    "3gp", "ts", "m2ts", "flv", "vob", "ogv",
                ],
            )
            .add_filter("All files", &["*"])
            .pick_files();
        let Some(paths) = picked else {
            return;
        };
        let first = paths.first().cloned();
        let mut added = 0;
        for path in paths {
            if self.add_file(path) {
                added += 1;
            }
        }
        self.queue_probe();
        if let Some(path) = first {
            if let Some(i) = self.playlist.iter().position(|p| p == &path) {
                self.current = Some(i);
                self.play_current();
            }
        } else if added > 0 {
            self.status = format!("Added {added} files.");
        }
    }

    fn add_files_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                "Media files",
                &[
                    "mp3", "wav", "ogg", "oga", "flac", "m4a", "aac", "opus", "wma", "aiff",
                    "aif", "mp4", "m4v", "mov", "mkv", "avi", "webm", "wmv", "mpg", "mpeg",
                    "3gp", "ts", "m2ts", "flv", "vob", "ogv",
                ],
            )
            .add_filter("All files", &["*"])
            .pick_files();
        let Some(paths) = picked else {
            return;
        };
        let was_empty = self.playlist.is_empty();
        let mut added = 0;
        for path in paths {
            if self.add_file(path) {
                added += 1;
            }
        }
        if was_empty && !self.playlist.is_empty() {
            self.current = Some(0);
        }
        self.queue_probe();
        self.status = if added > 0 {
            format!("Added {added} files to the playlist.")
        } else {
            "No new media files were added.".to_string()
        };
    }

    fn open_folder_path(&mut self, folder: &Path) {
        let files = list_media(folder);
        if files.is_empty() {
            self.status = format!("No supported media files in {}", folder.display());
            return;
        }
        let _ = self.send_js("window.playerStop();");
        self.reset_playback_state();
        self.error = None;
        self.playlist = files;
        self.current = Some(0);
        self.queue_probe();
        self.play_current();
    }

    fn open_folder(&mut self) {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.open_folder_path(&folder);
    }

    fn clear_playlist(&mut self) {
        let _ = self.send_js("window.playerStop();");
        self.reset_playback_state();
        self.error = None;
        self.playlist.clear();
        self.current = None;
        self.durations.clear();
        self.probed.clear();
        self.status = "Playlist cleared.".to_string();
    }

    fn handle_web_message(&mut self, text: &str) {
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let Some(kind) = value.get("type").and_then(|v| v.as_str()) else {
            return;
        };
        match kind {
            "ready" => {
                self.web_ready = true;
                self.send_volume();
                self.queue_probe();
                if self.playing && !self.media_ready && self.error.is_none() && self.current.is_some() {
                    self.play_current();
                }
            }
            "loading" => {
                if self.playing {
                    self.paused = false;
                    self.media_ready = false;
                    self.position = 0.0;
                }
            }
            "metadata" | "state" => {
                if !self.playing {
                    return;
                }
                if let Some(duration) = value.get("duration").and_then(|v| v.as_f64()) {
                    if duration.is_finite() && duration >= 0.0 {
                        if duration > 0.0 {
                            self.duration = duration;
                            self.media_ready = true;
                            if let Some(path) = self.current_path() {
                                self.durations.insert(path, duration);
                            }
                        }
                    }
                }
                if let Some(time) = value.get("time").and_then(|v| v.as_f64()) {
                    if time.is_finite() && !self.scrubbing {
                        let max = if self.duration > 0.0 {
                            self.duration
                        } else {
                            time.max(0.0)
                        };
                        self.position = time.clamp(0.0, max);
                    }
                }
                if let Some(paused) = value.get("paused").and_then(|v| v.as_bool()) {
                    self.paused = paused;
                }
                if let Some(w) = value.get("videoWidth").and_then(|v| v.as_u64()) {
                    self.video_w = w as u32;
                }
                if let Some(h) = value.get("videoHeight").and_then(|v| v.as_u64()) {
                    self.video_h = h as u32;
                }
            }
            "duration" => {
                let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let duration = value
                    .get("duration")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                if !id.is_empty() && duration.is_finite() && duration > 0.0 {
                    let path = PathBuf::from(id);
                    self.durations.insert(path.clone(), duration);
                    if self.current_path().as_deref() == Some(path.as_path())
                        && self.duration <= 0.0
                    {
                        self.duration = duration;
                    }
                }
            }
            "ended" => {
                if self.playing {
                    if self.duration > 0.0 {
                        self.position = self.duration;
                    }
                    self.on_track_ended();
                }
            }
            "error" => {
                let reason = value
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("The embedded player could not play this file.")
                    .to_string();
                self.playing = false;
                self.paused = true;
                self.error = Some(reason.clone());
                let name = self
                    .current_path()
                    .map(|p| file_name(&p))
                    .unwrap_or_else(|| "this file".to_string());
                self.status = format!("Cannot play {name}: {reason}");
            }
            _ => {}
        }
    }

    fn pump(&mut self) {
        while let Ok(text) = self.web_rx.try_recv() {
            self.handle_web_message(&text);
        }
    }

    fn update_web_bounds(&mut self, ctx: &egui::Context) {
        let visible = self.web.is_some()
            && self.error.is_none()
            && self.playing
            && self
                .current_path()
                .map(|p| is_video(&p))
                .unwrap_or(false);
        let rect = self.media_rect;
        if let Some(web) = self.web.as_mut() {
            if rect.is_positive() {
                web.set_bounds(ctx.pixels_per_point(), rect, visible);
            } else if visible {
                web.set_bounds(ctx.pixels_per_point(), rect, false);
            }
        }
    }

    fn toggle_mini(&mut self, ctx: &egui::Context) {
        if self.mini {
            self.mini = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(860.0, 580.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(self.saved_size));
        } else {
            let size = ctx.screen_rect().size();
            if size.x >= 860.0 && size.y >= 580.0 {
                self.saved_size = size;
            }
            if self.fullscreen {
                self.fullscreen = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            self.mini = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(520.0, 260.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(600.0, 330.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
        }
    }

    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        if self.fullscreen == on {
            return;
        }
        if on && self.mini {
            self.mini = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(860.0, 580.0)));
        }
        self.fullscreen = on;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    fn draw_stage(&self, ui: &mut egui::Ui, rect: egui::Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, egui::Rounding::same(0.0), STAGE);
        let center = rect.center();

        if let Some(error) = &self.error {
            painter.text(
                egui::pos2(center.x, center.y - 34.0),
                egui::Align2::CENTER_CENTER,
                "Playback error",
                egui::FontId::new(20.0, egui::FontFamily::Proportional),
                WARN,
            );
            let lines = wrap_lines(error, 78);
            let mut y = center.y - 2.0;
            for line in lines.iter().take(4) {
                painter.text(
                    egui::pos2(center.x, y),
                    egui::Align2::CENTER_CENTER,
                    line,
                    egui::FontId::new(12.5, egui::FontFamily::Proportional),
                    TEXT,
                );
                y += 19.0;
            }
            painter.text(
                egui::pos2(center.x, y + 8.0),
                egui::Align2::CENTER_CENTER,
                "Titanium Player does not hand files to another app. Convert the file or use a codec supported by the WebView2 runtime.",
                egui::FontId::new(10.5, egui::FontFamily::Proportional),
                MUTED,
            );
            return;
        }

        let Some(path) = self.current_path() else {
            painter.text(
                pos2_center(center, -24.0),
                egui::Align2::CENTER_CENTER,
                "Nothing playing",
                egui::FontId::new(21.0, egui::FontFamily::Proportional),
                TEXT,
            );
            painter.text(
                pos2_center(center, 6.0),
                egui::Align2::CENTER_CENTER,
                "Drop audio or video files here, or use Open file or Open folder.",
                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                MUTED,
            );
            painter.text(
                pos2_center(center, 30.0),
                egui::Align2::CENTER_CENTER,
                "Audio: mp3, wav, ogg, flac, m4a, aac, opus, wma, aiff.  Video: mp4, m4v, mov, mkv, avi, webm, wmv, mpg, mpeg, 3gp, ts, flv.",
                egui::FontId::new(10.5, egui::FontFamily::Proportional),
                Color32::from_rgb(120, 140, 164),
            );
            return;
        };

        if is_video(&path) {
            // The WebView2 child window covers this area while a video is active.
            // This drawing is visible while loading, when stopped, or when the backend is missing.
            let title = file_name(&path);
            let message = if !self.playing {
                format!("Stopped  |  {title}")
            } else {
                format!("Loading video...  |  {title}")
            };
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                message,
                egui::FontId::new(14.0, egui::FontFamily::Proportional),
                MUTED,
            );
            return;
        }

        // Audio now-playing stage.
        let title = file_name(&path);
        let ext = extension_of(&path).to_ascii_uppercase();
        let art_center = egui::pos2(center.x, center.y - 48.0);
        let wave_time = ui.input(|i| i.time) as f32;
        let animate = self.playing && !self.paused;
        let phase = if animate { wave_time * 4.0 } else { 0.0 };

        painter.circle_filled(art_center, 42.0, Color32::from_rgb(16, 32, 50));
        painter.circle_stroke(
            art_center,
            42.0,
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(96, 205, 255, 150)),
        );
        for k in 0..9 {
            let x = art_center.x - 28.0 + k as f32 * 7.0;
            let pulse = ((phase + k as f32 * 0.85).sin().abs() * 0.75 + 0.25).clamp(0.0, 1.0);
            let h = 8.0 + pulse * 24.0;
            painter.line_segment(
                [egui::pos2(x, art_center.y - h / 2.0), egui::pos2(x, art_center.y + h / 2.0)],
                Stroke::new(2.6_f32, ACCENT),
            );
        }
        painter.text(
            egui::pos2(center.x, art_center.y + 68.0),
            egui::Align2::CENTER_CENTER,
            shorten(&title, if rect.width() > 620.0 { 64 } else { 38 }),
            egui::FontId::new(20.0, egui::FontFamily::Proportional),
            TEXT,
        );
        let subtitle = if self.playing {
            format!(
                "{ext} audio  |  Embedded playback  |  {} / {}",
                format_time(self.position),
                format_time(self.duration)
            )
        } else {
            format!("{ext} audio  |  Ready to play")
        };
        painter.text(
            egui::pos2(center.x, art_center.y + 94.0),
            egui::Align2::CENTER_CENTER,
            subtitle,
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
            MUTED,
        );

        // Placeholder waveform under the title.
        let bars = 56usize;
        let wave_w = (rect.width() - 140.0).clamp(180.0, 520.0);
        let left = center.x - wave_w / 2.0;
        let base_y = art_center.y + 130.0;
        let seed: u32 = title.bytes().fold(7u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
        for k in 0..bars {
            if base_y + 18.0 > rect.bottom() {
                break;
            }
            let t = k as f32 / bars as f32;
            let x = left + t * wave_w;
            let static_h = 0.25 + (((seed as f32 * 0.013 + k as f32 * 0.7).sin() * 0.5 + 0.5) * 0.55);
            let pulse = if animate {
                (phase + k as f32 * 0.35).sin().abs() * 0.35
            } else {
                0.0
            };
            let h = 5.0 + (static_h + pulse).min(1.0) * 26.0;
            let alpha = if self.playing { 210 } else { 90 };
            painter.line_segment(
                [egui::pos2(x, base_y - h / 2.0), egui::pos2(x, base_y + h / 2.0)],
                Stroke::new(2.2_f32, Color32::from_rgba_unmultiplied(96, 205, 255, alpha)),
            );
        }
    }

    fn draw_transport(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        compact: bool,
        fullscreen: bool,
    ) {
        let available = ui.available_width();
        ui.add_space(6.0);
        // Timeline row: scrubbable slider and timestamps.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add_space(10.0);
            let time_text = format!(
                "{} / {}",
                format_time(self.position),
                format_time(self.duration)
            );
            let time_w = 98.0;
            let slider_w = (available - time_w - 46.0).max(90.0);
            ui.spacing_mut().slider_width = slider_w;
            let enabled = self.current.is_some() && self.duration > 0.0;
            let mut pos = self.position.clamp(0.0, self.duration.max(0.0));
            let range_max = if self.duration > 0.0 { self.duration } else { 1.0 };
            let resp = ui.add_enabled(
                enabled,
                egui::Slider::new(&mut pos, 0.0..=range_max).show_value(false),
            );
            self.scrubbing = resp.dragged();
            if enabled && (resp.changed() || resp.dragged()) {
                self.position = pos.clamp(0.0, self.duration);
                let _ = self.send_js(&format!("window.playerSeek({:.3});", self.position));
            }
            ui.add_space(4.0);
            ui.label(RichText::new(time_text).size(11.0).color(MUTED));
        });
        ui.add_space(4.0);

        let title_text = self
            .current_path()
            .map(|p| file_name(&p))
            .unwrap_or_else(|| "Nothing playing".to_string());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);
            ui.add_space(10.0);

            if !compact {
                let left_w = (available * 0.17).clamp(120.0, 180.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, 38.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(shorten(&title_text, 20))
                                .size(12.5)
                                .strong()
                                .color(TEXT),
                        );
                        let (line, color) = if self.error.is_some() {
                            ("Playback error".to_string(), WARN)
                        } else {
                            (shorten(&self.status, 28), MUTED)
                        };
                        ui.label(RichText::new(line).size(10.5).color(color));
                    },
                );
            }

            if ui
                .add(toggle_chip("Shuffle", self.shuffle))
                .on_hover_text("Shuffle the playlist")
                .clicked()
            {
                self.shuffle = !self.shuffle;
            }
            if ui
                .add(top_button("Prev"))
                .on_hover_text("Previous track")
                .clicked()
            {
                self.step(-1);
            }
            let play_label = if self.playing && !self.paused {
                "Pause"
            } else {
                "Play"
            };
            if ui
                .add(play_button(play_label))
                .on_hover_text("Play or pause")
                .clicked()
            {
                self.toggle_play();
            }
            if ui
                .add(top_button("Stop"))
                .on_hover_text("Stop")
                .clicked()
            {
                self.stop();
            }
            if ui
                .add(top_button("Next"))
                .on_hover_text("Next track")
                .clicked()
            {
                self.step(1);
            }
            if ui
                .add(toggle_chip("Repeat", self.repeat))
                .on_hover_text("Repeat the playlist")
                .clicked()
            {
                self.repeat = !self.repeat;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let full_label = if fullscreen {
                    "Exit full"
                } else if compact {
                    "Full"
                } else {
                    "Full screen"
                };
                if ui
                    .add(top_button(full_label))
                    .on_hover_text("Toggle fullscreen video")
                    .clicked()
                {
                    self.set_fullscreen(ctx, !fullscreen);
                }
                if ui
                    .add(toggle_chip(if self.mini { "Restore" } else { "Mini" }, self.mini))
                    .on_hover_text("Mini player")
                    .clicked()
                {
                    self.toggle_mini(ctx);
                }
                if !compact {
                    ui.spacing_mut().slider_width = 74.0;
                    let pct = if self.muted {
                        "Muted".to_string()
                    } else {
                        format!("{:.0}%", self.volume * 100.0)
                    };
                    ui.label(RichText::new(pct).size(11.0).color(MUTED));
                    let mut vol = self.volume;
                    let resp = ui.add(egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false));
                    if resp.changed() {
                        self.volume = vol.clamp(0.0, 1.0);
                        self.muted = false;
                        self.send_volume();
                    }
                }
                if ui
                    .add(top_button(if self.muted { "Unmute" } else { "Mute" }))
                    .on_hover_text("Mute or unmute")
                    .clicked()
                {
                    self.muted = !self.muted;
                    self.send_volume();
                    self.status = if self.muted {
                        "Muted".to_string()
                    } else {
                        format!("Volume {:.0}%", self.volume * 100.0)
                    };
                }
            });
        });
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

    fn media_meta(&self) -> String {
        let Some(path) = self.current_path() else {
            return "No media".to_string();
        };
        let ext = extension_of(&path).to_ascii_uppercase();
        let kbps = if self.duration > 0.5 {
            fs::metadata(&path).ok().map(|m| {
                (m.len() as f64 * 8.0 / self.duration / 1000.0).round() as u64
            })
        } else {
            None
        };
        if is_video(&path) {
            if self.video_w > 0 && self.video_h > 0 {
                match kbps {
                    Some(k) => format!("{}x{} | {} kb/s", self.video_w, self.video_h, k),
                    None => format!("{}x{} | {}", self.video_w, self.video_h, ext),
                }
            } else {
                match kbps {
                    Some(k) => format!("{ext} video | {k} kb/s"),
                    None => format!("{ext} video"),
                }
            }
        } else {
            match kbps {
                Some(k) => format!("{ext} audio | {k} kb/s"),
                None => format!("{ext} audio"),
            }
        }
    }
}

fn pos2_center(center: egui::Pos2, dy: f32) -> egui::Pos2 {
    egui::pos2(center.x, center.y + dy)
}

impl eframe::App for PlayerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(request) = self.incoming.try_recv() {
            match request {
                IpcRequest::Activate => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                IpcRequest::Open(paths) => {
                    self.queue_paths(&paths);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }
        self.pump();

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.fullscreen {
                self.set_fullscreen(ctx, false);
            } else if self.mini {
                self.toggle_mini(ctx);
            }
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            let mut files = Vec::new();
            for path in dropped {
                if path.is_dir() {
                    self.open_folder_path(&path);
                    files.clear();
                    break;
                } else if path.is_file() && is_media(&path) {
                    self.add_file(path.clone());
                    files.push(path);
                }
            }
            if let Some(first) = files.first().cloned() {
                self.queue_probe();
                if let Some(i) = self.playlist.iter().position(|p| p == &first) {
                    self.current = Some(i);
                    self.play_current();
                }
            }
        }

        let mini = self.mini;
        let fullscreen = self.fullscreen;
        let chrome = !mini && !fullscreen;

        let mut want_manager = false;
        let mut want_check = false;
        let mut want_open_files = false;
        let mut want_open_folder = false;
        let mut want_add = false;
        let mut want_clear = false;
        let mut clicked_row: Option<usize> = None;

        if chrome {
            egui::TopBottomPanel::top("player_header")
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
                            RichText::new("Titanium Player")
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
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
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
                            },
                        );
                    });
                });

            egui::TopBottomPanel::bottom("player_status")
                .frame(
                    egui::Frame::none()
                        .fill(BG)
                        .inner_margin(egui::Margin::symmetric(14.0, 5.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let (left, color) = if self.registered {
                            (
                                "Open with > Titanium Player: registered".to_string(),
                                ACCENT,
                            )
                        } else {
                            (
                                "Open with > Titanium Player: not registered (use Settings to register)"
                                    .to_string(),
                                MUTED,
                            )
                        };
                        ui.label(RichText::new(shorten(&left, 66)).size(10.5).color(color));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{}  |  v{}",
                                        self.media_meta(),
                                        VERSION
                                    ))
                                    .size(10.5)
                                    .color(MUTED),
                                );
                            },
                        );
                    });
                });
        }

        let margin = if fullscreen { 0.0 } else if mini { 6.0 } else { 12.0 };
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(margin))
            .show(ctx, |ui| {
                if chrome {
                    ui.horizontal(|ui| {
                        if ui.add(top_button("Open file")).clicked() {
                            want_open_files = true;
                        }
                        if ui.add(top_button("Open folder")).clicked() {
                            want_open_folder = true;
                        }
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(6.0);
                        for mode in [
                            ViewMode::Home,
                            ViewMode::Music,
                            ViewMode::Video,
                            ViewMode::Playlists,
                        ] {
                            if ui
                                .add_enabled(
                                    true,
                                    egui::Button::new(
                                        RichText::new(mode.label()).size(12.5).color(
                                            if self.view == mode {
                                                ACCENT
                                            } else {
                                                Color32::from_rgb(206, 220, 238)
                                            },
                                        ),
                                    )
                                    .fill(if self.view == mode {
                                        ACTIVE_FILL
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(if self.view == mode {
                                        Stroke::new(1.0_f32, ACCENT)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .rounding(egui::Rounding::same(6.0))
                                    .min_size(egui::vec2(0.0, 28.0)),
                                )
                                .clicked()
                            {
                                self.view = mode;
                            }
                        }
                    });
                    ui.add_space(8.0);
                }

                let avail_h = ui.available_height();
                let avail_w = ui.available_width();
                let playlist_h = (avail_h * 0.30).clamp(130.0, 194.0);
                let stage_h = if mini || fullscreen {
                    avail_h
                } else {
                    (avail_h - playlist_h - 8.0).max(190.0)
                };
                let stage_w = avail_w;
                let transport_h = if mini { 78.0 } else if fullscreen { 86.0 } else { 94.0 };
                let media_h = (stage_h - transport_h).max(60.0);

                egui::Frame::none()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .rounding(if fullscreen {
                        egui::Rounding::same(0.0)
                    } else {
                        egui::Rounding::same(10.0)
                    })
                    .inner_margin(0.0)
                    .show(ui, |ui| {
                        ui.set_min_size(egui::vec2(stage_w, stage_h));
                        ui.set_max_size(egui::vec2(stage_w, stage_h));
                        let (media_rect, _) = ui.allocate_exact_size(
                            egui::vec2(stage_w, media_h),
                            egui::Sense::hover(),
                        );
                        self.media_rect = media_rect;
                        self.draw_stage(ui, media_rect);

                        let bar_outer = ui.available_rect_before_wrap();
                        let bar_rect =
                            egui::Rect::from_min_size(bar_outer.min, egui::vec2(stage_w, transport_h));
                        ui.painter().rect_filled(
                            bar_rect.shrink2(egui::vec2(6.0, 4.0)),
                            egui::Rounding::same(8.0),
                            Color32::from_rgba_unmultiplied(10, 20, 34, 236),
                        );
                        let compact = mini || stage_w < 800.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(stage_w, transport_h),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_min_size(egui::vec2(stage_w, transport_h));
                                self.draw_transport(ctx, ui, compact, fullscreen);
                            },
                        );
                    });

                if chrome {
                    ui.add_space(8.0);
                    let playlist_w = ui.available_width();
                    egui::Frame::none()
                        .fill(CARD)
                        .stroke(Stroke::new(1.0_f32, LINE))
                        .rounding(egui::Rounding::same(10.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            let inner_w = (playlist_w - 26.0).max(120.0);
                            let inner_h = (playlist_h - 18.0).max(90.0);
                            ui.set_min_size(egui::vec2(inner_w, inner_h));
                            ui.set_max_size(egui::vec2(inner_w, inner_h));
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Playlist")
                                        .size(13.0)
                                        .strong()
                                        .color(ACCENT),
                                );
                                ui.label(
                                    RichText::new(format!("- {} files", self.playlist.len()))
                                        .size(11.0)
                                        .color(MUTED),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(top_button("Clear"))
                                            .on_hover_text("Clear the playlist")
                                            .clicked()
                                        {
                                            want_clear = true;
                                        }
                                        if ui
                                            .add(top_button("+"))
                                            .on_hover_text("Add media files")
                                            .clicked()
                                        {
                                            want_add = true;
                                        }
                                    },
                                );
                            });
                            ui.add_space(4.0);
                            let list_h = (inner_h - 30.0).max(40.0);
                            egui::ScrollArea::vertical()
                                .id_salt("titanium_player_playlist")
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show(ui, |ui| {
                                    let mut shown = 0usize;
                                    if self.playlist.is_empty() {
                                        ui.label(
                                            RichText::new(
                                                "No files yet. Press Open file, Open folder, +, or drop audio and video files here.",
                                            )
                                            .size(12.0)
                                            .color(MUTED),
                                        );
                                    }
                                    for (i, path) in self.playlist.iter().enumerate() {
                                        if !self.view.shows(path) {
                                            continue;
                                        }
                                        shown += 1;
                                        let active = self.current == Some(i);
                                        let kind = if is_video(path) { "VIDEO" } else { "AUDIO" };
                                        let label = format!(
                                            "{:>2}. [{}] {}",
                                            i + 1,
                                            kind,
                                            shorten(&file_name(path), 62)
                                        );
                                        let dur = if active && self.duration > 0.0 {
                                            format_time(self.duration)
                                        } else {
                                            match self.durations.get(path) {
                                                Some(d) if *d > 0.0 => format_time(*d),
                                                _ => "--:--".to_string(),
                                            }
                                        };
                                        let row_w = ui.available_width();
                                        let frame = egui::Frame::none()
                                            .fill(if active {
                                                ACTIVE_FILL
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .stroke(if active {
                                                Stroke::new(1.0_f32, ACCENT)
                                            } else {
                                                Stroke::NONE
                                            })
                                            .rounding(egui::Rounding::same(6.0))
                                            .inner_margin(egui::Margin::symmetric(8.0, 4.0));
                                        let row = frame.show(ui, |ui| {
                                            ui.set_width((row_w - 16.0).max(80.0));
                                            ui.horizontal(|ui| {
                                                let text_color = if active {
                                                    ACCENT
                                                } else {
                                                    TEXT
                                                };
                                                ui.label(
                                                    RichText::new(label)
                                                        .size(12.5)
                                                        .strong()
                                                        .color(text_color),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if active
                                                            && self.playing
                                                            && !self.paused
                                                        {
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "Playing | {} / {}",
                                                                    format_time(self.position),
                                                                    format_time(self.duration)
                                                                ))
                                                                .size(10.5)
                                                                .color(ACCENT),
                                                            );
                                                        } else if active
                                                            && self.error.is_some()
                                                        {
                                                            ui.label(
                                                                RichText::new("Error")
                                                                    .size(10.5)
                                                                    .color(WARN),
                                                            );
                                                        } else if active && self.playing {
                                                            ui.label(
                                                                RichText::new("Paused")
                                                                    .size(10.5)
                                                                    .color(ACCENT),
                                                            );
                                                        }
                                                        ui.label(
                                                            RichText::new(dur)
                                                                .size(10.5)
                                                                .color(MUTED),
                                                        );
                                                    },
                                                );
                                            });
                                        });
                                        let resp = row
                                            .response
                                            .interact(egui::Sense::click())
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if resp.clicked() {
                                            clicked_row = Some(i);
                                        }
                                    }
                                    if self.playlist.is_empty() && shown == 0 {
                                        // Hint already shown above.
                                    } else if shown == 0 {
                                        ui.label(
                                            RichText::new(format!(
                                                "No {} files in this view.",
                                                self.view.label().to_ascii_lowercase()
                                            ))
                                            .size(12.0)
                                            .color(MUTED),
                                        );
                                    }
                                });
                        });
                }
            });

        if let Some(i) = clicked_row {
            self.current = Some(i);
            self.play_current();
        }
        if want_open_files {
            self.open_files();
        }
        if want_open_folder {
            self.open_folder();
        }
        if want_add {
            self.add_files_dialog();
        }
        if want_clear {
            self.clear_playlist();
        }

        self.update_web_bounds(ctx);

        if self.show_settings {
            let mut open = self.show_settings;
            let mut want_register = false;
            let mut want_unregister = false;
            let mut want_defaults = false;
            let detail = self.integration_detail.clone();
            let registered = self.registered;
            let backend_line = match (&self.web, &self.backend_error) {
                (Some(_), _) => "Embedded engine: WebView2 is loaded and ready.".to_string(),
                (None, Some(err)) => format!("Embedded engine: not available. {err}"),
                (None, None) => "Embedded engine: not available.".to_string(),
            };
            egui::Window::new("Titanium Player settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(460.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Titanium Player")
                            .size(17.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(format!("Version {VERSION}"));
                    ui.label(
                        RichText::new(
                            "Audio and video play inside this window with the embedded WebView2 engine. Files are not handed to another player; codec or container gaps are shown in the stage.",
                        )
                        .size(12.0)
                        .color(MUTED),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new(backend_line).size(11.5).color(MUTED));
                    ui.label(
                        RichText::new(
                            "Usually supported: MP3, WAV, OGG, FLAC, AAC/M4A, MP4/H.264, WebM. Some WMA, AIFF, MKV, AVI, MPEG or FLV codecs may need extra Windows codecs.",
                        )
                        .size(10.5)
                        .color(MUTED),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Open with > Titanium Player")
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
                            brand::app_data_dir(brand::PLAYER_DIR).display()
                        ))
                        .size(10.5)
                        .color(MUTED),
                    );
                    ui.label(
                        RichText::new(
                            "Tip: press Escape to leave fullscreen or restore the mini player.",
                        )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_times() {
        assert_eq!(format_time(0.0), "00:00");
        assert_eq!(format_time(48.9), "00:48");
        assert_eq!(format_time(312.0), "05:12");
        assert_eq!(format_time(3725.0), "1:02:05");
        assert_eq!(format_time(f64::NAN), "00:00");
    }

    #[test]
    fn classifies_media_extensions() {
        assert!(is_audio(Path::new("song.MP3")));
        assert!(is_audio(Path::new("track.flac")));
        assert!(!is_audio(Path::new("clip.mp4")));
        assert!(is_video(Path::new("clip.mp4")));
        assert!(is_video(Path::new("movie.MKV")));
        assert!(!is_media(Path::new("notes.txt")));
    }

    #[test]
    fn encodes_file_urls() {
        let url = file_url(Path::new(r"C:\Users\Test User\My Music\song #1.mp3"));
        assert_eq!(
            url,
            "file:///C:/Users/Test%20User/My%20Music/song%20%231.mp3"
        );
    }

    #[test]
    fn wraps_long_error_text() {
        let lines = wrap_lines("one two three four five", 9);
        assert_eq!(lines, vec!["one two", "three", "four five"]);
    }

    #[test]
    fn view_modes_filter_by_kind() {
        assert!(ViewMode::Home.shows(Path::new("a.mp3")));
        assert!(ViewMode::Music.shows(Path::new("a.mp3")));
        assert!(!ViewMode::Music.shows(Path::new("a.mp4")));
        assert!(ViewMode::Video.shows(Path::new("a.mp4")));
        assert!(!ViewMode::Video.shows(Path::new("a.mp3")));
    }
}
