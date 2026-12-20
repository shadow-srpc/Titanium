//! Titanium Calculator: a blue-themed calculator in the Titanium Apps suite.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

use eframe::egui::{self, Color32, RichText, Stroke};
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const BG: Color32 = Color32::from_rgb(13, 24, 38);
const CARD: Color32 = Color32::from_rgb(22, 34, 50);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const MUTED: Color32 = Color32::from_rgb(160, 176, 196);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const INK: Color32 = Color32::from_rgb(12, 18, 28);
const DANGER: Color32 = Color32::from_rgb(251, 146, 60);

fn main() -> eframe::Result<()> {
    let title = "Titanium Calculator".to_string();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([390.0, 620.0])
        .with_min_inner_size([330.0, 500.0]);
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
            Ok(Box::new(CalcApp::new(cc.egui_ctx.clone())))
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
    Some(ctx.load_texture("calc-icon", image, egui::TextureOptions::LINEAR))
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
        s.spacing.item_spacing = egui::vec2(7.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 6.0);
    });
}

fn top_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(12.5))
        .fill(CONTROL)
        .stroke(Stroke::new(1.0_f32, LINE))
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 28.0))
}

fn accent_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).size(12.5).strong().color(INK))
        .fill(ACCENT)
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(0.0, 28.0))
}

fn key_button(label: &str, accent: bool) -> egui::Button<'static> {
    let text = RichText::new(label.to_owned()).size(16.0).strong();
    if accent {
        egui::Button::new(text.color(INK))
            .fill(ACCENT)
            .rounding(egui::Rounding::same(8.0))
            .min_size(egui::vec2(58.0, 44.0))
    } else {
        egui::Button::new(text)
            .fill(CONTROL)
            .stroke(Stroke::new(1.0_f32, LINE))
            .rounding(egui::Rounding::same(8.0))
            .min_size(egui::vec2(58.0, 44.0))
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn new(text: &str) -> Self {
        let cleaned: String = text
            .replace('×', "*")
            .replace('÷', "/")
            .replace('−', "-")
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        Self {
            chars: cleaned.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn expr(&mut self) -> Result<f64, String> {
        let mut value = self.term()?;
        while let Some(c) = self.peek() {
            if c == '+' {
                self.pos += 1;
                value += self.term()?;
            } else if c == '-' {
                self.pos += 1;
                value -= self.term()?;
            } else {
                break;
            }
        }
        Ok(value)
    }

    fn term(&mut self) -> Result<f64, String> {
        let mut value = self.power()?;
        while let Some(c) = self.peek() {
            if c == '*' {
                self.pos += 1;
                value *= self.power()?;
            } else if c == '/' {
                self.pos += 1;
                let rhs = self.power()?;
                if rhs == 0.0 {
                    return Err("Cannot divide by zero".to_string());
                }
                value /= rhs;
            } else {
                break;
            }
        }
        Ok(value)
    }

    fn power(&mut self) -> Result<f64, String> {
        let base = self.unary()?;
        if self.peek() == Some('^') {
            self.pos += 1;
            let exp = self.power()?;
            let out = base.powf(exp);
            if !out.is_finite() {
                return Err("Result is not a number".to_string());
            }
            Ok(out)
        } else {
            Ok(base)
        }
    }

    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some('-') => {
                self.pos += 1;
                Ok(-self.unary()?)
            }
            Some('+') => {
                self.pos += 1;
                self.unary()
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) -> Result<f64, String> {
        let mut value = match self.peek() {
            Some('(') => {
                self.pos += 1;
                let inner = self.expr()?;
                if self.next() != Some(')') {
                    return Err("Missing a closing bracket".to_string());
                }
                inner
            }
            Some('√') => {
                self.pos += 1;
                if self.peek() == Some('(') {
                    self.pos += 1;
                    let inner = self.expr()?;
                    if self.next() != Some(')') {
                        return Err("Missing a closing bracket".to_string());
                    }
                    if inner < 0.0 {
                        return Err("Cannot take the square root of a negative number".to_string());
                    }
                    inner.sqrt()
                } else {
                    let inner = self.unary()?;
                    if inner < 0.0 {
                        return Err("Cannot take the square root of a negative number".to_string());
                    }
                    inner.sqrt()
                }
            }
            Some(c) if c.is_ascii_digit() || c == '.' => {
                let start = self.pos;
                let mut dots = 0;
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() {
                        self.pos += 1;
                    } else if c == '.' {
                        dots += 1;
                        if dots > 1 {
                            return Err("Too many decimal points".to_string());
                        }
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                let text: String = self.chars[start..self.pos].iter().collect();
                text.parse::<f64>()
                    .map_err(|_| "Invalid number".to_string())?
            }
            Some('π') => {
                self.pos += 1;
                std::f64::consts::PI
            }
            _ => return Err("Invalid expression".to_string()),
        };
        while self.peek() == Some('%') {
            self.pos += 1;
            value /= 100.0;
        }
        Ok(value)
    }
}

fn eval(text: &str) -> Result<f64, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Nothing to calculate".to_string());
    }
    let mut parser = Parser::new(trimmed);
    let value = parser.expr()?;
    if parser.pos < parser.chars.len() {
        return Err("Invalid expression".to_string());
    }
    if !value.is_finite() {
        return Err("Result is not a number".to_string());
    }
    Ok(value)
}

fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let abs = value.abs();
    if abs >= 1e15 || abs < 1e-9 {
        let text = format!("{value:.8e}");
        return text;
    }
    if (value - value.round()).abs() < 1e-10 && abs < 1e15 {
        return format!("{}", value.round() as i64);
    }
    let mut text = format!("{value:.10}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

struct CalcApp {
    expr: String,
    result: String,
    error: String,
    history: Vec<String>,
    just_evaluated: bool,
    show_settings: bool,
    status: String,
    icon: Option<egui::TextureHandle>,
}

impl CalcApp {
    fn new(ctx: egui::Context) -> Self {
        Self {
            expr: String::new(),
            result: "0".to_string(),
            error: String::new(),
            history: Vec::new(),
            just_evaluated: false,
            show_settings: false,
            status: format!("Titanium Calculator {VERSION}"),
            icon: icon_texture(&ctx),
        }
    }

    fn push(&mut self, token: &str) {
        self.error.clear();
        if self.just_evaluated {
            let starts_number = token
                .chars()
                .next()
                .map(|c| c.is_ascii_digit() || c == '.' || c == '(' || c == '√')
                .unwrap_or(false);
            if starts_number {
                self.expr.clear();
            }
            self.just_evaluated = false;
        }
        self.expr.push_str(token);
    }

    fn clear_all(&mut self) {
        self.expr.clear();
        self.result = "0".to_string();
        self.error.clear();
        self.just_evaluated = false;
    }

    fn backspace(&mut self) {
        self.error.clear();
        self.just_evaluated = false;
        if let Some(ch) = self.expr.pop() {
            if ch == '(' && self.expr.ends_with('√') {
                self.expr.pop();
            }
        }
    }

    fn toggle_sign(&mut self) {
        self.error.clear();
        if self.expr.starts_with('-') {
            self.expr.remove(0);
        } else {
            self.expr.insert(0, '-');
        }
    }

    fn equals(&mut self) {
        if self.expr.trim().is_empty() {
            return;
        }
        match eval(&self.expr) {
            Ok(value) => {
                let formatted = format_number(value);
                self.history
                    .push(format!("{} = {}", self.expr, formatted));
                if self.history.len() > 12 {
                    self.history.remove(0);
                }
                self.result = formatted.clone();
                self.expr = formatted;
                self.error.clear();
                self.just_evaluated = true;
            }
            Err(e) => {
                self.error = e;
                self.just_evaluated = false;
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

impl eframe::App for CalcApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Keyboard entry.
        let mut typed = String::new();
        let mut press_equals = false;
        let mut press_backspace = false;
        let mut press_clear = false;
        ctx.input(|i| {
            for event in &i.events {
                match event {
                    egui::Event::Text(text) => {
                        for ch in text.chars() {
                            if ch.is_ascii_digit()
                                || matches!(ch, '.' | '+' | '-' | '*' | '/' | '^' | '(' | ')' | '%')
                            {
                                typed.push(ch);
                            } else if ch == '=' || ch == '\n' || ch == '\r' {
                                press_equals = true;
                            }
                        }
                    }
                    egui::Event::Key {
                        key, pressed: true, ..
                    } => match key {
                        egui::Key::Enter => press_equals = true,
                        egui::Key::Backspace => press_backspace = true,
                        egui::Key::Escape => press_clear = true,
                        _ => {}
                    },
                    _ => {}
                }
            }
        });
        if !typed.is_empty() {
            for ch in typed.chars() {
                self.push(&ch.to_string());
            }
        }
        if press_equals {
            self.equals();
        }
        if press_backspace {
            self.backspace();
        }
        if press_clear {
            self.clear_all();
        }

        let mut clicked: Option<&'static str> = None;
        let mut want_manager = false;
        let mut want_check = false;

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(14.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon {
                        ui.add(egui::Image::new((tex.id(), egui::vec2(34.0, 34.0))));
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Titanium Calculator")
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
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        if self.history.is_empty() {
                            ui.label(
                                RichText::new("History appears here")
                                    .size(11.0)
                                    .color(MUTED),
                            );
                        } else {
                            for line in self.history.iter().rev().take(4) {
                                ui.label(
                                    RichText::new(line).size(11.5).color(MUTED),
                                );
                            }
                        }
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);
                        let shown = if self.expr.is_empty() {
                            "0".to_string()
                        } else {
                            self.expr.clone()
                        };
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(shown)
                                        .size(30.0)
                                        .strong()
                                        .color(Color32::from_rgb(245, 246, 250)),
                                );
                            },
                        );
                        if !self.result.is_empty() && self.just_evaluated {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("= {}", self.result))
                                            .size(13.0)
                                            .color(ACCENT),
                                    );
                                },
                            );
                        }
                        if !self.error.is_empty() {
                            ui.label(
                                RichText::new(&self.error).size(12.0).color(DANGER),
                            );
                        }
                    });
                ui.add_space(8.0);

                let rows: [[&str; 5]; 5] = [
                    ["C", "CE", "⌫", "%", "÷"],
                    ["7", "8", "9", "√(", "×"],
                    ["4", "5", "6", "x²", "−"],
                    ["1", "2", "3", "1/x", "+"],
                    ["0", ".", "±", "(", ")"],
                ];
                for row in rows {
                    ui.horizontal(|ui| {
                        for label in row {
                            let accent = matches!(label, "÷" | "×" | "−" | "+");
                            if ui.add(key_button(label, accent)).clicked() {
                                clicked = Some(label);
                            }
                        }
                    });
                }
                ui.add_space(2.0);
                let equals = egui::Button::new(
                    RichText::new("=").size(20.0).strong().color(INK),
                )
                .fill(ACCENT)
                .rounding(egui::Rounding::same(8.0))
                .min_size(egui::vec2(ui.available_width(), 44.0));
                if ui.add(equals).clicked() {
                    clicked = Some("=");
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(self.status.as_str())
                        .size(10.5)
                        .color(MUTED),
                );
            });

        if let Some(label) = clicked {
            match label {
                "C" => self.clear_all(),
                "CE" => {
                    self.expr.clear();
                    self.error.clear();
                    self.just_evaluated = false;
                }
                "⌫" => self.backspace(),
                "±" => self.toggle_sign(),
                "x²" => self.push("^2"),
                "1/x" => self.push("^-1"),
                "=" => self.equals(),
                other => self.push(other),
            }
        }

        if self.show_settings {
            let mut open = self.show_settings;
            egui::Window::new("Titanium Calculator settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Titanium Calculator")
                            .size(17.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(format!("Version {VERSION}"));
                    ui.label(
                        RichText::new(
                            "Type with the keyboard or press the buttons. Use brackets, √(, ^ and %.",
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
                            brand::app_data_dir(brand::CALCULATOR_DIR).display()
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
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [13.0 / 255.0, 24.0 / 255.0, 38.0 / 255.0, 1.0]
    }
}
