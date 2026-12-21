# PowerGuard for Android

The Android app is a separate PowerGuard program for phones. It keeps the battery and alarm features and adds phone features. It has its own version number and its own build.

The source and full details are in [android/README.md](../android/README.md).

## What the phone app does

- Battery level and charging state.
- A 24-hour battery line.
- The activity list.
- Warning, critical and fully charged alarms.
- An alarm screen over the lock screen.
- Sound and vibration.
- Snooze buttons and a largest snooze count.
- A shorter snooze each time.
- A Dismiss-only option.
- A no-button critical alarm.
- Quiet hours on chosen days.
- Bedtime mode.
- A bedtime start notice.
- No alerts while Do Not Disturb or the phone is silent.
- A notice when plugged in but not charging.
- Webhooks for alarms.
- Watch after a restart.
- A round gauge and battery detail card.
- Accent colour and a pure black background.
- A floating alert over other apps.
- Alarm sound from a phone tone, the tone list or an MP3 file.
- Calendar events with notifications.
- Password vault with logins, secure notes, cards and TOTP codes.
- Password leak check.
- App usage today and over seven days.
- App lock with a PIN.
- Offline mode.
- Update check with a notification and a Download button.
- Beta channel.

## What it does not have

The phone app does not have:

- The Windows tray.
- The installer for Windows.
- The browser extension.
- Windows power plans.
- Windows input lock.

The rules for battery alarms are the same as the PC app. A low alarm fires while the charger is out. A fully charged alarm fires while the charger is in. A reading one point over the level holds the alarm for a moment.

## Install the app

The APK lands in:

```text
android\TitaniumGuard.apk
```

Install it on the phone:

1. Copy the APK to the phone.
2. Allow install from this source when Android asks.
3. Open the APK and install it.
4. Open PowerGuard and allow notifications.

For the full steps, see [android/README.md](../android/README.md).

## Build the app

From the repository root:

```text
make-apk.cmd
```

The script builds the debug APK. You need the Android SDK and Gradle setup described in `android/README.md`.

## Phone settings that change the alarm

Android can silence or change alarms:

- **Do Not Disturb** can block alerts.
- **Notification volume** changes the notification tone.
- **Alarm volume** changes the alarm stream.
- **Battery optimisation** can stop the watcher.
- **Lock screen notifications** can hide the alarm text.

PowerGuard has settings for quiet hours, bedtime, phone state and the alarm sound. Check them before you blame the app.

## Webhooks

The Android app has its own webhook settings. They are separate from the PC webhook list. Set one address per line in the phone settings.

The phone sends the alarm text to the addresses. It does not use the PC settings file.

## Vault

The phone vault has logins, secure notes, cards and TOTP codes. It can import and export Bitwarden data. It has a password leak check.

The phone vault is separate from the PC vault. It is not synced.

## App lock

The phone app can lock with a PIN and encrypt the history and event list. If the PIN is lost, the protected data cannot be read.

## Offline mode

Offline mode stops the phone's network features. Battery monitoring and alarms stay local.

## Updates

The phone app checks GitHub for a newer release. When one is found, it shows a notification with a **Download** button and opens the release page.

The beta channel works like the PC app. A final release is higher than its betas.

## Related

- [android/README.md](../android/README.md)
- [Features](features.md)
- [Webhooks](webhooks.md)
- [Security and privacy](security-and-privacy.md)
