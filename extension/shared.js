// Helpers used by both the background worker and the popup.

// "warn", "crit" or null for the level the battery is at right now.
// Plugged in means no low battery alert.
function batteryLevel(state) {
  const battery = state.battery || {};
  const profile = state.profile || {};
  const percent = battery.percent;
  if (typeof percent !== "number" || battery.plugged) {
    return null;
  }
  const critical = typeof profile.crit === "number" ? profile.crit : 15;
  const warning = typeof profile.warn === "number" ? profile.warn : 30;
  if (profile.crit_on !== false && percent <= critical) {
    return "crit";
  }
  if (profile.warn_on !== false && percent <= warning) {
    return "warn";
  }
  return null;
}

// How a low battery, an event or the closed reminder appears: one window or
// one notification. The low battery and event alerts can also be turned off,
// without touching the closed reminder.
function alertStyle(stored) {
  return stored && stored.popupAlerts === false ? "notification" : "window";
}

function batteryAlertsOn(stored) {
  return !(stored && stored.alertsOn === false);
}

// When an event next rings, in milliseconds since 1970, or null when it is
// off, all day, or a one-off event in the past.
function nextOccurrence(reminder, nowMs) {
  if (!reminder || !reminder.enabled || reminder.all_day) {
    return null;
  }
  const hour = Number(reminder.hour) || 0;
  const minute = Number(reminder.minute) || 0;
  if (reminder.repeat === "Once") {
    const date = new Date(
      Number(reminder.year) || 1970,
      (Number(reminder.month) || 1) - 1,
      Number(reminder.day) || 1,
      hour,
      minute,
      0,
      0
    );
    return date.getTime() >= nowMs ? date.getTime() : null;
  }
  const start = new Date(nowMs);
  start.setHours(hour, minute, 0, 0);
  if (reminder.repeat === "Daily") {
    if (start.getTime() < nowMs) {
      start.setDate(start.getDate() + 1);
    }
    return start.getTime();
  }
  // Custom weekdays, Sunday first, the same order Titanium Guard saves.
  const days = Array.isArray(reminder.days) ? reminder.days : [];
  const first = start.getTime();
  for (let offset = 0; offset < 8; offset += 1) {
    const candidate = new Date(first);
    candidate.setDate(candidate.getDate() + offset);
    if (!days[candidate.getDay()]) {
      continue;
    }
    if (candidate.getTime() >= nowMs) {
      return candidate.getTime();
    }
  }
  return null;
}

// True when a "Titanium Guard is closed" reminder is due. `lastMs` of 0 means no
// reminder has been shown yet, so the first check after the browser starts
// shows one.
function closedReminderDue(nowMs, lastMs, everyMinutes, appRunning) {
  if (appRunning) {
    return false;
  }
  const last = Number(lastMs) || 0;
  if (last <= 0) {
    return true;
  }
  const every = Math.min(100, Math.max(1, Number(everyMinutes) || 60)) * 60 * 1000;
  return nowMs - last >= every;
}

// A program's name as a person says it. The data files hold the file name, so
// "code" is Visual Studio Code and "explorer" is File Explorer.
const FRIENDLY_APPS = {
  code: "Visual Studio Code (VS Code)",
  "code - insiders": "Visual Studio Code Insiders",
  brave: "Brave",
  "brave browser": "Brave",
  chrome: "Google Chrome",
  msedge: "Microsoft Edge",
  firefox: "Firefox",
  explorer: "File Explorer",
  notepad: "Notepad",
  cmd: "Command Prompt",
  windowsterminal: "Windows Terminal",
  wt: "Windows Terminal",
  powershell: "PowerShell",
  pwsh: "PowerShell",
  winword: "Microsoft Word",
  excel: "Microsoft Excel",
  powerpnt: "Microsoft PowerPoint",
  outlook: "Microsoft Outlook",
  teams: "Microsoft Teams",
  "ms-teams": "Microsoft Teams",
  slack: "Slack",
  discord: "Discord",
  spotify: "Spotify",
  steam: "Steam",
  vlc: "VLC",
  zoom: "Zoom",
  photoshop: "Adobe Photoshop",
  obs64: "OBS Studio",
  taskmgr: "Task Manager",
  control: "Control Panel",
  systemsettings: "Windows Settings",
};

function friendlyApp(name) {
  const key = String(name || "").toLowerCase();
  return FRIENDLY_APPS[key] || String(name || "");
}

function clockText(hour, minute) {
  const h = String(Number(hour) || 0).padStart(2, "0");
  const m = String(Number(minute) || 0).padStart(2, "0");
  return `${h}:${m}`;
}

// One unit of a countdown: "1 hour", "3 days".
function unitText(count, one, many) {
  return `${count} ${count === 1 ? one : many}`;
}

// A countdown as the two largest units it needs, in the same words the app
// uses: "in 4 months 2 weeks", "in 1 day 6 hours", "in 45 secs". A month is
// 30 days and a year is 365 days, as in the app.
function inText(ms) {
  const secs = Math.round(ms / 1000);
  if (secs <= 0) {
    return "now";
  }
  const units = [
    [31536000, "year", "years"],
    [2592000, "month", "months"],
    [604800, "week", "weeks"],
    [86400, "day", "days"],
    [3600, "hour", "hours"],
    [60, "minute", "minutes"],
    [1, "sec", "secs"],
  ];
  const parts = [];
  let left = secs;
  for (const [size, one, many] of units) {
    const count = Math.floor(left / size);
    if (count <= 0) {
      continue;
    }
    parts.push(unitText(count, one, many));
    left -= count * size;
    if (parts.length === 2) {
      break;
    }
  }
  return `in ${parts.join(" ")}`;
}

function dayText(at) {
  const date = new Date(at);
  const today = new Date();
  const tomorrow = new Date();
  tomorrow.setDate(tomorrow.getDate() + 1);
  const same = (a, b) =>
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate();
  if (same(date, today)) {
    return "Today";
  }
  if (same(date, tomorrow)) {
    return "Tomorrow";
  }
  return date.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" });
}
