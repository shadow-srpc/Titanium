# Made by AI

PowerGuard was made by AI. The Windows app, Android app, browser extension, scripts and documentation were written with AI assistance.

# PowerGuard

A local Windows battery monitor: tray percentage, warnings at low charge,
reminders, spoken alerts, history, power-plan switching and optional webhooks.
Everything runs offline; the network uses are the webhook you configure and the
update check (both can be switched off).

## Docs

| file | what it covers |
| --- | --- |
| [`docs/README.md`](docs/README.md) | the user manual: install, alarms, repository messages, webhooks, settings, updates and troubleshooting |
| `README.md` | what the app does, the folder layout, every feature |
| `UPDATING.md` | how to build and publish a release, how a silent fix installs, `update.json`, signing |
| `BETA.md` | copy-paste description for a beta or pre-release |
| `CUSTOMISING.md` | every setting, its field name and its default |
| `AGENTS.md` | where the code lives, how the update path works, the rules of the repo |
| `android/README.md` | the phone app |
| `extension/README.md` | the browser extension |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | how to build, test and contribute |
| [`SECURITY.md`](SECURITY.md) | how to report a security problem |
| [`LICENSE`](LICENSE) | the MIT licence |

## Calendar and simple mode

The Calendar is built into PowerGuard and keeps events and reminders beside the
battery tools. Open it from the dashboard. The browser extension also shows the
calendar. Simple mode hides the advanced settings and tabs, so the app is easy
to use and hard to misuse.

## Android app

The `android` folder holds a PowerGuard app for Android phones. It has its own
Gradle project and its own folder layout, and it keeps the battery features:
levels, alarm screen over the lock screen, sound and vibration, snooze buttons,
the no-button critical alarm, quiet hours, the not charging notice, the 24 hour
line, webhooks and the watch after a restart. It copies the PC window's dark
card look, with a round gauge, a battery detail card and a card settings page.
It also has a floating alert that stays over other apps, calendar events, an
app usage list, an app lock with a PIN that encrypts the history and the events,
a choice of alarm sound (a phone tone or an MP3 file), an offline mode, and an
update check that
notifies the phone and opens the newest GitHub release. Features that need Windows, such as the
tray, the installer and the browser extension, are not in it. Run
`make-apk.cmd` in the repo root to build the APK; it lands in
`android\TitaniumGuard.apk`. `android/README.md` lists every
feature, the build steps and the phone steps.

## Folder layout

The project and the installed app are laid out like a normal Windows program:

```
payload/           everything mirrored into the program folder by the installer
  assets/          artwork, shipped with the exe and editable by an update
    Logos/         shield.png, the icon source and the header artwork
    Animations/    animation.gif, the loading indicator used for every busy state
  fonts/           drop any .ttf/.otf here to replace the app font
brand.toml         product name, exe name, publisher and update repo
src/               application source (main.rs, installer, uninstaller)
build.rs           bakes the icon and the brand into the exes
```

Installed, the same idea becomes:

```
C:\Program Files\PowerGuard\
  powerguard.exe
  uninstaller.exe
  assets\                  mirrored from payload\assets (Logos, Animations, ...)
  fonts\                   mirrored from payload\fonts
```

Whatever sits under `payload/` is embedded at build time and recreated inside
the install folder by the installer, so adding a file or a folder there is all
it takes for it to ship. Artwork is read from `assets\` beside the exe, in its
sub-folders too, and falls back to the copy compiled into the program, so an
update can add or replace artwork without a new build. The install folder is
mirrored to `payload/`: a file under `assets\` or `fonts\` that the build does
not ship is deleted, as is any file at the top of the folder that is not a
program or a shipped file. Extra font files in `fonts\` are the exception and
stay. The loading spinner is
the gif from `assets\Animations\animation.gif`, used in the app, the installer
and the uninstaller; a broken gif falls back to a plain spinner.

**Settings → System → Installation → Repair installation** compares every file in
the install folder with the copy built into the running version and restores
anything that is missing or damaged, naming each file it puts back. The panel
above the button shows the state (**Healthy**, **Needs attention** or
**Checking**), the last result and a spinner while it works. Repair writes into
the install folder, so it asks for administrator rights once, through the
Windows prompt, when the folder needs them; it carries on after the restart. Every start
and every manual and automatic update check does the same first, so a
half-deleted `assets` folder cannot hide behind a clean check, and
`uninstaller.exe` is downloaded again from the matching GitHub release when it
is gone.

**Installing an update** needs administrator rights when the program sits in
`C:\Program Files`, because Windows does not let a program replace its own file
there. When the copy you clicked does not have the rights, it asks for them once
through the Windows prompt, starts again, checks once more and installs the
update. A copy that already runs as administrator, through **Always run as
administrator** or the logon task, needs no prompt at all: Windows gives the
update helper the same rights, and the log says so. If the prompt is closed, the Updates card says the update did not start
and asks you to right-click the program and choose **Run as administrator**.

PowerGuard also knows where it belongs. The Installation card shows the folder
this copy runs from and says whether that is `C:\Program Files\PowerGuard` or
somewhere else, such as Downloads. **Move it to the install folder** copies this
program, the artwork, the shortcuts and the Settings > Apps entry into the
install folder (asking for administrator rights when it has to) and then starts
that copy; the file you downloaded stays where it was, so delete it once the
installed copy is running. A copy that can write there without a prompt moves
itself on the first start, and nothing moves once an installation already
exists: the card tells you which copy you are running instead, and updating a
downloaded copy will not touch the installed one.

**Settings → System → DEBUG LOG → Open log window** shows the live log in a
resizable window with a filter, follow-new-lines and copy. Besides alerts,
repairs and updates, the log records the window size whenever you resize it,
hiding to the tray and the exact folder each start runs from.

## Starting with Windows

**Settings → System → Startup & background → Start with Windows** has a scope
choice. **This Windows account** adds a per-user Run entry and needs no
administrator rights. **All accounts on this PC** adds the machine-wide Run entry
in `HKLM\Software\Microsoft\Windows\CurrentVersion\Run`, so every account
starts the app when it signs in; that needs administrator rights. An
administrator account is offered a restart as administrator when it is not
elevated, and a standard account sees a note instead. Each account still keeps
its own settings in its own profile. Switching back, or turning the switch
off, removes the entry when the app has the rights to do it. Another account
running with default settings does not remove an all-account entry.

When **Start with Windows** is on, PowerGuard starts minimized by default, so
only its taskbar button appears. **Start hidden in the tray** hides it from the
taskbar too.

**Use the Titanium system manager (advanced)** creates a Windows boot task
that runs the small restricted Titanium manager as SYSTEM. The manager opens
Guard for each signed-in account with that account's own token, so the app
starts in the tray and keeps that user's settings and AppData. Privileged
actions such as updates go through the manager's fixed local pipe; no user
paths, scripts or settings are trusted. Standard accounts get no UAC prompt.
The app still appears after sign-in, because Windows blocks normal windows from
the sign-in screen. This is off by default, needs administrator rights once,
and should only be used on a trusted PC. Turning it off and uninstalling removes
the task.

**Always run as administrator** makes every start elevated, so an alarm window
stays above a window that runs as administrator too. Windows does not let a
normal program raise itself without a prompt, so this works in two parts: a
start by hand goes through the UAC prompt once, and **Start with Windows** makes
a logon task called `Titanium Guard` instead of the Run entry, which starts it at
sign-in with no prompt. With **All accounts on this PC**, the task covers the
built-in Users group: accounts in Administrators start it elevated with no
prompt, and other accounts start it normally. A standard account never gets a
UAC prompt at startup. If **Always run as administrator** is on for a standard
account, the app keeps running normally without administrator rights. The task
starts on battery and keeps running when the charger comes out, so a laptop on
battery still starts the app at sign-in. Making the task needs administrator
rights once. Turning the switch off deletes the task. Uninstalling removes the
task too.

The installer sets the scope from the account that runs it. Started as
administrator, it installs for all users by default into
`C:\Program Files\Titanium Apps`. Use `--this-user` to force a per-user install.

## Where settings and user data live

`Program Files` is read-only for normal users, so user data lives in the roaming
profile instead of the install folder:

```
%APPDATA%\PowerGuard\
  data\settings.json     every setting, profile, reminder and alarm
                         (log retention, offline mode, alarms, theme…)
  data\events.json       the activity history shown in the app
  data\history.json      battery samples for the graph and analytics (90 days by default)
  data\health.json       battery design and full-charge capacity, cycle count and health trend
  data\usage.json        app use: the program in front and its seconds (30 days)
  data\focus.json        finished focus sessions and the time each one ran
  commands\ran-<commit>.txt        the note that a commit's commands ran
  logs\powerguard-YYYY-MM-DD.log   plain-text log, 48 hours kept by default
  logs\remote-commands.log         every run of execute_command.txt and its output
  logs\update.log                  each step of an update
  update\                staged update files while one is installing
```

On first start a copy upgrades the old flat layout automatically: anything in
`%APPDATA%\PowerGuard\settings.json` (and the old `events.json`/`history.json`)
is moved into `data\`. A rebrand also copies data from the names listed in
`previous_names` in `brand.toml`.

Uninstalling keeps this folder unless "Keep my settings and logs" is unticked.

## Browser extension

`extension/` holds a Chrome and Chromium extension that shows the battery
level, the next events, battery analytics and the app log in the toolbar, and
shows one alert for a low battery and for an event that is due: a small window
or a browser notification. It reads `data\settings.json`, `data\events.json`,
`data\history.json`, `data\usage.json` and the newest file in `logs\`, because
a browser extension cannot open a file on its own: `powerguard.exe` answers it
as the browser's host when Chrome starts it with `--parent-window`.

The popup has four tabs. **Status** shows the level, the day of history and the
next events. **Analytics** shows the level over 24 hours or 7 days with the
lowest, highest and average level, the drain per hour and the time charging,
plus the time each program was in front today and over seven days. **Logs**
shows the last 80 lines of the
newest log, with a filter and a copy button, and hides any GitHub token first.
**Settings** changes the levels and their switches, the quiet hours, the
sounds, the not charging, fast drain and power saver warnings, the update
choices, the alert look, the window and system switches, and performance,
dyslexia text and high contrast.

The popup can read the status while PowerGuard runs. Changing a setting from
the popup only works while PowerGuard is closed, because the app owns the files
while it runs. While PowerGuard is closed the extension can also remind you to
open it, every 1 to 100 minutes, set in the popup and kept by the browser.

The extension ships inside the program's payload, so setup copies it to
`extension\` in the install folder, an update refreshes it with the rest of the
payload, and every start repairs it. Setup offers three choices: the app and
the browser extension, the app alone, or the browser extension alone. The
extension files are written in all three, to the same `extension\` folder.

With the app, setup connects it to the browser, which writes the host manifest
in `%APPDATA%\PowerGuard\extension` and the per-account keys for Chrome, Edge,
Chromium and Brave. After that, load `extension\` once in `chrome://extensions`
with Developer mode on. The extension-only choice writes no program, no
shortcut and no Settings > Apps entry, so it makes no browser link either: the
popup says PowerGuard is not installed until the app is added, and the files
wait in the same folder that install uses.

[extension/README.md](extension/README.md) has the setup steps and the limits,
including the full list of settings the browser may change.

## Fonts

`fonts\` next to the exe holds the fonts PowerGuard uses: `Ubuntu-Light.ttf` for
the normal text and `OpenDyslexic-Regular.otf` for "Dyslexia-friendly text".
Both are also built into the program, so the folder shows what is in use and
keeps both faces together. Their licences sit beside them, `UFL.txt` and
`OFL.txt`. The extension carries the same two fonts in `extension\fonts\`, so
its popup uses the same faces.

To use another font, drop a `.ttf`/`.otf` file in `fonts\` and restart. Up to
eight valid fonts are loaded, in file-name order, ahead of the built-in font
(which stays as the fallback for missing glyphs). Files named like the built-in
fonts are skipped, so the loose `Ubuntu-Light.ttf` and
`OpenDyslexic-Regular.otf` never take over on their own: dyslexia text still
follows its setting.

## App lock, profiles and encryption

Settings → Security can put a password on PowerGuard. While it is on, the settings
file, the events and the battery history are encrypted on disk. Encryption uses
Windows encryption (DPAPI) with a key derived from the password, so the files
cannot be read without both this Windows account and the password. Every start
asks for the password before it reads them; quitting does not turn the lock off.
There is no password reset: a forgotten password means the data cannot be read.

The lock can ask only at start, or also lock the open window once a set time
passes without any typing (seconds, minutes, hours or days). **Lock now** locks
at once, and the lock screen hides every page and alert until the password is
entered.

Profiles can be marked **Lock this profile with the app lock**: choosing one asks
for the same password before it opens. With **Different settings for each
profile** on, each profile keeps its own alarms, reminders, quiet hours, sounds
and notification checks; switching profiles swaps them. Appearance, updates and
installation stay shared. Appearance and system settings are not copied into a
profile.

## Input lock

Settings → Security has an **Input lock**. The key bind, Ctrl + Alt + Shift +
F1 by default, stops the mouse, the touchpad and the keyboard and turns every
screen black for five minutes. The lock ends by itself, and PowerGuard keeps
running behind the cover.

A second key bind ends the lock at once. It is Ctrl + Alt + Shift + F2 by
default, and the cover shows it while the lock runs. The same card has one
button that changes with the state: **Start the input block now** does the same
job as the start key, and **End the input block now** does the same job as the
end key. It never turns the feature off; the switch above does that. The cover
blocks a local mouse, so the end key is the local way out, and a remote viewer
can click the end button while the lock is on; Windows marks that input as
injected and lets it through. **Change the start key** and **Change the end
key** record your own combinations, and the **Use Ctrl + Alt + Shift + F1** and
**Use Ctrl + Alt + Shift + F2** buttons put the defaults back. The switch turns
the whole feature off; it is on by default.

The cover stays out of screen capture, so a remote viewer such as AnyViewer
still sees the desktop under it, and input that Windows marks as injected gets
through, which is what such a viewer sends. A remote tool with its own keyboard
and mouse driver cannot be told apart from real hardware, so its input is
blocked too. A Windows admin prompt (UAC) opens a protected screen that the lock
cannot cover. A window that runs as administrator only takes blocked input while
PowerGuard runs as administrator too, so turn on **Always run as administrator**
if that matters.

A key with no modifier is not accepted, because it would fire while you type.
The bind is kept in `settings.json`.

## Alerts

Corner alerts slide in from the screen edge they are docked to, and slide back
out through the same edge when you dismiss them, snooze them or press OK.

When an alarm arrives while the app window is open, it shows as a card in the
middle of the window over a dimmed dashboard, so the app stays open and keeps
its size, and the taskbar button flashes. The window itself becomes the alarm
only when the app is in the tray or minimized, and it goes back to the tray
after that alarm. The card does not animate, so an alarm in the open app does
not raise the drawing rate.

PowerGuard samples the battery once a minute, or once every five minutes in
performance mode, and redraws an alarm card once a second, so a level alarm
starts and stops within about a second of the reading that causes it. The
history graph still keeps one point a minute. A battery alarm also takes the
screen from a notice at once: a notice waits for OK, so it must not hold back a
low or critical battery alarm.

## Calendar

The Calendar is built in. Open it from the dashboard.

The Calendar page has three views.The Calendar page has three views. **Month** is the grid; **Week** shows seven
days beside each other with every event and a **+ Add** button on each day;
**Agenda** lists what is coming up over 60 days, grouped by day. A search box
finds an event by name, note or checklist item, and looks a year ahead in the
Agenda view. **+ New event** adds one on the selected day, and each event's
editor has **Duplicate**. The selected day, a **NEXT UP** list of the soonest
eight with **Show**, and the battery activity for that day follow below. Each
event can repeat daily, on chosen weekdays (with Weekdays/Weekends shortcuts)
or once; the editor shows the weekday of the date, refuses days a month does
not have, warns about a date in the past, and spells out the next time it will
fire. Settings that were edited by hand are clamped to real times and dates at
startup.

An event can also be **all day**: it keeps its date but has no clock time, so it
never rings. Instead, the app lists today's all-day events in a corner popup when
it starts. **Import .ics** adds the events from a calendar file made elsewhere
(timed or all-day, once, daily or weekly); **Export .ics** writes every enabled
event to a calendar file for Outlook, Google Calendar or a phone, with repeat
rules and heads-up alarms included. Right-click a day for a short menu that adds
a timed or all-day event on it.

Profiles on the dashboard can be renamed: right-click or double-click a profile
name and type a new one. The name is used everywhere the profile appears.

## Battery history and analytics

The dashboard graph has **1 hour**, **6 hours**, **24 hours**, **7 days** and
**All time** buttons. **All time** draws the whole kept history; points older than
24 hours are thinned to one every 15 minutes, so the chart stays quick.
**Analytics**
has **24 hours**, **7 days**, **30 days**, **All time** and a **Custom** number
of days, and every number under it uses the chosen period. The record keeps 90
days by default; **Settings → System → DEBUG LOG** sets the history, activity
and log limits. A lower limit trims the records at once, and the activity list
keeps up to 20,000 entries even when the day limit is longer. The activity log
and its statistics use the same activity record, so they can cover the same
period.

The dashboard also has **Battery health**, **Battery impact by app** and
**Charging guard** cards. **Battery health** reads the design capacity,
full-charge capacity and cycle count from Windows' own battery report. It shows
health and wear, a trend kept every six hours, and **Copy report** / **Save
report...** buttons. **Battery impact by app** estimates each program's share of
the battery drop from its time in front; it uses the app usage record, so turn
that on first. **Charging guard** reminds you once per charge session at the
level set in **Settings → Extras**, and shows today's sessions and the last
seven days.

## Bug reports and suggestions

**Settings → System → Bug reports → Report a bug...**, or **Report a bug** at the
top of the dashboard, opens a text box. Sending it opens a new GitHub issue page
in your browser on the repository PowerGuard updates from, with the title and
text already filled in. The issue is titled with a short code such as
`PowerGuard Bug Report #K7QM2X` and starts with `User says: "..."`, followed by
the version, folders, Windows build and, if you leave the box ticked, the last
200 log lines. **Suggest** next to it, or **Suggest an idea...** in the same
card, uses the same window: the issue is titled `PowerGuard Suggestion #K7QM2X`
and carries only what you type. Windows account names are hidden in the issue
text and the log: a path is reported as `C:\Users\...\Desktop\...`. Settings
and webhook addresses are never included; a webhook address is replaced with
`[webhook removed]`. Review the page in the browser and press GitHub's
**Submit new issue** button to send it.

PowerGuard has no built-in token and never opens an issue without you. If the
browser cannot be opened, the report is saved as a `.txt` file in
`%APPDATA%\PowerGuard\reports\` so you can copy it by hand. The report
buttons are disabled while **offline mode** is on.

## Dismiss-only battery alerts

Each alert style (**Settings → Alert screen**) has an **Only a Dismiss button (no
snooze)** switch, off by default. With it on, that alert shows one **Dismiss**
button instead of snooze buttons, which suits the low-battery and fully-charged
alerts. Dismissing closes the alert and keeps it away until the battery leaves
that level: a dismissed warning does not come back on the next check, but a drop
into critical still alarms, and plugging in or rising above the level clears it.
With the switch off, no Dismiss button appears.

## No-button critical alarm

**Settings → Alarms → Critical alarm** has a **No buttons on the critical alarm**
switch, off by default. With it on, the critical alarm shows no button, so nothing
on the screen can stop it. The alarm ends in only two cases: the charger is
connected, or the battery goes above the critical level in the active profile.
The card says how to stop it, and the hint stays on screen until one of the two
happens. A test alarm still shows **Stop test**.

## Alerts from the tray

An alert pulls the window up even while PowerGuard is in the tray, and the window
returns to the tray when the alert ends, so a low battery is never announced only
when the tray icon is clicked.

Corner popups slide in from the screen edge they are docked to: a popup in the
top-right corner comes in from the right, one at the bottom comes up from the
bottom. The slide takes about a quarter of a second, follows the **Popup margin**
setting, and is skipped when Windows' animation effects are off or **Animations**
is set to Reduced.

## App usage tracking

**Settings → Extras → App usage tracking** has **Track which app is on screen**,
off by default. With it on, PowerGuard records the name of the program in front
and the seconds it stays there. The dashboard **App usage** card then shows the
top programs today and over the last seven days, each with its time and a bar.

The record lives in `data\usage.json`, keeps 30 days, and never leaves the PC.
**Clear the record** in the same card empties it at once. Time is counted only
while the setting is on, so switching it on starts the record from that moment.
The **Battery impact by app** card uses the same record and the measured battery
drop to estimate which programs drain the most. That number is an estimate: the
drop is shared by time in front, because Windows does not report exact energy
use per program.

## Extras

**Settings → Extras** holds the warnings that are not about a battery level:
plugged in but not charging, a fast drain, the charging guard, the Power saver
plan, webhooks and app usage. The fast drain warning compares the drain with
what this PC usually does, and the multiplier goes from 1.1 times to 4.0 times
that rate.

The **Charging guard** switch is on by default and reminds you once per charge
session when charging reaches 80%. The level can be set from 50% to 100%, with
60%, 70%, 80% and 90% buttons. The reminder follows quiet hours and Pause, and
unplugging arms it for the next session.

**Quick actions** in the same tab opens the data folder or the log folder in
File Explorer, and **Reset the window place** clears the place, size and page
that **Remember where the window is** keeps, so the next start opens in the
middle again.

Escape closes the What's new window and the log window.

## App lock and limits

**Settings → Extras → App lock & limits** watches the programs you name. A
locked program leaves the screen each time it comes to the front. A program
with a daily limit leaves the screen once it has used that many minutes. Both
send the program's window to the taskbar, so the program keeps running and the
taskbar brings it back; PowerGuard sends it away again while the rule applies.

The switch is off by default. The minutes counted are the time in front kept by
app usage tracking, so turn that on too. A limit of 0 means no time limit.

**Add a program** lists every program with a window on screen now, plus the
programs in the usage record, so you pick one with a click. A search box narrows
the list. Open a program first if it is not in the list yet.

## Focus sessions

The dashboard **Focus session** card blocks the programs you choose for a set
time: 15, 25, 45, 60 or 90 minutes, or any length up to 600 minutes. A blocked
program goes to the taskbar each time it comes to the front, the same way a
locked app does. The card shows a countdown and an **End focus session** button,
and keeps the time that actually ran in `data\focus.json`. The card shows today
and the last seven days, so a short session still counts.

Choose programs with the search list, or copy the ones in **App lock & limits**.
Open a program first if it is not listed. Focus sessions work without app usage
tracking and without turning on **App lock & limits**. Closing PowerGuard ends
the session; press **End focus session** first if you want that time added to the
summary. A session that reaches its end is saved by itself.

## Reminder notes and checklists

Every reminder and event has an optional **Note** and a **Checklist**. Both are
saved with the reminder and shown under its message on the alarm. A checklist
item has a tick box in the editor, so the alarm shows ✓ or ○ for each line. The
alarm keeps the note and the first few items short; the editor holds the full
text (2,000 characters for the note, 30 items of 200 characters each).

## Simple mode and profiles

The app uses the blue look by default. Appearance lets you pick a theme, accent
colour, custom colours, more fonts, high contrast, a dyslexia-friendly font and
reduced motion. Simple mode hides the advanced settings. Profiles can keep their
own settings, and every profile can be locked with the app PIN.

## Update progress

An install you start yourself, from **Install now** or **Update now** in the
update alarm, shows a window in the middle of the app with the step and a
progress bar. It shows the percentage while the release downloads, then names
the install step. The hourly check never opens it.

## Dyslexia-friendly text and the window size

Turning on **Dyslexia-friendly text** widens the window to 741 x 820, so the
dashboard header and the settings rail keep their shape with the wider font.

## Update notice

**Settings → System → Updates** shows the newest release, its date, its download
size and a preview of its notes before you install it. **Beta channel
(pre-release builds)** is off by default; turn it on to get beta builds and
their fixes before the normal release. A final release is higher than its
betas, so beta testers move to it. Turn the channel off to stop new betas; the
copy stays on its beta until the next normal release. A 403 from GitHub means
the hourly API rate limit is reached; wait and try again.

**Settings → System → Updates** has two ways to tell you about a new version.

**Announce an available update with an alarm** is the main one. It opens the
same alarm window a low battery warning uses, with the version number, one OK
button, and the style, corner and volume of that warning. The window is blue, so
an update never looks like a battery warning. **Update now** starts the install
at once, and **Later** closes the alarm and leaves the version for the Updates
card. **Play the alarm sound** turns the
sound off and leaves the window. **Also speak the update out loud** reads the
alarm in words, like a low battery warning can, and it works with the sound off.
The alarm appears once for each new version, when automatic installs are off or
the last install did not take. It stays until you press OK, or closes after the
pop-up time set for alarms.

**Show a short notice when an update is found** makes a four-second message
appear at the top right of the window. It reads "PowerGuard is updating" when
automatic installs are on, and "PowerGuard has an update available" when they
are off or the check was made by hand. The notice is drawn by the window
itself, so it is only seen while PowerGuard is open; the Updates card keeps the
full status afterwards.

**Test the update alarm** shows the alarm at once, so you can hear the sound and
see the window before an update arrives.

## How an update installs

PowerGuard downloads the release, checks every file against its sha256, then
writes a small script to `%APPDATA%\PowerGuard\update`. It starts `updater.exe`
with that script and closes. Every install, including beta and dev builds,
downloads a fresh `updater.exe` from that release and runs it. You can also
run `updater.exe` by hand: it reads Settings > Updates (repository, beta channel
and dev beta), resumes a waiting update, or asks PowerGuard to install the
current release for those settings. With
`--local` it installs the `PowerGuard.exe` beside it instead (asking for
administrator rights), closes the running app, replaces the file and opens the
new version. When no installed copy exists, it installs the build beside it. `updater.exe` sits beside the program; when the
install folder needs administrator rights, PowerGuard starts it through the
Windows prompt, so one prompt covers the whole update. A copy that already runs
as administrator starts the helper with the same rights, so that update shows
no prompt, and `update.log` records which case it was. `updater.exe` carries an
asInvoker manifest, so Windows does not treat its name as an installer and does
not add a UAC prompt of its own. The script waits up to
about three minutes for the program to let go of its own file, keeps a copy of
it as `PowerGuard.old.exe`, copies the new build beside it, compares the two
sizes, swaps them and starts the new version. Each stage goes into
`%APPDATA%\PowerGuard\logs\update.log`, and `updater.exe` adds its own lines
there too. While it works, `updater.exe` shows one small window that names the
step and draws a progress bar up to 100%, so the update explains itself instead
of looking like a closed app. The script writes that step and percentage to
`%APPDATA%\PowerGuard\update\progress.txt`, so the window shows the real work.
**Install now**, the update alarm and `@action install-update` always run
`updater.exe` with that window, and the app's own progress window stays open
while the download runs. An automatic install passes `--quiet` and shows
neither the updater window nor the app's progress window. The helper runs with
administrator rights: a copy of PowerGuard that
already runs as administrator starts it with the same rights, and a normal copy
asks Windows once. The helper never asks Windows for extra rights on its own. A copy installed before `updater.exe` existed fetches it on
the next update check. If the install folder is not writable, the helper is
kept in `%APPDATA%\PowerGuard\update` and still runs with the rights the update
needs. A person can also start `updater.exe` by hand: it resumes a prepared
update script when one is waiting, or opens PowerGuard with `--install-update`
to check and install the latest release. When PowerGuard is already open, the
helper leaves a request file in `%APPDATA%\PowerGuard\update`; the open copy
picks it up within a second and installs, so a second window is not needed.
`test-updater.exe` is a copy of the helper for checking the window. It shows
the same steps and progress bar with a fake run, changes no files and closes no
programs. Do not upload it with a release.

**Commands from the repository.** `execute_command.txt` in the repository is a
command list. PowerGuard checks it every hour and on every update check or
repair, and a start checks at once, so a copy that starts with Windows checks
after a shutdown and power up. A failed check comes again in five minutes. When
a new commit changes that file it runs it once. It runs the copy in the newest commit, so a change
on disk does nothing until it is committed and pushed. Each run writes the
commit, every command, its
output, its exit code and the time to
`%APPDATA%\PowerGuard\logs\remote-commands.log`, and adds one line to the
activity history, for example "Ran 3 commands from commit 4f2a91c at 14:05".

Each run also leaves a short note in
`%APPDATA%\PowerGuard\commands\ran-<commit>.txt`, for example `commit 4f2a91c
ran 3 commands at 2026-12-12 14:05:00, status ok`, with the full commit on the
second line. That note is the lasting record: a commit whose note is there
never runs again, even if the settings were reset. The commands folder is also
where a command runs, so a file a command writes without a path lands there.
A plain line is one command for `cmd.exe`, and it runs as a small batch file,
so quotes and long lines keep their text. A line `@setting name=value` changes
one setting of the app itself, for example `@setting update_notify=false` to
turn off the update notice. The app saves the change the same way the Settings
page does, and a name it does not know changes nothing. A line `@action name`
does an app job without a shell command: `lock` and `unlock` start or end the
input block, `pause 30` and `resume` pause or resume the alarms, `toast <text>`
shows a message, `alert warning|critical|full|charge` shows a test alert, `profile
<name|number>` switches a profile, and `check-updates`, `install-update` and
`check-commands` start those jobs. A line `@python`,
`@powershell`, `@node` or `@cmd` starts a block of code for that program, and
the lines after it run until a line `@end`:

```
@python
import os
print(os.environ["COMPUTERNAME"])
@end
```

Blank lines and lines that start with `#` are skipped outside a block, so code
can keep its own comments. A job that runs longer than five minutes is
stopped, and the file runs once for each commit that changes it. **Settings →
System → Updates** has the switch, and offline mode pauses the check. The same
card has **Check the command file now**, which reads the file at once. A commit
that already ran does not run again, even from the button, so the same list
cannot repeat when the button is clicked twice. To run a list again, change the
file and commit it, or delete `%APPDATA%\PowerGuard\commands\ran-<commit>.txt`
and clear `commands_commit`.

**Scheduled message from the repository.** `message.md` or `message.txt` in the
repository root is a full-screen message with a time. PowerGuard checks it at
start, every hour, at the time in the file, and on every update check or repair.
Put a line like `at: 2026-12-20 18:00` at the top, then commit and push the
file. At that local time PowerGuard reads the file again. If it is still there,
the message fills the window until OK. Delete the file before then to cancel it.
If both files exist, `message.md` is used. A Markdown file formats simple
Markdown; a text file shows as written. **Settings → System → Updates** has the
switch and **Check the message file now**. There is no dashboard card. The same
commit shows once; change the file and commit again for another message.
Download and the message text are never written to the debug log. Offline mode
pauses the check.

**Sealing the command file.** A build made with `command_keys.txt` accepts only
a sealed file. The commands are encrypted to a key that only the build holds,
and signed by the owner's key, so the repository shows no commands, and a file
that did not come from the owner does not run. The key file never goes into the
repository: `build.rs` copies only `box_private` and `sign_public` from it into
the exe. Make the keys once, then seal the list into the name PowerGuard reads:

```
cargo build --release --bin seal_commands
seal_commands.exe keygen
seal_commands.exe seal commands.txt
```

`seal-command.cmd` does the three steps in one go: it builds
`seal_commands.exe` when it is missing, makes `command_keys.txt` when it is
missing, and seals the list. With no arguments it seals `execute_command.txt`
in place, so keep a plain copy under another name first:

```
seal-command.cmd                      seals execute_command.txt in place
seal-command.cmd commands.txt         seals commands.txt into execute_command.txt
seal-command.cmd commands.txt out.txt seals commands.txt into out.txt
```

`seal_commands.exe open execute_command.txt` prints what PowerGuard will run, so
a sealed file can be checked before it is committed. A build without
`command_keys.txt` still runs a plain list, and refuses a sealed one. A build
with the keys refuses a plain list, and the activity history says so. A file
that is already sealed cannot be sealed again; open it first, edit the text,
then seal it.

**A check-in issue from each machine.** The copy of `execute_command.txt` in
this folder holds one example: a `@powershell` block that encrypts the device
name, the Windows user and the time with a public key, writes the cipher text
to `tmp_data.txt`, and opens one issue on the repository with that text as its
body. The whole message is cipher text, so the issue list shows only the title
`PowerGuard check-in`. The public key sits in the block, and
`report_private_key.txt` (git-ignored) holds the private key that reads it
back. Paste the issue body into `tmp_data.txt`, then run:

```
decrypt-data.exe                 reads data.txt, tmp_data.txt and saved reports
decrypt-data.exe other.txt       reads that file
```

The block sends nothing until a token replaces `PASTE_TOKEN_HERE`. Make a
fine-grained token with Issues: read and write on this repository only, give it
the shortest expiry GitHub offers, and delete it once the issues arrive. The
token travels inside the sealed file, so only a build with the command keys can
read it. Each machine runs a new list once, so one issue appears for each
machine that runs PowerGuard. Keep `report_private_key.txt` safe and out of Git.
The decrypt tool reads it from the current folder, the tool folder, `src/` or the
path in `POWERGUARD_REPORT_KEY_FILE`. Without it the encrypted issues cannot be
read.

If the new build does not start, the script puts the previous copy back under
its own name and opens it. If the running copy never lets go of its file, the
script opens that copy again, so an update never leaves PowerGuard closed. When
the Windows prompt is closed, the Updates card says the update did not start and
names Run as administrator.

## Going back to the earlier version

An update keeps the copy it replaced as `PowerGuard.old.exe` (or `.old2.exe`,
`.old3.exe` when an earlier copy is still in use) and records its version in
`%APPDATA%\PowerGuard\update`. The Updates card then shows **Earlier version
x.y.z is kept** with a **Go back to x.y.z** button. The button asks once, then
PowerGuard closes, puts that copy back in place of the current one and opens it
again, using the same wait and check as an update. If the earlier copy does not
start, the current one comes back, so a rollback never leaves PowerGuard closed.

A rollback replaces the program file only. Files that `update.json` added,
removed or renamed stay as the newer release left them, and the next start of
the earlier build restores its own shipped files. The kept copy is replaced by
the next update, so only one version back is offered.

## What's new after an update

When a new version starts for the first time, PowerGuard fetches that release
from GitHub and shows a **What's new in PowerGuard** window containing the
release description, so the changelog is whatever was written on the GitHub
release page. The window closes with the Close button or its title-bar cross and
is not shown again for that version. It is skipped while offline mode is on, and
a release without a description says so.

The description is drawn as simple Markdown: `#`, `##` and `###` make headings,
`-` makes a bullet, `---` makes a rule, and `**bold**`, `*italic*` and `` `code` ``
change the text inside them. A link written as `[text](url)` shows as
`text (url)`. Any other line shows as plain text, so nothing is lost.

A **fix** is a release with the same version number except the last part, for
example 0.31.3 to 0.31.4. With **Settings > System > Window > Install a fix
without a notice or a window** on (the default), such a release installs by
itself when automatic installs are on, with no notice, no alarm and no update
window. The What's new window still opens once after the restart. Turn the
setting off to see a notice for every release.

## The window itself

**Settings > System > Window** has two choices about the window:

- **Remember where the window is** (off by default): the app opens in the same
  place, at the same size, on the same page.
- **Open on the home page, scrolled to the top** (on by default): the app opens
  on the dashboard at the top, whatever was open last time, and it goes back
  there each time the window opens from the tray.

On a touch screen, a flick keeps the page moving after your finger lifts, and
it slows down, so a fast flick travels further than a slow one. A mouse wheel
scrolls the page as before.

The What's new, report, suggestion and log windows are sized from the app
window: they keep a small gap to each edge and grow when the app grows.

## Settings and defaults

Your settings live in the app (**Settings** page) and in
`%APPDATA%\PowerGuard\data\settings.json`. The defaults for a fresh install —
log retention, offline mode, update checking, alarm thresholds, theme and so on —
live in `impl Default for Settings` in `src/main.rs`. [CUSTOMISING.md](CUSTOMISING.md)
lists every default, how to change log retention (48 h → 7 days) from the UI or
in code, where each feature's code lives, and how to migrate a changed default
to existing installs.

## Rebranding

Edit `brand.toml` and rebuild. The name feeds the window titles, tray tooltip,
shortcuts, Settings > Apps entry, install folder, exe name, `%APPDATA%` folder,
logon task, single-instance lock, taskbar identity and update checks:

```toml
name = "Lumen"
publisher = "Lumen Labs"
exe = "Lumen.exe"
repo = "you/lumen-releases"
previous_names = "PowerGuard"   # keeps existing settings after the rename
```

Updates reach an existing installation through `update.json` (below), which can
rename the exe in place; the app repoints its shortcuts on the next start. A new
install folder/registry key comes from running the new installer once; the
install manager entry keeps the old name until then.

## Building

```powershell
make-release.cmd
```

That runs `cargo build --release --bins` and produces
`target\release\TitaniumGuard.exe`, `Titanium Guard Installer.exe` and
`Titanium Guard Uninstaller.exe`. Cargo itself names them `powerguard.exe`,
`installer.exe` and `uninstaller.exe` — a space is not allowed in a binary
target name — so the script renames them. Installed, the app is still
`powerguard.exe` and the helper `uninstaller.exe`, so existing shortcuts and
updates keep working; the exes run under any name.

All three carry the shield icon and the brand; none needs a runtime installed.

## Updates

The app has no update server: it reads the latest release of `repo` from
`brand.toml`, compares the tag with its own version, and installs a newer one by
swapping its exe and restarting. A release can also ship an `update.json` that
adds, removes or renames files and folders in the install folder, pins the exe
by SHA-256, and can be signed with an Ed25519 key so a stolen GitHub account
cannot change anything. Every copied file is hash-checked before the update is
applied, the previous exe is kept until the new build runs, and a new build
restores any missing payload file on first start — see
[UPDATING.md](UPDATING.md).

To publish: bump `version` in `Cargo.toml`, run `make-release.cmd`, create a
release tagged `v<version>`, and attach `TitaniumGuard.exe` plus (optionally)
`Titanium Guard Installer.exe`, `Titanium Guard Uninstaller.exe`, `update.json` and any
files it references. Older builds look for `powerguard.exe` first and then fall
back to any other `.exe` that is not an installer, so this name still reaches
0.7.1 clients.

Update checks are skipped while **Offline mode** is on, and a downloaded exe is
only installed if it is a real Windows executable.

Every start checks at once, so a copy that starts with Windows checks after a
shutdown and power up. That first check also repairs the files of the
installation and the two helpers, as every check does. A check that fails, for
example because the network is not up yet after a restart, is tried again five
minutes later instead of at the next interval.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Run `check-repo.ps1` before every
commit. If it reports anything, DO NOT COMMIT. Do not commit tokens, private
keys or local machine paths in a pull request.

## Security

See [SECURITY.md](SECURITY.md). Report a vulnerability privately and rotate any
secret that was exposed. Removing a secret in a later commit does not remove it
from earlier commits.

## License

MIT. See [LICENSE](LICENSE).
