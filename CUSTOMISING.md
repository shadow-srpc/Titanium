# Made by AI

This guide was written by AI.

# Changing PowerGuard's settings and defaults

There are two different things people mean by "the settings", and they live in
different places:

| | What it is | Where it lives |
| --- | --- | --- |
| **Your settings** | The values this PC uses right now (alarms, theme, update options…) | The app's **Settings** page, saved in `%APPDATA%\PowerGuard\data\settings.json` |
| **The defaults** | What a fresh install starts with before anyone changes anything | `impl Default for Settings` in `src/main.rs` (plus `Levels::default()` and `default_profiles()`) |

Changing a setting in the app only affects that install. Changing a default in
the source only affects a **new** settings file — an existing
`settings.json` always wins. Both are covered below.

## Change something in the running app

Open the window, choose **Settings** in the left rail, then the relevant tab:

| Tab | Contains |
| --- | --- |
| **Alarms** | Warning / critical / full thresholds, alarm styles, repeat, snooze limits, quiet hours, hotkey |
| **Reminders** | Bedtime and calendar reminders, lead time, per-reminder alarms |
| **Sound** | Alert sounds, plug/unplug sounds, volume, spoken messages |
| **Look** | Theme and custom colours, popup size/margin, clock, pulse, text size, accessibility |
| **Schedule** | Power plan switching, quiet hours, bedtime behaviour |
| **Extras** | Webhooks, offline mode, performance mode, notifications |
| **System** | Updates, startup/background, debug log, backup/import/reset, administrator alarms, tamper protection, uninstall |

Every change is saved to `settings.json` immediately.

### Log retention (hours, or days)

**Settings → System → DEBUG LOG → "Keep logs for"**. It takes 1 hour to 365 days
(8760 hours) and defaults to **48** on a fresh install. The card shows the same
value in the largest units, up to three of them, so 48 hours reads as **2 days**,
30 hours as **1 day 6 hours**, 887 hours as **1 month 6 days 23 hours** and 8760
hours as **1 year**. A month counts as 30 days and a year as 365 days. Type the
time in the box instead of using quick buttons: `24h` becomes **1 day**, `7d`
becomes **1 week**, and `2 weeks 3 days` is accepted. Units are sec, min, hour,
day, week, month and year. The value is stored as `log_keep_hours` in
`settings.json` and applied at startup and every ten minutes while the app runs.

Under the hood that is `prune_logs(hours)` in `src/main.rs`: it deletes
`powerguard-YYYY-MM-DD.log` files in `%APPDATA%\PowerGuard\logs` that have not
been written for that many hours. Logs are written per day, so with 48 hours you
normally keep today's and yesterday's file.

The same card sets **Keep battery history for** (`history_keep_days`, default
90, 1 to 3650 days) and **Keep activity and alerts for** (`event_keep_days`,
default 90, 1 to 3650 days). The battery limit feeds the graph's **All time**
button and the analytics; the activity limit feeds the activity list and its
statistics. Both are clamped by `Settings::fix()` and applied at startup and
while the app runs. Lowering either limit trims the in-memory record at once,
and the activity list has a hard cap of 20,000 entries.

**Open log window** shows the newest 600 lines in a resizable window that
follows new lines, filters on any text and copies the visible lines with one
click. It reads the same files, newest last, so nothing extra is written: the
lines cover startup (folder, admin state, screen scaling, installation health),
the window size whenever it settles after a resize, tray hiding, alerts, repairs
(each restored or failed file by name), update checks and downloads.

### Editing settings.json by hand

1. Quit PowerGuard from the tray (**Quit**), or it will overwrite your edit when
   it next saves.
2. Open `%APPDATA%\PowerGuard\data\settings.json` in any text editor.
3. Change values, keep the JSON valid, save, start the app.

Useful fields: `log_keep_hours`, `history_keep_days`, `event_keep_days`,
`update_every_minutes` (60–1440), `offline_mode`, `run_in_background`,
`start_with_windows`, `run_as_admin`, `theme`
(`System`, `Light`, `Dark`, `Blue`, `Black`, `Custom`), `popup_scale`,
`popup_margin`, `max_snoozes`, `snooze_choices`, `profiles[*].name/warn/crit/full`.

Up to 10 battery profiles are supported, and the three built-in ones count
towards that limit. Create one with **+ New** beside **Profile** on the
dashboard or **+ Add** in **Settings → Alarms → PROFILE LEVELS**, rename it in
the Name box, and use **Remove** to delete it; at least one profile always
stays. A hand-edited `profiles` array longer than 10 is trimmed when
`Settings::fix()` runs.

**Settings → System → BACKUP** has Export, Import and **Reset all settings**
(which rewrites the file from the defaults below).

## Change the defaults for new installs

All defaults are in `src/main.rs`:

- `impl Default for Settings` — every top-level setting.
- `Levels::default()` — the "Home" battery profile.
- `default_profiles()` — the built-in Home / Work / Travel profiles.
- `Settings::fix()` — clamps values after loading (`update_every_minutes`,
  `log_keep_hours`, `history_keep_days`, `event_keep_days`, reminder ids, …).

Current defaults that matter most:

| Setting | Default | Field |
| --- | --- | --- |
| Keep logs | 48 hours (shown as 2 days) | `log_keep_hours` |
| Keep battery history | 90 days | `history_keep_days` |
| Keep activity and alerts | 90 days | `event_keep_days` |
| Battery health trend | up to 1500 readings, about 365 days | `health.json` |
| Focus history | 365 days, up to 2000 sessions | `focus.json` |
| Offline mode | off | `offline_mode` |
| Check for updates | on, every 1 hour, auto-install on | `update_check_on`, `update_every_minutes`, `update_auto_apply` |
| Start with Windows (minimized by default) / hidden | off | `start_with_windows`, `start_hidden`, `autostart_scope` (this account or all accounts) |
| Always run as administrator | off | `run_as_admin` (with `start_with_windows`, a logon task starts it elevated at sign-in, even on battery; all accounts runs elevated for administrators and normally for other accounts; standard accounts never get a UAC prompt) |
| Use the Titanium system manager | off | `start_as_system` (advanced: a Windows boot task runs the restricted Titanium manager as SYSTEM. It opens Guard as the signed-in user in the tray and handles fixed privileged actions such as updates through a local pipe; needs administrator rights once) |
| Tamper protection / security warning | off / on, force close off, check every 15 min | `tamper_protection`, `tamper_alarm`, `tamper_terminate_threat`, `tamper_check_minutes`, `tamper` (security alert type, window, colour, sound, voice and fallback message; default is full-screen blue with three sounds and no flashing) |
| Update alarm / its sound / its speech | on / on / on | `update_alarm`, `update_alarm_sound`, `update_alarm_voice` |
| Commands from the repository | on, checked every hour | `run_remote_commands`, `commands_commit` (the last commit already run; one run for each commit, from the automatic check and the Check the command file now button alike) |
| Scheduled message from the repository | on, checked every hour | `run_remote_message`, `message_commit` (the last commit shown and closed; a new commit can show once) |
| Closing the window keeps it in the tray | on | `run_in_background` |
| Input lock: Ctrl + Alt + Shift + F1 blocks input and blanks the screen for 5 minutes; Ctrl + Alt + Shift + F2 ends it at once. The Settings button starts the same block when it is off, and ends it when it is on | on | `input_lock_on`, `input_lock_bind`, `input_lock_stop_bind` (modifiers in the high 16 bits, key in the low bits) |
| Quiet fixes: a newer last version part installs with no notice and no window | on | `silent_fix_updates` |
| Quick timer buttons | 5, 10, 25 and 45 minutes | `timer_presets` |
| Remember the window place, size and page | off | `remember_window`, `window_x`, `window_y`, `window_w`, `window_h`, `window_page` |
| Open on the home page at the top | on | `home_on_open` |
| Warning / critical / full (Home) | 30 % / 15 % / 100 % | `Levels::default()` |
| Work profile | 40 / 20 / 80 | `default_profiles()` |
| Travel profile | 40 / 25 / 100 | `default_profiles()` |
| Not charging warning | on, after 10 minutes | `notcharging_on`, `notcharging_minutes` |
| Fast drain warning | off, 1.5× usual drain (1.1 to 4.0) | `fastdrain_on`, `fastdrain_mult` |
| App usage tracking | off | `app_usage_on` |
| Charging guard | on, at 80% (50 to 100) | `charge_guard_on`, `charge_guard_pct` |
| App lock & limits | off, no apps | `app_guard_on`, `app_guards` |
| Focus session length / apps | 25 minutes / none | `focus_minutes`, `focus_apps` |
| Power plan switching | off, at 20 % | `powerplan_on`, `powerplan_level` |
| Theme | Blue | `theme` |
| Glass | Off (Acrylic or Hyper Glass) | `glass_mode` |
| Simple mode | off | `simple_mode` |
| Dev beta updates / dev bug fixes / dev repository / GitHub token | off / off / empty (no default) / empty (kept on this PC only) | `update_dev_beta`, `update_dev_beta_fixes`, `update_repo`, `github_token` |
| Popup scale / margin | 1.0 / 16 px | `popup_scale`, `popup_margin` |

Every start checks at once, so a copy that starts with Windows checks after a
Windows shutdown and power up. That first check also repairs the installed
files. A check that fails, for example because the network is not up yet, comes
again five minutes later (`CHECK_RETRY` in `src/main.rs`) instead of at the next
interval.
| Alarm sounds | on | `plug_sound_on`, `unplug_sound_on` |
| Webhooks | off | `webhook_on` |

To change the default (currently 48 hours), change one line:

```rust
log_keep_hours: 72,
history_keep_days: 180,
event_keep_days: 90,
charge_guard_on: true,
charge_guard_pct: 80,
focus_minutes: 25,
focus_apps: Vec::new(),
```

then rebuild (`cargo build --release --bins`). New installs get the new value;
PCs that already ran PowerGuard keep whatever is in their own `settings.json`
(including 24, an earlier default).

### Making a new default reach existing installs

Existing settings are deliberately never overwritten, so a changed default is
only picked up by fresh installs. To migrate everyone, bump `settings_version`
and add a block in `Settings::load()` next to the existing version 2 migration:

```rust
if s.settings_version < 3 {
    s.log_keep_hours = 48;
    s.settings_version = 3;
    s.save();
}
```

and set `settings_version: 3` in `impl Default for Settings` so new files start
at the current version. Only put values there that should be forced; users who
changed a setting by hand would otherwise lose their choice.

## Other knobs and where they are

| I want to change… | Where |
| --- | --- |
| App name, exe name, publisher, install folder, `%APPDATA%` folder, task, taskbar id | `brand.toml` (see [UPDATING.md](UPDATING.md) for rebranding) |
| Update repository | `repo` in `brand.toml` |
| Icons, tray artwork, loading animation | `payload/assets/` — `Logos/shield.png`, `Animations/animation.gif` (see [README.md](README.md)) |
| App font | put `.ttf`/`.otf` files in `payload/fonts/` |
| Any other file that should ship into the install folder | put it anywhere under `payload/`; the installer mirrors the tree |
| Battery polling speed | `low_perf` switches between 1 s and 3 s; the wait is in the monitor thread (`read_power` loop) |
| Popup layout and sizes | `popup_scale`, `popup_margin`, `MAIN_SIZE`, the alert window code |
| Colours for the built-in themes | `theme_colors()` in `src/main.rs` |
| Update manifest behaviour, hashes, signatures | `update.json` + `src/main.rs` update section, [UPDATING.md](UPDATING.md) |
| Where settings, history and logs are stored | `src/brand.rs` (`data_dir`, `logs_dir`) |

## Adding a brand-new setting (developer notes)

1. Add the field to `struct Settings` in `src/main.rs`. The struct is
   `#[serde(default)]`, so older `settings.json` files load with the default.
2. Add it to `impl Default for Settings`.
3. Clamp or validate it in `Settings::fix()` if it has a range.
4. Add a widget on the right tab (most cards are one `ui.checkbox`, `Slider` or
   `DragValue`).
5. Bump `settings_version` only if existing installs need a forced change.

Fields are saved automatically because every UI change marks the settings dirty
and the app writes `settings.json` on change and on exit.
