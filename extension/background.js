// Polls Titanium Guard through the helper program, shows the level on the icon and
// raises one alert for a low battery or a calendar event: a small window or a
// browser notification, never both.
importScripts("shared.js");

const HOST = "com.powerguard.host";
const ICON = "icons/icon128.png";
const POLL_MINUTES = 1;
const CLOSED_NOTE_ID = "powerguard-closed";
const DEFAULT_REMIND_MINUTES = 60;
const MIN_REMIND_MINUTES = 1;
const MAX_REMIND_MINUTES = 100;
const ALERT_WIDTH = 380;
const ALERT_HEIGHT = 300;
// A notification can wait in the Windows notification centre without being
// shown, so an alert can be a small window of its own, which is on screen and
// can beep. One window at a time: a new alert waits in a short queue and shows
// when the last one is dismissed.
const MAX_QUEUED_ALERTS = 5;
let alertWindowId = null;
let alertNoteSeq = 0;
const alertQueue = [];

async function showNotification(id, title, message, options) {
  try {
    await chrome.notifications.create(id, {
      type: "basic",
      iconUrl: ICON,
      title,
      message,
      priority: 2,
      ...options,
    });
  } catch (error) {
    // Notifications can be switched off for the browser; nothing else to do.
  }
}

async function openAlert(title, message, kind) {
  const stored = await chrome.storage.local.get(["popupAlerts", "last", "glassMode"]);
  if (stored.popupAlerts === false) {
    return false;
  }
  if (alertWindowId != null) {
    // The window is open. Keep this alert for when it closes, so a low battery
    // and an event in the same minute both show instead of one replacing the
    // other.
    if (alertQueue.length >= MAX_QUEUED_ALERTS) {
      alertQueue.shift();
    }
    alertQueue.push({ title, message, kind });
    return true;
  }
  // The alert window follows the same look as the popup, so a person who needs
  // the dyslexia font or high contrast gets it here too.
  const look = (stored.last && stored.last.appearance) || {};
  const motion =
    look.reduce_motion === "On" ? "1" : look.reduce_motion === "Off" ? "0" : "";
  const glass = ["acrylic", "hyper"].includes(stored.glassMode)
    ? stored.glassMode
    : "off";
  const query =
    `title=${encodeURIComponent(title)}` +
    `&message=${encodeURIComponent(message)}` +
    `&kind=${encodeURIComponent(kind || "Titanium Guard")}` +
    `&dyslexic=${look.dyslexic_font ? 1 : 0}` +
    `&contrast=${look.high_contrast ? 1 : 0}` +
    `&motion=${motion}` +
    `&glass=${glass}`;
  const url = chrome.runtime.getURL(`alert.html?${query}`);
  try {
    const win = await chrome.windows.create({
      url,
      type: "popup",
      width: ALERT_WIDTH,
      height: look.dyslexic_font ? ALERT_HEIGHT + 60 : ALERT_HEIGHT,
      focused: true,
    });
    if (win && win.id != null) {
      alertWindowId = win.id;
      return true;
    }
  } catch (error) {
    // The caller falls back to a notification.
  }
  return false;
}

async function showNextAlert() {
  const next = alertQueue.shift();
  if (!next) {
    return;
  }
  if (await openAlert(next.title, next.message, next.kind)) {
    return;
  }
  alertNoteSeq += 1;
  await showNotification(
    `powerguard-alert-${Date.now()}-${alertNoteSeq}`,
    next.title,
    next.message,
    { requireInteraction: true, silent: false }
  );
}

async function sendToHost(request) {
  try {
    const reply = await chrome.runtime.sendNativeMessage(HOST, request);
    if (reply && typeof reply === "object") {
      return reply;
    }
    return { ok: false, error: "The Titanium Guard helper gave no answer." };
  } catch (error) {
    return {
      ok: false,
      error: error && error.message ? error.message : String(error),
      missingHost: true,
    };
  }
}

function readState() {
  return sendToHost({ cmd: "state" });
}

async function notify(id, title, message) {
  const stored = await chrome.storage.local.get(["popupAlerts", "alertsOn"]);
  if (!batteryAlertsOn(stored)) {
    return;
  }
  if (alertStyle(stored) === "window") {
    if (await openAlert(title, message, "Titanium Guard")) {
      return;
    }
  }
  await showNotification(id, title, message, {
    requireInteraction: true,
    silent: false,
  });
}

async function notifyClosed(title, message) {
  const stored = await chrome.storage.local.get("popupAlerts");
  if (alertStyle(stored) === "window") {
    if (await openAlert(title, message, "Reminder")) {
      return;
    }
  }
  await showNotification(CLOSED_NOTE_ID, title, message, {
    buttons: [{ title: "Open Titanium Guard" }],
  });
}

// While Titanium Guard is closed, its own alarms cannot sound. Remind the user to
// open it, no more often than the interval chosen in the popup.
async function checkClosed(state) {
  const stored = await chrome.storage.local.get([
    "remindClosed",
    "remindEvery",
    "lastClosedNote",
  ]);
  const remind = stored.remindClosed !== false;
  const every = Math.min(
    MAX_REMIND_MINUTES,
    Math.max(MIN_REMIND_MINUTES, Number(stored.remindEvery) || DEFAULT_REMIND_MINUTES)
  );
  const last = Number(stored.lastClosedNote) || 0;

  if (!state.app_running) {
    const now = Date.now();
    if (remind && closedReminderDue(now, last, every, false)) {
      await chrome.storage.local.set({ lastClosedNote: now });
      const battery = state.battery || {};
      const level =
        typeof battery.percent === "number"
          ? ` The battery is at ${battery.percent} percent.`
          : "";
      const message = `Open Titanium Guard so its battery alarms can sound.${level}`;
      await notifyClosed("Titanium Guard is closed", message);
    }
    return;
  }

  // Open again: the next closure reminds straight away.
  if (last !== 0) {
    await chrome.storage.local.set({ lastClosedNote: 0 });
  }
}

async function showBadge(state) {
  const battery = state.battery || {};
  if (typeof battery.percent !== "number") {
    await chrome.action.setBadgeText({ text: "" });
    return;
  }
  await chrome.action.setBadgeText({ text: `${battery.percent}` });
  const level = batteryLevel(state);
  const colour = level === "crit" ? "#dc2626" : level === "warn" ? "#d97706" : "#16a34a";
  await chrome.action.setBadgeBackgroundColor({ color: colour });
}

// One notification each time the battery enters a new low level. Plugging in
// clears it, so the next drop alerts again.
async function checkBattery(state) {
  const level = batteryLevel(state);
  const stored = await chrome.storage.local.get("batteryLevel");
  const last = stored.batteryLevel === undefined ? null : stored.batteryLevel;
  if (level === last) {
    return;
  }
  await chrome.storage.local.set({ batteryLevel: level });
  if (!level) {
    return;
  }
  const percent = state.battery.percent;
  if (level === "crit") {
    await notify(
      "powerguard-battery",
      "Battery critical",
      `Battery is at ${percent} percent. Plug the charger in now.`
    );
  } else {
    await notify(
      "powerguard-battery",
      "Battery low",
      `Battery is at ${percent} percent. Plug the charger in soon.`
    );
  }
}

async function checkEvents(state) {
  const now = Date.now();
  const stored = await chrome.storage.local.get("fired");
  const fired = stored.fired || {};
  let changed = false;
  for (const reminder of state.reminders || []) {
    const at = nextOccurrence(reminder, now);
    if (at == null) {
      continue;
    }
    const key = `${reminder.id}@${at}`;
    if (fired[key]) {
      continue;
    }
    // Fire once the event is due, and still fire when a poll runs late, for
    // example when the PC was asleep over the event time.
    if (at - now <= 60 * 1000 && now - at < 10 * 60 * 1000) {
      fired[key] = at;
      changed = true;
      await notify(
        `powerguard-event-${key}`,
        reminder.name || "Titanium Guard event",
        `Starts at ${clockText(reminder.hour, reminder.minute)}.`
      );
    }
  }
  if (changed) {
    const recent = Object.entries(fired)
      .filter(([, at]) => at > now - 2 * 24 * 60 * 60 * 1000)
      .slice(-50);
    await chrome.storage.local.set({ fired: Object.fromEntries(recent) });
  }
}

async function poll() {
  const state = await readState();
  await chrome.storage.local.set({ last: state, lastAt: Date.now() });
  if (!state.ok) {
    await chrome.action.setBadgeText({ text: "" });
    return state;
  }
  await showBadge(state);
  await checkBattery(state);
  await checkEvents(state);
  await checkClosed(state);
  return state;
}

chrome.alarms.create("poll", { periodInMinutes: POLL_MINUTES });
chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "poll") {
    poll();
  }
});
chrome.windows.onRemoved.addListener((id) => {
  if (id === alertWindowId) {
    alertWindowId = null;
    showNextAlert();
  }
});
chrome.notifications.onButtonClicked.addListener((id) => {
  if (id === CLOSED_NOTE_ID) {
    sendToHost({ cmd: "open" });
  }
});
chrome.notifications.onClicked.addListener((id) => {
  if (id === CLOSED_NOTE_ID) {
    sendToHost({ cmd: "open" });
  }
});
chrome.runtime.onInstalled.addListener(() => poll());
chrome.runtime.onStartup.addListener(() => poll());
// Fill the username and password fields the user can see on the active page.
// This function is passed to chrome.scripting, so it must stand alone and must
// never use or log anything outside its two arguments.
function fillPageFields(username, password) {
  const isVisible = (field) => {
    if (!field || field.disabled || field.readOnly) {
      return false;
    }
    const style = window.getComputedStyle(field);
    if (style.visibility === "hidden" || style.display === "none" || style.opacity === "0") {
      return false;
    }
    const rect = field.getBoundingClientRect();
    return rect.width > 2 && rect.height > 2;
  };
  const setValue = (field, value) => {
    const setter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value"
    ).set;
    setter.call(field, value);
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new Event("change", { bubbles: true }));
  };

  // The closest visible text field before the password, inside the same form,
  // is almost always the username or email field. Without a form, use a field
  // whose name or id looks like one.
  const findUserField = (passwordField) => {
    const candidates = Array.from(
      document.querySelectorAll(
        'input:not([type]), input[type="text"], input[type="email"], input[type="tel"]'
      )
    ).filter(isVisible);
    if (passwordField && passwordField.form) {
      const before = candidates.filter(
        (field) =>
          field.form === passwordField.form &&
          (field.compareDocumentPosition(passwordField) & Node.DOCUMENT_POSITION_FOLLOWING)
      );
      if (before.length) {
        return before[before.length - 1];
      }
    }
    return (
      candidates.find((field) =>
        /user|email|login|account/i.test(
          [field.name, field.id, field.autocomplete, field.placeholder].join(" ")
        )
      ) || null
    );
  };

  const passwords = Array.from(
    document.querySelectorAll('input[type="password"]')
  ).filter(isVisible);
  if (!passwords.length) {
    // A sign-in page can ask for the username first and show the password box
    // on the next screen. Fill the username now; the second press fills the
    // password on the next step.
    const userOnly = username ? findUserField(null) : null;
    if (userOnly) {
      setValue(userOnly, String(username));
      userOnly.focus();
      return { ok: true, filled: 1, usernameOnly: true };
    }
    return { ok: false, error: "This page has no visible username or password field." };
  }
  const target =
    passwords.find(
      (field) => String(field.autocomplete || "").toLowerCase() === "current-password"
    ) || passwords[0];
  setValue(target, String(password || ""));

  let filled = 1;
  if (username) {
    const user = findUserField(target);
    if (user) {
      setValue(user, String(username));
      filled = 2;
    }
  }
  target.focus();
  return { ok: true, filled };
}

async function fillActiveTab(message) {
  const tabId = Number(message.tabId);
  if (!Number.isInteger(tabId)) {
    return { ok: false, error: "Open the sign-in page in a tab first." };
  }
  if (typeof message.password !== "string" || !message.password) {
    return { ok: false, error: "This entry has no password to fill." };
  }
  try {
    const results = await chrome.scripting.executeScript({
      target: { tabId },
      func: fillPageFields,
      args: [String(message.username || ""), String(message.password)],
    });
    const result = results && results[0] ? results[0].result : null;
    return result && typeof result === "object"
      ? result
      : { ok: false, error: "The page gave no answer." };
  } catch (error) {
    return {
      ok: false,
      error:
        "The browser cannot fill this page. Open the sign-in page, then try again." +
        (error && error.message ? ` (${error.message})` : ""),
    };
  }
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message && message.type === "vault-status") {
    sendToHost({ cmd: "vault_status" }).then(sendResponse);
    return true;
  }
  if (message && message.type === "vault-unlock") {
    const password = typeof message.password === "string" ? message.password : "";
    sendToHost({ cmd: "vault_unlock", password }).then(sendResponse);
    return true;
  }
  if (message && message.type === "vault-fill") {
    fillActiveTab(message).then(sendResponse);
    return true;
  }
  if (message && message.type === "state") {
    poll().then(sendResponse);
    return true;
  }
  if (message && message.type === "set") {
    (async () => {
      const reply = await sendToHost({ cmd: "set", patch: message.patch });
      if (reply.ok) {
        // New levels can change the badge and the alerts straight away.
        await poll();
      }
      sendResponse(reply);
    })();
    return true;
  }
  if (message && message.type === "open") {
    sendToHost({ cmd: "open" }).then(sendResponse);
    return true;
  }
  return false;
});

poll();
