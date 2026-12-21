//! Titanium Photos: a blue-themed image viewer for the Titanium Apps suite.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

use eframe::egui::{self, Color32, RichText, Stroke};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const BG: Color32 = Color32::from_rgb(13, 24, 38);
const CANVAS: Color32 = Color32::from_rgb(8, 15, 26);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const SOFT: Color32 = Color32::from_rgb(108, 136, 166);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const INK: Color32 = Color32::from_rgb(12, 18, 28);
const OK: Color32 = Color32::from_rgb(74, 222, 128);
const WARN: Color32 = Color32::from_rgb(251, 146, 60);

const IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "bmp", "gif", "ico", "tif", "tiff", "webp", "svg",
];

/// File types that Windows can hand to Titanium Photos through Open with.
const OPEN_WITH_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "tiff", "tif", "svg",
];

fn main() -> eframe::Result<()> {
    let title = "Titanium Photos".to_string();
    let initial = initial_target();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([1120.0, 780.0])
        .with_min_inner_size([820.0, 560.0]);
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
            Ok(Box::new(PhotosApp::new(cc.egui_ctx.clone(), initial)))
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
    Some(ctx.load_texture("photos-icon", image, egui::TextureOptions::LINEAR))
}

fn style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.override_text_color = Some(Color32::from_rgb(245, 246, 250));
    visuals.extreme_bg_color = Color32::from_rgb(10, 18, 30);
    visuals.window_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.noninteractive.bg_fill = BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.inactive.bg_fill = CONTROL;
    visuals.widgets.inactive.weak_bg_fill = CONTROL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, ACCENT);
    visuals.widgets.active.bg_fill = Color32::from_rgb(30, 62, 92);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(30, 62, 92);
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, ACCENT);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::BLACK);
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

fn action_button(icon: &str, label: &str, enabled: bool) -> egui::Button<'static> {
    let ink = if enabled {
        Color32::from_rgb(232, 240, 252)
    } else {
        SOFT
    };
    egui::Button::new(
        RichText::new(format!("{icon}\n{label}"))
            .size(11.5)
            .color(ink),
    )
    .fill(CONTROL)
    .stroke(Stroke::new(1.0_f32, LINE))
    .rounding(egui::Rounding::same(8.0))
    .min_size(egui::vec2(64.0, 46.0))
}

fn small_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text.to_owned())
            .size(12.0)
            .color(Color32::from_rgb(226, 236, 250)),
    )
    .fill(CONTROL)
    .stroke(Stroke::new(1.0_f32, LINE))
    .rounding(egui::Rounding::same(6.0))
    .min_size(egui::vec2(28.0, 24.0))
}

fn version_badge(ui: &mut egui::Ui) {
    egui::Frame::none()
        .fill(Color32::from_rgb(20, 38, 58))
        .stroke(Stroke::new(1.0_f32, LINE))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::symmetric(8.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(format!("v{VERSION}")).size(10.5).color(MUTED));
        });
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} bytes")
    }
}

fn current_exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from(brand::PHOTOS_EXE))
}

/// A file or folder passed on the command line, as Open with and Windows give it.
fn initial_target() -> Option<PathBuf> {
    std::env::args_os().skip(1).find_map(|arg| {
        let text = arg.to_string_lossy();
        if text.starts_with('-') {
            return None;
        }
        let path = PathBuf::from(&arg);
        path.exists().then_some(path)
    })
}

fn prog_id() -> String {
    format!("{}.Image", brand::PHOTOS_EXE.trim_end_matches(".exe"))
}

fn app_key() -> String {
    format!("Software\\Classes\\Applications\\{}", brand::PHOTOS_EXE)
}

fn prog_key() -> String {
    format!("Software\\Classes\\{}", prog_id())
}

fn caps_key() -> &'static str {
    "Software\\Titanium\\Titanium Photos\\Capabilities"
}

fn app_paths_key() -> String {
    format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}",
        brand::PHOTOS_EXE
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

/// Add Titanium Photos to the per-account Open with menu. It never touches the
/// user's default app choice (UserChoice) or the default values of file types.
fn register_open_with(exe: &Path) -> Result<(), String> {
    let exe_text = exe.to_string_lossy().to_string();
    let command = format!("\"{exe_text}\" \"%1\"");
    let icon = format!("\"{exe_text}\",0");
    let app = app_key();
    let prog = prog_id();
    let prog_path = prog_key();
    let caps = caps_key();
    set_reg_value(&app, None, "Titanium Photos")?;
    set_reg_value(&app, Some("FriendlyAppName"), "Titanium Photos")?;
    set_reg_value(&app, Some("ApplicationName"), "Titanium Photos")?;
    set_reg_value(&app, Some("ApplicationIcon"), &icon)?;
    set_reg_value(&format!("{app}\\DefaultIcon"), None, &icon)?;
    set_reg_value(
        &format!("{app}\\shell\\open\\command"),
        None,
        &command,
    )?;
    set_reg_value(&prog_path, None, "Titanium Photos image")?;
    set_reg_value(&prog_path, Some("FriendlyTypeName"), "Titanium Photos image")?;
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
    set_reg_value(caps, Some("ApplicationName"), "Titanium Photos")?;
    set_reg_value(
        caps,
        Some("ApplicationDescription"),
        "View photos and images with Titanium Photos.",
    )?;
    set_reg_value(caps, Some("ApplicationIcon"), &icon)?;
    set_reg_value(
        "Software\\RegisteredApplications",
        Some("Titanium Photos"),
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
            let name = wide("Titanium Photos");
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
    let expected = format!("\"{}\" \"%1\"", exe.display());
    let app = app_key();
    let command = read_reg_value(&format!("{app}\\shell\\open\\command"), None);
    let png = read_reg_value(&format!("{app}\\SupportedTypes"), Some(".png"));
    match command {
        Some(cmd) if cmd.trim().eq_ignore_ascii_case(&expected) && png.is_some() => (
            true,
            "Registered for this copy. Right-click > Open with > Titanium Photos is available."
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

fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_image(path: &Path) -> bool {
    IMAGE_EXTS.contains(&extension_of(path).as_str())
}

#[cfg(windows)]
fn open_with_windows(path: &Path) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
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
fn open_with_windows(path: &Path) -> bool {
    Command::new("xdg-open").arg(path).spawn().is_ok()
}

fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("cannot read PNG: {e}"))?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("cannot decode PNG: {e}"))?;
    let pixels = &buf[..info.buffer_size()];
    let mut rgba = Vec::with_capacity((info.width * info.height * 4) as usize);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(pixels),
        png::ColorType::Rgb => {
            for px in pixels.chunks_exact(3) {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
        png::ColorType::Grayscale => {
            for px in pixels {
                rgba.extend_from_slice(&[*px, *px, *px, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for px in pixels.chunks_exact(2) {
                rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
        }
        _ => return Err("unsupported PNG colour type".to_string()),
    }
    Ok((info.width, info.height, rgba))
}

fn decode_gif(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options
        .read_info(Cursor::new(bytes))
        .map_err(|e| format!("cannot read GIF: {e}"))?;
    let width = decoder.width() as usize;
    let height = decoder.height() as usize;
    let frame = decoder
        .read_next_frame()
        .map_err(|e| format!("cannot decode GIF: {e}"))?
        .ok_or_else(|| "the GIF has no frames".to_string())?;
    let mut canvas = vec![0u8; width * height * 4];
    let left = frame.left as usize;
    let top = frame.top as usize;
    let fw = frame.width as usize;
    let fh = frame.height as usize;
    for y in 0..fh {
        for x in 0..fw {
            let src = (y * fw + x) * 4;
            let dest_x = left + x;
            let dest_y = top + y;
            if dest_x >= width || dest_y >= height {
                continue;
            }
            let dst = (dest_y * width + dest_x) * 4;
            let alpha = frame.buffer[src + 3];
            if alpha > 0 {
                canvas[dst..dst + 4].copy_from_slice(&frame.buffer[src..src + 4]);
            }
        }
    }
    Ok((width as u32, height as u32, canvas))
}

fn temp_path(tag: &str, ext: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "titanium-photo-{}-{}-{}.{}",
        std::process::id(),
        tag,
        unique,
        ext
    ))
}

fn system_drawing_to_png(path: &Path) -> Result<Vec<u8>, String> {
    let out = temp_path("draw", "png");
    let script = temp_path("draw", "ps1");
    let ps_quote = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script_text = format!(
        "Add-Type -AssemblyName System.Drawing\r\n$ErrorActionPreference='Stop'\r\n$img=[System.Drawing.Image]::FromFile('{}')\r\n$img.Save('{}',[System.Drawing.Imaging.ImageFormat]::Png)\r\n$img.Dispose()\r\n",
        ps_quote(path),
        ps_quote(&out)
    );
    fs::write(&script, script_text).map_err(|e| format!("cannot write helper script: {e}"))?;
    use std::os::windows::process::CommandExt;
    let status = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script.to_string_lossy(),
        ])
        .creation_flags(0x0800_0000)
        .status();
    let _ = fs::remove_file(&script);
    let ok = status.map(|s| s.success()).unwrap_or(false);
    let result = if ok && out.is_file() {
        fs::read(&out).map_err(|e| format!("cannot read converted photo: {e}"))
    } else {
        Err("this format needs the Windows image converter, which could not read it".to_string())
    };
    let _ = fs::remove_file(&out);
    result
}

fn find_edge() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            candidates.push(
                PathBuf::from(&base)
                    .join(r"Microsoft\Edge\Application\msedge.exe"),
            );
            candidates.push(
                PathBuf::from(&base)
                    .join(r"Google\Chrome\Application\chrome.exe"),
            );
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn edge_svg_screenshot(path: &Path) -> Result<Vec<u8>, String> {
    let browser = find_edge().ok_or("Microsoft Edge was not found to draw SVG files")?;
    let out = temp_path("svg", "png");
    let profile = temp_path("svgprofile", "tmp");
    let _ = fs::create_dir_all(&profile);
    let url = format!(
        "file:///{}",
        path.to_string_lossy()
            .replace('\\', "/")
            .replace(' ', "%20")
    );
    use std::os::windows::process::CommandExt;
    let status = Command::new(&browser)
        .args([
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--no-first-run",
            "--window-size=1400,1000",
            &format!("--user-data-dir={}", profile.display()),
            &format!("--screenshot={}", out.display()),
            &url,
        ])
        .creation_flags(0x0800_0000)
        .status();
    let ok = status.map(|s| s.success()).unwrap_or(false);
    let result = if out.is_file() {
        fs::read(&out).map_err(|e| format!("cannot read the SVG preview: {e}"))
    } else if ok {
        Err("the SVG preview was not created".to_string())
    } else {
        Err("Edge could not draw this SVG file".to_string())
    };
    let _ = fs::remove_file(&out);
    let _ = fs::remove_dir_all(&profile);
    result
}

fn downscale(w: u32, h: u32, rgba: Vec<u8>, max_side: u32) -> (u32, u32, Vec<u8>) {
    if w.max(h) <= max_side {
        return (w, h, rgba);
    }
    let scale = max_side as f32 / w.max(h) as f32;
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        let sy = ((y as u64 * h as u64) / nh as u64) as u32;
        for x in 0..nw {
            let sx = ((x as u64 * w as u64) / nw as u64) as u32;
            let src = ((sy * w + sx) * 4) as usize;
            let dst = ((y * nw + x) * 4) as usize;
            out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
        }
    }
    (nw, nh, out)
}

fn load_image(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let ext = extension_of(path);
    let bytes = fs::read(path).map_err(|e| format!("cannot read file: {e}"))?;
    match ext.as_str() {
        "png" => decode_png(&bytes),
        "gif" => decode_gif(&bytes),
        "svg" => {
            let png = edge_svg_screenshot(path)?;
            decode_png(&png)
        }
        "jpg" | "jpeg" | "bmp" | "tif" | "tiff" | "ico" | "webp" => {
            let png = system_drawing_to_png(path)?;
            decode_png(&png)
        }
        _ => {
            if bytes.starts_with(b"\x89PNG") {
                decode_png(&bytes)
            } else if bytes.starts_with(b"GIF") {
                decode_gif(&bytes)
            } else {
                let png = system_drawing_to_png(path)?;
                decode_png(&png)
            }
        }
    }
}

fn rotate_right(w: u32, h: u32, src: &[u8]) -> (u32, u32, Vec<u8>) {
    let nw = h;
    let nh = w;
    let mut out = vec![0u8; src.len()];
    for y in 0..h {
        for x in 0..w {
            let src_i = ((y * w + x) * 4) as usize;
            let nx = h - 1 - y;
            let ny = x;
            let dst_i = ((ny * nw + nx) * 4) as usize;
            out[dst_i..dst_i + 4].copy_from_slice(&src[src_i..src_i + 4]);
        }
    }
    (nw, nh, out)
}

fn flip_horizontal(w: u32, h: u32, src: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut out = vec![0u8; src.len()];
    for y in 0..h {
        for x in 0..w {
            let src_i = ((y * w + x) * 4) as usize;
            let nx = w - 1 - x;
            let dst_i = ((y * w + nx) * 4) as usize;
            out[dst_i..dst_i + 4].copy_from_slice(&src[src_i..src_i + 4]);
        }
    }
    (w, h, out)
}

#[derive(Default)]
struct ThumbState {
    texture: Option<egui::TextureHandle>,
    failed: bool,
}

struct PhotosApp {
    files: Vec<PathBuf>,
    index: Option<usize>,
    texture: Option<egui::TextureHandle>,
    base_pixels: Option<(u32, u32, Vec<u8>)>,
    rotation: u8,
    flipped: bool,
    original_size: Option<(u32, u32)>,
    shown_size: Option<(u32, u32)>,
    zoom: f32,
    meta_name: String,
    meta_format: String,
    meta_dims: String,
    meta_size: String,
    meta_path: String,
    error: String,
    status: String,
    show_settings: bool,
    show_filmstrip: bool,
    show_info: bool,
    registered: bool,
    integration_detail: String,
    toast: String,
    toast_until: Instant,
    icon: Option<egui::TextureHandle>,
    ctx: egui::Context,
    texture_seq: u64,
    thumbs: HashMap<PathBuf, ThumbState>,
    thumb_pending: HashSet<PathBuf>,
    thumb_tx: mpsc::Sender<(PathBuf, Result<(u32, u32, Vec<u8>), String>)>,
    thumb_rx: mpsc::Receiver<(PathBuf, Result<(u32, u32, Vec<u8>), String>)>,
    thumb_inflight: usize,
}

impl PhotosApp {
    fn new(ctx: egui::Context, initial: Option<PathBuf>) -> Self {
        let icon = icon_texture(&ctx);
        let (thumb_tx, thumb_rx) = mpsc::channel();
        let exe = current_exe_path();
        let (registered, integration_detail) = integration_status(&exe);
        let mut app = Self {
            files: Vec::new(),
            index: None,
            texture: None,
            base_pixels: None,
            rotation: 0,
            flipped: false,
            original_size: None,
            shown_size: None,
            zoom: 1.0,
            meta_name: String::new(),
            meta_format: String::new(),
            meta_dims: String::new(),
            meta_size: String::new(),
            meta_path: String::new(),
            error: String::new(),
            status: "Open a photo or a folder.".to_string(),
            show_settings: false,
            show_filmstrip: true,
            show_info: false,
            registered,
            integration_detail,
            toast: String::new(),
            toast_until: Instant::now(),
            icon,
            ctx,
            texture_seq: 0,
            thumbs: HashMap::new(),
            thumb_pending: HashSet::new(),
            thumb_tx,
            thumb_rx,
            thumb_inflight: 0,
        };
        if let Some(path) = initial {
            if path.is_dir() {
                app.open_folder_path(path);
            } else {
                app.open_path(path);
            }
        }
        app
    }

    fn current_path(&self) -> Option<PathBuf> {
        self.index.and_then(|i| self.files.get(i).cloned())
    }

    fn show_toast(&mut self, text: impl Into<String>) {
        self.toast = text.into();
        self.toast_until = Instant::now() + Duration::from_secs(6);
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
                self.show_toast(format!(
                    "Registered in Windows: Open with > Titanium Photos for {list}"
                ));
                self.status = "Windows Open with registration is up to date.".to_string();
                self.error.clear();
            }
            Err(e) => {
                self.refresh_integration();
                self.error = format!("Open with registration failed: {e}");
                self.show_toast(format!("Open with registration failed: {e}"));
            }
        }
    }

    fn remove_integration(&mut self) {
        match unregister_open_with() {
            Ok(()) => {
                self.refresh_integration();
                self.show_toast("Removed the Open with entry for Titanium Photos.");
                self.status = "Open with registration removed.".to_string();
                self.error.clear();
            }
            Err(e) => {
                self.refresh_integration();
                self.error = format!("Could not remove Open with registration: {e}");
            }
        }
    }

    fn load_current(&mut self) {
        self.texture = None;
        self.base_pixels = None;
        self.original_size = None;
        self.shown_size = None;
        self.rotation = 0;
        self.flipped = false;
        self.meta_name.clear();
        self.meta_format.clear();
        self.meta_dims.clear();
        self.meta_size.clear();
        self.meta_path.clear();
        self.error.clear();
        let Some(path) = self.current_path() else {
            return;
        };
        match load_image(&path) {
            Ok((w, h, rgba)) => {
                let (sw, sh, pixels) = downscale(w, h, rgba, 4096);
                self.base_pixels = Some((sw, sh, pixels));
                self.original_size = Some((w, h));
                self.apply_transform();
                let ext = extension_of(&path).to_ascii_uppercase();
                let bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                self.meta_name = file_name(&path);
                self.meta_format = if ext.is_empty() {
                    "IMAGE".to_string()
                } else {
                    ext
                };
                self.meta_dims = format!("{w} x {h} pixels");
                self.meta_size = format_size(bytes);
                self.meta_path = path.display().to_string();
                self.status = format!(
                    "Showing {} of {}",
                    self.index.map(|i| i + 1).unwrap_or(1),
                    self.files.len()
                );
            }
            Err(e) => {
                self.error = format!("Could not open {}: {e}", file_name(&path));
                self.status = self.error.clone();
            }
        }
    }

    fn apply_transform(&mut self) {
        let Some((w, h, base)) = self.base_pixels.clone() else {
            return;
        };
        let (mut cw, mut ch, mut data) = if self.flipped {
            flip_horizontal(w, h, &base)
        } else {
            (w, h, base)
        };
        for _ in 0..self.rotation {
            let (nw, nh, next) = rotate_right(cw, ch, &data);
            cw = nw;
            ch = nh;
            data = next;
        }
        self.shown_size = Some((cw, ch));
        self.texture_seq += 1;
        let image =
            egui::ColorImage::from_rgba_unmultiplied([cw as usize, ch as usize], &data);
        self.texture = Some(self.ctx.load_texture(
            format!("photo-{}", self.texture_seq),
            image,
            egui::TextureOptions::LINEAR,
        ));
    }

    fn receive_thumbnails(&mut self) {
        while let Ok((path, result)) = self.thumb_rx.try_recv() {
            self.thumb_pending.remove(&path);
            self.thumb_inflight = self.thumb_inflight.saturating_sub(1);
            match result {
                Ok((w, h, rgba)) => {
                    let image =
                        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    self.texture_seq += 1;
                    let texture = self.ctx.load_texture(
                        format!("thumb-{}", self.texture_seq),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.thumbs.insert(
                        path,
                        ThumbState {
                            texture: Some(texture),
                            failed: false,
                        },
                    );
                }
                Err(_) => {
                    self.thumbs.insert(
                        path,
                        ThumbState {
                            texture: None,
                            failed: true,
                        },
                    );
                }
            }
        }
    }

    fn request_thumbnails(&mut self) {
        if self.thumb_inflight >= 2 {
            return;
        }
        let files = self.files.clone();
        for path in files {
            if self.thumb_inflight >= 2 {
                break;
            }
            if self.thumbs.contains_key(&path) || self.thumb_pending.contains(&path) {
                continue;
            }
            self.thumb_pending.insert(path.clone());
            self.thumb_inflight += 1;
            let tx = self.thumb_tx.clone();
            std::thread::spawn(move || {
                let result = load_image(&path).map(|(w, h, rgba)| downscale(w, h, rgba, 96));
                let _ = tx.send((path, result));
            });
        }
    }

    fn set_folder_for(&mut self, path: &Path) {
        let Some(parent) = path.parent() else {
            self.files = vec![path.to_path_buf()];
            self.index = Some(0);
            return;
        };
        let mut files: Vec<PathBuf> = fs::read_dir(parent)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_file() && is_image(p))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        if !files.iter().any(|p| p == path) {
            files.push(path.to_path_buf());
            files.sort();
        }
        self.files = files;
        self.index = self.files.iter().position(|p| p == path);
    }

    fn open_path(&mut self, path: PathBuf) {
        self.set_folder_for(&path);
        self.load_current();
    }

    fn open_file_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                "Images",
                &[
                    "png", "jpg", "jpeg", "bmp", "gif", "ico", "tif", "tiff", "webp", "svg",
                ],
            )
            .add_filter("All files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            self.open_path(path);
        }
    }

    fn open_folder_path(&mut self, folder: PathBuf) -> bool {
        let mut files: Vec<PathBuf> = fs::read_dir(&folder)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_file() && is_image(p))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        if files.is_empty() {
            self.status = format!("No supported photos in {}", folder.display());
            self.show_toast(self.status.clone());
            return false;
        }
        self.files = files;
        self.index = Some(0);
        self.load_current();
        true
    }

    fn open_folder_dialog(&mut self) {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.open_folder_path(folder);
    }

    fn step(&mut self, delta: i32) {
        if self.files.is_empty() {
            return;
        }
        let len = self.files.len() as i32;
        let now = self.index.map(|i| i as i32).unwrap_or(0);
        let next = (now + delta).rem_euclid(len) as usize;
        self.index = Some(next);
        self.load_current();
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

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

impl eframe::App for PhotosApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(path) = dropped.into_iter().find(|p| p.is_file()) {
            self.open_path(path);
        }

        self.receive_thumbnails();
        if self.show_filmstrip && !self.files.is_empty() {
            self.request_thumbnails();
        }

        let mut want_settings = false;
        let mut want_manager = false;
        let mut want_check = false;
        let mut want_open = false;
        let mut want_folder = false;
        let mut want_prev = false;
        let mut want_next = false;
        let mut want_fit = false;
        let mut want_rotate_left = false;
        let mut want_rotate_right = false;
        let mut want_flip = false;
        let mut want_toggle_info = false;
        let mut want_toggle_filmstrip = false;
        let mut want_register = false;
        let mut want_remove = false;
        let mut want_default = false;
        let mut want_open_windows = false;
        let mut clicked_thumb: Option<usize> = None;
        let mut new_zoom = self.zoom;

        let mut next_key = false;
        let mut prev_key = false;
        let mut escape_key = false;
        ctx.input(|i| {
            if i.key_pressed(egui::Key::ArrowRight) {
                next_key = true;
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                prev_key = true;
            }
            if i.key_pressed(egui::Key::Escape) {
                escape_key = true;
            }
        });
        if next_key {
            self.step(1);
        }
        if prev_key {
            self.step(-1);
        }
        if escape_key {
            self.show_settings = false;
            self.show_info = false;
        }

        egui::TopBottomPanel::top("photos-header")
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon {
                        ui.add(egui::Image::new((tex.id(), egui::vec2(36.0, 36.0))));
                    }
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Titanium Photos")
                            .size(21.0)
                            .strong()
                            .color(ACCENT),
                    );
                    version_badge(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(accent_button("Titanium Apps"))
                            .on_hover_text("Open Titanium to install or update apps")
                            .clicked()
                        {
                            want_manager = true;
                        }
                        if ui.add(top_button("⚙ Settings")).clicked() {
                            want_settings = true;
                        }
                    });
                });
            });

        egui::TopBottomPanel::top("photos-actions")
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(16.0, 2.0)),
            )
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let has_image = self.texture.is_some();
                            let has_multi = self.files.len() > 1;
                            if ui.add(action_button("▣", "Open file", true)).clicked() {
                                want_open = true;
                            }
                            if ui.add(action_button("▤", "Open folder", true)).clicked() {
                                want_folder = true;
                            }
                            if ui.add(action_button("◀", "Previous", has_multi)).clicked() {
                                want_prev = true;
                            }
                            if ui.add(action_button("▶", "Next", has_multi)).clicked() {
                                want_next = true;
                            }
                            ui.separator();
                            if ui.add(action_button("−", "Zoom out", has_image)).clicked() {
                                new_zoom = (new_zoom / 1.25).clamp(0.1, 8.0);
                            }
                            if ui.add(action_button("＋", "Zoom in", has_image)).clicked() {
                                new_zoom = (new_zoom * 1.25).clamp(0.1, 8.0);
                            }
                            if ui.add(action_button("⛶", "Fit to screen", has_image)).clicked() {
                                want_fit = true;
                            }
                            if ui.add(action_button("↺", "Rotate left", has_image)).clicked() {
                                want_rotate_left = true;
                            }
                            if ui.add(action_button("↻", "Rotate right", has_image)).clicked() {
                                want_rotate_right = true;
                            }
                            if ui.add(action_button("⇆", "Flip", has_image)).clicked() {
                                want_flip = true;
                            }
                            if ui
                                .add(action_button("ⓘ", "Info / Metadata", has_image))
                                .clicked()
                            {
                                want_toggle_info = true;
                            }
                            if ui
                                .add(action_button("↗", "Open in Windows", has_image))
                                .clicked()
                            {
                                want_open_windows = true;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.vertical(|ui| {
                                        if ui
                                            .add(top_button("Open with > Titanium Photos"))
                                            .on_hover_text("Register or refresh the Windows right-click Open with entry for this account. No administrator rights are needed.")
                                            .clicked()
                                        {
                                            want_register = true;
                                        }
                                        if ui
                                            .add(top_button("Set default (Windows Settings)"))
                                            .on_hover_text("Open Windows Default Apps. Titanium Photos never changes your default app by itself.")
                                            .clicked()
                                        {
                                            want_default = true;
                                        }
                                    });
                                },
                            );
                        });
                    });
            });

        egui::TopBottomPanel::bottom("photos-bottom")
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
            )
            .show(ctx, |ui| {
                if self.show_filmstrip && !self.files.is_empty() {
                    egui::Frame::none()
                        .fill(CARD)
                        .stroke(Stroke::new(1.0_f32, LINE))
                        .rounding(egui::Rounding::same(10.0))
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt("titanium_photos_filmstrip")
                                .auto_shrink([false, true])
                                .max_height(74.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        for (i, path) in self.files.iter().enumerate() {
                                            let selected = self.index == Some(i);
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(88.0, 62.0),
                                                egui::Sense::click(),
                                            );
                                            let painter = ui.painter_at(rect);
                                            let fill = if selected {
                                                Color32::from_rgb(28, 56, 82)
                                            } else {
                                                CONTROL
                                            };
                                            painter.rect_filled(
                                                rect,
                                                egui::Rounding::same(6.0),
                                                fill,
                                            );
                                            if selected {
                                                painter.rect_stroke(
                                                    rect,
                                                    egui::Rounding::same(6.0),
                                                    Stroke::new(1.5_f32, ACCENT),
                                                );
                                            }
                                            if let Some(tex) = self
                                                .thumbs
                                                .get(path)
                                                .and_then(|t| t.texture.as_ref())
                                            {
                                                let inner = rect.shrink(5.0);
                                                let tw = tex.size()[0] as f32;
                                                let th = tex.size()[1] as f32;
                                                let scale = (inner.width() / tw)
                                                    .min(inner.height() / th)
                                                    .max(0.01);
                                                let size =
                                                    egui::vec2(tw * scale, th * scale);
                                                let img_rect = egui::Rect::from_center_size(
                                                    rect.center(),
                                                    size,
                                                );
                                                painter.image(
                                                    tex.id(),
                                                    img_rect,
                                                    egui::Rect::from_min_max(
                                                        egui::pos2(0.0, 0.0),
                                                        egui::pos2(1.0, 1.0),
                                                    ),
                                                    Color32::WHITE,
                                                );
                                            } else {
                                                let failed = self
                                                    .thumbs
                                                    .get(path)
                                                    .map(|t| t.failed)
                                                    .unwrap_or(false);
                                                let label = if failed { "!" } else { "…" };
                                                painter.text(
                                                    rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    label,
                                                    egui::FontId::proportional(14.0),
                                                    MUTED,
                                                );
                                            }
                                            if resp.clicked() {
                                                clicked_thumb = Some(i);
                                            }
                                            resp.on_hover_text(file_name(path));
                                        }
                                    });
                                });
                        });
                    ui.add_space(4.0);
                }
                ui.horizontal_wrapped(|ui| {
                    if self.meta_name.is_empty() {
                        ui.label(RichText::new("No photo open").size(11.5).color(MUTED));
                    } else {
                        ui.label(
                            RichText::new(self.meta_name.as_str())
                                .size(11.5)
                                .color(Color32::from_rgb(230, 238, 250)),
                        );
                        ui.label(RichText::new("  |  ").size(11.5).color(SOFT));
                        ui.label(RichText::new(self.meta_format.as_str()).size(11.5).color(MUTED));
                        ui.label(RichText::new("  |  ").size(11.5).color(SOFT));
                        ui.label(RichText::new(self.meta_dims.as_str()).size(11.5).color(MUTED));
                        ui.label(RichText::new("  |  ").size(11.5).color(SOFT));
                        ui.label(RichText::new(self.meta_size.as_str()).size(11.5).color(MUTED));
                    }
                    ui.add_space(10.0);
                    if ui
                        .add_enabled(self.files.len() > 1, small_button("◀"))
                        .clicked()
                    {
                        want_prev = true;
                    }
                    let counter = if let Some(i) = self.index {
                        format!("{} of {}", i + 1, self.files.len())
                    } else {
                        "0 of 0".to_string()
                    };
                    ui.label(RichText::new(counter).size(11.5).color(MUTED));
                    if ui
                        .add_enabled(self.files.len() > 1, small_button("▶"))
                        .clicked()
                    {
                        want_next = true;
                    }
                    ui.add_space(8.0);
                    ui.spacing_mut().slider_width = 110.0;
                    ui.add(egui::Slider::new(&mut new_zoom, 0.1..=8.0).show_value(false));
                    ui.label(
                        RichText::new(format!("{:.0}%", new_zoom * 100.0))
                            .size(11.0)
                            .color(MUTED),
                    );
                    if ui
                        .add_enabled(self.texture.is_some(), small_button("⛶"))
                        .on_hover_text("Fit to screen")
                        .clicked()
                    {
                        want_fit = true;
                    }
                    if ui
                        .add(top_button(if self.show_filmstrip {
                            "Filmstrip on"
                        } else {
                            "Filmstrip off"
                        }))
                        .on_hover_text("Show or hide the thumbnail strip")
                        .clicked()
                    {
                        want_toggle_filmstrip = true;
                    }
                });
                ui.horizontal(|ui| {
                    let status_text = if !self.error.is_empty() {
                        self.error.as_str()
                    } else {
                        self.status.as_str()
                    };
                    let color = if !self.error.is_empty() { WARN } else { SOFT };
                    ui.label(RichText::new(status_text).size(10.5).color(color));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (text, color) = if self.registered {
                            (
                                "System integration: Right-click Open with > Titanium Photos enabled",
                                OK,
                            )
                        } else {
                            (
                                "System integration: Open with > Titanium Photos not registered",
                                SOFT,
                            )
                        };
                        ui.label(RichText::new(text).size(10.5).color(color));
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin {
                        left: 16.0,
                        right: 16.0,
                        top: 4.0,
                        bottom: 4.0,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(CANVAS)
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .rounding(egui::Rounding::same(12.0))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        let area = ui.available_size();
                        if let (Some(tex), Some((sw, sh))) = (&self.texture, self.shown_size) {
                            let fit = (area.x / sw as f32)
                                .min(area.y / sh as f32)
                                .max(0.01);
                            let scale = fit * self.zoom;
                            let size = egui::vec2(sw as f32 * scale, sh as f32 * scale);
                            egui::ScrollArea::both()
                                .id_salt("titanium_photos_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.centered_and_justified(|ui| {
                                        ui.add(egui::Image::new((tex.id(), size)));
                                    });
                                });
                        } else {
                            ui.allocate_ui_with_layout(
                                area,
                                egui::Layout::centered_and_justified(egui::Direction::TopDown),
                                |ui| {
                                    egui::Frame::none()
                                        .fill(Color32::from_rgb(14, 26, 42))
                                        .stroke(Stroke::new(1.0_f32, LINE))
                                        .rounding(egui::Rounding::same(14.0))
                                        .inner_margin(egui::Margin::symmetric(34.0, 26.0))
                                        .show(ui, |ui| {
                                            ui.set_max_width(480.0);
                                            ui.vertical_centered(|ui| {
                                                if let Some(tex) = &self.icon {
                                                    ui.add(egui::Image::new((
                                                        tex.id(),
                                                        egui::vec2(56.0, 56.0),
                                                    )));
                                                }
                                                ui.add_space(6.0);
                                                ui.label(
                                                    RichText::new("Drop photos here")
                                                        .size(19.0)
                                                        .strong()
                                                        .color(Color32::from_rgb(235, 242, 252)),
                                                );
                                                ui.label(
                                                    RichText::new(
                                                        "or use Open file or Open folder to start viewing.",
                                                    )
                                                    .size(12.0)
                                                    .color(MUTED),
                                                );
                                                ui.add_space(10.0);
                                                ui.horizontal(|ui| {
                                                    if ui.add(accent_button("Open file")).clicked() {
                                                        want_open = true;
                                                    }
                                                    if ui.add(top_button("Open folder")).clicked() {
                                                        want_folder = true;
                                                    }
                                                });
                                                ui.add_space(8.0);
                                                ui.label(
                                                    RichText::new(
                                                        "PNG  ·  JPG  ·  JPEG  ·  BMP  ·  GIF  ·  ICO  ·  TIFF  ·  WEBP  ·  SVG",
                                                    )
                                                    .size(11.0)
                                                    .color(SOFT),
                                                );
                                            });
                                        });
                                },
                            );
                        }
                    });
            });

        if self.show_settings {
            let mut open = self.show_settings;
            let exe = current_exe_path();
            egui::Window::new("Titanium Photos settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(470.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Titanium Photos")
                            .size(18.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(RichText::new(format!("Version {VERSION}")).size(11.5).color(MUTED));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Views PNG, JPG, JPEG, BMP, GIF, ICO, TIFF, WEBP and SVG files. PNG and GIF load directly; other formats use the built-in Windows tools.",
                        )
                        .size(12.0)
                        .color(MUTED),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Windows integration")
                            .size(13.0)
                            .strong()
                            .color(Color32::from_rgb(230, 238, 250)),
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
                            .color(if self.registered { OK } else { WARN }),
                        );
                        ui.label(
                            RichText::new(self.integration_detail.as_str())
                                .size(11.5)
                                .color(MUTED),
                        );
                    });
                    ui.label(
                        RichText::new(format!("App path: {}", exe.display()))
                            .size(10.5)
                            .color(SOFT),
                    );
                    ui.label(
                        RichText::new(
                            "Open with registration is per Windows account (HKCU) and needs no administrator rights. It adds Titanium Photos to the right-click Open with menu; it never changes your default apps.",
                        )
                        .size(11.0)
                        .color(MUTED),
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
                        .color(SOFT),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(accent_button(if self.registered {
                                "Refresh Open with"
                            } else {
                                "Register Open with"
                            }))
                            .clicked()
                        {
                            want_register = true;
                        }
                        if ui.add(top_button("Set default in Windows")).clicked() {
                            want_default = true;
                        }
                        if self.registered
                            && ui.add(top_button("Remove registration")).clicked()
                        {
                            want_remove = true;
                        }
                    });
                    ui.label(
                        RichText::new(
                            "Default app changes are made in Windows Settings, Apps, Default apps. Titanium Photos does not set itself as default.",
                        )
                        .size(10.5)
                        .color(SOFT),
                    );
                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(
                        RichText::new("Viewer")
                            .size(13.0)
                            .strong()
                            .color(Color32::from_rgb(230, 238, 250)),
                    );
                    ui.checkbox(&mut self.show_filmstrip, "Show filmstrip");
                    ui.checkbox(&mut self.show_info, "Show Info / Metadata panel");
                    ui.add_space(10.0);
                    if ui.add(accent_button("Open Titanium to manage apps")).clicked() {
                        want_manager = true;
                    }
                    if ui.add(top_button("Check for app updates")).clicked() {
                        want_check = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "App data folder: {}",
                            brand::app_data_dir(brand::PHOTOS_DIR).display()
                        ))
                        .size(10.5)
                        .color(MUTED),
                    );
                });
            self.show_settings = open;
        }

        if let Some(i) = clicked_thumb {
            self.index = Some(i);
            self.load_current();
        }
        if want_open {
            self.open_file_dialog();
        }
        if want_folder {
            self.open_folder_dialog();
        }
        if want_prev {
            self.step(-1);
        }
        if want_next {
            self.step(1);
        }
        if want_fit {
            new_zoom = 1.0;
        }
        if want_rotate_left {
            self.rotation = (self.rotation + 3) % 4;
            self.apply_transform();
        }
        if want_rotate_right {
            self.rotation = (self.rotation + 1) % 4;
            self.apply_transform();
        }
        if want_flip {
            self.flipped = !self.flipped;
            self.apply_transform();
        }
        self.zoom = new_zoom.clamp(0.1, 8.0);
        if want_toggle_info {
            self.show_info = !self.show_info;
        }
        if want_toggle_filmstrip {
            self.show_filmstrip = !self.show_filmstrip;
        }
        if want_settings {
            self.refresh_integration();
            self.show_settings = true;
        }
        if want_open_windows {
            if let Some(path) = self.current_path() {
                if open_with_windows(&path) {
                    self.status = format!("Opened {} in Windows.", file_name(&path));
                } else {
                    self.error = "Windows could not open this file.".to_string();
                }
            }
        }
        if want_register {
            self.register_integration();
        }
        if want_remove {
            self.remove_integration();
        }
        if want_default {
            if open_default_apps() {
                self.status = "Opened Windows Default Apps settings. Choose Titanium Photos for the file types you want.".to_string();
            } else {
                self.error = "Could not open Windows Default Apps settings.".to_string();
            }
        }
        if want_manager {
            self.open_manager(false);
        }
        if want_check {
            self.open_manager(true);
        }

        if self.show_info && self.texture.is_some() {
            let folder = Path::new(&self.meta_path)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let rotation_text = format!(
                "{} degrees{}",
                self.rotation * 90,
                if self.flipped { ", flipped" } else { "" }
            );
            let zoom_text = format!("{:.0}%", self.zoom * 100.0);
            egui::Area::new(egui::Id::new("photos_info"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-28.0, 124.0))
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(16, 29, 45))
                        .stroke(Stroke::new(1.0_f32, LINE))
                        .rounding(egui::Rounding::same(10.0))
                        .inner_margin(12.0)
                        .show(ui, |ui| {
                            ui.set_max_width(340.0);
                            ui.label(
                                RichText::new("Info / Metadata")
                                    .size(13.0)
                                    .strong()
                                    .color(ACCENT),
                            );
                            ui.separator();
                            let row = |ui: &mut egui::Ui, label: &str, value: &str| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("{label}: "))
                                            .size(11.0)
                                            .color(SOFT),
                                    );
                                    ui.label(
                                        RichText::new(value)
                                            .size(11.0)
                                            .color(Color32::from_rgb(226, 236, 250)),
                                    );
                                });
                            };
                            row(ui, "File", self.meta_name.as_str());
                            row(ui, "Format", self.meta_format.as_str());
                            row(ui, "Dimensions", self.meta_dims.as_str());
                            row(ui, "Size", self.meta_size.as_str());
                            row(ui, "Folder", folder.as_str());
                            row(ui, "Rotation", rotation_text.as_str());
                            row(ui, "Zoom", zoom_text.as_str());
                        });
                });
        }

        let now = Instant::now();
        if !self.toast.is_empty() && now < self.toast_until {
            egui::Area::new(egui::Id::new("photos_toast"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 88.0))
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 34, 50))
                        .stroke(Stroke::new(1.0_f32, ACCENT))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(14.0, 9.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("✓ {}", self.toast))
                                    .size(12.0)
                                    .color(Color32::from_rgb(226, 244, 238)),
                            );
                        });
                });
        } else if !self.toast.is_empty() {
            self.toast.clear();
        }

        let active = now < self.toast_until || self.thumb_inflight > 0;
        ctx.request_repaint_after(if active {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(250)
        });
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [13.0 / 255.0, 24.0 / 255.0, 38.0 / 255.0, 1.0]
    }
}
