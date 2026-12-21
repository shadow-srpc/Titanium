//! The uninstall window. It lives in its own module so that `uninstaller.exe`
//! and a copy of `installer.exe` renamed to `uninstaller.exe` show the same UI.
use crate::setup;
use eframe::egui::{self, Color32, RichText};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

// The same Blue theme as the Titanium Guard app.
const BG: Color32 = Color32::from_rgb(13, 24, 38);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const DANGER: Color32 = Color32::from_rgb(251, 146, 60);
const RED: Color32 = Color32::from_rgb(185, 28, 28);
const OK: Color32 = Color32::from_rgb(74, 222, 128);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const INK: Color32 = Color32::from_rgb(12, 18, 28);

pub fn run() -> eframe::Result<()> {
    // A per-user install belongs to this account and needs no rights. Only a
    // shared install in Program Files asks Windows for administrator rights.
    let allowed = setup::is_admin() || !setup::needs_admin_to_uninstall();
    if !allowed && setup::relaunch_elevated() {
        return Ok(());
    }
    let title = "Titanium Apps Uninstaller".to_string();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([500.0, 400.0])
        .with_min_inner_size([460.0, 360.0]);
    if let Some(icon) = setup::icon() {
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
            Ok(Box::new(UninstallApp::new(cc.egui_ctx.clone(), allowed)))
        }),
    )
}

enum Msg {
    Progress(f32, String),
    Done(Result<(), String>),
}

struct UninstallApp {
    allowed: bool,
    keep_settings: bool,
    error: Option<String>,
    progress: f32,
    step: String,
    started_at: Option<Instant>,
    started: bool,
    removed: bool,
    removed_at: Option<Instant>,
    rx: Option<Receiver<Msg>>,
    icon: Option<egui::TextureHandle>,
    ctx: egui::Context,
}

impl UninstallApp {
    fn new(ctx: egui::Context, allowed: bool) -> Self {
        let icon = setup::icon_texture(&ctx);
        Self {
            allowed,
            keep_settings: true,
            error: None,
            progress: 0.0,
            step: String::new(),
            started_at: None,
            started: false,
            removed: false,
            removed_at: None,
            rx: None,
            icon,
            ctx,
        }
    }

    fn run_uninstall(&mut self) {
        if !self.allowed {
            let message = "Administrator rights are required to remove a program installed for all users. Close this window and run the uninstaller again, choosing Yes at the Windows prompt.".to_string();
            setup::setup_log(format!("uninstall blocked: {message}"));
            self.error = Some(message);
            return;
        }
        let keep = self.keep_settings;
        setup::setup_log(format!(
            "uninstall requested from {}, keep settings: {keep}",
            setup::install_dir().display()
        ));
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.error = None;
        self.progress = 0.0;
        self.step = "Starting".to_string();
        self.started_at = Some(Instant::now());
        self.started = true;
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let result = setup::uninstall(keep, &mut |p, msg| {
                setup::setup_log(format!("uninstall: {:.0}% {msg}", p * 100.0));
                let _ = tx.send(Msg::Progress(p, msg));
                ctx.request_repaint();
            });
            match &result {
                Ok(()) => setup::setup_log("uninstall result: success"),
                Err(e) => setup::setup_log(format!("uninstall result: failed: {e}")),
            }
            let _ = tx.send(Msg::Done(result));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        let mut finished = None;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    Msg::Progress(p, msg) => {
                        self.progress = p;
                        self.step = msg;
                    }
                    Msg::Done(result) => finished = Some(result),
                }
            }
        }
        if let Some(result) = finished {
            self.rx = None;
            match result {
                Ok(()) => {
                    self.progress = 1.0;
                    self.removed = true;
                    self.removed_at = Some(Instant::now());
                }
                Err(e) => {
                    self.error = Some(e);
                }
            }
        }
    }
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
        egui::FontData::from_static(include_bytes!("../payload/fonts/Ubuntu-Light.ttf")),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "ubuntu-light".to_owned());
    let font_path = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join("Fonts")
        .join("segoeui.ttf");
    if let Ok(bytes) = std::fs::read(font_path) {
        fonts
            .font_data
            .insert("segoe-ui".to_owned(), egui::FontData::from_owned(bytes));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(1, "segoe-ui".to_owned());
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(14.0, 8.0);
        s.spacing.interact_size = egui::vec2(44.0, 34.0);
    });
}

fn primary(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(14.0).strong().color(INK))
        .fill(ACCENT)
        .rounding(egui::Rounding::same(8.0))
        .min_size(egui::vec2(140.0, 40.0))
}

fn secondary(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(13.5))
        .fill(CONTROL)
        .rounding(egui::Rounding::same(8.0))
        .min_size(egui::vec2(112.0, 40.0))
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::none()
        .fill(CARD)
        .rounding(egui::Rounding::same(12.0))
        .inner_margin(egui::Margin::symmetric(16.0, 14.0))
        .stroke(egui::Stroke::new(1.0_f32, LINE))
        .show(ui, add)
        .inner
}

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

fn eta_text(progress: f32, started: Option<Instant>) -> String {
    if progress >= 0.999 {
        return "Finishing".to_string();
    }
    let Some(started) = started else {
        return "Estimating time left...".to_string();
    };
    if progress < 0.03 || started.elapsed().as_secs() < 1 {
        return "Estimating time left...".to_string();
    }
    let remaining = started.elapsed().as_secs_f64() * (1.0 - progress as f64) / progress as f64;
    format!(
        "Estimated time left: {}",
        human_eta(remaining.ceil().max(1.0) as u64)
    )
}

fn check_mark(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let a = center + egui::vec2(-4.5, 0.0);
    let b = center + egui::vec2(-1.0, 3.8);
    let c = center + egui::vec2(5.0, -3.8);
    painter.line_segment([a, b], egui::Stroke::new(2.2_f32, color));
    painter.line_segment([b, c], egui::Stroke::new(2.2_f32, color));
}

fn error_note(ui: &mut egui::Ui, text: &str) {
    egui::Frame::none()
        .fill(DANGER.gamma_multiply(0.14))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
        .stroke(egui::Stroke::new(1.0_f32, DANGER.gamma_multiply(0.6)))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.0).color(DANGER));
        });
}

impl eframe::App for UninstallApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if let Some(at) = self.removed_at {
            if at.elapsed() > Duration::from_secs(2) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if self.rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(18.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon {
                        ui.add(egui::Image::new((tex.id(), egui::vec2(46.0, 46.0))));
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Titanium Apps Uninstaller")
                                .size(21.0)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(format!("Version {}", setup::VERSION))
                                .size(12.0)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let button = egui::Button::new(RichText::new("View log").size(12.0))
                            .fill(CONTROL)
                            .rounding(egui::Rounding::same(6.0))
                            .min_size(egui::vec2(88.0, 32.0));
                        if ui
                            .add(button)
                            .on_hover_text(setup::setup_log_path().display().to_string())
                            .clicked()
                        {
                            setup::open_setup_log();
                        }
                    });
                });
                ui.add_space(14.0);

                if self.removed {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(42.0, 42.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 21.0, OK);
                        check_mark(ui.painter(), rect.center(), INK);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("{} was removed", crate::brand::NAME))
                                    .size(21.0)
                                    .strong()
                                    .color(OK),
                            );
                            ui.label(
                                RichText::new(if self.keep_settings {
                                    "Your settings and history were kept."
                                } else {
                                    "Your settings and history were removed."
                                })
                                .size(12.5)
                                .color(MUTED),
                            );
                        });
                    });
                    ui.add_space(12.0);
                    card(ui, |ui| {
                        ui.label(
                            RichText::new(if self.keep_settings {
                                format!(
                                    "Settings and history stay in {}",
                                    crate::brand::data_root().display()
                                )
                            } else {
                                "Settings, history and logs were deleted.".to_string()
                            })
                            .size(12.0)
                            .color(MUTED),
                        );
                    });
                } else if !self.started {
                    ui.label(
                        RichText::new(format!("Remove {}?", crate::brand::NAME))
                            .size(22.0)
                            .strong(),
                    );
                    ui.label(
                        RichText::new("This removes Titanium Guard, the app manager, any installed apps, shortcuts and the browser extension files.")
                            .size(12.8)
                            .color(MUTED),
                    );
                    ui.add_space(12.0);
                    card(ui, |ui| {
                        ui.label(RichText::new("Install folder").size(11.5).color(MUTED));
                        ui.label(
                            RichText::new(setup::install_dir().display().to_string())
                                .monospace()
                                .size(12.5),
                        );
                    });
                    ui.add_space(10.0);
                    ui.checkbox(
                        &mut self.keep_settings,
                        "Keep my settings and history",
                    );
                    ui.label(
                        RichText::new(if self.keep_settings {
                            format!("Kept in {}", crate::brand::data_root().display())
                        } else {
                            "Settings, history and logs will be deleted.".to_string()
                        })
                        .size(11.5)
                        .color(MUTED),
                    );
                    if let Some(err) = &self.error {
                        ui.add_space(8.0);
                        error_note(ui, err);
                        ui.label(
                            RichText::new(format!("Log: {}", setup::setup_log_path().display()))
                                .size(10.5)
                                .color(MUTED),
                        );
                    }
                } else {
                    let percent = (self.progress * 100.0).round().clamp(0.0, 100.0);
                    ui.label(
                        RichText::new(format!("Removing {}...", crate::brand::NAME))
                            .size(20.0)
                            .strong(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::ProgressBar::new(self.progress)
                                .desired_width(ui.available_width() - 58.0)
                                .desired_height(12.0)
                                .fill(ACCENT),
                        );
                        ui.label(
                            RichText::new(format!("{percent:.0}%"))
                                .size(18.0)
                                .strong()
                                .color(ACCENT),
                        );
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if self.step.is_empty() {
                                "Preparing"
                            } else {
                                &self.step
                            })
                            .size(12.5)
                            .color(MUTED),
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(eta_text(self.progress, self.started_at))
                                        .size(12.0)
                                        .color(ACCENT),
                                );
                            },
                        );
                    });
                    if let Some(err) = &self.error {
                        ui.add_space(8.0);
                        error_note(ui, err);
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if self.removed {
                                    if ui.add(primary("Close now")).clicked() {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                } else if !self.started {
                                    let button = egui::Button::new(
                                        RichText::new(format!(
                                            "Uninstall {}",
                                            crate::brand::NAME
                                        ))
                                        .size(14.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                    )
                                    .fill(RED)
                                    .rounding(egui::Rounding::same(8.0))
                                    .min_size(egui::vec2(210.0, 40.0));
                                    if ui.add_enabled(self.allowed, button).clicked() {
                                        self.run_uninstall();
                                    }
                                    if ui.add(secondary("Cancel")).clicked() {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                } else {
                                    ui.add_enabled(false, primary("Removing..."));
                                }
                            },
                        );
                    });
                    ui.add_space(2.0);
                    let hint = if self.removed {
                        "This window closes by itself in a moment."
                    } else if !self.started {
                        if self.allowed {
                            "Nothing is removed until you press Uninstall."
                        } else {
                            "Administrator rights are required to remove this copy."
                        }
                    } else {
                        "Keep this window open until it finishes."
                    };
                    ui.label(RichText::new(hint).size(11.5).color(MUTED));
                });
            });
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [13.0 / 255.0, 24.0 / 255.0, 38.0 / 255.0, 1.0]
    }
}
