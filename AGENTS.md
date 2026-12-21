# Made by AI

This project and its documentation were written with AI assistance.

# Working on PowerGuard

A guide for AI agents and for people who join the project. It says where each
part of the code lives, how a change reaches a user, and the rules this
repository keeps.

## What this repository is

PowerGuard is a local Windows battery monitor. One Rust program draws the
window, watches the battery, plays the alarms, lives in the tray and updates
itself from GitHub releases. There is no server and no account. The repository
also holds a setup program, an uninstaller, a small update helper, an Android
app and a browser extension.

Everything runs offline except the webhook you configure, the update check and
the automatic error report; each can be switched off.

## Read these first

| file | what it tells you |
| --- | --- |
| `docs/README.md` | the user manual: install, alarms, repository messages, webhooks, settings, updates and troubleshooting |
| `README.md` | what the app does, the folder layout, the input lock, the alerts, where user data lives |
| `UPDATING.md` | how a release is built and published, how a silent fix reaches users, `update.json`, signing |
| `CUSTOMISING.md` | every setting and its field name, the defaults, how to add a new setting |
| `android/README.md` | the phone app, its features and build steps |
| `extension/README.md` | the browser extension and its native messaging host |
| `brand.toml` | the one file that renames the product everywhere |

## Build, run, check

```bash
cargo check --all-targets     # the fastest full check
cargo test                    # about 130 unit tests, spread over the five programs
cargo build                   # a debug build for a quick look
make-release.cmd              # the four exes to upload, about 2 minutes
```

`make-release.cmd` runs `cargo build --release --bins`, then renames three of
the four outputs. It prints the files to upload. Cargo cannot put a space in a
binary target name, so the build makes `installer.exe` and the script copies it
to `PowerGuard Installer.exe`.

Cargo cannot replace a program that is running. If PowerGuard is open during a
release build, quit it from the tray first, or build into another folder:

```bash
CARGO_TARGET_DIR=target/rel-tmp cargo build --release --bins
```

One notice is expected in every build and is not an error:

```
PowerGuard: sealed command files only (command key baked into this build)
```

## Code map

The program has one large file. Find the section you need by its banner comment
(`// ═══ Title ═══`) or by the line numbers below.

| file | role |
| --- | --- |
| `src/main.rs` | the app: settings, monitoring, alarms, tray, updates, UI |
| `src/bin/installer.rs` | the setup wizard, `PowerGuard Installer.exe` |
| `src/bin/uninstaller.rs` | removes the install, shortcuts and registry entry |
| `src/bin/updater.rs` | runs the update script, shows the progress window |
| `src/bin/seal_commands.rs` | seals `execute_command.txt` and makes `command_keys.txt` |
| `src/brand.rs` | every name and path that comes from `brand.toml` |
| `src/host.rs` | the browser extension's native messaging host |
| `src/lock_ui.rs` | the app lock screen |
| `src/loading.rs` | the animated loading indicator |
| `src/payload.rs` | the embedded `payload/` tree, mirrored into the install folder |
| `src/sealed.rs` | encryption and signing for the sealed command file |
| `src/setup_shared.rs` | install and uninstall work shared by the two setup programs |
| `src/shell.rs` | shortcuts and the icon cache |
| `src/uninstall_ui.rs` | the shared uninstall screen |
| `build.rs` | bakes the icon, the brand and the payload into the exes |
| `payload/` | artwork and fonts shipped inside every exe |
| `extension/` | the browser extension |
| `android/` | a separate Gradle project for the phone app |

Sections of `src/main.rs`, in order:

| line | section |
| --- | --- |
| 1 | crate attributes, theme colours, shared constants |
| 159 | time helpers |
| 297 | `Settings`: fields, defaults, `fix()`, save, load, encryption |
| 1821 | logging: `debug_log`, the log file, retention |
| 2369 | app lock and encrypted data |
| 2733 | shared state: `Shared`, `State`, `Snap` |
| 3216 | Windows bits: battery, power plans, registry, taskbar, shortcuts |
| 4088 | updates: version compare, GitHub, download, `apply_update`, `start_update` |
| 5254 | input lock: two key binds, hooks, the black cover |
| 5742 | commands from the repository: `execute_command.txt`; scheduled message: `message.md` or `message.txt` |
| 7277 | audio |
| 7381 | the monitor thread, `monitor()` |
| 8036 | tray icon and menu, on its own thread |
| 8320 | stats |
| 8447 | `App`: the egui update loop, window restore, floating windows |
| 10576 | UI helpers: `card()`, `gray()`, the small windows |
| 10583 | theme, fonts, Windows appearance settings |
| 11331 | dashboard: `dashboard()` |
| 12625 | settings pages: `tab_alarms`, `tab_sound`, `tab_security`, `tab_system`, ... |
| 14586 | `main()` |

Sizes and line numbers move. Use the banner comment when a number is wrong.

## Where the app keeps its data

```
%APPDATA%\PowerGuard\data\settings.json      every setting
%APPDATA%\PowerGuard\data\events.json        the activity list, up to event_keep_days and 20,000 entries
%APPDATA%\PowerGuard\data\history.json       battery samples, up to history_keep_days (90 by default)
%APPDATA%\PowerGuard\data\health.json        design/full capacity, cycles and the health trend
%APPDATA%\PowerGuard\data\usage.json         app use: the program in front and its seconds, 30 days
%APPDATA%\PowerGuard\data\focus.json         finished focus sessions and the time each one ran
%APPDATA%\PowerGuard\data\vault.json         password vault: a salt and one encrypted block, off until enabled
%APPDATA%\PowerGuard\data\payload-files.txt  what the running build ships
%APPDATA%\PowerGuard\logs\                   the daily log, update.log, remote-commands.log
%APPDATA%\PowerGuard\commands\ran-<sha>.txt   the note that a commit's commands ran, once each
```

An update never touches these. `Settings` has `#[serde(default)]` and
`settings_version`, so an old file loads into a new build. `Settings::fix()`
clamps hand-edited values and fills in defaults. `vault.json` holds a salt, the
KDF cost, a ChaCha20-Poly1305 block, and a flag and time. The key is
PBKDF2-HMAC-SHA256 with 600,000 rounds, and the master password is never written
or hashed. An old 100,000-round SHA-256 vault is moved to the new key on its
first unlock. Entries can be logins, secure notes or cards, with folders,
favourites and a 2FA secret. There is no recovery key. Never add vault secrets
or the master password to a log or a bug report.

Installed, the program lives in `C:\Program Files\PowerGuard`, with
`powerguard.exe`, `uninstaller.exe`, `assets\` and `fonts\`.

## How an update reaches a user

1. The app reads the 20 newest published releases of the repository in
   `brand.toml`. When the beta channel (`update_prerelease`) is off it ignores
   pre-release tags. When it is on it accepts them, and picks the highest
   version, so a beta fix is found even when a stable release is listed first.
2. It compares that tag with `CARGO_PKG_VERSION` (`is_newer`). A draft, a
   prerelease while the beta channel is off, an equal tag or an older tag
   changes nothing. A final release is higher than its betas, and `beta.2` is
   higher than `beta.1`.
3. If `Install updates automatically` is on, it downloads the release exe,
   checks the `MZ` header and the size, and writes a hidden update script.
4. `updater.exe` runs that script, waits for PowerGuard to close, renames the
   running exe to `<name>.old`, copies the new one in and starts it. Run by hand,
   it asks PowerGuard to install the latest release; `--local`, or a missing
   installed copy, installs the `PowerGuard.exe` beside it instead.
5. The script writes its step and a percentage to
   `%APPDATA%\PowerGuard\update\progress.txt`, and `updater.exe` draws a small
   window from that. `--quiet` gives no window at all.

`update.json` is optional. It can add, delete, rename or run things in the
install folder, and it is hash checked before anything changes. See
`UPDATING.md`.

## Release a silent fix

Use this for a small repair that users must not have to read about. Full steps
are in `UPDATING.md` under "Silent fix release".

1. Change only the last number in `Cargo.toml`: for example `0.31.3` to
   `0.31.4`. Leave `Cargo.lock` alone; the build updates it.
2. Run `make-release.cmd`.
3. Publish tag `v0.31.4` with `PowerGuard.exe` and `updater.exe` attached.
   Publish it, do not leave it as a draft and do not tick pre-release.

The app installs such a release with no toast, no alarm and no update window.
`is_fix_release(tag, running)` in `src/main.rs` decides: the first two numbers
must match and the last number must be larger. `silent_fix_updates` is on by
default in **Settings → System → WINDOW**. After the restart the app compares
`settings.last_version` with its own version, sees a fix and still opens the
What's new window once, so the release explains itself.

A rebuild with the same version is invisible: `0.31.3` published twice installs
on nobody, because the tag is not newer. If you rebuild a fix, raise the last
number again.

A change that adds a page, a setting or a message a person has to know about is
not a fix. Change the middle number (`0.34.0`) so the update announces itself.

A beta is never a silent fix. Publish beta fixes as pre-releases with a higher
beta number, for example `v0.39.0-beta.2`. Beta testers get it; normal installs
skip it. Publish the final `v0.39.0` without the pre-release tick when the beta
is over.

## Calendar and Vault

Calendar and Vault are built into the app. Their code lives in `src/main.rs`;
there is no add-on manager, add-on page or `addons.json`. The browser host
reads the vault directly while the app is unlocked.

## Release anything else

1. Raise the version in `Cargo.toml`.
2. Run `make-release.cmd`.
3. Publish `v<version>` with `PowerGuard.exe`, `updater.exe` and, for new users,
   the installer and the uninstaller.
4. Write the release notes in simple Markdown. The What's new window reads
   `#`, `##`, `###`, `-` bullets, `---`, `**bold**`, `*italic*`, `` `code` ``
   and `[text](url)`.

## Secrets and files to keep out

These files are git-ignored and must stay that way. Never print them, never
commit them, never paste them into a log or a chat.

Before every commit, run:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File check-repo.ps1
```

If it reports anything, DO NOT COMMIT. Remove the value, rotate the secret if
needed, and run the check again.

| file | what it is |
| --- | --- |
| `command_keys.txt` | both private halves of the command key pair |
| `report_private_key.txt` | private key for an encrypted check-in |
| `execute_command.txt` | the sealed command file; the owner writes and commits it |

Do not commit `execute_command.txt`. The owner seals it with
`seal_commands.exe seal commands.txt` and commits it alone. A build reads it
from the repository, once per commit that changes it.

If a secret appears in a log or a commit, say so at once and tell the owner to
revoke it on GitHub.

## House style

- UK English: colour, behaviour, licence, organisation.
- No em dashes. Use a full stop, a comma or a bracket.
- Short sentences, active voice. Say what a thing does.
- Comments explain why a thing is done, not what the line says.
- Prove a claim before you write it. If you did not run it, say so.
- One change, one commit. The message is one long sentence that says why, with
  no prefix such as `feat:`.

## Adding a setting

`CUSTOMISING.md` has the long version. The short one:

1. Add the field to `Settings` in `src/main.rs`.
2. Add it to the default `Settings`.
3. Clamp it in `Settings::fix()`.
4. Add a control to the right card in `tab_*`, and call `s.save()` when it
   changes.
5. Document it in `CUSTOMISING.md` and, when a user can see it, in `README.md`.
6. Add a test when the value has rules to keep.

## Things that bite

- The running exe cannot be replaced. Quit it or build elsewhere.
- `cargo test` prints many tests per file; a failure names the test.
- `updater.exe` must be attached to every release, or an install that lost it
  cannot repair it.
- Updates come from a public repository. The build has no token to send.
- The input lock blocks the mouse and the keyboard for 5 minutes. Test it on a
  spare machine, or trust the logs and do not press the key.

## When blocked, stop and ask the owner

- Storage: if a write, save, edit, download or build fails because the disk is
  full or space is low, stop. Tell the owner the free space and ask what to do.
  Never delete, move, clean up or compress files to make room.
- No internet: if a command, download, git push/pull/fetch, package install or
  web request fails from a network error, DNS failure, timeout or refused
  connection, it is most likely the owner's firewall blocking it because the
  destination is not whitelisted. Stop and tell the owner which site or host
  was blocked and what failed. Ask the owner to whitelist it or pick another
  way. Do not retry in a loop, and do not assume the remote service is down.
- Unclear intent: if you do not understand how the owner wants something done,
  or a request is ambiguous, ask the owner before guessing or making a big
  change.
