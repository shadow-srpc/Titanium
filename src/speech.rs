//! Shared Windows speech output for alerts and the text to speech tool.
//!
//! One speech process runs at a time. Starting a new passage stops the old one,
//! so a dismissed alarm cannot keep talking and two tools cannot talk over each
//! other. The text goes through a temporary UTF-8 file instead of the command
//! line or an environment variable, so punctuation, quotes and long passages
//! arrive intact. The exit status and error text are kept so the caller can
//! tell a finished reading from a stopped or failed one.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

const MAX_RATE: i32 = 10;
const MAX_VOLUME: u8 = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Finished,
    Stopped,
    Interrupted,
    Failed(String),
}

struct Active {
    id: u64,
    owner: String,
    child: Child,
    text_file: PathBuf,
    err_file: PathBuf,
}

/// One voice installed in Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Voice {
    pub name: String,
    pub culture: String,
}

static SPEAK_LOCK: Mutex<()> = Mutex::new(());
static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);
static RESULTS: Mutex<BTreeMap<String, Outcome>> = Mutex::new(BTreeMap::new());
static VOICES: Mutex<Option<Vec<Voice>>> = Mutex::new(None);
static VOICES_LOADING: AtomicBool = AtomicBool::new(false);
static BUILT_INS: Mutex<Option<Vec<BuiltInVoice>>> = Mutex::new(None);

/// A voice style that ships inside the app in `assets/voices`. It uses a
/// matching Windows voice with its own pace and pitch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BuiltInVoice {
    pub id: String,
    pub name: String,
    pub description: String,
    pub rate: i32,
    pub pitch: String,
    pub prefer: String,
}

/// The built-in voice styles from `assets/voices/*.json` in the payload.
pub(crate) fn built_in_voices() -> Vec<BuiltInVoice> {
    if let Ok(cache) = BUILT_INS.lock() {
        if let Some(list) = &*cache {
            return list.clone();
        }
    }
    let mut out: Vec<BuiltInVoice> = Vec::new();
    for (rel, bytes) in crate::payload::PAYLOAD {
        let lower = rel.to_ascii_lowercase();
        if !lower.starts_with("assets/voices/") || !lower.ends_with(".json") {
            continue;
        }
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) else {
            continue;
        };
        let Some(name) = value
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let id = value
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| name.to_lowercase().replace(' ', "-"));
        if out.iter().any(|v| v.id == id) {
            continue;
        }
        out.push(BuiltInVoice {
            id,
            name: name.to_string(),
            description: value
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string(),
            rate: value
                .get("rate")
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
                .clamp(-4, 4) as i32,
            pitch: value
                .get("pitch")
                .and_then(|v| v.as_str())
                .unwrap_or("0%")
                .trim()
                .to_string(),
            prefer: value
                .get("prefer")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string(),
        });
    }
    if let Ok(mut cache) = BUILT_INS.lock() {
        *cache = Some(out.clone());
    }
    out
}
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn hidden_powershell(script: &str) -> Command {
    let mut command = Command::new("powershell.exe");
    command.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        script,
    ]);
    command.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

fn load_voices() -> Vec<Voice> {
    let script = r#"$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
  $s.GetInstalledVoices() | Where-Object { $_.Enabled } | ForEach-Object {
    [Console]::Out.WriteLine($_.VoiceInfo.Name + '|' + $_.VoiceInfo.Culture.Name)
  }
} finally {
  if ($null -ne $s) { $s.Dispose() }
}"#;
    let output = match hidden_powershell(script)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    {
        Ok(out) => out,
        Err(_) => return Vec::new(),
    };
    let mut voices: Vec<Voice> = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (name, culture) = line.split_once('|').unwrap_or((line, ""));
        let name = name.trim();
        if name.is_empty() || voices.iter().any(|v| v.name == name) {
            continue;
        }
        voices.push(Voice {
            name: name.to_string(),
            culture: culture.trim().to_string(),
        });
    }
    voices
}

/// The voices found earlier, if the list has loaded.
pub(crate) fn cached_voices() -> Option<Vec<Voice>> {
    VOICES.lock().unwrap().clone()
}

/// Ask Windows for the installed voices on a background thread.
pub(crate) fn preload_voices() {
    if VOICES.lock().unwrap().is_some() || VOICES_LOADING.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(|| {
        let voices = load_voices();
        *VOICES.lock().unwrap() = Some(voices);
        VOICES_LOADING.store(false, Ordering::SeqCst);
    });
}

/// Forget the cached list and look again, after a voice is installed or removed.
pub(crate) fn refresh_voices() {
    *VOICES.lock().unwrap() = None;
    VOICES_LOADING.store(false, Ordering::SeqCst);
    preload_voices();
}

fn clamp_rate(rate: i32) -> i32 {
    rate.clamp(-MAX_RATE, MAX_RATE)
}

fn clamp_volume(volume: u8) -> u8 {
    volume.min(MAX_VOLUME)
}

fn clean_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\r' | '\n' => {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            '\t' => out.push(' '),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

fn record(owner: &str, outcome: Outcome) {
    if let Outcome::Failed(e) = &outcome {
        crate::debug_log(format!("speech: {e}"));
    }
    RESULTS.lock().unwrap().insert(owner.to_string(), outcome);
}

fn cleanup(active: &Active) {
    let _ = fs::remove_file(&active.text_file);
    let _ = fs::remove_file(&active.err_file);
}

fn stop_locked(slot: &mut Option<Active>, outcome: Outcome) {
    if let Some(mut active) = slot.take() {
        let _ = active.child.kill();
        let _ = active.child.wait();
        cleanup(&active);
        record(&active.owner, outcome);
    }
}

/// Reap a finished process and keep its result. Returns `None` while it runs.
fn reap_locked(slot: &mut Option<Active>) -> Option<(String, Outcome)> {
    let Some(mut active) = slot.take() else {
        return None;
    };
    let status = match active.child.try_wait() {
        Ok(Some(status)) => status,
        Ok(None) => {
            *slot = Some(active);
            return None;
        }
        Err(e) => {
            let owner = active.owner.clone();
            let outcome = Outcome::Failed(format!("Windows speech failed: {e}"));
            cleanup(&active);
            record(&owner, outcome.clone());
            return Some((owner, outcome));
        }
    };
    let owner = active.owner.clone();
    let err = fs::read_to_string(&active.err_file).unwrap_or_default();
    let outcome = if status.success() {
        Outcome::Finished
    } else if err.trim().is_empty() {
        Outcome::Failed(format!("Windows speech exited with {status}."))
    } else {
        Outcome::Failed(err.trim().to_string())
    };
    cleanup(&active);
    record(&owner, outcome.clone());
    Some((owner, outcome))
}

fn watch(id: u64) {
    loop {
        thread::sleep(Duration::from_millis(150));
        let mut slot = ACTIVE.lock().unwrap();
        let same = slot.as_ref().map_or(false, |a| a.id == id);
        if !same {
            break;
        }
        if reap_locked(&mut slot).is_some() {
            break;
        }
    }
}

/// Stop the current speech. With `owner`, stop only when that owner is speaking.
pub(crate) fn stop(owner: Option<&str>) {
    let _guard = SPEAK_LOCK.lock().unwrap();
    let mut slot = ACTIVE.lock().unwrap();
    let matches = slot
        .as_ref()
        .map_or(false, |a| owner.map_or(true, |o| a.owner == o));
    if matches {
        stop_locked(&mut slot, Outcome::Stopped);
    }
}

/// True while `owner` is speaking. A finished process is reaped here.
pub(crate) fn is_speaking(owner: &str) -> bool {
    let mut slot = ACTIVE.lock().unwrap();
    let same = slot.as_ref().map_or(false, |a| a.owner == owner);
    if !same {
        return false;
    }
    reap_locked(&mut slot).is_none()
}

/// Read `text` aloud. `owner` names the caller so an alert can stop its own
/// speech without stopping text to speech. `voice` is the Windows voice name
/// chosen in Settings, or empty to pick an English voice.
pub(crate) fn speak(
    text: &str,
    rate: i32,
    volume: u8,
    owner: &str,
    voice: &str,
) -> Result<(), String> {
    let text = clean_text(text);
    if text.is_empty() {
        return Err("There is no text to read.".to_string());
    }
    let _guard = SPEAK_LOCK.lock().unwrap();
    RESULTS.lock().unwrap().remove(owner);
    {
        let mut slot = ACTIVE.lock().unwrap();
        stop_locked(&mut slot, Outcome::Interrupted);
    }
    let preset = voice
        .trim()
        .strip_prefix("builtin:")
        .and_then(|id| {
            built_in_voices()
                .into_iter()
                .find(|v| v.id.eq_ignore_ascii_case(id.trim()))
        });
    let (voice_hint, effective_rate, pitch) = if let Some(preset) = preset {
        (
            preset.prefer,
            clamp_rate(rate + preset.rate),
            preset.pitch,
        )
    } else {
        (voice.trim().to_string(), clamp_rate(rate), String::new())
    };
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let stem = format!("powerguard-speech-{}-{id}", std::process::id());
    let text_file = std::env::temp_dir().join(format!("{stem}.txt"));
    let err_file = std::env::temp_dir().join(format!("{stem}.err"));
    fs::write(&text_file, text.as_bytes())
        .map_err(|e| format!("Could not prepare the speech text: {e}"))?;
    let err_handle = match File::create(&err_file) {
        Ok(file) => file,
        Err(e) => {
            let _ = fs::remove_file(&text_file);
            return Err(format!("Could not prepare the speech log: {e}"));
        }
    };
    let script = r#"$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
  $selected = $false
  $want = [string]$env:PG_SPEECH_VOICE
  if ($want.Length -gt 0) {
    $chosen = @($s.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Name -eq $want })
    if ($chosen.Count -eq 0) {
      $chosen = @($s.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Name -like "*$want*" })
    }
    if ($chosen.Count -gt 0) {
      $s.SelectVoice($chosen[0].VoiceInfo.Name)
      $selected = $true
    }
  }
  if (-not $selected) {
    $english = @($s.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.Name -like 'en-*' })
    $pick = @($english | Where-Object { $_.VoiceInfo.Name -like '*Zira*' })
    if ($pick.Count -eq 0) { $pick = $english }
    if ($pick.Count -gt 0) { $s.SelectVoice($pick[0].VoiceInfo.Name) }
  }
  $s.Rate = [int]$env:PG_SPEECH_RATE
  $s.Volume = [int]$env:PG_SPEECH_VOLUME
  $text = [System.IO.File]::ReadAllText($env:PG_SPEECH_FILE, [System.Text.Encoding]::UTF8)
  $text = [regex]::Replace($text, '(?i)\bthe\b(?=\s+[bcdfghjklmnpqrstvwxyz])', 'thuh')
  $pitch = [string]$env:PG_SPEECH_PITCH
  if ($pitch.Length -eq 0) { $pitch = '0%' }
  if ($pitch -eq '0%') {
    $s.Speak($text)
  } else {
    try {
      $escaped = [System.Security.SecurityElement]::Escape($text)
      $ssml = "<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='en-US'><prosody pitch='$pitch'>$escaped</prosody></speak>"
      $s.SpeakSsml($ssml)
    } catch {
      $s.Speak($text)
    }
  }
} finally {
  if ($null -ne $s) { $s.Dispose() }
}"#;
    let mut command = Command::new("powershell.exe");
    command.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        script,
    ]);
    command.env("PG_SPEECH_FILE", &text_file);
    command.env("PG_SPEECH_RATE", effective_rate.to_string());
    command.env("PG_SPEECH_VOLUME", clamp_volume(volume).to_string());
    command.env("PG_SPEECH_VOICE", &voice_hint);
    command.env("PG_SPEECH_PITCH", &pitch);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(err_handle));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let child = match command.spawn() {
        Ok(child) => child,
        Err(e) => {
            let _ = fs::remove_file(&text_file);
            let _ = fs::remove_file(&err_file);
            return Err(format!("Windows PowerShell could not start: {e}"));
        }
    };
    {
        let mut slot = ACTIVE.lock().unwrap();
        *slot = Some(Active {
            id,
            owner: owner.to_string(),
            child,
            text_file,
            err_file,
        });
    }
    thread::spawn(move || watch(id));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_text_keeps_punctuation_and_removes_controls() {
        assert_eq!(
            clean_text("  Hi, it's 50% - ok\r\nnext\tline\u{0007}  "),
            "Hi, it's 50% - ok\nnext line"
        );
    }

    #[test]
    fn speech_rate_and_volume_are_clamped() {
        assert_eq!(clamp_rate(-99), -10);
        assert_eq!(clamp_rate(99), 10);
        assert_eq!(clamp_volume(255), 100);
    }

    #[test]
    fn built_in_voices_load_from_the_assets_folder() {
        let list = built_in_voices();
        assert!(list.len() >= 10, "expected built-in voices, got {list:?}");
        assert!(list.iter().any(|v| v.id == "aurora"));
        assert!(list.iter().any(|v| v.id == "nova"));
        for voice in list {
            assert!(!voice.name.trim().is_empty());
            assert!((-4..=4).contains(&voice.rate));
        }
    }
}
