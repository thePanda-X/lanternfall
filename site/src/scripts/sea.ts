// The night-sea scene behind the hero and the download section: drawn at a low resolution
// and scaled up by whole pixels, with the game's own lighthouse and boat sprites.
//
// <canvas data-sea data-lighthouse=URL data-boat=URL data-lit="dark|lit|on-view">
//   dark     the Lighthouse stays dark (the hero: the story hasn't started)
//   on-view  it relights the first time the scene scrolls into view (the download section)
// data-px: screen pixels per art pixel (default: about 200 art pixels tall).

import { sfx } from "./sound";

const PAL = {
  sky: ["#080a12", "#0b0e18", "#0e1220", "#111829", "#141f34", "#182640"],
  far: "#121a2b",
  farLit: "#ffe28a",
  sea: ["#1b3550", "#172d46", "#13263c", "#102033", "#0d1a2b"],
  wave: "#2a5d8a",
  waveHi: "#5590c2",
  star: "#cfe6f2",
  starDim: "#5b6b88",
  rock: "#2e2a3a",
  rockDark: "#1d1b26",
  grass: "#1f3d2b",
  grassHi: "#2d5e2c",
  glow: "255, 226, 138",
};

const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

function load(src: string): Promise<HTMLImageElement> {
  return new Promise((ok, fail) => {
    const img = new Image();
    img.onload = () => ok(img);
    img.onerror = fail;
    img.src = src;
  });
}

/** Deterministic noise, so a resize doesn't reshuffle the stars. */
function rng(seed: number) {
  return () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 2 ** 32;
  };
}

type Star = { x: number; y: number; phase: number; speed: number; big: boolean };
type Dash = { y: number; x: number; len: number; speed: number; hi: boolean };

class Scene {
  ctx: CanvasRenderingContext2D;
  w = 0;
  h = 0;
  scale = 3;
  horizon = 0;
  stars: Star[] = [];
  dashes: Dash[] = [];
  backdrop?: HTMLCanvasElement;
  lit: boolean;
  litAt = -1;
  visible = false;
  raf = 0;
  t = 0;
  last = 0;

  constructor(
    public canvas: HTMLCanvasElement,
    public lighthouse: HTMLImageElement,
    public boat: HTMLImageElement,
    mode: string,
  ) {
    this.ctx = canvas.getContext("2d")!;
    this.lit = mode === "lit";
    this.resize();
    new ResizeObserver(() => this.resize()).observe(canvas.parentElement!);
    new IntersectionObserver(
      ([e]) => {
        this.visible = e.isIntersecting;
        if (this.visible && mode === "on-view" && !this.lit && e.intersectionRatio > 0.45) this.relight();
        if (this.visible) this.start();
      },
      { threshold: [0, 0.45] },
    ).observe(canvas);
  }

  relight() {
    this.lit = true;
    this.litAt = this.t;
    sfx("sfx_beacon", 0.5);
    if (reduceMotion) this.draw();
  }

  resize() {
    const box = this.canvas.parentElement!.getBoundingClientRect();
    this.scale = Number(this.canvas.dataset.px) || Math.max(2, Math.round(box.height / 200));
    this.w = Math.ceil(box.width / this.scale);
    this.h = Math.ceil(box.height / this.scale);
    this.canvas.width = this.w;
    this.canvas.height = this.h;
    this.canvas.style.width = `${this.w * this.scale}px`;
    this.canvas.style.height = `${this.h * this.scale}px`;
    this.horizon = Math.round(this.h * 0.62);
    this.seed();
    this.paintBackdrop();
    this.draw();
  }

  seed() {
    const r = rng(7);
    this.stars = [];
    const n = Math.round((this.w * this.horizon) / 260);
    for (let i = 0; i < n; i++) {
      this.stars.push({
        x: Math.floor(r() * this.w),
        y: Math.floor(r() * (this.horizon - 12)),
        phase: r() * Math.PI * 2,
        speed: 0.3 + r() * 0.8,
        big: r() < 0.06,
      });
    }
    this.dashes = [];
    for (let y = this.horizon + 3; y < this.h; ) {
      const depth = (y - this.horizon) / (this.h - this.horizon); // 0 far .. 1 near
      const count = Math.round(this.w / (14 + depth * 26));
      for (let i = 0; i < count; i++) {
        this.dashes.push({
          y,
          x: r() * this.w,
          len: Math.round(2 + depth * 7 + r() * 3),
          speed: (1.5 + depth * 5) * (r() < 0.5 ? -1 : 1),
          hi: r() < 0.15,
        });
      }
      y += Math.max(2, Math.round(2 + depth * 6));
    }
  }

  /** Sky bands with dithered edges, far islands, the sea's base colors: drawn once. */
  paintBackdrop() {
    const c = document.createElement("canvas");
    c.width = this.w;
    c.height = this.h;
    const g = c.getContext("2d")!;
    const bands = PAL.sky.length;
    const bandH = this.horizon / bands;
    for (let i = 0; i < bands; i++) {
      const y0 = Math.round(i * bandH);
      g.fillStyle = PAL.sky[i];
      g.fillRect(0, y0, this.w, Math.ceil(bandH) + 1);
      // A checkerboard row where two bands meet: the classic pixel-art gradient.
      if (i > 0) {
        g.fillStyle = PAL.sky[i];
        for (let x = 0; x < this.w; x += 2) g.fillRect(x, y0 - 1, 1, 1);
        g.fillStyle = PAL.sky[i - 1];
        for (let x = 1; x < this.w; x += 2) g.fillRect(x, y0, 1, 1);
      }
    }
    // Far islands on the horizon.
    g.fillStyle = PAL.far;
    const humps = [
      [0.08, 26, 4],
      [0.36, 18, 3],
      [0.52, 34, 5],
      [0.93, 22, 4],
    ];
    for (const [fx, half, tall] of humps) {
      const cx = Math.round(fx * this.w);
      for (let dx = -half; dx <= half; dx++) {
        const hgt = Math.round(tall * (1 - (dx / half) ** 2));
        g.fillRect(cx + dx, this.horizon - hgt, 1, hgt);
      }
    }
    // Sea bands, darker toward the viewer.
    const seaH = this.h - this.horizon;
    PAL.sea.forEach((col, i) => {
      g.fillStyle = col;
      const y0 = this.horizon + Math.round((i / PAL.sea.length) * seaH);
      g.fillRect(0, y0, this.w, Math.ceil(seaH / PAL.sea.length) + 1);
    });
    this.backdrop = c;
  }

  start() {
    if (this.raf || reduceMotion) return;
    this.last = performance.now();
    const tick = (now: number) => {
      if (!this.visible) {
        this.raf = 0;
        return;
      }
      // ~30 fps is plenty for pixel art and kind to laptops.
      if (now - this.last >= 33) {
        this.t += Math.min(0.1, (now - this.last) / 1000);
        this.last = now;
        this.draw();
      }
      this.raf = requestAnimationFrame(tick);
    };
    this.raf = requestAnimationFrame(tick);
  }

  /** Lit right now? Relighting flickers for a second before it holds. */
  glowing(): boolean {
    if (!this.lit) return false;
    if (this.litAt < 0 || reduceMotion) return true;
    // On/off per quarter second: sputters twice, catches, holds. At most 2 flashes a second
    // (photosensitivity guidance is no more than 3).
    const pattern = [0, 1, 1, 0, 0, 1, 1, 1];
    const i = Math.floor((this.t - this.litAt) * 4);
    return i >= pattern.length || pattern[i] === 1;
  }

  draw() {
    const { ctx: g, w, h, horizon, t } = this;
    if (!this.backdrop) return;
    g.drawImage(this.backdrop, 0, 0);
    const on = this.glowing();

    // Stars twinkle.
    for (const s of this.stars) {
      const k = Math.sin(t * s.speed + s.phase);
      g.fillStyle = k > 0.55 ? PAL.star : PAL.starDim;
      g.fillRect(s.x, s.y, 1, 1);
      if (s.big && k > 0.8) {
        g.fillRect(s.x - 1, s.y, 3, 1);
        g.fillRect(s.x, s.y - 1, 1, 3);
      }
    }

    // Distant beacons answer once the Lighthouse is lit.
    if (on) {
      g.fillStyle = PAL.farLit;
      for (const fx of [0.08, 0.52, 0.93]) {
        if (Math.sin(t * 0.8 + fx * 20) > -0.8) g.fillRect(Math.round(fx * w), horizon - 6, 1, 1);
      }
    }

    // Waves.
    for (const d of this.dashes) {
      const x = (((d.x + t * d.speed) % (w + 20)) + w + 20) % (w + 20) - 10;
      g.fillStyle = d.hi ? PAL.waveHi : PAL.wave;
      g.globalAlpha = 0.35 + 0.5 * ((d.y - horizon) / (h - horizon));
      g.fillRect(Math.round(x), d.y, d.len, 1);
    }
    g.globalAlpha = 1;

    // The Lighthouse on its rock.
    const lx = Math.round(w * (w < 260 ? 0.78 : 0.72));
    const base = horizon + 5;
    for (let dy = 0; dy < 9; dy++) {
      const half = Math.round(30 - dy * dy * 0.25);
      g.fillStyle = dy < 2 ? PAL.grass : dy < 4 ? PAL.rock : PAL.rockDark;
      g.fillRect(lx - half, base - 4 + dy, half * 2, 1);
    }
    g.fillStyle = PAL.grassHi;
    g.fillRect(lx - 22, base - 4, 10, 1);
    g.fillRect(lx + 9, base - 4, 14, 1);
    const frame = on ? 1 + (Math.floor(t * 1.5) % 3) : 0;
    const top = base - 4 - 62;
    g.drawImage(this.lighthouse, frame * 32, 0, 32, 64, lx - 16, top, 32, 64);

    if (on) {
      const ly = top + 20;
      g.save();
      g.globalCompositeOperation = "lighter";
      // Halo.
      for (const [r, a] of [
        [22, 0.05],
        [13, 0.08],
        [7, 0.12],
      ]) {
        g.fillStyle = `rgba(${PAL.glow}, ${a})`;
        g.beginPath();
        g.arc(lx, ly, r, 0, Math.PI * 2);
        g.fill();
      }
      // The sweeping beam.
      const sweep = reduceMotion ? 0.35 : Math.sin(t * 0.55);
      const dir = Math.PI + sweep * 0.9;
      const len = w * 0.9;
      const spread = 0.07 + 0.05 * (1 - Math.abs(sweep));
      const grad = g.createLinearGradient(lx, ly, lx + Math.cos(dir) * len, ly + Math.sin(dir) * len);
      grad.addColorStop(0, `rgba(${PAL.glow}, 0.32)`);
      grad.addColorStop(1, `rgba(${PAL.glow}, 0)`);
      g.fillStyle = grad;
      g.beginPath();
      g.moveTo(lx, ly);
      g.lineTo(lx + Math.cos(dir - spread) * len, ly + Math.sin(dir - spread) * len);
      g.lineTo(lx + Math.cos(dir + spread) * len, ly + Math.sin(dir + spread) * len);
      g.closePath();
      g.fill();
      // Its reflection on the water.
      g.fillStyle = `rgba(${PAL.glow}, 0.45)`;
      for (let y = base + 6; y < h; y += 3) {
        const wob = Math.round(Math.sin(t * 2.2 + y * 0.7) * 2);
        const len2 = 1 + ((y * 7 + Math.floor(t * 1.5)) % 4);
        g.fillRect(lx + wob - (len2 >> 1), y, len2, 1);
      }
      g.restore();
    }

    // The boat bobbing at anchor, low in the water so it stays clear of the copy.
    const bx = Math.round(w * (w < 260 ? 0.14 : 0.16));
    const by = horizon + Math.round((h - horizon) * 0.78) + Math.round(Math.sin(t * 1.4));
    const bf = reduceMotion ? 0 : Math.floor(t * 1.5) % 3;
    g.drawImage(this.boat, bf * 32, 0, 32, 32, bx - 16, by - 26, 32, 32);
  }
}

export async function initSeas() {
  for (const canvas of document.querySelectorAll<HTMLCanvasElement>("canvas[data-sea]")) {
    const { lighthouse, boat, lit = "dark" } = canvas.dataset;
    if (!lighthouse || !boat) continue;
    try {
      const [lh, bt] = await Promise.all([load(lighthouse), load(boat)]);
      new Scene(canvas, lh, bt, lit);
    } catch {
      // No scene: the section's background color stands in.
    }
  }
}
