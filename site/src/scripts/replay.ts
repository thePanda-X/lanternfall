// Plays the forge replay (ForgeReplay.astro) in a loop while it's on screen:
// Run -> the forge rejects the code -> Ferrous explains -> ".clone()" is typed -> Run ->
// the right output -> a beacon relights. Pause/Replay buttons; reduced motion = no autoplay.

import { sfx } from "./sound";

const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
const FIX = ".clone()";

class Cancelled extends Error {}

class Replay {
  gen = 0;
  running = false;
  userPaused = reduceMotion;
  visible = false;
  root: HTMLElement;
  run: HTMLElement;
  fix: HTMLElement;
  status: HTMLElement;
  toggle: HTMLButtonElement;
  fixLine: string;

  constructor(root: HTMLElement) {
    this.root = root;
    this.run = root.querySelector("[data-run]")!;
    this.fix = root.querySelector("[data-fix]")!;
    this.status = root.querySelector("[data-status]")!;
    this.toggle = root.querySelector("[data-toggle]")!;
    // Column where ".clone()" goes: the length of line 3 before the ";".
    this.fixLine = root.querySelector('[data-line="3"] .src')!.textContent!.replace(";", "");

    this.toggle.addEventListener("click", () => {
      this.userPaused = !this.userPaused;
      if (this.userPaused) this.stop();
      else this.start();
      this.paint();
    });
    root.querySelector("[data-restart]")!.addEventListener("click", () => {
      this.userPaused = false;
      this.stop();
      this.start();
      this.paint();
    });
    new IntersectionObserver(
      ([e]) => {
        this.visible = e.isIntersecting;
        if (this.visible && !this.userPaused) this.start();
        if (!this.visible) this.stop();
      },
      { threshold: 0.35 },
    ).observe(root);
    this.paint();
  }

  paint() {
    const playing = !this.userPaused;
    this.toggle.textContent = playing ? this.toggle.dataset.labelPause! : this.toggle.dataset.labelPlay!;
    this.toggle.setAttribute("aria-pressed", String(!playing));
  }

  stop() {
    this.gen++;
    this.running = false;
  }

  start() {
    if (this.running) return;
    this.running = true;
    this.root.classList.add("playing");
    this.loop(++this.gen).catch((e) => {
      if (!(e instanceof Cancelled)) throw e;
    });
  }

  async loop(gen: number) {
    const wait = (ms: number) =>
      new Promise<void>((ok) => setTimeout(ok, ms)).then(() => {
        if (gen !== this.gen) throw new Cancelled();
      });
    const steps = (sel: string) => [...this.root.querySelectorAll<HTMLElement>(`${sel} [data-step]`)];
    const show = async (sel: string, gap: number) => {
      for (const s of steps(sel)) {
        s.classList.add("shown");
        await wait(gap);
      }
    };
    const press = async () => {
      this.run.classList.add("pressed");
      sfx("sfx_run", 0.4);
      await wait(180);
      this.run.classList.remove("pressed");
    };

    for (;;) {
      // Reset: the starter code, nothing run yet.
      this.root.dataset.state = "idle";
      this.fix.textContent = "";
      this.root.querySelectorAll("[data-step]").forEach((s) => s.classList.remove("shown"));
      this.status.textContent = "Ln 1, Col 1";
      await wait(900);

      await press();
      await wait(450);
      this.root.dataset.state = "error";
      sfx("sfx_error", 0.35);
      await show(".out-error", 380);
      await wait(3400);

      // Type the fix where rustc's help says.
      this.root.dataset.state = "typing";
      const col = this.fixLine.length + 1;
      this.status.textContent = `Ln 3, Col ${col}`;
      await wait(700);
      for (let i = 1; i <= FIX.length; i++) {
        this.fix.textContent = FIX.slice(0, i);
        this.status.textContent = `Ln 3, Col ${col + i}`;
        sfx(`type_click_${i % 3}`, 0.25);
        await wait(110 + ((i * 37) % 60));
      }
      this.fix.innerHTML = '.<span class="tok-func">clone</span>()';
      await wait(900);

      await press();
      await wait(450);
      this.root.dataset.state = "ok";
      sfx("sfx_success", 0.4);
      await show(".out-ok", 450);
      sfx("sfx_beacon", 0.4);
      await wait(5200);
    }
  }
}

export function initReplays() {
  document.querySelectorAll<HTMLElement>("[data-replay]").forEach((r) => new Replay(r));
}
