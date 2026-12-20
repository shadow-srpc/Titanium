//! Titanium: the app manager for the Titanium Apps suite.
//!
//! It lists every Titanium app, installs or removes the ones the user wants,
//! opens them and checks GitHub for updates to each app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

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

fn main() -> eframe::Result<()> {
    // Check for updates as the manager opens, unless started with --no-check.
    let auto_check = !std::env::args().any(|a| a == "--no-check");
    let title = "Titanium".to_string();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([600.0, 660.0])
        .with_min_inner_size([520.0, 520.0]);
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
    let url = format!(
        "https://api.github.com/repos/{}/releases?per_page=30",
        brand::REPO
    );
    let resp = ureq::get(&url)
        .set("User-Agent", &format!("{}-manager", brand::NAME))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(c, _) => format!("GitHub returned HTTP {c}."),
            ureq::Error::Transport(t) => format!("Network error: {t}"),
        })?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("cannot read the GitHub answer: {e}"))?;
    let list = json
        .as_array()
        .ok_or("GitHub did not return a release list")?;
    let allow_beta = VERSION.contains('-');
    let mut best: Option<ReleaseInfo> = None;
    for item in list {
        if item["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let Some(tag) = item["tag_name"].as_str() else {
            continue;
        };
        let prerelease = item["prerelease"].as_bool().unwrap_or(false)
            || tag.trim_start_matches(['v', 'V']).contains('-');
        if prerelease && !allow_beta {
            continue;
        }
        let mut assets = Vec::new();
        if let Some(items) = item["assets"].as_array() {
            for asset in items {
                let Some(name) = asset["name"].as_str() else {
                    continue;
                };
                let url = asset["browser_download_url"]
                    .as_str()
                    .or_else(|| asset["url"].as_str())
                    .unwrap_or("");
                if !url.is_empty() {
                    assets.push(Asset {
                        name: name.to_string(),
                        url: url.to_string(),
                    });
                }
            }
        }
        let take = match &best {
            None => true,
            Some(current) => is_newer(tag, &current.tag),
        };
        if take {
            best = Some(ReleaseInfo {
                tag: tag.to_string(),
                assets,
            });
        }
    }
    best.ok_or_else(|| "GitHub has no published release.".to_string())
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
        .join(format!("{app_name}.lnk"))
}

fn remember_version(dir: &Path) -> Result<(), String> {
    fs::write(dir.join("version.txt"), VERSION)
        .map_err(|e| format!("cannot write the version file: {e}"))
}

fn install_or_update(app: &AppDef) -> Result<String, String> {
    let release = fetch_latest()?;
    let asset = release
        .assets
        .iter()
        .find(|a| {
            app.assets
                .iter()
                .any(|want| a.name.eq_ignore_ascii_case(want))
        })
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

fn check_updates() -> Result<String, String> {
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
        Ok(format!(
            "Update {} is available. Press Update on an app to install it.",
            tag
        ))
    } else if installed_count == 0 {
        Ok(format!("Latest release is {tag}. No apps are installed yet."))
    } else {
        Ok(format!("All installed apps are up to date (v{VERSION})."))
    }
}

enum Msg {
    Status(String),
    Done(Result<String, String>),
}

enum Job {
    Check,
    Install(AppDef),
    Uninstall(AppDef),
    Open(AppDef),
}

struct ManagerApp {
    status: String,
    busy: bool,
    rx: Option<Receiver<Msg>>,
    icon: Option<egui::TextureHandle>,
    ctx: egui::Context,
    auto_check: bool,
}

impl ManagerApp {
    fn new(ctx: egui::Context, auto_check: bool) -> Self {
        let icon = icon_texture(&ctx);
        Self {
            status: format!("Titanium app manager - v{VERSION}"),
            busy: false,
            rx: None,
            icon,
            ctx,
            auto_check,
        }
    }

    fn start(&mut self, job: Job) {
        if self.busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.busy = true;
        let ctx = self.ctx.clone();
        self.status = match &job {
            Job::Check => "Checking GitHub for updates...".to_string(),
            Job::Install(app) => format!("Installing {}...", app.name),
            Job::Uninstall(app) => format!("Removing {}...", app.name),
            Job::Open(app) => format!("Opening {}...", app.name),
        };
        thread::spawn(move || {
            let result = match job {
                Job::Check => check_updates(),
                Job::Install(app) => {
                    let _ = tx.send(Msg::Status(format!("Downloading {}...", app.name)));
                    ctx.request_repaint();
                    install_or_update(&app)
                }
                Job::Uninstall(app) => uninstall_app(&app),
                Job::Open(app) => open_app(&app),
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
                    Msg::Status(text) => self.status = text,
                    Msg::Done(result) => finished = Some(result),
                }
            }
        }
        if let Some(result) = finished {
            self.rx = None;
            self.busy = false;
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

        let mut action: Option<(usize, &'static str)> = None;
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
                            .add_enabled(!self.busy, accent_button("Check for updates"))
                            .on_hover_text("Ask GitHub for the latest release of every app")
                            .clicked()
                        {
                            action = Some((usize::MAX, "check"));
                        }
                    });
                });
                ui.add_space(8.0);
                egui::Frame::none()
                    .fill(CARD)
                    .rounding(egui::Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .inner_margin(egui::Margin::symmetric(12.0, 7.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&self.status).size(12.0).color(MUTED));
                    });
                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .id_source("titanium_apps_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                for (i, app) in APPS.iter().enumerate() {
                    egui::Frame::none()
                        .fill(CARD)
                        .rounding(egui::Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, LINE))
                        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(app.name).size(16.0).strong(),
                                    );
                                    ui.label(
                                        RichText::new(app.description)
                                            .size(12.0)
                                            .color(MUTED),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let installed = is_installed(app);
                                        if installed {
                                            if ui
                                                .add_enabled(!self.busy, normal_button("Uninstall"))
                                                .clicked()
                                            {
                                                action = Some((i, "uninstall"));
                                            }
                                            if ui
                                                .add_enabled(!self.busy, normal_button("Update"))
                                                .on_hover_text("Download this app again from the latest release")
                                                .clicked()
                                            {
                                                action = Some((i, "update"));
                                            }
                                            if ui
                                                .add_enabled(!self.busy, accent_button("Open"))
                                                .clicked()
                                            {
                                                action = Some((i, "open"));
                                            }
                                        } else if ui
                                            .add_enabled(!self.busy, accent_button("Install"))
                                            .clicked()
                                        {
                                            action = Some((i, "install"));
                                        }
                                    },
                                );
                            });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let installed = is_installed(app);
                                let colour = if installed { OK } else { MUTED };
                                ui.label(
                                    RichText::new(if installed {
                                        "Installed"
                                    } else {
                                        "Not installed"
                                    })
                                    .size(11.5)
                                    .strong()
                                    .color(colour),
                                );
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
                ui.label(
                    RichText::new(format!(
                        "Suite folder: {}",
                        suite_dir().display()
                    ))
                    .size(11.0)
                    .color(MUTED),
                );
            });

        if let Some((index, what)) = action {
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
