# Feature map

This page is a quick map of what PowerGuard does. Each feature links to a guide or to the source README for the exact controls.

## Battery and power

| Feature | Where it is | More |
| --- | --- | --- |
| Battery percentage in the tray | Tray icon and tooltip | [Getting started](getting-started.md) |
| Warning, critical and fully charged levels | Settings > Alarms | [Alarms and reminders](alarms-and-reminders.md) |
| Profile levels for Home, Work and Travel | Dashboard profile buttons | [Alarms and reminders](alarms-and-reminders.md) |
| Plug and unplug sounds | Settings > Sound | [Alarms and reminders](alarms-and-reminders.md) |
| Not charging warning | Settings > Extras | [Settings reference](settings-reference.md) |
| Fast drain warning | Settings > Extras | [Settings reference](settings-reference.md) |
| Charging guard at a chosen level | Settings > Extras | [Settings reference](settings-reference.md) |
| Power plan switch at a low level | Settings > Extras | [Settings reference](settings-reference.md) |
| Battery history and analytics | Dashboard graph and Analytics | [Battery history](battery-history.md) |
| Battery health and wear trend | Dashboard > Battery health | [Battery history](battery-history.md) |
| App use and estimated battery impact | Dashboard > Battery impact by app | [Battery history](battery-history.md) |

## Alerts and messages

| Feature | Where it is | More |
| --- | --- | --- |
| Full screen, popup and corner alarms | Settings > Alert screen | [Alarms and reminders](alarms-and-reminders.md) |
| Snooze, dismiss and repeat choices | Settings > Alarms | [Alarms and reminders](alarms-and-reminders.md) |
| No-button critical alarm | Settings > Alarms | [Alarms and reminders](alarms-and-reminders.md) |
| Quiet hours and pause | Settings > Schedule | [Alarms and reminders](alarms-and-reminders.md) |
| Spoken alerts | Settings > Sound | [Alarms and reminders](alarms-and-reminders.md) |
| Test alerts | Settings > Alarms | [Getting started](getting-started.md) |
| Reminders and bedtime | Settings > Reminders | [Alarms and reminders](alarms-and-reminders.md) |
| Calendar events | Calendar | [Calendar](calendar.md) |
| Scheduled message from the repository | `message.md` or `message.txt`; switch in Settings > System > Updates | [Message file](message-file.md) |
| Webhook alerts | Settings > Extras > Webhook notification | [Webhooks](webhooks.md) |
| Short update notice | Settings > System > Updates | [Updates](updates.md) |

## Windows app

| Feature | Where it is | More |
| --- | --- | --- |
| Tray menu and background running | Tray icon | [Getting started](getting-started.md) |
| Start with Windows (minimized by default) and hidden start | Settings > System | [Settings reference](settings-reference.md) |
| Remember window place and page | Settings > System > Window | [Settings reference](settings-reference.md) |
| Dyslexia-friendly text and high contrast | Settings > System > Accessibility | [Appearance and accessibility](appearance.md) |
| Custom colours and themes | Settings > System > Appearance | [Appearance and accessibility](appearance.md) |
| App lock and idle lock | Settings > Security | [Security and privacy](security-and-privacy.md) |
| Input lock | Settings > Security | [Security and privacy](security-and-privacy.md) |
| App lock and daily limits | Settings > Extras | [Focus sessions and app limits](focus-and-app-limits.md) |
| Focus sessions | Dashboard | [Focus sessions and app limits](focus-and-app-limits.md) |

## Built-in tools

| Feature | Where it is | More |
| --- | --- | --- |
| Calendar | Calendar page | [Calendar](calendar.md) |
| Password vault | Vault page | [Vault](vault.md) |

## Updates and commands

| Feature | Where it is | More |
| --- | --- | --- |
| Update check and automatic install | Settings > System > Updates | [Updates](updates.md) |
| Beta channel | Settings > System > Updates | [Updates](updates.md) |
| Update alarm and short notice | Settings > System > Updates | [Updates](updates.md) |
| Silent fix releases | Settings > System > Window | [Updates](updates.md) |
| Roll back one version | Updates card | [Updates](updates.md) |
| Commands from the repository | Settings > System > Updates | [Remote commands](remote-commands.md) |
| Sealed command file | `execute_command.txt` | [Remote commands](remote-commands.md) |
| Check-in issue from a machine | `execute_command.txt` example | [Remote commands](remote-commands.md) |

## Phone and browser

| Feature | Where it is | More |
| --- | --- | --- |
| Android battery and alarm app | `android/` | [Android app](android-app.md) |
| Android floating alert, calendar, vault, app lock | Android app | [Android app](android-app.md) |
| Browser status, analytics, logs and vault | Extension popup | [Browser extension](browser-extension.md) |
| Browser alerts for low battery and events | Extension settings | [Browser extension](browser-extension.md) |

## What PowerGuard does not do

- It has no account and no cloud sync.
- It does not send your battery history to a server.
- It does not watch other people's computers.
- It does not provide a hosted webhook receiver. You choose the webhook service.
- It cannot recover a lost vault master password or a lost app-lock password.

## Network uses

PowerGuard works offline. These features use the network, and each can be switched off:

- Webhook alerts that you configure.
- The update check and release download.
- Bug reports and suggestions sent to GitHub.
- The password and email breach checks in the vault (optional).
- Commands and the scheduled message file, from the repository, when their switches are on.

Offline mode stops the network features. See [Security and privacy](security-and-privacy.md).
