# Troubleshooting

Use this page to find a problem and the next step. Start with the log window if you are unsure.

## First checks

1. Open **Settings > System > Debug log**.
2. Choose **Open log window**.
3. Read the newest lines.
4. Check the version in **Settings > System > Updates**.
5. Check whether **Offline mode** is on.

The log often names the cause. Do not share the log without reading it first. It can contain paths and command output.

The setup, update and rollback windows have a **View log** button. It opens the
setup log for the installer and uninstaller, and `update.log` for the updater
and rollback helper.

## Battery and alarms

| Problem | Check | Fix |
| --- | --- | --- |
| No battery detected | The PC has a battery. | Use a laptop or tablet. A desktop with no battery cannot show a level. |
| The tray icon is missing | **Start with Windows** and **Start hidden**. | Start PowerGuard from the Start menu. Check the tray overflow area. |
| No warning at 30% | The warning switch and level. | Turn on the warning level and set it above the current level. |
| The alarm does not appear | Quiet hours, pause, style and output. | Check **Settings > Schedule** and the alarm style. |
| The alarm is silent | Volume, output device, style and quiet hours. | Raise the volume and test the alarm. Check **Screen only** and **No alerts at all**. |
| The alarm comes back | Snooze or a still-low battery. | Plug in, raise the level, or dismiss the alarm. |
| The critical alarm has no buttons | **No buttons on the critical alarm** is on. | Plug in or raise the battery above the critical level. Turn the setting off to get buttons back. |
| The alarm covers the screen | It is a full-screen style. | Choose popup or corner, or press the alarm button. |
| The update alarm is blue | That is the update alarm. | It is separate from the battery alarm. See [Updates](updates.md). |

## Speech

| Problem | Check | Fix |
| --- | --- | --- |
| An alarm shows but does not speak | Voice switch, volume and output. | Turn on **Also speak the message out loud**. Raise the volume. Check the Windows output device. |
| The voice is wrong | Settings > Sound > Alert voice. | Pick another Windows voice from the list. To add a voice, install it in Windows speech settings and press **Refresh voice list**. |
| Speech continues after an alert | The alert is still open. | Close the alert. A new alert or closing the alert stops the old speech. |

## Repository message

| Problem | Check | Fix |
| --- | --- | --- |
| Nothing appears | Switch, offline mode, file name, commit, time and app state. | Turn on **Read scheduled messages from message.md or message.txt**, turn off offline mode, check that `message.md` or `message.txt` is pushed to the repository root with a valid `at:` line, check the `at:` time has passed, then press **Check the message file now**. |
| It appears at the wrong time | The `at:` time uses the local clock and time zone of this PC. | Correct the date, time or time zone, commit the file again, or delete it before the time. |
| It appears after I deleted it | PowerGuard read the file at the scheduled time before the delete reached GitHub. | Delete the file before the time. Press **OK** to close the message. |
| It stays on screen | **OK** is the only close button. | Press **OK**. |
| The time is invalid | The `at:` line must be at the top and use a real date and time. | Use `at: 2026-12-20 18:00` at the top of the message file, then commit it again. |
| It shows again | A new commit changes the file, so the message shows once for that commit. | The same commit does not show twice after **OK**. |
| Both files exist | `message.md` is used. | Keep only the file you want, or delete both to cancel. |

See [Message file](message-file.md).

## Webhooks

| Problem | Check | Fix |
| --- | --- | --- |
| No test message | Offline mode, switch and URL. | Turn off offline mode, turn on **Send alerts to webhooks**, paste the URL again. |
| A real alarm does not post | The alarm type and the webhook switch. | Webhooks send warning, critical and fully charged battery alarms. |
| Discord shows nothing | The URL is a Discord webhook and the field is `content`. | Use **Send test message**. Check the channel. |
| Slack shows nothing | The URL is a Slack incoming webhook and the field is `text`. | Use **Send test message**. Check the channel. |
| 401 or 404 | The URL is wrong or revoked. | Make a new webhook and replace the URL. |
| The log says `webhook failed` | Network or endpoint error. | Check the endpoint and the network. |

See [Webhooks](webhooks.md).

## Updates

| Problem | Check | Fix |
| --- | --- | --- |
| No update appears | Draft, tag, asset, beta setting. | Publish the release. Use a newer tag. Attach `TitaniumGuard.exe` or `PowerGuard.exe`. |
| 403 from GitHub | The hourly API rate limit. | Wait and try again. |
| The install does not start | Administrator prompt. | Accept the prompt. Check the install folder permissions. |
| The install fails | Free space and `update.log`. | Free space. Press **View log** in the update window. Try again. |
| The app is still the old version | The update did not replace the file. | Quit the app and run `updater.exe` by hand. Press **View log** to see why it stopped. |
| Rollback fails | `update.log` and the free space. | Press **View log** in the rollback window. Check the log for the step that stopped. |
| Installer fails | `setup.log` and disk space. | Press **View log** in the installer window. Check the log for the failed step. |
| Startup does not work | Sign-in entry, scope and administrator rights. | Turn on **Start with Windows**, choose **All accounts on this PC** for every user, then press **Restart as administrator** if the card asks for it. Install with **All users** so the app lives in Program Files. A standard account starts normally and never gets a UAC prompt; ask an administrator to change all-account settings. For privileged actions on standard accounts without UAC, an administrator can turn on **Use the Titanium system manager**. It starts Guard as the signed-in user in the tray and handles fixed actions such as updates. |
| Uninstaller fails | `setup.log` and whether the app is still open. | Press **View log** in the uninstaller window. Close the app and run the uninstaller as administrator. |

See [Updates](updates.md) and [UPDATING.md](../UPDATING.md).

## Commands

| Problem | Check | Fix |
| --- | --- | --- |
| A command did not run | Commit, switch, offline mode and run note. | Commit and push. Turn on commands. Turn off offline mode. |
| A setting did not change | The field name. | Use a name from [Settings reference](settings-reference.md). |
| A code block failed | The program is installed. | Install Python, Node.js or PowerShell as needed. Read the log. |
| It ran twice | The file changed in a new commit. | A new commit is a new run. Use one commit. |

See [Remote commands](remote-commands.md).

## Extension

| Problem | Check | Fix |
| --- | --- | --- |
| Popup cannot read PowerGuard | The host manifest and browser restart. | Run the installer again and restart the browser. |
| Settings do not change | PowerGuard is open. | Close PowerGuard, change the setting, then reopen it. |
| Vault is missing | App lock. | Unlock the app. |
| Alert does not show | Browser notifications and the alert choice. | Allow notifications. Check the alert style. |
| Analytics is empty | History and app usage. | Turn on app usage. Wait for history to collect. |

See [Browser extension](browser-extension.md).

## Vault and app lock

| Problem | Check | Fix |
| --- | --- | --- |
| Vault will not unlock | Master password and file. | Check the password. A changed file fails to open. |
| I forgot the vault password | There is no recovery key. | The only choice is to delete the vault. |
| I forgot the app-lock password | There is no reset. | The protected data cannot be read. |
| The browser cannot read the vault | App lock. | Unlock the app. |
| The clipboard is not cleared | Clear it yourself. | Use the Windows clipboard settings. |

See [Security and privacy](security-and-privacy.md).

## Android

| Problem | Check | Fix |
| --- | --- | --- |
| No alarm | Quiet hours, Do Not Disturb, battery optimisation. | Check the phone settings and PowerGuard settings. |
| No sound | Alarm volume, sound choice, phone state. | Raise the alarm volume. Pick a sound. Check silent mode. |
| No update | Beta channel, network, release tag. | Check the channel and the release. |
| Vault will not open | PIN and vault password. | Check both. There is no reset for a lost PIN. |

See [Android app](android-app.md).

## Performance

| Problem | Check | Fix |
| --- | --- | --- |
| High CPU | Performance mode. | Turn on performance mode. It samples the battery every five minutes instead of every minute and redraws less often. |
| Large memory use | Long history or many events. | Lower the history and event limits. |
| Slow graph | All time with a long history. | Use a shorter range. |

## Still stuck

1. Open the log window.
2. Note the version and the problem.
3. Use **Report a bug** in Settings > System.
4. Include the log if you are willing to share it. Review it first.

For release problems, see [UPDATING.md](../UPDATING.md). For source work, see [Development](development.md).
