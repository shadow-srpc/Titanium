# Data and logs

PowerGuard keeps its data in one folder under your Windows profile:

```text
%APPDATA%\PowerGuard\
```

The folder is local. It is not synced to a server.

## Folder layout

| Path | What it holds |
| --- | --- |
| `data\settings.json` | Every setting, the active profile and the last shown repository message commit. |
| `data\events.json` | The activity list, up to 20,000 entries. |
| `data\history.json` | Battery samples and the graph history. |
| `data\health.json` | Design capacity, full-charge capacity, cycle count and the health trend. |
| `data\usage.json` | App use: the program in front and its seconds, kept for 30 days. |
| `data\focus.json` | Finished focus sessions and their times. |
| `data\vault.json` | The password vault: a salt and one encrypted block. |
| `data\payload-files.txt` | The list of files the running build ships. |
| `logs\powerguard-YYYY-MM-DD.log` | The daily debug log. |
| `logs\remote-commands.log` | Each command-file run, its output and its exit code. |
| `logs\update.log` | Each step of an update or rollback. |
| `logs\setup.log` | Each step of the installer and uninstaller. |
| `commands\ran-<commit>.txt` | The note that a commit's commands ran. |
| `reports\bug-<date>.txt` | A cached bug report that GitHub has not accepted yet. |
| `update\` | Staged update files and the progress file. |

On first start, an older flat layout is moved into `data\`. A rebrand also copies data from the names in `previous_names` in `brand.toml`.

Uninstalling keeps the folder unless **Keep my settings and logs** is unticked.

## Logs

The daily log is plain text. It records:

- Startup: folder, admin state, screen scaling, installation health.
- Tray hiding.
- Alerts, reminders and webhooks.
- Repairs, with each restored or failed file named.
- Update checks and downloads.
- Window size changes.
- Repository message schedule, show, missing file and invalid time. The message text and Download are not logged.

The default retention is 48 hours. Change it in **Settings > System > Debug log**.

**Open log window** shows the newest 600 lines. You can filter on any text and copy the visible lines. It reads the same files, so it writes nothing extra.

`update.log` records the update and rollback helper's steps. `setup.log` records the installer and uninstaller steps. The updater, rollback, installer and uninstaller windows each have a **View log** button. `remote-commands.log` records command output. Treat all of them as sensitive: they can contain paths or output from your scripts.

## Retention

| Record | Default | Where to change it |
| --- | --- | --- |
| Daily logs | 48 hours | Settings > System > Debug log |
| Battery history | 90 days | Settings > System > Debug log |
| Activity and alerts | 90 days, up to 20,000 entries | Settings > System > Debug log |
| Battery health trend | Up to 1,500 readings, about 365 days | Automatic |
| Focus history | 365 days, up to 2,000 sessions | Automatic |
| App usage | 30 days | Automatic |

Lowering a limit trims the record at once.

## Backup and import

**Settings > System > Backup** has:

- **Export**: writes a settings backup.
- **Import**: reads a backup.
- **Reset all settings**: writes the defaults.

The vault is separate and is not included in a settings backup. Export the vault from its own page if you need a copy.

Do not copy `settings.json` while PowerGuard runs. Quit the app first.

## Privacy

PowerGuard keeps the data on this PC. These actions send data out:

- Webhook alerts, to the URL you choose.
- Update checks and downloads, to GitHub.
- Bug reports and suggestions, to GitHub.
- Password and email breach checks, to their services.
- Remote commands and the scheduled message file, from the repository.

Offline mode stops the network features.

Bug reports hide your Windows account name and replace webhook addresses with `[webhook removed]`. Settings are not included. The report can include the last 200 log lines, so check it before you send it.

## Move to a new PC

1. Quit PowerGuard on the old PC.
2. Copy `%APPDATA%\PowerGuard` to the same place on the new PC.
3. Install PowerGuard on the new PC.
4. Start the app.

The settings, history, events and vault come with the folder. A vault still needs its master password.

If the new PC uses a different Windows account, the app-lock encryption may not open. The app lock uses Windows protection tied to the account, so keep the old account or turn the lock off before you move.

## Related

- [Battery history](battery-history.md)
- [Settings reference](settings-reference.md)
- [Security and privacy](security-and-privacy.md)
- [Troubleshooting](troubleshooting.md)
- [README.md](../README.md#where-settings-and-user-data-live)
