// The small window the extension opens when an alert is due. Windows can keep a
// browser notification in its notification centre without showing it, so this
// window puts the message on screen, and a short beep says it is there.

const params = new URLSearchParams(location.search);
const title = params.get("title") || "Titanium Guard";
const message = params.get("message") || "";
const kind = params.get("kind") || "Titanium Guard";

// The same look as the popup: dyslexia text, high contrast and reduced motion.
const systemReduced =
  window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
const motion = params.get("motion");
document.body.classList.toggle("dyslexic", params.get("dyslexic") === "1");
document.body.classList.toggle("high-contrast", params.get("contrast") === "1");
document.body.classList.toggle(
  "no-motion",
  motion === "1" || (motion !== "0" && Boolean(systemReduced))
);

// The glass look is an extension setting. It is passed in the alert URL so the
// small window matches the popup without another storage read.
const glass = params.get("glass") || "off";
document.body.classList.toggle("glass-acrylic", glass === "acrylic");
document.body.classList.toggle("glass-hyper", glass === "hyper");

// Use the same alert colours as the desktop app: dark red for critical, amber
// for a warning, green for full and blue for news or an event.
const haystack = `${kind || ""} ${title || ""}`.toLowerCase();
const tone = /critical|\bcrit\b/.test(haystack)
  ? "tone-crit"
  : /low|warn|not charging|fast drain/.test(haystack)
    ? "tone-warn"
    : /full|charged/.test(haystack)
      ? "tone-ok"
      : /event|reminder|update|snooz/.test(haystack)
        ? "tone-info"
        : "";
if (tone) {
  document.body.classList.add(tone);
}

document.title = title;
document.getElementById("alert-title").textContent = title;
document.getElementById("alert-kind").textContent = kind;
document.getElementById("alert-message").textContent = message;
document.getElementById("alert-note").textContent = new Date().toLocaleTimeString();

// A short two-tone beep. A window that Chrome will not let play sound simply
// stays quiet; the message is still on screen.
function beep() {
  try {
    const Audio = window.AudioContext || window.webkitAudioContext;
    if (!Audio) {
      return;
    }
    const ctx = new Audio();
    const start = ctx.currentTime + 0.05;
    const tone = (at, frequency, length) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.value = frequency;
      gain.gain.setValueAtTime(0.0001, at);
      gain.gain.exponentialRampToValueAtTime(0.16, at + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
      osc.connect(gain).connect(ctx.destination);
      osc.start(at);
      osc.stop(at + length + 0.02);
    };
    tone(start, 880, 0.16);
    tone(start + 0.22, 660, 0.2);
    if (ctx.state === "suspended") {
      ctx.resume();
    }
  } catch (error) {
    // No sound is fine; the window is the alert.
  }
}

beep();

document.getElementById("alert-dismiss").addEventListener("click", () => window.close());

document.getElementById("alert-open").addEventListener("click", async () => {
  try {
    await chrome.runtime.sendMessage({ type: "open" });
  } catch (error) {
    // Nothing to do if the worker is asleep; closing is still right.
  }
  window.close();
});

// Escape closes the window, like every other small window.
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    window.close();
  }
});
