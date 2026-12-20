# Alarms and reminders

PowerGuard can warn you about the battery, remind you about a task, and show calendar events. This page explains when each alarm fires, how it looks, and how to make it quieter.

## Battery levels

Each profile has three levels:

| Level | Default | When it fires |
| --- | --- | --- |
| Warning | 30% | The charger is out and the battery is at or below the level. |
| Critical | 15% | The charger is out and the battery is at or below the level. |
| Fully charged | 100% | The charger is in and the battery reaches the level. |

The defaults for the Work profile are 40%, 20% and 80%. The Travel profile uses 40%, 25% and 100%.

Set the levels in **Settings > Alarms > Profile levels**. Use the profile buttons on the dashboard to switch profiles.

A low or critical alarm ends when you plug in the charger. A fully charged alarm needs the charger, so it does not end when the charger is connected. A critical alarm can take over from a warning.

PowerGuard holds an alarm for a moment when the reading wobbles one point above the level. This stops the same alarm from sounding twice. A worse alarm is not held back.

## Alarm styles

Each alarm can use one of these styles:

- **Full screen**: the alarm fills the screen.
- **Popup**: a large window on the desktop.
- **Corner**: a small card at a screen edge.

Set the style, corner, message and colour in **Settings > Alert screen**. Set the volume, repeat count and speech in **Settings > Sound**.

When the app window is open, an alarm appears as a card in the middle of the window over a dimmed dashboard. The app stays open and keeps its size. When the app is in the tray or minimized, the window becomes the alarm and goes back to the tray when the alarm ends.

A battery alarm takes the screen from a notice at once. A notice waits for **OK**, so it must not hold back a low or critical battery alarm.

## Snooze and dismiss

The alarm buttons depend on the alert style and settings:

- **Snooze** closes the alarm and brings it back after a chosen number of minutes.
- **Dismiss** closes the alarm and keeps it away while the battery stays in that state.
- **OK** closes the alarm.

**Only a Dismiss button (no snooze)** removes the snooze buttons for that style. It suits the low battery and fully charged alarms. A dismissed warning stays away until the battery leaves that level. A drop into critical still alarms.

**No buttons on the critical alarm** removes every button from the critical alarm. The alarm ends only when the charger is connected or the battery goes above the critical level. A test alarm still shows **Stop test**.

## Quiet hours and pause

**Settings > Schedule** has quiet hours. You set a start hour and an end hour, as whole hours. Quiet hours can do one of two things:

- **Screen only (no sound)**: the alarm still appears, but the sound is off.
- **No alerts at all**: the alarm does not appear and does not sound.

The **Critical alarm ignores quiet hours** switch is on by default. When it is on, the critical alarm ignores both quiet modes.

The same page has **Pause alarms**. The choices are **1 hour**, **Until tomorrow morning** and **Until I resume**. The tray menu has the same choices. The dashboard shows the time left.

**Settings > Extras** has the **Charging guard**, **Not charging** and **Fast drain** warnings. These follow quiet hours and pause where the settings say so.

## Sounds and speech

**Settings > Sound** sets:

- The warning, critical and fully charged sounds.
- The plug and unplug sounds.
- The volume.
- Spoken alerts.

Spoken alerts use a Windows voice. Choose one in **Settings > Sound > Alert voice**, or leave **Automatic** to pick an English voice. The update alarm can speak while its sound is off. A new alert, or closing the alert, stops the old speech.

If you hear nothing:

1. Check the Windows volume and output device.
2. Check the volume in PowerGuard.
3. Check the alarm style is not **Screen only**.
4. Test the alarm again.
5. Check quiet hours and pause.

## Reminders

**Settings > Reminders** creates reminders that are not tied to the battery. A reminder can:

- Run once, daily, on chosen weekdays, or on weekends.
- Use its own alarm style and sound.
- Have a **Note** and a **Checklist**.
- Show a lead-time warning before the main reminder.

The alarm shows the note and the first checklist items under the message. The editor keeps up to 2,000 characters in the note and up to 30 checklist items of 200 characters each.

**Bedtime** is a special reminder. It can show a start notice, silence alerts, or shut down the PC after a countdown, depending on the settings.

## Calendar events

The Calendar is built in. Open it from the dashboard. See [Calendar](calendar.md) for the views, repeats and import steps.

The Calendar page has three views:

- **Month**: the grid.
- **Week**: seven days with every event.
- **Agenda**: the next 60 days, grouped by day.

An event can repeat daily, on chosen weekdays or once. An **all day** event keeps its date but has no clock time, so it never rings. Today's all-day events appear in a corner popup when PowerGuard starts.

Events can be imported from `.ics` files and exported to `.ics` for Outlook, Google Calendar or a phone. An event can have its own alarm, note and checklist.

## Test an alarm

Use the test buttons in **Settings > Alarms** or **Settings > Alert screen**. A test alarm uses the real window, sound and style. It does not wait for a battery level and does not change your history.

The update alarm has its own test button in **Settings > System > Updates**.

## Related

- [Scheduled message from the repository](message-file.md)
- [Webhooks](webhooks.md)
- [Settings reference](settings-reference.md)
- [Troubleshooting](troubleshooting.md)
- [Android app](android-app.md)
