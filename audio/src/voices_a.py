"""Character voices, set A: keeper, ferrous, villager, kid, fisher, salvager, smith.

Each voice = 6 variants of one short babble syllable: a band-limited glottal source
(harmonic sum with a pitch contour), optional breath/rasp noise, vowel formants scaled
for the character's size, a soft envelope, then the shared room() reverb.
"""
import sys, pathlib; sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1])); from sfx import *

LEVEL = -21.0  # A-weighted loudness target for every voice (dB(A), SOUND.md rule 5)


# ----------------------------------------------------------------------------- helpers

def contour(f0, dur, points, jitter=0.0, seed=0):
    """Pitch curve: f0 * 2^(semitones/12), semitones piecewise-linear over [(t, st), ...].
    `jitter` = random pitch wobble in semitones (for old/rough voices)."""
    st = env_points(dur, points)
    if jitter:
        n = len(st)
        w = rng(seed).standard_normal(n // 200 + 2)
        st = st + jitter * np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(w)), w)
    return f0 * 2 ** (st / 12)


def harmonics(freq, dur, tilt=1.0, duty=None, stretch=0.0, fmax=9000.0):
    """Band-limited glottal source (no aliasing). Amplitudes 1/k^tilt; `duty` gives a
    pulse-wave spectrum (missing harmonics = hollow); `stretch` > 0 makes partials
    inharmonic (k^(1+stretch)) for a metallic, bell-ish voice."""
    n = n_of(dur)
    f = np.asarray(freq, float)
    ph = 2 * np.pi * np.cumsum(f) / SR
    out = np.zeros(n)
    k = 1
    while k ** (1 + stretch) * f.max() < fmax:
        kk = k ** (1 + stretch)
        a = 1.0 / k ** tilt
        if duty is not None:
            a *= abs(np.sin(np.pi * k * duty)) * 1.5
        # fade partials out near fmax so a moving pitch doesn't pop harmonics in/out
        a_t = a * np.clip((fmax - kk * f) / 1500.0, 0, 1)
        out += a_t * np.sin(kk * ph)
        k += 1
    return out / (np.max(np.abs(out)) or 1)


def vowel_mix(x, v1, v2, scale, dur, q=7.0, gains=None):
    """Formant filter that moves from vowel v1 to v2 (crossfade of two filter banks)."""
    a = formants(x, [f * scale for f in VOWELS[v1]], q=q, gains=gains)
    if v2 == v1:
        return a
    b = formants(x, [f * scale for f in VOWELS[v2]], q=q, gains=gains)
    m = np.linspace(0, 1, len(x)) ** 1.3
    return a * (1 - m) + b * m


def finish(x, lp=7000, hp=90, room_amt=0.13):
    x = highpass(lowpass(x, lp), hp)
    x = room(x, amount=room_amt, size=0.5, tail=0.08)  # the one shared room, audibly
    return normalize_a(fade(x, 0.0, 0.004), LEVEL)


# ----------------------------------------------------------------------------- voices

def keeper(i):
    """Young lighthouse keeper (player): warm, friendly, ~220 Hz, clean vowels with a
    small friendly rise-fall. Slightly dark saw, a touch of breath."""
    dur = 0.068
    vowels = [("a", "a"), ("e", "e"), ("o", "a"), ("i", "e"), ("u", "o"), ("a", "e")]
    shapes = [  # semitone contours: gentle, conversational
        [(0, -0.5), (0.4, 1.0), (1, 0.0)],
        [(0, 0.5), (0.5, 1.5), (1, 0.5)],
        [(0, -1.0), (0.6, 0.5), (1, -0.5)],
        [(0, 1.5), (0.5, 2.0), (1, 1.0)],
        [(0, -1.5), (0.5, -0.5), (1, -1.5)],
        [(0, 0.0), (0.3, 1.0), (1, 2.0)],
    ]
    f = contour(220, dur, shapes[i])
    src = harmonics(f, dur, tilt=1.15)
    src += 0.08 * bandpass(noise(dur, "pink", seed=10 + i), 1500, 5000)
    v = vowel_mix(src, *vowels[i], scale=1.08, dur=dur)
    v = 0.85 * v + 0.15 * lowpass(src, 600)  # a little chest warmth
    v *= env_points(dur, [(0, 0), (0.12, 1), (0.6, 0.85), (1, 0)])
    return finish(v, lp=6500)


def ferrous(i):
    """Clockwork crab mentor: chirpy and high (~440 Hz), bright small formants, slightly
    stretched (inharmonic) partials plus a gentle ring-mod shimmer, and a tiny clockwork
    tick at the onset. Contours chirp upward."""
    dur = 0.06
    vowels = [("i", "i"), ("e", "e"), ("a", "e"), ("o", "i"), ("o", "e"), ("e", "a")]
    base = [440, 466, 415, 494, 392, 523][i]
    shapes = [
        [(0, -2.0), (0.5, 1.0), (1, 3.0)],
        [(0, 0.0), (0.4, 3.0), (1, 1.0)],
        [(0, -1.0), (0.7, 2.0), (1, 4.0)],
        [(0, 2.0), (0.5, 0.0), (1, 2.5)],
        [(0, -3.0), (0.3, 0.0), (1, 2.0)],
        [(0, 1.0), (0.5, 2.5), (1, 0.0)],
    ]
    f = contour(base, dur, shapes[i])
    src = harmonics(f, dur, tilt=1.05, stretch=0.012)
    v = vowel_mix(src, *vowels[i], scale=1.3, dur=dur, q=9.0)
    # metallic shimmer: ring-mod against a fixed inharmonic carrier, kept subtle
    shimmer = ringmod(v, base * 2.37)
    v = 0.8 * v + 0.28 * shimmer
    v *= env_points(dur, [(0, 0), (0.1, 1), (0.55, 0.9), (1, 0)])
    # clockwork tick: a 2-3 ms damped ping at ~3-4 kHz, just before the vowel
    tl = 0.012
    tick = osc("sine", 3200 + 180 * i, tl) * perc(tl, attack=0.0008, decay=0.0018)
    tick += 0.5 * bandpass(noise(tl, seed=50 + i), 2500, 6000) * perc(tl, attack=0.0005, decay=0.001)
    # keep the tick a small accent: its peak sits ~7 dB under the vowel's peak
    tick *= 0.45 * np.max(np.abs(v)) / (np.max(np.abs(tick)) or 1)
    x = mix(tick, v, at=[0.0, 0.006])
    return finish(x, lp=6000, room_amt=0.15)


def villager(i):
    """Friendly adult islander: ~190 Hz (+-2 semitones across variants), hollow pulse-wave
    source (a different colour from the keeper's saw), a short hummed 'm/n' onset that opens
    quickly into a bright-ish vowel, relaxed falling contours ("mm-hm" friendliness)."""
    dur = 0.075
    vowels = [("o", "a"), ("a", "e"), ("u", "o"), ("e", "i"), ("i", "a"), ("a", "o")]
    base = 190 * 2 ** (np.array([0.0, -2.0, 1.5, -1.0, 2.0, 0.5])[i] / 12)
    shapes = [
        [(0, 1.0), (0.4, 1.5), (1, -1.0)],
        [(0, -0.5), (0.5, 0.5), (1, -2.0)],
        [(0, 2.0), (0.6, 1.0), (1, -0.5)],
        [(0, 0.0), (0.3, 2.0), (1, 0.5)],
        [(0, -1.0), (0.5, 0.5), (1, -1.5)],
        [(0, 1.5), (0.5, -0.5), (1, -1.0)],
    ]
    f = contour(base, dur, shapes[i])
    src = harmonics(f, dur, tilt=0.85, duty=0.33)
    v = vowel_mix(src, *vowels[i], scale=1.0, dur=dur, q=6.5, gains=[1.0, 0.9, 0.6])
    hum = lowpass(src, 350, order=2)  # nasal murmur
    m = env_points(dur, [(0, 0), (0.05, 0), (0.25, 1), (1, 1)])  # mouth opens early
    v = hum * (1 - m) * 1.0 + v * m
    v *= env_points(dur, [(0, 0), (0.1, 0.8), (0.4, 1), (0.7, 0.85), (1, 0)])
    return finish(v, lp=6500)


def kid(i):
    """Kit the kid: high (~330 Hz), small bright formants, short and bouncy with quick
    upward flips at the end; a lighter, slightly airy pulse source."""
    dur = 0.052
    vowels = [("a", "a"), ("i", "i"), ("e", "a"), ("o", "o"), ("u", "i"), ("a", "e")]
    base = [330, 349, 311, 370, 330, 392][i]
    shapes = [
        [(0, 0.0), (0.55, 0.0), (1, 4.0)],
        [(0, -1.0), (0.5, 0.0), (1, 5.0)],
        [(0, 1.0), (0.6, 0.0), (1, 3.5)],
        [(0, -2.0), (0.4, 1.0), (1, 4.5)],
        [(0, 0.0), (0.3, 2.0), (1, 6.0)],
        [(0, 2.0), (0.6, 1.0), (1, 4.0)],
    ]
    f = contour(base, dur, shapes[i])
    src = harmonics(f, dur, tilt=1.1, duty=0.42)
    src += 0.03 * bandpass(noise(dur, seed=30 + i), 3000, 7000)
    v = vowel_mix(src, *vowels[i], scale=1.3, dur=dur, q=7.5)
    v *= env_points(dur, [(0, 0), (0.12, 1), (0.7, 0.9), (1, 0)])
    return finish(v, lp=7500)


def fisher(i):
    """Old fisher: low (~120 Hz, kept above the captain), slow, gruff and raspy. Dark saw with pitch jitter,
    pulse-synchronous rasp noise, a little vocal-fry flutter, soft drive; slightly larger
    (lower) formants and sagging, falling contours."""
    dur = 0.078
    vowels = [("o", "o"), ("a", "o"), ("u", "u"), ("e", "a"), ("o", "a"), ("a", "a")]
    base = [120, 113, 127, 120, 107, 124][i]
    shapes = [
        [(0, 0.5), (0.4, 0.5), (1, -1.5)],
        [(0, 1.0), (0.5, 0.0), (1, -2.0)],
        [(0, 0.0), (0.6, 0.5), (1, -1.0)],
        [(0, 1.5), (0.5, 0.5), (1, -1.5)],
        [(0, 0.0), (0.4, 1.0), (1, -1.0)],
        [(0, 0.5), (0.5, -0.5), (1, -2.5)],
    ]
    f = contour(base, dur, shapes[i], jitter=0.35, seed=70 + i)
    src = harmonics(f, dur, tilt=1.25)
    # rasp: noise gated by the glottal cycle (breathy, gravelly), plus fry flutter
    ph = np.cumsum(f) / SR
    gate = (0.5 + 0.5 * np.cos(2 * np.pi * ph)) ** 3
    rasp = bandpass(noise(dur, "white", seed=80 + i), 1200, 3500) * gate
    flutter = 1 - 0.25 * (0.5 + 0.5 * np.sin(np.pi * ph))  # period-doubling wobble
    src = src * flutter + 0.35 * rasp
    v = vowel_mix(src, *vowels[i], scale=0.92, dur=dur, q=6.0)
    v = 0.9 * v + 0.1 * lowpass(src, 500)
    v = drive(v / (np.max(np.abs(v)) or 1) * 1.0, 2.2)
    v *= env_points(dur, [(0, 0), (0.16, 1), (0.6, 0.85), (1, 0)])
    return finish(v, lp=6000, hp=80, room_amt=0.13)


def salvager(i):
    """Salvager Rusk, cheerful grimy scrap collector: mid-low (~140 Hz), quick and bouncy
    (up-down contours of +-3 semitones). Narrow pulse source (buzzy), a nasal colour (low
    nasal resonance ~260 Hz + a notch around 1 kHz + a 2.2 kHz twang) and a light
    pulse-synchronous grit, much lighter than the fisher's rasp."""
    dur = 0.058
    vowels = [("a", "e"), ("e", "a"), ("o", "a"), ("i", "e"), ("a", "o"), ("u", "a")]
    base = [127, 120, 134, 125, 115, 140][i]
    shapes = [
        [(0, -1.0), (0.35, 2.5), (1, -1.0)],
        [(0, 1.0), (0.4, -1.5), (1, 2.0)],
        [(0, -2.0), (0.5, 2.0), (1, 0.0)],
        [(0, 2.0), (0.3, 3.0), (1, -1.5)],
        [(0, -1.5), (0.45, 1.5), (0.8, -0.5), (1, 0.5)],
        [(0, 0.0), (0.4, 3.0), (1, 1.0)],
    ]
    f = contour(base, dur, shapes[i], jitter=0.12, seed=110 + i)
    src = harmonics(f, dur, tilt=0.95, duty=0.27)
    ph = np.cumsum(f) / SR
    gate = (0.5 + 0.5 * np.cos(2 * np.pi * ph)) ** 4
    src = src + 0.15 * bandpass(noise(dur, seed=120 + i), 1500, 3500) * gate
    v = vowel_mix(src, *vowels[i], scale=1.0, dur=dur, q=7.0, gains=[1.0, 0.8, 0.45])
    nasal = formants(src, [260, 2200], q=6.0, gains=[0.6, 0.35])
    b, a = sps.iirnotch(1000, 2.0, fs=SR)
    v = sps.lfilter(b, a, 0.75 * v + 0.25 * nasal)
    v *= env_points(dur, [(0, 0), (0.1, 1), (0.65, 0.85), (1, 0)])
    return finish(v, lp=6500)


def smith(i):
    """Smith Brann, big gentle blacksmith: low (~100 Hz), slow, warm and round. Smooth saw
    (no noise, no drive), dark o/u-leaning vowels with slightly larger formants, a little
    chest. His own trait: every blip starts with a ~18 ms closed-mouth "mm" hum that opens
    into the vowel, then sinks in a slow, audible 2-3 semitone fall ("mm-oh..."). To reach
    the A-weighted target without getting loud in the lows, the 100 Hz fundamental is
    trimmed and F1/F2 (400-900 Hz) carry the voice."""
    dur = 0.08
    vowels = [("o", "o"), ("u", "o"), ("a", "o"), ("u", "u"), ("o", "a"), ("e", "o")]
    base = [100, 94, 108, 100, 89, 104][i]
    shapes = [  # hold during the hum, then a slow 2-3 semitone fall while the vowel sounds
        [(0, 1.0), (0.22, 1.0), (0.75, -1.3), (1, -1.6)],
        [(0, 1.5), (0.25, 1.5), (0.75, -0.8), (1, -1.0)],
        [(0, 0.5), (0.2, 1.0), (0.75, -1.6), (1, -2.0)],
        [(0, 1.5), (0.22, 1.2), (0.75, -1.2), (1, -1.5)],
        [(0, 1.5), (0.25, 1.5), (0.7, -1.3), (1, -1.5)],
        [(0, 1.0), (0.2, 1.0), (0.75, -1.7), (1, -2.0)],
    ]
    f = contour(base, dur, shapes[i])
    src = harmonics(f, dur, tilt=1.2)
    v = vowel_mix(src, *vowels[i], scale=0.95, dur=dur, q=5.0, gains=[1.0, 0.8, 0.3])
    v = 0.88 * v + 0.12 * lowpass(src, 400)  # a little chest
    hum = formants(src, [280, 1000], q=4.0, gains=[1.0, 0.15])  # closed-mouth "mm"
    m = env_points(dur, [(0, 0), (0.2, 0), (0.34, 1), (1, 1)])   # lips open at ~16-27 ms
    v = hum * (1 - m) * 1.1 + v * m
    v *= env_points(dur, [(0, 0), (0.12, 0.8), (0.35, 1), (0.78, 0.9), (1, 0)])
    return finish(v, lp=4500, hp=110, room_amt=0.13)


VOICES = {
    "voice_keeper": keeper,
    "voice_ferrous": ferrous,
    "voice_villager": villager,
    "voice_kid": kid,
    "voice_fisher": fisher,
    "voice_salvager": salvager,
    "voice_smith": smith,
}


def f0_track(x, fmin=60, fmax=800, win=0.02, hop=0.003):
    """Rough YIN pitch tracker (for the comparison chart only)."""
    w, h = n_of(win), n_of(hop)
    lo, hi = int(SR / fmax), int(SR / fmin)
    ts, fs = [], []
    thr = 0.15 * np.max(np.abs(x))
    for s in range(0, len(x) - w - hi, h):
        if np.max(np.abs(x[s:s + w])) < thr:
            continue
        seg = x[s:s + w + hi]
        d = np.array([np.sum((seg[:w] - seg[tau:tau + w]) ** 2) for tau in range(hi)])
        cm = d[1:] * np.arange(1, hi) / (np.cumsum(d[1:]) + 1e-12)
        cm = np.concatenate([[1.0], cm])
        below = np.where(cm[lo:] < 0.2)[0]
        if not len(below):
            continue
        k = lo + below[0]
        while k + 1 < hi and cm[k + 1] < cm[k]:
            k += 1
        ts.append((s + w / 2) / SR)
        fs.append(SR / k)
    return np.array(ts), np.array(fs)


def comparison(all_xs):
    """Side-by-side preview of every voice: a spectrogram row per voice (babble of all 6
    variants) plus a panel overlaying every variant's pitch contour."""
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    n = len(all_xs)
    fig, axes = plt.subplots(n + 1, 1, figsize=(10, 2.0 * (n + 1.4)),
                             gridspec_kw={"height_ratios": [1] * n + [1.6]})
    colors = ["#e0b84a", "#6fc3df", "#9bd17a", "#f08ab0", "#c08a5a", "#b39ddb", "#ef8a5a"]
    pax = axes[-1]
    pax.set_facecolor("#1d1b26")
    for (name, xs), c in zip(all_xs.items(), colors):
        for j, x in enumerate(xs):
            t, f = f0_track(x)
            pax.plot(t * 1000, f, color=c, lw=1, alpha=0.85, label=name if j == 0 else None)
    pax.set_yscale("log")
    pax.set_yticks([90, 100, 120, 140, 200, 300, 400, 600])
    pax.set_yticklabels(["90", "100", "120", "140", "200", "300", "400", "600"])
    pax.set_xlabel("ms", fontsize=7)
    pax.set_ylabel("f0 Hz", fontsize=7)
    pax.tick_params(labelsize=6)
    pax.legend(fontsize=7, loc="upper right", ncol=4)
    pax.set_title("pitch contours, all 6 variants per voice", fontsize=8, color="white", loc="left")
    gap = np.zeros(n_of(0.05))
    for ax, (name, xs) in zip(axes[:-1], all_xs.items()):
        babble = np.concatenate([np.concatenate([x, gap]) for x in xs])
        f, t, S = sps.spectrogram(babble, SR, nperseg=1024, noverlap=896)
        ax.pcolormesh(t, f, 10 * np.log10(S + 1e-12), shading="auto", cmap="magma", vmin=-110, vmax=-25)
        ax.set_ylim(0, 6000)
        ax.set_ylabel("Hz", fontsize=7)
        ax.tick_params(labelsize=6)
        ax.set_title(name, fontsize=8, color="white", loc="left")
    fig.tight_layout()
    fig.savefig(PREVIEWS / "voices_a_compare.png", dpi=100, facecolor="#2e2a3a")
    plt.close(fig)


if __name__ == "__main__":
    all_xs = {}
    for name, fn in VOICES.items():
        xs = [fn(i) for i in range(6)]
        save_variants(name, xs)
        all_xs[name] = xs
    comparison(all_xs)
