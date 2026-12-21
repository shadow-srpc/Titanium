//! Titanium Notes: a tabbed Windows notepad in the Titanium Apps suite.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

use eframe::egui::{self, Color32, RichText, Stroke};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const IPC_PORT: u16 = 47823;

const OPEN_WITH_EXTS: &[&str] = &["txt", "md", "log", "json", "csv", "ini"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum NoteTheme {
    Blue,
    Dark,
    Light,
    Black,
}

impl Default for NoteTheme {
    fn default() -> Self {
        NoteTheme::Blue
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum NoteFont {
    UbuntuLight,
    SegoeUi,
    Consolas,
    Arial,
}

impl Default for NoteFont {
    fn default() -> Self {
        NoteFont::UbuntuLight
    }
}

impl NoteFont {
    fn label(self) -> &'static str {
        match self {
            NoteFont::UbuntuLight => "Ubuntu Light",
            NoteFont::SegoeUi => "Segoe UI",
            NoteFont::Consolas => "Consolas",
            NoteFont::Arial => "Arial",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct NoteSettings {
    theme: NoteTheme,
    font: NoteFont,
    font_size: f32,
    wrap: bool,
    show_status_bar: bool,
    markdown_preview: bool,
}

impl Default for NoteSettings {
    fn default() -> Self {
        Self {
            theme: NoteTheme::Blue,
            font: NoteFont::UbuntuLight,
            font_size: 15.0,
            wrap: true,
            show_status_bar: true,
            markdown_preview: false,
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    card: Color32,
    accent: Color32,
    muted: Color32,
    line: Color32,
    control: Color32,
    hover: Color32,
    ink: Color32,
    text: Color32,
    dark: bool,
}

fn palette(theme: NoteTheme) -> Palette {
    match theme {
        NoteTheme::Blue => Palette {
            bg: Color32::from_rgb(13, 24, 38),
            card: Color32::from_rgb(22, 34, 50),
            accent: Color32::from_rgb(96, 205, 255),
            muted: Color32::from_rgb(160, 176, 196),
            line: Color32::from_rgb(42, 60, 84),
            control: Color32::from_rgb(28, 44, 64),
            hover: Color32::from_rgb(36, 56, 80),
            ink: Color32::from_rgb(12, 18, 28),
            text: Color32::from_rgb(245, 246, 250),
            dark: true,
        },
        NoteTheme::Dark => Palette {
            bg: Color32::from_rgb(32, 32, 32),
            card: Color32::from_rgb(43, 43, 43),
            accent: Color32::from_rgb(96, 205, 255),
            muted: Color32::from_rgb(160, 160, 160),
            line: Color32::from_rgb(69, 71, 80),
            control: Color32::from_rgb(44, 47, 57),
            hover: Color32::from_rgb(53, 56, 65),
            ink: Color32::from_rgb(12, 18, 28),
            text: Color32::from_rgb(245, 246, 250),
            dark: true,
        },
        NoteTheme::Light => Palette {
            bg: Color32::from_rgb(243, 243, 243),
            card: Color32::from_rgb(255, 255, 255),
            accent: Color32::from_rgb(0, 103, 192),
            muted: Color32::from_rgb(80, 90, 104),
            line: Color32::from_rgb(200, 205, 215),
            control: Color32::from_rgb(230, 233, 238),
            hover: Color32::from_rgb(218, 222, 230),
            ink: Color32::from_rgb(255, 255, 255),
            text: Color32::from_rgb(20, 24, 32),
            dark: false,
        },
        NoteTheme::Black => Palette {
            bg: Color32::from_rgb(0, 0, 0),
            card: Color32::from_rgb(26, 26, 26),
            accent: Color32::from_rgb(96, 205, 255),
            muted: Color32::from_rgb(160, 160, 160),
            line: Color32::from_rgb(58, 58, 58),
            control: Color32::from_rgb(34, 34, 34),
            hover: Color32::from_rgb(48, 48, 48),
            ink: Color32::from_rgb(12, 18, 28),
            text: Color32::from_rgb(240, 240, 240),
            dark: true,
        },
    }
}

fn apply_visuals(ctx: &egui::Context, p: Palette) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = p.dark;
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.card;
    visuals.override_text_color = Some(p.text);
    visuals.extreme_bg_color = if p.dark {
        Color32::from_rgb(10, 18, 30)
    } else {
        Color32::from_rgb(255, 255, 255)
    };
    visuals.window_stroke = egui::Stroke::new(1.0_f32, p.line);
    visuals.widgets.noninteractive.bg_fill = p.bg;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.line);
    visuals.widgets.inactive.bg_fill = p.control;
    visuals.widgets.inactive.weak_bg_fill = p.control;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.line);
    visuals.widgets.hovered.bg_fill = p.hover;
    visuals.widgets.hovered.weak_bg_fill = p.hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, p.accent);
    visuals.widgets.active.bg_fill = if p.dark {
        Color32::from_rgb(30, 62, 92)
    } else {
        Color32::from_rgb(200, 224, 245)
    };
    visuals.widgets.active.weak_bg_fill = visuals.widgets.active.bg_fill;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.5_f32, p.accent);
    visuals.selection.bg_fill = p.accent;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, Color32::BLACK);
    visuals.hyperlink_color = p.accent;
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
}

fn apply_fonts(ctx: &egui::Context, font: NoteFont) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "ubuntu-light".to_owned(),
        egui::FontData::from_static(include_bytes!(
            "../../payload/fonts/Ubuntu-Light.ttf"
        )),
    );
    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    for (key, file) in [
        ("segoe-ui", "segoeui.ttf"),
        ("consolas", "consola.ttf"),
        ("arial", "arial.ttf"),
    ] {
        if let Ok(bytes) = fs::read(windir.join("Fonts").join(file)) {
            fonts
                .font_data
                .insert(key.to_owned(), egui::FontData::from_owned(bytes));
        }
    }
    let chosen = match font {
        NoteFont::UbuntuLight => "ubuntu-light",
        NoteFont::SegoeUi => "segoe-ui",
        NoteFont::Consolas => "consolas",
        NoteFont::Arial => "arial",
    };
    let family = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    family.retain(|f| f != chosen);
    family.insert(0, chosen.to_owned());
    for fallback in ["ubuntu-light", "segoe-ui"] {
        if fallback != chosen && !family.iter().any(|f| f == fallback) {
            family.push(fallback.to_owned());
        }
    }
    ctx.set_fonts(fonts);
}

fn style(ctx: &egui::Context) {
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
    });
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
    Some(ctx.load_texture("notes-icon", image, egui::TextureOptions::LINEAR))
}

fn notes_data_dir() -> PathBuf {
    brand::app_data_dir(brand::NOTES_DIR)
}

fn settings_path() -> PathBuf {
    notes_data_dir().join("settings.json")
}

fn load_settings() -> NoteSettings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_settings(settings: &NoteSettings) {
    let dir = notes_data_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(dir.join("settings.json"), text);
    }
}

fn remember_file(path: &Path) {
    let dir = notes_data_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join("last-file.txt"), path.to_string_lossy().as_bytes());
}

fn top_button(p: Palette, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(12.5).color(p.text))
        .fill(p.control)
        .stroke(Stroke::new(1.0_f32, p.line))
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 28.0))
}

fn accent_button(p: Palette, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(12.5).strong().color(p.ink))
        .fill(p.accent)
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 28.0))
}

fn version_badge(ui: &mut egui::Ui, p: Palette) {
    egui::Frame::none()
        .fill(Color32::from_rgb(20, 38, 58))
        .stroke(Stroke::new(1.0_f32, p.line))
        .rounding(egui::Rounding::same(5.0))
        .inner_margin(egui::Margin::symmetric(7.0, 1.0))
        .show(ui, |ui| {
            ui.label(RichText::new(format!("v{VERSION}")).size(10.5).color(p.muted));
        });
}

fn status_pill(_p: Palette, registered: bool) -> egui::Button<'static> {
    if registered {
        egui::Button::new(
            RichText::new("✓ Registered: Open with > Titanium Notes")
                .size(11.5)
                .color(Color32::from_rgb(176, 238, 210)),
        )
        .fill(Color32::from_rgb(20, 44, 42))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 110, 86)))
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 26.0))
    } else {
        egui::Button::new(
            RichText::new("Open with > Titanium Notes: not registered")
                .size(11.5)
                .color(Color32::from_rgb(250, 200, 120)),
        )
        .fill(Color32::from_rgb(52, 40, 22))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(130, 92, 40)))
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 26.0))
    }
}

// Windows shell registration. Per-account only and never changes defaults.
fn current_exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from(brand::NOTES_EXE))
}

fn prog_id() -> String {
    format!("{}.Document", brand::NOTES_EXE.trim_end_matches(".exe"))
}

fn app_key() -> String {
    format!("Software\\Classes\\Applications\\{}", brand::NOTES_EXE)
}

fn prog_key() -> String {
    format!("Software\\Classes\\{}", prog_id())
}

fn caps_key() -> &'static str {
    "Software\\Titanium\\Titanium Notes\\Capabilities"
}

fn app_paths_key() -> String {
    format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}",
        brand::NOTES_EXE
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

fn register_open_with(exe: &Path) -> Result<(), String> {
    let exe_text = exe.to_string_lossy().to_string();
    let command = format!("\"{exe_text}\" \"%1\"");
    let icon = format!("\"{exe_text}\",0");
    let app = app_key();
    let prog = prog_id();
    let prog_path = prog_key();
    let caps = caps_key();
    set_reg_value(&app, None, "Titanium Notes")?;
    set_reg_value(&app, Some("FriendlyAppName"), "Titanium Notes")?;
    set_reg_value(&app, Some("ApplicationName"), "Titanium Notes")?;
    set_reg_value(&app, Some("ApplicationIcon"), &icon)?;
    set_reg_value(&format!("{app}\\DefaultIcon"), None, &icon)?;
    set_reg_value(
        &format!("{app}\\shell\\open\\command"),
        None,
        &command,
    )?;
    set_reg_value(&prog_path, None, "Titanium Notes document")?;
    set_reg_value(&prog_path, Some("FriendlyTypeName"), "Titanium Notes document")?;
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
    set_reg_value(caps, Some("ApplicationName"), "Titanium Notes")?;
    set_reg_value(
        caps,
        Some("ApplicationDescription"),
        "Edit text and Markdown files with Titanium Notes.",
    )?;
    set_reg_value(caps, Some("ApplicationIcon"), &icon)?;
    set_reg_value(
        "Software\\RegisteredApplications",
        Some("Titanium Notes"),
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
            let name = wide("Titanium Notes");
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
    let expected = format!("\"{}\" \"%1\"", exe.display());
    let app = app_key();
    let command = read_reg_value(&format!("{app}\\shell\\open\\command"), None);
    let txt = read_reg_value(&format!("{app}\\SupportedTypes"), Some(".txt"));
    let md = read_reg_value(&format!("{app}\\SupportedTypes"), Some(".md"));
    match command {
        Some(cmd) if cmd.trim().eq_ignore_ascii_case(&expected) && txt.is_some() && md.is_some() => (
            true,
            "Registered for this copy. Right-click > Open with > Titanium Notes is available."
                .to_string(),
        ),
        Some(cmd) if cmd.trim().eq_ignore_ascii_case(&expected) => (
            false,
            "The command is registered, but the file types are incomplete. Press Register to refresh."
                .to_string(),
        ),
        Some(cmd) if !cmd.trim().is_empty() => (
            false,
            format!(
                "Registered to another copy: {cmd}. Press Register to refresh it for this copy."
            ),
        ),
        _ => (
            false,
            "Not registered. Press Register Open with to add it to the right-click Open with menu."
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

#[cfg(windows)]
fn print_file(path: &Path) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let verb = wide("print");
    let file: Vec<u16> = path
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
    result as isize > 32
}

#[cfg(not(windows))]
fn print_file(path: &Path) -> bool {
    Command::new("lp").arg(path).spawn().is_ok()
}

fn local_time_string() -> String {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        format!(
            "{:02}:{:02} {:04}-{:02}-{:02}",
            t.wHour, t.wMinute, t.wYear, t.wMonth, t.wDay
        )
    }
    #[cfg(not(windows))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let day = secs % 86400;
        format!(
            "{:02}:{:02} 1970-01-01",
            (day / 3600) % 24,
            (day % 3600) / 60
        )
    }
}

fn current_initial_paths() -> Vec<PathBuf> {
    std::env::args_os()
        .skip(1)
        .filter_map(|arg| {
            let text = arg.to_string_lossy();
            if text.starts_with('-') {
                return None;
            }
            let path = PathBuf::from(&arg);
            path.is_file().then_some(path)
        })
        .collect()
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

fn spawn_path_server(ctx: egui::Context, tx: mpsc::Sender<PathBuf>) {
    std::thread::spawn(move || {
        let addr = SocketAddr::from(([127, 0, 0, 1], IPC_PORT));
        let Ok(listener) = TcpListener::bind(addr) else {
            return;
        };
        for stream in listener.incoming().flatten() {
            let reader = BufReader::new(stream);
            for line in reader.lines().map_while(Result::ok) {
                let text = line.trim();
                if !text.is_empty() {
                    let _ = tx.send(PathBuf::from(text));
                    ctx.request_repaint();
                }
            }
        }
    });
}

fn main() -> eframe::Result<()> {
    let title = "Titanium Notes".to_string();
    let initial = current_initial_paths();
    if !initial.is_empty() && forward_to_running(&initial) {
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([960.0, 680.0])
        .with_min_inner_size([560.0, 400.0]);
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
            Ok(Box::new(NotesApp::new(cc.egui_ctx.clone(), initial)))
        }),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineEnding {
    Crlf,
    Lf,
}

impl LineEnding {
    fn label(self) -> &'static str {
        match self {
            LineEnding::Crlf => "CRLF",
            LineEnding::Lf => "LF",
        }
    }
}

fn decode_text(bytes: &[u8]) -> (String, LineEnding, bool) {
    let (bom, data) = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (true, &bytes[3..])
    } else {
        (false, bytes)
    };
    let raw = String::from_utf8_lossy(data).into_owned();
    let crlf = raw.contains("\r\n");
    let text = raw.replace("\r\n", "\n").replace('\r', "\n");
    (
        text,
        if crlf { LineEnding::Crlf } else { LineEnding::Lf },
        bom,
    )
}

fn encode_text(text: &str, ending: LineEnding, bom: bool) -> Vec<u8> {
    let body = match ending {
        LineEnding::Crlf => text.replace('\n', "\r\n"),
        LineEnding::Lf => text.to_string(),
    };
    let mut out = Vec::new();
    if bom {
        out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    }
    out.extend_from_slice(body.as_bytes());
    out
}

struct Doc {
    text: String,
    path: Option<PathBuf>,
    dirty: bool,
    line_ending: LineEnding,
    bom: bool,
    undo_stack: Vec<String>,
    redo_stack: Vec<String>,
}

impl Doc {
    fn new() -> Self {
        Self {
            text: String::new(),
            path: None,
            dirty: false,
            line_ending: LineEnding::Crlf,
            bom: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    fn load(path: PathBuf) -> Result<Self, String> {
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        let (text, line_ending, bom) = decode_text(&bytes);
        Ok(Self {
            text,
            path: Some(path),
            dirty: false,
            line_ending,
            bom,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".to_string())
    }

    fn is_markdown(&self) -> bool {
        self.path
            .as_ref()
            .and_then(|p| p.extension())
            .map(|e| {
                let e = e.to_string_lossy();
                e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown")
            })
            .unwrap_or(false)
    }

    fn record_undo(&mut self, before: String) {
        if self.undo_stack.last().map(|s| s.as_str()) != Some(before.as_str()) {
            self.undo_stack.push(before);
            if self.undo_stack.len() > 100 {
                self.undo_stack.remove(0);
            }
        }
        self.redo_stack.clear();
    }

    fn undo(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(std::mem::replace(&mut self.text, previous));
        self.dirty = true;
        true
    }

    fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(std::mem::replace(&mut self.text, next));
        self.dirty = true;
        true
    }
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(i, _)| i)
        .unwrap_or(text.len())
}

fn slice_chars(text: &str, start: usize, end: usize) -> &str {
    let a = char_to_byte(text, start.min(end));
    let b = char_to_byte(text, start.max(end));
    &text[a..b]
}

fn replace_chars(
    text: &str,
    start: usize,
    end: usize,
    replacement: &str,
) -> (String, usize) {
    let (a, b) = if start <= end { (start, end) } else { (end, start) };
    let a_byte = char_to_byte(text, a);
    let b_byte = char_to_byte(text, b);
    let mut out = String::with_capacity(text.len() + replacement.len());
    out.push_str(&text[..a_byte]);
    out.push_str(replacement);
    out.push_str(&text[b_byte..]);
    let cursor = a + replacement.chars().count();
    (out, cursor)
}

fn line_start_char(text: &str, line_number: usize) -> usize {
    if line_number <= 1 {
        return 0;
    }
    let mut line = 1usize;
    let mut index = 0usize;
    for ch in text.chars() {
        if line >= line_number {
            break;
        }
        index += 1;
        if ch == '\n' {
            line += 1;
        }
    }
    index
}

fn line_col_at(text: &str, char_index: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    for (n, ch) in text.chars().enumerate() {
        if n >= char_index {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn chars_equal(a: char, b: char, match_case: bool) -> bool {
    if match_case {
        a == b
    } else {
        a.to_lowercase().eq(b.to_lowercase())
    }
}

fn find_matches(text: &str, needle: &str, match_case: bool) -> Vec<(usize, usize)> {
    let hay: Vec<char> = text.chars().collect();
    let ndl: Vec<char> = needle.chars().collect();
    let mut out = Vec::new();
    if ndl.is_empty() || ndl.len() > hay.len() {
        return out;
    }
    let mut i = 0usize;
    while i + ndl.len() <= hay.len() {
        let hit = (0..ndl.len()).all(|j| chars_equal(hay[i + j], ndl[j], match_case));
        if hit {
            out.push((i, i + ndl.len()));
            i += ndl.len();
        } else {
            i += 1;
        }
    }
    out
}

fn parse_inline(line: &str) -> Vec<(String, bool, bool, bool)> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut bold = false;
    let mut italic = false;
    let mut code = false;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            flush_md(&mut out, &mut buf, bold, italic, code);
            code = !code;
            i += 1;
            continue;
        }
        if !code && c == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            flush_md(&mut out, &mut buf, bold, italic, code);
            bold = !bold;
            i += 2;
            continue;
        }
        if !code && c == '*' {
            flush_md(&mut out, &mut buf, bold, italic, code);
            italic = !italic;
            i += 1;
            continue;
        }
        buf.push(c);
        i += 1;
    }
    flush_md(&mut out, &mut buf, bold, italic, code);
    out
}

fn flush_md(
    out: &mut Vec<(String, bool, bool, bool)>,
    buf: &mut String,
    bold: bool,
    italic: bool,
    code: bool,
) {
    if !buf.is_empty() {
        out.push((std::mem::take(buf), bold, italic, code));
    }
}

fn render_inline(ui: &mut egui::Ui, text: &str, p: Palette, size: f32) {
    ui.spacing_mut().item_spacing.x = 0.0;
    for (segment, bold, italic, code) in parse_inline(text) {
        let mut rich = RichText::new(segment)
            .size(if code { (size - 0.5).max(9.0) } else { size })
            .color(if code { p.accent } else { p.text });
        if bold {
            rich = rich.strong();
        }
        if italic {
            rich = rich.italics();
        }
        if code {
            rich = rich.monospace().background_color(p.control);
        }
        ui.add(egui::Label::new(rich).wrap());
    }
}

fn preview_ui(ui: &mut egui::Ui, text: &str, p: Palette, font_size: f32, height: f32) {
    egui::ScrollArea::vertical()
        .id_salt("notes_md_preview_scroll")
        .auto_shrink([false, false])
        .max_height(height)
        .show(ui, |ui| {
            egui::Frame::none()
                .inner_margin(egui::Margin {
                    left: 20.0,
                    right: 20.0,
                    top: 14.0,
                    bottom: 14.0,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let lines: Vec<&str> = text.split('\n').collect();
                    let mut i = 0usize;
                    while i < lines.len() {
                        let raw = lines[i];
                        let trimmed = raw.trim_start();
                        if trimmed.starts_with("```") {
                            let mut code_lines = Vec::new();
                            i += 1;
                            while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                                code_lines.push(lines[i]);
                                i += 1;
                            }
                            i += 1;
                            egui::Frame::none()
                                .fill(p.bg)
                                .stroke(Stroke::new(1.0_f32, p.line))
                                .rounding(egui::Rounding::same(6.0))
                                .inner_margin(8.0)
                                .show(ui, |ui| {
                                    for code_line in code_lines {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(code_line)
                                                    .monospace()
                                                    .size((font_size - 1.0).max(9.0))
                                                    .color(p.text),
                                            )
                                            .wrap(),
                                        );
                                    }
                                });
                            ui.add_space(4.0);
                            continue;
                        }
                        let heading = trimmed.chars().take_while(|c| *c == '#').count();
                        if (1..=6).contains(&heading)
                            && trimmed.chars().nth(heading) == Some(' ')
                        {
                            let content = trimmed[heading + 1..].trim();
                            let size = font_size + (6 - heading) as f32 * 2.5;
                            ui.add(
                                egui::Label::new(
                                    RichText::new(content)
                                        .size(size)
                                        .strong()
                                        .color(p.accent),
                                )
                                .wrap(),
                            );
                            ui.add_space(2.0);
                        } else if trimmed == "---" || trimmed == "***" || trimmed == "___" {
                            ui.separator();
                        } else if let Some(rest) = trimmed
                            .strip_prefix("- ")
                            .or_else(|| trimmed.strip_prefix("* "))
                            .or_else(|| trimmed.strip_prefix("+ "))
                        {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("•  ").size(font_size).color(p.accent));
                                render_inline(ui, rest, p, font_size);
                            });
                        } else if let Some(rest) = trimmed.strip_prefix("> ") {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("│  ").size(font_size).color(p.accent));
                                render_inline(ui, rest, p, font_size);
                            });
                        } else if trimmed.is_empty() {
                            ui.add_space((font_size * 0.55).max(4.0));
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                render_inline(ui, raw, p, font_size);
                            });
                        }
                        i += 1;
                    }
                });
        });
}

#[derive(Clone, Copy)]
enum UiAction {
    NewTab,
    Open,
    Save,
    SaveAs,
    Print,
    Exit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    Find,
    Replace,
    Goto,
    SelectAll,
    TimeDate,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleWrap,
    ToggleStatus,
    ToggleMarkdown,
    Register,
    RemoveRegistration,
    OpenDefaultApps,
    OpenSettings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    CloseTab(usize),
    Quit,
}

#[derive(Clone, Copy)]
struct EditorOutcome {
    changed: bool,
    id: Option<egui::Id>,
    selection: Option<(usize, usize)>,
    cursor: Option<usize>,
}

impl Default for EditorOutcome {
    fn default() -> Self {
        Self {
            changed: false,
            id: None,
            selection: None,
            cursor: None,
        }
    }
}

struct NotesApp {
    docs: Vec<Doc>,
    active: usize,
    settings: NoteSettings,
    show_settings: bool,
    show_find: bool,
    find_text: String,
    replace_text: String,
    match_case: bool,
    focus_find: bool,
    focus_replace: bool,
    show_goto: bool,
    goto_text: String,
    focus_goto: bool,
    status: String,
    pending: Pending,
    allow_close: bool,
    cursor_line: usize,
    cursor_col: usize,
    cursor_char: usize,
    selection: Option<(usize, usize)>,
    pending_cursor: Option<(usize, usize)>,
    editor_id: Option<egui::Id>,
    applied_theme: NoteTheme,
    applied_font: NoteFont,
    registered: bool,
    integration_detail: String,
    icon: Option<egui::TextureHandle>,
    incoming: mpsc::Receiver<PathBuf>,
}

impl NotesApp {
    fn new(ctx: egui::Context, initial_paths: Vec<PathBuf>) -> Self {
        let _ = fs::create_dir_all(notes_data_dir());
        let settings = load_settings();
        apply_visuals(&ctx, palette(settings.theme));
        apply_fonts(&ctx, settings.font);
        let mut docs = Vec::new();
        let mut first_status = String::new();
        for path in initial_paths {
            match Doc::load(path.clone()) {
                Ok(doc) => {
                    remember_file(&path);
                    docs.push(doc);
                    first_status = format!("Opened {}", path.display());
                }
                Err(e) => first_status = format!("Could not open {}: {e}", path.display()),
            }
        }
        if docs.is_empty() {
            docs.push(Doc::new());
            if first_status.is_empty() {
                first_status = "New note".to_string();
            }
        }
        let (incoming_tx, incoming_rx) = mpsc::channel();
        spawn_path_server(ctx.clone(), incoming_tx);
        let exe = current_exe_path();
        let (registered, integration_detail) = integration_status(&exe);
        Self {
            docs,
            active: 0,
            applied_theme: settings.theme,
            applied_font: settings.font,
            settings,
            show_settings: false,
            show_find: false,
            find_text: String::new(),
            replace_text: String::new(),
            match_case: false,
            focus_find: false,
            focus_replace: false,
            show_goto: false,
            goto_text: String::new(),
            focus_goto: false,
            status: first_status,
            pending: Pending::None,
            allow_close: false,
            cursor_line: 1,
            cursor_col: 1,
            cursor_char: 0,
            selection: None,
            pending_cursor: None,
            editor_id: None,
            registered,
            integration_detail,
            icon: icon_texture(&ctx),
            incoming: incoming_rx,
        }
    }

    fn title(&self) -> String {
        let doc = &self.docs[self.active];
        format!(
            "{}{} - Titanium Notes",
            if doc.dirty { "• " } else { "" },
            doc.name()
        )
    }

    fn any_dirty(&self) -> bool {
        self.docs.iter().any(|d| d.dirty)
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
                let list = OPEN_WITH_EXTS
                    .iter()
                    .map(|e| format!(".{e}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.status = format!(
                    "Registered in Windows: Open with > Titanium Notes for {list}"
                );
            }
            Err(e) => {
                self.refresh_integration();
                self.status = format!("Open with registration failed: {e}");
            }
        }
    }

    fn remove_integration(&mut self) {
        match unregister_open_with() {
            Ok(()) => {
                self.refresh_integration();
                self.status = "Removed the Open with entry for Titanium Notes.".to_string();
            }
            Err(e) => {
                self.refresh_integration();
                self.status = format!("Could not remove Open with registration: {e}");
            }
        }
    }

    fn save_text_to(&mut self, idx: usize, path: PathBuf) -> bool {
        let bytes = encode_text(
            &self.docs[idx].text,
            self.docs[idx].line_ending,
            self.docs[idx].bom,
        );
        match fs::write(&path, bytes) {
            Ok(()) => {
                remember_file(&path);
                self.docs[idx].path = Some(path.clone());
                self.docs[idx].dirty = false;
                self.status = format!("Saved {}", path.display());
                true
            }
            Err(e) => {
                self.status = format!("Could not save: {e}");
                false
            }
        }
    }

    fn save_doc(&mut self, idx: usize) -> bool {
        if let Some(path) = self.docs[idx].path.clone() {
            self.save_text_to(idx, path)
        } else {
            self.save_doc_as(idx)
        }
    }

    fn save_doc_as(&mut self, idx: usize) -> bool {
        let suggested = self.docs[idx]
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled.txt".to_string());
        let dialog = rfd::FileDialog::new()
            .add_filter(
                "Notes and text files",
                &["txt", "md", "markdown", "log", "json", "csv", "ini"],
            )
            .add_filter("All files", &["*"])
            .set_file_name(suggested);
        let Some(mut path) = dialog.save_file() else {
            return false;
        };
        if path.extension().is_none() {
            path.set_extension("txt");
        }
        self.save_text_to(idx, path)
    }

    fn save_all(&mut self) -> bool {
        for i in 0..self.docs.len() {
            if self.docs[i].dirty && !self.save_doc(i) {
                return false;
            }
        }
        true
    }

    fn new_tab(&mut self) {
        self.docs.push(Doc::new());
        self.active = self.docs.len() - 1;
        self.selection = None;
        self.cursor_char = 0;
        self.pending_cursor = None;
        self.update_line_col();
        self.status = "New tab".to_string();
    }

    fn open_path(&mut self, path: PathBuf) {
        let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if let Some(i) = self.docs.iter().position(|d| {
            d.path
                .as_ref()
                .map(|p| fs::canonicalize(p).unwrap_or_else(|_| p.clone()))
                == Some(canonical.clone())
        }) {
            self.active = i;
            self.selection = None;
            self.pending_cursor = None;
            self.update_line_col();
            self.status = format!("Switched to {}", path.display());
            return;
        }
        match Doc::load(path.clone()) {
            Ok(doc) => {
                remember_file(&path);
                self.docs.push(doc);
                self.active = self.docs.len() - 1;
                self.selection = None;
                self.cursor_char = 0;
                self.pending_cursor = None;
                self.update_line_col();
                self.status = format!("Opened {}", path.display());
            }
            Err(e) => self.status = format!("Could not open: {e}"),
        }
    }

    fn open_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                "Notes and text files",
                &["txt", "md", "markdown", "log", "json", "csv", "ini", "xml"],
            )
            .add_filter("All files", &["*"])
            .pick_files();
        if let Some(paths) = picked {
            for path in paths {
                self.open_path(path);
            }
        }
    }

    fn close_tab_now(&mut self, idx: usize) {
        if idx >= self.docs.len() {
            return;
        }
        self.docs.remove(idx);
        if self.docs.is_empty() {
            self.docs.push(Doc::new());
            self.active = 0;
        } else if self.active >= self.docs.len() {
            self.active = self.docs.len() - 1;
        } else if self.active > idx {
            self.active -= 1;
        }
        self.selection = None;
        self.pending_cursor = None;
        let len = self.docs[self.active].text.chars().count();
        self.cursor_char = self.cursor_char.min(len);
        self.update_line_col();
    }

    fn request_close_tab(&mut self, idx: usize) {
        if idx >= self.docs.len() {
            return;
        }
        if self.docs[idx].dirty {
            self.pending = Pending::CloseTab(idx);
        } else {
            self.close_tab_now(idx);
        }
    }

    fn update_line_col(&mut self) {
        let text = &self.docs[self.active].text;
        let (line, col) = line_col_at(text, self.cursor_char);
        self.cursor_line = line;
        self.cursor_col = col;
    }

    fn selection_or_cursor(&self) -> (usize, usize) {
        let len = self.docs[self.active].text.chars().count();
        if let Some((a, b)) = self.selection {
            let a = a.min(len);
            let b = b.min(len);
            (a.min(b), a.max(b))
        } else {
            let c = self.cursor_char.min(len);
            (c, c)
        }
    }

    fn insert_text(&mut self, text: &str, status: &str) {
        let idx = self.active;
        let (start, end) = self.selection_or_cursor();
        let source = self.docs[idx].text.clone();
        let (new_text, new_cursor) = replace_chars(&source, start, end, text);
        let doc = &mut self.docs[idx];
        doc.record_undo(source);
        doc.text = new_text;
        doc.dirty = true;
        self.selection = None;
        self.cursor_char = new_cursor;
        self.pending_cursor = Some((new_cursor, new_cursor));
        self.status = status.to_string();
        self.update_line_col();
    }

    fn copy_selection(&mut self, ctx: &egui::Context) -> bool {
        let Some((start, end)) = self.selection else {
            self.status = "Select text to copy.".to_string();
            return false;
        };
        if start == end {
            self.status = "Select text to copy.".to_string();
            return false;
        }
        let selected = slice_chars(&self.docs[self.active].text, start, end).to_string();
        ctx.copy_text(selected.clone());
        self.status = format!("Copied {} characters.", selected.chars().count());
        true
    }

    fn cut_selection(&mut self, ctx: &egui::Context) {
        let Some((start, end)) = self.selection else {
            self.status = "Select text to cut.".to_string();
            return;
        };
        if start == end {
            self.status = "Select text to cut.".to_string();
            return;
        }
        let selected = slice_chars(&self.docs[self.active].text, start, end).to_string();
        ctx.copy_text(selected);
        self.insert_text("", "Cut to clipboard.");
    }

    fn paste_clipboard(&mut self) {
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
            Ok(text) => {
                let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
                if normalized.is_empty() {
                    self.status = "The clipboard is empty.".to_string();
                } else {
                    self.insert_text(&normalized, "Pasted from clipboard.");
                }
            }
            Err(e) => self.status = format!("Could not read the clipboard: {e}"),
        }
    }

    fn delete_selection_or_char(&mut self) {
        let idx = self.active;
        let len = self.docs[idx].text.chars().count();
        if let Some((start, end)) = self.selection {
            if start != end {
                let source = self.docs[idx].text.clone();
                let (new_text, cursor) = replace_chars(&source, start, end, "");
                let doc = &mut self.docs[idx];
                doc.record_undo(source);
                doc.text = new_text;
                doc.dirty = true;
                self.selection = None;
                self.cursor_char = cursor;
                self.pending_cursor = Some((cursor, cursor));
                self.status = "Deleted selection.".to_string();
                self.update_line_col();
                return;
            }
        }
        let cursor = self.cursor_char.min(len);
        if cursor < len {
            let source = self.docs[idx].text.clone();
            let (new_text, new_cursor) = replace_chars(&source, cursor, cursor + 1, "");
            let doc = &mut self.docs[idx];
            doc.record_undo(source);
            doc.text = new_text;
            doc.dirty = true;
            self.selection = None;
            self.cursor_char = new_cursor;
            self.pending_cursor = Some((new_cursor, new_cursor));
            self.status = "Deleted.".to_string();
            self.update_line_col();
        } else {
            self.status = "Nothing to delete.".to_string();
        }
    }

    fn undo_doc(&mut self) {
        if self.docs[self.active].undo() {
            let len = self.docs[self.active].text.chars().count();
            let cursor = self.cursor_char.min(len);
            self.cursor_char = cursor;
            self.selection = None;
            self.pending_cursor = Some((cursor, cursor));
            self.update_line_col();
            self.status = "Undo.".to_string();
        } else {
            self.status = "Nothing to undo.".to_string();
        }
    }

    fn redo_doc(&mut self) {
        if self.docs[self.active].redo() {
            let len = self.docs[self.active].text.chars().count();
            let cursor = self.cursor_char.min(len);
            self.cursor_char = cursor;
            self.selection = None;
            self.pending_cursor = Some((cursor, cursor));
            self.update_line_col();
            self.status = "Redo.".to_string();
        } else {
            self.status = "Nothing to redo.".to_string();
        }
    }

    fn select_all(&mut self, ctx: &egui::Context) {
        let len = self.docs[self.active].text.chars().count();
        self.selection = Some((0, len));
        self.cursor_char = len;
        self.pending_cursor = Some((0, len));
        self.update_line_col();
        if let Some(id) = self.editor_id {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        self.status = "Selected all text.".to_string();
    }

    fn find_next(&mut self, forward: bool) {
        if self.find_text.is_empty() {
            self.status = "Type text to find.".to_string();
            return;
        }
        let text = self.docs[self.active].text.clone();
        let matches = find_matches(&text, &self.find_text, self.match_case);
        if matches.is_empty() {
            self.status = "No matches found.".to_string();
            return;
        }
        let anchor = self.selection.map(|(a, _)| a).unwrap_or(self.cursor_char);
        let index = if forward {
            matches
                .iter()
                .position(|(s, _)| {
                    if self.selection.is_some() {
                        *s > anchor
                    } else {
                        *s >= anchor
                    }
                })
                .unwrap_or(0)
        } else {
            matches
                .iter()
                .rposition(|(s, _)| {
                    if self.selection.is_some() {
                        *s < anchor
                    } else {
                        *s <= anchor
                    }
                })
                .unwrap_or(matches.len() - 1)
        };
        let (start, end) = matches[index];
        self.selection = Some((start, end));
        self.cursor_char = end;
        self.pending_cursor = Some((start, end));
        self.update_line_col();
        self.status = format!("Match {} of {}", index + 1, matches.len());
    }

    fn replace_current(&mut self) {
        if self.find_text.is_empty() {
            self.status = "Type text to find.".to_string();
            return;
        }
        let text = self.docs[self.active].text.clone();
        let matches = find_matches(&text, &self.find_text, self.match_case);
        if matches.is_empty() {
            self.status = "No matches to replace.".to_string();
            return;
        }
        let anchor = self.selection.map(|(a, _)| a).unwrap_or(self.cursor_char);
        let chosen = if let Some(selection) = self.selection {
            matches
                .iter()
                .position(|m| *m == selection)
                .or_else(|| matches.iter().position(|(s, _)| *s > anchor))
        } else {
            matches.iter().position(|(s, _)| *s >= anchor)
        }
        .unwrap_or(0);
        let (start, end) = matches[chosen];
        let replacement = self.replace_text.clone();
        let (new_text, new_cursor) = replace_chars(&text, start, end, &replacement);
        let doc = &mut self.docs[self.active];
        doc.record_undo(text);
        doc.text = new_text;
        doc.dirty = true;
        self.selection = None;
        self.cursor_char = new_cursor;
        self.pending_cursor = Some((new_cursor, new_cursor));
        let after_text = self.docs[self.active].text.clone();
        let after = find_matches(&after_text, &self.find_text, self.match_case);
        if let Some((start, end)) = after
            .iter()
            .find(|(s, _)| *s >= new_cursor)
            .or_else(|| after.first())
            .copied()
        {
            self.selection = Some((start, end));
            self.cursor_char = end;
            self.pending_cursor = Some((start, end));
        }
        self.status = "Replaced 1 match.".to_string();
        self.update_line_col();
    }

    fn replace_all_matches(&mut self) {
        if self.find_text.is_empty() {
            self.status = "Type text to find.".to_string();
            return;
        }
        let text = self.docs[self.active].text.clone();
        let matches = find_matches(&text, &self.find_text, self.match_case);
        if matches.is_empty() {
            self.status = "No matches to replace.".to_string();
            return;
        }
        let replacement = self.replace_text.clone();
        let mut new_text = String::with_capacity(text.len());
        let mut last = 0usize;
        for (start, end) in &matches {
            new_text.push_str(&text[char_to_byte(&text, last)..char_to_byte(&text, *start)]);
            new_text.push_str(&replacement);
            last = *end;
        }
        new_text.push_str(&text[char_to_byte(&text, last)..]);
        let count = matches.len();
        let doc = &mut self.docs[self.active];
        doc.record_undo(text);
        doc.text = new_text;
        doc.dirty = true;
        let len = doc.text.chars().count();
        let cursor = self.cursor_char.min(len);
        self.cursor_char = cursor;
        self.selection = None;
        self.pending_cursor = Some((cursor, cursor));
        self.status = format!("Replaced {count} matches.");
        self.update_line_col();
    }

    fn goto_line(&mut self) -> bool {
        let Ok(number) = self.goto_text.trim().parse::<usize>() else {
            self.status = "Enter a valid line number.".to_string();
            return false;
        };
        let text = self.docs[self.active].text.clone();
        let lines = text.split('\n').count().max(1);
        let line = number.clamp(1, lines);
        let start = line_start_char(&text, line);
        self.selection = None;
        self.cursor_char = start;
        self.pending_cursor = Some((start, start));
        self.update_line_col();
        self.status = format!("Moved to line {line}.");
        true
    }

    fn insert_time_date(&mut self) {
        let stamp = local_time_string();
        self.insert_text(&stamp, "Inserted time and date.");
    }

    fn zoom_by(&mut self, delta: f32) {
        self.settings.font_size = (self.settings.font_size + delta).clamp(8.0, 48.0);
        self.status = format!(
            "Zoom {:.0}%",
            self.settings.font_size / 15.0 * 100.0
        );
    }

    fn handle_action(&mut self, action: UiAction, ctx: &egui::Context) {
        match action {
            UiAction::NewTab => self.new_tab(),
            UiAction::Open => self.open_dialog(),
            UiAction::Save => {
                let i = self.active;
                self.save_doc(i);
            }
            UiAction::SaveAs => {
                let i = self.active;
                self.save_doc_as(i);
            }
            UiAction::Print => {
                if let Some(path) = self.docs[self.active].path.clone() {
                    if print_file(&path) {
                        self.status = format!("Sent to printer: {}", path.display());
                    } else {
                        self.status = format!("Could not print {}", path.display());
                    }
                } else {
                    self.status = "Save the note before printing.".to_string();
                }
            }
            UiAction::Exit => {
                if self.any_dirty() {
                    self.pending = Pending::Quit;
                } else {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            UiAction::Undo => self.undo_doc(),
            UiAction::Redo => self.redo_doc(),
            UiAction::Cut => self.cut_selection(ctx),
            UiAction::Copy => {
                self.copy_selection(ctx);
            }
            UiAction::Paste => self.paste_clipboard(),
            UiAction::Delete => self.delete_selection_or_char(),
            UiAction::Find => {
                self.show_find = true;
                self.focus_find = true;
                self.focus_replace = false;
            }
            UiAction::Replace => {
                self.show_find = true;
                self.focus_find = true;
                self.focus_replace = false;
            }
            UiAction::Goto => {
                self.show_goto = true;
                self.goto_text.clear();
                self.focus_goto = true;
            }
            UiAction::SelectAll => self.select_all(ctx),
            UiAction::TimeDate => self.insert_time_date(),
            UiAction::ZoomIn => self.zoom_by(1.0),
            UiAction::ZoomOut => self.zoom_by(-1.0),
            UiAction::ZoomReset => {
                self.settings.font_size = 15.0;
                self.status = "Zoom 100%".to_string();
            }
            UiAction::ToggleWrap => {
                self.settings.wrap = !self.settings.wrap;
                self.status = if self.settings.wrap {
                    "Word wrap on.".to_string()
                } else {
                    "Word wrap off.".to_string()
                };
            }
            UiAction::ToggleStatus => {
                self.settings.show_status_bar = !self.settings.show_status_bar;
            }
            UiAction::ToggleMarkdown => {
                if self.docs[self.active].is_markdown() {
                    self.settings.markdown_preview = !self.settings.markdown_preview;
                    self.status = if self.settings.markdown_preview {
                        "Markdown preview on.".to_string()
                    } else {
                        "Markdown preview off.".to_string()
                    };
                } else {
                    self.status = "Open a .md file to use Markdown preview.".to_string();
                }
            }
            UiAction::Register => self.register_integration(),
            UiAction::RemoveRegistration => self.remove_integration(),
            UiAction::OpenDefaultApps => {
                self.refresh_integration();
                if open_default_apps() {
                    self.status = "Opened Windows Default Apps settings. Titanium Notes does not change your default app by itself.".to_string();
                } else {
                    self.status = "Could not open Windows Default Apps settings.".to_string();
                }
            }
            UiAction::OpenSettings => {
                self.refresh_integration();
                self.show_settings = true;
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
}

struct TabClick {
    activate: bool,
    close: bool,
}

fn tab_widget(
    ui: &mut egui::Ui,
    p: Palette,
    label: &str,
    dirty: bool,
    active: bool,
) -> TabClick {
    let display: String = if label.chars().count() > 26 {
        let mut text: String = label.chars().take(25).collect();
        text.push('…');
        text
    } else {
        label.to_string()
    };
    let font = egui::FontId::proportional(13.0);
    let text_color = if active { p.text } else { p.muted };
    let galley = ui.painter().layout_no_wrap(display.clone(), font, text_color);
    let dot_w = if dirty { 12.0 } else { 0.0 };
    let width = (10.0 + dot_w + galley.size().x + 32.0).clamp(92.0, 260.0);
    let height = 32.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let close_rect = egui::Rect::from_min_max(
        egui::pos2(rect.right() - 26.0, rect.top() + 5.0),
        egui::pos2(rect.right() - 5.0, rect.bottom() - 5.0),
    );
    let hovering_close = pointer.map(|pos| close_rect.contains(pos)).unwrap_or(false);
    let fill = if active {
        p.control
    } else if response.hovered() {
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        painter.rect_filled(rect, egui::Rounding::same(7.0), fill);
    }
    if active {
        painter.rect_stroke(
            rect,
            egui::Rounding::same(7.0),
            Stroke::new(1.0_f32, p.accent),
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(rect.left() + 2.0, rect.top() + 7.0),
                egui::pos2(rect.left() + 5.0, rect.bottom() - 7.0),
            ),
            egui::Rounding::same(2.0),
            p.accent,
        );
    }
    let mut x = rect.left() + 10.0;
    if dirty {
        painter.text(
            egui::pos2(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "•",
            egui::FontId::proportional(16.0),
            p.accent,
        );
        x += dot_w;
    }
    painter.text(
        egui::pos2(x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &display,
        egui::FontId::proportional(13.0),
        text_color,
    );
    if hovering_close {
        painter.rect_filled(close_rect, egui::Rounding::same(4.0), p.hover);
    }
    painter.text(
        close_rect.center(),
        egui::Align2::CENTER_CENTER,
        "×",
        egui::FontId::proportional(15.0),
        if hovering_close { p.text } else { p.muted },
    );
    let mut click = TabClick {
        activate: false,
        close: false,
    };
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if close_rect.contains(pos) {
                click.close = true;
            } else {
                click.activate = true;
            }
        } else {
            click.activate = true;
        }
    }
    click
}

fn editor_ui(
    ui: &mut egui::Ui,
    doc: &mut Doc,
    wrap: bool,
    font_size: f32,
    height: f32,
    active: usize,
) -> EditorOutcome {
    let before = doc.text.clone();
    let scroll_id = format!("notes_editor_scroll_{active}");
    let rows = (((height - 28.0) / (font_size * 1.35)).ceil() as usize).max(8);
    let no_wrap_width = doc
        .text
        .split('\n')
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0) as f32
        * font_size
        * 0.62
        + 180.0;
    let mut outcome = EditorOutcome::default();
    {
        let show_editor = |ui: &mut egui::Ui| {
            egui::Frame::none()
                .inner_margin(egui::Margin {
                    left: 20.0,
                    right: 20.0,
                    top: 12.0,
                    bottom: 12.0,
                })
                .show(ui, |ui| {
                    let desired_w = if wrap {
                        ui.available_width().max(100.0)
                    } else {
                        no_wrap_width.max(600.0)
                    };
                    let output = egui::TextEdit::multiline(&mut doc.text)
                        .frame(false)
                        .desired_width(desired_w)
                        .desired_rows(rows)
                        .font(egui::FontId::new(
                            font_size,
                            egui::FontFamily::Proportional,
                        ))
                        .hint_text("Write your note here...")
                        .show(ui);
                    outcome.id = Some(output.response.id);
                    outcome.changed = output.response.changed();
                    if let Some(range) = output.cursor_range {
                        let sorted = range.as_sorted_char_range();
                        outcome.selection = if sorted.start != sorted.end {
                            Some((sorted.start, sorted.end))
                        } else {
                            None
                        };
                        outcome.cursor = Some(range.primary.ccursor.index);
                    }
                });
        };
        if wrap {
            egui::ScrollArea::vertical()
                .id_salt(scroll_id)
                .auto_shrink([false, false])
                .max_height(height)
                .show(ui, show_editor);
        } else {
            egui::ScrollArea::both()
                .id_salt(scroll_id)
                .auto_shrink([false, false])
                .max_height(height)
                .show(ui, show_editor);
        }
    }
    if outcome.changed {
        doc.record_undo(before);
        doc.dirty = true;
    }
    outcome
}

fn apply_editor_selection(ctx: &egui::Context, id: egui::Id, start: usize, end: usize) {
    if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, id) {
        state.cursor.set_char_range(Some(
            egui::text_selection::CCursorRange::two(
                egui::text::CCursor::new(start),
                egui::text::CCursor::new(end),
            ),
        ));
        state.store(ctx, id);
    }
}

fn short_status(text: &str) -> String {
    if text.chars().count() > 42 {
        let mut out: String = text.chars().take(41).collect();
        out.push('…');
        out
    } else {
        text.to_string()
    }
}

impl eframe::App for NotesApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let p = palette(self.settings.theme);
        let settings_before = self.settings.clone();
        if self.settings.theme != self.applied_theme {
            apply_visuals(ctx, p);
            self.applied_theme = self.settings.theme;
        }
        if self.settings.font != self.applied_font {
            apply_fonts(ctx, self.settings.font);
            self.applied_font = self.settings.font;
        }

        while let Ok(path) = self.incoming.try_recv() {
            self.open_path(path);
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for path in dropped {
            self.open_path(path);
        }

        if ctx.input(|i| i.viewport().close_requested())
            && self.any_dirty()
            && !self.allow_close
            && self.pending == Pending::None
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Pending::Quit;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.title()));

        // Keyboard shortcuts.
        let mut shortcuts: Vec<UiAction> = Vec::new();
        ctx.input(|i| {
            let cmd = i.modifiers.command;
            let shift = i.modifiers.shift;
            if cmd && shift && i.key_pressed(egui::Key::S) {
                shortcuts.push(UiAction::SaveAs);
            } else if cmd && i.key_pressed(egui::Key::S) {
                shortcuts.push(UiAction::Save);
            }
            if cmd && i.key_pressed(egui::Key::N) {
                shortcuts.push(UiAction::NewTab);
            }
            if cmd && i.key_pressed(egui::Key::O) {
                shortcuts.push(UiAction::Open);
            }
            if cmd && i.key_pressed(egui::Key::W) {
                let idx = self.active;
                self.request_close_tab(idx);
            }
            if cmd && i.key_pressed(egui::Key::F) {
                shortcuts.push(UiAction::Find);
            }
            if cmd && i.key_pressed(egui::Key::H) {
                shortcuts.push(UiAction::Replace);
            }
            if cmd && i.key_pressed(egui::Key::G) {
                shortcuts.push(UiAction::Goto);
            }
            if cmd && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)) {
                shortcuts.push(UiAction::ZoomIn);
            }
            if cmd && i.key_pressed(egui::Key::Minus) {
                shortcuts.push(UiAction::ZoomOut);
            }
            if cmd && i.key_pressed(egui::Key::Num0) {
                shortcuts.push(UiAction::ZoomReset);
            }
            if !cmd && i.key_pressed(egui::Key::F5) {
                shortcuts.push(UiAction::TimeDate);
            }
        });
        for action in shortcuts {
            self.handle_action(action, ctx);
        }

        let mut actions: Vec<UiAction> = Vec::new();
        let mut switch_to: Option<usize> = None;
        let mut close_tab: Option<usize> = None;
        let mut want_settings = false;
        let mut want_manager = false;
        let mut want_check = false;
        let active_is_md = self.docs[self.active].is_markdown();
        let wrap_on = self.settings.wrap;
        let status_on = self.settings.show_status_bar;
        let preview_on = self.settings.markdown_preview;

        egui::TopBottomPanel::top("notes_chrome")
            .frame(
                egui::Frame::none()
                    .fill(p.bg)
                    .inner_margin(egui::Margin {
                        left: 12.0,
                        right: 12.0,
                        top: 8.0,
                        bottom: 4.0,
                    }),
            )
            .show(ctx, |ui| {
                // Header identity.
                ui.horizontal(|ui| {
                    if let Some(icon) = &self.icon {
                        ui.add(egui::Image::new((icon.id(), egui::vec2(30.0, 30.0))));
                    }
                    ui.label(
                        RichText::new("Titanium Notes")
                            .size(18.0)
                            .strong()
                            .color(p.accent),
                    );
                    version_badge(ui, p);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(accent_button(p, "Titanium Apps"))
                            .on_hover_text("Open Titanium to install or update apps")
                            .clicked()
                        {
                            want_manager = true;
                        }
                        if ui.add(top_button(p, "⚙ Settings")).clicked() {
                            want_settings = true;
                        }
                    });
                });
                ui.add_space(4.0);

                // Integrated tab strip with pills, inline close buttons and plus.
                egui::ScrollArea::horizontal()
                    .id_salt("notes_tab_strip")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for i in 0..self.docs.len() {
                                let active = i == self.active;
                                let label = self.docs[i].name();
                                let dirty = self.docs[i].dirty;
                                let click = tab_widget(ui, p, &label, dirty, active);
                                if click.close {
                                    close_tab = Some(i);
                                } else if click.activate && !active {
                                    switch_to = Some(i);
                                }
                            }
                            if ui
                                .add(top_button(p, "+"))
                                .on_hover_text("New tab (Ctrl+N)")
                                .clicked()
                            {
                                actions.push(UiAction::NewTab);
                            }
                        });
                    });
                ui.add_space(2.0);
                ui.separator();

                // Compact classic menu row with minimal quick access.
                let draw_menus = |ui: &mut egui::Ui, actions: &mut Vec<UiAction>| {
                    ui.menu_button("File", |ui| {
                        if ui.button("New tab").clicked() {
                            actions.push(UiAction::NewTab);
                            ui.close_menu();
                        }
                        if ui.button("Open...").clicked() {
                            actions.push(UiAction::Open);
                            ui.close_menu();
                        }
                        if ui.button("Save").clicked() {
                            actions.push(UiAction::Save);
                            ui.close_menu();
                        }
                        if ui.button("Save As...").clicked() {
                            actions.push(UiAction::SaveAs);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Print").clicked() {
                            actions.push(UiAction::Print);
                            ui.close_menu();
                        }
                        if ui.button("Exit").clicked() {
                            actions.push(UiAction::Exit);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(if self.registered {
                                "Refresh Open with registration"
                            } else {
                                "Register Open with"
                            })
                            .clicked()
                        {
                            actions.push(UiAction::Register);
                            ui.close_menu();
                        }
                        if self.registered
                            && ui.button("Remove Open with registration").clicked()
                        {
                            actions.push(UiAction::RemoveRegistration);
                            ui.close_menu();
                        }
                        if ui.button("Set default in Windows Settings").clicked() {
                            actions.push(UiAction::OpenDefaultApps);
                            ui.close_menu();
                        }
                        if ui.button("Open with registration details").clicked() {
                            actions.push(UiAction::OpenSettings);
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Edit", |ui| {
                        if ui.button("Undo").clicked() {
                            actions.push(UiAction::Undo);
                            ui.close_menu();
                        }
                        if ui.button("Redo").clicked() {
                            actions.push(UiAction::Redo);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Cut").clicked() {
                            actions.push(UiAction::Cut);
                            ui.close_menu();
                        }
                        if ui.button("Copy").clicked() {
                            actions.push(UiAction::Copy);
                            ui.close_menu();
                        }
                        if ui.button("Paste").clicked() {
                            actions.push(UiAction::Paste);
                            ui.close_menu();
                        }
                        if ui.button("Delete").clicked() {
                            actions.push(UiAction::Delete);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Find").clicked() {
                            actions.push(UiAction::Find);
                            ui.close_menu();
                        }
                        if ui.button("Replace").clicked() {
                            actions.push(UiAction::Replace);
                            ui.close_menu();
                        }
                        if ui.button("Go to line").clicked() {
                            actions.push(UiAction::Goto);
                            ui.close_menu();
                        }
                        if ui.button("Select all").clicked() {
                            actions.push(UiAction::SelectAll);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Time/Date").clicked() {
                            actions.push(UiAction::TimeDate);
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("View", |ui| {
                        if ui.button("Zoom in").clicked() {
                            actions.push(UiAction::ZoomIn);
                            ui.close_menu();
                        }
                        if ui.button("Zoom out").clicked() {
                            actions.push(UiAction::ZoomOut);
                            ui.close_menu();
                        }
                        if ui.button("Reset zoom").clicked() {
                            actions.push(UiAction::ZoomReset);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(format!(
                                "{} Word wrap",
                                if wrap_on { "✓" } else { " " }
                            ))
                            .clicked()
                        {
                            actions.push(UiAction::ToggleWrap);
                            ui.close_menu();
                        }
                        if ui
                            .button(format!(
                                "{} Status bar",
                                if status_on { "✓" } else { " " }
                            ))
                            .clicked()
                        {
                            actions.push(UiAction::ToggleStatus);
                            ui.close_menu();
                        }
                        if ui
                            .button(format!(
                                "{} Markdown preview pane",
                                if preview_on { "✓" } else { " " }
                            ))
                            .clicked()
                        {
                            actions.push(UiAction::ToggleMarkdown);
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Markdown", |ui| {
                        if ui
                            .add_enabled(
                                active_is_md,
                                egui::Button::new(format!(
                                    "{} Preview pane",
                                    if preview_on { "✓" } else { " " }
                                )),
                            )
                            .clicked()
                        {
                            actions.push(UiAction::ToggleMarkdown);
                            ui.close_menu();
                        }
                        if !active_is_md {
                            ui.label(
                                RichText::new("Open a .md file to enable preview.")
                                    .size(11.0)
                                    .color(p.muted),
                            );
                        }
                    });
                };
                let pill = |ui: &mut egui::Ui, registered: bool, actions: &mut Vec<UiAction>| {
                    let hover = if registered {
                        format!(
                            "File types: {}. Click to refresh the per-account registration.",
                            OPEN_WITH_EXTS
                                .iter()
                                .map(|e| format!(".{e}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    } else {
                        format!(
                            "Click to register Open with for {}. No administrator rights are needed.",
                            OPEN_WITH_EXTS
                                .iter()
                                .map(|e| format!(".{e}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    };
                    if ui
                        .add(status_pill(p, registered))
                        .on_hover_text(hover)
                        .clicked()
                    {
                        actions.push(UiAction::Register);
                    }
                };
                let wide = ui.available_width() >= 760.0;
                ui.horizontal(|ui| {
                    draw_menus(ui, &mut actions);
                    ui.separator();
                    if ui.add(top_button(p, "Open")).clicked() {
                        actions.push(UiAction::Open);
                    }
                    if ui.add(top_button(p, "Save")).clicked() {
                        actions.push(UiAction::Save);
                    }
                    if ui.add(top_button(p, "Find")).clicked() {
                        actions.push(UiAction::Find);
                    }
                    if wide {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            pill(ui, self.registered, &mut actions);
                        });
                    }
                });
                if !wide {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            pill(ui, self.registered, &mut actions);
                        });
                    });
                }
            });

        if let Some(i) = switch_to {
            if i < self.docs.len() {
                self.active = i;
                self.selection = None;
                self.cursor_char = 0;
                self.pending_cursor = None;
                self.update_line_col();
            }
        }
        if let Some(i) = close_tab {
            self.request_close_tab(i);
        }
        for action in actions {
            self.handle_action(action, ctx);
        }
        if want_settings {
            self.handle_action(UiAction::OpenSettings, ctx);
        }

        if self.settings.show_status_bar {
            egui::TopBottomPanel::bottom("status")
                .frame(
                    egui::Frame::none()
                        .fill(p.bg)
                        .inner_margin(egui::Margin::symmetric(12.0, 4.0))
                        .stroke(Stroke::new(1.0_f32, p.line)),
                )
                .show(ctx, |ui| {
                    let doc = &self.docs[self.active];
                    let text = &doc.text;
                    let lines = text.split('\n').count().max(1);
                    let words = text.split_whitespace().count();
                    let chars = text.chars().count();
                    let zoom = format!(
                        "{:.0}%",
                        self.settings.font_size / 15.0 * 100.0
                    );
                    let line_ending = doc.line_ending.label();
                    let wide = ui.available_width() >= 760.0;
                    ui.horizontal(|ui| {
                        let sep_color = p.line;
                        ui.label(
                            RichText::new(format!(
                                "Ln {}, Col {}",
                                self.cursor_line, self.cursor_col
                            ))
                            .size(11.0)
                            .color(p.muted),
                        );
                        ui.label(RichText::new("|").size(11.0).color(sep_color));
                        ui.label(
                            RichText::new(format!("Lines {lines}"))
                                .size(11.0)
                                .color(p.muted),
                        );
                        ui.label(RichText::new("|").size(11.0).color(sep_color));
                        ui.label(
                            RichText::new(format!("Words {words}"))
                                .size(11.0)
                                .color(p.muted),
                        );
                        ui.label(RichText::new("|").size(11.0).color(sep_color));
                        ui.label(
                            RichText::new(format!("Chars {chars}"))
                                .size(11.0)
                                .color(p.muted),
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if wide && !self.status.is_empty() {
                                    ui.label(
                                        RichText::new(short_status(&self.status))
                                            .size(10.5)
                                            .color(p.muted),
                                    );
                                    ui.label(RichText::new("|").size(11.0).color(sep_color));
                                }
                                ui.label(
                                    RichText::new("UTF-8").size(11.0).color(p.muted),
                                );
                                ui.label(RichText::new("|").size(11.0).color(sep_color));
                                ui.label(
                                    RichText::new(line_ending).size(11.0).color(p.muted),
                                );
                                ui.label(RichText::new("|").size(11.0).color(sep_color));
                                ui.label(
                                    RichText::new(zoom).size(11.0).color(p.muted),
                                );
                            },
                        );
                    });
                });
        }

        // Editor canvas or split editor and Markdown preview.
        let mut canvas_rect = egui::Rect::NOTHING;
        let mut outcome = EditorOutcome::default();
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.card))
            .show(ctx, |ui| {
                canvas_rect = ui.max_rect();
                let active = self.active;
                let font_size = self.settings.font_size;
                let wrap = self.settings.wrap;
                let height = (ui.available_height() - 4.0).max(80.0);
                let preview = self.settings.markdown_preview && self.docs[active].is_markdown();
                if preview {
                    let total_w = ui.available_width();
                    let usable = (total_w - 12.0).max(220.0);
                    let left_w = (usable * 0.56).max(160.0);
                    let right_w = (usable - left_w - 1.0).max(120.0);
                    let preview_text = self.docs[active].text.clone();
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                outcome = editor_ui(
                                    ui,
                                    &mut self.docs[active],
                                    wrap,
                                    font_size,
                                    height,
                                    active,
                                );
                            },
                        );
                        let (sep_rect, _) =
                            ui.allocate_exact_size(egui::vec2(1.0, height), egui::Sense::hover());
                        ui.painter().rect_filled(sep_rect, 0.0, p.line);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                preview_ui(ui, &preview_text, p, font_size, height);
                            },
                        );
                    });
                } else {
                    outcome = editor_ui(
                        ui,
                        &mut self.docs[active],
                        wrap,
                        font_size,
                        height,
                        active,
                    );
                }
            });

        self.editor_id = outcome.id;
        if outcome.changed {
            self.status = "Edited".to_string();
        }
        if let Some((start, end)) = self.pending_cursor.take() {
            if let Some(id) = outcome.id {
                apply_editor_selection(ctx, id, start, end);
            }
            self.selection = if start != end {
                Some((start.min(end), start.max(end)))
            } else {
                None
            };
            self.cursor_char = end;
        } else if let Some(cursor) = outcome.cursor {
            self.cursor_char = cursor;
            self.selection = outcome.selection;
        }
        let len = self.docs[self.active].text.chars().count();
        self.cursor_char = self.cursor_char.min(len);
        self.update_line_col();

        // Find / Replace bar over the top-right of the canvas.
        if self.show_find {
            let bar_w = (canvas_rect.width() - 24.0).clamp(240.0, 460.0);
            let pos = egui::pos2(
                (canvas_rect.right() - bar_w - 12.0).max(canvas_rect.left() + 8.0),
                canvas_rect.top() + 12.0,
            );
            let mut find_close = false;
            let mut do_next = false;
            let mut do_prev = false;
            let mut do_replace = false;
            let mut do_replace_all = false;
            egui::Area::new(egui::Id::new("notes_find_bar"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(p.bg)
                        .stroke(Stroke::new(1.0_f32, p.line))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_width(bar_w - 20.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Find:").size(12.0).color(p.muted));
                                let find_resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.find_text)
                                        .desired_width(150.0)
                                        .hint_text("Find"),
                                );
                                if self.focus_find {
                                    find_resp.request_focus();
                                    self.focus_find = false;
                                }
                                if find_resp.has_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                {
                                    if ui.input(|i| i.modifiers.shift) {
                                        do_prev = true;
                                    } else {
                                        do_next = true;
                                    }
                                }
                                let matches = find_matches(
                                    &self.docs[self.active].text,
                                    &self.find_text,
                                    self.match_case,
                                )
                                .len();
                                let count_text = if self.find_text.is_empty() {
                                    "0 matches".to_string()
                                } else if matches == 0 {
                                    "No matches".to_string()
                                } else {
                                    format!("{matches} matches")
                                };
                                ui.label(
                                    RichText::new(count_text)
                                        .size(11.0)
                                        .color(if matches == 0 && !self.find_text.is_empty() {
                                            Color32::from_rgb(251, 146, 60)
                                        } else {
                                            p.muted
                                        }),
                                );
                                if ui
                                    .add(top_button(p, "↑"))
                                    .on_hover_text("Previous match (Shift+Enter)")
                                    .clicked()
                                {
                                    do_prev = true;
                                }
                                if ui
                                    .add(top_button(p, "↓"))
                                    .on_hover_text("Next match (Enter)")
                                    .clicked()
                                {
                                    do_next = true;
                                }
                                if ui
                                    .add(top_button(p, "×"))
                                    .on_hover_text("Close find bar")
                                    .clicked()
                                {
                                    find_close = true;
                                }
                            });
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Replace:").size(12.0).color(p.muted));
                                let replace_resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.replace_text)
                                        .desired_width(150.0)
                                        .hint_text("Replace with"),
                                );
                                if self.focus_replace {
                                    replace_resp.request_focus();
                                    self.focus_replace = false;
                                }
                                if ui.add(top_button(p, "Replace")).clicked() {
                                    do_replace = true;
                                }
                                if ui.add(top_button(p, "Replace all")).clicked() {
                                    do_replace_all = true;
                                }
                                ui.checkbox(&mut self.match_case, RichText::new("Match case").size(12.0));
                            });
                        });
                });
            if find_close {
                self.show_find = false;
                self.focus_find = false;
                self.focus_replace = false;
            }
            if do_next {
                self.find_next(true);
            }
            if do_prev {
                self.find_next(false);
            }
            if do_replace {
                self.replace_current();
            }
            if do_replace_all {
                self.replace_all_matches();
            }
        }

        if self.show_goto {
            let mut open = self.show_goto;
            let mut go = false;
            let mut cancel = false;
            egui::Window::new("Go to line")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(RichText::new("Line number").size(12.0).color(p.muted));
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.goto_text)
                            .desired_width(110.0)
                            .hint_text("1"),
                    );
                    if self.focus_goto {
                        resp.request_focus();
                        self.focus_goto = false;
                    }
                    if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        go = true;
                    }
                    ui.horizontal(|ui| {
                        if ui.add(accent_button(p, "Go")).clicked() {
                            go = true;
                        }
                        if ui.add(top_button(p, "Cancel")).clicked() {
                            cancel = true;
                        }
                    });
                });
            if cancel || (go && self.goto_line()) {
                open = false;
            }
            self.show_goto = open;
        }

        if self.show_settings {
            let mut open = self.show_settings;
            let mut settings_register = false;
            let mut settings_remove = false;
            let mut settings_default = false;
            let mut settings_manager = false;
            let mut settings_check = false;
            let exe = current_exe_path();
            egui::Window::new("Titanium Notes settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(480.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Titanium Notes")
                            .size(18.0)
                            .strong()
                            .color(p.accent),
                    );
                    ui.label(format!("Version {VERSION}"));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Windows integration")
                            .size(13.0)
                            .strong()
                            .color(p.text),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(if self.registered {
                                "Status: Registered"
                            } else {
                                "Status: Not registered"
                            })
                            .size(12.0)
                            .strong()
                            .color(if self.registered {
                                Color32::from_rgb(74, 222, 128)
                            } else {
                                Color32::from_rgb(251, 146, 60)
                            }),
                        );
                        ui.label(
                            RichText::new(self.integration_detail.as_str())
                                .size(11.5)
                                .color(p.muted),
                        );
                    });
                    ui.label(
                        RichText::new(format!("App path: {}", exe.display()))
                            .size(10.5)
                            .color(p.muted),
                    );
                    ui.label(
                        RichText::new(
                            "Open with registration is per Windows account (HKCU) and needs no administrator rights. It adds Titanium Notes to the right-click Open with menu; it never changes your default apps.",
                        )
                        .size(11.0)
                        .color(p.muted),
                    );
                    ui.label(
                        RichText::new(format!(
                            "File types: {}",
                            OPEN_WITH_EXTS
                                .iter()
                                .map(|e| format!(".{e}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                        .size(11.0)
                        .color(p.muted),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(accent_button(
                                p,
                                if self.registered {
                                    "Refresh Open with"
                                } else {
                                    "Register Open with"
                                },
                            ))
                            .clicked()
                        {
                            settings_register = true;
                        }
                        if ui.add(top_button(p, "Set default in Windows")).clicked() {
                            settings_default = true;
                        }
                        if self.registered
                            && ui.add(top_button(p, "Remove registration")).clicked()
                        {
                            settings_remove = true;
                        }
                    });
                    ui.label(
                        RichText::new(
                            "Default app changes are made in Windows Settings, Apps, Default apps. Titanium Notes does not set itself as default.",
                        )
                        .size(10.5)
                        .color(p.muted),
                    );
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label(
                        RichText::new("Editor")
                            .size(13.0)
                            .strong()
                            .color(p.text),
                    );
                    egui::ComboBox::from_label("App theme")
                        .selected_text(format!("{:?}", self.settings.theme))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.settings.theme, NoteTheme::Blue, "Blue");
                            ui.selectable_value(&mut self.settings.theme, NoteTheme::Dark, "Dark");
                            ui.selectable_value(&mut self.settings.theme, NoteTheme::Light, "Light");
                            ui.selectable_value(&mut self.settings.theme, NoteTheme::Black, "Black");
                        });
                    egui::ComboBox::from_label("Font")
                        .selected_text(self.settings.font.label())
                        .show_ui(ui, |ui| {
                            for font in [
                                NoteFont::UbuntuLight,
                                NoteFont::SegoeUi,
                                NoteFont::Consolas,
                                NoteFont::Arial,
                            ] {
                                ui.selectable_value(
                                    &mut self.settings.font,
                                    font,
                                    font.label(),
                                );
                            }
                        });
                    ui.add(
                        egui::Slider::new(&mut self.settings.font_size, 8.0..=48.0)
                            .text("Font size"),
                    );
                    ui.checkbox(&mut self.settings.wrap, "Word wrap");
                    ui.checkbox(&mut self.settings.show_status_bar, "Show the status bar");
                    ui.checkbox(
                        &mut self.settings.markdown_preview,
                        "Show Markdown preview pane side by side",
                    );
                    if ui.button("Reset settings to defaults").clicked() {
                        self.settings = NoteSettings::default();
                    }
                    ui.add_space(8.0);
                    if ui.add(accent_button(p, "Open Titanium to manage apps")).clicked() {
                        settings_manager = true;
                    }
                    if ui.add(top_button(p, "Check for app updates")).clicked() {
                        settings_check = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "App data lives in {}",
                            brand::app_data_dir(brand::NOTES_DIR).display()
                        ))
                        .size(11.0)
                        .color(p.muted),
                    );
                });
            self.show_settings = open;
            if settings_register {
                self.register_integration();
            }
            if settings_remove {
                self.remove_integration();
            }
            if settings_default {
                self.handle_action(UiAction::OpenDefaultApps, ctx);
            }
            if settings_manager {
                want_manager = true;
            }
            if settings_check {
                want_check = true;
            }
        }

        if self.pending != Pending::None {
            let mut choose_save = false;
            let mut choose_discard = false;
            let mut choose_cancel = false;
            let message = match self.pending {
                Pending::Quit => "Some tabs have changes you have not saved.".to_string(),
                Pending::CloseTab(i) => {
                    if i < self.docs.len() && self.docs[i].dirty {
                        format!(
                            "{} has changes you have not saved.",
                            self.docs[i].name()
                        )
                    } else {
                        String::new()
                    }
                }
                Pending::None => String::new(),
            };
            egui::Window::new("Unsaved changes")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(message);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(accent_button(p, "Save")).clicked() {
                            choose_save = true;
                        }
                        if ui.add(top_button(p, "Discard")).clicked() {
                            choose_discard = true;
                        }
                        if ui.add(top_button(p, "Cancel")).clicked() {
                            choose_cancel = true;
                        }
                    });
                });
            if choose_cancel {
                self.pending = Pending::None;
            } else if choose_save {
                let action = self.pending;
                let ok = match action {
                    Pending::Quit => self.save_all(),
                    Pending::CloseTab(i) => {
                        i < self.docs.len() && self.save_doc(i)
                    }
                    Pending::None => true,
                };
                if ok {
                    self.pending = Pending::None;
                    match action {
                        Pending::Quit => {
                            self.allow_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Pending::CloseTab(i) => self.close_tab_now(i),
                        Pending::None => {}
                    }
                }
            } else if choose_discard {
                let action = self.pending;
                self.pending = Pending::None;
                match action {
                    Pending::Quit => {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Pending::CloseTab(i) => {
                        if i < self.docs.len() {
                            self.docs[i].dirty = false;
                        }
                        self.close_tab_now(i);
                    }
                    Pending::None => {}
                }
            }
        }

        if want_manager {
            self.open_manager(false);
        }
        if want_check {
            self.open_manager(true);
        }
        if serde_json::to_string(&settings_before).ok()
            != serde_json::to_string(&self.settings).ok()
        {
            save_settings(&self.settings);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let p = palette(self.settings.theme);
        [
            p.bg.r() as f32 / 255.0,
            p.bg.g() as f32 / 255.0,
            p.bg.b() as f32 / 255.0,
            1.0,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_matches_with_case_option() {
        let text = "Hello hello HELLO";
        assert_eq!(find_matches(text, "hello", false).len(), 3);
        assert_eq!(find_matches(text, "hello", true), vec![(6, 11)]);
        assert!(find_matches(text, "", false).is_empty());
    }

    #[test]
    fn replaces_char_ranges_and_reports_cursor() {
        let (text, cursor) = replace_chars("hello world", 6, 11, "note");
        assert_eq!(text, "hello note");
        assert_eq!(cursor, 10);
        assert_eq!(slice_chars(&text, 6, 10), "note");
    }

    #[test]
    fn decodes_and_encodes_line_endings_and_bom() {
        let (text, ending, bom) = decode_text(b"\xEF\xBB\xBFone\r\ntwo\r\n");
        assert_eq!(text, "one\ntwo\n");
        assert_eq!(ending, LineEnding::Crlf);
        assert!(bom);
        let bytes = encode_text("one\ntwo\n", ending, bom);
        assert_eq!(bytes, b"\xEF\xBB\xBFone\r\ntwo\r\n".to_vec());
        let (text, ending, bom) = decode_text(b"one\ntwo\n");
        assert_eq!(text, "one\ntwo\n");
        assert_eq!(ending, LineEnding::Lf);
        assert!(!bom);
    }

    #[test]
    fn line_and_column_helpers() {
        let text = "abc\ndef\nghi";
        assert_eq!(line_col_at(text, 0), (1, 1));
        assert_eq!(line_col_at(text, 4), (2, 1));
        assert_eq!(line_col_at(text, 6), (2, 3));
        assert_eq!(line_start_char(text, 1), 0);
        assert_eq!(line_start_char(text, 2), 4);
        assert_eq!(line_start_char(text, 3), 8);
    }

    #[test]
    fn inline_markdown_segments() {
        let segments = parse_inline("plain **bold** *italic* `code`");
        assert!(segments.iter().any(|(t, b, _, _)| t == "bold" && *b));
        assert!(segments.iter().any(|(t, _, i, _)| t == "italic" && *i));
        assert!(segments.iter().any(|(t, _, _, c)| t == "code" && *c));
    }

    #[test]
    fn undo_redo_keeps_text_history() {
        let mut doc = Doc::new();
        doc.record_undo(String::new());
        doc.text = "one".to_string();
        doc.record_undo("one".to_string());
        doc.text = "two".to_string();
        assert!(doc.undo());
        assert_eq!(doc.text, "one");
        assert!(doc.undo());
        assert_eq!(doc.text, "");
        assert!(!doc.undo());
        assert!(doc.redo());
        assert_eq!(doc.text, "one");
        assert!(doc.redo());
        assert_eq!(doc.text, "two");
    }
}
