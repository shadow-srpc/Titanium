//! The browser extension's native messaging host.
//!
//! A browser extension cannot open a file on the PC, so the extension talks to
//! the app over stdin and stdout (Chrome's native messaging protocol). One
//! request is answered with the battery level, the active profile's alarm
//! levels, the calendar events, the newest activity entries and a day of
//! battery samples, all taken from `%APPDATA%\<name>\data\`.
//!
//! The installed `powerguard.exe` is the host: Chrome starts it with
//! `--parent-window=`, which `main` sees before it opens a window. The separate
//! the installed `powerguard.exe` when a browser starts it with `--parent-window`
//! exists for testing and for a copy that is not installed.

use std::io::{self, Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

/// One message may not be larger than this, in either direction.
const MAX_MESSAGE: usize = 1024 * 1024;

/// Answer the browser for as long as it keeps the pipe open.
pub fn run() {
    let mut out = io::stdout();
    while let Ok(Some(request)) = read_message() {
        let reply = answer(&request);
        if write_message(&mut out, &reply).is_err() {
            break;
        }
    }
}

/// Read one length-prefixed JSON message. `None` means the browser closed the
/// pipe, which is the normal way for this program to stop.
fn read_message() -> io::Result<Option<Value>> {
    let mut stdin = io::stdin().lock();
    let mut size = [0u8; 4];
    if stdin.read_exact(&mut size).is_err() {
        return Ok(None);
    }
    let size = u32::from_le_bytes(size) as usize;
    if size == 0 || size > MAX_MESSAGE {
        return Ok(None);
    }
    let mut body = vec![0u8; size];
    stdin.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body).ok())
}

fn write_message(out: &mut impl Write, value: &Value) -> io::Result<()> {
    let text = serde_json::to_vec(value).unwrap_or_else(|_| b"{\"ok\":false}".to_vec());
    out.write_all(&(text.len() as u32).to_le_bytes())?;
    out.write_all(&text)?;
    out.flush()
}

fn answer(request: &Value) -> Value {
    match request.get("cmd").and_then(Value::as_str).unwrap_or("state") {
        "ping" => json!({ "ok": true }),
        "state" => state(),
        "set" => set(request),
        "open" => open_app(),
        "vault_status" => vault_status(),
        "vault_unlock" => vault_unlock(request),
        _ => failure("Unknown command.".to_string()),
    }
}

fn failure(message: String) -> Value {
    json!({ "ok": false, "error": message })
}

/// Everything the extension shows, in one reply.
fn state() -> Value {
    let dir = data_dir();
    if !dir.is_dir() {
        return json!({
            "ok": false,
            "error": format!(
                "No Titanium Guard data folder at {}. Start Titanium Guard once.",
                dir.display()
            ),
        });
    }

    let (settings, settings_locked) = read_json(&dir.join("settings.json"));
    let (events, events_locked) = read_json(&dir.join("events.json"));
    let locked = settings_locked || events_locked;

    let profile = active_profile(settings.as_ref());
    let level = |key: &str, default: u64| {
        profile
            .and_then(|p| p.get(key))
            .and_then(Value::as_u64)
            .unwrap_or(default)
    };
    let on = |key: &str| {
        profile
            .and_then(|p| p.get(key))
            .and_then(Value::as_bool)
            .unwrap_or(true)
    };
    let name = profile
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("Default");

    // Windows has the level even while PowerGuard is closed. The newest
    // history sample is the fallback when Windows cannot say.
    let (percent, plugged, source, secs_left) = match battery_status() {
        Some(battery) => (
            Some(battery.percent),
            Some(battery.plugged),
            "windows",
            battery.secs_left,
        ),
        None => match newest_sample(&dir.join("history.json")) {
            Some((percent, plugged, _ts)) => (Some(percent), Some(plugged), "history", None),
            None => (None, None, "none", None),
        },
    };

    let reminders: Vec<Value> = settings
        .as_ref()
        .and_then(|s| s.get("reminders"))
        .and_then(Value::as_array)
        .map(|list| list.iter().map(reminder_json).collect())
        .unwrap_or_default();

    // Newest first, and only what a browser popup can show without scrolling.
    let recent: Vec<Value> = events
        .as_ref()
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .rev()
                .take(20)
                .map(|e| {
                    json!({
                        "ts": e.get("ts").and_then(Value::as_u64).unwrap_or(0),
                        "when": e.get("when").and_then(Value::as_str).unwrap_or(""),
                        "kind": e.get("kind").and_then(Value::as_str).unwrap_or(""),
                        "percent": e.get("percent").cloned().unwrap_or(Value::Null),
                        "note": e.get("note").and_then(Value::as_str).unwrap_or(""),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let profile_index = settings
        .as_ref()
        .and_then(|s| s.get("active_profile"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let profile_list: Vec<Value> = settings
        .as_ref()
        .and_then(|s| s.get("profiles"))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .enumerate()
                .map(|(index, profile)| {
                    json!({
                        "index": index,
                        "name": profile.get("name").and_then(Value::as_str).unwrap_or("Profile"),
                        "locked": profile.get("locked").and_then(Value::as_bool).unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "now": now_secs(),
        "data_dir": dir.display().to_string(),
        "locked": locked,
        "app_running": app_running(),
        "saved": false,
        "battery": {
            "percent": percent,
            "plugged": plugged,
            "source": source,
            "secs_left": secs_left,
        },
        "profile": {
            "index": profile_index,
            "name": name,
            "warn": level("warn", 30),
            "warn_on": on("warn_on"),
            "crit": level("crit", 15),
            "crit_on": on("crit_on"),
            "full": level("full", 100),
            "full_on": on("full_on"),
        },
        "quiet_on": setting_bool(settings.as_ref(), profile, "quiet_on", false),
        "quiet_start": setting_number(settings.as_ref(), profile, "quiet_start", 23),
        "quiet_end": setting_number(settings.as_ref(), profile, "quiet_end", 7),
        "plug_sound_on": setting_bool(settings.as_ref(), profile, "plug_sound_on", false),
        "unplug_sound_on": setting_bool(settings.as_ref(), profile, "unplug_sound_on", false),
        "update_check_on": setting_bool(settings.as_ref(), profile, "update_check_on", true),
        "per_profile": settings
            .as_ref()
            .and_then(|s| s.get("per_profile"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        "profiles": profile_list,
        "appearance": {
            "dyslexic_font": setting_bool(settings.as_ref(), profile, "dyslexic_font", false),
            "reduce_motion": effective(settings.as_ref(), profile, "reduce_motion")
                .and_then(Value::as_str)
                .unwrap_or("Auto"),
            "high_contrast": setting_bool(settings.as_ref(), profile, "high_contrast", false),
        },
        "notcharging_on": setting_bool(settings.as_ref(), profile, "notcharging_on", true),
        "notcharging_minutes": setting_number(settings.as_ref(), profile, "notcharging_minutes", 10),
        "fastdrain_on": setting_bool(settings.as_ref(), profile, "fastdrain_on", false),
        "fastdrain_mult": setting_float(settings.as_ref(), profile, "fastdrain_mult", 1.5),
        "powerplan_on": setting_bool(settings.as_ref(), profile, "powerplan_on", false),
        "powerplan_level": setting_number(settings.as_ref(), profile, "powerplan_level", 20),
        "update_auto_apply": setting_bool(settings.as_ref(), profile, "update_auto_apply", false),
        "update_notify": setting_bool(settings.as_ref(), profile, "update_notify", true),
        "update_alarm": setting_bool(settings.as_ref(), profile, "update_alarm", true),
        "update_every_minutes": setting_number(settings.as_ref(), profile, "update_every_minutes", 60),
        "silent_fix_updates": setting_bool(settings.as_ref(), profile, "silent_fix_updates", true),
        "silent_fix_bugs": setting_bool(settings.as_ref(), profile, "silent_fix_bugs", true),
        "silent_fix_betas": setting_bool(settings.as_ref(), profile, "silent_fix_betas", true),
        "silent_fix_dev": setting_bool(settings.as_ref(), profile, "silent_fix_dev", true),
        "update_dev_beta": setting_bool(settings.as_ref(), profile, "update_dev_beta", false),
        "update_repo": settings
            .as_ref()
            .and_then(|s| s.get("update_repo"))
            .and_then(Value::as_str)
            .unwrap_or("shadow-srpc/Titanium"),
        "app_usage_on": setting_bool(settings.as_ref(), profile, "app_usage_on", false),
        "app_guard_on": setting_bool(settings.as_ref(), profile, "app_guard_on", false),
        "run_in_background": setting_bool(settings.as_ref(), profile, "run_in_background", true),
        "start_with_windows": setting_bool(settings.as_ref(), profile, "start_with_windows", false),
        "start_hidden": setting_bool(settings.as_ref(), profile, "start_hidden", false),
        "home_on_open": setting_bool(settings.as_ref(), profile, "home_on_open", true),
        "low_perf": setting_bool(settings.as_ref(), profile, "low_perf", false),
        "popup_scale": setting_float(settings.as_ref(), profile, "popup_scale", 1.0),
        "popup_margin": setting_float(settings.as_ref(), profile, "popup_margin", 16.0),
        "text_scale": setting_float(settings.as_ref(), profile, "text_scale", 1.0),
        "popup_auto_close": setting_number(settings.as_ref(), profile, "popup_auto_close", 0),
        "pulse": setting_bool(settings.as_ref(), profile, "pulse", true),
        "show_bar": setting_bool(settings.as_ref(), profile, "show_bar", true),
        "show_percent": setting_bool(settings.as_ref(), profile, "show_percent", true),
        "show_time_left": setting_bool(settings.as_ref(), profile, "show_time_left", true),
        "show_clock": setting_bool(settings.as_ref(), profile, "show_clock", false),
        "reminders": reminders,
        "events": recent,
        "samples": samples_of(&dir.join("history.json")),
        "week_samples": samples_week(&dir.join("history.json")),
        "all_samples": samples_all(&dir.join("history.json")),
        "usage": usage_summary(&dir.join("usage.json")),
        "log": log_tail(),
    })
}

/// Whether a vault exists, without opening it. No secret leaves this reply.
fn vault_status() -> Value {
    let path = data_dir().join("vault.json");
    let (value, locked) = read_json(&path);
    if locked {
        return json!({
            "ok": true,
            "enabled": true,
            "reason": "App lock is on, so the vault cannot be read by the browser. Turn the app lock off in Titanium Guard first.",
        });
    }
    let Some(value) = value else {
        return json!({ "ok": true, "enabled": false });
    };
    json!({
        "ok": true,
        "enabled": value.get("enabled").and_then(Value::as_bool).unwrap_or(false),
        "kdf": value.get("kdf").and_then(Value::as_str).unwrap_or(""),
    })
}

/// Open the vault with the master password and return the logins the browser
/// can fill. The key lives only for this answer. Secure notes and cards stay
/// out: a web page has no use for them.
fn vault_unlock(request: &Value) -> Value {
    let password = request
        .get("password")
        .and_then(Value::as_str)
        .unwrap_or("");
    if password.is_empty() {
        return failure("Type the master password first.".to_string());
    }
    let path = data_dir().join("vault.json");
    let (value, locked) = read_json(&path);
    if locked {
        return failure(
            "App lock is on, so the browser cannot read the vault. Turn the app lock off in Titanium Guard first."
                .to_string(),
        );
    }
    let Some(value) = value else {
        return failure(
            "No vault yet. Turn it on in Titanium Guard, on the Vault page.".to_string(),
        );
    };
    let mut file: crate::VaultFile = match serde_json::from_value(value) {
        Ok(file) => file,
        Err(_) => return failure("The vault file is damaged.".to_string()),
    };
    if !file.enabled {
        return failure("The vault is off in Titanium Guard.".to_string());
    }
    match crate::vault_open(&mut file, password, false) {
        Ok((entries, mut key, _)) => {
            key.fill(0);
            let logins: Vec<Value> = entries
                .iter()
                .filter(|e| !e.is_note() && !e.is_card())
                .filter(|e| !e.username.is_empty() || !e.password.is_empty() || !e.totp.is_empty())
                .map(|e| {
                    json!({
                        "id": e.id,
                        "name": e.name,
                        "username": e.username,
                        "password": e.password,
                        "url": e.url,
                        "totp": e.totp,
                        "totp_algorithm": e.totp_algorithm,
                        "totp_digits": e.totp_digits,
                        "totp_period": e.totp_period,
                    })
                })
                .collect();
            json!({
                "ok": true,
                "count": logins.len(),
                "entries": logins,
            })
        }
        Err(e) => failure(e),
    }
}

fn data_dir() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_default();
    Path::new(&base).join("Titanium Apps").join("data")
}

/// The value the app will use. A profile that keeps its own alarm settings
/// holds quiet hours and sounds in `prefs`, and that copy wins.
fn effective<'a>(
    settings: Option<&'a Value>,
    profile: Option<&'a Value>,
    key: &str,
) -> Option<&'a Value> {
    let settings = settings?;
    let per_profile = settings
        .get("per_profile")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if per_profile {
        if let Some(value) = profile
            .and_then(|p| p.get("prefs"))
            .and_then(|p| p.get(key))
        {
            if !value.is_null() {
                return Some(value);
            }
        }
    }
    settings.get(key)
}

fn setting_bool(
    settings: Option<&Value>,
    profile: Option<&Value>,
    key: &str,
    fallback: bool,
) -> bool {
    effective(settings, profile, key)
        .and_then(Value::as_bool)
        .unwrap_or(fallback)
}

fn setting_float(
    settings: Option<&Value>,
    profile: Option<&Value>,
    key: &str,
    fallback: f64,
) -> f64 {
    effective(settings, profile, key)
        .and_then(Value::as_f64)
        .unwrap_or(fallback)
}

fn setting_number(
    settings: Option<&Value>,
    profile: Option<&Value>,
    key: &str,
    fallback: u64,
) -> u64 {
    effective(settings, profile, key)
        .and_then(Value::as_u64)
        .unwrap_or(fallback)
}

/// The profile in use, or the first one when the index is out of range.
fn active_profile(settings: Option<&Value>) -> Option<&Value> {
    let settings = settings?;
    let list = settings.get("profiles")?.as_array()?;
    let index = settings
        .get("active_profile")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    list.get(index).or_else(|| list.first())
}

/// Read a data file. The second value is true when the file exists but is not
/// JSON: that is the app lock, which encrypts every data file.
fn read_json(path: &Path) -> (Option<Value>, bool) {
    for attempt in 0..2 {
        let Ok(text) = std::fs::read_to_string(path) else {
            return (None, false);
        };
        let text = text.trim_start_matches('\u{feff}').trim_start();
        if !text.starts_with('{') && !text.starts_with('[') {
            return (None, true);
        }
        if let Ok(value) = serde_json::from_str(text) {
            return (Some(value), false);
        }
        // A write that is still in progress leaves half a file for a moment, so
        // look once more before calling it missing.
        if attempt == 0 {
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
    }
    (None, false)
}

fn reminder_json(r: &Value) -> Value {
    let num = |key: &str| r.get(key).and_then(Value::as_u64).unwrap_or(0);
    json!({
        "id": num("id"),
        "name": r.get("name").and_then(Value::as_str).unwrap_or("Event"),
        "enabled": r.get("enabled").and_then(Value::as_bool).unwrap_or(false),
        "all_day": r.get("all_day").and_then(Value::as_bool).unwrap_or(false),
        "hour": num("hour"),
        "minute": num("minute"),
        "repeat": r.get("repeat").and_then(Value::as_str).unwrap_or("Once"),
        "days": r.get("days").cloned().unwrap_or_else(|| json!(vec![false; 7])),
        "year": num("year"),
        "month": num("month"),
        "day": num("day"),
        "lead_minutes": num("lead_minutes"),
        "bedtime": r.get("bedtime").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn newest_sample(path: &Path) -> Option<(u8, bool, u64)> {
    let (value, _) = read_json(path);
    let list = value.as_ref()?.as_array()?;
    let last = list.last()?;
    let percent = last.get("pct").and_then(Value::as_u64)? as u8;
    Some((
        percent,
        last.get("plugged").and_then(Value::as_bool).unwrap_or(false),
        last.get("ts").and_then(Value::as_u64).unwrap_or(0),
    ))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Up to 120 points from the last day, for the popup chart.
fn samples_of(path: &Path) -> Vec<Value> {
    samples_between(path, 24 * 3600, 120)
}

/// Up to 240 points from the last seven days, for the analytics chart.
fn samples_week(path: &Path) -> Vec<Value> {
    samples_between(path, 7 * 24 * 3600, 240)
}

/// Up to 480 points from all kept battery history, for the All time chart.
fn samples_all(path: &Path) -> Vec<Value> {
    samples_between(path, 0, 480)
}

fn samples_between(path: &Path, hours: u64, cap: usize) -> Vec<Value> {
    let (value, _) = read_json(path);
    let Some(list) = value.as_ref().and_then(Value::as_array) else {
        return Vec::new();
    };
    // Zero hours means all kept history, not only the current second.
    let cutoff = if hours == 0 {
        0
    } else {
        now_secs().saturating_sub(hours * 3600)
    };
    let kept: Vec<&Value> = list
        .iter()
        .filter(|s| s.get("ts").and_then(Value::as_u64).unwrap_or(0) >= cutoff)
        .collect();
    if kept.is_empty() {
        return Vec::new();
    }
    let step = (kept.len() / cap).max(1);
    let mut points: Vec<Value> = kept.iter().step_by(step).map(|s| sample_json(s)).collect();
    if let Some(last) = kept.last() {
        let last = sample_json(last);
        if points.last() != Some(&last) {
            points.push(last);
        }
    }
    points
}

/// The time each program was in front, today and over the last seven days, from
/// `usage.json`. The newest day in the file is today, so the browser needs no
/// time-zone maths of its own.
fn usage_summary(path: &Path) -> Value {
    let (value, _) = read_json(path);
    let Some(days) = value.as_ref().and_then(Value::as_array) else {
        return json!({ "today": [], "week": [] });
    };
    let newest = days.last().and_then(|d| d.get("day")).and_then(Value::as_i64);
    let mut week: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    let mut all: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    let mut today: Vec<(String, u64)> = Vec::new();
    for (index, day) in days.iter().rev().enumerate() {
        let Some(apps) = day.get("apps").and_then(Value::as_object) else {
            continue;
        };
        let is_today = day.get("day").and_then(Value::as_i64) == newest;
        for (name, secs) in apps {
            let secs = secs.as_u64().unwrap_or(0);
            *all.entry(name.clone()).or_insert(0) += secs;
            if index < 7 {
                *week.entry(name.clone()).or_insert(0) += secs;
            }
            if is_today {
                today.push((name.clone(), secs));
            }
        }
    }
    let top = |mut list: Vec<(String, u64)>| {
        list.sort_by(|a, b| b.1.cmp(&a.1));
        list.truncate(6);
        list.into_iter()
            .map(|(name, secs)| json!({ "name": name, "secs": secs }))
            .collect::<Vec<Value>>()
    };
    // The lists keep the top six, so the totals are counted before the cut.
    let today_total: u64 = today.iter().map(|(_, secs)| *secs).sum();
    let week_total: u64 = week.values().sum();
    let all_total: u64 = all.values().sum();
    json!({
        "today": top(today),
        "week": top(week.into_iter().collect()),
        "all": top(all.into_iter().collect()),
        "today_total": today_total,
        "week_total": week_total,
        "all_total": all_total,
    })
}

/// The newest log file and its last 80 lines, so the popup can show what the
/// app has been doing. Tokens are hidden before a line leaves this program: a
/// log can hold a request header, and a browser page is not the place for it.
fn log_tail() -> Value {
    let dir = log_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return json!({ "name": "", "lines": [] });
    };
    let mut newest: Option<(SystemTime, std::path::PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("log") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);
        if newest.as_ref().map_or(true, |(t, _)| modified > *t) {
            newest = Some((modified, path));
        }
    }
    let Some((_, path)) = newest else {
        return json!({ "name": "", "lines": [] });
    };
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let lines: Vec<String> = text
        .lines()
        .rev()
        .take(80)
        .collect::<Vec<&str>>()
        .into_iter()
        .rev()
        .map(redact)
        .collect();
    json!({ "name": name, "lines": lines })
}

fn log_dir() -> std::path::PathBuf {
    std::env::var("APPDATA")
        .map(|base| {
            Path::new(&base)
                .join("Titanium Apps")
                .join("logs")
        })
        .unwrap_or_default()
}

/// A log line with any GitHub token replaced by `[hidden]`. The token can sit
/// inside a longer word, for example `token=github_pat_...` or `"ghp_..."`, so
/// the whole token is found and cut out, not just a word that starts with it.
fn redact(line: &str) -> String {
    const PREFIXES: [&str; 4] = ["github_pat_", "ghp_", "gho_", "ghs_"];
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    loop {
        let lower = rest.to_ascii_lowercase();
        let hit = PREFIXES.iter().filter_map(|p| lower.find(p)).min();
        let Some(at) = hit else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..at]);
        out.push_str("[hidden]");
        // Skip the token itself: letters, digits and underscores after the
        // prefix. The quote or comma after it stays in the line.
        let tail = &rest[at..];
        let end = tail
            .char_indices()
            .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_'))
            .map(|(i, _)| i)
            .unwrap_or(tail.len());
        rest = &tail[end..];
    }
    out
}

fn sample_json(sample: &Value) -> Value {
    json!({
        "ts": sample.get("ts").and_then(Value::as_u64).unwrap_or(0),
        "pct": sample.get("pct").and_then(Value::as_u64).unwrap_or(0),
        "plugged": sample.get("plugged").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// True while PowerGuard is running. The app holds a named mutex for as long as
/// it runs, and the extension must not write settings while it does.
#[cfg(windows)]
fn app_running() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::OpenMutexW;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let name: Vec<u16> = format!("Local\\{}SingleInstance", env!("PG_BRAND_NAME"))
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let handle = OpenMutexW(SYNCHRONIZE, 0, name.as_ptr());
        if handle.is_null() {
            return false;
        }
        CloseHandle(handle);
        true
    }
}

#[cfg(not(windows))]
fn app_running() -> bool {
    false
}

/// Change a few settings in `settings.json`. The app keeps its settings in
/// memory while it runs and writes them back on every change and on exit, so a
/// change is only accepted while it is closed.
fn set(request: &Value) -> Value {
    let dir = data_dir();
    if !dir.is_dir() {
        return failure(format!(
            "No Titanium Guard data folder at {}.",
            dir.display()
        ));
    }
    if app_running() {
        return failure(
            "Titanium Guard is open. Close it, then change the settings.".to_string(),
        );
    }
    let path = dir.join("settings.json");
    let (parsed, locked) = read_json(&path);
    if locked {
        return failure(
            "App lock is on, so the data is encrypted. Turn the lock off in Titanium Guard first."
                .to_string(),
        );
    }
    let Some(settings) = parsed else {
        return failure(format!(
            "{} could not be read as JSON. Start Titanium Guard once, then close it and try again.",
            path.display()
        ));
    };
    let Some(patch) = request.get("patch").and_then(Value::as_object) else {
        return failure("The change has no settings in it.".to_string());
    };
    let updated = match apply_patch(settings, patch) {
        Ok(updated) => updated,
        Err(message) => return failure(message),
    };
    let text = match serde_json::to_string_pretty(&updated) {
        Ok(text) => text,
        Err(e) => return failure(format!("Cannot build settings.json: {e}")),
    };
    // Write beside the real file and rename, so a broken write cannot leave
    // PowerGuard with half a settings file.
    let temp = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&temp, text) {
        return failure(format!("Cannot write settings.json: {e}"));
    }
    if let Err(e) = std::fs::rename(&temp, &path) {
        let _ = std::fs::remove_file(&temp);
        return failure(format!("Cannot replace settings.json: {e}"));
    }
    let mut reply = state();
    if let Some(object) = reply.as_object_mut() {
        object.insert("saved".to_string(), Value::Bool(true));
    }
    reply
}

/// Apply the keys the extension is allowed to change, and refuse every other
/// key so a mistake cannot rewrite a setting the app depends on.
fn apply_patch(
    settings: Value,
    patch: &serde_json::Map<String, Value>,
) -> Result<Value, String> {
    let mut settings = settings;
    if !settings.is_object() {
        return Err("settings.json does not hold a settings object.".to_string());
    }
    let index = settings
        .get("active_profile")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let per_profile = settings
        .get("per_profile")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    for (key, value) in patch {
        match key.as_str() {
            "warn" | "crit" => {
                let Some(number) = value.as_u64() else {
                    return Err(format!("{key} must be a whole number."));
                };
                let number = number.clamp(1, 100);
                profile_of(&mut settings, index)?.insert(key.clone(), json!(number));
            }
            "full" => {
                let Some(number) = value.as_u64() else {
                    return Err(format!("{key} must be a whole number."));
                };
                let number = number.clamp(1, 100);
                profile_of(&mut settings, index)?.insert(key.clone(), json!(number));
            }
            "warn_on" | "crit_on" | "full_on" => {
                let Some(flag) = value.as_bool() else {
                    return Err(format!("{key} must be true or false."));
                };
                profile_of(&mut settings, index)?.insert(key.clone(), json!(flag));
            }
            "notcharging_minutes" | "powerplan_level" | "update_every_minutes"
            | "popup_auto_close" => {
                let Some(number) = value.as_u64() else {
                    return Err(format!("{key} must be a whole number."));
                };
                let number = match key.as_str() {
                    "notcharging_minutes" => number.clamp(2, 120),
                    "powerplan_level" => number.clamp(1, 90),
                    "update_every_minutes" => number.clamp(30, 1440),
                    _ => number.min(600),
                };
                settings[key] = json!(number);
            }
            "fastdrain_mult" | "popup_scale" | "text_scale" | "popup_margin" => {
                let Some(number) = value.as_f64() else {
                    return Err(format!("{key} must be a number."));
                };
                let (low, high) = match key.as_str() {
                    "fastdrain_mult" => (1.1, 4.0),
                    "popup_margin" => (0.0, 120.0),
                    _ => (0.6, 2.0),
                };
                let number = number.clamp(low, high);
                settings[key] = json!(number);
                set_in_prefs(&mut settings, index, per_profile, key, json!(number));
            }
            "quiet_start" | "quiet_end" => {
                let Some(number) = value.as_u64() else {
                    return Err(format!("{key} must be a whole number."));
                };
                let hour = number.min(23);
                settings[key] = json!(hour);
                set_in_prefs(&mut settings, index, per_profile, key, json!(hour));
            }
            "quiet_on" | "plug_sound_on" | "unplug_sound_on" | "update_check_on" | "pulse"
            | "show_bar" | "show_percent" | "show_time_left" | "show_clock" => {
                let Some(flag) = value.as_bool() else {
                    return Err(format!("{key} must be true or false."));
                };
                settings[key] = json!(flag);
                set_in_prefs(&mut settings, index, per_profile, key, json!(flag));
            }
            // The rest are one copy in settings.json: the app reads them from
            // there whether or not a profile keeps its own alarm settings.
            "notcharging_on" | "fastdrain_on" | "powerplan_on" | "update_auto_apply"
            | "update_notify" | "update_alarm" | "silent_fix_updates" | "silent_fix_bugs"
            | "silent_fix_betas" | "silent_fix_dev" | "update_dev_beta" | "app_usage_on"
            | "app_guard_on" | "run_in_background" | "start_with_windows" | "start_hidden"
            | "home_on_open" | "low_perf" | "dyslexic_font" | "high_contrast" => {
                let Some(flag) = value.as_bool() else {
                    return Err(format!("{key} must be true or false."));
                };
                settings[key] = json!(flag);
            }
            "active_profile" => {
                let Some(number) = value.as_u64() else {
                    return Err("active_profile must be a whole number.".to_string());
                };
                let profiles = settings
                    .get("profiles")
                    .and_then(Value::as_array)
                    .ok_or_else(|| "settings.json has no profiles.".to_string())?;
                if number as usize >= profiles.len() {
                    return Err("That profile does not exist.".to_string());
                }
                if profiles[number as usize]
                    .get("locked")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    return Err(
                        "That profile needs the app-lock password, so choose it in Titanium Guard."
                            .to_string(),
                    );
                }
                if per_profile {
                    return Err(
                        "Each profile keeps its own alarm settings, so switch profiles in Titanium Guard."
                            .to_string(),
                    );
                }
                settings["active_profile"] = json!(number);
            }
            other => {
                return Err(format!(
                    "{other} is not a setting the extension can change. It can change levels, quiet hours, warnings, updates, the alert look, window switches, performance and text."
                ))
            }
        }
    }

    // The critical level stays below the warning level, the same as in the
    // app's own settings page. A switch of profile in the same change applies
    // to the profile that is now active.
    let index = settings
        .get("active_profile")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let profile = profile_of(&mut settings, index)?;
    let warn = profile
        .get("warn")
        .and_then(Value::as_u64)
        .unwrap_or(30)
        .clamp(1, 100);
    let crit = profile
        .get("crit")
        .and_then(Value::as_u64)
        .unwrap_or(15)
        .clamp(1, 100);
    let crit = if crit >= warn {
        warn.saturating_sub(1).max(1)
    } else {
        crit
    };
    profile.insert("warn".to_string(), json!(warn));
    profile.insert("crit".to_string(), json!(crit));
    Ok(settings)
}

/// The profile in use, as an object that can be changed.
fn profile_of(
    settings: &mut Value,
    index: usize,
) -> Result<&mut serde_json::Map<String, Value>, String> {
    let profiles = settings
        .get_mut("profiles")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "settings.json has no profiles.".to_string())?;
    if profiles.is_empty() {
        return Err("settings.json has no profiles.".to_string());
    }
    let index = index.min(profiles.len() - 1);
    profiles[index]
        .as_object_mut()
        .ok_or_else(|| "That profile is not an object.".to_string())
}

/// A profile that keeps its own alarm settings reads quiet hours and sounds
/// from `prefs`, not from the shared copy, so both are written.
fn set_in_prefs(
    settings: &mut Value,
    index: usize,
    per_profile: bool,
    key: &str,
    value: Value,
) {
    if !per_profile {
        return;
    }
    let Some(profiles) = settings.get_mut("profiles").and_then(Value::as_array_mut) else {
        return;
    };
    if profiles.is_empty() {
        return;
    }
    let index = index.min(profiles.len() - 1);
    if let Some(prefs) = profiles[index]
        .get_mut("prefs")
        .and_then(Value::as_object_mut)
    {
        // Only a key the profile already holds; adding another would give the
        // app a shape it does not write itself.
        if prefs.contains_key(key) {
            prefs.insert(key.to_string(), value);
        }
    }
}

/// Start the installed PowerGuard, for the popup's button.
fn open_app() -> Value {
    let exe = Path::new(&std::env::var("ProgramFiles").unwrap_or_default())
        .join("Titanium Apps")
        .join(env!("PG_BRAND_EXE"));
    if !exe.is_file() {
        return failure(format!(
            "Titanium Guard is not installed at {}.",
            exe.display()
        ));
    }
    match std::process::Command::new(&exe).spawn() {
        Ok(_) => json!({ "ok": true }),
        Err(e) => failure(format!("Cannot start Titanium Guard: {e}")),
    }
}

/// What Windows says about the battery right now.
struct Battery {
    percent: u8,
    plugged: bool,
    /// Seconds until empty, when Windows has an estimate.
    secs_left: Option<u32>,
}

#[cfg(windows)]
fn battery_status() -> Option<Battery> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut status) == 0 {
            return None;
        }
        // 255 means "unknown"; 0 or 1 is on battery or on mains.
        if status.BatteryLifePercent > 100 {
            return None;
        }
        let secs = status.BatteryLifeTime;
        Some(Battery {
            percent: status.BatteryLifePercent,
            plugged: status.ACLineStatus == 1,
            secs_left: if secs == 0 || secs == u32::MAX {
                None
            } else {
                Some(secs)
            },
        })
    }
}

#[cfg(not(windows))]
fn battery_status() -> Option<Battery> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_settings() -> Value {
        json!({
            "profiles": [{
                "name": "Home",
                "warn_on": true,
                "warn": 30,
                "crit_on": true,
                "crit": 15,
                "full_on": true,
                "full": 100,
                "prefs": {
                    "quiet_on": false,
                    "quiet_start": 23,
                    "quiet_end": 7,
                    "plug_sound_on": false,
                    "unplug_sound_on": false
                },
                "locked": false
            }],
            "active_profile": 0,
            "per_profile": false,
            "quiet_on": false,
            "quiet_start": 23,
            "quiet_end": 7,
            "plug_sound_on": true,
            "unplug_sound_on": false,
            "update_check_on": true,
            "update_repo": "shadow-srpc/Titanium",
            "reminders": []
        })
    }

    fn patch(pairs: &[(&str, Value)]) -> serde_json::Map<String, Value> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect()
    }

    #[test]
    fn a_critical_level_at_or_above_the_warning_level_moves_down() {
        let updated = apply_patch(
            sample_settings(),
            &patch(&[("warn", json!(40)), ("crit", json!(45))]),
        )
        .unwrap();
        assert_eq!(updated["profiles"][0]["warn"], json!(40));
        assert_eq!(updated["profiles"][0]["crit"], json!(39));
    }

    #[test]
    fn a_lower_warning_level_pushes_the_critical_level_down() {
        let updated = apply_patch(sample_settings(), &patch(&[("warn", json!(5))])).unwrap();
        assert_eq!(updated["profiles"][0]["warn"], json!(5));
        assert_eq!(updated["profiles"][0]["crit"], json!(4));
    }

    #[test]
    fn an_unknown_key_is_refused() {
        let error = apply_patch(
            sample_settings(),
            &patch(&[("not_a_setting", json!("secret"))]),
        )
        .unwrap_err();
        assert!(error.contains("not a setting"));
    }

    #[test]
    fn every_other_setting_is_kept() {
        let updated = apply_patch(
            sample_settings(),
            &patch(&[("quiet_on", json!(true)), ("plug_sound_on", json!(false))]),
        )
        .unwrap();
        assert_eq!(updated["quiet_on"], json!(true));
        assert_eq!(updated["plug_sound_on"], json!(false));
        assert_eq!(updated["update_repo"], json!("shadow-srpc/Titanium"));
        assert_eq!(updated["profiles"][0]["name"], json!("Home"));
        assert_eq!(updated["profiles"][0]["unplug_sound_on"], Value::Null);
    }

    #[test]
    fn a_profile_with_its_own_settings_gets_the_copy_too() {
        let mut settings = sample_settings();
        settings["per_profile"] = json!(true);
        let updated = apply_patch(
            settings,
            &patch(&[("quiet_on", json!(true)), ("quiet_start", json!(26))]),
        )
        .unwrap();
        assert_eq!(updated["quiet_on"], json!(true));
        assert_eq!(updated["quiet_start"], json!(23));
        assert_eq!(updated["profiles"][0]["prefs"]["quiet_on"], json!(true));
        assert_eq!(updated["profiles"][0]["prefs"]["quiet_start"], json!(23));
    }

    fn two_profiles() -> Value {
        let mut settings = sample_settings();
        settings["profiles"].as_array_mut().unwrap().push(json!({
            "name": "Work",
            "warn_on": true,
            "warn": 40,
            "crit_on": true,
            "crit": 20,
            "full_on": true,
            "full": 80,
            "prefs": {},
            "locked": false
        }));
        settings
    }

    #[test]
    fn a_profile_can_be_chosen() {
        let updated =
            apply_patch(two_profiles(), &patch(&[("active_profile", json!(1))])).unwrap();
        assert_eq!(updated["active_profile"], json!(1));
        assert_eq!(updated["profiles"][0]["name"], json!("Home"));
        assert_eq!(updated["profiles"][1]["name"], json!("Work"));
    }

    #[test]
    fn a_locked_profile_or_another_index_is_refused() {
        let mut settings = two_profiles();
        settings["profiles"][1]["locked"] = json!(true);
        let error = apply_patch(
            settings.clone(),
            &patch(&[("active_profile", json!(1))]),
        )
        .unwrap_err();
        assert!(error.contains("app-lock"));
        let error = apply_patch(
            settings,
            &patch(&[("active_profile", json!(7))]),
        )
        .unwrap_err();
        assert!(error.contains("does not exist"));
    }

    #[test]
    fn a_switch_waits_when_each_profile_keeps_its_own_settings() {
        let mut settings = two_profiles();
        settings["per_profile"] = json!(true);
        let error = apply_patch(
            settings,
            &patch(&[("active_profile", json!(1))]),
        )
        .unwrap_err();
        assert!(error.contains("Titanium Guard"));
    }

    #[test]
    fn a_settings_file_with_a_byte_order_mark_is_still_read() {
        let path = std::env::temp_dir().join(format!(
            "powerguard-host-test-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, "\u{feff}{\"a\":1}").unwrap();
        let (value, locked) = read_json(&path);
        let _ = std::fs::remove_file(&path);
        assert!(!locked);
        assert_eq!(value.unwrap()["a"], json!(1));
    }

    #[test]
    fn a_token_never_leaves_the_program_in_a_log_line() {
        let out = redact("auth: github_pat_ABC123 and ghp_xyz stay here");
        assert!(!out.contains("github_pat_"));
        assert!(!out.contains("ghp_"));
        assert!(out.contains("[hidden]"));
        // A token inside a longer word, or in quotes, goes too.
        let out = redact("header token=github_pat_ABC123, \"ghp_xyz\"");
        assert!(!out.contains("github_pat_"));
        assert!(!out.contains("ghp_"));
        assert!(out.contains("token=[hidden]"));
        assert!(out.contains("\"[hidden]\""));
        // A normal line comes through untouched.
        assert_eq!(redact("update: started"), "update: started");
    }

    #[test]
    fn a_new_switch_is_written_and_the_rest_is_kept() {
        let updated = apply_patch(
            sample_settings(),
            &patch(&[("app_guard_on", json!(true)), ("fastdrain_mult", json!(9.0))]),
        )
        .unwrap();
        assert_eq!(updated["app_guard_on"], json!(true));
        // The multiplier stops at the top of its range, as the app does.
        assert_eq!(updated["fastdrain_mult"], json!(4.0));
        assert_eq!(updated["update_repo"], json!("shadow-srpc/Titanium"));
    }

    #[test]
    fn a_bad_value_type_is_refused() {
        let error = apply_patch(sample_settings(), &patch(&[("warn", json!("30"))])).unwrap_err();
        assert!(error.contains("whole number"));
    }
}
