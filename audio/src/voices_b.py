import sys, pathlib; sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1])); from sfx import *
"""Character voices, set B: elder, captain, warden, clerk, gears, automaton, static.

Each voice = 6 single-syllable blips (up to 160 ms incl. the shared room() tail), level -21 dB(A)
A-weighted. Human voices: glottal source (saw / pulse + breath) with a per-variant pitch contour,
through vowel formants (a/e/i/o/u varied), soft attack and release. Gears = mechanical blips.
"""

LEVEL = -21.0


def contour(f0, shape, dur, amt):
    """Pitch curve around f0. shape: 'fall', 'rise', 'arch', 'level', 'dip'. amt in semitones."""
    x = np.linspace(0, 1, n_of(dur))
    if shape == "fall":
        st = amt * (0.5 - x ** 0.8)
    elif shape == "rise":
        st = amt * (x - 0.5)
    elif shape == "arch":
        st = amt * (np.sin(np.pi * x) - 0.5)
    elif shape == "dip":
        st = amt * (0.5 - np.sin(np.pi * x))
    else:  # level, with a tiny settle at the very start
        st = amt * 0.15 * np.exp(-x * 12)
    return f0 * 2 ** (st / 12)


def finish(x, amount=0.13, tail=0.08):
    """Shared room (one room: size=0.5, only amount varies), then A-weighted level."""
    y = room(x, amount=amount, size=0.5, tail=tail)
    return normalize_a(y, LEVEL)


# ----------------------------------------------------------------------------- elder
def elder(i):
    """Cartographer Vela: soft, breathy, warm, ~160 Hz, gentle falling contours."""
    vow = ["a", "o", "e", "u", "a", "i"][i]
    f0 = 160 * 2 ** ([0, -1, 1, -2, 2, 0][i] / 12)
    dur = 0.072
    f = contour(f0, ["fall", "fall", "arch", "fall", "fall", "dip"][i], dur, [2.5, 3.0, 1.5, 2.0, 3.5, 1.2][i])
    # tiny age tremor
    f = f * (1 + 0.012 * np.sin(2 * np.pi * 7.0 * tvec(dur)))
    src = osc("saw", f, dur) * 0.55 + osc("tri", f, dur) * 0.45
    src = lowpass(src, 2200)
    breath = lowpass(highpass(noise(dur, "pink", seed=10 + i), 400), 3200) * 0.7
    fr = [v * 0.95 for v in VOWELS[vow]]
    voiced = formants(src, fr, q=6)
    airy = formants(breath, fr, q=4)
    x = voiced * 0.75 + airy * 0.55
    x = lowpass(x, 4200)
    x *= env_points(dur, [(0, 0), (0.22, 1), (0.55, 0.8), (1, 0)])
    return finish(x, amount=0.15)


# ----------------------------------------------------------------------------- captain
def captain(i):
    """Captain Brine: low ~95 Hz, booming, hearty, chesty, a little drive. Bouncy arcs."""
    vow = ["a", "o", "a", "o", "a", "o"][i]
    f0 = 88 * 2 ** ([0, 2, -1, 3, 1, -2][i] / 12)
    dur = 0.070
    f = contour(f0, ["arch", "rise", "arch", "fall", "arch", "rise"][i], dur, [5.0, 4.0, 5.5, 4.0, 5.0, 3.5][i])
    src = osc("saw", f, dur) + 0.6 * osc("sine", f, dur)
    fr = [v * 0.92 for v in VOWELS[vow]]
    voiced = formants(src, fr, q=5, gains=[1.0, 0.75, 0.35])
    chest = lowpass(src, 380) * 0.5  # chest resonance: keep the fundamental strong
    x = voiced + chest
    x = drive(x / np.max(np.abs(x)) * 1.0, 2.6)
    x = lowpass(x, 5000)
    x = highpass(x, 60)
    x *= env_points(dur, [(0, 0), (0.1, 1), (0.6, 0.85), (1, 0)])
    return finish(x, amount=0.15)


# ----------------------------------------------------------------------------- warden
def warden(i):
    """The Borrow Warden: deep ~85 Hz, measured, formal, level contours, clean and dark
    (narrow pulse source, rounded vowels), with more of the shared room = courtroom."""
    vow = ["o", "a", "u", "e", "i", "a"][i]
    f0 = 85 * 2 ** ([0, 0, -2, 2, 0, -1][i] / 12)  # nearly a monotone recitation
    dur = 0.060
    f = contour(f0, "level", dur, [1.5, 2, 1, 1.5, 2, 1][i])
    src = osc("square", f, dur, duty=0.22)
    src = src - np.mean(src)
    fr = [v * 0.82 for v in VOWELS[vow]]
    voiced = formants(src, fr, q=9, gains=[1.0, 0.7, 0.2])
    body = lowpass(src, 250) * 0.175
    x = voiced + body
    x = lowpass(x, 4000, order=4)
    x = highpass(x, 60)
    # steady, deliberate: firm plateau, even release
    x *= env_points(dur, [(0, 0), (0.14, 1), (0.75, 0.95), (1, 0)])
    return finish(x, amount=0.30, tail=0.10)


# ----------------------------------------------------------------------------- clerk
def clerk(i):
    """Quill the clerk: high ~260 Hz, quick, nasal (narrow formants + 1-2 kHz boost), fussy."""
    vow = ["i", "e", "a", "i", "u", "e"][i]
    f0 = 260 * 2 ** ([0, 2, -1, 4, 1, 3][i] / 12)
    dur = 0.05
    shape = ["rise", "fall", "dip", "rise", "arch", "fall"][i]
    f = contour(f0, shape, dur, [4, 3, 3, 5, 3, 4][i])
    src = osc("square", f, dur, duty=0.35) * 0.6 + osc("saw", f, dur) * 0.4
    src = src - np.mean(src)
    fr = [v * 1.12 for v in VOWELS[vow]]
    voiced = formants(src, fr, q=16, gains=[0.7, 0.6, 0.25])
    nasal = formants(src, [1350], q=7, gains=[0.75])  # the nasal honk
    x = voiced + nasal
    # nasal anti-resonance dip around 700 Hz
    b, a = sps.iirnotch(700, 2.5, fs=SR)
    x = sps.lfilter(b, a, x)
    x = highpass(x, 180)
    x = lowpass(x, 6000)
    x *= env_points(dur, [(0, 0), (0.12, 1), (0.6, 0.85), (1, 0)])
    return finish(x, amount=0.12)


# ----------------------------------------------------------------------------- gears
def _click(dur, freq, seed, decay=0.004):
    """A tiny metallic tick: resonant noise burst."""
    n = noise(dur, "white", seed=seed)
    x = formants(n, [freq, freq * 1.47], q=22, gains=[1.0, 0.5])
    return x * perc(dur, attack=0.002, decay=decay)


def _clunk(dur, freq, seed):
    """A soft low gear clunk: damped sine with a knock of noise."""
    t = tvec(dur)
    body = np.sin(2 * np.pi * glide(freq * 1.3, freq, dur, 0.4).cumsum() / SR)
    knock = lowpass(noise(dur, "pink", seed=seed), 900) * 0.5
    return (body + knock) * perc(dur, attack=0.002, decay=0.012)


def _whine(dur, f0, f1):
    """Tiny servo whine: a gliding hum with a couple of harmonics (its 'voice')."""
    f = glide(f0, f1, dur, 0.7)
    x = osc("sine", f, dur) + 0.3 * osc("sine", f * 2, dur) + 0.1 * osc("sine", f * 3, dur)
    x = ringmod(x, 37) * 0.3 + x * 0.7  # a slightly geared wobble
    return x * env_points(dur, [(0, 0), (0.2, 1), (0.7, 0.8), (1, 0)])


def gears(i):
    """The harbor gearbox speaking: each 'syllable' = clunk + short ratchet + servo whine
    with its own intonation, so it reads like a creature chattering."""
    r = rng(500 + i)
    whine_f = [(520, 700), (700, 520), (480, 640), (620, 760), (560, 460), (500, 580)][i]
    clunk_f = [120, 140, 110, 130, 150, 115][i]
    ratchet_n = [3, 2, 4, 3, 2, 3][i]
    parts, at = [], []
    parts.append(_clunk(0.04, clunk_f, seed=600 + i) * 0.8)
    at.append(0.0)
    t = 0.012
    for k in range(ratchet_n):
        parts.append(_click(0.012, 2200 + r.uniform(-250, 250) - 150 * k, seed=700 + 10 * i + k) * 1.55)
        at.append(t)
        t += 0.0085 + r.uniform(0, 0.002)
    wd = 0.045
    parts.append(_whine(wd, *whine_f) * 0.45)
    at.append(0.022)
    x = mix(*parts, at=at)
    x = fade(x, 0.002, 0.006)
    x = lowpass(x, 6000)
    x = highpass(x, 70)
    return finish(x, amount=0.13)


# ----------------------------------------------------------------------------- automaton
def _steps(notes, dur, glide_s=0.003):
    """Quantized 'robot' pitch: hold each note for an equal slice, with a tiny slew so the
    steps are crisp but click-free."""
    n = n_of(dur)
    idx = np.minimum((np.arange(n) * len(notes)) // n, len(notes) - 1)
    f = np.array([note(m) for m in notes])[idx]
    k = n_of(glide_s)
    return np.convolve(np.pad(f, (k, k), mode="edge"), np.ones(k) / k, mode="same")[k:-k]


def automaton(i):
    """Hive worker automaton: a chirpy pulse voice that steps between 2-3 D-major-pentatonic
    notes (A4-B5), through bright vowel formants so it 'speaks', with a soft servo tick in
    front (a cousin of the gears voice)."""
    notes = [["A4", "D5"], ["D5", "B4", "E5"], ["F#5", "D5"], ["B4", "E5", "A4"],
             ["E5", "F#5", "D5"], ["D5", "A5"]][i]
    vow = ["a", "i", "o", "e", "u", "a"][i]
    duty = [0.25, 0.35, 0.3, 0.25, 0.4, 0.3][i]
    dur = 0.068
    f = _steps(notes, dur)
    src = osc("square", f, dur, duty=duty)
    src = src - np.mean(src)
    fr = [v * 1.3 for v in VOWELS[vow]]
    voiced = formants(src, fr, q=7, gains=[1.0, 0.7, 0.3]) + 0.25 * lowpass(src, 1200)
    voiced = lowpass(voiced, 4000, order=4)
    voiced *= env_points(dur, [(0, 0), (0.08, 1), (0.8, 0.85), (1, 0)])
    tick = _click(0.01, [1800, 2000, 1700, 1900, 2100, 1750][i], seed=800 + i, decay=0.0025) * 0.35
    x = mix(tick, voiced, at=[0.0, 0.006])
    x = highpass(fade(x, 0.002, 0.004), 120)
    return finish(x, amount=0.13)


# ----------------------------------------------------------------------------- static
def _sample_hold(x, factor):
    """Sample-and-hold downsampling: the lo-fi 'radio' artefact."""
    held = x[::factor].repeat(factor)[: len(x)]
    return np.concatenate([held, np.zeros(len(x) - len(held))])


def static(i):
    """The storm creature: choppy band-limited noise bursts ("kkrrsh") with a ghostly vowel
    formant, sample-and-hold + bitcrush grit, and a faint low pitch sinking underneath.
    Kept dark: everything is low-passed at ~3.5 kHz so 10 blips/s stay bearable."""
    r = rng(900 + i)
    vow = ["o", "a", "u", "e", "o", "a"][i]
    dur = 0.075
    # noise source, gated into 2-3 stuttering bursts
    nz = noise(dur, "pink", seed=910 + i)
    nb = [2, 3, 2, 3, 3, 2][i]
    gate = np.zeros(n_of(dur))
    edges = np.sort(r.uniform(0.05, 0.95, nb - 1)) if nb > 1 else []
    bounds = np.concatenate([[0], edges, [1]])
    tt = np.linspace(0, 1, len(gate))
    for k in range(nb):
        a, b = bounds[k], bounds[k + 1]
        seg = (tt >= a) & (tt < b)
        u = (tt[seg] - a) / max(b - a, 1e-6)
        gate[seg] = np.sin(np.pi * u) ** 0.6 * r.uniform(0.6, 1.0)
    burst = bandpass(nz, 500, 3200) * gate
    fr = [v * 0.9 for v in VOWELS[vow]]
    ghost = formants(burst, fr, q=6, gains=[1.0, 0.8, 0.3])
    # a hint of pitch: a low sinking hum, also through the vowel
    f0 = [110, 98, 123, 104, 92, 116][i]
    hum = osc("saw", glide(f0 * 1.12, f0 * 0.85, dur), dur)
    hum = formants(hum, fr, q=8, gains=[1.0, 0.5, 0.15]) * 0.5
    x = ghost + hum * np.clip(gate * 1.5, 0, 1)
    x /= np.max(np.abs(x))
    # grit: sample-and-hold + crush, then tame the highs again
    x = bitcrush(_sample_hold(x, [6, 8, 5, 7, 9, 6][i]), [5, 6, 5, 4, 6, 5][i])
    x = lowpass(x, 3200, order=6)
    x = highpass(x, 90)
    x *= env_points(dur, [(0, 0), (0.06, 1), (0.85, 0.9), (1, 0)])
    x = fade(x, 0.002, 0.004)
    y = room(x, amount=0.15, size=0.5, tail=0.08)
    return normalize_a(y, -20.0)


VOICES = {"voice_elder": elder, "voice_captain": captain, "voice_warden": warden,
          "voice_clerk": clerk, "voice_gears": gears,
          "voice_automaton": automaton, "voice_static": static}


def comparison(made):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    names = list(made)
    fig, axes = plt.subplots(2, len(names), figsize=(3.2 * len(names), 5.2), squeeze=False)
    for j, name in enumerate(names):
        # a little "babble" line: all variants back to back, ~7 blips/s
        gap = silence(0.14 - 0.1)
        seq = np.concatenate([np.concatenate([v, gap]) for v in made[name]])
        f, tt, S = sps.spectrogram(seq, SR, nperseg=1024, noverlap=896)
        ax = axes[0][j]
        ax.pcolormesh(tt, f, 10 * np.log10(S + 1e-12), shading="auto", cmap="magma", vmin=-110, vmax=-20)
        ax.set_ylim(0, 6000)
        ax.set_title(name, fontsize=9)
        ax.tick_params(labelsize=6)
        # average spectrum of the voice (timbre fingerprint)
        ax = axes[1][j]
        fs, P = sps.welch(seq, SR, nperseg=4096)
        ax.semilogx(fs[1:], 10 * np.log10(P[1:] + 1e-14), color="#e0b84a", lw=0.8)
        ax.set_xlim(50, 10000)
        ax.set_ylim(-120, -40)
        ax.set_facecolor("#1d1b26")
        ax.set_title("avg spectrum (dB)", fontsize=7)
        ax.tick_params(labelsize=6)
    fig.tight_layout()
    fig.savefig(PREVIEWS / "voices_b_compare.png", dpi=100, facecolor="#2e2a3a")
    plt.close(fig)


if __name__ == "__main__":
    made = {}
    for name, fn in VOICES.items():
        xs = [fn(i) for i in range(6)]
        save_variants(name, xs)
        made[name] = xs
    comparison(made)
