# Appearance and accessibility

PowerGuard has a dark card look by default. You can change the theme, the alert look, the text size and the accessibility options.

## Theme

Open **Settings > System > Appearance**.

The theme choices are:

- **Match Windows**: follows the Windows light or dark setting.
- **Light**.
- **Dark**.
- **Blue night**.
- **Black**.
- **Custom**.

**Custom** lets you pick three colours:

- The background.
- Cards and panels.
- The accent for titles, selection and links.

Text switches between dark and light automatically, based on how bright the background is. If the background and accent are both very light, the page warns that the accent may be hard to read.

## Alert screen

Open **Settings > Alert screen**.

Each alert has its own card:

- **Warning alert**
- **Critical alert**
- **Fully charged alert**
- **Security (tamper) alert**

Each card sets:

- **Shows as**: sound and screen, sound only, or screen only.
- **Screen style**: whole screen, large window or corner popup.
- **Show this alert in its own window while Titanium Guard is open**.
- **Only a Dismiss button (no snooze)** for the battery alerts.
- The corner position for a corner popup.
- The message text. For the security alert this is the fallback when no details are available.
- The alert colour.

The volume, repeat count and speech are on **Settings > Sound**. The security alert is whole screen, blue and with three sounds by default, with no flashing. Its voice reads the same headline and detail that it shows. Security alerts have centred action buttons at the bottom of the screen. They show OK and Fix files. They also show Roll back when an earlier Guard version is kept, and Terminate program and Quarantine program only when Guard identified the offending program, such as an untrusted system manager caller. Other alerts have their own buttons, such as Snooze and OK for reminders or Update now and Later for updates. Long alert text shrinks to fit so the buttons stay visible, with no scroll box.

## Popup and text look

The **Popup and text look** card sets:

- **Corner popup size**: 60% to 200%.
- **Distance from the screen edge**: 0 to 120 px.
- **Alert text size**: 60% to 200%.
- **Auto-close notices and reminders after**: 0 to 600 seconds. 0 means stay until a button is pressed. Battery alarms never auto-close.
- **Pulse the background**.
- **Show a battery bar on battery alerts**.

**Reset to default** puts the popup and text back to 100%, 16 px from the edge, no auto-close, pulse on and bar on.

## Extra info on alerts

The **Extra info on alerts** card can show:

- The battery percentage.
- The estimated time left.
- The clock.

## Accessibility

Open **Settings > System > Accessibility**.

### Animations

- **Match Windows** turns animations off when Windows' Animation effects setting is off.
- **Reduced** stops the pulsing alert background and all UI animation.
- **Full** forces animations on.

### High contrast

**High contrast** uses a near-black background, off-white text and thicker outlines. Every text pair stays at or above 4.5:1, and nothing is pure black on pure white.

### Dyslexia-friendly text

**Dyslexia-friendly text** uses the bundled OpenDyslexic font. It widens letter and word spacing, adds line height and makes body text about 16 pt.

The window widens to 741 x 820 so the dashboard header and the settings rail keep their shape.

## Fonts

The `fonts\` folder beside the program holds the fonts PowerGuard uses:

- `Ubuntu-Light.ttf` for normal text.
- `OpenDyslexic-Regular.otf` for dyslexia-friendly text.

Both are also built into the program. Their licences sit beside them.

To use another font:

1. Put a `.ttf` or `.otf` file in `fonts\`.
2. Restart PowerGuard.

Up to eight valid fonts are loaded, in file-name order, ahead of the built-in font. Files named like the built-in fonts are skipped, so the loose copies do not take over.

## Window

Open **Settings > System > Window**.

- **Remember where the window is** keeps the place, size and page. It is off by default.
- **Open on the home page, scrolled to the top** is on by default.

On a touch screen, a flick keeps the page moving after your finger lifts. A mouse wheel scrolls as before.

## Gentle mode

Open **Settings > Schedule > Gentle mode**.

When a game, video or presentation is fullscreen, PowerGuard can show alerts as a corner popup instead of a full-screen alarm. This keeps the alarm visible without taking the screen.

## Performance mode

Open **Settings > System > Performance**.

**Performance mode** lowers CPU and memory use:

- It samples the battery every five minutes instead of every minute.
- It redraws the window every five seconds instead of every two.
- It stops the pulsing alert background.
- It saves history less often.

Alarms still fire on time.

## Related

- [Settings reference](settings-reference.md)
- [Alarms and reminders](alarms-and-reminders.md)
- [Troubleshooting](troubleshooting.md)
- [README.md](../README.md#fonts)
