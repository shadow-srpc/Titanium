# Send a message

PowerGuard has more than one way to show or send a message. Use this page to choose the right one.

## Choose the path

| You want to... | Use | Where it goes |
| --- | --- | --- |
| Send a battery alarm to Discord, Slack or your server | [Webhooks](webhooks.md) | The network, to the URL you set. |
| Show `message.md` or `message.txt` from the repository full screen after a chosen time | [Message file](message-file.md) | This PC reads it from GitHub. |
| Show a short message from the repository command file | [Remote commands](remote-commands.md) | This PC only. |
| Report a bug or send a suggestion | **Settings > System > Bug reports** | GitHub issue. |
| Send a phone battery alarm to a webhook | [Android app](android-app.md) | The phone webhook list. |

PowerGuard is not a chat app. It has no inbox and no direct messages.

## Send a network message with a webhook

1. Open **Settings > Extras**.
2. Turn on **Send alerts to webhooks**.
3. Add the webhook URL.
4. Choose **Send test message**.

When a warning, critical or fully charged battery alarm starts, PowerGuard posts the alarm text to every URL. The JSON body has both `content` and `text`, so Discord and Slack can read it.

See [Webhooks](webhooks.md) for the payload and setup steps.

## Show a scheduled message from the repository

1. In the root of the repository, create `message.md` or `message.txt` with a time line at the top:

   ```text
   at: 2026-12-20 18:00

   The server will restart at 18:30.
   Save your work before then.
   ```

2. Commit and push the file on the default branch. If both files exist, PowerGuard uses `message.md`.
3. Open **Settings > System > Updates**.
4. Turn on **Read scheduled messages from message.md or message.txt**.
5. Press **Check the message file now**, or wait for the next check.
6. Press **OK** when the full-screen message appears.

At the time in the file, PowerGuard reads the repository again. If the file is still there, the message opens full screen. If you deleted it first, nothing shows. A Markdown file formats simple Markdown; a text file shows as written.

There is no dashboard card. Delete `message.md` and `message.txt` from the repository before the time to cancel the message.

See [Message file](message-file.md) for the time format, size limit and settings.

## Show a short message from a command

Add this line to `execute_command.txt`:

```text
@action toast The backup drive is connected
```

The message appears in the PowerGuard window. The command file must be committed and pushed, and the command switch must be on.

See [Remote commands](remote-commands.md).

## Report a bug or suggestion

1. Open **Settings > System > Bug reports**.
2. Choose **Report a bug...** or **Suggest an idea...**.
3. Type the message.
4. Send it.

The report opens a GitHub issue. It can include the version, the Windows build and the last 200 log lines. PowerGuard hides your account name and removes webhook addresses.

See [Security and privacy](security-and-privacy.md).

## What leaves the PC

| Path | Leaves the PC? |
| --- | --- |
| Webhook | Yes, to the URL you set. |
| Repository message | No. PowerGuard reads `message.md` or `message.txt` from GitHub. |
| `@action toast` | No. |
| Bug report or suggestion | Yes, to GitHub. |
| Android webhook | Yes, from the phone. |

Offline mode stops the network paths. The repository message, the command check and a toast from the repository need the network, so offline mode pauses them.

## Related

- [Webhooks](webhooks.md)
- [Message file](message-file.md)
- [Remote commands](remote-commands.md)
- [Android app](android-app.md)
- [Security and privacy](security-and-privacy.md)
