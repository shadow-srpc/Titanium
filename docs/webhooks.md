# Send alerts to webhooks

PowerGuard can post a battery alarm to one or more webhook addresses. Use it to send a message to Discord, Slack or your own endpoint when the battery is low, critical or full.

A webhook is optional. PowerGuard works offline, and webhook sending is off by default.

## Before you start

You need:

- A webhook URL from your service.
- Network access on the PC.
- **Offline mode** off in PowerGuard.

The URL is a secret. Anyone with it can post to your channel. Use a dedicated channel and rotate the URL if it leaks.

## Set up a webhook

1. Open **Settings > Extras**.
2. Find the **WEBHOOK NOTIFICATION** card.
3. Turn on **Send alerts to webhooks**.
4. Paste the URL into the first address box.
5. Choose **+ Add webhook** for more addresses.
6. Choose **Send test message**.

Every non-empty address gets its own request. A failure in one does not stop the others.

When a warning, critical or fully charged battery alarm starts, PowerGuard sends the alarm text to every address. The text has the app name, the alarm headline, the alarm message and the battery percentage.

The test message is:

```text
PowerGuard test message
```

The card says that warning, critical and fully charged alerts are sent. The repository message, reminders and calendar events are not part of the PC webhook path.

## The payload

PowerGuard sends an HTTP POST with JSON:

```json
{
  "content": "PowerGuard alert text",
  "text": "PowerGuard alert text"
}
```

Both fields hold the same text:

- Discord reads `content`.
- Slack reads `text`.
- A custom endpoint can read either field.

This shape works without extra headers or a service-specific format. PowerGuard does not sign the request and does not add a custom header.

The exact alert text is built from the app name, the alarm headline, the alarm message and the battery percentage. For example:

```text
PowerGuard: Critical power! Charge device! (14%)
```

The wording can differ with your alarm settings. Use **Send test message** to see the exact shape of the request.

## Discord

1. Open the Discord server settings.
2. Open **Integrations > Webhooks**.
3. Choose **New Webhook**.
4. Pick the channel.
5. Copy the webhook URL.
6. Paste it into PowerGuard and choose **Send test message**.

Discord reads the `content` field. The test appears in the channel as a normal message.

## Slack

1. Create an incoming webhook for the Slack workspace.
2. Choose the channel.
3. Copy the webhook URL.
4. Paste it into PowerGuard and choose **Send test message**.

Slack reads the `text` field. The test appears as a message from the app.

## Your own endpoint

Your endpoint must accept:

- Method: `POST`
- Body: JSON with `content` and `text`
- Content type: `application/json`

Return a 2xx status for success. PowerGuard logs a failed post in the debug log. It does not open a window for a webhook failure.

The endpoint should tolerate one request for each configured address and each alarm. PowerGuard does not send a request again after a failure.

## Offline mode

Offline mode stops webhook requests. The webhook card shows:

> Offline mode is on. PowerGuard will not send webhook requests.

The switch and the URLs stay saved. Turn offline mode off when you want webhooks again.

## Privacy and logs

A webhook URL often contains a secret in its path. PowerGuard treats the URL as a secret:

- A bug report replaces a webhook address with `[webhook removed]`.
- A failed post in the log is scrubbed the same way.
- The URL is stored in `%APPDATA%\PowerGuard\data\settings.json`. Protect that file.

Do not paste a webhook URL into a public issue, a screenshot or a chat. If it leaks, delete the webhook in the service and make a new one.

## Test and check

If the test does not arrive:

1. Check **Offline mode** is off.
2. Check **Send alerts to webhooks** is on.
3. Check the URL has no leading or trailing spaces.
4. Choose **Send test message** again.
5. Check the channel or endpoint accepts the URL.
6. Check the debug log for `webhook failed`.

PowerGuard sends one request for each non-empty address. The request runs on its own thread. A slow endpoint does not block the alarm.

## Android

The Android app has its own webhook setting. It is separate from the PC setting and has its own addresses. See [Android app](android-app.md).

## Related

- [Security and privacy](security-and-privacy.md)
- [Data and logs](data-and-logs.md)
- [Settings reference](settings-reference.md)
- [Remote commands](remote-commands.md)
