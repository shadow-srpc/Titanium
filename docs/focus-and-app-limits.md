# Focus sessions and app limits

PowerGuard can help you stay on a task. A focus session blocks chosen programs for a set time. App lock and limits send a program to the taskbar when it is locked or over its daily limit.

These tools use the app use record, so turn on **App usage tracking** first if you want the time limits to work.

## Focus sessions

Open the dashboard and find the **Focus session** card.

1. Choose a length: 15, 25, 45, 60 or 90 minutes.
2. Or type any length up to 600 minutes.
3. Choose the programs to block.
4. Start the session.

A blocked program goes to the taskbar each time it comes to the front. It keeps running, and the taskbar can bring it back. PowerGuard sends it away again while the session runs.

The card shows a countdown and an **End focus session** button. Closing PowerGuard ends the session. Press **End focus session** first if you want the time added to the summary.

A session that reaches its end is saved by itself. Finished sessions are kept for 365 days, up to 2,000 sessions, in `%APPDATA%\PowerGuard\data\focus.json`.

Focus sessions work without app usage tracking and without **App lock & limits**. The app list is easier to fill after a program has run once.

## App lock and limits

Open **Settings > Extras > App lock & limits**.

The switch is off by default.

1. Turn on the feature.
2. Choose **Add a program**.
3. Pick a program from the list, or search for it.
4. Set a daily limit in minutes. A limit of 0 means no time limit.

A locked program leaves the screen each time it comes to the front. A program over its daily limit leaves the screen once it has used that many minutes.

The minutes are the time in front kept by **App usage tracking**. Turn that on too.

The **Add a program** list shows:

- Every program with a window on screen now.
- Programs in the usage record.

Open a program first if it is not in the list.

## App usage tracking

Open **Settings > Extras > App usage tracking** and turn on **Track which app is on screen**.

PowerGuard records:

- The program in front.
- The seconds it stayed in front.
- The last 30 days.

The record lives in `%APPDATA%\PowerGuard\data\usage.json`. It never leaves the PC.

The dashboard **Battery impact by app** card uses the same record and the battery drop to estimate which programs drain the most. The number is an estimate. Windows does not report exact energy use per program.

**Clear the record** in the same card empties it at once. Time is counted only while the setting is on.

## Pause a focus session

Press **End focus session** on the dashboard. The time that ran is saved. To stop a session without saving it, close PowerGuard.

## Remove a blocked program

Open **Settings > Extras > App lock & limits** and remove the program from the list. Focus sessions keep their own list on the dashboard.

## Problems

### The program does not leave the screen

- Check the program is in the list.
- Check the feature is on.
- Check the program is not running as administrator while PowerGuard is not.
- Check the daily limit has been reached.

### The minutes do not count

Turn on **App usage tracking**. The limit uses that record.

### The focus card is missing

The card is on the dashboard. Scroll to it. If you use a small window, make the window larger.

### A blocked program comes back

The taskbar can bring it back. PowerGuard sends it away again while the rule applies. This is normal.

## Related

- [Settings reference](settings-reference.md)
- [Data and logs](data-and-logs.md)
- [Features](features.md)
- [README.md](../README.md#focus-sessions)
