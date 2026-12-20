//! The lock screen: the only thing PowerGuard draws while the app lock waits
//! for its password.
//!
//! It lives apart from the dashboard so the preview binary can draw the same
//! screen with stand-in values, which is the only way to look at it without
//! turning the app lock on and closing the app.

#![allow(dead_code)]

use eframe::egui;
use egui::{Color32, Frame, Margin, RichText, Stroke, Vec2};

/// Width of the card on a normal window.
const CARD_W: f32 = 404.0;
/// Temp-data key for "the password box already took the focus".
const FOCUS_KEY: &str = "pg_lock_focus";

/// Colours taken from the running theme.
pub struct Look {
    pub accent: Color32,
    pub card: Color32,
    pub bg: Color32,
    pub muted: Color32,
    pub dark: bool,
    pub high_contrast: bool,
    pub dyslexic: bool,
}

/// What the screen shows, and the two fields it edits.
pub struct Screen<'a> {
    pub brand: &'a str,
    pub password: &'a mut String,
    pub show_password: &'a mut bool,
    pub error: &'a str,
    /// One sentence about when the password comes back.
    pub repeat: &'a str,
}

/// Text with the dyslexia spacing the rest of the app uses.
fn rich(text: &str, size: f32, look: &Look) -> RichText {
    let size = if look.dyslexic { size * 1.07 } else { size };
    if !look.dyslexic {
        return RichText::new(text.to_string()).size(size);
    }
    RichText::new(text.replace(' ', " \u{2009}"))
        .size(size)
        .extra_letter_spacing(size * 0.12)
        .line_height(Some(size * 1.5))
}

/// Perceived brightness, so a pale accent gets dark text and a deep one white.
fn lum(c: Color32) -> f32 {
    (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32) / 255.0
}

/// Lets the password box take the focus the next time the screen appears.
pub fn reset_focus(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<bool>(egui::Id::new(FOCUS_KEY)));
}

/// Draws the whole window. Returns true when the user asked to unlock.
pub fn draw(ctx: &egui::Context, look: &Look, s: &mut Screen<'_>) -> bool {
    let text = if look.high_contrast {
        Color32::WHITE
    } else if look.dark {
        Color32::from_rgb(255, 255, 255)
    } else {
        Color32::from_rgb(27, 27, 27)
    };
    let muted = if look.high_contrast {
        Color32::from_gray(214)
    } else {
        look.muted
    };
    let edge = if look.high_contrast {
        Color32::from_gray(200)
    } else if look.dark {
        Color32::from_rgb(70, 70, 70)
    } else {
        Color32::from_rgb(210, 210, 210)
    };
    let field_bg = if look.high_contrast {
        Color32::BLACK
    } else if look.dark {
        Color32::from_rgb(43, 43, 43)
    } else {
        Color32::from_rgb(255, 255, 255)
    };
    let danger = if look.high_contrast {
        Color32::from_rgb(255, 150, 150)
    } else {
        Color32::from_rgb(255, 120, 120)
    };
    let on_accent = if lum(look.accent) > 0.55 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };

    let mut unlock = false;
    egui::CentralPanel::default()
        .frame(Frame::none().fill(look.bg))
        .show(ctx, |ui| {
            let avail = ui.available_size();
            let card = CARD_W.min(avail.x - 28.0).max(240.0);
            let inner = card - 48.0;
            // A little above dead centre, which leaves room for the card when
            // the window is short without pushing it off the bottom.
            let top = ((avail.y - 540.0) * 0.38).clamp(6.0, 150.0);
            ui.add_space(top);
            ui.vertical_centered(|ui| {
                Frame::none()
                    .fill(look.card)
                    .rounding(8.0)
                    .stroke(Stroke::new(
                        if look.high_contrast { 2.0_f32 } else { 1.0_f32 },
                        edge,
                    ))
                    .inner_margin(Margin::same(24.0))
                    .show(ui, |ui| {
                        ui.set_width(inner);
                        ui.vertical_centered(|ui| {
                            badge(ui, look, 66.0);
                            ui.add_space(12.0);
                            ui.label(rich("Locked", 24.0, look).strong().color(text));
                            ui.add_space(6.0);
                            ui.label(
                                rich(
                                    &format!(
                                        "{} is locked. Enter your password to see your battery, events and settings.",
                                        s.brand
                                    ),
                                    12.0,
                                    look,
                                )
                                .color(muted),
                            );
                            ui.add_space(20.0);

                            let height = if look.dyslexic { 44.0 } else { 42.0 };
                            let show_w = 56.0;
                            let field_w = (ui.available_width() - show_w - 8.0).max(120.0);
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.horizontal(|ui| {
                                let frame = Frame::none()
                                    .fill(field_bg)
                                    .rounding(4.0)
                                    .stroke(Stroke::new(1.0_f32, edge))
                                    .inner_margin(Margin::symmetric(12.0, 9.0))
                                    .show(ui, |ui| {
                                        ui.add_sized(
                                            [field_w - 24.0, height - 18.0],
                                            egui::TextEdit::singleline(s.password)
                                                .password(!*s.show_password)
                                                .hint_text(rich("Password", 13.0, look))
                                                .frame(false)
                                                .desired_width(f32::INFINITY),
                                        )
                                    });
                                let field = frame.inner;
                                let first = ctx
                                    .data_mut(|d| {
                                        let seen = d.get_temp::<bool>(egui::Id::new(FOCUS_KEY));
                                        if seen.is_none() {
                                            d.insert_temp(egui::Id::new(FOCUS_KEY), true);
                                        }
                                        seen.is_none()
                                    });
                                if first {
                                    field.request_focus();
                                }
                                if field.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                {
                                    unlock = true;
                                }
                                let label = if *s.show_password { "Hide" } else { "Show" };
                                if ui
                                    .add_sized(
                                        [show_w, height],
                                        egui::Button::new(rich(label, 11.0, look)).frame(false),
                                    )
                                    .clicked()
                                {
                                    *s.show_password = !*s.show_password;
                                    field.request_focus();
                                }
                            });
                            ui.add_space(12.0);

                            let button = egui::Button::new(
                                rich("Unlock", 14.5, look).strong().color(on_accent),
                            )
                            .fill(look.accent)
                            .rounding(4.0)
                            .min_size(Vec2::new(ui.available_width(), 44.0));
                            if ui.add(button).clicked() {
                                unlock = true;
                            }

                            if !s.error.is_empty() {
                                ui.add_space(10.0);
                                Frame::none()
                                    .fill(danger.gamma_multiply(0.16))
                                    .rounding(4.0)
                                    .inner_margin(Margin::symmetric(10.0, 7.0))
                                    .show(ui, |ui| {
                                        ui.label(rich(s.error, 11.5, look).color(danger));
                                    });
                            } else {
                                ui.add_space(8.0);
                                ui.label(
                                    rich("Press Enter to unlock", 11.0, look).color(muted),
                                );
                            }

                            ui.add_space(16.0);
                            let (rule, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 1.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(rule, 0.0, edge);
                            ui.add_space(12.0);
                            ui.label(
                                rich("Alerts pause while the app is locked.", 11.0, look)
                                    .color(muted),
                            );
                            ui.label(
                                rich("Your data stays encrypted on disk.", 11.0, look)
                                    .color(muted),
                            );
                            ui.add_space(4.0);
                            ui.label(rich(s.repeat, 10.5, look).color(muted));
                        });
                    });
            });
        });
    unlock
}

/// The round badge: a padlock drawn from shapes, so it follows the theme and
/// needs no image file.
fn badge(ui: &mut egui::Ui, look: &Look, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    p.circle_filled(c, size / 2.0, look.accent.gamma_multiply(0.16));
    p.circle_stroke(
        c,
        size / 2.0,
        Stroke::new(1.0_f32, look.accent.gamma_multiply(0.45)),
    );

    let stroke = Stroke::new(size * 0.07, look.accent);
    let r = size * 0.155;
    let cy = c.y - size * 0.085;
    let shackle: Vec<egui::Pos2> = (0..=16)
        .map(|i| {
            let a = std::f32::consts::PI + std::f32::consts::PI * (i as f32 / 16.0);
            egui::pos2(c.x + r * a.cos(), cy + r * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(shackle, stroke));
    let leg = size * 0.09;
    for x in [c.x - r, c.x + r] {
        p.line_segment([egui::pos2(x, cy), egui::pos2(x, cy + leg)], stroke);
    }

    let body = egui::Rect::from_center_size(
        egui::pos2(c.x, c.y + size * 0.155),
        Vec2::new(size * 0.5, size * 0.38),
    );
    p.rect_filled(body, size * 0.09, look.accent);
    p.circle_filled(egui::pos2(c.x, c.y + size * 0.12), size * 0.033, look.card);
    p.rect_filled(
        egui::Rect::from_center_size(
            egui::pos2(c.x, c.y + size * 0.185),
            Vec2::new(size * 0.026, size * 0.07),
        ),
        size * 0.013,
        look.card,
    );
}
