# Getting started

This tutorial installs PowerGuard and gets one test alarm working. It takes about ten minutes.

## Before you start

You need:

- Windows 10 or Windows 11 on a laptop or tablet with a battery.
- The Titanium Guard installer, or the release file `TitaniumGuard.exe`.
- Administrator rights for the installer if you install to `C:\Program Files`.

PowerGuard keeps your data on this PC. It does not need an account.

## 1. Install PowerGuard

1. Run `PowerGuard Installer.exe`.
2. Choose one of the setup options:
   - **PowerGuard and the browser extension** installs the app and prepares the browser files.
   - **PowerGuard only** installs the app, shortcuts and the uninstaller.
   - **Browser extension only** writes the extension files without the app.
3. Accept the administrator prompt if Windows asks.
4. Finish the installer and start PowerGuard.

The installer puts the program in `C:\Program Files\PowerGuard` by default. It also makes a Start menu shortcut and a Settings > Apps entry.

If you already have PowerGuard, the installer can repair or replace it. Your settings stay in `%APPDATA%\PowerGuard`.

## 2. Look at the dashboard

The window has three areas:

- The left rail moves between the dashboard, Calendar and Vault.
- The dashboard shows the battery, the current profile, the graph and the main cards.
- The Settings button opens the settings pages.

The tray icon shows the battery percentage. Closing the window keeps PowerGuard in the tray by default. Use **Quit** in the tray menu to stop it.

## 3. Set your battery levels

1. Open **Settings > Alarms**.
2. Find the **Profile levels** card.
3. Set these values for the active profile:
   - **Warning**: the first low battery alarm. The default is 30%.
   - **Critical**: the urgent alarm. The default is 15%.
   - **Fully charged**: the alarm when the battery reaches 100%.
4. Turn each level on or off as you need.

A low or critical alarm fires while the charger is out. The fully charged alarm fires while the charger is in. Plugging in ends a low alarm.

Profiles let you keep different levels for different places, for example Home, Work and Travel. The dashboard profile buttons switch them.

## 4. Test an alarm

1. Stay in **Settings > Alarms**.
2. Use the test alarm button for the warning or critical style.
3. Check four things:
   - The alarm window appears.
   - The sound plays.
   - The snooze or dismiss buttons work.
   - The alarm closes when you choose the right button.

You can test the update alarm separately in **Settings > System > Updates**.

If you hear nothing, check the volume, the Windows sound device and the sound settings in PowerGuard. See [Alarms and reminders](alarms-and-reminders.md).

## 5. Choose how PowerGuard starts

Open **Settings > System** and decide:

- **Start with Windows** starts PowerGuard minimized when you sign in. Its taskbar button is there, but the window does not open on screen.
- **Start hidden in the tray** keeps it out of the taskbar too and puts it in the tray.
- **Always run as administrator** is useful if you want alarms over administrator windows or updates without a prompt. Standard accounts start normally and never get a UAC prompt. Administrator accounts get the prompt when they open the app by hand.
- **Use the Titanium system manager** is an advanced option for a trusted PC. A Windows boot task runs the small restricted Titanium manager as SYSTEM. It opens Guard for each signed-in account with that account's own token, so the app starts in the tray and keeps the user's settings and AppData. Privileged actions such as updates go through the manager's fixed local pipe; standard accounts get no UAC prompt. It needs administrator rights once to set up.
- **Keep logs for** sets how long the debug logs stay.

The defaults are safe for most PCs. You can change them later.

## 6. Try a repository message

PowerGuard can show `message.md` or `message.txt` from the repository full screen after a chosen time.

1. In the root of the repository, add `message.md` or `message.txt` with `at: 2026-12-20 18:00` at the top and the message below it. Use a time a minute or two ahead for a test.
2. Commit and push the file. If both files exist, PowerGuard uses `message.md`.
3. Open **Settings > System > Updates**. Turn on **Read scheduled messages from message.md or message.txt**.
4. Press **Check the message file now**. When the time has passed and the file is still there, press **OK** in the full-screen message.

There is no dashboard card. Delete `message.md` and `message.txt` from the repository before the time to cancel the message. See [Show a scheduled message](message-file.md) for the time format and limits.

## 7. Check for updates

Open **Settings > System > Updates**.

- **Check now** asks GitHub for the newest release.
- **Install now** downloads and installs a newer release.
- **Beta channel** is off by default. Turn it on only if you want pre-release builds.

An update does not touch your settings, history, vault or logs.

## What success looks like

You have finished this tutorial when:

- The tray icon shows the battery percentage.
- The dashboard shows the current level and the graph.
- A test alarm appears and closes when you choose a button.
- PowerGuard starts again after you quit and reopen it.

## Next steps

- [Set alarms and reminders](alarms-and-reminders.md)
- [Send alerts to webhooks](webhooks.md)
- [Show a scheduled message](message-file.md)
- [Settings reference](settings-reference.md)
- [Troubleshooting](troubleshooting.md)
