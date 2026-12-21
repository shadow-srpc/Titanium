# Settings reference

This page describes the settings pages and the defaults that matter most. For every field name, see [CUSTOMISING.md](../CUSTOMISING.md).

## How settings are stored

Your settings live in:

```text
%APPDATA%\PowerGuard\data\settings.json
```

PowerGuard writes the file when a setting changes and when the app exits. The app owns the file while it runs. If you edit it by hand, quit PowerGuard first.

A fresh install gets the defaults in `src/main.rs`. An existing file always wins, even after an update.

## Settings pages

| Page | What it controls |
| --- | --- |
| **Alarms** | Profile levels, snooze, critical alarm buttons. |
| **Reminders** | Bedtime and events and reminders. |
| **Sound** | Warning, critical, fully charged and security sounds, charger sounds, volume, speech. |
| **Alert screen** | Warning, critical, full and security alert style, popup and text look, extra info. |
| **Schedule** | Quiet hours, gentle mode, pause alarms. |
| **Extras** | Not charging, fast drain, battery saver, webhooks, charging guard, app usage, app lock and limits, quick actions. |
| **Security** | App lock, profiles, input lock. |
| **System** | Window, privacy and network, installation, updates, startup, appearance, accessibility, performance, bug reports, debug log, backup, reset, alarms above other apps, tamper protection, uninstall. |

## Important defaults

| Setting | Default | Field |
| --- | --- | --- |
| Keep logs | 48 hours (shown as 2 days) | `log_keep_hours` |
| Keep battery history | 90 days | `history_keep_days` |
| Keep activity and alerts | 90 days | `event_keep_days` |
| Offline mode | off | `offline_mode` |
| Check for updates | on, every 1 hour | `update_check_on`, `update_every_minutes` |
| Install updates automatically | on | `update_auto_apply` |
| Update alarm | on | `update_alarm` |
| Update alarm sound | on | `update_alarm_sound` |
| Update alarm speech | on | `update_alarm_voice` |
| Silent fix updates | on | `silent_fix_updates` |
| Commands from the repository | on, checked every hour | `run_remote_commands` |
| Scheduled message from the repository | on, checked every hour | `run_remote_message` |
| Start with Windows | off | `start_with_windows` (starts minimized by default) |
| Start scope | this account | `autostart_scope` (`ThisAccount` or `AllAccounts`) |
| Start hidden | off | `start_hidden` (starts hidden in the tray instead of minimized) |
| Always run as administrator | off | `run_as_admin` (with all accounts, elevates administrators and starts other accounts normally; standard accounts never get a UAC prompt) |
| Use the Titanium system manager | off | `start_as_system` (advanced: a boot task runs the restricted Titanium manager as SYSTEM. It opens Guard as the signed-in user in the tray and handles fixed privileged actions such as updates through a local pipe; needs administrator rights once) |
| Keep the window in the tray when closed | on | `run_in_background` |
| Input lock | on | `input_lock_on` |
| Quick timer buttons | 5, 10, 25 and 45 minutes | `timer_presets` |
| Remember the window place | off | `remember_window` |
| Open on the home page at the top | on | `home_on_open` |
| Warning level (Home) | 30% | `warn` |
| Critical level (Home) | 15% | `crit` |
| Fully charged level (Home) | 100% | `full` |
| Work profile | 40 / 20 / 80 | profile levels |
| Travel profile | 40 / 25 / 100 | profile levels |
| Not charging warning | on, after 10 minutes | `notcharging_on`, `notcharging_minutes` |
| Fast drain warning | off, 1.5 times usual drain | `fastdrain_on`, `fastdrain_mult` |
| App usage tracking | off | `app_usage_on` |
| Charging guard | on, at 80% | `charge_guard_on`, `charge_guard_pct` |
| App lock and limits | off | `app_guard_on`, `app_guards` |
| Focus session length | 25 minutes | `focus_minutes` |
| Power plan switching | off, at 20% | `powerplan_on`, `powerplan_level` |
| Theme | Match Windows | `theme` |
| Popup scale | 1.0 | `popup_scale` |
| Popup margin | 16 px | `popup_margin` |
| Webhooks | off | `webhook_on`, `webhook_urls` |
| Last shown repository message | commit of the message file already shown | `message_commit` |

## Alarms

The **Alarms** page sets:

- Warning, critical and full levels.
- On and off switches for each level.
- Snooze choices and the maximum number of snoozes.
- **No buttons on the critical alarm**.
- Profiles and their levels.

The **Alert screen** page sets:

- **Shows as**: sound and screen, sound only, or screen only.
- **Screen style**: whole screen, large window or corner popup.
- **Only a Dismiss button (no snooze)**.
- The corner position, message and colour.
- Popup size, distance from the edge, alert text size and auto-close time.
- Pulse and battery bar options.
- Extra info: battery percentage, time left and clock.

See [Appearance and accessibility](appearance.md) for the theme, font and accessibility controls.

Profiles keep their own levels. Up to 10 profiles are supported, including Home, Work and Travel.

## Sound

The sound page sets:

- The warning, critical and fully charged sounds.
- The plug and unplug sounds.
- The volume for each alarm and for charger sounds.
- Whether an alarm starts quiet and gets louder.
- The play count.
- Spoken alerts and the spoken message.

Spoken alerts use the alarm volume. The update alarm can also speak with its sound off. Pick a voice in **Settings > Sound > Alert voice**, or leave **Automatic** to choose an English Windows voice. The list comes from the voices installed in Windows. No extra files are needed.

## Schedule

The schedule page sets:

- Quiet hours start and end, as whole hours.
- What quiet hours do: screen only (no sound) or no alerts at all.
- Whether the critical alarm ignores quiet hours. It ignores both modes when this is on.
- Gentle mode: use a corner popup while a game, video or presentation is fullscreen.
- Pause alarms for 1 hour, until tomorrow morning, or until you resume.

Power plan switching is in **Extras > Battery saver**. Bedtime is in **Reminders > Bedtime**.

## Extras

The extras page sets:

- The not charging warning.
- The fast drain warning.
- Battery saver and power plan switching.
- Webhooks.
- The charging guard.
- App usage tracking.
- App lock and limits.
- Quick actions for the data and log folders.
- Reset the window place.

Focus sessions are on the dashboard, not in Settings.

## System

The system page sets:

- Window place and the home page.
- Privacy and network, including offline mode.
- Installation repair.
- Update check and install choices, and the beta channel.
- Start with Windows and start hidden.
- Always run as administrator.
- Appearance: theme and custom colours.
- Accessibility: animations, high contrast and dyslexia-friendly text.
- Performance mode.
- Bug reports and suggestions.
- Debug log retention.
- Backup, import and reset.
- Alarms above other apps.
- Tamper protection and the security warning.
- Uninstall.

The debug log card sets:

- **Keep logs for**: 1 hour to 365 days.
- **Keep battery history for**: 1 to 3,650 days.
- **Keep activity and alerts for**: 1 to 3,650 days.

The log time box accepts values such as `24h`, `7d` or `2 weeks 3 days`.

## Security

The security page sets:

- App lock on or off.
- The app-lock password.
- When the app locks: at start, after idle time, or both.
- Profile lock.
- Input lock and its two key binds.
- Always run as administrator.
- Tamper protection.

See [Security and privacy](security-and-privacy.md) for the limits.

## Profiles

Profiles keep separate alarm levels, reminders, quiet hours, sounds and notification checks. Appearance, updates and installation stay shared.

The dashboard profile buttons switch profiles. Right-click or double-click a profile name to rename it.

## Edit settings by hand

1. Quit PowerGuard from the tray.
2. Open `%APPDATA%\PowerGuard\data\settings.json` in a text editor.
3. Change the values. Keep the JSON valid.
4. Save and start PowerGuard.

Do not edit the file while PowerGuard runs. The app can overwrite your change.

Useful fields:

- `log_keep_hours`
- `history_keep_days`
- `event_keep_days`
- `update_every_minutes` (60 to 1440)
- `update_dev_beta`
- `update_dev_beta_fixes`
- `update_repo` (dev beta repository only; no default)
- `offline_mode`
- `run_in_background`
- `start_with_windows`
- `run_as_admin`
- `tamper_protection`
- `tamper_alarm`
- `tamper_terminate_threat` (best-effort close of an identified tampering program, off by default)
- `tamper_check_minutes`
- `tamper` (security alert style, output, window, colour, sound, voice and fallback message)
- `theme`
- `popup_scale`
- `popup_margin`
- `max_snoozes`
- `snooze_choices`
- `profiles[*].name`
- `profiles[*].warn`
- `profiles[*].crit`
- `profiles[*].full`

## Backup and reset

**Settings > System > Backup** has:

- **Export**: writes a settings backup.
- **Import**: reads a backup.
- **Reset all settings**: writes the defaults and loses your changes.

The vault is not included in a settings backup. Back up the vault separately if you use it.

## Related

- [CUSTOMISING.md](../CUSTOMISING.md) for every field and how to change defaults.
- [Data and logs](data-and-logs.md) for the folder layout.
- [Security and privacy](security-and-privacy.md)
- [Updates](updates.md)
