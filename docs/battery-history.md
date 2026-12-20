# Battery history and analytics

PowerGuard keeps a battery record on this PC. The dashboard graph and the Analytics view use it.

## The graph

The dashboard graph has these ranges:

- **1 hour**
- **6 hours**
- **24 hours**
- **7 days**
- **All time**

The graph keeps one point a minute. **All time** draws the whole kept history. Points older than 24 hours are thinned to one every 15 minutes, so the chart stays quick.

The record keeps 90 days by default. Change the limit in **Settings > System > Debug log**.

## Analytics

The Analytics view has:

- **24 hours**
- **7 days**
- **30 days**
- **All time**
- **Custom** number of days

Every number under the graph uses the chosen period:

- The lowest level.
- The highest level.
- The average level.
- The drain per hour.
- The time charging.

The activity log and its statistics use the same period.

## Battery health

The dashboard **Battery health** card reads the design capacity, full-charge capacity and cycle count from Windows' own battery report.

It shows:

- Health.
- Wear.
- A trend kept every six hours.

The trend keeps up to 1,500 readings, about 365 days.

**Copy report** copies the health report. **Save report...** writes it to a file.

A new battery report can take a moment. If the numbers are empty, wait for Windows to produce the report.

## Battery impact by app

The **Battery impact by app** card estimates each program's share of the battery drop from its time in front.

It uses the app usage record, so turn on **App usage tracking** first.

The number is an estimate. Windows does not report exact energy use per program. The card shares the battery drop by time in front.

## App usage

**Settings > Extras > App usage tracking** records:

- The program in front.
- The seconds it stayed in front.
- The last 30 days.

The record lives in `%APPDATA%\PowerGuard\data\usage.json`. It never leaves the PC.

**Clear the record** in the same card empties it at once. Time is counted only while the setting is on.

## Retention

| Record | Default | Where to change it |
| --- | --- | --- |
| Battery samples | 90 days | Settings > System > Debug log |
| Activity and alerts | 90 days, up to 20,000 entries | Settings > System > Debug log |
| Battery health | Up to 1,500 readings, about 365 days | Automatic |
| App usage | 30 days | Automatic |
| Focus history | 365 days, up to 2,000 sessions | Automatic |

Lowering a limit trims the record at once.

## Files

The records live in:

```text
%APPDATA%\PowerGuard\data\history.json
%APPDATA%\PowerGuard\data\health.json
%APPDATA%\PowerGuard\data\events.json
%APPDATA%\PowerGuard\data\usage.json
%APPDATA%\PowerGuard\data\focus.json
```

The folder is local. It is not synced.

## Problems

### The graph is empty

- Wait for the first battery reading.
- Check the selected range.
- Check the history limit is not zero.
- Check the battery is detected.

### The health numbers are empty

Windows may not have a battery report yet. Wait and open the card again. Some PCs do not report all fields.

### Analytics and the activity list show different periods

Both use the same selected period. Check the selector at the top of each view.

### The impact card is empty

Turn on **App usage tracking** and wait for some time in front.

## Related

- [Data and logs](data-and-logs.md)
- [Settings reference](settings-reference.md)
- [Focus sessions and app limits](focus-and-app-limits.md)
- [README.md](../README.md#battery-history-and-analytics)
