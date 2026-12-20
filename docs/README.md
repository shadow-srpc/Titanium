# Made by AI

This documentation was written by AI.

# PowerGuard documentation

PowerGuard is a local battery monitor for Windows. It shows the battery level in the tray, warns at low charge, runs reminders, keeps history and can update itself from GitHub. It needs no account and no server.

This folder is the user manual. The root `README.md` is still the short feature list. These documents go deeper and link to the source documents when you need build or release details.

## Start here

| Document | What it helps you do |
| --- | --- |
| [Getting started](getting-started.md) | Install PowerGuard, set your first levels and test an alarm. |
| [Feature map](features.md) | See every main feature and where to find it. |
| [Send a message](sending-messages.md) | Choose between a repository message, a webhook, a toast or a bug report. |
| [Show a scheduled message](message-file.md) | Put `message.md` or `message.txt` in the repository and show it full screen after its time. |
| [Send alerts to webhooks](webhooks.md) | Post battery alarms to Discord, Slack or your own endpoint. |
| [Use the vault](vault.md) | Keep logins, notes and cards on this PC. |
| [Use the calendar](calendar.md) | Plan events with alarms and repeats. |
| [Read battery history](battery-history.md) | Use the graph, analytics and health data. |
| [Change the look](appearance.md) | Set the theme, alert look, fonts and accessibility. |
| [Troubleshooting](troubleshooting.md) | Fix common problems with alarms, updates, webhooks and the extension. |

To send an alert over the network, use [Webhooks](webhooks.md). To show a scheduled message from the repository full screen, use [Message file](message-file.md).

## Find a task

| I want to... | Read |
| --- | --- |
| Install or move PowerGuard to a new PC | [Getting started](getting-started.md), [Settings reference](settings-reference.md) |
| Change the warning, critical or full level | [Alarms and reminders](alarms-and-reminders.md) |
| Stop an alarm from making a sound | [Alarms and reminders](alarms-and-reminders.md) |
| Show a scheduled note or instructions full screen from the repository | [Message file](message-file.md) |
| Send an alert to Discord or Slack | [Webhooks](webhooks.md) |
| Choose the right message path | [Send a message](sending-messages.md) |
| Keep passwords and 2FA codes | [Vault](vault.md) |
| Plan an event with an alarm | [Calendar](calendar.md) |
| Read the battery graph or health trend | [Battery history](battery-history.md) |
| Change the theme, font or accessibility | [Appearance and accessibility](appearance.md) |
| Run a command or show a short message from the repository | [Remote commands](remote-commands.md) |
| Install, update or roll back PowerGuard | [Updates](updates.md) |
| Back up settings or find the data folder | [Data and logs](data-and-logs.md) |
| Protect the app or the vault | [Security and privacy](security-and-privacy.md) |
| Limit a distracting program | [Focus sessions and app limits](focus-and-app-limits.md) |
| Use the phone app | [Android app](android-app.md) |
| Use the browser extension | [Browser extension](browser-extension.md) |
| Work on the source | [Development](development.md), [Architecture](architecture.md) |

## Documentation map

The set follows the four Diátaxis types: tutorials teach, how-to guides solve a task, reference describes the product, and explanation gives background.

### Tutorials

- [Getting started](getting-started.md): a first run from install to a test alarm.

### How-to guides

- [Send a message](sending-messages.md)
- [Show a scheduled message](message-file.md)
- [Send alerts to webhooks](webhooks.md)
- [Use remote commands](remote-commands.md)
- [Set alarms and reminders](alarms-and-reminders.md)
- [Use the calendar](calendar.md)
- [Use the vault](vault.md)
- [Change the look](appearance.md)
- [Update PowerGuard](updates.md)
- [Use focus sessions and app limits](focus-and-app-limits.md)
- [Use the Android app](android-app.md)
- [Use the browser extension](browser-extension.md)
- [Troubleshooting](troubleshooting.md)

### Reference

- [Feature map](features.md)
- [Settings reference](settings-reference.md)
- [Data and logs](data-and-logs.md)
- [Battery history and analytics](battery-history.md)
- [Appearance and accessibility](appearance.md)
- [Webhook payload](webhooks.md#the-payload)
- [Remote command syntax](remote-commands.md#command-syntax)

### Explanation

- [Architecture](architecture.md)
- [Security and privacy](security-and-privacy.md)
- [How updates work](updates.md#how-an-update-works)

## Product editions

PowerGuard has three parts:

- The Windows app in this repository. It is the main program and the subject of most documents here.
- The Android app in `android/`. It keeps the battery and alarm features and adds phone features.
- The browser extension in `extension/`. It shows status and logs, changes some settings while the app is closed, and can fill vault logins.

## Source documents

These files are for maintainers and for people who need the exact implementation details:

| File | What it covers |
| --- | --- |
| [README.md](../README.md) | Full feature list, folder layout and short answers. |
| [CUSTOMISING.md](../CUSTOMISING.md) | Every setting, its field name and its default. |
| [UPDATING.md](../UPDATING.md) | Build, release, `update.json` and signing. |
| [AGENTS.md](../AGENTS.md) | Code map, repository rules and update path. |
| [android/README.md](../android/README.md) | The phone app in detail. |
| [extension/README.md](../extension/README.md) | The browser extension in detail. |
| [CONTRIBUTING.md](../CONTRIBUTING.md) | How to build, test and contribute. |
| [SECURITY.md](../SECURITY.md) | How to report a security problem. |
| [LICENSE](../LICENSE) | The MIT licence. |

## Conventions

- The docs use UK English: colour, behaviour, licence.
- Paths use Windows form, for example `%APPDATA%\PowerGuard\data\settings.json`.
- "Alarm" means a window or sound that asks for attention. "Alert" means the same thing in most settings.
- A setting name in `code font` is the field name in `settings.json`.

If a page disagrees with the app, the app is right. Send a correction to the repository.
