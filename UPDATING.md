# Made by AI

This release guide was written by AI.

# Releasing a PowerGuard update

PowerGuard has no update server. Every hour it asks GitHub for the latest
release of `shadow-srpc/Titanium` (the repository is set in **System → Updates**),
compares that release tag with the version it was built with, and, when the tag
is newer, downloads the attached `PowerGuard.exe`, replaces itself and restarts.

So a release is "an update" only when **both** of these are true:

1. The release tag is numerically newer than the installed build.
2. The release has an asset named `PowerGuard.exe` (older builds look for
   `powerguard.exe` first and then accept any `.exe` that is not an installer).

Nothing else in the code has to change.

---

## 1. Bump the version

This is the only code change needed. The running app compares its compiled
version (`CARGO_PKG_VERSION`) with the release tag, so the version must be lower
than the tag you are about to publish.

`Cargo.toml`:

```toml
[package]
name = "powerguard"
version = "0.18.0"   # <- change this, e.g. 0.18.1
```

Do not edit the version anywhere else. `src/main.rs` reads it with
`env!("CARGO_PKG_VERSION")`, and `Cargo.lock` updates itself on the next build.

## 2. Build

```powershell
make-release.cmd
```

That builds and renames three exes, leaves the helper as it is, and makes a
test copy of the helper:

| file | purpose |
| --- | --- |
| `target\release\PowerGuard.exe` | the app — **the only file an update needs** |
| `target\release\PowerGuard Installer.exe` | installs into `C:\Program Files\PowerGuard`, makes shortcuts, registers in Settings → Apps |
| `target\release\PowerGuard Uninstaller.exe` | removes all of that (the installer can also make one for itself) |
| `target\release\updater.exe` | runs the update script as administrator, so it can replace files in the install folder. A copy of PowerGuard that runs as administrator starts it with the same rights; a normal copy asks Windows once. Attach it to every release so an install that lacks it can fetch it. Started by hand, it resumes a prepared update or asks PowerGuard to install the latest release; with `--local`, or when no installed copy exists, it installs the `PowerGuard.exe` beside it (one administrator prompt). A running copy picks up the request within a second, and a prepared script asks for administrator rights once before it starts |
| `target\release\test-updater.exe` | a copy of `updater.exe` for checking the update window. It shows a fake progress run, changes no files and closes no programs. Do not upload it |

Cargo's own outputs are `powerguard.exe`, `installer.exe` and `uninstaller.exe`;
a space is not allowed in a binary target name, so the script renames them after
the build. Installed, the app is still `powerguard.exe` and the helper is
`uninstaller.exe`, so existing shortcuts and updates keep working.

All are statically linked, so no redistributable is needed. `PowerGuard.exe` is
about 8 MB.

If PowerGuard is running while you build, Cargo cannot replace that file. Either
quit it from the tray first, or build somewhere else:

```powershell
$env:CARGO_TARGET_DIR = "target\rel-tmp"
cargo build --release
```

## 3. Publish the release

The tag must be the version prefixed with `v`, for example `v0.8.1`.

GitHub website:

1. Open <https://github.com/shadow-srpc/Titanium/releases>.
2. **Draft a new release** → create tag `v0.8.1` (target `main`).
3. Title it `PowerGuard 0.8.1` and describe what changed.
4. Attach the exes you want to ship:
   - `PowerGuard.exe` — **required**. This is what the running app replaces
     itself with *and* what `PowerGuard Installer.exe` downloads when it is run
     on its own.
   - `PowerGuard Installer.exe` — optional, so people can install from the
     release page.
   - `PowerGuard Uninstaller.exe` — optional; the installer can make one for
     itself.
     Attaching all three is fine: the app and the installer pick the release's
     exe (the brand's `<name>.exe`, else `PowerGuard.exe`, else
     `powerguard.exe`, else any `.exe` without "install" in the name), so they
     can never grab the wrong program.
   - `update.json` and any files it references — optional; lets a release add,
     remove or rename files in the install folder and rename the exe. See
     "Changing installed files" below.
5. **Publish release** — a draft is always invisible to the updater. A
   prerelease ticked as such is skipped unless the person turns on **Beta
   channel (pre-release builds)**. See "Beta (pre-release) builds" below.
   **System → Updates** shows the release name, date, size and a preview of its
   notes.

GitHub CLI, if you have it installed:

```powershell
gh release create v0.8.1 `
  "target\release\PowerGuard.exe" `
  "target\release\PowerGuard Installer.exe" `
  "target\release\PowerGuard Uninstaller.exe" `
  --title "PowerGuard 0.8.1" --notes "What changed in this build"
```

Uploading only `PowerGuard.exe` is enough for existing installs to update; the
two setup exes are what new users download.

The browser extension needs no file of its own. It sits inside `PowerGuard.exe`,
beside the artwork and fonts, so an update refreshes it and the setup program
copies it to `extension\` in the install folder. `dist\powerguard-extension.zip`
is a development copy: upload it only if you want a download of the browser
files on their own. Nothing in the app or the setup program reads it.

## Beta (pre-release) builds

A person can accept beta builds. The switch is **Beta channel (pre-release
builds)** in **System → Updates**. It is off by default. A beta may be less
stable; it still replaces this copy the same way.

When the switch is off, the app reads the 20 newest releases and ignores any
release marked pre-release or tagged with a suffix such as `-beta.1`. When the
switch is on, it accepts those too, and picks the highest version. A final
release is higher than its betas, and `beta.2` is higher than `beta.1`. So a
beta tester gets beta fixes and the final release, while a normal install stays
on normal releases.

A beta installs like any other release: the same download, the same checks, the
same `updater.exe`, the same in-place replacement, and the same **Go back**
button that keeps one earlier version. There is no separate beta folder. The
Updates card shows its name, date, size and notes, with a **pre-release** label
beside the date.

### Publish a beta

The source for the current public release is `0.39.0`. For a beta, raise the
version in `Cargo.toml` to `0.40.0-beta.1`, then run `make-release.cmd`.
`BETA.md` holds the current public release notes. Copy that text and change it
for the beta before you publish: say this is a pre-release, what to try, and how
to report a bug.

PowerGuard has one build. There is no separate compact build to attach.
Testers who still use an old compact build must download `PowerGuard.exe` once,
open it, and choose **Settings > System > Installation > Move it to the install
folder**. The old compact build cannot update itself.

1. Publish the tag with **Set as a pre-release** ticked. The GitHub CLI form:

   ```powershell
   $assets = @("target\release\PowerGuard.exe", "target\release\updater.exe")
   gh release create v0.40.0-beta.1 @assets --title "PowerGuard 0.40.0-beta.1" --notes-file "BETA.md" --prerelease
   ```

2. Publish. Only installations with the beta channel on find the beta. Other
   installations skip it and stay on normal releases.
4. `PowerGuard Installer.exe` always downloads `/releases/latest`. If that
   release is a beta, the installer refuses it and says to publish a normal
   release first. Do not give the beta's installer to a new tester: it installs
   the last normal release. Send `PowerGuard.exe` itself, or install the last
   normal release for them first and let the app update to the beta.

### Publish a beta fix

Use the same base version and raise the beta number in `Cargo.toml`, then run
`make-release.cmd`. For example, change `0.40.0-beta.1` to `0.40.0-beta.2`.

Publish it as a pre-release. A beta tester on `0.40.0-beta.1` gets it. A normal
install does not see it. A beta fix is not a silent fix: it still shows the
update notice, because it is a beta.

Do not publish a beta fix as a normal release with a raised last number
(`0.37.1`). That version is newer than the beta for everyone, so normal
installations get it too. Use `0.37.1` only when the fix should reach everyone.

### Finish the beta

When the beta is over, publish the normal release with the same base version,
for example `v0.39.0`, without the pre-release tick. It is higher than every
`0.39.0-beta.N`, so beta testers move to it and normal installations get it
too. Raise the middle number for the next feature release (`0.40.0`).

A rebuild with the same tag reaches nobody. If you need another beta build,
raise the beta number (`0.40.0-beta.3`).

## Critical or emergency release

Mark a release as critical or emergency so it installs even when **Install updates automatically** is off and bug fixes are switched off. Put one of these markers in the release notes:

- `[critical]` or `[emergency]`
- `critical: true` or `emergency: true`
- `critical update`, `emergency update`, `critical fix` or `emergency fix`

Or set it in `update.json`:

```json
{ "critical": true }
```

`"emergency": true`, `"severity": "critical"` and `"severity": "emergency"` also work. When the build requires signed manifests, the `update.json` marker is only trusted after its signature checks out.

A critical update still uses the normal download, hash and rollback checks. The Updates card shows a **Critical** label.

## Skip a release

Put `[skip]` in the release notes (or release title) to make the Windows updater and the Android app ignore that release completely. They do not install it, do not show it as available, and look at the next older release instead. Other accepted wording is `[skip update]`, `[blocked]`, `[do not install]`, `skip: true`, `skip: yes`, `blocked: true`, `blocked: yes`, `do not install this update` and `skip this update`. The marker is not case-sensitive.

`update.json` can also carry `"skip": true`, `"blocked": true`, `"ignore": true`, `"hold": true` or `"status": "blocked"`. When the build requires signed manifests, the `update.json` marker is only trusted after its signature checks out.

To release the held build later, remove the marker from the notes and manifest. The updater then sees it again.

## Repair a broken install

`repair.exe` is a one-time tool for a broken install where the installed exes no longer start. Put it in the release folder beside the release exes (or pass `--source <dir>`), then run it. It restores `TitaniumGuard.exe`, `Titanium.exe`, `updater.exe`, `rollback.exe`, `uninstaller.exe` and every installed suite app exe, rewrites the embedded payload files, and points the shortcuts at the repaired exe again. It asks for administrator rights when the install is in Program Files.

If no release exes sit beside it, `repair.exe` downloads the matching normal release from GitHub (skipping releases marked `[skip]`). Options: `--target <dir>` chooses the install folder, `--source <dir>` chooses the source folder, and `--no-wait` closes without waiting for Enter.

## Chained updates

When a copy is behind several releases, one update installs each newer release in order inside one `updater.exe` run. From 1.0.0 with 1.5.0 and 2.0.0 published, `updater.exe` downloads and installs 1.5.0 without starting it, then downloads and installs 2.0.0, then starts 2.0.0. The intermediate version is never opened on its own.

Every step keeps its own backup and rollback record, so the Rollback list can go back through the chain. Each release needs its own exe asset and, when used, its own `update.json` with folder renames or file changes.

## Silent fix release

Use this for a small repair that users must not have to read about. The
install is quiet: no notice, no alarm, no updater window and no in-app progress
window. After the restart
the What's new window still opens once, so the release explains itself. With
**Install updates automatically** on (the default), the app installs the fix at
its next check, closes and opens again. With it off, the fix waits in the
Updates card, still with no notice and no alarm. A person who clicks **Install
now** always gets the updater window and its progress bar, even for a fix; only
the automatic install passes `--quiet`.

The rule is in the version number. A fix keeps the first two numbers and
raises the last one: `0.31.3` becomes `0.31.4`. `is_fix_release(tag, running)`
in `src/main.rs` returns true for that pair, and `silent_fix_updates` (on by
default, **System → WINDOW**) then installs it without a word. An automatic
install starts `updater.exe` with `--quiet`, so it shows no progress window and
the app keeps its own progress window closed too; a manual install keeps both
windows.

Steps:

1. Raise only the last number in `Cargo.toml`.
2. Run `make-release.cmd`.
3. Publish tag `v0.31.4` with `PowerGuard.exe` and `updater.exe` attached.
   Publish it. A draft stays invisible; a prerelease is skipped unless the
   pre-release setting is on.
4. Write one line of notes for the release page. The Updates card previews them
   before an install, so they should still say what changed.

What counts as a fix: a crash, a wrong value, a broken button, a wording slip.
What does not: a new page, a new setting, a new alert, anything a person has to
know about. Ship those as a normal release with a raised middle number
(`0.34.0`), so the update announces itself.

A rebuild with the same version reaches nobody. If you publish `0.31.3` a
second time, no installation updates, because the tag is not newer. Raise the
last number again (`0.31.4`).

After the install, the log in `%APPDATA%\<name>\logs\` shows
`update: v0.31.4 is a fix for 0.31.3, so it installs quietly` and, on the next
start, `release notes: 0.31.4 was updated from 0.31.3` and
`release notes: showing the notes for <release name>`.

## Changing installed files (`update.json`)

Attach `update.json` to the release and the updater applies it in the same pass
as the exe swap, before the app restarts. Every path is relative to the install
folder and is refused if it is absolute, has a drive letter, or contains `..`.
Every copied file must carry its SHA-256, and all of them are checked before
anything on disk changes — a mismatch aborts the whole update.

```json
{
  "exe": "powerguard.exe",
  "exe_sha256": "<64 hex characters of the attached exe>",
  "updater_sha256": "<64 hex characters of the attached updater.exe>",
  "files": [
    { "path": "assets/Logos/shield.png", "from": "shield.png", "sha256": "<64 hex>" },
    { "path": "assets/Animations/animation.gif", "from": "animation.gif", "sha256": "<64 hex>" },
    { "path": "fonts/Inter.ttf", "url": "https://example.com/Inter.ttf", "sha256": "<64 hex>" },
    { "path": "assets/old-logo.png", "delete": true },
    { "path": "assets/Logos", "rename": "assets/logos" }
  ],
  "run": [
    "reg add HKCU\\Software\\PowerGuard\\Settings /v Migrated /d 1 /f",
    "del /q \"%APPDATA%\\PowerGuard\\old-cache\" >nul 2>&1"
  ]
}
```

| field | meaning |
| --- | --- |
| `exe` | Optional. Installed exe name to use after the update, so a rebrand renames the existing program. Must end in `.exe` and contain no path. |
| `exe_sha256` | Optional, required when signing is on. SHA-256 of the release exe; a mismatch leaves the installation untouched. |
| `updater_sha256` | SHA-256 of the attached `updater.exe`. The helper is checked against it before it runs; a missing or mismatched digest stops the update. A signed manifest also signs this value. |
| `files[].path` | Where the file, folder or target goes, inside the install folder (`assets/...`, `fonts/...`, anything else). Parent folders are created. |
| `files[].from` | Name of another asset attached to the same release. Downloaded, hashed, then copied to `path`. |
| `files[].url` | Direct `https://` link instead of a release asset. |
| `files[].sha256` | Required for `from`/`url` entries. The downloaded bytes must match exactly. |
| `files[].delete` | `true` removes `path` (file or folder). |
| `files[].rename` | New relative path for `path`; files **and whole folders** are moved there. |
| `run` | Optional list of command lines, each run by `cmd.exe` after the files are in place and before the new build starts. Output goes to `%APPDATA%\<name>\logs\update-run.log`. Blank entries are ignored; each entry must be one line of at most 1000 characters. |

`run` is how a release carries custom work (a settings migration, a shortcut
repair, a small helper script it copied in with `files`). It runs in the same
hidden script as the file changes, after each `from`/`url` file has been checked
against its SHA-256, so a download or signature failure stops the whole update
before any command runs. A command that fails is logged but does not stop the
new build from starting.

Restructuring is a normal file operation: `rename` moves `assets/Logos` to
`assets/logos`, a copy plus a delete flattens `assets/Logos/shield.png` into
`assets/shield.png`, and a folder can be moved into a new sub-folder. That makes
it possible to change the on-disk layout (the `data/` split, a new asset tree)
in the same update that replaces the exe.

Windows-Update-style behaviour:

- The manifest and every file it names are downloaded and verified before the
  swap. Nothing is applied on a signature, hash or download failure.
- The running exe is renamed to `<name>.old` (Windows allows renaming a running
  image), the new exe is copied in, and the script starts it. If that copy
  fails, the renamed original is started instead.
- `<name>.old` is left in place until the new build actually runs. A build that
  will not start can be recovered by renaming the `.old` file back; a
  successful start deletes it.
- `assets\` and `fonts\` are created by the update script, and a new build also
  recreates them (with the artwork) on first start when they are missing. That
  is how an installation updated by an **older** updater — which only knows how
  to replace the exe — still ends up with the new folders.
- The shipped payload is mirrored, not just added to. On start and on every
  update check, files under `assets\` and `fonts\` that this build does not ship
  are deleted (with folders they leave empty), and so is any file at the top of
  the install folder that is neither a program (`*.exe`, `*.old`) nor a shipped
  file. Extra `.ttf`/`.otf`/`.ttc` fonts in `fonts\` are kept, so custom fonts
  still work. Every build also records what it ships in
  `%APPDATA%\<name>\data\payload-files.txt`.
- `installer.exe` remains the way to change the install folder or the
  Settings > Apps entry; after a rebrand run it once, or keep the old folder.

## Signed updates (recommended)

Set `signing_key` in `brand.toml` to a base64 Ed25519 public key and every
release must attach `update.json` plus `update.json.sig`, with `exe_sha256`
and `updater_sha256` pinned. The signature is checked before the manifest is parsed, so a stolen
GitHub account cannot change the program, the files or the `run` commands on a
user's machine. Without a signing key, a `run` entry is only as trustworthy as
the release it came from.

```bash
# once: create the key pair
openssl genpkey -algorithm ed25519 -out update-signing-key.pem
openssl pkey -in update-signing-key.pem -pubout -outform DER | tail -c 32 | base64
# paste that base64 value into brand.toml as signing_key, then rebuild

# every release: sign the manifest
# (raw 64-byte signature or base64 text both verify)
openssl pkeyutl -sign -rawin -inkey update-signing-key.pem -in update.json -out update.json.sig
```

Attach `update.json`, `update.json.sig` and the files it names. Keep the private
key (`update-signing-key.pem`) out of the repository. Without a `signing_key`
the updater still downloads files over HTTPS from the public github.com release page and checks their hashes, but a
compromised GitHub account could publish a release; signing is what removes that
trust.

## Rebranding (`brand.toml`)

`brand.toml` holds `name`, `publisher`, `exe`, `repo`, and `previous_names`.
`build.rs` bakes them into all three exes, so they name the install folder, the
exe, `%APPDATA%` folder, shortcuts, registry key, logon task, instance lock,
taskbar identity, window titles and log files. To ship a rebrand to existing
users, build with the new `brand.toml` and attach an `update.json` with
`"exe": "<new name>.exe"`; the update renames the program in place and the app
repoints its shortcuts on the next start.

Set `previous_names` to the old brand (for example `"PowerGuard"`) so the new
name copies over the old settings, history and events from `%APPDATA%`.

## 4. Copy the build out for sharing (optional)

```powershell
copy target\release\powerguard.exe "%USERPROFILE%\Desktop\powerguard.exe"
```

---

## What a client does

- **Check:** 20 seconds after launch, then every *Check every N h* hours
  (default 1, set in **System → Updates**) while **Check for updates
  automatically** is on. **Check for updates now** forces one immediately.
- **Install:** with **Install updates automatically** on, a newer release is
  downloaded, verified (`MZ` header, at least 500 KB), then a hidden
  `apply-update.cmd` swaps the exe once the app exits and relaunches it. The
  file is replaced in place, so keep it somewhere permanent (not `%TEMP%`). A
  copy started from a build folder also copies the new exe into
  `C:\Program Files\<name>` in the same pass, when that folder exists and is
  writable.
- **Installed copy check:** every update check also mirrors and repairs the
  payload files in `C:\Program Files\<name>` when the running copy lives
  somewhere else, so its artwork and fonts stay the same as the release even
  while you work from a build folder. Anything missing or wrong comes back from
  the copy inside the exe, and anything the release no longer ships is deleted;
  what still cannot be written (permissions) is logged as
  `install folder: could not restore ...`.
- **Download only:** **Download latest version** saves
  `<name>-<tag>.exe` in your Downloads folder and opens it — no restart.
- **Beta builds:** **Beta channel (pre-release builds)** in **System →
  Updates** is off by default; turn it on to accept a beta and its fixes. Turn
  it off to stop new betas; the copy stays on its beta until the next normal
  release.
- **Settings:** `%APPDATA%\<name>\data` holds `settings.json`, `events.json`,
  `history.json`, `health.json`, `usage.json`, `focus.json` and `vault.json`;
  `%APPDATA%\<name>\logs` holds the log. An update never touches either, and the
  app migrates the old flat layout on first start.

## Public repository

Update checks and downloads use the public GitHub API without a token. Keep the
releases repository public so every installation can update with no setup. A
private repository's releases are not served to anonymous requests, and the
build has no token to send.

Update checks are skipped while **Offline mode** is on, because that setting
blocks all of PowerGuard's network requests.

---

## If an update does not appear

| Symptom | Cause |
| --- | --- |
| `GitHub has no release for that repository (404)` | No published release yet, or the repository is private. Drafts do not count. |
| `PowerGuard 0.3.1 is up to date` | The tag is not numerically newer. `v0.3.1` vs `0.3.1` is equal; `v0.3.10` is newer than `v0.3.9`. |
| A beta release does not appear | **Beta channel (pre-release builds)** is off in **System → Updates**, or the release is a draft. A beta also needs a tag that is newer than the installed build, and a `PowerGuard.exe` asset. |
| `Version v0.4.0 exists, but that release has no .exe attached` | The asset is missing or named something else; rename it `powerguard.exe`. |
| Update is found but nothing installs | **Install updates automatically** is off. Use **Download latest version**. |
| Old window without the Updates card | Running an old build. Rebuild and restart; the card lives on the **System** tab. |

Full history of what the app did is in `%APPDATA%\<name>\logs\` (24 hours
kept), or via **System → Debug log → Open log folder**. The log records which
update files were applied (`update: ...`) and how many file changes a release
made.
