// Scroll progress, told the game's way: each [data-section] that scrolls into view relights
// one of the header's beacons, reveals its .reveal blocks, and gives Ferrous something to say.

import { sfx } from "./sound";

const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

export function initProgress() {
  const sections = [...document.querySelectorAll<HTMLElement>("[data-section]")];
  const beacons = [...document.querySelectorAll<HTMLElement>("[data-progress-beacon]")];
  const counter = document.querySelector<HTMLElement>("[data-progress-count]");
  const ferrous = document.querySelector<HTMLElement>("[data-ferrous]");
  const lit = new Set<string>();

  const light = (id: string) => {
    if (lit.has(id)) return;
    lit.add(id);
    const b = beacons.find((el) => el.dataset.progressBeacon === id);
    if (b) {
      b.classList.add("lit");
      if (lit.size > 1) sfx("sfx_beacon", 0.18);
    }
    if (counter) counter.textContent = String(lit.size);
  };

  // Reveal blocks a little before they're fully on screen.
  const revealer = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (e.isIntersecting) {
          e.target.classList.add("seen");
          revealer.unobserve(e.target);
        }
      }
    },
    { rootMargin: "0px 0px -12% 0px" },
  );
  document.querySelectorAll(".reveal").forEach((el) => revealer.observe(el));

  // The section in the middle of the screen is the current one.
  const watcher = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        const id = (e.target as HTMLElement).dataset.section!;
        light(id);
        ferrous?.dispatchEvent(new CustomEvent("lf-say", { detail: id }));
      }
    },
    { rootMargin: "-45% 0px -45% 0px" },
  );
  sections.forEach((s) => watcher.observe(s));

  // Clicking a header beacon jumps to its section.
  for (const b of beacons) {
    b.addEventListener("click", () => {
      document.getElementById(b.dataset.progressBeacon!)?.scrollIntoView({ behavior: reduceMotion ? "auto" : "smooth" });
    });
  }
}
