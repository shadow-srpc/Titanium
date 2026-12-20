# Use remote commands

PowerGuard can read a command list from the repository and run it. This is a remote control for the app and the PC, not a chat. A new commit can change a setting, show a message, run a script or start an update.

The command list is `execute_command.txt` in the repository root.

## How it runs

PowerGuard checks the command file:

- At every start.
- Every hour.
- On every update check.
- On every install repair.
- When you press **Check the command file now**.

The file must be committed and pushed. PowerGuard reads the copy in the newest commit, so an edit on disk does nothing until it is in the repository.

A commit that changes the file runs once. PowerGuard leaves a note in `%APPDATA%\PowerGuard\commands\ran-<commit>.txt`. The same commit does not run again, even if you press the button twice or reset the settings.

A failed check comes again in five minutes.

The **Settings > System > Updates** card has the switch for commands and the **Check the command file now** button. Offline mode pauses the check.

## Command syntax

Each line is one command for `cmd.exe`, unless it starts with `@`.

Blank lines and lines that start with `#` are skipped outside a code block.

### Plain commands

```text
ipconfig /all
```

A plain line runs through `cmd.exe` as a small batch file, so quotes and long lines keep their text.

Commands run in `%APPDATA%\PowerGuard\commands`. A file a command writes without a path lands there.

A command that runs longer than five minutes is stopped.

### Change a setting

```text
@setting update_notify=false
```

`@setting name=value` changes one setting of the app. The app saves the change the same way the Settings page does. A name it does not know changes nothing.

Use the field names from [Settings reference](settings-reference.md). For example:

```text
@setting offline_mode=true
@setting log_keep_hours=72
```

### Run an app action

```text
@action toast The backup drive is connected
```

The available actions are:

| Action | What it does |
| --- | --- |
| `lock` | Starts the input lock. |
| `unlock` | Ends the input lock. |
| `pause 30` | Pauses alarms for 30 minutes. |
| `resume` | Resumes alarms. |
| `toast <text>` | Shows a short message in the app. |
| `alert warning|critical|full|charge` | Starts a test alarm. |
| `profile <name|number>` | Switches to a profile. |
| `check-updates` | Starts an update check. |
| `install-update` | Starts the update install. |
| `check-commands` | Reads the command file now. |

`@action toast` is the simplest way to show a message from the repository. It appears in the app window. For a scheduled full-screen message, put `message.md` or `message.txt` in the repository; see [Message file](message-file.md). For a network message, use [Webhooks](webhooks.md).

### Run a code block

Start a block with one of these lines:

- `@python`
- `@powershell`
- `@node`
- `@cmd`

The lines after it run until a line that says `@end`.

```text
@powershell
$name = $env:COMPUTERNAME
Write-Output "Hello from $name"
@end
```

A block keeps its own comments and blank lines. The program must be installed on the PC.

## Full example

```text
# Show a message and pause alarms while the backup runs
@action toast Backup started
@action pause 60

@powershell
$drive = "D:\"
if (Test-Path $drive) {
  Write-Output "Backup drive found"
}
@end
```

The `@action` lines run first. The PowerShell block runs after them.

## Logs

Each run writes to `%APPDATA%\PowerGuard\logs\remote-commands.log`:

- The commit.
- Each command.
- The output.
- The exit code.
- The time.

The activity history gets one line, for example:

```text
Ran 3 commands from commit 4f2a91c at 14:05
```

The note in `%APPDATA%\PowerGuard\commands\ran-<commit>.txt` is the lasting record.

## Run a list again

A commit that already ran is skipped. To run the list again:

1. Change the file.
2. Commit and push the change.
3. Wait for the next check, or press **Check the command file now**.

You can also delete the run note and clear `commands_commit`, but that is a manual repair. Change the file and commit it is safer.

## Sealing the command file

A build made with `command_keys.txt` accepts only a sealed file. The commands are encrypted and signed, so the repository shows no command text and a file that did not come from the owner does not run.

Build and seal:

```text
cargo build --release --bin seal_commands
seal_commands.exe keygen
seal_commands.exe seal commands.txt
```

`seal-command.cmd` does the three steps in one go:

```text
seal-command.cmd                      seals execute_command.txt in place
seal-command.cmd commands.txt         seals commands.txt into execute_command.txt
seal-command.cmd commands.txt out.txt seals commands.txt into out.txt
```

`seal_commands.exe open execute_command.txt` prints what PowerGuard will run, so you can check a sealed file before you commit it.

A sealed file cannot be sealed again. Open it first, edit the text, then seal it.

The key file never goes into the repository. `build.rs` copies only the public verification key and the private box key that the build needs.

## Check-in issue example

The repository copy of `execute_command.txt` contains an example check-in command. It encrypts the device name, the Windows user and the time with a public key, writes the cipher text to `tmp_data.txt`, and opens one GitHub issue.

The whole message is cipher text. The issue list shows only the title `PowerGuard check-in`.

To read the issue:

1. Paste the issue body into `tmp_data.txt`.
2. Run `decrypt-data.exe tmp_data.txt`.

The block sends nothing until a token replaces `PASTE_TOKEN_HERE`. Use a fine-grained token with Issues: read and write on this repository only. Give it the shortest expiry GitHub offers. Delete it when the issues arrive.

Keep `report_private_key.txt` safe and out of Git. The decrypt tool reads it from the current folder, the tool folder, `src/` or the path in `POWERGUARD_REPORT_KEY_FILE`. Without it, the encrypted issues cannot be read.

## Security

The command file can run code. Protect it:

- Keep `command_keys.txt` and `report_private_key.txt` out of Git.
- Do not commit a real token into a plain command file.
- Review a sealed file with `seal_commands.exe open` before you commit it.
- Use a dedicated repository and a short-lived token for check-ins.
- Remember that command output can contain secrets. Check `remote-commands.log` before you share it.

## Problems

### The command did not run

Check:

1. The file is committed and pushed.
2. The commit is new.
3. The command switch is on.
4. Offline mode is off.
5. The run note is not already present.
6. The log for the error.

### A setting did not change

Check the field name in [Settings reference](settings-reference.md). An unknown name changes nothing.

### A code block failed

Check the program is installed. `@python` needs Python, `@node` needs Node.js, and `@powershell` needs PowerShell. The output and exit code are in the log.

### The command runs every time

The commit may be changing every run, or the run note may be deleted. Use one commit and let it run once.

## Related

- [Updates](updates.md)
- [Message file](message-file.md)
- [Webhooks](webhooks.md)
- [Security and privacy](security-and-privacy.md)
- [Development](development.md)
