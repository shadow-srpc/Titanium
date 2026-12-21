//! Install and uninstall helpers shared by `installer.exe` and `uninstaller.exe`.
//!
//! The installer copies the core app and the uninstaller into
//! `C:\Program Files\<name>` (this is a 64-bit build, so Program Files rather
//! than Program Files (x86)), copies the artwork and a fonts folder there,
//! registers an Add/Remove Programs entry,
//! creates Start menu and desktop shortcuts, and optionally starts the app.
#![allow(dead_code)]

use eframe::egui;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicI8, Ordering};
use std::thread;
use std::time::Duration;

/// The install scope chosen in setup: 1 = this user only (no admin),
/// 0 = all users (Program Files), -1 = follow the running copy.
static SCOPE: AtomicI8 = AtomicI8::new(-1);

/// Choose where setup installs: per-user or all-users.
pub fn set_per_user(per_user: bool) {
    SCOPE.store(if per_user { 1 } else { 0 }, Ordering::Relaxed);
}

/// True when the current install target is the per-user folder.
pub fn is_per_user_install() -> bool {
    crate::brand::same_dir(&install_dir(), &crate::brand::user_install_dir())
}

fn hidden_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

/// Lock a machine-wide folder to SYSTEM, Administrators and read-only Users.
/// Normal accounts must never be able to replace a program that a SYSTEM
/// manager can start.
pub fn lock_down_folder(dir: &Path) {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let icacls = root.join("System32").join("icacls.exe");
    let takeown = root.join("System32").join("takeown.exe");
    // Reset first so stale explicit grants (including per-user Modify from older
    // builds) are removed and every file inherits a working ACL again.
    let reset_ok = hidden_command(&icacls)
        .arg(dir)
        .args(["/reset", "/T", "/C"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !reset_ok {
        // A previous lock could leave a file with an empty ACL. Take ownership
        // of the tree, then reset it so those files can be repaired.
        let _ = hidden_command(&takeown)
            .arg("/F")
            .arg(dir)
            .args(["/R", "/A", "/D", "Y"])
            .status();
        let _ = hidden_command(&icacls)
            .arg(dir)
            .args(["/reset", "/T", "/C"])
            .status();
    }
    // Lock the root only. Do not combine /inheritance:r with /T: icacls
    // removes the inherited ACEs from every file but does not add the new
    // grants to files, which leaves the files with an empty ACL and denies
    // access to everyone. With inheritance enabled, the root grants propagate
    // to the files and folders after the reset above.
    let _ = hidden_command(&icacls)
        .arg(dir)
        .args(["/inheritance:r", "/grant:r"])
        .arg("*S-1-5-18:(OI)(CI)F")
        .arg("*S-1-5-32-544:(OI)(CI)F")
        .arg("*S-1-5-32-545:(OI)(CI)RX")
        .status();
}

/// Protect the machine-wide manager folder. Standard accounts can read status
/// files but cannot add tasks, logs, scripts or update jobs there.
pub fn lock_down_machine_root() {
    let dir = crate::brand::machine_data_root();
    let _ = fs::create_dir_all(&dir);
    lock_down_folder(&dir);
}

/// Keep the old name as a safe alias for older call sites. It no longer grants
/// any account write access.
pub fn grant_user_write_access(dir: &Path) {
    if !is_per_user_install() {
        lock_down_folder(dir);
    }
}

/// The shield artwork baked into every exe.
pub fn icon() -> Option<egui::IconData> {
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

/// The shield as a texture, for the window header.
pub fn icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let icon = icon()?;
    let image =
        egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    Some(ctx.load_texture("powerguard-shield", image, egui::TextureOptions::LINEAR))
}

pub const APP_NAME: &str = crate::brand::NAME;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The setup and uninstall log. It is in the same logs folder as the app's
/// logs, so the setup buttons and the app's log folder open the same place.
pub fn setup_log_path() -> PathBuf {
    crate::brand::logs_dir().join("setup.log")
}

pub fn setup_log(line: impl AsRef<str>) {
    let path = setup_log_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        use std::io::Write;
        let _ = writeln!(file, "[{stamp}] {}", line.as_ref());
    }
}

/// Open the setup log in the default text viewer. Created first if it does not
/// exist yet, so the button always opens something useful.
pub fn open_setup_log() -> bool {
    let path = setup_log_path();
    if !path.is_file() {
        setup_log("log opened before any setup action");
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verb = wide("open");
        let file = wide(&path.to_string_lossy());
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        return result as isize > 32;
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

/// True when a program file contains this version string. The local files are
/// used when they match the installer; an older local file is replaced by the
/// current release from GitHub when the network is available.
fn binary_mentions_version(path: &Path, version: &str) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    let cont = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'-';
    let found = |needle: &[u8]| {
        !needle.is_empty()
            && bytes.windows(needle.len()).enumerate().any(|(i, w)| {
                if w != needle {
                    return false;
                }
                let before = i.checked_sub(1).and_then(|j| bytes.get(j)).copied();
                let after = bytes.get(i + needle.len()).copied();
                before.map_or(true, |b| !cont(b) || b == b'v' || b == b'V')
                    && after.map_or(true, |b| !cont(b))
            })
    };
    if found(version.as_bytes()) {
        return true;
    }
    let mut wide_needle = Vec::with_capacity(version.len() * 2);
    for unit in version.encode_utf16() {
        wide_needle.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
        .windows(wide_needle.len())
        .any(|w| w == wide_needle.as_slice())
}

fn uninstall_key() -> String {
    format!(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}",
        crate::brand::KEY
    )
}

/// The public repository the installer downloads the app from when it is run
/// on its own, without the app beside it.
const UPDATE_REPO: &str = crate::brand::REPO;

/// The install folder for the chosen scope, or the running copy's folder when
/// no scope was set.
pub fn install_dir() -> PathBuf {
    match SCOPE.load(Ordering::Relaxed) {
        1 => crate::brand::user_install_dir(),
        0 => crate::brand::machine_install_dir(),
        _ => crate::brand::install_dir(),
    }
}

fn system32_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(name)
}

fn system_task_query_present() -> bool {
    let out = Command::new(system32_tool("schtasks.exe"))
        .args([
            "/query",
            "/tn",
            &crate::brand::system_task_name(),
            "/xml",
        ])
        .output();
    match out {
        Ok(o) => o.status.success(),
        Err(_) => false,
    }
}

/// True when the restricted SYSTEM manager task may be registered. A standard
/// account may not be allowed to query the task, so the protected marker also
/// counts when deciding that the uninstaller needs administrator rights.
pub fn system_task_present() -> bool {
    system_task_query_present()
        || crate::brand::machine_data_root()
            .join("system-task.txt")
            .is_file()
}

/// True when removing the program needs administrator rights (the machine-wide
/// Program Files folder cannot be written by this account).
pub fn needs_admin_to_uninstall() -> bool {
    if is_admin() {
        return false;
    }
    if system_task_present() {
        return true;
    }
    let dir = install_dir();
    if !dir.exists() {
        return !crate::brand::same_dir(&dir, &crate::brand::user_install_dir());
    }
    let probe = dir.join(".powerguard-uninstall-test");
    if fs::write(&probe, b"x").is_err() {
        return true;
    }
    let _ = fs::remove_file(&probe);
    false
}

pub fn app_exe() -> PathBuf {
    crate::brand::installed_exe()
}

pub fn uninstaller_exe() -> PathBuf {
    install_dir().join("uninstaller.exe")
}

/// Artwork the app reads at runtime: an update can replace it here.
pub fn assets_dir() -> PathBuf {
    install_dir().join("assets")
}

/// Fonts the user (or an update) can add, remove or replace.
pub fn fonts_dir() -> PathBuf {
    install_dir().join("fonts")
}

/// Per-user settings and history, the same folder the app itself uses.
pub fn data_dir() -> PathBuf {
    crate::brand::data_dir()
}

pub fn start_menu_shortcut() -> PathBuf {
    crate::shell::start_menu_shortcut()
}

pub fn user_start_menu_shortcut() -> Option<PathBuf> {
    crate::shell::user_start_menu_shortcut()
}

pub fn desktop_shortcut() -> Option<PathBuf> {
    crate::shell::desktop_shortcut()
}

/// The Start menu shortcut for the current scope: the account's own folder for
/// a per-user install (no admin needed), the shared folder for all users.
pub fn target_start_menu_shortcut() -> Option<PathBuf> {
    if is_per_user_install() {
        user_start_menu_shortcut()
    } else {
        Some(start_menu_shortcut())
    }
}

/// True when this process is running with an elevated token (administrator).
pub fn is_admin() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = std::mem::zeroed();
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Ask Windows for administrator rights by restarting this exe through the
/// UAC prompt. Returns true when the elevated copy was started.
pub fn relaunch_elevated() -> bool {
    relaunch_elevated_args("")
}

/// The same, with extra command-line arguments for the elevated copy.
pub fn relaunch_elevated_args(extra: &str) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let params = wide(extra);
    let params_ptr = if extra.is_empty() {
        std::ptr::null()
    } else {
        params.as_ptr()
    };
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params_ptr,
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Run a console tool without flashing a window and return its stdout.
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let out = Command::new(program)
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn ignore(program: &str, args: &[&str]) {
    let _ = run(program, args);
}

/// Copy over a file that a just-killed process may still hold open.
fn copy_retrying(src: &Path, dest: &Path) -> Result<(), String> {
    let mut last = String::new();
    for _ in 0..15 {
        match fs::copy(src, dest) {
            Ok(_) => return Ok(()),
            Err(e) => {
                last = e.to_string();
                thread::sleep(Duration::from_millis(200));
            }
        }
    }
    Err(last)
}

/// Delete a file, giving Windows a moment to release it after taskkill.
fn remove_retrying(path: &Path) -> bool {
    for _ in 0..15 {
        if !path.exists() {
            return true;
        }
        let _ = fs::remove_file(path);
        if !path.exists() {
            return true;
        }
        thread::sleep(Duration::from_millis(200));
    }
    !path.exists()
}

/// Make Explorer reload exe and shortcut icons after files are replaced.
fn refresh_icons() {
    crate::shell::refresh_icons();
}

/// Create a Windows shell shortcut pointing at the app.
pub fn create_shortcut(lnk: &Path, target: &Path) -> Result<(), String> {
    crate::shell::create_shortcut(lnk, target)
}

fn reg_root() -> &'static str {
    if is_per_user_install() {
        "HKCU"
    } else {
        "HKLM"
    }
}

fn reg_add(name: &str, kind: &str, value: &str) -> Result<(), String> {
    run(
        "reg.exe",
        &[
            "add",
            &format!(r"{}\{}", reg_root(), uninstall_key()),
            "/v",
            name,
            "/t",
            kind,
            "/d",
            value,
            "/f",
            "/reg:64",
        ],
    )
    .map(|_| ())
}

fn register_uninstall_entry() -> Result<(), String> {
    let exe = app_exe();
    let uninstaller = uninstaller_exe();
    let size_kb = [exe.clone(), uninstaller.clone()]
        .iter()
        .filter_map(|p| fs::metadata(p).ok())
        .map(|m| m.len() / 1024)
        .sum::<u64>()
        .to_string();
    reg_add("DisplayName", "REG_SZ", APP_NAME)?;
    reg_add("DisplayVersion", "REG_SZ", VERSION)?;
    reg_add("Publisher", "REG_SZ", crate::brand::PUBLISHER)?;
    reg_add(
        "DisplayIcon",
        "REG_SZ",
        &format!("{},0", exe.display()),
    )?;
    reg_add("InstallLocation", "REG_SZ", &install_dir().display().to_string())?;
    reg_add(
        "UninstallString",
        "REG_SZ",
        &format!("\"{}\"", uninstaller.display()),
    )?;
    reg_add("NoModify", "REG_DWORD", "1")?;
    reg_add("NoRepair", "REG_DWORD", "1")?;
    reg_add("EstimatedSize", "REG_DWORD", &size_kb)?;
    Ok(())
}

/// Write the Settings > Apps entry for the suite at the current install
/// folder. Used by the installer and by the PowerGuard to Titanium migration.
pub fn register_suite_entry() -> Result<(), String> {
    register_uninstall_entry()
}

fn unregister_uninstall_entry() {
    // Remove both entries, so an install moved between the user and machine
    // folders leaves no stale Settings > Apps row behind.
    for root in ["HKCU", "HKLM"] {
        ignore(
            "reg.exe",
            &[
                "delete",
                &format!(r"{root}\{}", uninstall_key()),
                "/f",
                "/reg:64",
            ],
        );
    }
}

/// The browser extension's ID. It comes from the `key` in
/// `extension/manifest.json`, so the ID is the same on every PC and setup can
/// point the browser at this program before the extension is loaded.
pub const EXTENSION_ID: &str = "ihnaojhfmnnfklkkkoefpmfgngfkdhah";

/// The browser host's manifest name.
const HOST_NAME: &str = "com.powerguard.host";

/// Browser keys that hold the list of native hosts for this Windows account.
const BROWSER_KEYS: [&str; 4] = [
    r"Software\Google\Chrome\NativeMessagingHosts",
    r"Software\Microsoft\Edge\NativeMessagingHosts",
    r"Software\Chromium\NativeMessagingHosts",
    r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts",
];

/// `C:\Program Files\<name>\extension`, written from the payload.
pub fn extension_dir() -> PathBuf {
    install_dir().join("extension")
}

/// Where the browsers are told to find the host program.
fn host_manifest_path() -> PathBuf {
    crate::brand::data_root().join("extension").join(format!("{HOST_NAME}.json"))
}

/// The manifest a browser reads: which program answers, and which extension may
/// talk to it. The installed app is the host, so no separate program is needed.
pub fn host_manifest() -> String {
    serde_json::json!({
        "name": HOST_NAME,
        "description": "Titanium Guard battery and event data for the browser extension",
        "path": app_exe().display().to_string(),
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    })
    .to_string()
}

/// Point Chrome, Edge, Chromium and Brave at the installed app, for the account
/// that runs setup.
pub fn register_browser_extension() -> Result<(), String> {
    let path = host_manifest_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    fs::write(&path, host_manifest())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    let path_text = path.to_string_lossy().to_string();
    for root in BROWSER_KEYS {
        run(
            "reg.exe",
            &[
                "add",
                &format!(r"HKCU\{root}\{HOST_NAME}"),
                "/ve",
                "/t",
                "REG_SZ",
                "/d",
                &path_text,
                "/f",
            ],
        )?;
    }
    Ok(())
}

/// Put the current manifest back when a browser link is already there. Updates
/// never rewrite it, so a link from an older build can name a program that has
/// moved or an extension id that changed. A missing file means setup was not
/// asked for the link, so nothing is created here.
pub fn refresh_browser_link() -> bool {
    let path = host_manifest_path();
    let Ok(existing) = fs::read_to_string(&path) else {
        return false;
    };
    let wanted = host_manifest();
    if !link_is_stale(&existing, &wanted) {
        return false;
    }
    fs::write(&path, wanted).is_ok()
}

/// True when the file a browser reads differs from the manifest setup writes.
fn link_is_stale(existing: &str, wanted: &str) -> bool {
    existing.trim() != wanted.trim()
}

/// Forget the host for every browser and delete its manifest. Called when setup
/// is told to install the app without the extension, and by the uninstaller.
pub fn unregister_browser_extension() {
    for root in BROWSER_KEYS {
        ignore(
            "reg.exe",
            &[
                "delete",
                &format!(r"HKCU\{root}\{HOST_NAME}"),
                "/f",
            ],
        );
    }
    let _ = fs::remove_file(host_manifest_path());
}

/// Where the files to install come from: beside the installer when they are
/// shipped together, otherwise the latest GitHub release.
pub struct Sources {
    pub app: PathBuf,
    pub uninstaller: PathBuf,
    pub manager: Option<PathBuf>,
    pub notes: Option<PathBuf>,
    pub calculator: Option<PathBuf>,
    pub player: Option<PathBuf>,
    pub photos: Option<PathBuf>,
    pub pack: Option<PathBuf>,
}

/// Extra suite apps the installer was asked to fetch.
#[derive(Clone, Copy, Default)]
pub struct ExtraApps {
    pub notes: bool,
    pub calculator: bool,
    pub player: bool,
    pub photos: bool,
    pub pack: bool,
}

pub fn resolve_sources(
    source_dir: &Path,
    extras: ExtraApps,
    progress: &mut dyn FnMut(f32, String),
) -> Result<Sources, String> {
    // Accept whichever name the app was shipped under: the installed name, the
    // downloadable `PowerGuard.exe`, or the old lower-case one.
    let local_app = [
        crate::brand::EXE.to_string(),
        crate::brand::APP_NAME_EXE.to_string(),
        "powerguard.exe".to_string(),
    ]
    .iter()
    .map(|name| source_dir.join(name))
    .find(|path| path.exists())
    .unwrap_or_else(|| source_dir.join(crate::brand::EXE));
    let local_name = local_app
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| crate::brand::EXE.to_string());
    let app = if local_app.exists() {
        if binary_mentions_version(&local_app, VERSION) {
            progress(0.03, format!("Using {} from this folder", local_name));
            setup_log(format!("using local app {}", local_app.display()));
            local_app
        } else {
            progress(
                0.04,
                format!(
                    "{} in this folder is not version {}, asking GitHub for the current release",
                    local_app
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| crate::brand::EXE.to_string()),
                    VERSION
                ),
            );
            setup_log(format!(
                "local app {} is not version {}, trying GitHub",
                local_app.display(),
                VERSION
            ));
            match download_core(progress) {
                Ok(downloaded) => downloaded,
                Err(e) => {
                    progress(
                        0.05,
                        format!("Could not download version {VERSION}: {e}. Using {local_name} from this folder"),
                    );
                    setup_log(format!("download of current app failed: {e}; using local {}", local_app.display()));
                    local_app
                }
            }
        }
    } else {
        progress(
            0.05,
            format!(
                "{} is not next to the installer, asking GitHub",
                crate::brand::EXE
            ),
        );
        download_core(progress)?
    };

    // Both the uninstaller and the installer are optional beside the setup
    // program. Look for PowerGuard Uninstaller, Uninstaller, PowerGuard
    // Installer or Installer under any usual name.
    let local_uninstaller = [
        "uninstaller.exe",
        "Uninstaller.exe",
        crate::brand::UNINSTALLER_NAME,
        "installer.exe",
        "Installer.exe",
        crate::brand::INSTALLER_NAME,
    ]
    .iter()
    .map(|name| source_dir.join(name))
    .find(|path| path.exists());
    let uninstaller = if let Some(local_uninstaller) = local_uninstaller
        .filter(|path| binary_mentions_version(path, VERSION))
    {
        progress(
            0.33,
            format!(
                "Using {} from this folder",
                local_uninstaller
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "uninstaller.exe".to_string())
            ),
        );
        setup_log(format!("using local uninstaller {}", local_uninstaller.display()));
        local_uninstaller
    } else {
        // No current uninstaller shipped along: the installed copy of this
        // installer recognises its own filename and behaves as the uninstaller.
        let me = std::env::current_exe().map_err(|e| format!("cannot find my own path: {e}"))?;
        progress(
            0.34,
            "No current uninstaller is next to the installer, so this installer will serve as the uninstaller"
                .to_string(),
        );
        setup_log("no current uninstaller beside installer; using installer itself as uninstaller.exe");
        me
    };
    let manager = resolve_extra(
        source_dir,
        &["Titanium.exe", "titanium.exe"],
        "Titanium.exe",
        0.36,
        progress,
    )?;
    let notes = if extras.notes {
        Some(resolve_extra(
            source_dir,
            &["TitaniumNotes.exe", "Titanium Notes.exe", "titaniumnotes.exe"],
            "TitaniumNotes.exe",
            0.37,
            progress,
        )?)
    } else {
        None
    };
    let calculator = if extras.calculator {
        Some(resolve_extra(
            source_dir,
            &[
                "TitaniumCalculator.exe",
                "Titanium Calculator.exe",
                "titaniumcalculator.exe",
            ],
            "TitaniumCalculator.exe",
            0.38,
            progress,
        )?)
    } else {
        None
    };
    let player = if extras.player {
        Some(resolve_extra(
            source_dir,
            &[
                "TitaniumPlayer.exe",
                "Titanium Player.exe",
                "titaniumplayer.exe",
            ],
            "TitaniumPlayer.exe",
            0.39,
            progress,
        )?)
    } else {
        None
    };
    let photos = if extras.photos {
        Some(resolve_extra(
            source_dir,
            &["TitaniumPhotos.exe", "Titanium Photos.exe", "titaniumphotos.exe"],
            "TitaniumPhotos.exe",
            0.40,
            progress,
        )?)
    } else {
        None
    };
    let pack = if extras.pack {
        Some(resolve_extra(
            source_dir,
            &["TitaniumPack.exe", "Titanium Pack.exe", "titaniumpack.exe"],
            "TitaniumPack.exe",
            0.41,
            progress,
        )?)
    } else {
        None
    };
    Ok(Sources {
        app,
        uninstaller,
        manager: Some(manager),
        notes,
        calculator,
        player,
        photos,
        pack,
    })
}

/// Find an extra app beside the installer, or download it from the latest
/// release when it is not there.
fn resolve_extra(
    source_dir: &Path,
    local_names: &[&str],
    asset_names: &str,
    at: f32,
    progress: &mut dyn FnMut(f32, String),
) -> Result<PathBuf, String> {
    let local = local_names
        .iter()
        .map(|name| source_dir.join(name))
        .find(|path| path.is_file());
    if let Some(local) = local {
        if binary_mentions_version(&local, VERSION) {
            progress(
                at,
                format!(
                    "Using {} from this folder",
                    local
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| asset_names.to_string())
                ),
            );
            setup_log(format!("using local {asset_names}: {}", local.display()));
            return Ok(local);
        }
        progress(
            at,
            format!("{asset_names} in this folder is not version {VERSION}, asking GitHub"),
        );
        setup_log(format!(
            "local {asset_names} is not version {VERSION}, trying GitHub: {}",
            local.display()
        ));
        return match download_named_asset(&[asset_names], asset_names, progress) {
            Ok(downloaded) => Ok(downloaded),
            Err(e) => {
                progress(
                    at,
                    format!("Could not download {asset_names}: {e}. Using the local copy"),
                );
                setup_log(format!("download of {asset_names} failed: {e}; using local {}", local.display()));
                Ok(local)
            }
        };
    }
    progress(at, format!("{asset_names} is not next to the installer, asking GitHub"));
    download_named_asset(&[asset_names], asset_names, progress)
}

/// Download one named `.exe` asset from the latest release into the temp folder.
/// This reads the public github.com release pages only, not the API.
fn download_named_asset(
    names: &[&str],
    save_as: &str,
    progress: &mut dyn FnMut(f32, String),
) -> Result<PathBuf, String> {
    let ua = format!("{}-setup", crate::brand::NAME);
    let token = std::env::var("GITHUB_TOKEN").ok();
    let tag = crate::github_public::latest_tag(UPDATE_REPO, &ua, token.as_deref())
        .map_err(|e| format!("{e} ({UPDATE_REPO})"))?;
    let release = crate::github_public::release_for_tag(UPDATE_REPO, &tag, &ua, token.as_deref())?;
    let asset = release
        .assets
        .iter()
        .find(|a| {
            names
                .iter()
                .any(|w| crate::github_public::same_asset(&a.name, w))
        })
        .ok_or_else(|| format!("release {tag} has no {save_as}"))?;
    let dest = std::env::temp_dir().join(format!(
        "{}-{}-{}",
        crate::brand::slug(),
        save_as.trim_end_matches(".exe"),
        tag.trim_start_matches(['v', 'V'])
    ));
    download_asset(&asset.url, &dest, progress)?;
    let size = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    if size < 100_000 || !fs::read(&dest).map(|b| b.starts_with(b"MZ")).unwrap_or(false) {
        let _ = fs::remove_file(&dest);
        return Err(format!("the downloaded {save_as} is not a program"));
    }
    Ok(dest)
}

/// True when a tag names a beta or release candidate. The installer only
/// installs normal releases, so a missed pre-release tick cannot leak a beta.
fn is_beta_tag(tag: &str) -> bool {
    tag.trim_start_matches(['v', 'V']).contains('-')
}

/// Download the latest release's app exe into the temp folder.
/// True when a release file name can be the app itself. Installer, updater
/// and old compact assets are never used as the app.
fn is_fallback_app_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".exe")
        && !lower.contains("install")
        && !lower.contains("update")
        && !lower.contains("rollback")
        && !lower.contains("compact")
        && !lower.contains("notes")
        && !lower.contains("calculator")
        && !lower.contains("player")
        && !lower.contains("photos")
        && lower != "titanium.exe"
}

fn download_core(progress: &mut dyn FnMut(f32, String)) -> Result<PathBuf, String> {
    let ua = format!("{}-setup", crate::brand::NAME);
    let token = std::env::var("GITHUB_TOKEN").ok();
    progress(0.06, "Asking GitHub for the latest release".to_string());
    let tag = crate::github_public::latest_tag(UPDATE_REPO, &ua, token.as_deref())
        .map_err(|e| format!("{e} ({UPDATE_REPO})"))?;
    if is_beta_tag(&tag) {
        return Err(format!(
            "The latest release, {tag}, is a beta. Publish a normal release before using the installer."
        ));
    }
    let release = crate::github_public::release_for_tag(UPDATE_REPO, &tag, &ua, token.as_deref())?;
    let assets = &release.assets;
    let named = |name: &str| {
        assets
            .iter()
            .find(|a| crate::github_public::same_asset(&a.name, name))
    };
    let asset = named(crate::brand::EXE)
        .or_else(|| named(crate::brand::APP_NAME_EXE))
        .or_else(|| named("powerguard.exe"))
        .or_else(|| {
            assets
                .iter()
                .find(|a| is_fallback_app_asset(&a.name))
        })
        .ok_or_else(|| format!("release {tag} has no {}", crate::brand::EXE))?;
    let dest = std::env::temp_dir().join(format!(
        "{}-{}.exe",
        crate::brand::slug(),
        tag.trim_start_matches(['v', 'V'])
    ));
    progress(0.10, format!("Downloading {} {tag}", crate::brand::NAME));
    download_asset(&asset.url, &dest, progress)?;
    let size = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    if size < 1_000_000 {
        let _ = fs::remove_file(&dest);
        return Err(format!("the downloaded file is not a program ({size} bytes)"));
    }
    progress(0.30, format!("Downloaded {} {tag}", crate::brand::NAME));
    Ok(dest)
}

fn download_asset(
    url: &str,
    dest: &Path,
    progress: &mut dyn FnMut(f32, String),
) -> Result<(), String> {
    use std::io::{Read, Write};
    let resp = ureq::get(url)
        .set("User-Agent", &format!("{}-setup", crate::brand::NAME))
        // The public asset links redirect to the file; ureq follows them.
        .set("Accept", "application/octet-stream")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(c, _) => format!("GitHub returned HTTP {c}."),
            ureq::Error::Transport(t) => format!("Network error: {t}"),
        })?;
    let total: u64 = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let mut reader = resp.into_reader();
    let mut file = fs::File::create(dest)
        .map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut done: u64 = 0;
    let mut reported: u64 = 0;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("transfer interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
        done += n as u64;
        // One update per 512 KB keeps the window responsive without flooding it.
        if total > 0 && done - reported >= 512 * 1024 {
            reported = done;
            progress(
                0.10 + 0.20 * (done as f32 / total as f32),
                format!("Downloaded {} KB of {} KB", done / 1024, total / 1024),
            );
        }
    }
    Ok(())
}

pub struct InstallOptions {
    pub desktop_shortcut: bool,
    pub start_menu_shortcut: bool,
    pub launch_after: bool,
    /// Point the browsers at this app, so the extension talks to it. The
    /// extension files are in the payload either way.
    pub browser_extension: bool,
    /// Copy the Titanium app manager (Titanium.exe) into the suite root.
    pub install_manager: bool,
    /// Copy Titanium Notes into its own folder in the suite. Off by default,
    /// so an upgrade from PowerGuard installs the suite but not Notes.
    pub install_notes: bool,
    pub install_calculator: bool,
    pub install_player: bool,
    pub install_photos: bool,
    pub install_pack: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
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
        }
    }
}

/// Copy only the browser extension, for the choice that installs the browser
/// part and leaves the app for later. There is no program to answer the
/// browsers, so no browser link is made; the files wait in the same folder a
/// later app install uses, and an existing link is left alone.
pub fn install_extension_only(progress: &mut dyn FnMut(f32, String)) -> Result<(), String> {
    progress(0.10, "Checking the extension files".to_string());
    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    progress(0.40, format!("Created {}", dir.display()));

    // An old link points at a program that may not be there any more, so it is
    // cleared only when PowerGuard itself is missing.
    if !app_exe().is_file() {
        unregister_browser_extension();
        progress(
            0.70,
            "Cleared an old browser link, since there is no program to answer it".to_string(),
        );
    }

    let written = crate::payload::write_prefix(&dir, "extension/")?;
    progress(
        0.90,
        format!(
            "Copied {written} extension files to {}",
            extension_dir().display()
        ),
    );
    progress(1.0, "Installed the browser extension".to_string());
    Ok(())
}

/// The steps an extension-only install performs, for
/// `PowerGuard Installer.exe --plan-extension`.
pub fn plan_extension() -> Vec<String> {
    vec![
        format!("Install folder: {}", install_dir().display()),
        format!(
            "Copy {} browser extension files into {}",
            crate::payload::prefix_count("extension/"),
            extension_dir().display()
        ),
        "Write no program, no shortcuts, no Settings > Apps entry and no browser link".to_string(),
        format!(
            "Load the extension from {} in chrome://extensions (Developer mode, Load unpacked)",
            extension_dir().display()
        ),
        "Leave an existing browser link and an installed program alone".to_string(),
    ]
}

/// The steps an install performs, for `PowerGuard Installer.exe --plan`.
pub fn plan(opts: &InstallOptions) -> Vec<String> {
    let dir = install_dir();
    let mut lines = vec![
        format!("Install folder: {}", dir.display()),
        format!(
            "Copy {} -> {} (downloaded from GitHub when it is not next to the installer)",
            crate::brand::EXE,
            app_exe().display()
        ),
        format!(
            "Copy uninstaller.exe -> {} (or use this installer as the uninstaller)",
            uninstaller_exe().display()
        ),
        format!(
            "Mirror {} payload files into {} (assets/, fonts/ and anything beside them)",
            crate::payload::file_count(),
            dir.display()
        ),
        format!(
            "Add/Remove Programs entry: {}\\{}",
            reg_root(),
            uninstall_key()
        ),
        if is_per_user_install() {
            format!(
                "Install for this user only (no administrator rights): {}",
                dir.display()
            )
        } else {
            format!("Allow the installing user to replace files in {}", dir.display())
        },
    ];
    if opts.browser_extension {
        lines.push(format!(
            "Connect Chrome, Edge, Chromium and Brave to {} (extension {})",
            app_exe().display(),
            EXTENSION_ID
        ));
        lines.push(format!(
            "Load the extension from {} in chrome://extensions",
            extension_dir().display()
        ));
    } else {
        lines.push(format!(
            "Leave the browser extension unconnected (its files still go to {})",
            extension_dir().display()
        ));
    }
    if opts.start_menu_shortcut {
        if let Some(lnk) = target_start_menu_shortcut() {
            lines.push(format!("Start menu shortcut: {}", lnk.display()));
        }
    }
    if opts.desktop_shortcut {
        if let Some(lnk) = desktop_shortcut() {
            lines.push(format!("Desktop shortcut: {}", lnk.display()));
        }
    }
    if opts.install_manager {
        lines.push(format!(
            "Copy Titanium.exe -> {} (download from GitHub when it is not next to the installer)",
            dir.join(crate::brand::MANAGER_EXE).display()
        ));
    }
    for (wanted, name, folder, exe) in [
        (opts.install_notes, "Titanium Notes", crate::brand::NOTES_DIR, crate::brand::NOTES_EXE),
        (
            opts.install_calculator,
            "Titanium Calculator",
            crate::brand::CALCULATOR_DIR,
            crate::brand::CALCULATOR_EXE,
        ),
        (opts.install_player, "Titanium Player", crate::brand::PLAYER_DIR, crate::brand::PLAYER_EXE),
        (opts.install_photos, "Titanium Photos", crate::brand::PHOTOS_DIR, crate::brand::PHOTOS_EXE),
        (opts.install_pack, "Titanium Pack", crate::brand::PACK_DIR, crate::brand::PACK_EXE),
    ] {
        if wanted {
            lines.push(format!(
                "Copy {name} -> {} (download from GitHub when it is not next to the installer)",
                dir.join(folder).join(exe).display()
            ));
        }
    }
    if opts.launch_after {
        lines.push(format!("Start {} after installing", app_exe().display()));
    }
    lines
}

/// Copy a helper such as rollback.exe when it sits beside the setup program or
/// the app. Both helpers are optional, so a missing one is not an error.
fn copy_optional_helper(app_src: &Path, uninstaller_src: &Path, dir: &Path, name: &str) {
    let candidates = [
        app_src.parent().map(|p| p.join(name)),
        uninstaller_src.parent().map(|p| p.join(name)),
    ];
    if let Some(src) = candidates.into_iter().flatten().find(|p| p.is_file()) {
        match copy_retrying(&src, &dir.join(name)) {
            Ok(()) => setup_log(format!("copied {name} from {}", src.display())),
            Err(e) => setup_log(format!("could not copy {name} from {}: {e}", src.display())),
        }
    } else {
        setup_log(format!("{name} was not beside the installer or app; it can be restored by the updater"));
    }
}

/// Recreate the code-side `payload/` folder in the install folder: every file
/// the build embedded, with its sub-folders, plus the `assets/` and `fonts/`
/// folders the app expects even when they hold nothing of their own.
fn install_payload() -> Result<(), String> {
    let dir = install_dir();
    crate::payload::write_all(&dir)?;
    let _ = crate::payload::write_record(&crate::brand::data_dir().join(crate::payload::RECORD_NAME));
    for folder in ["assets", "fonts"] {
        let path = dir.join(folder);
        fs::create_dir_all(&path)
            .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Copy the app and uninstaller into Program Files and register everything.
/// `progress` receives the fraction done (0.0 to 1.0) and a description of the
/// step that just finished, so the installer can show a percentage.
/// Copy one optional suite app into its named folder inside the suite.
fn install_app_to_folder(
    dir: &Path,
    src: Option<&Path>,
    app_dir: &str,
    exe: &str,
    label: &str,
    at: f32,
    progress: &mut dyn FnMut(f32, String),
) -> Result<(), String> {
    let src = src.ok_or_else(|| format!("{label} is missing"))?;
    let folder = dir.join(app_dir);
    fs::create_dir_all(&folder).map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
    copy_retrying(src, &folder.join(exe))
        .map_err(|e| format!("cannot copy {label} into {}: {e}", folder.display()))?;
    progress(at, format!("Copied {label}"));
    Ok(())
}

/// Shortcuts for one suite app, beside Guard's own shortcuts.
fn create_app_shortcuts(app: &str, exe: &Path, opts: &InstallOptions) -> Result<(), String> {
    if opts.start_menu_shortcut {
        if let Some(guard_lnk) = target_start_menu_shortcut() {
            if let Some(parent) = guard_lnk.parent() {
                create_shortcut(&parent.join(format!("{app}.lnk")), exe)?;
            }
        }
    }
    if opts.desktop_shortcut {
        if let Some(guard_lnk) = desktop_shortcut() {
            if let Some(parent) = guard_lnk.parent() {
                create_shortcut(&parent.join(format!("{app}.lnk")), exe)?;
            }
        }
    }
    Ok(())
}

/// Remove shortcuts for one suite app.
fn remove_app_shortcuts(app: &str) {
    if let Some(guard_lnk) = target_start_menu_shortcut() {
        if let Some(parent) = guard_lnk.parent() {
            let _ = fs::remove_file(parent.join(format!("{app}.lnk")));
        }
    }
    if let Some(guard_lnk) = desktop_shortcut() {
        if let Some(parent) = guard_lnk.parent() {
            let _ = fs::remove_file(parent.join(format!("{app}.lnk")));
        }
    }
}

pub fn install(
    app_src: &Path,
    uninstaller_src: &Path,
    opts: &InstallOptions,
    progress: &mut dyn FnMut(f32, String),
) -> Result<(), String> {
    install_with_sources(
        app_src,
        uninstaller_src,
        None,
        None,
        None,
        None,
        None,
        None,
        opts,
        progress,
    )
}

/// The real install, with optional extra app sources.
pub fn install_with_sources(
    app_src: &Path,
    uninstaller_src: &Path,
    manager_src: Option<&Path>,
    notes_src: Option<&Path>,
    calculator_src: Option<&Path>,
    player_src: Option<&Path>,
    photos_src: Option<&Path>,
    pack_src: Option<&Path>,
    opts: &InstallOptions,
    progress: &mut dyn FnMut(f32, String),
) -> Result<(), String> {
    progress(0.35, "Checking the files to install".to_string());
    setup_log(format!(
        "install started: {} {} for {} -> {}",
        APP_NAME,
        VERSION,
        if is_per_user_install() { "this user" } else { "all users" },
        install_dir().display()
    ));
    for (path, name) in [(app_src, crate::brand::EXE), (uninstaller_src, "uninstaller.exe")] {
        if !path.exists() {
            let message = format!("{name} is missing ({})", path.display());
            setup_log(format!("install failed: {message}"));
            return Err(message);
        }
    }

    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    progress(0.40, format!("Created {}", dir.display()));

    // An older copy may be running and holding the exe open.
    ignore("taskkill.exe", &["/IM", crate::brand::EXE, "/F"]);
    progress(0.46, "Closed any running copy".to_string());

    copy_retrying(app_src, &app_exe()).map_err(|e| {
        format!(
            "cannot copy {} into {}: {e}",
            crate::brand::EXE,
            dir.display()
        )
    })?;
    progress(0.60, format!("Copied {}", crate::brand::EXE));

    copy_retrying(uninstaller_src, &uninstaller_exe())
        .map_err(|e| format!("cannot copy uninstaller.exe into {}: {e}", dir.display()))?;
    progress(0.70, "Copied uninstaller.exe".to_string());

    if opts.install_manager {
        let src = manager_src.ok_or("the Titanium app manager is missing")?;
        copy_retrying(src, &dir.join(crate::brand::MANAGER_EXE))
            .map_err(|e| format!("cannot copy Titanium.exe into {}: {e}", dir.display()))?;
        progress(0.72, "Copied Titanium.exe".to_string());
    }
    if opts.install_notes {
        install_app_to_folder(
            &dir,
            notes_src,
            crate::brand::NOTES_DIR,
            crate::brand::NOTES_EXE,
            "Titanium Notes",
            0.73,
            progress,
        )?;
    }
    if opts.install_calculator {
        install_app_to_folder(
            &dir,
            calculator_src,
            crate::brand::CALCULATOR_DIR,
            crate::brand::CALCULATOR_EXE,
            "Titanium Calculator",
            0.735,
            progress,
        )?;
    }
    if opts.install_player {
        install_app_to_folder(
            &dir,
            player_src,
            crate::brand::PLAYER_DIR,
            crate::brand::PLAYER_EXE,
            "Titanium Player",
            0.74,
            progress,
        )?;
    }
    if opts.install_photos {
        install_app_to_folder(
            &dir,
            photos_src,
            crate::brand::PHOTOS_DIR,
            crate::brand::PHOTOS_EXE,
            "Titanium Photos",
            0.745,
            progress,
        )?;
    }
    if opts.install_pack {
        install_app_to_folder(
            &dir,
            pack_src,
            crate::brand::PACK_DIR,
            crate::brand::PACK_EXE,
            "Titanium Pack",
            0.748,
            progress,
        )?;
    }

    copy_optional_helper(app_src, uninstaller_src, &dir, "updater.exe");
    copy_optional_helper(app_src, uninstaller_src, &dir, "rollback.exe");
    copy_optional_helper(app_src, uninstaller_src, &dir, crate::brand::MANAGER_EXE);

    install_payload()?;
    progress(
        0.74,
        format!("Copied {} payload files", crate::payload::file_count()),
    );

    // A machine-wide install belongs to SYSTEM and Administrators only.
    // Normal accounts keep read access, so they cannot replace an executable
    // that the SYSTEM manager may start.
    if !is_per_user_install() {
        lock_down_folder(&dir);
        lock_down_machine_root();
        progress(0.78, "Locked the install folder to administrators".to_string());
    }

    if opts.browser_extension {
        match register_browser_extension() {
            Ok(()) => progress(0.80, "Connected the browser extension".to_string()),
            Err(e) => progress(
                0.80,
                format!("The browser extension could not be connected: {e}"),
            ),
        }
    } else {
        unregister_browser_extension();
        progress(0.80, "Left the browser extension unconnected".to_string());
    }

    register_uninstall_entry()?;

    progress(0.85, "Registered in Settings > Apps".to_string());

    if opts.start_menu_shortcut {
        if let Some(lnk) = target_start_menu_shortcut() {
            create_shortcut(&lnk, &app_exe())?;
            progress(0.90, "Added the Start menu shortcut".to_string());
        }
    }
    if opts.desktop_shortcut {
        if let Some(lnk) = desktop_shortcut() {
            create_shortcut(&lnk, &app_exe())?;
            progress(0.95, "Added the desktop shortcut".to_string());
        }
    }
    if opts.install_manager {
        let manager = dir.join(crate::brand::MANAGER_EXE);
        create_app_shortcuts("Titanium", &manager, opts)?;
    }
    for (wanted, name, folder, exe) in [
        (opts.install_notes, "Titanium Notes", crate::brand::NOTES_DIR, crate::brand::NOTES_EXE),
        (
            opts.install_calculator,
            "Titanium Calculator",
            crate::brand::CALCULATOR_DIR,
            crate::brand::CALCULATOR_EXE,
        ),
        (opts.install_player, "Titanium Player", crate::brand::PLAYER_DIR, crate::brand::PLAYER_EXE),
        (opts.install_photos, "Titanium Photos", crate::brand::PHOTOS_DIR, crate::brand::PHOTOS_EXE),
        (opts.install_pack, "Titanium Pack", crate::brand::PACK_DIR, crate::brand::PACK_EXE),
    ] {
        if wanted {
            let path = dir.join(folder).join(exe);
            create_app_shortcuts(folder, &path, opts)?;
            progress(0.96, format!("Added the {name} shortcuts"));
        }
    }

    refresh_icons();
    progress(0.97, "Refreshed the Windows icons".to_string());

    if opts.launch_after {
        let _ = Command::new(app_exe()).spawn();
        progress(0.99, format!("Started {}", crate::brand::NAME));
    }
    setup_log(format!(
        "install finished: {} {} in {}",
        APP_NAME,
        VERSION,
        dir.display()
    ));
    progress(1.0, "Installed".to_string());
    Ok(())
}

/// Install the running program into the install folder, the way the setup
/// program does, without needing a separate installer. Used when a copy was
/// downloaded to Downloads or the desktop and should live in
/// `C:\Program Files\<name>` so updates, shortcuts and the uninstaller all
/// point at the same place.
///
/// Nothing is deleted: this process's own file is open, so it is copied, and
/// the downloaded copy stays where it was. Returns true when `uninstaller.exe`
/// is in place afterwards.
pub fn install_self(
    opts: &InstallOptions,
    progress: &mut dyn FnMut(f32, String),
) -> Result<bool, String> {
    let me = std::env::current_exe().map_err(|e| format!("cannot find my own path: {e}"))?;
    let dir = install_dir();
    if crate::brand::same_dir(me.parent().unwrap_or(Path::new(".")), &dir) {
        progress(1.0, "Already running from the install folder".to_string());
        return Ok(uninstaller_exe().is_file());
    }
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    progress(0.20, format!("Created {}", dir.display()));

    // The uninstaller ships beside the setup program. A downloaded app has no
    // uninstaller of its own, so whatever is already installed is kept and the
    // app's update check restores a missing one.
    let beside = me.parent().unwrap_or(Path::new(".")).to_path_buf();
    let source = [
        "uninstaller.exe",
        crate::brand::UNINSTALLER_NAME,
        crate::brand::INSTALLER_NAME,
    ]
    .iter()
    .map(|name| beside.join(name))
    .find(|path| path.is_file());
    if let Some(src) = source {
        copy_retrying(&src, &uninstaller_exe())
            .map_err(|e| format!("cannot copy uninstaller.exe into {}: {e}", dir.display()))?;
        progress(0.40, "Copied uninstaller.exe".to_string());
    } else {
        progress(
            0.40,
            "No uninstaller beside this copy, so it keeps the installed one".to_string(),
        );
    }

    copy_retrying(&me, &app_exe()).map_err(|e| {
        format!(
            "cannot copy {} into {}: {e}",
            crate::brand::EXE,
            dir.display()
        )
    })?;
    progress(0.60, format!("Copied {}", crate::brand::EXE));

    copy_optional_helper(&me, &me, &dir, "updater.exe");
    copy_optional_helper(&me, &me, &dir, "rollback.exe");
    copy_optional_helper(&me, &me, &dir, crate::brand::MANAGER_EXE);

    install_payload()?;
    progress(
        0.70,
        format!("Copied {} payload files", crate::payload::file_count()),
    );

    // A machine-wide install belongs to SYSTEM and Administrators only.
    if !is_per_user_install() {
        lock_down_folder(&dir);
        lock_down_machine_root();
        progress(0.78, "Locked the install folder to administrators".to_string());
    }

    if opts.browser_extension {
        match register_browser_extension() {
            Ok(()) => progress(0.80, "Connected the browser extension".to_string()),
            Err(e) => progress(
                0.80,
                format!("The browser extension could not be connected: {e}"),
            ),
        }
    }

    if uninstaller_exe().is_file() {
        register_uninstall_entry()?;
        progress(0.85, "Registered in Settings > Apps".to_string());
    } else {
        progress(
            0.85,
            "No Settings > Apps entry until uninstaller.exe is restored".to_string(),
        );
    }

    if opts.start_menu_shortcut {
        if let Some(lnk) = target_start_menu_shortcut() {
            create_shortcut(&lnk, &app_exe())?;
            progress(0.90, "Added the Start menu shortcut".to_string());
        }
    }
    if opts.desktop_shortcut {
        if let Some(lnk) = desktop_shortcut() {
            create_shortcut(&lnk, &app_exe())?;
            progress(0.95, "Added the desktop shortcut".to_string());
        }
    }

    refresh_icons();
    if opts.launch_after {
        let _ = Command::new(app_exe()).spawn();
    }
    progress(1.0, "Installed".to_string());
    Ok(uninstaller_exe().is_file())
}

/// Remove shortcuts, the registry entry and the program files. Settings and
/// logs are kept unless `keep_settings` is false. `progress` receives the
/// fraction done (0.0 to 1.0) and a description of the step that just finished.
pub fn uninstall(
    keep_settings: bool,
    progress: &mut dyn FnMut(f32, String),
) -> Result<(), String> {
    let dir = install_dir();
    setup_log(format!(
        "uninstall started: {APP_NAME} {} from {} (keep settings: {keep_settings})",
        VERSION,
        dir.display()
    ));
    progress(0.05, format!("Removing {APP_NAME} from {}", dir.display()));

    ignore("taskkill.exe", &["/IM", crate::brand::EXE, "/F"]);
    for exe in [
        crate::brand::NOTES_EXE,
        crate::brand::CALCULATOR_EXE,
        crate::brand::PLAYER_EXE,
        crate::brand::PHOTOS_EXE,
        crate::brand::PACK_EXE,
        crate::brand::MANAGER_EXE,
    ] {
        ignore("taskkill.exe", &["/IM", exe, "/F"]);
    }
    progress(0.15, format!("Closed {}", crate::brand::NAME));

    unregister_uninstall_entry();
    unregister_browser_extension();
    for folder in [
        crate::brand::NOTES_DIR,
        crate::brand::CALCULATOR_DIR,
        crate::brand::PLAYER_DIR,
        crate::brand::PHOTOS_DIR,
        crate::brand::PACK_DIR,
    ] {
        remove_app_shortcuts(folder);
        let _ = fs::remove_dir_all(dir.join(folder));
    }
    remove_app_shortcuts("Titanium");
    let _ = fs::remove_file(dir.join(crate::brand::MANAGER_EXE));
    progress(0.3, "Removed the Settings > Apps entry and the browser link".to_string());

    let mut links: Vec<PathBuf> = vec![start_menu_shortcut()];
    if let Some(p) = user_start_menu_shortcut() {
        links.push(p);
    }
    links.extend(crate::shell::legacy_start_menu_shortcuts());
    if let Some(p) = desktop_shortcut() {
        links.push(p);
    }
    let mut removed = 0.0;
    for lnk in links {
        if lnk.exists() {
            let _ = fs::remove_file(&lnk);
            removed += 0.05;
            progress(0.3 + removed, format!("Removed {}", lnk.display()));
        }
    }
    crate::shell::remove_empty_start_menu_folders();

    if keep_settings {
        progress(0.55, "Kept your settings and logs".to_string());
    } else {
        // data/, logs/ and the update staging folder all go.
        let _ = fs::remove_dir_all(crate::brand::data_root());
        progress(0.55, "Removed settings and logs".to_string());
    }

    // Both logon tasks must go too, or they would start a missing program at
    // every sign-in: tamper protection's guard, and the administrator task that
    // "Always run as administrator" adds.
    ignore(
        "schtasks.exe",
        &["/delete", "/tn", crate::brand::TASK, "/f"],
    );
    ignore(
        "schtasks.exe",
        &["/delete", "/tn", crate::brand::NAME, "/f"],
    );
    let system_task = crate::brand::system_task_name();
    let delete = Command::new(system32_tool("schtasks.exe"))
        .args(["/delete", "/tn", &system_task, "/f"])
        .output();
    if system_task_query_present() {
        let reason = delete
            .ok()
            .map(|o| {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if err.is_empty() {
                    String::from_utf8_lossy(&o.stdout).trim().to_string()
                } else {
                    err
                }
            })
            .unwrap_or_default();
        return Err(format!(
            "The SYSTEM manager task could not be removed. Run the uninstaller as administrator and try again. {reason}"
        ));
    }
    let machine_root = crate::brand::machine_data_root();
    let _ = fs::remove_file(machine_root.join("system-task.txt"));
    let _ = fs::remove_dir_all(machine_root.join("Manager"));
    let _ = fs::remove_dir_all(machine_root.join("System"));

    // A running copy would make this fail; taskkill above closes it, but give
    // it a moment, and report a real error instead of claiming success.
    if !remove_retrying(&app_exe()) {
        return Err(format!(
            "{} is still in {} and could not be removed. Close it, then run the uninstaller again as administrator.",
            crate::brand::EXE,
            dir.display()
        ));
    }
    progress(0.8, format!("Removed {}", crate::brand::EXE));
    // Clear read-only and hidden bits so the folder can actually go.
    ignore(
        "attrib.exe",
        &[
            "-r",
            "-h",
            "-s",
            "/s",
            "/d",
            &format!("{}\\*", dir.display()),
        ],
    );

    // Windows cannot delete a running program file, so this script waits for
    // this process to exit, deletes uninstaller.exe, keeps retrying until it
    // is gone, then removes the now-empty install folder.
    let uninstaller = uninstaller_exe();
    // An elevated uninstaller writes its helper in protected ProgramData, not
    // in a folder that the standard user could edit before it runs.
    let script_dir = if is_admin() {
        let protected = crate::brand::machine_data_root().join("uninstall");
        let _ = fs::create_dir_all(&protected);
        lock_down_folder(&protected);
        protected
    } else {
        std::env::temp_dir()
    };
    let script_path = script_dir.join("powerguard-uninstall.cmd");
    let log_path = script_dir.join("powerguard-uninstall.log");
    let script = format!(
        "@echo off\r\n\
         set log=\"{log}\"\r\n\
         echo removed at %DATE% %TIME% > \"%log%\"\r\n\
         set tries=0\r\n\
         :wait\r\n\
         ping -n 2 127.0.0.1 >nul 2>&1\r\n\
         del /f /q \"{file}\" >> \"%log%\" 2>&1\r\n\
         if not exist \"{file}\" goto sweep\r\n\
         set /a tries+=1\r\n\
         if %tries% lss 30 goto wait\r\n\
         :sweep\r\n\
         attrib -r -h -s /s /d \"{dir}\\*\" >> \"%log%\" 2>&1\r\n\
         set tries=0\r\n\
         :wipe\r\n\
         rmdir /s /q \"{dir}\" >> \"%log%\" 2>&1\r\n\
         if not exist \"{dir}\" goto done\r\n\
         set /a tries+=1\r\n\
         if %tries% lss 30 goto wipe\r\n\
         :done\r\n\
         echo finished %DATE% %TIME% >> \"%log%\"\r\n\
         del /f /q \"%~f0\" >nul 2>&1\r\n",
        log = log_path.display(),
        file = uninstaller.display(),
        dir = dir.display()
    );
    fs::write(&script_path, script)
        .map_err(|e| format!("cannot write the cleanup script: {e}"))?;
    spawn_detached("cmd.exe", &["/c", &script_path.to_string_lossy()]);
    setup_log(format!("uninstall finished: cleanup script {}", script_path.display()));
    progress(0.95, "Finishing up".to_string());
    progress(1.0, "Uninstalled".to_string());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The manifest is what a browser reads, so its shape matters: the program
    /// that answers, the pipe type, and the one extension allowed to talk.
    #[test]
    fn the_host_manifest_names_this_program_and_the_extension() {
        let manifest: serde_json::Value =
            serde_json::from_str(&host_manifest()).expect("the manifest is JSON");
        assert_eq!(manifest["name"], "com.powerguard.host");
        assert_eq!(manifest["type"], "stdio");
        assert_eq!(
            manifest["allowed_origins"][0],
            format!("chrome-extension://{EXTENSION_ID}/")
        );
        assert!(manifest["path"]
            .as_str()
            .unwrap_or_default()
            .ends_with(crate::brand::EXE));
    }

    /// A link written by an older build names another program or another
    /// extension, and the browser then refuses to start it.
    #[test]
    fn an_older_browser_link_is_seen_as_stale() {
        let wanted = host_manifest();
        let moved = wanted.replace(&crate::brand::EXE, "powerguard-host.exe");
        assert!(link_is_stale(&moved, &wanted));
        let other_id = wanted.replace(EXTENSION_ID, "lgiekihhncddbmghfcldmgajipfemjpj");
        assert!(link_is_stale(&other_id, &wanted));
        assert!(!link_is_stale(&wanted, &wanted));
    }

    /// The links the uninstaller removes are the ones the installer writes, so
    /// the four browsers share one list.
    #[test]
    fn a_beta_tag_is_not_a_normal_release() {
        assert!(is_beta_tag("v0.37.0-beta.1"));
        assert!(is_beta_tag("0.37.0-rc.2"));
        assert!(!is_beta_tag("v0.37.0"));
    }

    #[test]
    fn every_named_browser_has_a_key() {
        assert_eq!(BROWSER_KEYS.len(), 4);
        assert!(BROWSER_KEYS
            .iter()
            .all(|key| key.ends_with("NativeMessagingHosts")));
    }

    #[test]
    fn a_fallback_app_asset_skips_helpers_and_old_compact() {
        assert!(is_fallback_app_asset("PowerGuard.exe"));
        assert!(is_fallback_app_asset("POWERGUARD.EXE"));
        assert!(!is_fallback_app_asset("updater.exe"));
        assert!(!is_fallback_app_asset("test-updater.exe"));
        assert!(!is_fallback_app_asset("PowerGuard Installer.exe"));
        assert!(!is_fallback_app_asset("PowerGuard Uninstaller.exe"));
        assert!(!is_fallback_app_asset("PowerGuard Compact.exe"));
    }
}

/// Start a process that outlives this one (used to delete the uninstaller).
fn spawn_detached(program: &str, args: &[&str]) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new(program)
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn();
}
