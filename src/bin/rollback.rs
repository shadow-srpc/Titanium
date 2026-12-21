//! PowerGuard's rollback helper. It works like updater.exe: it runs the
//! prepared rollback script, waits for it to finish and shows a small progress
//! window with the real step and percentage from `update\progress.txt`.
//!
//! PowerGuard starts it with `--script <path>` after the user picks an earlier
//! version. Started by hand with no arguments, it resumes a prepared rollback
//! script in `%APPDATA%\PowerGuard\update\rollback.cmd` when one is waiting.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

use std::path::{Path, PathBuf};
use std::process::{Child, Command};

/// The update and rollback log, shared with the app and the scripts.
fn log_path() -> PathBuf {
    brand::data_root().join("logs").join("update.log")
}

fn ensure_log_file() -> PathBuf {
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if !path.is_file() {
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path);
    }
    path
}

#[cfg(windows)]
fn open_log() {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let path = ensure_log_file();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
fn open_log() {
    let _ = ensure_log_file();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let manual = !args.iter().any(|a| a == "--script");
    let script = match value(&args, "--script") {
        Some(path) => PathBuf::from(path),
        None => brand::data_root().join("update").join("rollback.cmd"),
    };
    if !script.is_file() {
        if manual {
            info(
                "No rollback is ready. Open Titanium Guard, go to Settings > System > Updates, press Rollback and pick a version.",
            );
        }
        log("rollback: no prepared rollback script was found");
        return;
    }
    let progress = progress_file(&script);
    let _ = std::fs::remove_file(&progress);
    log(&format!("rollback: running {}", script.display()));
    let child = match start_script(&script) {
        Some(child) => child,
        None => {
            log("rollback: could not run the rollback script");
            if manual {
                info("The rollback script could not start.");
            }
            return;
        }
    };
    #[cfg(windows)]
    {
        if ui_ready() {
            window::run(child, &progress);
            let _ = std::fs::remove_file(&script);
            return;
        }
    }
    wait_hidden(child);
    let _ = std::fs::remove_file(&script);
}

fn value(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

/// A short time estimate a person can read at a glance.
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

/// Estimated time left from the percentage and elapsed time.
fn eta_line(percent: u32, elapsed: std::time::Duration) -> String {
    if percent >= 100 {
        return "Finished".to_string();
    }
    if percent < 3 || elapsed.as_secs() < 1 {
        return "Estimating time left...".to_string();
    }
    let remaining = elapsed.as_secs_f64() * (100 - percent) as f64 / percent as f64;
    format!("About {} left", human_eta(remaining.ceil().max(1.0) as u64))
}

fn progress_file(script: &Path) -> PathBuf {
    script
        .parent()
        .map(|dir| dir.join("progress.txt"))
        .unwrap_or_else(|| std::env::temp_dir().join("powerguard-rollback-progress.txt"))
}

fn start_script(script: &Path) -> Option<Child> {
    let mut cmd = Command::new("cmd");
    cmd.args(["/c", &script.to_string_lossy()]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.spawn().ok()
}

fn wait_hidden(mut child: Child) {
    let _ = child.wait();
}

fn log(line: &str) {
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let _ = writeln!(file, "[{stamp}] {line}");
    }
}

#[cfg(windows)]
fn ui_ready() -> bool {
    true
}

/// Show one short message to a person who started rollback.exe by hand.
#[cfg(windows)]
fn info(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
    let wide = |s: &str| -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    };
    let title = wide(&format!("{} rollback", brand::NAME));
    let body = wide(text);
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

#[cfg(not(windows))]
fn info(text: &str) {
    println!("{text}");
}

#[cfg(windows)]
mod window {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const WIDTH: i32 = 560;
    const HEIGHT: i32 = 320;
    const LOG_X: i32 = 404;
    const LOG_Y: i32 = 274;
    const LOG_W: i32 = 114;
    const LOG_H: i32 = 26;

    fn log_hit(x: i32, y: i32) -> bool {
        x >= LOG_X && x < LOG_X + LOG_W && y >= LOG_Y && y < LOG_Y + LOG_H
    }
    const BG: (u8, u8, u8) = (18, 20, 28);
    const CARD: (u8, u8, u8) = (28, 31, 42);
    const PANEL: (u8, u8, u8) = (22, 25, 35);
    const PILL: (u8, u8, u8) = (32, 43, 60);
    const LINE: (u8, u8, u8) = (46, 52, 68);
    const ACCENT: (u8, u8, u8) = (96, 205, 255);
    const WHITE: (u8, u8, u8) = (245, 247, 250);
    const INK: (u8, u8, u8) = (12, 18, 28);
    const SOFT: (u8, u8, u8) = (200, 208, 220);
    const MUTED: (u8, u8, u8) = (146, 156, 172);
    const FAINT: (u8, u8, u8) = (104, 114, 132);
    const WARN: (u8, u8, u8) = (251, 146, 60);
    const TRACK: (u8, u8, u8) = (44, 51, 68);

    static SHOWN: Mutex<(u32, String, String)> = Mutex::new((0, String::new(), String::new()));
    static FAILED: Mutex<bool> = Mutex::new(false);
    static SMOOTH: Mutex<f32> = Mutex::new(0.0);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn rgb(c: (u8, u8, u8)) -> u32 {
        (c.2 as u32) << 16 | (c.1 as u32) << 8 | c.0 as u32
    }

    unsafe fn fill(hdc: *mut c_void, x: i32, y: i32, w: i32, h: i32, c: (u8, u8, u8)) {
        let brush = CreateSolidBrush(rgb(c));
        let rect = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        FillRect(hdc, &rect, brush);
        DeleteObject(brush);
    }

    unsafe fn round_fill(
        hdc: *mut c_void,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        c: (u8, u8, u8),
        border: Option<(u8, u8, u8)>,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let brush = CreateSolidBrush(rgb(c));
        let pen = match border {
            Some(bc) => CreatePen(PS_SOLID, 1, rgb(bc)),
            None => GetStockObject(8) as _,
        };
        let old_brush = SelectObject(hdc, brush);
        let old_pen = SelectObject(hdc, pen);
        RoundRect(hdc, x, y, x + w, y + h, radius, radius);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        if border.is_some() {
            DeleteObject(pen);
        }
        DeleteObject(brush);
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn text(
        hdc: *mut c_void,
        value: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        size: i32,
        weight: i32,
        colour: (u8, u8, u8),
        flags: u32,
    ) {
        let face = wide("Segoe UI");
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            face.as_ptr(),
        );
        let old = SelectObject(hdc, font);
        SetBkMode(hdc, 1);
        SetTextColor(hdc, rgb(colour));
        let mut rect = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        let line = wide(value);
        DrawTextW(hdc, line.as_ptr(), -1, &mut rect, flags);
        SelectObject(hdc, old);
        DeleteObject(font);
    }

    unsafe fn round_window(hwnd: HWND) {
        type Fn = unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32;
        let lib = LoadLibraryW(wide("dwmapi.dll").as_ptr());
        if lib.is_null() {
            return;
        }
        if let Some(raw) = GetProcAddress(lib, b"DwmSetWindowAttribute\0".as_ptr()) {
            let f: Fn = std::mem::transmute(raw);
            let pref: i32 = 2;
            f(hwnd, 33, &pref as *const i32 as *const c_void, 4);
        }
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1,
            WM_NCHITTEST => {
                let x = (lp & 0xffff) as i16 as i32;
                let y = ((lp >> 16) & 0xffff) as i16 as i32;
                let mut rect: RECT = std::mem::zeroed();
                GetWindowRect(hwnd, &mut rect);
                if log_hit(x - rect.left, y - rect.top) {
                    1
                } else {
                    2
                }
            }
            WM_LBUTTONUP => {
                let x = (lp & 0xffff) as i16 as i32;
                let y = ((lp >> 16) & 0xffff) as i16 as i32;
                if log_hit(x, y) {
                    super::open_log();
                }
                0
            }
            WM_CLOSE => 0,
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut paint);
                let (percent, step, eta) = SHOWN.lock().map(|s| s.clone()).unwrap_or_default();
                let failed = *FAILED.lock().unwrap();
                let target = percent.min(100) as f32;
                let eased = {
                    let mut s = SMOOTH.lock().unwrap();
                    *s += (target - *s) * 0.24;
                    if (target - *s).abs() < 0.05 {
                        *s = target;
                    }
                    *s
                };
                fill(hdc, 0, 0, WIDTH, HEIGHT, BG);
                round_fill(hdc, 12, 12, WIDTH - 24, HEIGHT - 24, 20, CARD, Some(LINE));
                round_fill(hdc, 34, 12, 84, 4, 2, ACCENT, None);
                round_fill(hdc, 34, 36, 44, 44, 14, ACCENT, None);
                text(
                    hdc,
                    "PG",
                    34,
                    36,
                    44,
                    44,
                    17,
                    700,
                    INK,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                text(
                    hdc,
                    &format!("{} rollback", brand::NAME),
                    92,
                    34,
                    300,
                    28,
                    22,
                    700,
                    WHITE,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                let version = format!("v{}", env!("CARGO_PKG_VERSION"));
                round_fill(hdc, WIDTH - 154, 38, 120, 26, 13, PILL, Some(LINE));
                text(
                    hdc,
                    &version,
                    WIDTH - 154,
                    38,
                    120,
                    26,
                    12,
                    600,
                    ACCENT,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                text(
                    hdc,
                    "Runs as administrator. Keep this window open.",
                    92,
                    62,
                    360,
                    18,
                    12,
                    400,
                    MUTED,
                    DT_LEFT | DT_SINGLELINE,
                );
                fill(hdc, 34, 96, WIDTH - 68, 1, LINE);
                round_fill(hdc, 24, 110, WIDTH - 48, 126, 16, PANEL, Some(LINE));
                let step_text = if step.trim().is_empty() {
                    "Preparing the rollback...".to_string()
                } else {
                    step.trim().to_string()
                };
                text(
                    hdc,
                    &step_text,
                    42,
                    126,
                    WIDTH - 84,
                    24,
                    15,
                    600,
                    SOFT,
                    DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                text(
                    hdc,
                    &format!("{}%", percent.min(100)),
                    42,
                    152,
                    220,
                    52,
                    42,
                    700,
                    if failed { WARN } else { ACCENT },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                let caption = if failed {
                    "Not finished"
                } else if percent >= 100 {
                    "Complete"
                } else {
                    "Rolling back"
                };
                text(
                    hdc,
                    caption,
                    350,
                    166,
                    168,
                    24,
                    13,
                    600,
                    MUTED,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
                if !failed && percent < 100 && !eta.trim().is_empty() {
                    text(
                        hdc,
                        &eta,
                        248,
                        186,
                        270,
                        20,
                        11,
                        600,
                        FAINT,
                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }
                let bar_x = 42;
                let bar_y = 212;
                let bar_w = WIDTH - 84;
                let bar_h = 12;
                round_fill(hdc, bar_x, bar_y, bar_w, bar_h, bar_h, TRACK, None);
                let share = (eased / 100.0).clamp(0.0, 1.0);
                let done = (bar_w as f32 * share).round() as i32;
                if done > 0 {
                    let done = done.max(bar_h).min(bar_w);
                    let colour = if failed { WARN } else { ACCENT };
                    round_fill(hdc, bar_x, bar_y, done, bar_h, bar_h, colour, None);
                }
                let (note, colour) = if failed {
                    (
                        format!("The rollback stopped. {} is open again.", brand::NAME),
                        WARN,
                    )
                } else if percent >= 100 {
                    (
                        "The rollback is complete. This window closes by itself.".to_string(),
                        ACCENT,
                    )
                } else {
                    (
                        format!("{} closes, then opens again on the earlier version.", brand::NAME),
                        MUTED,
                    )
                };
                text(
                    hdc,
                    &note,
                    42,
                    248,
                    WIDTH - 84,
                    22,
                    12,
                    400,
                    colour,
                    DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                text(
                    hdc,
                    &format!("{} rollback", brand::NAME),
                    42,
                    280,
                    300,
                    18,
                    11,
                    400,
                    FAINT,
                    DT_LEFT | DT_SINGLELINE,
                );
                round_fill(hdc, LOG_X, LOG_Y, LOG_W, LOG_H, 13, PILL, Some(LINE));
                text(
                    hdc,
                    "View log",
                    LOG_X,
                    LOG_Y,
                    LOG_W,
                    LOG_H,
                    11,
                    600,
                    ACCENT,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                EndPaint(hwnd, &paint);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    fn read_progress(path: &Path) -> Option<(u32, String)> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut lines = text.lines();
        let percent: u32 = lines.next()?.trim().parse().ok()?;
        let step = lines.collect::<Vec<&str>>().join(" ").trim().to_string();
        Some((percent.min(100), step))
    }

    pub fn run(mut child: Child, progress: &Path) {
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class = wide(&format!("{}RollbackWindow", brand::slug()));
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: std::ptr::null_mut(),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
            let title = wide(&format!("{} rollback", brand::NAME));
            let (screen_w, screen_h) = (
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
            );
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_APPWINDOW,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_VISIBLE,
                (screen_w - WIDTH) / 2,
                (screen_h - HEIGHT) / 2,
                WIDTH,
                HEIGHT,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                wait_hidden(child);
                return;
            }
            round_window(hwnd);
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
            let mut msg: MSG = std::mem::zeroed();
            let mut last: Option<(u32, String, String)> = None;
            let mut done_at: Option<Instant> = None;
            let mut failed = false;
            let started = Instant::now();
            loop {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let (percent, step) = read_progress(progress).unwrap_or((0, String::new()));
                let eta = if done_at.is_some() {
                    String::new()
                } else {
                    eta_line(percent, started.elapsed())
                };
                let state = (percent, step, eta);
                if last.as_ref() != Some(&state) {
                    *SHOWN.lock().unwrap() = state.clone();
                    last = Some(state);
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                UpdateWindow(hwnd);
                if let Some(status) = child.try_wait().ok().flatten() {
                    if !status.success() {
                        failed = true;
                    }
                    *FAILED.lock().unwrap() = failed;
                    if done_at.is_none() {
                        if failed {
                            log("rollback: the rollback ended without finishing");
                        } else {
                            log("rollback: the rollback script finished");
                        }
                    }
                    let wait = if failed {
                        Duration::from_secs(4)
                    } else {
                        Duration::from_millis(1200)
                    };
                    if done_at.map_or(false, |t: Instant| t.elapsed() >= wait) {
                        break;
                    }
                    if done_at.is_none() {
                        done_at = Some(Instant::now());
                        let last_step = if failed {
                            format!("The rollback stopped. {} is open again.", brand::NAME)
                        } else {
                            format!("Done. {} is open again.", brand::NAME)
                        };
                        *SHOWN.lock().unwrap() = (100, last_step, String::new());
                    }
                }
                if started.elapsed() > Duration::from_secs(600) {
                    log("rollback: the rollback took longer than 10 minutes, so the window closed");
                    break;
                }
                std::thread::sleep(Duration::from_millis(70));
            }
            DestroyWindow(hwnd);
        }
    }
}

#[cfg(not(windows))]
mod window {
    use super::*;
    pub fn run(child: Child, _progress: &Path) {
        wait_hidden(child);
    }
}
