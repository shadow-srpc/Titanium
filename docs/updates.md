# Update PowerGuard

PowerGuard updates itself from GitHub releases. There is no update server and no account.

## How an update works

1. PowerGuard reads the newest published releases from the repository in `brand.toml`.
2. It compares the release tag with the version it was built with.
3. A newer tag is an update. A draft, an equal tag or an older tag changes nothing.
4. If automatic installs are on, PowerGuard downloads the release exe.
5. `updater.exe` waits for PowerGuard to close, replaces the program file and starts the new version.

The release must have an asset named `PowerGuard.exe` (or the brand's exe name). A release without that file cannot update an installed copy.

Your settings, history, vault and logs are not replaced by an update.

## Check for updates

Open **Settings > System > Updates**.

- **Check now** asks GitHub at once.
- **Install now** downloads and installs a newer release.
- The card shows the newest version, its date, its size and a preview of its notes.

The automatic check runs every hour by default. You can change the interval.

## Automatic and manual installs

**Install updates automatically** is on by default. With it on, a newer release installs without you pressing a button. The app still shows an update alarm when the release needs attention, unless the update is a silent fix.

With automatic installs off, PowerGuard shows an update alarm. The alarm has:

- **Update now** to start the install.
- **Later** to close the alarm and keep the version in the Updates card.

The alarm uses the style, corner and volume of your warning alarm, but it is blue. **Play the alarm sound** and **Also speak the update out loud** control its sound and speech.

**Show a short notice when an update is found** shows a four-second message at the top right of the window. It reads **PowerGuard is updating** when automatic installs are on, and **PowerGuard has an update available** when they are off or the check was manual. The notice is visible only while the app window is open.

## The install window

An install that you start yourself shows a progress window with the step and a percentage. The hourly automatic check does not open it.

The window can show:

- The download percentage.
- The install step.
- A request for administrator rights.

Windows asks for administrator rights when the program is in `C:\Program Files`. A copy that already runs as administrator needs no prompt. The updater has an asInvoker manifest, so Windows does not treat its name as an installer and does not add its own prompt. If you close the prompt, the update does not start and the card says so.

## Beta channel

**Beta channel (pre-release builds)** is off by default. Turn it on to get beta builds and beta fixes.

- A final release is higher than its betas. Beta testers move to the final release.
- A beta is never a silent fix.
- Turning the channel off stops new betas. The installed beta stays until the next normal release.

## Silent fix releases

A fix release has the same first two version numbers and a higher last number, for example `0.31.3` to `0.31.4`.

With **Install a fix without a notice or a window** on (the default), a fix installs by itself when automatic installs are on. It shows no notice, no alarm and no update window. The **What's new** window still opens once after the restart.

Turn the setting off if you want a notice for every release.

## What's new

After a new version starts for the first time, PowerGuard fetches that release from GitHub and shows **What's new in PowerGuard**. The window shows the release notes and closes with **Close** or the title-bar cross. It is not shown again for that version.

The notes support simple Markdown: headings, bullets, bold, italic, code and links.

Offline mode skips this window.

## Roll back one version

An update keeps the copy it replaced as `PowerGuard.old.exe` (or `.old2.exe`, `.old3.exe`). The Updates card then shows:

- **Earlier version x.y.z is kept**
- **Go back to x.y.z**

The button asks once, closes PowerGuard, puts the earlier copy back and starts it. If the earlier copy does not start, the current one comes back.

A rollback replaces the program file only. Files that `update.json` added, removed or renamed stay as the newer release left them. The next start of the earlier build restores its own shipped files.

Only one version back is kept.

## Run the updater by hand

`updater.exe` sits beside the program.

- With no arguments, it resumes a waiting update, or asks PowerGuard to install the latest release.
- With `--local`, it installs the `PowerGuard.exe` beside it.
- With `--quiet`, it shows no window.
- When no installed copy exists, it installs the build beside it.

When PowerGuard is open, `updater.exe` leaves a request file in `%APPDATA%\PowerGuard\update`. The open copy picks it up within a second.

`test-updater.exe` is a copy of the helper for testing the window. It shows fake progress, changes no files and closes no programs. Do not upload it with a release.

## Optional update files

A release can ship `update.json`. It can:

- Add, remove or rename files in the install folder.
- Run a command.
- Pin the exe by SHA-256.
- Be signed with an Ed25519 key.

Every copied file is hash-checked before it is applied. See [UPDATING.md](../UPDATING.md) for the full format.

Signed updates are recommended for a public repository. A stolen GitHub account cannot change a signed update.

## Public repository

Update checks and downloads use the public GitHub API without a token. A
private repository is not supported: its releases are not served to anonymous
requests.

A 403 from GitHub usually means the hourly rate limit is reached. Wait and try
again.

## If an update does not appear

Check:

1. The release is published, not a draft.
2. The tag is newer than the installed version.
3. The release has `PowerGuard.exe`.
4. A pre-release is not hidden by the beta setting.
5. Offline mode is off.
6. The repository in `brand.toml` is correct.
7. The update log at `%APPDATA%\PowerGuard\logs\update.log` for the error.

If the install fails, check the administrator prompt and the free space in the install folder. The old copy stays until the new one starts.

## Related

- [Settings reference](settings-reference.md)
- [Data and logs](data-and-logs.md)
- [Security and privacy](security-and-privacy.md)
- [UPDATING.md](../UPDATING.md) for release maintainers
