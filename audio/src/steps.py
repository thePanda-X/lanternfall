"""Footsteps (step_grass/sand/path/stone/wood, 4 variants each) and typing clicks
(type_click, 6 variants) for Lanternfall. Built from physics-ish layers:
an impact (heel/toe), a surface texture (noise shaped per material) and, for hard
surfaces, a small resonance tuned to D major pentatonic. Everything goes through the
shared room() (size 0.5) and is levelled A-weighted (SOUND.md rule 5)."""
import sys, pathlib; sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1])); from sfx import *

STEP_LEVEL = -25.0   # dB(A), footsteps -25 +-1.5
TYPE_LEVEL = -33.0   # dB(A), typing -33 +-2


def decay_sine(freq, dur, tau, phase=0.0):
    """A damped mode: sine with an exponential decay (time constant tau, s) and a 2 ms ramp-in."""
    t = tvec(dur)
    return np.sin(2 * np.pi * freq * t + phase) * np.exp(-t / tau) * np.minimum(1, t / 0.002)


def grains(dur, rate, glen, seed, lo, hi, spread=(0.0, 1.0)):
    """Granular crunch: `rate` tiny noise bursts per second, each ~`glen` s long, band-limited
    to lo..hi Hz, random levels; grain onsets fall in the `spread` fraction of the duration."""
    r = rng(seed)
    out = np.zeros(n_of(dur))
    for _ in range(max(1, int(rate * dur))):
        g = noise(glen * r.uniform(0.6, 1.4), "white", int(r.integers(1 << 30)))
        g = g * perc(len(g) / SR, attack=0.0004)
        hi_s = max(1, len(out) - len(g))
        s = int(r.uniform(spread[0], spread[1]) * hi_s)
        out[s : s + len(g)] += g * r.uniform(0.3, 1.0)
    return bandpass(out, lo, hi)


def centroid(x):
    """Spectral centroid (Hz) - used to keep variants' brightness consistent."""
    X = np.abs(np.fft.rfft(x, 4096)) ** 2
    f = np.fft.rfftfreq(4096, 1 / SR)
    return float((f * X).sum() / (X.sum() or 1))


def finish(x, level, room_amt=0.12, lp=8000, tail=0.08):
    """Shared polish: no sub rumble, gentle top, the shared room, soft edges, A-weighted level."""
    x = highpass(x, 60, order=4)               # no sub rumble
    x = lowpass(x, lp, order=4)                # nothing harsh up top
    x = room(x, amount=room_amt, size=0.5, tail=tail)
    x = fade(trim(x, -70), 0.002, 0.012)
    return normalize_a(x, level)


def jit(r, amt):
    return 1.0 + r.uniform(-amt, amt)


def seed_of(r):
    return int(r.integers(1 << 30))


# ----------------------------------------------------------------------------- surfaces

def grass(seed):
    r = rng(100 + seed)
    d = 0.085 * jit(r, 0.12)
    # brushy blades: warm mid-band noise with a slow-ish swell and lazy decay
    brush = bandpass(noise(d, "pink", seed=seed_of(r)), 700 * jit(r, 0.15), 3500 * jit(r, 0.1))
    brush *= env_points(d, [(0, 0), (0.22 * jit(r, 0.3), 1), (0.45, 0.6), (1, 0)])
    # a few individual blade flicks (kept <= 4.5 kHz)
    flicks = grains(d, 260, 0.004, seed_of(r), 1500, 4500) * env_points(d, [(0, 0), (0.3, 1), (1, 0.1)])
    # soft foot press underneath (soil under the grass)
    press = bandpass(noise(d, "brown", seed=seed_of(r)), 120, 500) * perc(d, attack=0.008, decay=0.022)
    press /= np.max(np.abs(press)) or 1
    brush /= np.max(np.abs(brush)) or 1
    x = brush + 0.3 * flicks / (np.max(np.abs(flicks)) or 1) + 0.6 * press
    return finish(x, STEP_LEVEL + r.uniform(-0.5, 0.5), lp=4500)


def sand(seed):
    r = rng(200 + seed)
    d = 0.095 * jit(r, 0.08)
    # shuffle: heel then toe, two lobes of dense low-passed grains
    heel = env_points(d, [(0, 0), (0.08, 1), (0.35, 0.35), (0.5, 0.0), (1, 0)])
    toe_at = 0.52 * jit(r, 0.12)
    toe = env_points(d, [(0, 0), (toe_at - 0.12, 0), (toe_at, 0.7 * jit(r, 0.2)), (1, 0)])
    crunch = grains(d, 1400, 0.0025, seed_of(r), 300, 2400 * jit(r, 0.1))
    crunch = lowpass(crunch, 2200, order=4)  # muffled
    body = bandpass(noise(d, "brown", seed=seed_of(r)), 120, 500)
    x = (crunch + 0.35 * body) * (heel + toe)
    return finish(x, STEP_LEVEL + r.uniform(-0.5, 0.5), lp=4000)


def path(seed):
    r = rng(300 + seed)
    d = 0.085 * jit(r, 0.1)
    # dull thud: a falling low mode plus a low noise impact
    f0 = 135 * jit(r, 0.15)
    thud = osc("sine", glide(f0, f0 * 0.75, d), d, phase=r.uniform(0, 1)) * perc(d, attack=0.003, decay=0.011)
    impact = bandpass(noise(d, "brown", seed=seed_of(r)), 90, 700) * perc(d, attack=0.002, decay=0.014)
    # gritty contact: the sole scuffing packed dirt (400 Hz-2 kHz body)
    cstart = r.uniform(0.0, 0.004)
    contact = bandpass(noise(d, "pink", seed=seed_of(r)), 400, 2000) * perc(d, attack=0.002, decay=0.016 * jit(r, 0.3))
    contact = mix(contact, at=[cstart])[: n_of(d)]
    # a little grit: sparse small grains, with randomized timing per variant
    grit = grains(d, 500 * jit(r, 0.3), 0.002, seed_of(r), 600, 3000, spread=(r.uniform(0, 0.15), r.uniform(0.5, 0.9)))
    grit *= env_points(d, [(0, 0), (0.1, 1), (0.6, 0.3), (1, 0)])
    nz = lambda v: v / (np.max(np.abs(v)) or 1)
    x = 0.6 * nz(thud) + 0.6 * nz(impact) + 0.45 * nz(contact) + 0.6 * 0.6 * nz(grit)
    return finish(x, STEP_LEVEL + r.uniform(-0.5, 0.5), lp=7000)


def stone(seed):
    r = rng(400 + seed)
    d = 0.075 * jit(r, 0.1)
    # short click transient (hard sole on rock), soft-edged and below 8 kHz
    click = bandpass(noise(0.012, "white", seed=seed_of(r)), 2500, 7000) * perc(0.012, attack=0.002, decay=0.0025)
    # firm tap body: band noise, quick decay
    tap = bandpass(noise(d, "pink", seed=seed_of(r)), 400, 2500) * perc(d, attack=0.002, decay=0.012)
    # tiny resonance of the slab, on the key: A5 or B5 with a faint fifth/fourth above
    fr, fr2 = [(note("A5"), note("E6")), (note("B5"), note("E6")), (note("A5"), note("D6")), (note("B5"), note("F#6"))][seed % 4]
    ring = decay_sine(fr, d, 0.018 * jit(r, 0.2), r.uniform(0, 6)) + 0.4 * decay_sine(fr2, d, 0.010, r.uniform(0, 6))
    low = decay_sine(note("D3") if seed % 2 else note("E3"), d, 0.012)
    nz = lambda v: v / (np.max(np.abs(v)) or 1)
    x = mix(0.5 * nz(click), nz(tap) + 0.18 * nz(ring) + 0.3 * nz(low))
    return finish(x, STEP_LEVEL + r.uniform(-0.5, 0.5), room_amt=0.13, lp=8000)


def wood(seed):
    r = rng(500 + seed)
    d = 0.11 * jit(r, 0.05)
    # hollow plank: low body modes on the key (E3/A3/B3 or D3/F#3/A3), cut ~4 dB vs the knock
    chords = [("E3", "A3", "B3"), ("D3", "F#3", "A3"), ("E3", "A3", "B3"), ("D3", "E3", "A3")]
    m1, m2, m3 = (note(n) for n in chords[seed % 4])
    body = (decay_sine(m1, d, 0.032 * jit(r, 0.15), r.uniform(0, 6))
            + 0.7 * decay_sine(m2, d, 0.026 * jit(r, 0.15), r.uniform(0, 6))
            + 0.4 * decay_sine(m3, d, 0.022 * jit(r, 0.15), r.uniform(0, 6))
            + 0.25 * decay_sine(note("B4") if seed % 2 else note("A4"), d, 0.012, r.uniform(0, 6)))  # hollow "tok"
    body /= np.max(np.abs(body)) or 1
    # knock: the sole hitting the plank, noise through plank formants (upper ones raised)
    k = noise(0.03, "white", seed=seed_of(r)) * perc(0.03, attack=0.002, decay=0.005 * jit(r, 0.3))
    knock = formants(k, [m1 * 3, 1100 * jit(r, 0.1), 2300 * jit(r, 0.08)], q=4, gains=[0.7, 0.9, 0.5])
    knock /= np.max(np.abs(knock)) or 1
    # same knock-to-body balance on every plank: the D3 planks are darker, so pick the knock
    # level (0.6-1.2) that lands each variant near the same ~620 Hz centroid
    at = [0, r.uniform(0, 0.002)]
    aim = 620 * jit(r, 0.06)
    kg = min(np.linspace(0.6, 1.2, 25), key=lambda g: abs(centroid(mix(0.63 * body, g * knock, at=at)) - aim))
    x = mix(0.63 * body, kg * knock, at=at)
    return finish(x, STEP_LEVEL + r.uniform(-0.5, 0.5), room_amt=0.15, lp=6000)


def type_click(seed):
    r = rng(600 + seed)
    d = 0.022 * jit(r, 0.15)
    # soft key tick: a mid-band click (kept ~0.5 so it doesn't dominate), the key bottoming
    # out on A4 (the main body), and a faint plastic ring on E7.
    # (each key differs: tick band, a second tiny release tick, ring/thock balance)
    tick = bandpass(noise(d, "white", seed=seed_of(r)), 1000 * jit(r, 0.2), 3500 * jit(r, 0.12)) * perc(d, attack=0.002, decay=0.003 * jit(r, 0.3))
    tick2 = bandpass(noise(d, "white", seed=seed_of(r)), 1200, 3500) * perc(d, attack=0.002, decay=0.0015)
    tick = mix(tick, r.uniform(0.15, 0.45) * tick2, at=[0, r.uniform(0.003, 0.008)])[: n_of(d)]
    ring = decay_sine(note("E7"), d, 0.004 * jit(r, 0.4), r.uniform(0, 6))
    thock = decay_sine(note("A4"), d, r.uniform(0.0035, 0.007), r.uniform(0, 6))
    tick = 0.55 * jit(r, 0.1) * tick / (np.max(np.abs(tick)) or 1)
    ring = r.uniform(0.05, 0.12) * ring
    # pick the thock level (0.4-0.8) that puts each key near a 1.1 kHz centroid, so all six
    # keys share one tone colour even though their noise ticks differ
    aim = 1100 * jit(r, 0.1)
    g = min(np.linspace(0.4, 0.8, 17), key=lambda g: abs(centroid(tick + ring + g * thock) - aim))
    x = tick + ring + g * thock
    # tail 0.04: typing has its own 20-80 ms limit; rule 6's tail >= 0.08 is for steps/voices
    return finish(x, TYPE_LEVEL + r.uniform(-0.5, 0.5), room_amt=0.06, lp=5000, tail=0.04)


if __name__ == "__main__":
    for name, fn in [("step_grass", grass), ("step_sand", sand), ("step_path", path),
                     ("step_stone", stone), ("step_wood", wood)]:
        save_variants(name, [fn(i) for i in range(4)])
    save_variants("type_click", [type_click(i) for i in range(6)])
