# Architecture

PowerGuard is a local Windows app. One Rust program draws the window, reads the battery, runs the alarms, lives in the tray and updates itself. There is no server and no account.

This page explains how the parts fit together. The code map is in [AGENTS.md](../AGENTS.md).

## Main parts

| Part | Role |
| --- | --- |
| `powerguard.exe` | The app window, monitor loop, alarms, tray, updates and settings. |
| `installer.exe` | Installs the app, shortcuts, registry entry and browser host. |
| `uninstaller.exe` | Removes the install and its shortcuts. |
| `updater.exe` | Waits for the app to close, replaces the exe and starts the new version. |
| `test-updater.exe` | A test copy of the updater. It changes nothing. |
| `seal_commands.exe` | Encrypts and signs the command file. |
| `host.rs` | Answers the browser extension over native messaging. |
| Android app | A separate PowerGuard app with its own build. |
| Browser extension | A Chrome and Chromium extension that reads app data. |

## The app loop

PowerGuard uses `egui` for the window. A monitor thread does the background work:

1. Sample the battery once a minute, or once every five minutes in performance mode. The monitor loop still checks state every second.
2. Read the settings.
3. Check the battery levels, quiet hours, pause and profiles.
4. Decide whether an alarm, reminder or notice is due.
5. Send webhooks and spoken text when an alarm starts.
6. Save events, history, usage and focus data.
7. Ask the window to repaint when something changes.

The window draws the dashboard, settings pages and alarm cards. An alarm inside the open app is a card over a dimmed dashboard. An alarm while the app is in the tray becomes the app window. The window goes back to the tray after the alarm.

## State

The app keeps shared state behind locks:

- Settings.
- Current battery and alerts.
- Events, history, usage and focus records.
- The repository message state.
- Update and command status.

The window and the monitor thread share this state. Settings are cloned for the UI so a change can be saved without holding a lock for too long.

## Data files

The app keeps data under `%APPDATA%\PowerGuard`:

- `data\settings.json`
- `data\events.json`
- `data\history.json`
- `data\health.json`
- `data\usage.json`
- `data\focus.json`
- `data\vault.json`
- `logs\`

See [Data and logs](data-and-logs.md).

## Update flow

1. The app reads the newest releases from GitHub.
2. It compares the tag with `CARGO_PKG_VERSION`.
3. A newer tag is an update.
4. The app downloads the release exe and checks the file.
5. It writes an update script under `%APPDATA%\PowerGuard\update`.
6. It starts `updater.exe` and closes.
7. The helper waits for the app to release its file.
8. It keeps the old exe as `PowerGuard.old.exe`, copies the new one in, checks the size and starts it.
9. A failure puts the old copy back.

The helper writes progress to `%APPDATA%\PowerGuard\update\progress.txt`. The updater window reads that file.

`update.json` can add, remove or rename files. It is hash-checked. A signed update uses an Ed25519 key.

## Commands

The command file is `execute_command.txt` in the repository. The app checks it at start, every hour and on update checks.

A commit that changes the file runs once. The app writes:

- A run note in `commands\ran-<commit>.txt`.
- The output in `logs\remote-commands.log`.
- One line in the activity history.

A sealed file is encrypted to a key in the build and signed by the owner. A build with keys refuses a plain file. A build without keys refuses a sealed file.

## Repository message

`message.md` or `message.txt` in the repository root holds a time line and a message. If both exist, `message.md` is used, so only one message is active. The updater thread reads it at start, every hour, at the time in the file, and on update checks or repairs. When the time has passed, PowerGuard reads the repository again. If the file is still there, the message fills the window until OK. If the file was deleted, nothing shows. OK saves the commit in `message_commit`, so the same commit does not show again. The text stays in memory and is not copied to disk. The message text and Download are never written to the debug log.

## Browser extension

The extension cannot open files. Chrome starts `powerguard.exe` as a native host with `--parent-window`. The host reads the settings, events and history and returns them over stdin and stdout.

The extension can read status while the app runs. It can change some settings only while the app is closed, because the app owns the files.

The vault tab sends the master password to the local helper once. The helper returns only logins. The extension keeps them in memory for five minutes.

## Payload and branding

`build.rs` embeds every file under `payload/` into the exe. The installer mirrors the tree into the install folder. Every start repairs missing or changed files.

`brand.toml` holds the product name, publisher, exe name and update repository. A rebrand changes the build, not the code paths.

## Android

The Android app is a separate Gradle project. It keeps the battery and alarm features and adds phone features: floating alerts, calendar events, app usage, a PIN lock, phone quiet hours and a phone update check.

It does not share code or settings with the Windows app.

## Design choices

- **Local first**: the app works without a network or an account.
- **One program**: the Windows app is one large Rust binary. The large `src/main.rs` keeps the UI, monitor and update code together.
- **Small helpers**: the installer, uninstaller and updater are separate programs because Windows cannot replace a running exe.
- **Payload mirror**: shipped files are embedded and repaired on every start.
- **One command run per commit**: this makes a remote command list predictable.
- **Signed updates**: a stolen GitHub account cannot change a signed release.

## Limits

- The Windows app is Windows-only.
- The app lock and vault cannot recover a lost password.
- The browser extension needs the app for file data and the vault.
- The Android app has its own settings and data.
- A local administrator can change the program and its files.

## Related

- [Development](development.md)
- [Data and logs](data-and-logs.md)
- [Updates](updates.md)
- [Security and privacy](security-and-privacy.md)
- [AGENTS.md](../AGENTS.md)
