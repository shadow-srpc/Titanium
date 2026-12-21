//! PowerGuard setup. A simple one-page installer: choose a few options,
//! install, finish.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

#[path = "../github_public.rs"]
mod github_public;

#[path = "../shell.rs"]
mod shell;

#[path = "../payload.rs"]
mod payload;

#[path = "../setup_shared.rs"]
mod setup;

#[path = "../uninstall_ui.rs"]
mod uninstall_ui;

use eframe::egui::{self, Color32, RichText};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

// The same Blue theme as the Titanium Guard app.
const BG: Color32 = Color32::from_rgb(13, 24, 38);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const DANGER: Color32 = Color32::from_rgb(251, 146, 60);
const OK: Color32 = Color32::from_rgb(74, 222, 128);
const INK: Color32 = Color32::from_rgb(12, 18, 28);

/// Who the install is for: this Windows account only, or every account on the
/// PC. A per-user install goes to %LOCALAPPDATA%\Programs and needs no admin.
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    ThisUser,
    AllUsers,
}

fn main() -> eframe::Result<()> {
    // `--plan` prints the steps without touching the system or asking for admin.
    if std::env::args().any(|a| a == "--plan") {
        let opts = setup::InstallOptions {
            desktop_shortcut: true,
            start_menu_shortcut: true,
            launch_after: false,
            browser_extension: true,
            install_manager: true,
            install_notes: false,
            install_calculator: false,
            install_player: false,
            install_photos: false,
            install_pack: false,
        };
        let mut text = format!(
            "Elevated: {}\r\nSettings: {}\r\n",
            setup::is_admin(),
            setup::data_dir().display()
        );
        text.push_str(&setup::plan(&opts).join("\r\n"));
        let file = std::env::temp_dir().join("powerguard-setup-plan.txt");
        let _ = std::fs::write(&file, &text);
        println!("{text}");
        eprintln!("written to {}", file.display());
        return Ok(());
    }

    // `--plan-extension` prints what an extension-only install would do.
    if std::env::args().any(|a| a == "--plan-extension") {
        let mut text = format!("Elevated: {}\r\n", setup::is_admin());
        text.push_str(&setup::plan_extension().join("\r\n"));
        let file = std::env::temp_dir().join("powerguard-setup-plan-extension.txt");
        let _ = std::fs::write(&file, &text);
        println!("{text}");
        eprintln!("written to {}", file.display());
        return Ok(());
    }

    // `--download-check` fetches the sources exactly as an install would and
    // reports where they came from, without writing anything to Program Files.
    if std::env::args().any(|a| a == "--download-check") {
        let source = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_default();
        let mut steps = Vec::new();
        let result = setup::resolve_sources(&source, setup::ExtraApps::default(), &mut |p, m| {
            steps.push(format!("{:.0}% {m}", p * 100.0));
        });
        let mut text = steps.join("\r\n");
        text.push_str("\r\n\r\n");
        match result {
            Ok(s) => {
                let size = std::fs::metadata(&s.app).map(|m| m.len()).unwrap_or(0);
                text.push_str(&format!(
                    "app: {} ({size} bytes)\r\nuninstaller: {}",
                    s.app.display(),
                    s.uninstaller.display()
                ));
            }
            Err(e) => text.push_str(&format!("error: {e}")),
        }
        let file = std::env::temp_dir().join("powerguard-download-check.txt");
        let _ = std::fs::write(&file, &text);
        println!("{text}");
        return Ok(());
    }

    // `--browser-link` connects or removes the browser extension link for this
    // account, without installing anything. Setup does this itself; the switch
    // is here for a repair or a check.
    if std::env::args().any(|a| a == "--browser-link" || a == "--browser-unlink") {
        let link = std::env::args().any(|a| a == "--browser-link");
        let result = if link {
            setup::register_browser_extension().map(|()| {
                format!(
                    "linked {} to {}",
                    setup::extension_dir().display(),
                    setup::app_exe().display()
                )
            })
        } else {
            setup::unregister_browser_extension();
            Ok("removed the browser link".to_string())
        };
        let text = match result {
            Ok(message) => format!("ok: {message}"),
            Err(error) => format!("error: {error}"),
        };
        let file = std::env::temp_dir().join("powerguard-browser-link.txt");
        let _ = std::fs::write(&file, &text);
        println!("{text}");
        eprintln!("written to {}", file.display());
        return Ok(());
    }

    // A copy of this file named uninstaller.exe (which is what an install
    // places in Program Files) acts as the uninstaller.
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or_default();
    if std::env::args().any(|a| a == "--uninstall") || exe_name.contains("uninstall") {
        return uninstall_ui::run();
    }

    let admin = setup::is_admin();
    let all_users_arg = std::env::args().any(|a| a == "--all-users");
    let this_user_arg = std::env::args().any(|a| a == "--this-user");
    let existing_machine = brand::machine_install_dir().join(brand::EXE).is_file();
    // A copy started with administrator rights installs for all users by
    // default. Running setup as the administrator account used to install only
    // for that account, so another Windows user found no program or shortcut.
    let start_scope = if all_users_arg {
        Scope::AllUsers
    } else if this_user_arg {
        Scope::ThisUser
    } else if admin || existing_machine {
        Scope::AllUsers
    } else {
        Scope::ThisUser
    };
    setup::set_per_user(start_scope == Scope::ThisUser);
    setup::setup_log(format!(
        "installer opened: version {}, administrator {}, default scope {}",
        setup::VERSION,
        admin,
        if start_scope == Scope::AllUsers { "all users" } else { "this user" }
    ));

    let title = "Titanium Apps Installer".to_string();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([500.0, 580.0])
        .with_min_inner_size([460.0, 540.0]);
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
        Box::new(move |cc| {
            style(&cc.egui_ctx);
            Ok(Box::new(SetupApp::new(
                cc.egui_ctx.clone(),
                admin,
                start_scope,
            )))
        }),
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Ready,
    Installing,
    Done,
}

enum Msg {
    Progress(f32, String),
    Done(Result<(), String>),
}

struct SetupApp {
    admin: bool,
    scope: Scope,
    relaunching: bool,
    step: Step,
    desktop: bool,
    launch: bool,
    manager: bool,
    notes: bool,
    calculator: bool,
    player: bool,
    photos: bool,
    pack: bool,
    done_at: Option<Instant>,
    error: Option<String>,
    progress: f32,
    step_label: String,
    started_at: Option<Instant>,
    rx: Option<Receiver<Msg>>,
    icon: Option<egui::TextureHandle>,
    ctx: egui::Context,
}

impl SetupApp {
    fn new(ctx: egui::Context, admin: bool, scope: Scope) -> Self {
        let icon = setup::icon_texture(&ctx);
        Self {
            admin,
            scope,
            relaunching: false,
            step: Step::Ready,
            desktop: true,
            launch: true,
            manager: true,
            notes: false,
            calculator: false,
            player: false,
            photos: false,
            pack: false,
            done_at: None,
            error: None,
            progress: 0.0,
            step_label: String::new(),
            started_at: None,
            rx: None,
            icon,
            ctx,
        }
    }

    fn busy(&self) -> bool {
        self.rx.is_some()
    }

    fn target_dir(&self) -> std::path::PathBuf {
        brand::install_dir_for(self.scope == Scope::AllUsers)
    }

    fn run_install(&mut self) {
        if self.scope == Scope::AllUsers && !self.admin {
            setup::set_per_user(false);
            if setup::relaunch_elevated_args("--all-users") {
                self.relaunching = true;
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                self.error = Some(
                    "Administrator rights are required to install for all users. Choose This user to install without them."
                        .to_string(),
                );
            }
            return;
        }
        setup::set_per_user(self.scope == Scope::ThisUser);
        let source = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_default();
        let opts = setup::InstallOptions {
            desktop_shortcut: self.desktop,
            start_menu_shortcut: true,
            launch_after: self.launch,
            browser_extension: true,
            install_manager: self.manager,
            install_notes: self.notes,
            install_calculator: self.calculator,
            install_player: self.player,
            install_photos: self.photos,
            install_pack: self.pack,
        };
        let extras = setup::ExtraApps {
            notes: self.notes,
            calculator: self.calculator,
            player: self.player,
            photos: self.photos,
            pack: self.pack,
        };
        setup::setup_log(format!(
            "install requested: scope {}, target {}, extras notes={} calculator={} player={} photos={} manager={}",
            if self.scope == Scope::AllUsers { "all users" } else { "this user" },
            self.target_dir().display(),
            self.notes,
            self.calculator,
            self.player,
            self.photos,
            self.manager
        ));
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.error = None;
        self.progress = 0.0;
        self.step_label = "Preparing".to_string();
        self.started_at = Some(Instant::now());
        self.step = Step::Installing;
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let result = setup::resolve_sources(&source, extras, &mut |p, msg| {
                setup::setup_log(format!("prepare: {:.0}% {msg}", p * 100.0));
                let _ = tx.send(Msg::Progress(p, msg));
                ctx.request_repaint();
            })
            .and_then(|sources| {
                setup::setup_log(format!("sources: app {}, uninstaller {}", sources.app.display(), sources.uninstaller.display()));
                setup::install_with_sources(
                    &sources.app,
                    &sources.uninstaller,
                    sources.manager.as_deref(),
                    sources.notes.as_deref(),
                    sources.calculator.as_deref(),
                    sources.player.as_deref(),
                    sources.photos.as_deref(),
                    sources.pack.as_deref(),
                    &opts,
                    &mut |p, msg| {
                        setup::setup_log(format!("install: {:.0}% {msg}", p * 100.0));
                        let _ = tx.send(Msg::Progress(p, msg));
                        ctx.request_repaint();
                    },
                )
            });
            match &result {
                Ok(()) => setup::setup_log("install result: success"),
                Err(e) => setup::setup_log(format!("install result: failed: {e}")),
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
                        self.step_label = msg;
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
                    self.step = Step::Done;
                    self.done_at = Some(Instant::now());
                }
                Err(e) => {
                    self.error = Some(e);
                    self.step = Step::Ready;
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
        egui::FontData::from_static(include_bytes!("../../payload/fonts/Ubuntu-Light.ttf")),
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
        s.spacing.item_spacing = egui::vec2(8.0, 5.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size = egui::vec2(40.0, 30.0);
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
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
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

fn header(ui: &mut egui::Ui, icon: &Option<egui::TextureHandle>) {
    ui.horizontal(|ui| {
        if let Some(tex) = icon {
            ui.add(egui::Image::new((tex.id(), egui::vec2(40.0, 40.0))));
        }
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(RichText::new("Titanium Apps Setup").size(19.0).strong());
            ui.label(
                RichText::new(format!("Version {}", setup::VERSION))
                    .size(12.0)
                    .color(MUTED),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = egui::Button::new(RichText::new("View log").size(11.5))
                .fill(CONTROL)
                .rounding(egui::Rounding::same(6.0))
                .min_size(egui::vec2(88.0, 32.0));
            if ui.add(button).on_hover_text(setup::setup_log_path().display().to_string()).clicked() {
                setup::open_setup_log();
            }
        });
    });
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if self.relaunching {
            return;
        }
        setup::set_per_user(self.scope == Scope::ThisUser);
        if self.busy() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        if self.step == Step::Done {
            if self
                .done_at
                .map(|at| at.elapsed() >= Duration::from_secs(2))
                .unwrap_or(false)
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(14.0))
            .show(ctx, |ui| {
                header(ui, &self.icon);
                ui.add_space(8.0);
                match self.step {
                    Step::Ready => {
                        ui.label(
                            RichText::new("Install Titanium Apps")
                                .size(22.0)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("Titanium Guard: battery monitor, alarms and reminders.")
                                .size(12.5)
                                .color(MUTED),
                        );
                        ui.add_space(6.0);
                        card(ui, |ui| {
                            ui.label(RichText::new("Install folder").size(11.5).color(MUTED));
                            ui.label(
                                RichText::new(self.target_dir().display().to_string())
                                    .monospace()
                                    .size(12.5),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Install for").size(12.0).color(MUTED));
                                ui.radio_value(
                                    &mut self.scope,
                                    Scope::ThisUser,
                                    "This user",
                                );
                                ui.radio_value(
                                    &mut self.scope,
                                    Scope::AllUsers,
                                    "All users",
                                );
                            });
                            if self.scope == Scope::AllUsers && !self.admin {
                                ui.label(
                                    RichText::new("Windows asks for administrator rights once when you press Install.")
                                        .size(11.5)
                                        .color(DANGER),
                                );
                            }
                        });
                        ui.add_space(6.0);
                        card(ui, |ui| {
                            ui.label(RichText::new("Apps to install").size(11.5).color(MUTED));
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Titanium Guard").size(12.0).strong());
                                ui.label(RichText::new("core app, always installed").size(10.5).color(MUTED));
                            });
                            ui.checkbox(&mut self.manager, "Titanium app manager (Titanium.exe)");
                            ui.horizontal_wrapped(|ui| {
                                ui.checkbox(&mut self.notes, "Titanium Notes");
                                ui.checkbox(&mut self.calculator, "Titanium Calculator");
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.checkbox(&mut self.player, "Titanium Player");
                                ui.checkbox(&mut self.photos, "Titanium Photos");
                                ui.checkbox(&mut self.pack, "Titanium Pack");
                            });
                        });
                        ui.add_space(4.0);
                        ui.checkbox(&mut self.desktop, "Create a desktop shortcut");
                        ui.checkbox(
                            &mut self.launch,
                            format!("Open {} when finished", brand::NAME),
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
                    }
                    Step::Installing => {
                        let percent = (self.progress * 100.0).round().clamp(0.0, 100.0);
                        ui.label(
                            RichText::new(format!("Installing {}...", brand::NAME))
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
                                RichText::new(if self.step_label.is_empty() {
                                    "Preparing"
                                } else {
                                    &self.step_label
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
                    }
                    Step::Done => {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(42.0, 42.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().circle_filled(rect.center(), 21.0, OK);
                            check_mark(ui.painter(), rect.center(), INK);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!("{} is installed", brand::NAME))
                                        .size(21.0)
                                        .strong()
                                        .color(OK),
                                );
                                ui.label(
                                    RichText::new("It is ready in the Start menu and in Settings > Apps.")
                                        .size(12.5)
                                        .color(MUTED),
                                );
                            });
                        });
                        ui.add_space(12.0);
                        card(ui, |ui| {
                            ui.label(
                                RichText::new(setup::install_dir().display().to_string())
                                    .monospace()
                                    .size(12.5),
                            );
                            ui.label(
                                RichText::new("The app, uninstaller and browser extension are in place.")
                                    .size(11.8)
                                    .color(MUTED),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Your settings stay in {}",
                                    setup::data_dir().display()
                                ))
                                .size(11.8)
                                .color(MUTED),
                            );
                        });
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| match self.step {
                                Step::Ready => {
                                    if ui.add_enabled(!self.busy(), primary("Install")).clicked()
                                    {
                                        self.run_install();
                                    }
                                    if ui.add(secondary("Cancel")).clicked() {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                }
                                Step::Installing => {
                                    ui.add_enabled(false, primary("Installing..."));
                                }
                                Step::Done => {
                                    if ui
                                        .add(secondary(&format!("Open {}", brand::NAME)))
                                        .clicked()
                                    {
                                        let _ = std::process::Command::new(setup::app_exe()).spawn();
                                    }
                                    if ui.add(primary("Close")).clicked() {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                }
                            },
                        );
                    });
                    ui.add_space(2.0);
                    let hint = match self.step {
                        Step::Ready => "Nothing is changed until you press Install.",
                        Step::Installing => "Keep this window open until it finishes.",
                        Step::Done => "This window closes by itself in a moment.",
                    };
                    ui.label(RichText::new(hint).size(11.5).color(MUTED));
                });
            });
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [13.0 / 255.0, 24.0 / 255.0, 38.0 / 255.0, 1.0]
    }
}
