# Made by AI

This Android app was made by AI.

# PowerGuard for Android

This folder holds the Android app. It is a separate program from the Windows
app in the parent folder, with its own Gradle build and its own folder layout.
The app uses the same version number as Titanium Guard, now 0.43.3. The update
check compares it with the tag of the newest release the setting allows.

## What it does

The phone app keeps the battery part of PowerGuard and drops what only a
Windows PC can do.

| Feature | Where it is on the phone |
| --- | --- |
| Battery level, charging state | Dashboard |
| 24 hour line of the level | Dashboard, one reading a minute |
| Activity list | Dashboard, last six events |
| Warning, critical and fully charged levels | Settings, each with an on/off switch |
| Alarm screen over the lock screen | Alarm window, screen turns on |
| Alarm sound on the alarm stream | Alarm service, loops until the alarm ends |
| Vibration | Alarm service |
| Snooze buttons, one to three, in minutes | Settings, comma separated, for example `5,10,20` |
| Largest number of snoozes | Settings |
| Shorter snooze each time | Settings |
| One Dismiss button only | Settings |
| No buttons on the critical alarm | Settings |
| Quiet hours on chosen days, screen only, no alerts at all or all day | Settings |
| Bedtime mode on chosen days, always no alerts | Settings |
| Optional bedtime start notice | Settings |
| No alerts while Do Not Disturb or the phone is silent | Settings, Phone state |
| Critical alarm ignores quiet hours in screen-only mode | Settings |
| Notice when plugged in but not charging | Settings, with the wait in minutes |
| Webhooks for each alarm | Settings, one address per line |
| Watch starts after a restart | Settings |
| Round gauge, battery detail card | Dashboard |
| Accent colour and pure black background | Settings, Appearance |
| Floating alert over other apps | Settings, Floating alert |
| Alarm sound: a phone tone, the full tone list, or an MP3 file | Settings, Sound |
| Battery read every second or every five seconds | Settings, Watching |
| Calendar events with a notification at their time | Calendar tab |
| App usage today and over seven days | Dashboard, Settings, App usage |
| App lock with a PIN, and an encrypted history and event list | Settings, App lock |
| Offline mode, which stops every network use | Settings, Network |
| Update check with a notification and a Download button | Phone notification, dashboard card |
| Beta and pre-release update check | Settings, Updates |

The rules are the same as the PC app. A low alarm only fires while the charger
is out. The fully charged alarm only fires while the charger is in. The charger
going in ends a low alarm at once. A reading one point over the level keeps an
alarm for a moment, so a wobble cannot make it sound twice. A notice waits for
the user, but a battery alarm takes the screen from it at once.

## The look

The app copies the PowerGuard Windows 11 look: neutral dark background
(`#202020`), flat cards (`#2B2B2B`) with an 8 dp corner and a thin `#3A3A3A`
border, white text, muted `#AAAAAA` notes and the light blue `#60CDFF` accent.
Card titles are uppercase accent text with a dot and a rule, and the controls use
4 dp corners, matching the PC window and the browser extension. A bottom bar on
every screen moves between **Dashboard**, **Calendar** and
**Settings**; the bar follows the accent colour and the pure black background.
The dashboard has a tinted header band, a round gauge with the status beside it,
a flat battery detail card (voltage, temperature, health, technology, power
source, charging state), the 24 hour line, the activity list, the next events,
the app use list and an update card. The other pages use the same cards, with
switches, sliders, number fields and small choice buttons. The alert window and
floating alert use the PC alert colours: red `#C81010`, amber `#A95C06` and
green `#117F3A`.

Two settings change the look: the accent colour (blue, green, violet, amber or
rose) and a pure black background, which saves a little power on an OLED
screen.

## Floating alert

The floating alert is a small card that stays over other apps, like a banner.
It shows the alarm name, the level and a cross to close it. A drag moves it and
a tap opens the app.

Turn it on in **Settings, Floating alert** and allow **Display over other apps**
when Android asks. Three settings follow: where it sits (top or bottom), how
long it stays (0 keeps it until the alarm ends) and whether only the critical
alarm uses it. Without the permission the app falls back to the alarm
notification.

The battery watch owns the window, so the alert shows even when the alarm
screen is closed.

## Update check

The app asks GitHub for the newest release in two places: when the battery
watch starts, and while it runs on the saved interval (60 minutes at the
shortest). Normal checks read the public
`https://github.com/shadow-srpc/Titanium/releases/latest` redirect; beta and dev
checks read `releases.atom`, and file links come from
`releases/expanded_assets/{tag}`. These public pages spend no GitHub API quota.
The app compares the tags with the version on the phone, and saves the time of
every check so a restart or a dashboard open keeps the same wait.

By default the check ignores beta and pre-release tags and picks the highest
normal version. Turn on **Include beta and pre-release updates** in
**Settings, Updates** to include them. The release title shows its tag, and a
beta title starts with `Beta:`.

When the tag is newer, the phone shows a notification with a **Download**
button, and the dashboard card shows the release name, its published date, the
APK size and the first lines of its notes. The button opens the release page
(or the `.apk` file when the release carries one). Android has no silent
install for a normal app, so you download the APK and install it yourself.

The APK is saved in the app's private `downloads` folder. Before the app hands
it to Android's installer, it checks the SHA-256 digest from the GitHub asset
(when GitHub gives one) and checks that the APK has the same package name and
signing certificate as the app. A file that fails is deleted. The verified
version is recorded in the app's update registry, so the next start accepts
the new build and refreshes the integrity baseline.

**Settings, Updates, Check now** runs the same check at once. It uses the beta
switch. It shows the release details and notes, or the reason for no update:
offline mode, a full GitHub hourly limit, a missing release, or a network
error.

 ## Events

The calendar tab groups events by **Today**, **Tomorrow**, **This week**,
**This month**, **Later**, **Past** and **Off**, with the next time each one
rings. Each
event has a coloured dot, a search box finds one by name, and the menu beside
an event can edit it, duplicate it or delete it. The switch turns one off
without deleting it. Each event has a name, a time and a repeat: once, every
day, weekdays or weekend. A notification shows at the time of each enabled
event, as before.

At the time of an event the phone shows a notification with the name and the
time. The notification uses its own channel, so its sound follows the phone's
notification volume and Do Not Disturb applies in the usual way. During
screen-only quiet hours it uses a silent channel, and with **No alerts at all**
or bedtime mode on it does not show. The dashboard shows the next three events.

Events are kept in `reminders.json`. With the app lock on, that file is
encrypted, so events do not ring while the app is locked. A reboot starts the
watch again through the boot receiver.

## App lock

**Settings, App lock** takes a PIN of four digits or more. The app uses
PBKDF2-HMAC-SHA256 with a random per-install salt, 210,000 rounds and a stored
cost. It splits the output into a verifier key and a file key, so the file key
is never saved. Files use AES-256-GCM with a random salt and IV for each file.
The PIN itself is never saved. The verifier also uses a random device secret
wrapped by Android Keystore. The file key stays in memory only after a correct
PIN.

- The lock screen comes first when the app opens, before any battery data.
- **Lock now** in the settings forgets the key at once.
- A reboot starts locked again, because the key is only in memory.
- The PIN cannot be recovered. **Forgot the PIN** on the lock screen turns the
  lock off and deletes the history, the activity list and the events. The app
  settings stay.
- With the lock off, the files are plain text in the app's own folder.
- Old `PG1` files are re-encrypted to `PG2` on the first unlock.

The GitHub token and webhook addresses in Settings are encrypted with an
Android Keystore key. They are not written to the debug log, and the log and
bug report code hides tokens, webhook links and common secret fields.

## Startup integrity check

On every start the app hashes its bundled assets and compares them with a
baseline generated at build time. It also checks the package name, version
code, version name and APK signing certificate. A missing or changed file
halts services and screens and shows a warning that names each item. Extra
files are checked only inside the app's own asset folders, so library assets
merged by Android (for example `geoid_map/`, `images/`, `webkit/`, `dexopt/`
and `notification_classifier_head.tflite`) are not reported as tampering.

**Settings > Watching > Tamper protection** is on by default. While the app
runs, it checks the app files and signing certificate again every 30 seconds
and when a screen opens. If they change, it stops the alarm and the watch,
posts the warning notification and opens the warning screen. Android still
lets the user stop or uninstall the app; the app cannot block that.

Set `POWERGUARD_SIGNING_CERT_SHA256` when you build to pin the release signing
certificate. If it is not set, the first run records the certificate and later
runs compare against it. A verified update refreshes the stored baseline
through the update registry. See [SECURITY.md](SECURITY.md) for the full audit
and the remaining limits.

## App usage

**Settings, App usage** has a **Track app usage** switch, off by default. When
it is on, the dashboard shows the five apps that were in front the longest
today and over the last seven days. Android keeps this record; PowerGuard only
reads it while the switch is on. Turn on **Usage access** when Android asks, or
press **Allow** in the same card.

This is a read-only list. It does not set limits and it does not lock other
apps. The **App lock** for PowerGuard is separate and stays as it is. The
dashboard is behind that lock, so the list is hidden while the lock is on.

## Alarm sound

**Settings, Sound, Alarm sound** lists the alarm tones on the phone, with
**Phone alarm (default)**, **Phone ringtone** and **Notification tone** at the
top, then every alarm tone the phone offers. The last entry, **Pick an MP3
file**, opens the phone's file picker for any audio file. The app keeps a
lasting read permission for that file, so the alarm plays it again later.

The chosen sound loops until the alarm ends, on the alarm stream. Offline mode
does not affect it.

## Quiet hours

**Settings, Quiet hours** has a window with a start time, an end time and seven
day buttons, Monday first. The window uses the phone's local time zone, so it
follows the phone if the clock changes. A window may cross midnight, for example
22:30 to 07:00. It belongs to the day it starts: Monday 23:00 to Tuesday 07:00
uses Monday's button for the early Tuesday hours. **All day** ignores the start
and end time on the chosen days.

**No alerts at all** is absolute. While the window is active, it stops an alarm
that is already sounding and does not start a new battery alarm, alarm screen,
sound, vibration, floating alert, webhook, event notification, test alarm, test
floating alert, test webhook or update notice. It overrides **Critical alarm
ignores quiet hours**.

With **No alerts at all** off, quiet hours are screen only: a new alarm still
shows its screen and floating alert, but it has no sound or vibration. The
critical alarm still sounds unless you turn off **Critical alarm ignores quiet
hours**. The battery watch keeps reading the battery in either mode, so the
history stays complete.

## Bedtime mode

**Settings, Bedtime mode** is a second window with a start time, an end time and
seven day buttons. It always stops every alert, including the critical alarm.
It stops an alarm that is already sounding and does not start a new battery
alarm, event notification, sound, vibration, floating alert, webhook or update
notice.

**Alert when bedtime starts** posts one notification at the start. It is the
only alert during bedtime, and only when the switch is on. It is skipped while
the quiet window has **No alerts at all** on, and while the phone-state settings
below block alerts.

## Phone state

**Settings, Phone state** has two switches, both off by default. **No alerts in
Do Not Disturb** stops all alerts while Android is in Priority, Alarms-only or
Total silence. Android requires PowerGuard to have Do Not Disturb access for
this; the settings show an **Allow** row when it is needed. **No alerts when the
phone is silent** stops all alerts while the ringer is in Silent mode. Vibrate is
not silent.

These switches apply to battery alarms, events, tests, webhooks and the bedtime
start notice. They also stop an alarm that is already up when the phone enters
that state. The battery watch keeps reading the battery, so the history stays
complete.

## Offline mode

**Settings, Network, Offline mode** stops every network use: no update check
and no webhooks. The battery watch, the alarms, the events and the history keep
working, because they are local. The switch wins over the webhook switch and
the update check, and the app says so in the settings.

## What the phone app does not have

These parts need Windows, or need a PC program to exist at all:

- The tray icon, the installer and the uninstaller.
- The one click install of an update. Android cannot install an app by itself,
  so the update check opens the release page and you install the new APK.
- The browser extension link and the WebView host.
- App limits and an app lock for other apps.
- The Windows power plan switch, which has no Android equivalent.
- Administrator rights and the logon task.
- The Windows bedtime shutdown, the spoken alerts and the all-day events.
- The sealed command file and the remote command list.

## Folder layout

```
android/
  settings.gradle.kts        project name and modules
  build.gradle.kts           plugin versions
  gradle.properties
  app/
    build.gradle.kts         app id, versions, dependencies, baseline task
    proguard-rules.pro       R8 keep rules and log stripping
    src/main/
      AndroidManifest.xml    windows, services, receiver, permissions
      java/com/shadow/powerguard/
        MainActivity.kt      dashboard
        SettingsActivity.kt  every setting on one page
        AlarmActivity.kt     alarm window, over the lock screen
        MonitorService.kt    battery watch, one reading a second, alarm rules
        AlarmService.kt      sound and vibration
        Notifications.kt     the notification channels and their notifications
        Settings.kt          saved settings
        History.kt           readings and events
        Usage.kt             reads Android's app usage record
        ChartView.kt         the 24 hour line, drawn by hand
        LockActivity.kt      the PIN screen
        Vault.kt             the app lock and the PBKDF2/AES-GCM file storage
        DeviceKeystore.kt    Keystore-wrapped device secret and settings secrets
        Integrity.kt         startup hashes, signing metadata and update registry
        IntegrityActivity.kt warning screen shown when the check fails
        Leaks.kt             the private Pwned Passwords check
        PowerGuardApp.kt     startup check and crash handler
        Nav.kt               the bottom navigation bar
        RemindersActivity.kt the calendar list
        Reminders.kt         the events and their next time
        GaugeView.kt         the round gauge on the dashboard
        Ui.kt                the palette and the card rows
        Overlay.kt           the small alert that stays on top
        Updater.kt           reads the newest release from GitHub
        Webhook.kt           the webhook poster
        BootReceiver.kt      starts the watch after a restart
      res/
        layout/              the screens and the bottom bar
        values/              text, colours, theme
        drawable/            cards, buttons, pills, icon layers, notification icon
        mipmap-anydpi-v26/   the launcher icon, the normal adaptive shape
        xml/                 file provider paths, network security, backup rules
```

## What to download

You need one program: **Android Studio**. It brings Java, Gradle and the
Android SDK with it, so download nothing else. Do not download Java, Gradle or
an SDK by hand.

- Address: <https://developer.android.com/studio>
- Size: about 1 GB for the download, about 3 GB on disk after the SDK.
- Free, made by Google, and no account is needed.
- Windows 10 or 11, 8 GB of memory is enough. 16 GB is better.
- The phone needs Android 8.0 or later.

## The built APK

A build was made on this PC with a temporary JDK 17, Android SDK 34 and
Gradle 8.7, without Android Studio. The file is here:

```
android/TitaniumGuard.apk
```

A check with `aapt2 dump badging` reads the file back as package
`com.shadow.powerguard`, version name 0.43.3, version code 57, minimum Android
8.0, target Android 14, with the floating alert permission
(`SYSTEM_ALERT_WINDOW`) and the usage access permission
(`PACKAGE_USAGE_STATS`). It is signed with the debug key and it is not in git:
the `.gitignore` keeps APK files out of the repo.

The APK has not been installed, opened or tested on a phone, and no screen was
looked at. The new quiet day buttons, bedtime mode and phone-state switches are
untested on a real device. The build compiles and the file is valid, nothing
more. Test them with a throwaway schedule first, before you depend on them.

To start over without Android Studio, download JDK 17, the Android command
line tools and Gradle 8.7, then run `gradle assembleDebug` in this folder.

For a release build, set these environment variables before `gradle
assembleRelease`:

- `POWERGUARD_KEYSTORE`: path to your release keystore.
- `POWERGUARD_STORE_PASSWORD`: keystore password.
- `POWERGUARD_KEY_ALIAS`: key alias.
- `POWERGUARD_KEY_PASSWORD`: key password.
- `POWERGUARD_SIGNING_CERT_SHA256`: SHA-256 of the signing certificate.

Without `POWERGUARD_KEYSTORE`, the release build falls back to the debug key
for local testing. Do not share that APK. The release build uses R8 shrinking,
resource shrinking and optimisation, and strips Android log calls. A build
with a real keystore should also pin the certificate hash in the baseline.

## Make the APK with one command

`make-apk.cmd` in the repo root builds the APK and copies it to
`android\TitaniumGuard.apk`. Open it from Explorer, or run it:

```
cd C:\Users\<you>\...\batt
make-apk.cmd
```

It finds Java, the Android SDK and Gradle in this order: the portable copies in
`%TEMP%\pgandroid`, then `JAVA_HOME`, `ANDROID_HOME` and a `gradle` on the PATH.
When one is missing it stops with a short message. A build takes about a minute
after the first one, which downloads the libraries.

The launcher icon is the normal Android kind: an adaptive icon, so the system
cuts the shape, adds the shadow and tints it on Android 13 and later. The
picture is the shield from `payload/assets/Logos/shield.png`, copied into
`mipmap-*/ic_launcher_foreground.png` at every density, on the same near black
plate as the app. The lock screen uses the same file without the plate, as
`drawable-nodpi/logo_shield.png`.

## Step by step: build the APK

1. Open <https://developer.android.com/studio> and press **Download Android
   Studio**. Take the `.exe` file for Windows.
2. Open the file. If Windows says **Windows protected your PC**, press **More
   info**, then **Run anyway**. The file comes from Google and is signed.
3. Press **Next** through the installer and keep the default folder. Press
   **Install**, then **Finish**.
4. Start Android Studio. On the first start it asks to download the SDK.
   Choose **Standard** and press **Next**, accept the licences and press
   **Finish**. This download is about 2 GB and takes a few minutes.
5. In the welcome window press **Open**, go to this `android` folder inside the
   repo, and press **OK**. Pick the `android` folder itself, not the repo root.
   If it asks, press **Trust Project**.
6. Wait for the bar at the bottom to finish. It says **Gradle sync** and it
   downloads Gradle 8.7 and the libraries. This needs internet and takes a few
   minutes on the first run.
7. If a message says a part is missing, press the link in the message, for
   example **Install missing SDK platform Android API 34**, then wait again.
8. Choose **Build, Build Bundle(s) / APK(s), Build APK(s)**. The first build
   takes 2 to 10 minutes.
9. A notice says **APK(s) generated successfully**. Press **locate** to open
   the folder. The file is also here:
   `android/app/build/outputs/apk/debug/app-debug.apk`.

The release build uses the debug key, so it installs like a test build. Make
your own keystore before you hand the APK to anyone else.

## Step by step: install the APK on the phone

1. Copy `app-debug.apk` to the phone. Use a USB cable, or send it to yourself
   by email or cloud drive.
2. On the phone, open the file with **Files** or **My Files**.
3. Android says the app cannot be installed from this source. Press
   **Settings**, turn on **Allow from this source**, then press **Back**.
4. Press **Install**, then **Open**.
5. Allow **Notifications** when Android asks. Without it, an alarm shows only
   inside the app.
6. On Android 14 and later, allow **full screen notifications** if Android asks.
   This lets the critical alarm open over the lock screen.
7. Open **Settings** in the app and set the warning, critical and fully charged
   levels. Add an event under **Events** if you want one, and set a PIN under
   **App lock** if you want the app closed.
8. For the floating alert, turn on **Settings, Floating alert, Floating alert
   on top**, allow **Display over other apps** when Android asks, then press
   **Show** to test it.
9. Press **Test the critical alarm** on the dashboard once. The alarm must show,
   sound and vibrate. Press **Stop alarm**.

If a phone maker blocks the watch in the background, open **Settings, Apps,
PowerGuard** and turn **Battery** to **Unrestricted**. On Xiaomi, Oppo, Vivo and
Huawei phones also turn on **Autostart** for PowerGuard in the phone's own
security app.

## Build from a terminal

On a machine that already has JDK 17 and the Android SDK:

```
cd android
gradle wrapper --gradle-version 8.7
./gradlew assembleRelease
```

## Phone settings that change the alarm

- **Do Not Disturb** can silence the alarm, unless the alarm stream is allowed
  through. The alarm uses `USAGE_ALARM`, the same stream as the clock app.
- **Battery optimisation** can stop the watch on phones that are strict about
  background work. Allow PowerGuard to run without limits if an alarm is
  missed.
- The critical alarm opens over the lock screen. Android 14 and later can ask
  for permission for a full screen notification the first time.
- The floating alert needs **Display over other apps**. Some phones call it
  **Appear on top**. Turn it off in Android settings to remove the alert.
