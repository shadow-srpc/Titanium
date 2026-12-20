//! Titanium Photos: a blue-themed image viewer for the Titanium Apps suite.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

use eframe::egui::{self, Color32, RichText, Stroke};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const BG: Color32 = Color32::from_rgb(13, 24, 38);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const INK: Color32 = Color32::from_rgb(12, 18, 28);

const IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "bmp", "gif", "ico", "tif", "tiff", "webp", "svg",
];

fn main() -> eframe::Result<()> {
    let title = "Titanium Photos".to_string();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([820.0, 600.0])
        .with_min_inner_size([520.0, 400.0]);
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
        Box::new(|cc| {
            style(&cc.egui_ctx);
            Ok(Box::new(PhotosApp::new(cc.egui_ctx.clone())))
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

struct PhotosApp {
    files: Vec<PathBuf>,
    index: Option<usize>,
    texture: Option<egui::TextureHandle>,
    original_size: Option<(u32, u32)>,
    shown_size: Option<(u32, u32)>,
    zoom: f32,
    info: String,
    error: String,
    status: String,
    show_settings: bool,
    icon: Option<egui::TextureHandle>,
    ctx: egui::Context,
    started: Instant,
}

impl PhotosApp {
    fn new(ctx: egui::Context) -> Self {
        let icon = icon_texture(&ctx);
        Self {
            files: Vec::new(),
            index: None,
            texture: None,
            original_size: None,
            shown_size: None,
            zoom: 1.0,
            info: String::new(),
            error: String::new(),
            status: format!("Titanium Photos {VERSION}. Open a photo or a folder."),
            show_settings: false,
            icon,
            ctx,
            started: Instant::now(),
        }
    }

    fn current_path(&self) -> Option<PathBuf> {
        self.index.and_then(|i| self.files.get(i).cloned())
    }

    fn load_current(&mut self) {
        self.texture = None;
        self.original_size = None;
        self.shown_size = None;
        self.error.clear();
        let Some(path) = self.current_path() else {
            return;
        };
        match load_image(&path) {
            Ok((w, h, rgba)) => {
                let (sw, sh, pixels) = downscale(w, h, rgba, 4096);
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [sw as usize, sh as usize],
                    &pixels,
                );
                self.texture = Some(self.ctx.load_texture(
                    format!("photo-{}-{}", self.started.elapsed().as_millis(), sw),
                    image,
                    egui::TextureOptions::LINEAR,
                ));
                self.original_size = Some((w, h));
                self.shown_size = Some((sw, sh));
                self.zoom = 1.0;
                let ext = extension_of(&path).to_ascii_uppercase();
                let bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                self.info = format!(
                    "{} | {ext} | {w} x {h} pixels | {:.1} KB",
                    file_name(&path),
                    bytes as f64 / 1024.0
                );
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

    fn open_folder_dialog(&mut self) {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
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
            return;
        }
        self.files = files;
        self.index = Some(0);
        self.load_current();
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
        let mut next_key = false;
        let mut prev_key = false;
        ctx.input(|i| {
            if i.key_pressed(egui::Key::ArrowRight) {
                next_key = true;
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                prev_key = true;
            }
        });
        if next_key {
            self.step(1);
        }
        if prev_key {
            self.step(-1);
        }
        let mut want_manager = false;
        let mut want_check = false;
        let mut want_open = false;
        let mut want_folder = false;
        let mut want_prev = false;
        let mut want_next = false;
        let mut zoom_in = false;
        let mut zoom_out = false;
        let mut zoom_fit = false;

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(14.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon {
                        ui.add(egui::Image::new((tex.id(), egui::vec2(34.0, 34.0))));
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Titanium Photos")
                                .size(18.0)
                                .strong()
                                .color(ACCENT),
                        );
                        ui.label(
                            RichText::new(format!("v{VERSION}"))
                                .size(11.0)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                    });
                });
                ui.add_space(6.0);
                egui::Frame::none()
                    .fill(CARD)
                    .rounding(egui::Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(top_button("Open file")).clicked() {
                                want_open = true;
                            }
                            if ui.add(top_button("Open folder")).clicked() {
                                want_folder = true;
                            }
                            if ui.add(top_button("Previous")).clicked() {
                                want_prev = true;
                            }
                            if ui.add(top_button("Next")).clicked() {
                                want_next = true;
                            }
                            if ui.add(top_button("Zoom in")).clicked() {
                                zoom_in = true;
                            }
                            if ui.add(top_button("Zoom out")).clicked() {
                                zoom_out = true;
                            }
                            if ui.add(top_button("Fit")).clicked() {
                                zoom_fit = true;
                            }
                            if ui
                                .add_enabled(
                                    self.current_path().is_some(),
                                    top_button("Open in Windows"),
                                )
                                .clicked()
                            {
                                if let Some(path) = self.current_path() {
                                    if open_with_windows(&path) {
                                        self.status =
                                            format!("Opened {} in Windows.", file_name(&path));
                                    }
                                }
                            }
                        });
                        if !self.info.is_empty() {
                            ui.label(
                                RichText::new(self.info.as_str())
                                    .size(11.5)
                                    .color(MUTED),
                            );
                        }
                        if !self.error.is_empty() {
                            ui.label(
                                RichText::new(self.error.as_str())
                                    .size(11.5)
                                    .color(Color32::from_rgb(251, 146, 60)),
                            );
                        }
                    });
                ui.add_space(8.0);

                egui::Frame::none()
                    .fill(CARD)
                    .rounding(egui::Rounding::same(10.0))
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        let area = ui.available_size();
                        if let (Some(tex), Some((sw, sh))) = (&self.texture, self.shown_size) {
                            let fit = (area.x / sw as f32)
                                .min(area.y / sh as f32)
                                .max(0.01);
                            let scale = fit * self.zoom;
                            let size = egui::vec2(sw as f32 * scale, sh as f32 * scale);
                            egui::ScrollArea::both()
                                .id_source("titanium_photos_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.centered_and_justified(|ui| {
                                        ui.add(egui::Image::new((tex.id(), size)));
                                    });
                                });
                        } else {
                            ui.allocate_ui_with_layout(
                                area,
                                egui::Layout::centered_and_justified(
                                    egui::Direction::TopDown,
                                ),
                                |ui| {
                                    ui.label(
                                        RichText::new(
                                            "Open a photo or drop files here.\nPNG, JPG, JPEG, BMP, GIF, ICO, TIFF, WEBP and SVG are supported.",
                                        )
                                        .size(13.0)
                                        .color(MUTED),
                                    );
                                },
                            );
                        }
                    });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "{} | Zoom {:.0}% | Version {}",
                        self.status,
                        self.zoom * 100.0,
                        VERSION
                    ))
                    .size(10.5)
                    .color(MUTED),
                );
            });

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
        if zoom_in {
            self.zoom = (self.zoom * 1.25).clamp(0.1, 16.0);
        }
        if zoom_out {
            self.zoom = (self.zoom / 1.25).clamp(0.1, 16.0);
        }
        if zoom_fit {
            self.zoom = 1.0;
        }

        if self.show_settings {
            let mut open = self.show_settings;
            egui::Window::new("Titanium Photos settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Titanium Photos")
                            .size(17.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(format!("Version {VERSION}"));
                    ui.label(
                        RichText::new(
                            "Views PNG, JPG, JPEG, BMP, GIF, ICO, TIFF, WEBP and SVG files. PNG and GIF load directly; other formats use the built-in Windows tools.",
                        )
                        .size(12.0)
                        .color(MUTED),
                    );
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
                            brand::app_data_dir(brand::PHOTOS_DIR).display()
                        ))
                        .size(10.5)
                        .color(MUTED),
                    );
                });
            self.show_settings = open;
        }

        if want_manager {
            self.open_manager(false);
        }
        if want_check {
            self.open_manager(true);
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [13.0 / 255.0, 24.0 / 255.0, 38.0 / 255.0, 1.0]
    }
}
