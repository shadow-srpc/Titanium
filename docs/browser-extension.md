# PowerGuard browser extension

The browser extension shows PowerGuard status, analytics, logs and the vault in Chrome, Edge, Chromium or Brave. It can show an alert when the battery is low or an event is due. It can change some settings while the app is closed.

The full source and setup details are in [extension/README.md](../extension/README.md).

## What it does

The popup has five tabs:

| Tab | What it shows |
| --- | --- |
| **Status** | Battery level, the day of history and the next events. |
| **Analytics** | The level over 24 hours or 7 days, the lowest, highest and average level, drain per hour and charging time. Also app use today and over seven days. |
| **Vault** | Unlock with the PowerGuard master password, list logins, fill the visible page, copy a value and show a 2FA code. |
| **Logs** | The last 80 lines of the newest PowerGuard log, with a filter and a copy button. |
| **Settings** | Alarm levels and switches, quiet hours, sounds, update choices, alert look, window and system switches, performance, dyslexia text and high contrast. |

The popup reads the status while PowerGuard runs. It can change a setting only while PowerGuard is closed, because the app owns the settings file.

While PowerGuard is closed, the extension can remind you to open it. Set the interval from 1 to 100 minutes in the popup.

## How it gets data

A browser extension cannot open a file on the PC. It talks to `powerguard.exe` over Chrome's native messaging.

The program starts with `--parent-window` and returns data from:

| File | Data |
| --- | --- |
| `data\settings.json` | Active profile levels and calendar events. |
| `data\events.json` | The newest activity entries. |
| `data\history.json` | The last battery sample, used when Windows cannot give a level. |

The live battery level comes from Windows. The extension still works while PowerGuard is closed for the level, but it needs the app for the files and the vault.

## Setup

The installer can do the setup:

1. Choose **PowerGuard and the browser extension** in the installer.
2. The installer copies the extension to `C:\Program Files\PowerGuard\extension\`.
3. It points Chrome, Edge, Chromium and Brave at the installed `powerguard.exe`.
4. Open `chrome://extensions` or `edge://extensions`.
5. Turn on **Developer mode**.
6. Choose **Load unpacked** and pick the extension folder.

Choose **Browser extension only** to write the files without the app. The popup says PowerGuard is not installed until you add the app.

Restart the browser if the popup cannot read PowerGuard. A browser reads the host list at startup.

## Alerts

The extension can show one alert for a low battery and one for an event that is due.

The alert is either:

- A small window. You can choose the look in **Browser alerts**.
- A browser notification.

It is never both. The alert has an **Open PowerGuard** button and a **Dismiss** button. The notification has the same message and a short beep.

A low battery and an event can each use a different alert choice.

## Vault

The Vault tab sends the master password to the local helper once. The helper returns only the login entries. The browser keeps them in memory for five minutes.

Secure notes and cards stay in PowerGuard. The helper never writes the vault. An app lock stops the browser from reading it.

An app lock stops the extension from reading the vault.

## Changing settings

The extension can change alarm, warning, update and look settings while PowerGuard is closed.

It cannot change settings while PowerGuard runs, because the app owns the files. Close PowerGuard first.

The full list of settings the browser may change is in [extension/README.md](../extension/README.md).

## Updates and repair

The extension ships inside `powerguard.exe`, in the same payload as the artwork and fonts.

- An update to PowerGuard replaces the files in `extension\`.
- Every start checks the files against the copy in the program and rewrites any that are missing or changed.

You do not need to update the extension on its own.

## Limits

- The extension needs the installed app for file data and the vault.
- It can read the status while the app runs.
- It can change settings only while the app is closed.
- It cannot open files on its own.
- It cannot replace the full app window.
- The vault tab shows logins only.
- Browser notifications follow the browser's notification settings.

## Security

The extension talks to the local helper over native messaging. The helper reads the files and returns data.

- The vault master password goes to the local helper only.
- The extension keeps vault entries in memory for five minutes.
- The app lock blocks the vault.
- The extension does not write the vault.
- Do not load an extension folder from an untrusted source.

## Related

- [extension/README.md](../extension/README.md)
- [Features](features.md)
- [Security and privacy](security-and-privacy.md)
- [Data and logs](data-and-logs.md)
