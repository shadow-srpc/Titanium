//! The animated loading indicator, decoded from `assets/animation.gif`.
//!
//! The installed copy of the gif is preferred (so an update can replace the
//! artwork), with the embedded copy as the fallback. Every busy state in the
//! app, installer and uninstaller uses this instead of egui's plain spinner.

// Shared by all three binaries, so some helpers are unused in each target.
#![allow(dead_code)]

use eframe::egui::{self, Vec2};
use std::sync::Mutex;
use std::time::Duration;

struct Frame {
    texture: egui::TextureHandle,
    /// Seconds this frame is shown for.
    delay: f32,
}

/// Loaded once per process, on the first frame that asks for it.
static FRAMES: Mutex<Option<Vec<Frame>>> = Mutex::new(None);

fn bytes() -> Vec<u8> {
    crate::brand::asset_beside_exe("animation.gif")
        .and_then(|p| std::fs::read(p).ok())
        .filter(|b| b.len() > 16)
        .unwrap_or_else(|| include_bytes!(concat!(env!("OUT_DIR"), "/animation.gif")).to_vec())
}

fn decode(ctx: &egui::Context) -> Vec<Frame> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let Ok(mut decoder) = options.read_info(std::io::Cursor::new(bytes())) else {
        return Vec::new();
    };
    let width = decoder.width() as usize;
    let height = decoder.height() as usize;
    if width == 0 || height == 0 {
        return Vec::new();
    }
    // GIF frames can be partial, so each one is drawn onto a running canvas.
    let mut canvas = vec![0u8; width * height * 4];
    let mut frames = Vec::new();
    loop {
        let Ok(Some(frame)) = decoder.read_next_frame() else {
            break;
        };
        let fw = frame.width as usize;
        let fh = frame.height as usize;
        let left = frame.left as usize;
        let top = frame.top as usize;
        for y in 0..fh {
            let sy = top + y;
            if sy >= height {
                break;
            }
            for x in 0..fw {
                let sx = left + x;
                if sx >= width {
                    break;
                }
                let si = (y * fw + x) * 4;
                let di = (sy * width + sx) * 4;
                if frame.buffer[si + 3] == 0 {
                    continue;
                }
                canvas[di..di + 4].copy_from_slice(&frame.buffer[si..si + 4]);
            }
        }
        let image =
            egui::ColorImage::from_rgba_unmultiplied([width, height], &canvas);
        let texture = ctx.load_texture(
            format!("loading-frame-{}", frames.len()),
            image,
            egui::TextureOptions::LINEAR,
        );
        // A GIF delay is in hundredths of a second; 0 means "as fast as
        // possible", which would look like a still image here.
        let delay = if frame.delay == 0 {
            0.1
        } else {
            frame.delay as f32 / 100.0
        };
        frames.push(Frame { texture, delay });
        if frame.dispose == gif::DisposalMethod::Background {
            for y in 0..fh {
                let sy = top + y;
                if sy >= height {
                    break;
                }
                for x in 0..fw {
                    let sx = left + x;
                    if sx >= width {
                        break;
                    }
                    let di = (sy * width + sx) * 4;
                    canvas[di..di + 4].fill(0);
                }
            }
        }
    }
    frames
}

fn frames(ctx: &egui::Context) -> Vec<(egui::TextureHandle, f32)> {
    let mut cache = FRAMES.lock().unwrap();
    if cache.is_none() {
        *cache = Some(decode(ctx));
    }
    cache
        .as_ref()
        .map(|list| list.iter().map(|f| (f.texture.clone(), f.delay)).collect())
        .unwrap_or_default()
}

/// Draw the animated indicator at `size` points. Falls back to egui's spinner
/// when the gif cannot be decoded, so a broken asset never hides progress.
pub fn show(ui: &mut egui::Ui, size: f32) {
    let list = frames(ui.ctx());
    if list.is_empty() {
        ui.spinner();
        return;
    }
    let total: f32 = list.iter().map(|f| f.1).sum();
    let now = ui.input(|i| i.time) as f32;
    let at = if total > 0.0 { now % total } else { 0.0 };
    let mut end = 0.0;
    let mut pick = 0;
    for (i, frame) in list.iter().enumerate() {
        end += frame.1;
        if at <= end {
            pick = i;
            break;
        }
    }
    ui.add(egui::Image::new((list[pick].0.id(), Vec2::splat(size))));
    ui.ctx().request_repaint_after(Duration::from_millis(70));
}

/// True once the artwork decoded, for the debug log.
pub fn ready(ctx: &egui::Context) -> bool {
    !frames(ctx).is_empty()
}
