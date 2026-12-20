//! Titanium Player: music playback in the app and video playback through
//! the Windows player, with a playlist in the Titanium Apps suite.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

use eframe::egui::{self, Color32, RichText, Stroke};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const BG: Color32 = Color32::from_rgb(13, 24, 38);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const INK: Color32 = Color32::from_rgb(12, 18, 28);

const AUDIO_EXTS: &[&str] = &[
    "mp3", "wav", "ogg", "oga", "flac", "m4a", "aac", "opus", "wma", "aiff", "aif",
];
const VIDEO_EXTS: &[&str] = &[
    "mp4", "m4v", "mov", "mkv", "avi", "webm", "wmv", "mpg", "mpeg", "3gp", "ts", "m2ts",
    "flv", "vob", "ogv",
];

fn main() -> eframe::Result<()> {
    let title = "Titanium Player".to_string();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([620.0, 560.0])
        .with_min_inner_size([500.0, 440.0]);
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
            Ok(Box::new(PlayerApp::new(cc.egui_ctx.clone())))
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

fn play_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(14.0).strong().color(INK))
        .fill(ACCENT)
        .rounding(egui::Rounding::same(8.0))
        .min_size(egui::vec2(96.0, 38.0))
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

enum AudioCmd {
    Play(PathBuf),
    Pause,
    Resume,
    Stop,
    Volume(f32),
}

enum AudioMsg {
    Finished,
    Error(PathBuf, String),
}

fn audio_worker(rx: Receiver<AudioCmd>, tx: Sender<AudioMsg>) {
    let mut out: Option<(OutputStream, OutputStreamHandle)> = None;
    let mut sink: Option<Sink> = None;
    let mut volume = 0.8_f32;
    loop {
        let message = rx.recv_timeout(Duration::from_millis(120));
        match message {
            Ok(AudioCmd::Play(path)) => {
                if out.is_none() {
                    match OutputStream::try_default() {
                        Ok(pair) => out = Some(pair),
                        Err(e) => {
                            let _ = tx.send(AudioMsg::Error(
                                path,
                                format!("No audio output device ({e})"),
                            ));
                            continue;
                        }
                    }
                }
                sink = None;
                let Some((_, handle)) = &out else {
                    continue;
                };
                let file = match File::open(&path) {
                    Ok(f) => f,
                    Err(e) => {
                        let _ = tx.send(AudioMsg::Error(path, format!("Cannot open file ({e})")));
                        continue;
                    }
                };
                let decoder = match Decoder::new(BufReader::new(file)) {
                    Ok(d) => d,
                    Err(e) => {
                        let _ = tx.send(AudioMsg::Error(path, format!("Cannot decode ({e})")));
                        continue;
                    }
                };
                match Sink::try_new(handle) {
                    Ok(new_sink) => {
                        new_sink.set_volume(volume);
                        new_sink.append(decoder);
                        sink = Some(new_sink);
                    }
                    Err(e) => {
                        let _ = tx.send(AudioMsg::Error(
                            path,
                            format!("Cannot start playback ({e})"),
                        ));
                    }
                }
            }
            Ok(AudioCmd::Pause) => {
                if let Some(s) = &sink {
                    s.pause();
                }
            }
            Ok(AudioCmd::Resume) => {
                if let Some(s) = &sink {
                    s.play();
                }
            }
            Ok(AudioCmd::Stop) => {
                sink = None;
            }
            Ok(AudioCmd::Volume(v)) => {
                volume = v.clamp(0.0, 1.0);
                if let Some(s) = &sink {
                    s.set_volume(volume);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if let Some(s) = &sink {
            if s.empty() {
                sink = None;
                let _ = tx.send(AudioMsg::Finished);
            }
        }
    }
}

struct PlayerApp {
    playlist: Vec<PathBuf>,
    current: Option<usize>,
    playing: bool,
    paused: bool,
    volume: f32,
    status: String,
    show_settings: bool,
    tx: Sender<AudioCmd>,
    rx: Receiver<AudioMsg>,
    icon: Option<egui::TextureHandle>,
}

impl PlayerApp {
    fn new(ctx: egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (msg_tx, msg_rx) = mpsc::channel();
        thread::spawn(move || audio_worker(cmd_rx, msg_tx));
        let icon = icon_texture(&ctx);
        Self {
            playlist: Vec::new(),
            current: None,
            playing: false,
            paused: false,
            volume: 0.8,
            status: format!("Titanium Player {VERSION}. Open a file or a folder to start."),
            show_settings: false,
            tx: cmd_tx,
            rx: msg_rx,
            icon,
        }
    }

    fn pump(&mut self) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                AudioMsg::Finished => {
                    if let Some(i) = self.current {
                        if i + 1 < self.playlist.len() {
                            self.current = Some(i + 1);
                            self.play_current();
                        } else {
                            self.playing = false;
                            self.paused = false;
                            self.status = "Finished the playlist.".to_string();
                        }
                    }
                }
                AudioMsg::Error(path, reason) => {
                    if open_with_windows(&path) {
                        self.status = format!(
                            "{reason}. Opened {} in the Windows player.",
                            file_name(&path)
                        );
                    } else {
                        self.status = format!("{reason}.");
                    }
                    self.playing = false;
                    self.paused = false;
                }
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
        if is_video(&path) {
            if open_with_windows(&path) {
                self.status = format!(
                    "Opened {} in the Windows video player.",
                    file_name(&path)
                );
            } else {
                self.status = format!("Could not open {}.", file_name(&path));
            }
            self.playing = false;
            self.paused = false;
            return;
        }
        if !is_audio(&path) {
            if open_with_windows(&path) {
                self.status = format!("Opened {} with the Windows player.", file_name(&path));
            } else {
                self.status = "That file type is not supported.".to_string();
            }
            self.playing = false;
            self.paused = false;
            return;
        }
        let _ = self.tx.send(AudioCmd::Volume(self.volume));
        let _ = self.tx.send(AudioCmd::Play(path.clone()));
        self.playing = true;
        self.paused = false;
        self.status = format!("Playing {}", file_name(&path));
    }

    fn toggle_play(&mut self) {
        if self.playing {
            if self.paused {
                let _ = self.tx.send(AudioCmd::Resume);
                self.paused = false;
                self.status = "Playing".to_string();
            } else {
                let _ = self.tx.send(AudioCmd::Pause);
                self.paused = true;
                self.status = "Paused".to_string();
            }
        } else {
            self.play_current();
        }
    }

    fn stop(&mut self) {
        let _ = self.tx.send(AudioCmd::Stop);
        self.playing = false;
        self.paused = false;
        self.status = "Stopped".to_string();
    }

    fn step(&mut self, delta: i32) {
        if self.playlist.is_empty() {
            return;
        }
        let len = self.playlist.len() as i32;
        let now = self.current.map(|i| i as i32).unwrap_or(0);
        let next = (now + delta).rem_euclid(len) as usize;
        self.current = Some(next);
        self.play_current();
    }

    fn add_file(&mut self, path: PathBuf, play: bool) {
        if !self.playlist.iter().any(|p| p == &path) {
            self.playlist.push(path.clone());
        }
        if play {
            self.current = self.playlist.iter().position(|p| p == &path);
            self.play_current();
        } else if self.current.is_none() {
            self.current = Some(0);
        }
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
        if let Some(paths) = picked {
            let first = paths.first().cloned();
            for path in paths {
                self.add_file(path, false);
            }
            if let Some(path) = first {
                self.current = self.playlist.iter().position(|p| p == &path);
                self.play_current();
            }
        }
    }

    fn open_folder(&mut self) {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let mut files: Vec<PathBuf> = fs::read_dir(&folder)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_file() && is_media(p))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        if files.is_empty() {
            self.status = format!("No supported media files in {}", folder.display());
            return;
        }
        self.playlist = files;
        self.current = Some(0);
        self.playing = false;
        self.paused = false;
        self.status = format!("Loaded {} files", self.playlist.len());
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

impl eframe::App for PlayerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump();
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for path in dropped {
            if path.is_file() {
                self.add_file(path, true);
            }
        }
        let mut want_manager = false;
        let mut want_check = false;
        let mut clicked_row: Option<usize> = None;

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(14.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon {
                        ui.add(egui::Image::new((tex.id(), egui::vec2(34.0, 34.0))));
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Titanium Player")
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
                ui.add_space(8.0);

                egui::Frame::none()
                    .fill(CARD)
                    .rounding(egui::Rounding::same(10.0))
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        let current_name = self
                            .current
                            .and_then(|i| self.playlist.get(i))
                            .map(|p| file_name(p))
                            .unwrap_or_else(|| "Nothing playing".to_string());
                        ui.label(
                            RichText::new(current_name)
                                .size(16.0)
                                .strong()
                                .color(Color32::from_rgb(245, 246, 250)),
                        );
                        ui.label(
                            RichText::new(self.status.as_str())
                                .size(11.5)
                                .color(MUTED),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(top_button("Open file")).clicked() {
                                self.open_files();
                            }
                            if ui.add(top_button("Open folder")).clicked() {
                                self.open_folder();
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(top_button("Previous")).clicked() {
                                self.step(-1);
                            }
                            if ui
                                .add(play_button(if self.playing && !self.paused {
                                    "Pause"
                                } else {
                                    "Play"
                                }))
                                .clicked()
                            {
                                self.toggle_play();
                            }
                            if ui.add(top_button("Stop")).clicked() {
                                self.stop();
                            }
                            if ui.add(top_button("Next")).clicked() {
                                self.step(1);
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Volume").size(12.0).color(MUTED));
                            let mut volume = self.volume;
                            if ui
                                .add(egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false))
                                .changed()
                            {
                                self.volume = volume;
                                let _ = self.tx.send(AudioCmd::Volume(volume));
                            }
                            ui.label(format!("{:.0}%", self.volume * 100.0));
                        });
                        ui.label(
                            RichText::new(
                                "Audio: mp3, wav, ogg, flac, m4a, aac, opus, wma, aiff. Video and other files open in the Windows player: mp4, m4v, mov, mkv, avi, webm, wmv, mpg, mpeg, 3gp, ts, flv.",
                            )
                            .size(10.5)
                            .color(MUTED),
                        );
                    });
                ui.add_space(8.0);

                egui::Frame::none()
                    .fill(CARD)
                    .rounding(egui::Rounding::same(10.0))
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Playlist")
                                    .size(13.0)
                                    .strong()
                                    .color(ACCENT),
                            );
                            ui.label(
                                RichText::new(format!("{} files", self.playlist.len()))
                                    .size(11.0)
                                    .color(MUTED),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.add(top_button("Clear")).clicked() {
                                        self.stop();
                                        self.playlist.clear();
                                        self.current = None;
                                        self.status = "Playlist cleared.".to_string();
                                    }
                                },
                            );
                        });
                        ui.separator();
                        let height = (ui.available_height() - 30.0).max(100.0);
                        egui::ScrollArea::vertical()
                            .id_source("titanium_player_playlist")
                            .auto_shrink([false, false])
                            .max_height(height)
                            .show(ui, |ui| {
                                if self.playlist.is_empty() {
                                    ui.label(
                                        RichText::new(
                                            "No files yet. Press Open file, Open folder, or drop files here.",
                                        )
                                        .size(12.0)
                                        .color(MUTED),
                                    );
                                }
                                for (i, path) in self.playlist.iter().enumerate() {
                                    let active = self.current == Some(i);
                                    let kind = if is_video(path) { "VIDEO" } else { "AUDIO" };
                                    let label = format!(
                                        "{:>2}. [{}] {}",
                                        i + 1,
                                        kind,
                                        file_name(path)
                                    );
                                    if ui.selectable_label(active, label).clicked() {
                                        clicked_row = Some(i);
                                        let _ = path;
                                    }
                                }
                            });
                    });

                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Status: {} | Version {}",
                        self.status, VERSION
                    ))
                    .size(10.5)
                    .color(MUTED),
                );
            });

        if let Some(i) = clicked_row {
            self.current = Some(i);
            self.play_current();
        }

        if self.show_settings {
            let mut open = self.show_settings;
            egui::Window::new("Titanium Player settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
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
                            "Audio plays in this window. Video files open in the Windows default player.",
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
                            brand::app_data_dir(brand::PLAYER_DIR).display()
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
        ctx.request_repaint_after(Duration::from_millis(120));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [13.0 / 255.0, 24.0 / 255.0, 38.0 / 255.0, 1.0]
    }
}
