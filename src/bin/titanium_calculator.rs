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
const SOFT: Color32 = Color32::from_rgb(108, 136, 166);
const LINE: Color32 = Color32::from_rgb(42, 60, 84);
const CONTROL: Color32 = Color32::from_rgb(28, 44, 64);
const HOVER: Color32 = Color32::from_rgb(36, 56, 80);
const INK: Color32 = Color32::from_rgb(12, 18, 28);
const BRIGHT: Color32 = Color32::from_rgb(238, 244, 252);
const DANGER: Color32 = Color32::from_rgb(251, 146, 60);

fn main() -> eframe::Result<()> {
    let title = "Titanium Calculator".to_string();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([430.0, 760.0])
        .with_min_inner_size([360.0, 600.0]);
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
        s.spacing.item_spacing = egui::vec2(7.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 6.0);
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

fn toggle_button(text: &str, active: bool) -> egui::Button<'static> {
    if active {
        accent_button(text)
    } else {
        top_button(text)
    }
}

fn version_badge(ui: &mut egui::Ui) {
    egui::Frame::none()
        .fill(Color32::from_rgb(20, 38, 58))
        .stroke(Stroke::new(1.0_f32, LINE))
        .rounding(egui::Rounding::same(5.0))
        .inner_margin(egui::Margin::symmetric(7.0, 1.0))
        .show(ui, |ui| {
            ui.label(RichText::new(format!("v{VERSION}")).size(10.5).color(MUTED));
        });
}

fn mem_button(label: &str, width: f32, enabled: bool) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label.to_owned())
            .size(12.5)
            .strong()
            .color(if enabled { BRIGHT } else { SOFT }),
    )
    .fill(Color32::TRANSPARENT)
    .stroke(Stroke::NONE)
    .rounding(egui::Rounding::same(5.0))
    .min_size(egui::vec2(width, 26.0))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyKind {
    Digit,
    Function,
    Operator,
    Equals,
}

fn key_button(
    label: &str,
    kind: KeyKind,
    width: f32,
    height: f32,
) -> egui::Button<'static> {
    let (fill, ink, stroke, font) = match kind {
        KeyKind::Digit => (
            CONTROL,
            BRIGHT,
            Stroke::new(1.0_f32, LINE),
            if height < 40.0 { 18.0 } else { 22.0 },
        ),
        KeyKind::Function => (
            CONTROL,
            Color32::from_rgb(214, 226, 242),
            Stroke::new(1.0_f32, LINE),
            if label.chars().count() > 2 { 15.0 } else { 17.0 },
        ),
        KeyKind::Operator => (
            Color32::from_rgb(25, 43, 65),
            ACCENT,
            Stroke::new(1.0_f32, Color32::from_rgb(45, 70, 98)),
            if height < 40.0 { 18.0 } else { 21.0 },
        ),
        KeyKind::Equals => (
            ACCENT,
            INK,
            Stroke::NONE,
            if height < 40.0 { 20.0 } else { 24.0 },
        ),
    };
    egui::Button::new(
        RichText::new(label.to_owned())
            .size(font)
            .strong()
            .color(ink),
    )
    .fill(fill)
    .stroke(stroke)
    .rounding(egui::Rounding::same(8.0))
    .min_size(egui::vec2(width, height))
}

fn display_font_size(text: &str, error: bool) -> f32 {
    if error {
        return 24.0;
    }
    match text.chars().count() {
        0..=8 => 52.0,
        9..=11 => 44.0,
        12..=14 => 36.0,
        15..=18 => 30.0,
        _ => 24.0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "−",
            Op::Mul => "×",
            Op::Div => "÷",
        }
    }
}

#[derive(Clone, Copy)]
enum Unary {
    Reciprocal,
    Square,
    SquareRoot,
}

#[derive(Clone, Copy)]
enum Action {
    Digit(u8),
    Dot,
    Operator(Op),
    Equals,
    Clear,
    ClearEntry,
    Backspace,
    ToggleSign,
    Percent,
    Reciprocal,
    Square,
    SquareRoot,
    MemoryClear,
    MemoryRecall,
    MemoryAdd,
    MemorySubtract,
    MemoryStore,
    MemoryToggle,
    HistoryToggle,
    PinToggle,
    Copy,
    ClearHistory,
    ReuseHistory(usize),
}

const KEYPAD: [[(&str, Action); 4]; 6] = [
    [
        ("%", Action::Percent),
        ("CE", Action::ClearEntry),
        ("C", Action::Clear),
        ("⌫", Action::Backspace),
    ],
    [
        ("1/x", Action::Reciprocal),
        ("x²", Action::Square),
        ("√x", Action::SquareRoot),
        ("÷", Action::Operator(Op::Div)),
    ],
    [
        ("7", Action::Digit(7)),
        ("8", Action::Digit(8)),
        ("9", Action::Digit(9)),
        ("×", Action::Operator(Op::Mul)),
    ],
    [
        ("4", Action::Digit(4)),
        ("5", Action::Digit(5)),
        ("6", Action::Digit(6)),
        ("−", Action::Operator(Op::Sub)),
    ],
    [
        ("1", Action::Digit(1)),
        ("2", Action::Digit(2)),
        ("3", Action::Digit(3)),
        ("+", Action::Operator(Op::Add)),
    ],
    [
        ("+/−", Action::ToggleSign),
        ("0", Action::Digit(0)),
        (".", Action::Dot),
        ("=", Action::Equals),
    ],
];

fn key_kind(action: Action) -> KeyKind {
    match action {
        Action::Digit(_) | Action::Dot => KeyKind::Digit,
        Action::Operator(_) => KeyKind::Operator,
        Action::Equals => KeyKind::Equals,
        _ => KeyKind::Function,
    }
}

fn apply_op(lhs: f64, rhs: f64, op: Op) -> Result<f64, String> {
    let value = match op {
        Op::Add => lhs + rhs,
        Op::Sub => lhs - rhs,
        Op::Mul => lhs * rhs,
        Op::Div => {
            if rhs == 0.0 {
                return Err("Cannot divide by zero".to_string());
            }
            lhs / rhs
        }
    };
    if !value.is_finite() {
        return Err("Result is too large".to_string());
    }
    Ok(value)
}

/// Format a result without trailing binary rounding noise.
fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let abs = value.abs();
    if abs >= 1e15 || abs < 1e-9 {
        let raw = format!("{value:.10e}");
        if let Some((mantissa, exponent)) = raw.split_once('e') {
            let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
            let exponent: i32 = exponent.parse().unwrap_or(0);
            return format!("{mantissa}e{exponent}");
        }
        return raw;
    }
    let rounded = value.round();
    if (value - rounded).abs() < 1e-9 {
        return format!("{}", rounded as i64);
    }
    let digits_before = if abs >= 1.0 {
        (abs.log10().floor() as i32 + 1).max(1)
    } else {
        0
    };
    let decimals = (12 - digits_before).clamp(0, 12) as usize;
    let factor = 10f64.powi(decimals as i32);
    let cleaned = (value * factor).round() / factor;
    let mut text = format!("{cleaned:.decimals$}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text == "-0" {
        return "0".to_string();
    }
    text
}

#[derive(Clone)]
struct HistoryEntry {
    value: f64,
    expr: String,
    result: String,
}

struct Engine {
    entry: String,
    typing: bool,
    value: f64,
    accumulator: f64,
    pending: Option<Op>,
    operand_ready: bool,
    expr_prefix: String,
    expr_line: String,
    just_evaluated: bool,
    last_op: Option<Op>,
    last_operand: Option<f64>,
    error: Option<String>,
    memory: Option<f64>,
    history: Vec<HistoryEntry>,
}

impl Engine {
    fn new() -> Self {
        Self {
            entry: String::new(),
            typing: false,
            value: 0.0,
            accumulator: 0.0,
            pending: None,
            operand_ready: false,
            expr_prefix: String::new(),
            expr_line: String::new(),
            just_evaluated: false,
            last_op: None,
            last_operand: None,
            error: None,
            memory: None,
            history: Vec::new(),
        }
    }

    fn reset_calc(&mut self) {
        self.entry.clear();
        self.typing = false;
        self.value = 0.0;
        self.accumulator = 0.0;
        self.pending = None;
        self.operand_ready = false;
        self.expr_prefix.clear();
        self.expr_line.clear();
        self.just_evaluated = false;
        self.last_op = None;
        self.last_operand = None;
        self.error = None;
    }

    fn start_fresh_after_result(&mut self) {
        self.expr_prefix.clear();
        self.expr_line.clear();
        self.pending = None;
        self.accumulator = 0.0;
        self.last_op = None;
        self.last_operand = None;
        self.just_evaluated = false;
        self.operand_ready = false;
        self.typing = false;
        self.entry.clear();
        self.error = None;
    }

    fn current(&self) -> f64 {
        if self.typing {
            self.entry.parse::<f64>().unwrap_or(0.0)
        } else {
            self.value
        }
    }

    fn operand_text(&self) -> String {
        if self.typing {
            let mut text = self.entry.clone();
            while text.ends_with('.') {
                text.pop();
            }
            if text.is_empty() || text == "-" {
                "0".to_string()
            } else {
                text
            }
        } else {
            format_number(self.value)
        }
    }

    fn expression_display(&self) -> String {
        if self.error.is_some() || self.just_evaluated {
            self.expr_line.clone()
        } else if self.pending.is_some() {
            if self.typing {
                format!("{}{}", self.expr_prefix, self.entry)
            } else {
                self.expr_prefix.clone()
            }
        } else {
            String::new()
        }
    }

    fn display_text(&self) -> String {
        if let Some(error) = &self.error {
            error.clone()
        } else if self.typing {
            if self.entry.is_empty() {
                "0".to_string()
            } else {
                self.entry.clone()
            }
        } else {
            format_number(self.value)
        }
    }

    fn set_error(&mut self, message: String, line: String) {
        self.error = Some(message);
        self.expr_line = line;
        self.expr_prefix.clear();
        self.pending = None;
        self.typing = false;
        self.entry.clear();
        self.operand_ready = false;
        self.just_evaluated = false;
        self.last_op = None;
        self.last_operand = None;
        self.accumulator = 0.0;
        self.value = 0.0;
    }

    fn input_digit(&mut self, digit: u8) {
        if self.error.is_some() {
            self.reset_calc();
        }
        if self.just_evaluated {
            self.start_fresh_after_result();
        }
        if !self.typing {
            self.typing = true;
            self.entry.clear();
            self.value = 0.0;
        }
        let ch = (b'0' + digit) as char;
        let digits = self.entry.chars().filter(|c| c.is_ascii_digit()).count();
        if self.entry == "0" {
            self.entry = ch.to_string();
        } else if self.entry == "-0" {
            self.entry = format!("-{ch}");
        } else if digits < 16 {
            self.entry.push(ch);
        }
        self.value = self.entry.parse::<f64>().unwrap_or(0.0);
        self.operand_ready = true;
        self.just_evaluated = false;
    }

    fn input_dot(&mut self) {
        if self.error.is_some() {
            self.reset_calc();
        }
        if self.just_evaluated {
            self.start_fresh_after_result();
        }
        if !self.typing {
            self.typing = true;
            self.entry = "0.".to_string();
            self.value = 0.0;
        } else if !self.entry.contains('.') {
            if self.entry.is_empty() {
                self.entry.push('0');
            }
            self.entry.push('.');
        }
        self.operand_ready = true;
        self.just_evaluated = false;
    }

    fn input_operator(&mut self, op: Op) {
        if self.error.is_some() {
            return;
        }
        if self.just_evaluated {
            self.start_fresh_after_result();
        }
        let rhs = self.current();
        let operand = self.operand_text();
        if let Some(old) = self.pending {
            if self.operand_ready {
                match apply_op(self.accumulator, rhs, old) {
                    Ok(value) => {
                        self.value = value;
                        self.accumulator = value;
                        self.expr_prefix =
                            format!("{}{} {} ", self.expr_prefix, operand, op.symbol());
                        self.pending = Some(op);
                        self.typing = false;
                        self.entry.clear();
                        self.operand_ready = false;
                        self.last_op = None;
                        self.last_operand = None;
                    }
                    Err(message) => {
                        let line = format!("{}{} =", self.expr_prefix, operand);
                        self.set_error(message, line);
                    }
                }
            } else {
                self.pending = Some(op);
                let trimmed = self.expr_prefix.trim_end();
                let mut chars: Vec<char> = trimmed.chars().collect();
                chars.pop();
                let base: String = chars.into_iter().collect();
                self.expr_prefix = format!("{base}{} ", op.symbol());
            }
            return;
        }
        self.accumulator = rhs;
        self.value = rhs;
        self.typing = false;
        self.entry.clear();
        self.expr_prefix = format!("{} {} ", format_number(rhs), op.symbol());
        self.pending = Some(op);
        self.operand_ready = false;
        self.last_op = None;
        self.last_operand = None;
    }

    fn push_history(&mut self, line: String, result: f64) {
        self.history.push(HistoryEntry {
            value: result,
            expr: line,
            result: format_number(result),
        });
        if self.history.len() > 50 {
            self.history.remove(0);
        }
    }

    fn equals(&mut self) {
        if self.error.is_some() {
            return;
        }
        if let Some(op) = self.pending {
            let rhs = self.current();
            let rhs_text = self.operand_text();
            let lhs = self.accumulator;
            match apply_op(lhs, rhs, op) {
                Ok(value) => {
                    let line = format!("{}{} =", self.expr_prefix, rhs_text);
                    self.expr_line = line.clone();
                    self.value = value;
                    self.accumulator = value;
                    self.pending = None;
                    self.typing = false;
                    self.entry.clear();
                    self.operand_ready = false;
                    self.just_evaluated = true;
                    self.last_op = Some(op);
                    self.last_operand = Some(rhs);
                    self.expr_prefix.clear();
                    self.push_history(line, value);
                }
                Err(message) => {
                    let line = format!("{}{} =", self.expr_prefix, rhs_text);
                    self.set_error(message, line);
                }
            }
            return;
        }
        if self.just_evaluated {
            if let (Some(op), Some(operand)) = (self.last_op, self.last_operand) {
                let base = self.value;
                let line = format!(
                    "{} {} {} =",
                    format_number(base),
                    op.symbol(),
                    format_number(operand)
                );
                match apply_op(base, operand, op) {
                    Ok(value) => {
                        self.value = value;
                        self.accumulator = value;
                        self.expr_line = line.clone();
                        self.last_op = Some(op);
                        self.last_operand = Some(operand);
                        self.push_history(line, value);
                    }
                    Err(message) => self.set_error(message, line),
                }
            }
            return;
        }
        if self.typing || self.value != 0.0 {
            let text = self.operand_text();
            self.expr_line = format!("{text} =");
            self.value = self.current();
            self.typing = false;
            self.entry.clear();
            self.operand_ready = false;
            self.just_evaluated = true;
            self.expr_prefix.clear();
        }
    }

    fn percent(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.just_evaluated {
            self.start_fresh_after_result();
        }
        let current = self.current();
        let value = match self.pending {
            Some(Op::Add) | Some(Op::Sub) => self.accumulator * current / 100.0,
            Some(Op::Mul) | Some(Op::Div) => current / 100.0,
            None => current / 100.0,
        };
        if !value.is_finite() {
            let line = format!("{} =", format_number(current));
            self.set_error("Result is too large".to_string(), line);
            return;
        }
        self.value = value;
        self.typing = false;
        self.entry.clear();
        self.operand_ready = true;
        self.just_evaluated = false;
    }

    fn unary(&mut self, kind: Unary) {
        if self.error.is_some() {
            return;
        }
        let current = self.current();
        let current_text = self.operand_text();
        let result = match kind {
            Unary::Reciprocal => {
                if current == 0.0 {
                    Err("Cannot divide by zero")
                } else {
                    Ok(1.0 / current)
                }
            }
            Unary::Square => {
                let value = current * current;
                if value.is_finite() {
                    Ok(value)
                } else {
                    Err("Result is too large")
                }
            }
            Unary::SquareRoot => {
                if current < 0.0 {
                    Err("Invalid square root")
                } else {
                    Ok(current.sqrt())
                }
            }
        };
        match result {
            Ok(value) if value.is_finite() => {
                let was_evaluated = self.just_evaluated;
                self.value = value;
                self.typing = false;
                self.entry.clear();
                self.operand_ready = true;
                self.just_evaluated = false;
                if self.pending.is_none() {
                    self.accumulator = 0.0;
                    self.expr_prefix.clear();
                    if was_evaluated {
                        self.expr_line.clear();
                    }
                    self.last_op = None;
                    self.last_operand = None;
                }
            }
            Ok(_) => {
                let line = if self.pending.is_some() {
                    format!("{}{} =", self.expr_prefix, current_text)
                } else {
                    format!("{} =", format_number(current))
                };
                self.set_error("Result is too large".to_string(), line);
            }
            Err(message) => {
                let line = if self.pending.is_some() {
                    format!("{}{} =", self.expr_prefix, current_text)
                } else {
                    format!("{} =", format_number(current))
                };
                self.set_error(message.to_string(), line);
            }
        }
    }

    fn toggle_sign(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.typing {
            if self.entry.starts_with('-') {
                self.entry.remove(0);
            } else {
                self.entry.insert(0, '-');
            }
            self.value = self.entry.parse::<f64>().unwrap_or(0.0);
            self.operand_ready = true;
        } else {
            let was_evaluated = self.just_evaluated;
            self.value = -self.value;
            if was_evaluated {
                self.just_evaluated = false;
                self.expr_line.clear();
                self.expr_prefix.clear();
                self.pending = None;
                self.accumulator = 0.0;
                self.last_op = None;
                self.last_operand = None;
            }
            self.operand_ready = true;
        }
    }

    fn backspace(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.just_evaluated {
            self.start_fresh_after_result();
            self.accumulator = 0.0;
        }
        if !self.typing && self.value == 0.0 {
            return;
        }
        let mut text = if self.typing {
            self.entry.clone()
        } else {
            format_number(self.value)
        };
        text.pop();
        if text.is_empty() || text == "-" || text == "-0" {
            self.typing = false;
            self.entry.clear();
            self.value = 0.0;
            self.operand_ready = false;
            self.last_op = None;
            self.last_operand = None;
        } else {
            self.typing = true;
            self.entry = text;
            self.value = self.entry.parse::<f64>().unwrap_or(0.0);
            self.operand_ready = true;
        }
    }

    fn clear_all(&mut self) {
        self.reset_calc();
    }

    fn clear_entry(&mut self) {
        if self.error.is_some() {
            self.reset_calc();
            return;
        }
        if self.pending.is_none() {
            self.expr_prefix.clear();
            self.expr_line.clear();
            self.accumulator = 0.0;
            self.just_evaluated = false;
            self.last_op = None;
            self.last_operand = None;
        }
        self.error = None;
        self.value = 0.0;
        self.typing = false;
        self.entry.clear();
        self.operand_ready = false;
    }

    fn memory_clear(&mut self) {
        self.memory = None;
    }

    fn memory_recall(&mut self) -> bool {
        let Some(value) = self.memory else {
            return false;
        };
        if self.error.is_some() {
            self.reset_calc();
        }
        if self.just_evaluated {
            self.start_fresh_after_result();
        }
        if self.pending.is_none() {
            self.expr_prefix.clear();
            self.expr_line.clear();
            self.accumulator = 0.0;
            self.last_op = None;
            self.last_operand = None;
            self.just_evaluated = false;
        }
        self.value = value;
        self.typing = false;
        self.entry.clear();
        self.operand_ready = true;
        true
    }

    fn memory_add(&mut self) -> bool {
        if self.error.is_some() {
            return false;
        }
        let value = self.memory.unwrap_or(0.0) + self.current();
        if !value.is_finite() {
            return false;
        }
        self.memory = Some(value);
        true
    }

    fn memory_subtract(&mut self) -> bool {
        if self.error.is_some() {
            return false;
        }
        let value = self.memory.unwrap_or(0.0) - self.current();
        if !value.is_finite() {
            return false;
        }
        self.memory = Some(value);
        true
    }

    fn memory_store(&mut self) -> bool {
        if self.error.is_some() {
            return false;
        }
        let value = self.current();
        if !value.is_finite() {
            return false;
        }
        self.memory = Some(value);
        true
    }

    fn copy_text(&self) -> Option<String> {
        if self.error.is_some() {
            return None;
        }
        if self.typing {
            let mut text = self.entry.clone();
            while text.ends_with('.') {
                text.pop();
            }
            Some(if text.is_empty() || text == "-" {
                "0".to_string()
            } else {
                text
            })
        } else {
            Some(format_number(self.value))
        }
    }

    fn paste_number(&mut self, raw: &str) -> Result<String, String> {
        let cleaned: String = raw
            .trim()
            .replace(',', "")
            .replace('−', "-")
            .replace('\u{a0}', "")
            .replace(' ', "");
        if cleaned.is_empty() {
            return Err("The clipboard is empty.".to_string());
        }
        let value = cleaned
            .parse::<f64>()
            .map_err(|_| "The clipboard does not contain a simple number.".to_string())?;
        if !value.is_finite() {
            return Err("The clipboard number is too large.".to_string());
        }
        if self.error.is_some() {
            self.reset_calc();
        }
        if self.just_evaluated {
            self.start_fresh_after_result();
        }
        if self.pending.is_none() {
            self.expr_prefix.clear();
            self.expr_line.clear();
            self.accumulator = 0.0;
            self.last_op = None;
            self.last_operand = None;
            self.just_evaluated = false;
        }
        self.value = value;
        self.typing = false;
        self.entry.clear();
        self.operand_ready = true;
        Ok(format_number(value))
    }

    fn load_history(&mut self, index: usize) -> bool {
        let Some(entry) = self.history.get(index).cloned() else {
            return false;
        };
        self.reset_calc();
        self.value = entry.value;
        self.accumulator = entry.value;
        self.expr_line = entry.expr;
        self.just_evaluated = true;
        self.operand_ready = false;
        true
    }
}

struct CalcApp {
    engine: Engine,
    show_settings: bool,
    show_history: bool,
    show_memory: bool,
    pinned: bool,
    status: String,
    icon: Option<egui::TextureHandle>,
}

impl CalcApp {
    fn new(ctx: egui::Context) -> Self {
        Self {
            engine: Engine::new(),
            show_settings: false,
            show_history: false,
            show_memory: false,
            pinned: false,
            status: "Standard Calculator Mode".to_string(),
            icon: icon_texture(&ctx),
        }
    }

    fn after_math(&mut self) {
        if let Some(error) = self.engine.error.clone() {
            self.status = format!("{error}. Press C, CE or a number to reset.");
        } else if self.status.starts_with("Cannot divide")
            || self.status.starts_with("Invalid")
            || self.status.starts_with("Result is too large")
        {
            self.status = "Standard Calculator Mode".to_string();
        }
    }

    fn paste_clipboard(&mut self, raw: &str) {
        match self.engine.paste_number(raw) {
            Ok(text) => self.status = format!("Pasted {text}."),
            Err(message) => self.status = message,
        }
    }

    fn apply(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Digit(digit) => {
                self.engine.input_digit(digit);
                self.after_math();
            }
            Action::Dot => {
                self.engine.input_dot();
                self.after_math();
            }
            Action::Operator(op) => {
                self.engine.input_operator(op);
                self.after_math();
            }
            Action::Equals => {
                self.engine.equals();
                self.after_math();
            }
            Action::Clear => {
                self.engine.clear_all();
                self.status = "Cleared.".to_string();
            }
            Action::ClearEntry => {
                self.engine.clear_entry();
                self.after_math();
            }
            Action::Backspace => {
                self.engine.backspace();
                self.after_math();
            }
            Action::ToggleSign => {
                self.engine.toggle_sign();
                self.after_math();
            }
            Action::Percent => {
                self.engine.percent();
                self.after_math();
            }
            Action::Reciprocal => {
                self.engine.unary(Unary::Reciprocal);
                self.after_math();
            }
            Action::Square => {
                self.engine.unary(Unary::Square);
                self.after_math();
            }
            Action::SquareRoot => {
                self.engine.unary(Unary::SquareRoot);
                self.after_math();
            }
            Action::MemoryClear => {
                self.engine.memory_clear();
                self.show_memory = false;
                self.status = "Memory cleared.".to_string();
            }
            Action::MemoryRecall => {
                if self.engine.memory_recall() {
                    self.status = "Recalled memory.".to_string();
                }
            }
            Action::MemoryAdd => {
                if self.engine.memory_add() {
                    self.status = "Added to memory.".to_string();
                }
                self.after_math();
            }
            Action::MemorySubtract => {
                if self.engine.memory_subtract() {
                    self.status = "Subtracted from memory.".to_string();
                }
                self.after_math();
            }
            Action::MemoryStore => {
                if self.engine.memory_store() {
                    self.status = "Stored in memory.".to_string();
                }
                self.after_math();
            }
            Action::MemoryToggle => {
                self.show_memory = !self.show_memory;
            }
            Action::HistoryToggle => {
                self.show_history = !self.show_history;
            }
            Action::PinToggle => {
                self.pinned = !self.pinned;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.pinned {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
                self.status = if self.pinned {
                    "Always on top enabled.".to_string()
                } else {
                    "Always on top off.".to_string()
                };
            }
            Action::Copy => {
                if let Some(text) = self.engine.copy_text() {
                    ctx.copy_text(text.clone());
                    self.status = format!("Copied {text} to the clipboard.");
                } else {
                    self.status = "Nothing to copy while an error is shown.".to_string();
                }
            }
            Action::ClearHistory => {
                self.engine.history.clear();
                self.status = "History cleared.".to_string();
            }
            Action::ReuseHistory(index) => {
                if self.engine.load_history(index) {
                    self.status = format!("Recalled {} from history.", self.engine.display_text());
                }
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

fn header_identity(ui: &mut egui::Ui, icon: Option<&egui::TextureHandle>) {
    if let Some(tex) = icon {
        ui.add(egui::Image::new((tex.id(), egui::vec2(34.0, 34.0))));
    }
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(
            RichText::new("Titanium Calculator")
                .size(20.0)
                .strong()
                .color(ACCENT),
        );
        version_badge(ui);
    });
}

impl eframe::App for CalcApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut actions: Vec<Action> = Vec::new();
        let mut paste_text: Option<String> = None;
        ctx.input(|i| {
            for event in &i.events {
                match event {
                    egui::Event::Text(text) => {
                        for ch in text.chars() {
                            match ch {
                                '0'..='9' => {
                                    actions.push(Action::Digit(ch as u8 - b'0'));
                                }
                                '.' => actions.push(Action::Dot),
                                '+' => actions.push(Action::Operator(Op::Add)),
                                '-' => actions.push(Action::Operator(Op::Sub)),
                                '*' => actions.push(Action::Operator(Op::Mul)),
                                '/' => actions.push(Action::Operator(Op::Div)),
                                '%' => actions.push(Action::Percent),
                                '=' | '\n' | '\r' => actions.push(Action::Equals),
                                _ => {}
                            }
                        }
                    }
                    egui::Event::Key {
                        key, pressed: true, ..
                    } => match key {
                        egui::Key::Enter => actions.push(Action::Equals),
                        egui::Key::Backspace => actions.push(Action::Backspace),
                        egui::Key::Escape => actions.push(Action::Clear),
                        egui::Key::Delete => actions.push(Action::ClearEntry),
                        _ => {}
                    },
                    egui::Event::Copy => actions.push(Action::Copy),
                    egui::Event::Paste(text) => paste_text = Some(text.clone()),
                    _ => {}
                }
            }
        });
        for action in actions {
            self.apply(action, ctx);
        }
        if let Some(text) = paste_text {
            self.paste_clipboard(&text);
        }

        let mut clicked: Option<Action> = None;
        let mut want_settings = false;
        let mut want_manager = false;
        let mut want_check = false;

        egui::TopBottomPanel::top("calc_header")
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin {
                        left: 14.0,
                        right: 14.0,
                        top: 10.0,
                        bottom: 8.0,
                    }),
            )
            .show(ctx, |ui| {
                let single_row = ui.available_width() >= 500.0;
                if single_row {
                    ui.horizontal(|ui| {
                        header_identity(ui, self.icon.as_ref());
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
                } else {
                    ui.horizontal(|ui| {
                        header_identity(ui, self.icon.as_ref());
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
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
                }
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin {
                        left: 14.0,
                        right: 14.0,
                        top: 0.0,
                        bottom: 12.0,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .rounding(egui::Rounding::same(12.0))
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        // Mode and utility row.
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Standard")
                                    .size(18.0)
                                    .strong()
                                    .color(BRIGHT),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(toggle_button("Pin on top", self.pinned))
                                        .on_hover_text("Keep the calculator above other windows")
                                        .clicked()
                                    {
                                        clicked = Some(Action::PinToggle);
                                    }
                                    if ui
                                        .add(toggle_button("History", self.show_history))
                                        .on_hover_text("Show or hide calculation history")
                                        .clicked()
                                    {
                                        clicked = Some(Action::HistoryToggle);
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);

                        // Right-aligned expression and main display.
                        let display_h = (ui.available_height() * 0.27).clamp(96.0, 164.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), display_h),
                            egui::Layout::right_to_left(egui::Align::TOP),
                            |ui| {
                                ui.vertical(|ui| {
                                    let expression = self.engine.expression_display();
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::TOP),
                                        |ui| {
                                            ui.label(
                                                RichText::new(expression)
                                                    .size(14.0)
                                                    .color(MUTED),
                                            );
                                        },
                                    );
                                    ui.add_space(5.0);
                                    let display = self.engine.display_text();
                                    let is_error = self.engine.error.is_some();
                                    let font = display_font_size(&display, is_error);
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::TOP),
                                        |ui| {
                                            let text = RichText::new(display)
                                                .size(font)
                                                .strong()
                                                .color(if is_error { DANGER } else { Color32::from_rgb(245, 248, 252) });
                                            if is_error {
                                                ui.add(egui::Label::new(text).wrap());
                                            } else {
                                                ui.label(text);
                                            }
                                        },
                                    );
                                });
                            },
                        );
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        // Memory bar.
                        let mem_has = self.engine.memory.is_some();
                        let can_use = self.engine.error.is_none();
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let width = ((ui.available_width() - 5.0 * 4.0) / 6.0).max(34.0);
                            let items: [(&str, Action, bool); 6] = [
                                ("MC", Action::MemoryClear, mem_has),
                                ("MR", Action::MemoryRecall, mem_has && can_use),
                                ("M+", Action::MemoryAdd, can_use),
                                ("M-", Action::MemorySubtract, can_use),
                                ("MS", Action::MemoryStore, can_use),
                                ("M▾", Action::MemoryToggle, mem_has),
                            ];
                            for (label, action, enabled) in items {
                                if ui
                                    .add_enabled(enabled, mem_button(label, width, enabled))
                                    .clicked()
                                {
                                    clicked = Some(action);
                                }
                            }
                        });
                        if self.show_memory {
                            ui.add_space(3.0);
                            egui::Frame::none()
                                .fill(Color32::from_rgb(11, 20, 33))
                                .stroke(Stroke::new(1.0_f32, LINE))
                                .rounding(egui::Rounding::same(6.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        if let Some(value) = self.engine.memory {
                                            ui.label(
                                                RichText::new("Memory")
                                                    .size(11.0)
                                                    .color(MUTED),
                                            );
                                            ui.label(
                                                RichText::new(format_number(value))
                                                    .size(12.5)
                                                    .strong()
                                                    .color(BRIGHT),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(
                                                    egui::Align::Center,
                                                ),
                                                |ui| {
                                                    if ui.add(top_button("Clear memory")).clicked()
                                                    {
                                                        clicked = Some(Action::MemoryClear);
                                                    }
                                                },
                                            );
                                        } else {
                                            ui.label(
                                                RichText::new("Memory is empty")
                                                    .size(11.0)
                                                    .color(MUTED),
                                            );
                                        }
                                    });
                                });
                        }
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(6.0);

                        // Four-column keypad, sized to the remaining height.
                        let footer_h = 20.0;
                        let gap = if ui.available_height() < 430.0 { 6.0 } else { 8.0 };
                        let key_h = ((ui.available_height() - footer_h - 5.0 * gap - 6.0)
                            / 6.0)
                            .clamp(32.0, 58.0);
                        let cell_w =
                            ((ui.available_width() - 3.0 * gap) / 4.0).max(40.0);
                        egui::Grid::new("calc_keypad")
                            .num_columns(4)
                            .spacing([gap, gap])
                            .show(ui, |ui| {
                                for row in KEYPAD {
                                    for (label, action) in row {
                                        let button = key_button(
                                            label,
                                            key_kind(action),
                                            cell_w,
                                            key_h,
                                        );
                                        if ui
                                            .add_sized([cell_w, key_h], button)
                                            .clicked()
                                        {
                                            clicked = Some(action);
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(self.status.as_str())
                                    .size(10.5)
                                    .color(if self.engine.error.is_some() {
                                        DANGER
                                    } else {
                                        MUTED
                                    }),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if self.pinned {
                                        ui.label(
                                            RichText::new("Always on top")
                                                .size(10.5)
                                                .color(ACCENT),
                                        );
                                    } else {
                                        ui.label(
                                            RichText::new("Ctrl+C copy · Ctrl+V paste")
                                                .size(10.0)
                                                .color(SOFT),
                                        );
                                    }
                                },
                            );
                        });
                    });
            });

        if let Some(action) = clicked {
            self.apply(action, ctx);
        }

        if self.show_history {
            let mut open = self.show_history;
            let mut reuse: Option<usize> = None;
            let mut clear = false;
            egui::Window::new("History")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(280.0)
                .show(ctx, |ui| {
                    if self.engine.history.is_empty() {
                        ui.label(
                            RichText::new("No calculations yet.")
                                .size(12.0)
                                .color(MUTED),
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("calc_history_scroll")
                            .max_height(320.0)
                            .show(ui, |ui| {
                                for (index, entry) in
                                    self.engine.history.iter().enumerate().rev()
                                {
                                    let button = egui::Button::new(
                                        RichText::new(format!(
                                            "{}\n{}",
                                            entry.expr, entry.result
                                        ))
                                        .size(12.0)
                                        .color(Color32::from_rgb(230, 238, 250)),
                                    )
                                    .fill(CONTROL)
                                    .stroke(Stroke::new(1.0_f32, LINE))
                                    .rounding(egui::Rounding::same(6.0))
                                    .min_size(egui::vec2(ui.available_width(), 0.0));
                                    if ui
                                        .add(button)
                                        .on_hover_text("Click to use this result")
                                        .clicked()
                                    {
                                        reuse = Some(index);
                                    }
                                }
                            });
                        ui.add_space(4.0);
                        if ui.add(top_button("Clear history")).clicked() {
                            clear = true;
                        }
                    }
                });
            self.show_history = open;
            if let Some(index) = reuse {
                self.apply(Action::ReuseHistory(index), ctx);
            }
            if clear {
                self.apply(Action::ClearHistory, ctx);
            }
        }

        if self.show_settings {
            let mut open = self.show_settings;
            let mut settings_manager = false;
            let mut settings_check = false;
            egui::Window::new("Titanium Calculator settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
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
                            "Standard mode uses immediate left-to-right calculation, like Windows Calculator Standard. Type with the keyboard or press the buttons.",
                        )
                        .size(12.0)
                        .color(MUTED),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Keyboard: 0-9, . + - * /, Enter or =, Backspace, Escape for C, Delete for CE. Ctrl+C copies the displayed number and Ctrl+V pastes a number.",
                        )
                        .size(11.5)
                        .color(MUTED),
                    );
                    ui.add_space(8.0);
                    if ui.add(accent_button("Open Titanium to manage apps")).clicked() {
                        settings_manager = true;
                    }
                    if ui.add(top_button("Check for app updates")).clicked() {
                        settings_check = true;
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
            if settings_manager {
                want_manager = true;
            }
            if settings_check {
                want_check = true;
            }
        }

        if want_settings {
            self.show_settings = true;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn press(engine: &mut Engine, keys: &[Action]) {
        for key in keys {
            match key {
                Action::Digit(d) => engine.input_digit(*d),
                Action::Dot => engine.input_dot(),
                Action::Operator(op) => engine.input_operator(*op),
                Action::Equals => engine.equals(),
                Action::Clear => engine.clear_all(),
                Action::ClearEntry => engine.clear_entry(),
                Action::Backspace => engine.backspace(),
                Action::ToggleSign => engine.toggle_sign(),
                Action::Percent => engine.percent(),
                Action::Reciprocal => engine.unary(Unary::Reciprocal),
                Action::Square => engine.unary(Unary::Square),
                Action::SquareRoot => engine.unary(Unary::SquareRoot),
                Action::MemoryStore => {
                    engine.memory_store();
                }
                Action::MemoryRecall => {
                    engine.memory_recall();
                }
                Action::MemoryAdd => {
                    engine.memory_add();
                }
                Action::MemoryClear => engine.memory_clear(),
                _ => {}
            }
        }
    }

    #[test]
    fn chained_multiply_and_divide() {
        let mut engine = Engine::new();
        press(
            &mut engine,
            &[
                Action::Digit(5),
                Action::Digit(5),
                Action::Operator(Op::Mul),
                Action::Digit(2),
                Action::Operator(Op::Div),
                Action::Digit(4),
                Action::Equals,
            ],
        );
        assert_eq!(engine.display_text(), "27.5");
        assert_eq!(engine.expression_display(), "55 × 2 ÷ 4 =");
    }

    #[test]
    fn standard_mode_is_left_to_right() {
        let mut engine = Engine::new();
        press(
            &mut engine,
            &[
                Action::Digit(2),
                Action::Operator(Op::Add),
                Action::Digit(3),
                Action::Operator(Op::Mul),
                Action::Digit(4),
                Action::Equals,
            ],
        );
        assert_eq!(engine.display_text(), "20");
        assert_eq!(engine.expression_display(), "2 + 3 × 4 =");
    }

    #[test]
    fn division_by_zero_resets_on_number_and_clear() {
        let mut engine = Engine::new();
        press(
            &mut engine,
            &[
                Action::Digit(5),
                Action::Operator(Op::Div),
                Action::Digit(0),
                Action::Equals,
            ],
        );
        assert_eq!(engine.display_text(), "Cannot divide by zero");
        press(&mut engine, &[Action::Digit(7)]);
        assert_eq!(engine.display_text(), "7");
        assert!(engine.error.is_none());
        press(
            &mut engine,
            &[
                Action::Operator(Op::Div),
                Action::Digit(0),
                Action::Equals,
            ],
        );
        assert_eq!(engine.display_text(), "Cannot divide by zero");
        press(&mut engine, &[Action::ClearEntry]);
        assert_eq!(engine.display_text(), "0");
    }

    #[test]
    fn invalid_square_root_is_graceful() {
        let mut engine = Engine::new();
        press(
            &mut engine,
            &[Action::Digit(9), Action::ToggleSign, Action::SquareRoot],
        );
        assert_eq!(engine.display_text(), "Invalid square root");
        press(&mut engine, &[Action::Digit(9), Action::SquareRoot]);
        assert_eq!(engine.display_text(), "3");
    }

    #[test]
    fn floating_point_noise_is_cleaned() {
        assert_eq!(format_number(0.1 + 0.2), "0.3");
        assert_eq!(format_number(55.0 * 2.0 / 4.0), "27.5");
        assert_eq!(format_number(1.005 * 100.0), "100.5");
        assert_eq!(format_number(-0.0), "0");
        let mut engine = Engine::new();
        press(
            &mut engine,
            &[
                Action::Digit(0),
                Action::Dot,
                Action::Digit(1),
                Action::Operator(Op::Add),
                Action::Digit(0),
                Action::Dot,
                Action::Digit(2),
                Action::Equals,
            ],
        );
        assert_eq!(engine.display_text(), "0.3");
    }

    #[test]
    fn percent_and_unary_buttons() {
        let mut engine = Engine::new();
        press(
            &mut engine,
            &[
                Action::Digit(1),
                Action::Digit(0),
                Action::Digit(0),
                Action::Operator(Op::Add),
                Action::Digit(1),
                Action::Digit(0),
                Action::Percent,
                Action::Equals,
            ],
        );
        assert_eq!(engine.display_text(), "110");
        press(&mut engine, &[Action::Clear]);
        press(&mut engine, &[Action::Digit(4), Action::Reciprocal]);
        assert_eq!(engine.display_text(), "0.25");
        press(&mut engine, &[Action::Clear, Action::Digit(9), Action::SquareRoot]);
        assert_eq!(engine.display_text(), "3");
    }

    #[test]
    fn repeated_equals_and_memory() {
        let mut engine = Engine::new();
        press(
            &mut engine,
            &[
                Action::Digit(5),
                Action::Operator(Op::Mul),
                Action::Digit(2),
                Action::Equals,
            ],
        );
        assert_eq!(engine.display_text(), "10");
        press(&mut engine, &[Action::Equals]);
        assert_eq!(engine.display_text(), "20");
        press(&mut engine, &[Action::MemoryStore, Action::Clear, Action::MemoryRecall]);
        assert_eq!(engine.display_text(), "20");
        press(
            &mut engine,
            &[Action::Clear, Action::Digit(5), Action::MemoryAdd, Action::Clear, Action::MemoryRecall],
        );
        assert_eq!(engine.display_text(), "25");
    }

    #[test]
    fn paste_accepts_clean_numbers_only() {
        let mut engine = Engine::new();
        assert_eq!(engine.paste_number(" 1,234.5 ").unwrap(), "1234.5");
        assert_eq!(engine.display_text(), "1234.5");
        assert!(engine.paste_number("not a number").is_err());
        assert!(engine.paste_number("12abc").is_err());
    }

    #[test]
    fn backspace_and_clear_entry() {
        let mut engine = Engine::new();
        press(
            &mut engine,
            &[Action::Digit(1), Action::Digit(2), Action::Digit(3), Action::Backspace],
        );
        assert_eq!(engine.display_text(), "12");
        press(
            &mut engine,
            &[Action::Operator(Op::Add), Action::Digit(9), Action::ClearEntry],
        );
        assert_eq!(engine.display_text(), "0");
        assert_eq!(engine.expression_display(), "12 + ");
        press(&mut engine, &[Action::Digit(8), Action::Equals]);
        assert_eq!(engine.display_text(), "20");
    }
}
