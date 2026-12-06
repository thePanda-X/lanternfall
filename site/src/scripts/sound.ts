// Opt-in sound: off until the visitor turns it on, remembered in localStorage. The title
// music and the sea play softly in a loop; small effects mark beacons, runs and clicks.

const KEY = "lf-sound";
const base = "/audio/";

let enabled = false;
try {
  enabled = localStorage.getItem(KEY) === "on";
} catch {
  // Storage blocked: sound just starts off.
}

let loops: HTMLAudioElement[] | null = null;
let unlocked = false;

function startLoops() {
  if (!enabled || !unlocked) return;
  loops ??= [
    ["music_title", 0.32],
    ["amb_waves", 0.22],
  ].map(([name, vol]) => {
    const a = new Audio(`${base}${name}.mp3`);
    a.loop = true;
    a.volume = vol as number;
    return a;
  });
  for (const a of loops) a.play().catch(() => {});
}

function stopLoops() {
  for (const a of loops ?? []) a.pause();
}

// Browsers only let pages play audio after a click or key press.
function unlock() {
  unlocked = true;
  startLoops();
  window.removeEventListener("pointerdown", unlock);
  window.removeEventListener("keydown", unlock);
}
window.addEventListener("pointerdown", unlock);
window.addEventListener("keydown", unlock);

export function soundOn(): boolean {
  return enabled;
}

export function setSound(on: boolean) {
  enabled = on;
  try {
    localStorage.setItem(KEY, on ? "on" : "off");
  } catch {
    /* not remembered, still works */
  }
  if (on) {
    unlocked = true;
    startLoops();
  } else {
    stopLoops();
  }
  document.dispatchEvent(new CustomEvent("lf-sound", { detail: on }));
}

/** Play a one-shot effect (public/audio/<name>.mp3) if sound is on. */
export function sfx(name: string, volume = 0.5) {
  if (!enabled || !unlocked) return;
  const a = new Audio(`${base}${name}.mp3`);
  a.volume = volume;
  a.play().catch(() => {});
}

/** Wire up every [data-sound-toggle] button. */
export function initSoundToggles() {
  const buttons = document.querySelectorAll<HTMLButtonElement>("[data-sound-toggle]");
  const paint = () => {
    for (const b of buttons) {
      b.setAttribute("aria-pressed", String(enabled));
      b.setAttribute("aria-label", enabled ? b.dataset.labelOn! : b.dataset.labelOff!);
      b.title = b.getAttribute("aria-label")!;
    }
  };
  for (const b of buttons) {
    b.addEventListener("click", () => {
      setSound(!enabled);
      if (enabled) sfx("ui_toggle", 0.5);
    });
  }
  document.addEventListener("lf-sound", paint);
  paint();
}
