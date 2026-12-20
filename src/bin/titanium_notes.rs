//! Titanium Notes: a tabbed Windows notepad in the Titanium Apps suite.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

use eframe::egui::{self, Color32, RichText, Stroke};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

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
}

impl Default for NoteSettings {
    fn default() -> Self {
        Self {
            theme: NoteTheme::Blue,
            font: NoteFont::UbuntuLight,
            font_size: 15.0,
            wrap: true,
            show_status_bar: true,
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
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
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

fn remember_file(path: &PathBuf) {
    let dir = notes_data_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join("last-file.txt"), path.to_string_lossy().as_bytes());
}

fn main() -> eframe::Result<()> {
    let title = "Titanium Notes".to_string();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([860.0, 620.0])
        .with_min_inner_size([520.0, 360.0]);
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
            Ok(Box::new(NotesApp::new(cc.egui_ctx.clone())))
        }),
    )
}

fn top_button(p: Palette, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(13.0).color(p.text))
        .fill(p.control)
        .stroke(Stroke::new(1.0_f32, p.line))
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 30.0))
}

fn accent_button(p: Palette, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(13.0).strong().color(p.ink))
        .fill(p.accent)
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 30.0))
}

struct Doc {
    text: String,
    path: Option<PathBuf>,
    dirty: bool,
}

impl Doc {
    fn new() -> Self {
        Self {
            text: String::new(),
            path: None,
            dirty: false,
        }
    }

    fn name(&self) -> String {
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".to_string());
        if self.dirty {
            format!("{name} *")
        } else {
            name
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    CloseTab(usize),
    Quit,
}

struct NotesApp {
    docs: Vec<Doc>,
    active: usize,
    settings: NoteSettings,
    show_settings: bool,
    show_find: bool,
    find_text: String,
    replace_text: String,
    status: String,
    pending: Pending,
    allow_close: bool,
    cursor_line: usize,
    cursor_col: usize,
    applied_theme: NoteTheme,
    applied_font: NoteFont,
    ctx: egui::Context,
}

impl NotesApp {
    fn new(ctx: egui::Context) -> Self {
        let _ = fs::create_dir_all(notes_data_dir());
        let settings = load_settings();
        apply_visuals(&ctx, palette(settings.theme));
        apply_fonts(&ctx, settings.font);
        Self {
            docs: vec![Doc::new()],
            active: 0,
            applied_theme: settings.theme,
            applied_font: settings.font,
            settings,
            show_settings: false,
            show_find: false,
            find_text: String::new(),
            replace_text: String::new(),
            status: "New note".to_string(),
            pending: Pending::None,
            allow_close: false,
            cursor_line: 1,
            cursor_col: 1,
            ctx,
        }
    }

    fn title(&self) -> String {
        let doc = &self.docs[self.active];
        format!("{} - Titanium Notes", doc.name())
    }

    fn any_dirty(&self) -> bool {
        self.docs.iter().any(|d| d.dirty)
    }

    fn save_text_to(&mut self, idx: usize, path: PathBuf) -> bool {
        match fs::write(&path, self.docs[idx].text.as_bytes()) {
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
            .add_filter("Text files", &["txt", "md", "log", "csv"])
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
        self.status = "New tab".to_string();
    }

    fn open_path(&mut self, path: PathBuf) {
        match fs::read(&path) {
            Ok(bytes) => {
                remember_file(&path);
                self.docs.push(Doc {
                    text: String::from_utf8_lossy(&bytes).into_owned(),
                    path: Some(path.clone()),
                    dirty: false,
                });
                self.active = self.docs.len() - 1;
                self.status = format!("Opened {}", path.display());
            }
            Err(e) => self.status = format!("Could not open: {e}"),
        }
    }

    fn open_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("Text files", &["txt", "md", "log", "csv", "json", "xml"])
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
    }

    fn replace_all(&mut self) {
        if self.find_text.is_empty() {
            return;
        }
        let before = self.docs[self.active].text.clone();
        let replaced = before.replace(&self.find_text, &self.replace_text);
        if replaced != before {
            self.docs[self.active].text = replaced;
            self.docs[self.active].dirty = true;
            self.status = "Replaced all matches".to_string();
        } else {
            self.status = "No matches to replace".to_string();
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

impl eframe::App for NotesApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let p = palette(self.settings.theme);
        if self.settings.theme != self.applied_theme {
            apply_visuals(ctx, p);
            self.applied_theme = self.settings.theme;
            save_settings(&self.settings);
        }
        if self.settings.font != self.applied_font {
            apply_fonts(ctx, self.settings.font);
            self.applied_font = self.settings.font;
            save_settings(&self.settings);
        }

        // Files dropped on the window open in new tabs.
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

        let mut want_new_tab = false;
        let mut want_open = false;
        let mut want_save = false;
        let mut want_save_as = false;
        let mut want_find = false;
        let mut want_close_tab = false;
        let mut want_manager = false;
        let mut want_check = false;
        let mut zoom_delta = 0.0;
        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(egui::Key::N) {
                want_new_tab = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::O) {
                want_open = true;
            }
            if i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::S) {
                want_save_as = true;
            } else if i.modifiers.command && i.key_pressed(egui::Key::S) {
                want_save = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::F) {
                want_find = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::W) {
                want_close_tab = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Plus) {
                zoom_delta = 1.0;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Minus) {
                zoom_delta = -1.0;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Num0) {
                zoom_delta = 100.0;
            }
        });
        if zoom_delta == 100.0 {
            self.settings.font_size = 15.0;
            save_settings(&self.settings);
        } else if zoom_delta != 0.0 {
            self.settings.font_size = (self.settings.font_size + zoom_delta).clamp(8.0, 48.0);
            save_settings(&self.settings);
        }

        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::none()
                    .fill(p.card)
                    .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                    .stroke(Stroke::new(1.0_f32, p.line)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Titanium Notes").size(17.0).strong().color(p.accent));
                    ui.separator();
                    if ui.add(top_button(p, "New Tab")).clicked() {
                        want_new_tab = true;
                    }
                    if ui.add(top_button(p, "Open")).clicked() {
                        want_open = true;
                    }
                    if ui.add(top_button(p, "Save")).clicked() {
                        want_save = true;
                    }
                    if ui.add(top_button(p, "Save As")).clicked() {
                        want_save_as = true;
                    }
                    if ui.add(top_button(p, "Find")).clicked() {
                        want_find = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(accent_button(p, "Titanium Apps"))
                            .on_hover_text("Open Titanium to install or update apps")
                            .clicked()
                        {
                            want_manager = true;
                        }
                        if ui.add(top_button(p, "Settings")).clicked() {
                            self.show_settings = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let mut switch_to = None;
                    let mut close_now = None;
                    for (i, doc) in self.docs.iter().enumerate() {
                        let selected = i == self.active;
                        if ui.selectable_label(selected, doc.name()).clicked() {
                            switch_to = Some(i);
                        }
                        if ui
                            .small_button("x")
                            .on_hover_text("Close tab")
                            .clicked()
                        {
                            close_now = Some(i);
                        }
                    }
                    if ui.small_button("+").on_hover_text("New tab").clicked() {
                        want_new_tab = true;
                    }
                    if let Some(i) = switch_to {
                        self.active = i;
                    }
                    if let Some(i) = close_now {
                        if self.docs[i].dirty {
                            self.pending = Pending::CloseTab(i);
                        } else {
                            self.close_tab_now(i);
                        }
                    }
                });
                if self.show_find {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Find:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.find_text)
                                .desired_width(150.0),
                        );
                        ui.label("Replace:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.replace_text)
                                .desired_width(150.0),
                        );
                        let matches = if self.find_text.is_empty() {
                            0
                        } else {
                            self.docs[self.active]
                                .text
                                .matches(&self.find_text)
                                .count()
                        };
                        ui.label(
                            RichText::new(format!("{matches} matches"))
                                .size(11.5)
                                .color(p.muted),
                        );
                        if ui.add(top_button(p, "Replace all")).clicked() {
                            self.replace_all();
                        }
                        if ui.add(top_button(p, "Close")).clicked() {
                            self.show_find = false;
                        }
                    });
                }
            });

        if self.settings.show_status_bar {
            egui::TopBottomPanel::bottom("status")
                .frame(
                    egui::Frame::none()
                        .fill(p.card)
                        .inner_margin(egui::Margin::symmetric(12.0, 4.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let text = &self.docs[self.active].text;
                        let lines = text.lines().count().max(1);
                        let words = text.split_whitespace().count();
                        ui.label(
                            RichText::new(format!(
                                "Ln {}  Col {}  Lines {}  Words {}  Chars {}  |  {}",
                                self.cursor_line,
                                self.cursor_col,
                                lines,
                                words,
                                text.chars().count(),
                                VERSION
                            ))
                            .size(11.0)
                            .color(p.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(self.status.as_str())
                                    .size(11.0)
                                    .color(p.muted),
                            );
                        });
                    });
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.bg).inner_margin(10.0))
            .show(ctx, |ui| {
                let h = (ui.available_height() - 4.0).max(120.0);
                egui::Frame::none()
                    .fill(p.card)
                    .rounding(egui::Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, p.line))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        let active = self.active;
                        let wrap = self.settings.wrap;
                        let font_size = self.settings.font_size;
                        let scroll_id = format!("titanium_notes_scroll_{active}");
                        let mut changed = false;
                        let mut cursor_index: Option<usize> = None;
                        {
                            let doc = &mut self.docs[active];
                            let mut show_editor = |ui: &mut egui::Ui| {
                                let desired_w = if wrap {
                                    ui.available_width()
                                } else {
                                    4000.0
                                };
                                let rows = (((h - 8.0) / (font_size * 1.25)).ceil() as usize).max(8);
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
                                changed = output.response.changed();
                                cursor_index = output
                                    .cursor_range
                                    .map(|r| r.primary.ccursor.index);
                            };
                            if wrap {
                                egui::ScrollArea::vertical()
                                    .id_source(scroll_id)
                                    .auto_shrink([false, false])
                                    .max_height(h)
                                    .show(ui, show_editor);
                            } else {
                                egui::ScrollArea::both()
                                    .id_source(scroll_id)
                                    .auto_shrink([false, false])
                                    .max_height(h)
                                    .show(ui, show_editor);
                            }
                        }
                        if changed {
                            self.docs[active].dirty = true;
                            self.status = "Edited".to_string();
                        }
                        if let Some(index) = cursor_index {
                            let text = &self.docs[active].text;
                            let mut line = 1usize;
                            let mut col = 1usize;
                            for (n, ch) in text.chars().enumerate() {
                                if n >= index {
                                    break;
                                }
                                if ch == '\n' {
                                    line += 1;
                                    col = 1;
                                } else {
                                    col += 1;
                                }
                            }
                            self.cursor_line = line;
                            self.cursor_col = col;
                        }
                    });
            });

        if self.show_settings {
            let mut open = self.show_settings;
            let before = self.settings.clone();
            egui::Window::new("Titanium Notes settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(RichText::new("Titanium Notes").size(18.0).strong().color(p.accent));
                    ui.label(format!("Version {VERSION}"));
                    ui.add_space(6.0);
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
                    ui.checkbox(&mut self.settings.wrap, "Wrap long lines");
                    ui.checkbox(&mut self.settings.show_status_bar, "Show the status bar");
                    if ui.button("Reset settings to defaults").clicked() {
                        self.settings = NoteSettings::default();
                    }
                    ui.add_space(8.0);
                    if ui.add(accent_button(p, "Open Titanium to manage apps")).clicked() {
                        want_manager = true;
                    }
                    if ui.add(top_button(p, "Check for app updates")).clicked() {
                        want_check = true;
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
            if serde_json::to_string(&before).ok() != serde_json::to_string(&self.settings).ok() {
                save_settings(&self.settings);
            }
        }

        if self.pending != Pending::None {
            let mut choose_save = false;
            let mut choose_discard = false;
            let mut choose_cancel = false;
            let message = match self.pending {
                Pending::Quit => "Some tabs have changes you have not saved.",
                Pending::CloseTab(i) => {
                    if i < self.docs.len() && self.docs[i].dirty {
                        "This tab has changes you have not saved."
                    } else {
                        ""
                    }
                }
                Pending::None => "",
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
                    Pending::CloseTab(i) => self.save_doc(i),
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

        if want_new_tab {
            self.new_tab();
        }
        if want_open {
            self.open_dialog();
        }
        if want_save {
            let i = self.active;
            self.save_doc(i);
        }
        if want_save_as {
            let i = self.active;
            self.save_doc_as(i);
        }
        if want_find {
            self.show_find = !self.show_find;
        }
        if want_close_tab {
            let i = self.active;
            if self.docs[i].dirty {
                self.pending = Pending::CloseTab(i);
            } else {
                self.close_tab_now(i);
            }
        }
        if want_manager {
            self.open_manager(false);
        }
        if want_check {
            self.open_manager(true);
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
