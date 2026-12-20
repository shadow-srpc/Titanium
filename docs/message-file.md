# Show a scheduled message from the repository

PowerGuard can show `message.md` or `message.txt` from the repository as a full-screen message at a chosen time. You upload the file the same way as `execute_command.txt`. After the time in the file, PowerGuard reads the repository again. If the file is still there, the message opens full screen. If you deleted it first, nothing shows.

There is no dashboard card for this. The switch and the check button are in **Settings > System > Updates**.

PowerGuard reads the file from GitHub. It does not send the message anywhere.

## What you need

- Write access to the repository that PowerGuard uses for updates. It is the same `owner/repo` in **Settings > System > Updates**.
- A UTF-8 file named `message.md` or `message.txt`. Keep it to 2 MB or less.
- PowerGuard running, with the message switch on and **Offline mode** off.

If both files exist, PowerGuard uses `message.md`.

## Create the file

Put an `at:` line at the top, then a blank line and the message:

```text
at: 2026-12-20 18:00

The server will restart at 18:30.
Save your work before then.
```

- `at:` uses the local date and time on this PC.
- The format is `YYYY-MM-DD HH:MM`. Seconds are optional, for example `2026-12-20 18:00:30`.
- A `T` can separate the date and the time, for example `2026-12-20T18:00`.
- `time:` works in place of `at:`.
- The time line is removed from the message.
- The `at:` or `time:` line is required. A file without one shows nothing.
- A time that cannot be read also stops the message. PowerGuard shows nothing and writes the reason to the debug log. This stops a typing mistake from showing the message early.

A `message.md` file uses simple Markdown: `#` headings, `-` bullets, `---` lines, **bold**, *italic* and `code`. Links show as `text (url)`. Other lines show as written. A `message.txt` file always shows as written.

## Upload and commit

1. Put `message.md` or `message.txt` in the root of the repository on the default branch.
2. Commit and push the file. An edit on disk does nothing until it is in the repository.
3. Open **Settings > System > Updates**.
4. Turn on **Read scheduled messages from message.md or message.txt**. It is on by default.
5. Press **Check the message file now** to read the file at once, or wait for the next automatic check.

PowerGuard reads the copy in the newest commit from the public repository.

## When PowerGuard checks

PowerGuard reads the message file:

- At every start.
- Every hour.
- At the `at:` time in the file. It reads the file again then.
- On every update check.
- On every install repair.
- When you press **Check the message file now**.

A failed check comes again in five minutes. **Offline mode** pauses the check.

## When the message appears

After the time has passed, PowerGuard reads the repository again. If the file is still there, the message fills the app window and stays there until you press **OK**.

The message screen shows:

- The word **Message**.
- The file name and the repository name.
- The scheduled time, shown once.
- The message text.
- An **OK** button and a **Download** button.

There is no close button and no timer. **OK** is the only way to close the message. **Download** writes a copy of the message body to the file you choose. Download does not close the message and is not written to the debug log. The message text is never written to the debug log.

Pressing **OK** records the commit of the message file that was shown. That commit does not show again, even after a restart. If PowerGuard restarts while the message is still on screen, the message shows again because you have not pressed **OK**.

To send another message, change the file with a new time and commit it again. The new commit shows once.

## Cancel or change the message

To cancel a message before its time, delete `message.md` and `message.txt` from the repository and push the change. At the scheduled time, PowerGuard reads the repository again and finds no file, so it shows nothing.

To change the time, edit the file, commit it and push it. The next check uses the new file and the new time.

If the time has already passed and PowerGuard has read the file, the message can still appear. Press **OK** to close it. Delete the file before the scheduled time to make sure it does not show.

## If the file changes or disappears

- If the file is missing at the scheduled check, nothing shows. The settings card says the repository has no `message.md` or `message.txt`. PowerGuard checks the file itself, so a delete commit in the history does not count as a message.
- If the file is missing at an earlier check, PowerGuard waits for a later check. A file uploaded later can still show if its time has passed and it is still there.
- If the file is larger than 2 MB, has no time line, or the time line is invalid, nothing shows and the reason is in the debug log.
- If the file was already shown and closed, the same commit is skipped.

PowerGuard does not copy the message file to disk. The text stays in memory until **OK**. **Download** saves a copy only when you ask for it.

## Settings fields

PowerGuard uses these fields in `%APPDATA%\PowerGuard\data\settings.json`:

| Field | Meaning |
| --- | --- |
| `run_remote_message` | Read `message.md` or `message.txt` from the repository. On by default. |
| `message_commit` | The newest commit of the message file that was shown and closed. |

You do not need to edit these fields. Use **Settings > System > Updates**.

## Problems

### The message does not appear

Check these in order:

1. **Read scheduled messages from message.md or message.txt** is on.
2. **Offline mode** is off.
3. `message.md` or `message.txt` is in the root of the repository on the default branch and is pushed.
4. If both files exist, `message.md` is the one PowerGuard reads.
5. The `at:` time has passed on this PC.
6. The `at:` line uses `YYYY-MM-DD HH:MM` and is a real date and time.
7. The file is 2 MB or less and is saved as UTF-8.
8. PowerGuard is open in the tray or on screen.
9. Read the status under the switch and the debug log. Press **Check the message file now**.

### The message appears at the wrong time

The `at:` time uses the local clock and time zone of the PC that shows the message. Check the date, the time, the hour format and the time zone on that PC.

### The message still appears after I deleted the file

PowerGuard may have read the file at the scheduled time before you deleted it. Delete the file before the time. Press **OK** to close a message that is already on screen.

### The message is still on screen

Press **OK**. There is no close button and no timer.

### The message says the time is invalid

The debug log names the line. Put `at:` at the top of the file with a real date and time, for example `at: 2026-12-20 18:00`.

## Related

- [Remote commands](remote-commands.md) for `execute_command.txt` and `@action toast`.
- [Webhooks](webhooks.md) for network alerts.
- [Send a message](sending-messages.md) to choose a message path.
- [Data and logs](data-and-logs.md) for the settings file location.
