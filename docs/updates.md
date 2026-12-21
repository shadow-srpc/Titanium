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

The automatic check runs every hour by default. It cannot run more often than every 60 minutes. The last check time is kept across restarts, so opening the app again does not immediately ask GitHub. Update checks read public github.com pages, not the GitHub API: `/releases/latest` for the normal release, and the release feed and asset pages for beta and dev releases. These pages keep checks well clear of the GitHub API rate limit. The update card shows the release notes as Markdown, not as raw `.md` text.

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
- An estimated time remaining, based on how fast the steps are going.
- A request for administrator rights.

The installer, uninstaller and rollback window also show an estimated time remaining.

Windows asks for administrator rights when the program is in `C:\Program Files` and the system manager is not in use. A copy that already runs as administrator needs no prompt. The updater has an asInvoker manifest, so Windows does not treat its name as an installer and does not add its own prompt. If you close the prompt, the update does not start and the card says so.

When **Use the Titanium system manager** is on, **Install now** asks the restricted manager instead. The manager uses the pinned repository, protected ProgramData staging and the protected installed updater. A standard account on an all-users install never gets a UAC prompt it cannot answer. If the manager is not running, the card says that a device administrator must turn it on or install the update as administrator.

## Critical and emergency updates

A release can be marked critical or emergency in its release notes with `[critical]`, `[emergency]`, `critical: true` or `emergency: true`. The same marker can be set in `update.json` with `"critical": true`, `"emergency": true` or `"severity": "critical"`.

A critical update installs even when **Install updates automatically** is off and bug fixes are switched off. The Updates card shows a **Critical** label.

## Ignored releases

Put `[skip]` in a release's title or notes to make the updater and the Android app ignore it. The release is not offered or installed, and the next older release is used. `[skip update]`, `[blocked]`, `[do not install]`, `skip: true`, `skip: yes`, `blocked: true` and `blocked: yes` also work. In `update.json`, `"skip": true`, `"blocked": true`, `"ignore": true`, `"hold": true` or `"status": "blocked"` has the same effect when the manifest is trusted.

If an installed copy has broken exes, run `repair.exe` from the release folder to restore the exes, payload files and shortcuts.

## Chained updates

When your copy is behind several releases, one update installs every newer release in order inside the same updater run. For example, from 1.0.0 with 1.5.0 and 2.0.0 published, `updater.exe` installs 1.5.0 without starting it, then installs 2.0.0 and starts 2.0.0 once. The intermediate version is not opened for you and you do not need to click update again.

Normal updates always use only the built-in repository. There is no custom repository setting for normal updates. With **Install beta dev updates** on, only the dev repository and token in Settings are used, and only the latest release in that repository is installed.

## Beta channel

**Beta channel (pre-release builds)** is off by default. Turn it on to get beta builds and beta fixes.

- A final release is higher than its betas. Beta testers move to the final release.
- A beta is never a silent fix.
- Turning the channel off stops new betas. The installed beta stays until the next normal release.

### Dev beta updates

**Install beta dev updates** is off by default. When it is on, the dev repository field and GitHub token are used on their own. There is no default dev repository, and the normal release repository is not checked in this mode. Only the latest release in that repository is installed; older dev releases are skipped.

**Install beta dev bug fixes automatically** installs a newer beta or dev release in that repository with no notice and no window. It does not need the normal automatic install switch. A dev repository is only used by a build that has a signing key.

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

Rollback also reverses the file changes and folder renames made by `update.json`. Before each change the update keeps a copy in `%APPDATA%\Titanium Apps\update\rollback-stash`, and a rollback puts the earlier layout back, including renamed folders and the earlier exe name. Chained updates keep every earlier build in the rollback list, so you can go back more than one version.

Your current data is saved under `backups` before the earlier version's data is restored when it exists.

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

Update checks and downloads read public github.com release pages and download
links without the GitHub API. A personal token in `GITHUB_TOKEN` or in Settings
is optional. A private repository is not supported: its releases are not served
to anonymous requests.

If GitHub refuses a request, wait and try again. A minimum gap of 60 minutes
between automatic checks keeps normal use well inside the rate limit.

## If an update does not appear

Check:

1. The release is published, not a draft.
2. The tag is newer than the installed version.
3. The release has `TitaniumGuard.exe` (or `PowerGuard.exe` for older installs).
4. A pre-release is not hidden by the beta setting.
5. Offline mode is off.
6. The repository in `brand.toml` is correct.
7. The update log at `%APPDATA%\Titanium Apps\logs\update.log` for the error. The updater and rollback windows also have a **View log** button.

If the install fails, check the administrator prompt and the free space in the install folder. The old copy stays until the new one starts.

The installer and uninstaller write `%APPDATA%\Titanium Apps\logs\setup.log` and have a **View log** button. The installer uses local files that match its version; an older local file is replaced by the current release from GitHub when the network is available.

## Related

- [Settings reference](settings-reference.md)
- [Data and logs](data-and-logs.md)
- [Security and privacy](security-and-privacy.md)
- [UPDATING.md](../UPDATING.md) for release maintainers
