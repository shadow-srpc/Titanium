# Made by AI

This browser extension was made by AI.

# PowerGuard browser extension

A Chrome and Chromium extension that shows the battery level, the next events,
battery analytics and the app log from PowerGuard. It shows one alert when the
battery goes low or an event is due: a small window or a browser notification,
never both. It changes alarm, warning, update and look settings while
PowerGuard is closed.

The popup has four tabs: **Status**, **Analytics**, **Settings** and **Logs**.
Version 0.4.0 added the tabs, the analytics, the logs and the extra settings.
Version 0.4.1 added the alert window, the 7 day history and clearer messages when
a change is refused. Version 0.5.0 added the ring gauge, three facts, a gradient
chart, icon tabs, grouped settings cards, app badges, log filter chips and a
calmer dark and light theme. Version 0.5.1 fixed the double alert and added a
separate button for the low battery and event alerts. Version 0.40.0 moved the
popup and alert window to the Windows 11 look. Version 0.41.4 uses the PowerGuard
blue look by default and adds the **Glass** setting with **Off**, **Acrylic** and
**Hyper Glass**.
The browser extension was made by AI.

## How it gets the data

A browser extension cannot open a file on the PC. So the extension talks to
`powerguard.exe` over stdin and stdout (Chrome's native messaging), which Chrome
starts with `--parent-window`. The program reads these files and returns what
they hold:

| File | The extension uses |
| --- | --- |
| `%APPDATA%\PowerGuard\data\settings.json` | the active profile (`warn`, `crit`, `full` and their switches) and every calendar event |
| `%APPDATA%\PowerGuard\data\events.json` | the newest 20 activity entries |
| `%APPDATA%\PowerGuard\data\history.json` | the last battery sample, used only when Windows cannot give a level |

The live battery level comes from Windows itself, so the extension still works
while PowerGuard is closed. When PowerGuard is open, both use the same numbers.

The extension reads, it never writes. It does not change the settings or add
anything to the files.

## Setup

The setup program does the whole job. Choose **PowerGuard and the browser
extension** on the Options page and it:

1. copies the extension files to `C:\Program Files\PowerGuard\extension\`,
2. points Chrome, Edge, Chromium and Brave at the installed `powerguard.exe`,
   which answers the extension when the browser asks for data.

Then load the extension once in the browser:

1. Open `chrome://extensions` (or `edge://extensions`).
2. Turn on **Developer mode**.
3. Choose **Load unpacked** and pick `C:\Program Files\PowerGuard\extension`.

Choose **Browser extension only** if you want the browser part first. Setup then
copies the same files and nothing else: no program, no shortcuts and no
Settings > Apps entry. It makes no browser link either, because no program is
there to answer the browser, so the popup says that PowerGuard is not installed
until you install the app. The folder is the one a later install uses, so the
extension stays where it is.

Nothing else is needed. The ID is fixed by the `key` in `manifest.json`, so the
browser link works before the extension is loaded, and it stays the same if the
folder moves.

A browser reads the list of hosts when it starts, so restart it if the popup
says it cannot read PowerGuard.

### From this folder (development)

The files here are the source. To use them without installing:

```
cargo build --release --bins
powershell -NoProfile -ExecutionPolicy Bypass -File extension\native-host\install-host.ps1
```

Load this `extension` folder unpacked, as above. The script needs no
administrator rights. It has the extension ID built in; pass `-HostPath` to use
another copy of the program, or `-Remove` to undo it. Without `-HostPath` it
points at `target\release\powerguard.exe`.

## Updates and repair

The extension ships inside `powerguard.exe`, in the same payload as the artwork
and fonts. So:

- an update to PowerGuard replaces the files in `extension\`, the same way it
  replaces `assets\`;
- every start checks those files against the copy in the program and rewrites
  any that are missing or changed, and the **Settings, System, Updates** card
  reports how many files it checked;
- the installer's **Repair** does the same on demand.

A browser keeps using the copy it loaded, so press the reload arrow on the
extension card after an update. The files change under the same folder and the
same ID, so nothing else is needed.

## What it does

- Four tabs: **Status**, **Analytics**, **Settings** and **Logs**.
  The popup opens on the tab you used last.
- The toolbar icon shows the battery percentage and changes colour at the low
  and critical levels.
- One alert when the battery reaches the **low** level and one when it reaches
  the **critical** level, using the levels of the active profile. The alert is
  a small window or a browser notification, set in **Browser alerts**. Plugging
  in clears the level, so the next drop alerts again.
- One alert when a calendar event is due, for events that are switched on and
  have a time. All-day events are listed in the popup and do not ring, the same
  as in PowerGuard.
- The popup shows a battery ring with a glow, the level, the levels of the
  active profile and where the level came from.
- Three facts under the ring: the time left from Windows, the drain per hour
  from the last day of samples, and the source of the level.
- A chart of the last 24 hours of battery samples from `history.json`.
- The next five events with the day, the clock time and a countdown.
- The last five activity entries from `events.json`, with a colour for each kind
  of event.
- An **Analytics** tab: the level over 24 hours or 7 days, the lowest and
  highest points, the average, the change, the drain per hour, the share of the
  time charging and the number of samples. It also lists the time each program
  spent in front today and over seven days, with friendly names such as
  "Visual Studio Code (VS Code)".
- A **Logs** tab: the last 80 lines of the newest PowerGuard log, with a filter
  and a copy button. GitHub tokens are replaced by `[hidden]` before a line
  leaves the app, so a token never reaches the browser page.
- A settings panel with cards for alarm, warning, update, appearance, look and
  window settings, described below, and a button that starts PowerGuard.
- One alert when PowerGuard is closed, asking you to open it, at an interval
  you choose.

Alerts repeat at most once for each level, and each event alerts once. The
popup uses the blue PowerGuard look by default and follows the system light mode
when Windows asks for it.

## When PowerGuard is closed

While PowerGuard is closed it cannot sound its alarms. The extension knows
this, because the host reports whether the app is running, so it can remind
you to open it:

- one alert, either the small window or a browser notification, with an **Open
  PowerGuard** button; the window and the notification both have one;
- no more often than the interval in the popup's **Every** box, which takes
  any number of minutes from **1** to **100** (60 is the default);
- the switch in the popup turns the reminder off, and it is separate from the
  low battery and event alerts, so turning those off leaves the reminder on;
- the first check after the browser starts reminds at once, and opening
  PowerGuard resets the timer so the next closure reminds again.

The reminder settings belong to the extension and are kept by the browser for
the signed-in profile, not in `settings.json`.

Low battery alerts still work while PowerGuard is closed, because the level
comes from Windows. The reminder is extra: it tells you that the app's own
alarms, snooze and quiet hours are not running.

## The look, glass, and profiles

The default dark look matches PowerGuard's blue theme: background `#0D1826`,
cards `#162232` and accent `#60CDFF`. A matching light blue look follows the
system light mode.

**Settings, Appearance** has the extension's own **Glass** choice:

- **Off** uses the flat blue look.
- **Acrylic** adds a soft frosted blue panel with a blurred backdrop and a soft
  edge highlight.
- **Hyper Glass** adds a clearer gloss, a stronger blur, a brighter edge and a
  light glow.

The glass choice is kept by the browser. It changes the popup and the alert
window at once.

The popup also follows the choices on PowerGuard's **Settings, System,
Accessibility** page, so both look the same:

- **Dyslexia-friendly text** uses OpenDyslexic, which ships with the
  extension, with a little more letter and line space;
- **Reduced motion** stops every slide and fade. On **Auto** the popup follows
  the browser's Windows setting;
- **High contrast** turns the popup black and white, with brighter accents and
  heavier edges.

The normal text uses Ubuntu Light, the same font as PowerGuard's window. Both
fonts ship in `fonts/` with their licences, `UFL.txt` for Ubuntu Light and
`OFL.txt` for OpenDyslexic.

The line under the Open PowerGuard button says which of these are on. These
are copies: change them in PowerGuard.

The Settings card starts with the profile. While PowerGuard is closed you can
choose another one, and the app uses it the next time it starts. Two cases
stay in the app:

- a profile that has the app lock needs its password, so the popup only marks
  it as locked;
- with **each profile keeps its own alarm settings** on, the alarm settings
  must move with the profile, so the popup leaves the choice to the app.

The app lock is not a browser setting. The popup shows when it is on, and you
unlock the data in PowerGuard.

## Changing settings from the browser

The settings panel can change these values:

| Control | Key in `settings.json` |
| --- | --- |
| Low battery level, and its switch | `profiles[active].warn`, `warn_on` |
| Critical level, and its switch | `profiles[active].crit`, `crit_on` |
| Fully charged level, and its switch | `profiles[active].full`, `full_on` |
| Quiet hours, and the two hours it runs between | `quiet_on`, `quiet_start`, `quiet_end` |
| Sound when plugged in or unplugged | `plug_sound_on`, `unplug_sound_on` |
| Plugged in, not charging warning and its delay | `notcharging_on`, `notcharging_minutes` |
| Fast drain warning, and the times the usual drain | `fastdrain_on`, `fastdrain_mult` |
| Power saver plan, and the level it starts at | `powerplan_on`, `powerplan_level` |
| App lock and limits, app use tracking | `app_guard_on`, `app_usage_on` |
| Update check, install, notice, alarm and quiet fixes | `update_check_on`, `update_auto_apply`, `update_notify`, `update_alarm`, `silent_fix_updates` |
| Minutes between update checks | `update_every_minutes` |
| Alert look: popup size, edge gap, text size, auto-close | `popup_scale`, `popup_margin`, `text_scale`, `popup_auto_close` |
| Alert look: pulse, battery bar, percentage, time left, clock | `pulse`, `show_bar`, `show_percent`, `show_time_left`, `show_clock` |
| Window and system: home page, tray, start with Windows, start hidden | `home_on_open`, `run_in_background`, `start_with_windows`, `start_hidden` |
| Performance mode, dyslexia-friendly text, high contrast | `low_perf`, `dyslexic_font`, `high_contrast` |

Numbers are clamped to the range the app uses, so a typo in the browser cannot
set an impossible value. The switch for each level is written to the profile.

Rules the helper follows, so a browser cannot damage the app's settings:

- **Only while PowerGuard is closed.** The app keeps its settings in memory and
  writes them back on every change and on exit, so a change made while it runs
  would be lost. The panel is greyed out with a line that says why.
- **Never while the app lock is on,** because the file is encrypted then.
- The critical level is kept below the low level, the same as in the app.
- Only the keys in the table are accepted. Any other key is refused.
- Every other setting in the file is left as it was. The file is written beside
  the real one and then renamed, so a failed write cannot leave half a file.
- When a profile keeps its own alarm settings, the quiet hours and the sounds
  are written to that profile as well as to the shared copy.

Start PowerGuard to use the new values. If the panel says the helper is not
registered, run the setup steps again.

## Alerts on screen

A Windows notification can wait in the Windows notification centre without
being shown, so an alert can be a small browser window instead: the title, the
message, an **Open PowerGuard** button, a **Dismiss** button and a short beep.
The window is on screen even when Windows notifications are quiet. A low
battery, an event and the closed reminder show one alert, either the window or
the notification, never both.

**Status, Browser alerts** has a **Turn off** button for the low battery and
event alerts, and a **Show a window and beep** switch that chooses the window
or the browser notification. The switch also sets how the closed reminder
appears. The closed reminder has its own switch in the **When PowerGuard is
closed** card, so turning the low battery and event alerts off leaves it on.

One alert window at a time: a new alert waits in a short queue and shows when
the last one is dismissed. Escape closes it.

## Analytics

The **Analytics** tab shows the same `history.json` samples the app draws, over
the last 24 hours or the last seven days. PowerGuard keeps a week of samples for
this. When it has less than a week, the 7 day chart shows all the samples it
has, and the line under the chart says how many days that is. Under the chart it lists the lowest,
highest and average level, the change over the range, the drain per hour, the
share of the time charging and how many samples there are.

Under that, **App use** lists the time each program was in front today and over
seven days, from `usage.json`. The newest day in that file counts as today. The
list needs **Track app use** to be on. Names read as people say them, so `code`
shows as Visual Studio Code (VS Code).

## Logs

The **Logs** tab shows the last 80 lines of the newest file in
`%APPDATA%\PowerGuard\logs`. The filter box narrows the lines, and **Copy** puts
them on the clipboard. A word that starts with `github_pat_`, `ghp_`, `gho_` or
`ghs_` is replaced by `[hidden]` before the line leaves the app, so a token in a
log line never reaches the browser.

## Limits

- **App lock:** while the lock in Settings, Security is on, PowerGuard encrypts
  the data files. The helper cannot read them, and the popup says the lock is
  on. Turn the lock off to use the extension.
- Quiet hours, snooze and the alert styles are not used by the extension when
  it alerts. It shows a browser notification and makes no sound; the settings
  panel only changes them for PowerGuard itself.
- Only the active profile is read. A profile that has its own settings changes
  the levels after you switch to it in PowerGuard, because the switch is saved
  in `settings.json`.
- The event notification comes at the event time, not `lead_minutes` early.
  A poll that runs late still alerts, up to 10 minutes after the event.
- A browser worker runs at most once a minute, so a notification can be up to a
  minute late.
- This folder is for testing and for a browser in developer mode. It is not on
  the Chrome Web Store.

## Security

The helper reads only the data files above. It only answers a browser extension
whose ID is in its manifest. It accepts no path from the extension. A change is
only written while PowerGuard is closed, only for the keys in the table above,
and only into `settings.json`; every other key is left alone. The helper does
not open a network port and starts only when the extension asks for data or
sends a change.

## Files

| File | Purpose |
| --- | --- |
| `manifest.json` | extension name, permissions and popup |
| `background.js` | polls the helper, shows the badge and raises notifications |
| `shared.js` | level and next-event arithmetic, used by the worker and the popup |
| `popup.html`, `popup.js`, `popup.css` | the popup, settings and glass appearance |
| `icons/` | toolbar and notification icons |
| `native-host/install-host.ps1` | development only: registers a host for the current account |
