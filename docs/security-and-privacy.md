# Security and privacy

PowerGuard runs locally. It has no account, no cloud sync and no server that sees your data. This page explains what protects the data, what leaves the PC, and what cannot be protected.

## Network uses

PowerGuard works offline. These features use the network:

- Webhook alerts that you configure.
- Update checks and release downloads.
- Bug reports and suggestions sent to GitHub.
- Password and email breach checks in the vault (optional).
- Commands from the repository, when that switch is on.

**Offline mode** stops them. Battery monitoring, alarms, speech, history and settings still work.

## App lock

**Settings > Security** can put a password on PowerGuard.

While it is on:

- The settings file, events and battery history are encrypted on disk.
- The app asks for the password before it reads them.
- Quitting does not turn the lock off.
- The lock can also engage after a set time without typing.
- A profile can be marked **Lock this profile with the app lock**.
- The browser extension cannot read the vault while the app lock is on.

Encryption uses Windows protection (DPAPI) with a key derived from the password. The files need both this Windows account and the password.

There is no password reset. A forgotten app-lock password means the protected data cannot be read.

## Password vault

The vault is built in. It is off until you turn it on with a master password of at least 8 characters.

- The master password is never written to disk and no hash of it is kept.
- `data\vault.json` holds a random salt, the key cost, one encrypted block, and a flag and time.
- The key is PBKDF2-HMAC-SHA256 with 600,000 rounds.
- The data is ChaCha20-Poly1305 with a 256-bit key.
- A wrong password or a changed file fails to open.

There is no recovery key. If the master password is lost, the only choice is **Delete the vault and all entries**.

The vault locks when PowerGuard closes, when the app lock locks, and after five minutes without use. **Lock now** locks it at once.

Clipboard copies are visible to other programs. Clear the clipboard when you are done.

The browser extension can unlock the vault and fill a login. Only logins go to the browser, and only while its Vault tab is unlocked.

## Input lock

**Settings > Security** has an **Input lock**. The default start key is **Ctrl + Alt + Shift + F1**. The default end key is **Ctrl + Alt + Shift + F2**.

The input lock:

- Stops the mouse, touchpad and keyboard.
- Turns every screen black for five minutes.
- Ends by itself, or when you press the end key.
- Shows the end key on the cover.
- Stays out of screen capture, so a remote viewer sees the desktop under it.
- Lets input that Windows marks as injected through, such as a remote viewer's input.

A remote tool with its own keyboard and mouse driver looks like real hardware, so its input is blocked too. A Windows administrator prompt (UAC) opens a protected screen that the lock cannot cover. A window that runs as administrator takes blocked input only while PowerGuard also runs as administrator.

A key with no modifier is not accepted.

## Updates and administrator rights

PowerGuard updates from GitHub releases. It checks the release tag and the file hash. A release can be signed, so a stolen GitHub account cannot change a signed update.

The installer and updater may ask for administrator rights to write to `C:\Program Files`. A copy that runs as administrator can install without a prompt, but that also gives the app more power. Turn on **Always run as administrator** only if you need it. **Use the Titanium system manager** adds a small restricted SYSTEM component instead of running the whole app as SYSTEM. The manager opens Guard as the signed-in user in the tray and accepts only fixed `PING` and `UPDATE` requests on a local pipe. Updates use the pinned repository, protected ProgramData staging and verified release files. Normal accounts keep read-only access to Program Files and ProgramData manager files. Use it only on a trusted PC, and turn it off if you do not need it.

With the security warning on, Titanium Guard shows a blue alert with no flashing and plays the warning sound when a Guard file is changed or missing, when a file or folder is extra or the folder structure does not match, when the manager refuses a request from an untrusted program, when something tries to start SYSTEM mode without the right rights or place, or when a protection task is changed. By default the alert is full screen and plays three times. You can change its type, screen style, window, colour, sound and voice in **Settings > Alert screen** and **Settings > Sound**. The spoken warning reads the same headline and detail that the alert shows. Repair does not raise another alert after it fixes files. The security alert has centred buttons at the bottom: OK and Fix files, plus Roll back when an earlier version is kept. Terminate program and Quarantine program appear only when Guard identified the offending program; they are hidden when they cannot work. Fix files restores shipped files and removes extra files and folders. Quarantine closes an identified program and moves its file to the Guard quarantine folder under AppData; Windows may refuse for protected or higher-rights programs. An optional setting asks Windows to close a program that Guard identifies as trying to tamper with Titanium, such as an untrusted caller on the manager pipe. This is best effort: Windows may refuse for protected or higher-rights programs, and file changes alone do not identify a process. The full check hashes every shipped file with SHA-256 and checks every folder and name at the chosen interval, every 15 minutes by default. Use **Test security warning** in Settings > System to check the alert.

## Bug reports and suggestions

**Report a bug** and **Suggest** open a GitHub issue on the repository PowerGuard updates from.

The report can include:

- What you type.
- The version.
- The folders.
- The Windows build.
- The last 200 log lines, if you leave the box ticked.

PowerGuard hides your Windows account name. It replaces a webhook address with `[webhook removed]`. Settings are not included.

A suggestion has no diagnostics section and no log attachment.

Sending a report opens a new GitHub issue page in your browser; PowerGuard sends nothing by itself and has no built-in token. If the browser cannot be opened, the report is saved in `%APPDATA%\PowerGuard\reports`.

All report buttons are disabled while offline mode is on.

## Webhook secrets

A webhook URL often contains a secret in its path. Treat it like a password.

- Use a dedicated channel.
- Do not share the URL.
- Rotate it if it leaks.
- Remember that a failed post can put the URL in the log, but PowerGuard scrubs it in reports.

See [Webhooks](webhooks.md).

## Remote commands

The command file can run code. It is powerful by design. Protect it:

- Keep `command_keys.txt` and `report_private_key.txt` out of Git.
- Use a sealed file when the build supports it.
- Review a sealed file before you commit it.
- Use a dedicated repository with the shortest access you can.
- Check `remote-commands.log` before you share it.

See [Remote commands](remote-commands.md).

## Repository message

PowerGuard reads `message.md` or `message.txt` from the same public repository as updates and commands. Anyone who can push to that repository can show a full-screen message on every PC that checks it. Protect the repository and review who has write access.

See [Message file](message-file.md).

## What PowerGuard cannot protect

- A local administrator can read or change the program and its files.
- A clipboard copy can be read by other programs.
- A webhook service can keep the message.
- A lost master password or app-lock password cannot be recovered.
- A remote viewer with administrator rights can control the PC.
- Offline mode does not stop a local process from using the network.

## Related

- [Data and logs](data-and-logs.md)
- [Webhooks](webhooks.md)
- [Remote commands](remote-commands.md)
- [Settings reference](settings-reference.md)
