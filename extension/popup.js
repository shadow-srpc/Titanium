// The popup: status, analytics, settings and logs from the Titanium Guard data
// files, through the helper program. Every control is disabled while the app
// runs or the app lock is on, because the app owns the files then.

const HOUR_COUNT = 24;
const KINDS = {
  Plugged: ["Plugged in", "ok"],
  Unplugged: ["Unplugged", "info"],
  Warning: ["Low battery", "warn"],
  Critical: ["Critical", "crit"],
  Full: ["Charged", "ok"],
  ChargeGuard: ["Charging guard", "ok"],
  NotCharging: ["Not charging", "warn"],
  FastDrain: ["Fast drain", "warn"],
  Reminder: ["Event", "info"],
  Focus: ["Focus session", "info"],
  Snoozed: ["Snoozed", "muted"],
  Update: ["Update", "info"],
  Test: ["Test", "muted"],
};

let currentState = null;
let noteOverride = null;
let rangeMode = "day";
let tab = "status";

// The reminder waits at least 1 minute and at most 100.
const REMIND_MIN = 1;
const REMIND_MAX = 100;
const REMIND_DEFAULT = 60;

function hourText(hour) {
  return `${String(hour).padStart(2, "0")}:00`;
}

// Any value the box or an older version holds, put back inside the range.
function remindMinutes(value) {
  const minutes = Math.round(Number(value) || REMIND_DEFAULT);
  return Math.min(REMIND_MAX, Math.max(REMIND_MIN, minutes));
}

// ---- tabs ----

async function loadTab() {
  const stored = await chrome.storage.local.get("popupTab");
      tab = ["status", "analytics", "settings", "logs"].includes(stored.popupTab)
    ? stored.popupTab
    : "status";
  showTab(tab);
}

function showTab(name) {
  tab = name;
  for (const button of document.querySelectorAll("[data-tab]")) {
    button.classList.toggle("active", button.dataset.tab === name);
  }
  for (const panel of document.querySelectorAll(".panel")) {
    panel.hidden = panel.id !== `panel-${name}`;
  }
  chrome.storage.local.set({ popupTab: name });
  if (name === "analytics") {
    renderAnalytics(currentState);
  }
  if (name === "logs") {
    renderLogs(currentState);
  }
}

function wireTabs() {
  for (const button of document.querySelectorAll("[data-tab]")) {
    button.addEventListener("click", () => showTab(button.dataset.tab));
  }
  for (const button of document.querySelectorAll("[data-range]")) {
    button.addEventListener("click", () => {
      rangeMode = ["week", "all"].includes(button.dataset.range)
        ? button.dataset.range
        : "day";
      for (const chip of document.querySelectorAll("[data-range]")) {
        chip.classList.toggle("active", chip.dataset.range === rangeMode);
      }
      renderAnalytics(currentState);
    });
  }
}

// ---- glass appearance, kept by the browser ----

function glassMode(value) {
  return ["off", "acrylic", "hyper"].includes(value) ? value : "off";
}

function applyGlass(mode) {
  const chosen = glassMode(mode);
  document.body.classList.toggle("glass-acrylic", chosen === "acrylic");
  document.body.classList.toggle("glass-hyper", chosen === "hyper");
}

async function loadGlass() {
  const stored = await chrome.storage.local.get("glassMode");
  const chosen = glassMode(stored.glassMode);
  const select = document.getElementById("glass_mode");
  if (select) {
    select.value = chosen;
  }
  applyGlass(chosen);
}

function wireGlass() {
  const select = document.getElementById("glass_mode");
  if (!select) {
    return;
  }
  select.addEventListener("change", async () => {
    const chosen = glassMode(select.value);
    select.value = chosen;
    await chrome.storage.local.set({ glassMode: chosen });
    applyGlass(chosen);
  });
}

// ---- the closed reminder, kept by the browser ----

async function loadReminder() {
  const stored = await chrome.storage.local.get(["remindClosed", "remindEvery"]);
  const on = stored.remindClosed !== false;
  document.getElementById("remind_closed").checked = on;
  document.getElementById("remind_every").value = String(remindMinutes(stored.remindEvery));
  document.getElementById("remind_every").disabled = !on;
}

// One alert, either a small window or a browser notification. The low battery
// and event alerts have their own button; the closed reminder keeps its own
// switch, so turning these alerts off does not turn that reminder off.
async function loadPopupAlerts() {
  const stored = await chrome.storage.local.get(["popupAlerts", "alertsOn"]);
  const on = batteryAlertsOn(stored);
  const windowOn = alertStyle(stored) === "window";
  const button = document.getElementById("alerts_toggle");
  button.textContent = on ? "Turn off" : "Turn on";
  button.setAttribute("aria-pressed", String(on));
  document.getElementById("popup_alerts").checked = windowOn;
  document.getElementById("popup_note").textContent = !on
    ? "Low battery and event alerts are off. The reminder to open Titanium Guard is a separate setting; the switch below sets how it appears."
    : windowOn
      ? "A low battery and an event open one small window with the message and a short beep. The reminder to open Titanium Guard is separate."
      : "A low battery and an event use one browser notification. The reminder to open Titanium Guard is separate.";
}

function wirePopupAlerts() {
  const toggle = document.getElementById("popup_alerts");
  toggle.addEventListener("change", async () => {
    await chrome.storage.local.set({ popupAlerts: toggle.checked });
    loadPopupAlerts();
  });
  document.getElementById("alerts_toggle").addEventListener("click", async () => {
    const stored = await chrome.storage.local.get("alertsOn");
    await chrome.storage.local.set({ alertsOn: stored.alertsOn === false });
    loadPopupAlerts();
  });
}

function wireReminder() {
  const toggle = document.getElementById("remind_closed");
  const every = document.getElementById("remind_every");
  toggle.addEventListener("change", async () => {
    await chrome.storage.local.set({ remindClosed: toggle.checked, lastClosedNote: 0 });
    every.disabled = !toggle.checked;
    render(currentState);
  });
  every.addEventListener("change", async () => {
    const minutes = remindMinutes(every.value);
    every.value = String(minutes);
    await chrome.storage.local.set({ remindEvery: minutes, lastClosedNote: 0 });
    render(currentState);
  });
  every.addEventListener("blur", () => {
    every.value = String(remindMinutes(every.value));
  });
}

function renderReminder(state) {
  const note = document.getElementById("remind_note");
  const every = document.getElementById("remind_every");
  const on = document.getElementById("remind_closed").checked;
  const minutes = remindMinutes(every.value);
  const period = minutes === 1 ? "minute" : minutes === 60 ? "hour" : `${minutes} minutes`;
  note.className = "note";
  if (!state || !state.ok) {
    note.textContent = "Needs the helper program to know whether Titanium Guard is open.";
    return;
  }
  if (state.app_running) {
    note.textContent = "Titanium Guard is open. This reminder waits until it is closed.";
    return;
  }
  note.textContent = on
    ? `Titanium Guard is closed, so its alarms cannot sound. This browser reminds you every ${period}. This reminder is separate from the low battery and event alerts. The Browser alerts switch below sets how it appears.`
    : "Titanium Guard is closed. Reminders are off, so nothing will tell you.";
}

function fillHours() {
  for (const id of ["quiet_start", "quiet_end"]) {
    const select = document.getElementById(id);
    for (let hour = 0; hour < HOUR_COUNT; hour += 1) {
      const option = document.createElement("option");
      option.value = String(hour);
      option.textContent = hourText(hour);
      select.append(option);
    }
  }
}

async function ask(message) {
  try {
    const reply = await chrome.runtime.sendMessage(message);
    return reply || { ok: false, error: "No answer from the extension worker." };
  } catch (error) {
    return { ok: false, error: error && error.message ? error.message : String(error) };
  }
}

async function refresh() {
  currentState = await ask({ type: "state" });
  render(currentState);
}

// The popup follows the look chosen in Titanium Guard: dyslexia-friendly text,
// reduced motion and high contrast. Motion set to Auto follows Windows.
function appearance(state) {
  const look = (state && state.appearance) || {};
  const systemReduced =
    window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const motion =
    look.reduce_motion === "On" || (look.reduce_motion !== "Off" && Boolean(systemReduced));
  return {
    dyslexic: Boolean(look.dyslexic_font),
    contrast: Boolean(look.high_contrast),
    motion,
  };
}

function applyAppearance(state) {
  const look = appearance(state);
  document.body.classList.toggle("dyslexic", look.dyslexic);
  document.body.classList.toggle("high-contrast", look.contrast);
  document.body.classList.toggle("no-motion", look.motion);
}

// ---- status ----

function render(state) {
  const ok = Boolean(state && state.ok);
  applyAppearance(state);
  const battery = (state && state.battery) || {};
  const profile = (state && state.profile) || {};
  const tone = ok ? batteryLevel(state) || (battery.plugged ? "ok" : "") : "muted";

  const arc = document.getElementById("gauge-arc");
  const circumference = 2 * Math.PI * 52;
  const percent = ok && typeof battery.percent === "number" ? battery.percent : null;
  arc.setAttribute("stroke-dasharray", String(circumference));
  arc.setAttribute(
    "stroke-dashoffset",
    String(circumference * (1 - (percent == null ? 0 : Math.max(0, Math.min(100, percent)) / 100)))
  );
  arc.setAttribute("class", `gauge-arc ${percent == null ? "muted" : tone}`);

  document.getElementById("percent").textContent = percent == null ? "--" : String(percent);
  document.getElementById("state").textContent = !ok
    ? "Cannot read Titanium Guard"
    : percent == null
      ? "Battery level unknown"
      : battery.plugged
        ? "Plugged in"
        : "On battery";

  const pill = document.getElementById("pill");
  pill.textContent = !ok
    ? "no data"
    : state.locked
      ? "locked"
      : tone === "crit"
        ? "critical"
        : tone === "warn"
          ? "low"
          : battery.plugged
            ? "charging"
            : "ok";
  pill.className = `pill ${!ok ? "" : state.locked ? "" : tone === "crit" ? "crit" : tone === "warn" ? "warn" : "ok"}`;

  document.getElementById("levels").textContent =
    ok && profile.name
      ? `${profile.name} · low at ${profile.warn}% · critical at ${profile.crit}%`
      : "";
  const source = !ok
    ? ""
    : battery.source === "history"
      ? "Level from the last saved battery sample"
      : battery.source === "windows"
        ? "Live level from Windows"
        : "";
  document.getElementById("source").textContent =
    ok && !state.app_running ? `${source} · Titanium Guard is closed` : source;

  renderSpark(state && state.samples);
  renderFacts(state);
  renderEvents(state && state.reminders);
  renderRecent(state && state.events);
  renderSettings(state);
  renderProfile(state);
  renderReminder(state);
  renderFooter(state, appearance(state));
  if (tab === "analytics") {
    renderAnalytics(state);
  }
  if (tab === "logs") {
    renderLogs(state);
  }
}

function renderSpark(samples) {
  const host = document.getElementById("spark-chart");
  const range = document.getElementById("spark-range");
  host.textContent = "";
  host.className = "spark-chart";
  range.textContent = "";
  const points = (samples || []).filter((s) => typeof s.pct === "number");
  if (points.length < 2) {
    host.classList.add("empty");
    host.textContent = "Not enough history yet.";
    return;
  }
  const values = points.map((p) => p.pct);
  range.textContent = `${Math.min(...values)}% – ${Math.max(...values)}%`;
  host.append(chartSvg(points, 320, 56));
}

// A line of the level over time, filled underneath. `preserveAspectRatio` lets
// the same drawing stretch to any width.
function chartSvg(points, width, height) {
  const values = points.map((p) => p.pct);
  const low = Math.min(...values);
  const high = Math.max(...values);
  const pad = 3;
  const span = Math.max(1, high - low);
  const step = (width - pad * 2) / Math.max(1, points.length - 1);
  const coords = points.map((point, index) => [
    pad + index * step,
    height - pad - ((point.pct - low) / span) * (height - pad * 2),
  ]);
  const line = coords
    .map(([x, y], index) => `${index ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`)
    .join(" ");
  const area = `${line} L${coords[coords.length - 1][0].toFixed(1)} ${height - pad} L${pad} ${height - pad} Z`;

  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
  svg.setAttribute("preserveAspectRatio", "none");

  // A flat tint under the line, like the graph in the desktop app.
  const fill = document.createElementNS(ns, "path");
  fill.setAttribute("d", area);
  fill.setAttribute("class", "spark-area");
  const stroke = document.createElementNS(ns, "path");
  stroke.setAttribute("d", line);
  stroke.setAttribute("class", "spark-line");
  const [lastX, lastY] = coords[coords.length - 1];
  const dot = document.createElementNS(ns, "circle");
  dot.setAttribute("cx", lastX.toFixed(1));
  dot.setAttribute("cy", lastY.toFixed(1));
  dot.setAttribute("r", "2.6");
  dot.setAttribute("class", "spark-dot");
  svg.append(fill, stroke, dot);
  return svg;
}

// "3h 20m left" from Windows, or the charger state when there is no estimate.
function timeLeftText(state) {
  const secs = state && state.battery ? state.battery.secs_left : null;
  if (typeof secs !== "number" || secs <= 0) {
    return null;
  }
  const mins = Math.round(secs / 60);
  if (mins < 60) {
    return `${mins}m`;
  }
  return `${Math.floor(mins / 60)}h ${String(mins % 60).padStart(2, "0")}m`;
}

// The three small facts under the ring: time left, drain and where the level
// came from.
function renderFacts(state) {
  const battery = (state && state.battery) || {};
  const time = document.getElementById("fact-time");
  const drain = document.getElementById("fact-drain");
  const source = document.getElementById("fact-source");
  if (!state || !state.ok) {
    time.textContent = "--";
    drain.textContent = "--";
    source.textContent = "--";
    return;
  }
  const left = timeLeftText(state);
  time.textContent = left ? `${left} left` : battery.plugged ? "Charging" : "--";

  const points = (state.samples || []).filter(
    (s) => typeof s.pct === "number" && !s.plugged
  );
  let rate = null;
  if (points.length >= 2) {
    const first = points[0];
    const last = points[points.length - 1];
    const hours = (last.ts - first.ts) / 3600;
    if (hours >= 0.2) {
      rate = (first.pct - last.pct) / hours;
    }
  }
  drain.textContent = rate == null ? "--" : `${Math.abs(rate).toFixed(1)}%/h`;
  source.textContent =
    battery.source === "windows" ? "Windows" : battery.source === "history" ? "Saved" : "--";
}

function emptyItem(text) {
  const item = document.createElement("li");
  item.className = "empty";
  item.textContent = text;
  return item;
}

function renderEvents(reminders) {
  const list = document.getElementById("events");
  const count = document.getElementById("event-count");
  list.textContent = "";
  count.textContent = "";

  const now = Date.now();
  const next = (reminders || [])
    .filter((reminder) => reminder.enabled)
    .map((reminder) => ({ reminder, at: nextOccurrence(reminder, now) }))
    .filter((entry) => entry.reminder.all_day || entry.at != null)
    .sort((a, b) => (a.at || 0) - (b.at || 0))
    .slice(0, 5);

  if (!next.length) {
    list.append(emptyItem("No events are switched on."));
    return;
  }
  count.textContent = `${next.length} coming up`;

  for (const { reminder, at } of next) {
    const item = document.createElement("li");
    const main = document.createElement("div");
    main.className = "event-main";
    const name = document.createElement("span");
    name.className = "event-name";
    name.textContent = reminder.name;
    const meta = document.createElement("span");
    meta.className = "event-meta";
    meta.textContent = reminder.all_day
      ? "All day"
      : `${dayText(at)} · ${clockText(reminder.hour, reminder.minute)}`;
    main.append(name, meta);

    const when = document.createElement("span");
    when.className = "event-when";
    when.textContent = reminder.all_day ? "" : inText(at - now);

    item.append(main, when);
    list.append(item);
  }
}

function renderRecent(events) {
  const list = document.getElementById("recent");
  list.textContent = "";
  const newest = (events || []).slice(0, 5);
  if (!newest.length) {
    list.append(emptyItem("No activity recorded."));
    return;
  }
  for (const event of newest) {
    const [label, tone] = KINDS[event.kind] || [event.kind || "Activity", "muted"];
    const item = document.createElement("li");
    const dot = document.createElement("span");
    dot.className = `dot ${tone}`;
    const name = document.createElement("span");
    name.className = "recent-label";
    name.textContent = label;
    const note = document.createElement("span");
    note.className = "recent-note";
    note.textContent =
      typeof event.percent === "number" ? `${event.percent}%` : (event.note || "").slice(0, 18);
    const when = document.createElement("span");
    when.className = "recent-when";
    when.textContent = event.when || "";
    item.append(dot, name, note, when);
    list.append(item);
  }
}

// ---- analytics ----

// One or two letters for the round badge beside an app name.
function initials(name) {
  const words = String(name || "?")
    .replace(/[^\p{L}\p{N} ]/gu, " ")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (!words.length) {
    return "?";
  }
  const first = words[0][0] || "?";
  const second = words.length > 1 ? words[1][0] : "";
  return `${first}${second}`.toUpperCase();
}

function secondsText(secs) {
  const total = Math.max(0, Math.round(Number(secs) || 0));
  if (total < 60) {
    return `${total}s`;
  }
  const mins = Math.round(total / 60);
  if (mins < 60) {
    return `${mins} min`;
  }
  return `${Math.floor(mins / 60)}h ${String(mins % 60).padStart(2, "0")}m`;
}

function statCard(label, value) {
  const box = document.createElement("div");
  box.className = "stat";
  const strong = document.createElement("strong");
  strong.textContent = value;
  const span = document.createElement("span");
  span.textContent = label;
  box.append(strong, span);
  return box;
}

function renderAnalytics(state) {
  const host = document.getElementById("chart");
  const range = document.getElementById("chart-range");
  const stats = document.getElementById("stats");
  const note = document.getElementById("chart-note");
  host.textContent = "";
  stats.textContent = "";
  range.textContent = "";
  note.className = "note";

  if (!state || !state.ok) {
    host.textContent = "No data yet.";
    note.textContent = "Start Titanium Guard once so it writes its data files.";
    renderUsage(state);
    return;
  }
  const raw = rangeMode === "all"
    ? (state.all_samples || state.week_samples || state.samples)
    : rangeMode === "week"
      ? state.week_samples
      : state.samples;
  const points = (raw || []).filter((s) => typeof s.pct === "number");
  if (points.length < 2) {
    host.classList.add("empty");
    host.textContent = "Not enough history for this range yet.";
    note.textContent = "The app keeps about one sample a minute.";
    renderUsage(state);
    return;
  }
  host.classList.remove("empty");
  host.append(chartSvg(points, 320, 120));

  const values = points.map((p) => p.pct);
  const low = Math.min(...values);
  const high = Math.max(...values);
  const average = values.reduce((sum, v) => sum + v, 0) / values.length;
  // The change and the drain count only the minutes that were really on
  // battery: a charger in the middle of the range is not discharge time, and
  // a gap while the app was closed is not either.
  let batteryHours = 0;
  let batteryDrop = 0;
  for (let i = 1; i < points.length; i += 1) {
    const before = points[i - 1];
    const after = points[i];
    if (before.plugged || after.plugged) {
      continue;
    }
    const hours = (after.ts - before.ts) / 3600;
    // A gap longer than half an hour is a closed app or a sleep, not use.
    if (hours <= 0 || hours > 0.5) {
      continue;
    }
    batteryHours += hours;
    batteryDrop += Math.max(0, before.pct - after.pct);
  }
  const perHour = batteryHours >= 0.2 ? batteryDrop / batteryHours : null;
  const plugged = points.filter((p) => p.plugged).length;
  const live = typeof state.battery.percent === "number"
    ? state.battery.percent
    : points[points.length - 1].pct;

  range.textContent = `${low}% – ${high}%`;
  stats.append(
    statCard("Now", `${live}%`),
    statCard("Average", `${Math.round(average)}%`),
    statCard("Lowest", `${low}%`),
    statCard("Highest", `${high}%`),
    statCard("Change", perHour == null ? "—" : `−${batteryDrop}%`),
    statCard("Drain", perHour == null ? "—" : `${perHour.toFixed(1)}%/h`),
    statCard("Charging", `${Math.round((plugged / points.length) * 100)}% of the time`),
    statCard("Samples", String(points.length))
  );

  const days = Math.max(0.1, (points[points.length - 1].ts - points[0].ts) / 86400);
  const kept = rangeMode === "day"
    ? "The chart shows the last 24 hours."
    : rangeMode === "all"
      ? days < 1
        ? "Titanium Guard kept less than a day of battery history, so the chart shows all of it."
        : `The chart shows all ${days.toFixed(1)} days of battery history kept on this PC.`
      : days < 1
        ? "Titanium Guard kept less than a day of samples, so the chart shows all of it."
        : `Titanium Guard kept ${days.toFixed(1)} days of samples, so the chart shows all of them.`;
  note.textContent = `${
    perHour == null
      ? "Not enough time on battery in this range to show a drain."
      : `The level fell ${batteryDrop} points over ${batteryHours.toFixed(1)} hours on battery.`
  } ${kept}`;
  renderUsage(state);
}

function renderUsage(state) {
  const today = document.getElementById("usage-today");
  const week = document.getElementById("usage-week");
  const all = document.getElementById("usage-all");
  const hint = document.getElementById("usage-hint");
  const note = document.getElementById("usage-note");
  today.textContent = "";
  week.textContent = "";
  all.textContent = "";
  hint.textContent = "";
  note.className = "note";

  if (!state || !state.ok) {
    note.textContent = "No data yet.";
    return;
  }
  if (!state.app_usage_on) {
    note.textContent =
      "App use tracking is off. Turn on Track app use above, or in Titanium Guard under Settings, Extras.";
    return;
  }

  const draw = (host, rows, total) => {
    if (!rows || !rows.length) {
      const empty = document.createElement("div");
      empty.className = "empty";
      empty.textContent = "Nothing recorded.";
      host.append(empty);
      return;
    }
    for (const row of rows) {
      const label = friendlyApp(row.name);
      const line = document.createElement("div");
      line.className = "usage-row";
      const avatar = document.createElement("span");
      avatar.className = "usage-avatar";
      avatar.textContent = initials(label);
      const name = document.createElement("span");
      name.className = "usage-name";
      name.textContent = label;
      const secs = document.createElement("span");
      secs.className = "usage-time";
      secs.textContent = secondsText(row.secs);
      const bar = document.createElement("div");
      bar.className = "usage-bar";
      const fill = document.createElement("i");
      fill.style.width = `${Math.max(2, Math.round((row.secs / Math.max(1, total)) * 100))}%`;
      bar.append(fill);
      line.append(avatar, name, secs, bar);
      host.append(line);
    }
  };

  const usage = state.usage || { today: [], week: [], all: [] };
  const sum = (rows) => (rows || []).reduce((total, row) => total + (Number(row.secs) || 0), 0);
  // The helper sends the full day, week and all-time totals, because the lists
  // keep only the top six programs.
  const todayTotal = Number(usage.today_total) || sum(usage.today);
  const weekTotal = Number(usage.week_total) || sum(usage.week);
  const allRows = usage.all || usage.week || [];
  const allTotal = Number(usage.all_total) || sum(allRows);
  draw(today, usage.today, todayTotal);
  draw(week, usage.week, weekTotal);
  draw(all, allRows, allTotal);
  hint.textContent = `${secondsText(todayTotal)} today`;
  note.textContent =
    `${secondsText(allTotal)} recorded all time. The newest day in usage.json counts as today. ` +
    "The time is the time a program was in front, kept on this PC only.";
}

// ---- logs ----

function renderLogs(state) {
  const host = document.getElementById("log-lines");
  const name = document.getElementById("log-name");
  const note = document.getElementById("log-note");
  const filter = document.getElementById("log-filter").value.trim().toLowerCase();
  host.textContent = "";
  name.textContent = "";
  note.className = "note";

  if (!state || !state.ok) {
    host.textContent = "No log to read yet.";
    note.textContent = "Start Titanium Guard once so it writes its log.";
    return;
  }
  const log = state.log || { name: "", lines: [] };
  name.textContent = log.name || "no log file";
  const lines = (log.lines || []).filter(
    (line) => !filter || line.toLowerCase().includes(filter)
  );
  // A refresh must not pull a reader away from the lines they are reading.
  const pinned = host.scrollTop + host.clientHeight >= host.scrollHeight - 12;
  host.textContent = lines.length ? lines.join("\n") : "No lines match that filter.";
  // The newest line is at the bottom, which is where a log is read from.
  if (pinned) {
    host.scrollTop = host.scrollHeight;
  }
  note.textContent =
    "The last 80 lines of the newest log file. Webhook addresses are hidden before a line leaves Titanium Guard.";
}

function wireLogChips() {
  for (const chip of document.querySelectorAll("[data-log-filter]")) {
    chip.addEventListener("click", () => {
      document.getElementById("log-filter").value = chip.dataset.logFilter || "";
      for (const other of document.querySelectorAll("[data-log-filter]")) {
        other.classList.toggle("active", other === chip);
      }
      renderLogs(currentState);
    });
  }
}

function wireLogs() {
  document.getElementById("log-filter").addEventListener("input", () => {
    const value = document.getElementById("log-filter").value.trim().toLowerCase();
    for (const chip of document.querySelectorAll("[data-log-filter]")) {
      chip.classList.toggle("active", (chip.dataset.logFilter || "") === value);
    }
    renderLogs(currentState);
  });
  document.getElementById("log-copy").addEventListener("click", async () => {
    const text = document.getElementById("log-lines").textContent || "";
    try {
      await navigator.clipboard.writeText(text);
      document.getElementById("log-note").textContent = "Copied to the clipboard.";
    } catch (error) {
      document.getElementById("log-note").textContent = "The browser refused the clipboard.";
    }
  });
}

// ---- settings ----

function editable(state) {
  return Boolean(state && state.ok && !state.app_running && !state.locked);
}

function renderProfile(state) {
  const select = document.getElementById("profile");
  const note = document.getElementById("profile-note");
  select.textContent = "";
  for (const profile of (state && state.profiles) || []) {
    const option = document.createElement("option");
    option.value = String(profile.index);
    option.textContent = profile.locked ? `${profile.name} (locked)` : profile.name;
    select.append(option);
  }
  const current = state && state.profile ? state.profile.index : 0;
  select.value = String(current);
  select.disabled = !editable(state) || Boolean(state && state.per_profile);

  note.className = "note";
  note.textContent = "";
  if (!state || !state.ok) {
    return;
  }
  if (state.app_running) {
    note.textContent = "Close Titanium Guard to switch profile.";
  } else if (state.per_profile) {
    note.textContent =
      "Each profile keeps its own alarm settings, so switch profiles in Titanium Guard.";
  } else {
    note.textContent = "Switching here changes the profile Titanium Guard uses the next time it starts.";
  }
}

function renderSettings(state) {
  const profile = (state && state.profile) || {};
  const canEdit = editable(state);

  for (const key of ["warn", "crit", "full"]) {
    const value = profile[key];
    document.getElementById(`${key}-value`).textContent =
      typeof value === "number" ? `${value} %` : "--";
  }

  for (const input of document.querySelectorAll("[data-profile-key]")) {
    input.checked = Boolean(profile[input.dataset.profileKey]);
    input.disabled = !canEdit;
  }

  for (const input of document.querySelectorAll("[data-key]")) {
    const value = state && state[input.dataset.key];
    if (input.type === "checkbox") {
      input.checked = Boolean(value);
    } else if (value != null && document.activeElement !== input) {
      // A refresh must not overwrite a value the user is typing.
      input.value = String(value);
    }
    input.disabled = !canEdit;
  }

  // The helper keeps these two under `appearance`, not at the top level.
  // Reading the top level here made the switch show off after every save, so
  // the next click sent true again and the setting could never be turned off.
  const look = (state && state.appearance) || {};
  for (const input of document.querySelectorAll("[data-appearance-key]")) {
    input.checked = Boolean(look[input.dataset.appearanceKey]);
    input.disabled = !canEdit;
  }

  for (const input of document.querySelectorAll("[data-num]")) {
    const value = state && state[input.dataset.num];
    if (typeof value === "number" && document.activeElement !== input) {
      input.value = String(Math.round(value * 100) / 100);
    }
    input.disabled = !canEdit;
  }

  for (const button of document.querySelectorAll("[data-level]")) {
    button.disabled = !canEdit;
  }
  document.getElementById("quiet-times").style.opacity = state && state.quiet_on ? "1" : "0.5";
  const silentExtra = document.getElementById("silent-fix-extra");
  if (silentExtra) {
    silentExtra.hidden = !(state && state.silent_fix_updates);
  }

  document.getElementById("write-hint").textContent = !state || !state.ok
    ? ""
    : state.locked
      ? "app lock is on"
      : state.app_running
        ? "close Titanium Guard to edit"
        : "saved to settings.json";

  const note = document.getElementById("settings-note");
  note.className = "note";
  note.textContent = "";
  if (noteOverride) {
    note.textContent = noteOverride;
    return;
  }
  if (!state || !state.ok) {
    note.textContent =
      state && state.missingHost
        ? "Titanium Guard is not installed, or its browser link is missing. Install Titanium Guard, then run setup again."
        : (state && state.error) || "The helper program gave no answer.";
    note.className = "note bad";
    return;
  }
  if (state.locked) {
    note.textContent =
      "App lock is on, so Titanium Guard has encrypted its data. Turn the lock off in Titanium Guard to let the browser read it.";
    return;
  }
  if (state.app_running) {
    note.textContent =
      "Titanium Guard is open. It saves its own settings while it runs, so close it before you change them here.";
    return;
  }
  note.textContent =
    "Changes are written to settings.json. Titanium Guard reads them the next time it starts.";
}

function renderFooter(state, look) {
  const button = document.getElementById("open-app");
  const running = Boolean(state && state.ok && state.app_running);
  button.disabled = running;
  button.textContent = running ? "Titanium Guard is open" : "Open Titanium Guard";
  const parts = [];
  if (look && look.dyslexic) parts.push("dyslexia text");
  if (look && look.contrast) parts.push("high contrast");
  if (look && look.motion) parts.push("reduced motion");
  document.getElementById("footnote").textContent =
    state && state.ok
      ? parts.length
        ? `From Titanium Guard: ${parts.join(", ")}`
        : "Reads the local data files"
      : "No data yet";
}

function showSaveResult(reply) {
  if (reply && reply.ok) {
    currentState = reply;
    noteOverride = "Saved. Start Titanium Guard to use the new settings.";
  } else {
    noteOverride = (reply && reply.error) || "Could not save the change.";
  }
  render(currentState);
  const note = document.getElementById("settings-note");
  if (!(reply && reply.ok)) {
    note.className = "note bad";
  }
  setTimeout(() => {
    noteOverride = null;
    refresh();
  }, 6000);
}

async function save(patch) {
  noteOverride = null;
  const reply = await ask({ type: "set", patch });
  showSaveResult(reply);
}

function stepLevel(key, by) {
  if (!editable(currentState)) {
    return;
  }
  const value = Number((currentState.profile || {})[key]);
  if (!Number.isFinite(value)) {
    return;
  }
  const next = Math.max(1, Math.min(100, value + by));
  if (next !== value) {
    save({ [key]: next });
  }
}

function wire() {
  const manifest = chrome.runtime.getManifest();
  const version = manifest.version_name || manifest.version;
  const versionPill = document.getElementById("version");
  if (versionPill && version) {
    versionPill.textContent = `v${version}`;
  }
  fillHours();
  wireGlass();
  loadGlass();
  wireReminder();
  loadReminder();
  wirePopupAlerts();
  loadPopupAlerts();
  wireTabs();
  wireLogs();
  wireLogChips();
  loadTab();

  document.getElementById("reload").addEventListener("click", refresh);

  document.getElementById("profile").addEventListener("change", (event) => {
    save({ active_profile: Number(event.target.value) });
  });

  for (const button of document.querySelectorAll("[data-level]")) {
    button.addEventListener("click", () => {
      stepLevel(button.dataset.level, Number(button.dataset.by));
    });
  }

  for (const input of document.querySelectorAll("[data-profile-key]")) {
    input.addEventListener("change", () => {
      save({ [input.dataset.profileKey]: input.checked });
    });
  }

  for (const input of document.querySelectorAll("[data-key]")) {
    input.addEventListener("change", () => {
      const silentExtra = document.getElementById("silent-fix-extra");
      if (input.dataset.key === "silent_fix_updates" && silentExtra) {
        silentExtra.hidden = !input.checked;
      }
      if (input.type === "checkbox") {
        save({ [input.dataset.key]: input.checked });
      } else {
        save({ [input.dataset.key]: Number(input.value) });
      }
    });
  }

  for (const input of document.querySelectorAll("[data-appearance-key]")) {
    input.addEventListener("change", () => {
      save({ [input.dataset.appearanceKey]: input.checked });
    });
  }

  for (const input of document.querySelectorAll("[data-num]")) {
    input.addEventListener("change", () => {
      const low = Number(input.min);
      const high = Number(input.max);
      let value = Number(input.value);
      if (!Number.isFinite(value)) {
        value = low;
      }
      value = Math.min(high, Math.max(low, value));
      input.value = String(value);
      save({ [input.dataset.num]: value });
    });
  }

  document.getElementById("open-app").addEventListener("click", async () => {
    const reply = await ask({ type: "open" });
    if (!reply || !reply.ok) {
      showSaveResult(reply);
      return;
    }
    noteOverride = "Starting Titanium Guard...";
    render(currentState);
    setTimeout(() => {
      noteOverride = null;
      refresh();
    }, 4000);
  });
}

wire();
refresh();
setInterval(refresh, 15000);
