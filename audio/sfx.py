"""Tiny synth + analysis toolkit for Lanternfall sounds (numpy/scipy).

Each sound has a source script in audio/src/<name>.py:
    import sys, pathlib; sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
    from sfx import *

Signals are float numpy arrays in [-1, 1] at SR = 44100 Hz, mono.
`save(name, x)` / `save_variants(name, [x0, x1, ...])` write assets/audio/<name>.wav
(16-bit PCM mono), print stats and problems, and draw audio/previews/<name>.png
(waveform + spectrogram) so you can *see* what you made.
"""
from __future__ import annotations

import pathlib
import wave

import numpy as np
from scipy import signal as sps

SR = 44100
ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "audio"
PREVIEWS = ROOT / "audio" / "previews"

# ----------------------------------------------------------------------------- notes

_NOTE = {"C": -9, "D": -7, "E": -5, "F": -4, "G": -2, "A": 0, "B": 2}
PENTATONIC = ["D", "E", "F#", "A", "B"]  # the game's key: D major pentatonic


def note(name: str) -> float:
    """Frequency of a note like 'D5', 'F#4', 'Bb3' (A4 = 440 Hz)."""
    letter, rest = name[0].upper(), name[1:]
    semis = _NOTE[letter]
    while rest and rest[0] in "#b":
        semis += 1 if rest[0] == "#" else -1
        rest = rest[1:]
    octave = int(rest)
    return 440.0 * 2 ** ((semis + (octave - 4) * 12) / 12)


def scale_notes(lo="D3", hi="D6"):
    """All D-major-pentatonic note names between lo and hi (inclusive)."""
    out = []
    for octave in range(1, 8):
        for n in PENTATONIC:
            name = f"{n}{octave}"
            if note(lo) - 0.01 <= note(name) <= note(hi) + 0.01:
                out.append(name)
    return out


# ----------------------------------------------------------------------------- basics

def rng(seed: int):
    return np.random.default_rng(seed)


def n_of(dur: float) -> int:
    return max(1, int(round(dur * SR)))


def silence(dur: float):
    return np.zeros(n_of(dur))


def tvec(dur: float):
    return np.arange(n_of(dur)) / SR


def _freq_array(freq, n):
    if np.isscalar(freq):
        return np.full(n, float(freq))
    f = np.asarray(freq, dtype=float)
    if len(f) != n:
        f = np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(f)), f)
    return f


def osc(kind: str, freq, dur: float, phase: float = 0.0, duty: float = 0.5):
    """Oscillator: 'sine', 'tri', 'square', 'saw'. `freq` may be a scalar or an array
    (a frequency curve, resampled to the duration)."""
    n = n_of(dur)
    f = _freq_array(freq, n)
    ph = phase + np.cumsum(f) / SR
    frac = ph % 1.0
    if kind == "sine":
        return np.sin(2 * np.pi * ph)
    if kind == "tri":
        return 4 * np.abs(frac - 0.5) - 1
    if kind == "square":
        return np.where(frac < duty, 1.0, -1.0)
    if kind == "saw":
        return 2 * frac - 1
    raise ValueError(kind)


def glide(f0: float, f1: float, dur: float, curve: float = 1.0):
    """Frequency curve from f0 to f1 (exponential in pitch; curve > 1 = slower start)."""
    x = np.linspace(0, 1, n_of(dur)) ** curve
    return f0 * (f1 / f0) ** x


def noise(dur: float, color: str = "white", seed: int = 0):
    """'white', 'pink' or 'brown' noise, normalized to about +-1."""
    r = rng(seed)
    n = n_of(dur)
    w = r.standard_normal(n)
    if color == "white":
        x = w
    elif color == "pink":
        b, a = [0.049922035, -0.095993537, 0.050612699, -0.004408786], [1, -2.494956002, 2.017265875, -0.522189400]
        x = sps.lfilter(b, a, w)
    elif color == "brown":
        x = highpass(np.cumsum(w), 20)
    else:
        raise ValueError(color)
    m = np.max(np.abs(x)) or 1.0
    return x / m


# ----------------------------------------------------------------------------- envelopes

def adsr(dur: float, a=0.005, d=0.05, s=0.6, r=0.05):
    """ADSR envelope spanning exactly `dur` seconds (release included)."""
    n = n_of(dur)
    na, nd, nr = n_of(a), n_of(d), n_of(r)
    ns = max(0, n - na - nd - nr)
    env = np.concatenate([
        np.linspace(0, 1, na, endpoint=False),
        np.linspace(1, s, nd, endpoint=False),
        np.full(ns, s),
        np.linspace(s, 0, nr),
    ])
    return _fit(env, n)


def perc(dur: float, attack=0.003, decay=None):
    """Percussive envelope: fast attack, exponential decay to silence at `dur`."""
    n = n_of(dur)
    na = n_of(attack)
    k = (decay or dur / 5)
    tail = np.exp(-np.arange(n - na) / SR / k)
    tail = (tail - tail[-1]) / (1 - tail[-1] + 1e-12)
    return _fit(np.concatenate([np.linspace(0, 1, na, endpoint=False), tail]), n)


def env_points(dur: float, points):
    """Piecewise-linear envelope from [(time_fraction, level), ...]."""
    xs, ys = zip(*points)
    return np.interp(np.linspace(0, 1, n_of(dur)), xs, ys)


def _fit(x, n):
    if len(x) >= n:
        return x[:n]
    return np.concatenate([x, np.zeros(n - len(x))])


# ----------------------------------------------------------------------------- filters & fx

def _sos(kind, cutoff, order=2):
    return sps.butter(order, cutoff, btype=kind, fs=SR, output="sos")


def lowpass(x, cutoff, order=2):
    return sps.sosfilt(_sos("lowpass", min(cutoff, SR / 2 - 100), order), x)


def highpass(x, cutoff, order=2):
    return sps.sosfilt(_sos("highpass", cutoff, order), x)


def bandpass(x, lo, hi, order=2):
    return sps.sosfilt(_sos("bandpass", [lo, min(hi, SR / 2 - 100)], order), x)


def formants(x, freqs, q=8.0, gains=None):
    """Vowel-ish filter: sum of resonant band-passes at `freqs` (e.g. [700, 1200, 2600])."""
    gains = gains or [1.0, 0.6, 0.35, 0.2][: len(freqs)]
    out = np.zeros_like(x)
    for f, g in zip(freqs, gains):
        b, a = sps.iirpeak(f, q, fs=SR)
        out += g * sps.lfilter(b, a, x)
    return out


VOWELS = {  # rough formants (Hz) for an adult voice; scale them up for smaller characters
    "a": [800, 1200, 2500],
    "e": [500, 1900, 2500],
    "i": [320, 2300, 3000],
    "o": [500, 900, 2400],
    "u": [350, 800, 2300],
}


def ringmod(x, freq):
    return x * np.sin(2 * np.pi * freq * np.arange(len(x)) / SR)


def bitcrush(x, bits=8):
    q = 2 ** (bits - 1)
    return np.round(x * q) / q


def drive(x, amount=2.0):
    """Soft saturation (tanh)."""
    return np.tanh(x * amount) / np.tanh(amount)


def delay(x, time=0.2, feedback=0.3, mix=0.3, tail=None):
    d = n_of(time)
    tail = tail if tail is not None else time * 4
    y = np.concatenate([x, np.zeros(n_of(tail))])
    out = y.copy()
    buf = y.copy()
    for _ in range(12):
        buf = np.concatenate([np.zeros(d), buf[:-d]]) * feedback if d < len(buf) else buf * 0
        out += buf * (mix / max(feedback, 1e-6)) * feedback
        if np.max(np.abs(buf)) < 1e-4:
            break
    return out


def _comb(x, d, g):
    """y[n] = x[n] + g*y[n-d], computed a block of d samples at a time (fast)."""
    y = np.array(x, dtype=float)
    for st in range(d, len(y), d):
        e = min(st + d, len(y))
        y[st:e] += g * y[st - d : e - d]
    return y


def _allpass(x, d, g):
    xd = np.concatenate([np.zeros(d), x[:-d]])
    return _comb(-g * x + xd, d, g)


def room(x, amount=0.18, size=0.5, tail=0.25):
    """THE shared small wooden-room reverb. Use it on every effect and voice so everything
    sounds like it's in the same place. Keep size=0.5 (one room); vary only `amount`
    (steps/voices 0.10-0.15, UI ~0.12, feedback 0.18-0.28). `tail` = extra seconds appended
    (>= 0.08 for steps/voices, >= 0.1 for UI, up to ~0.6 for jingles) so the room is heard."""
    y = np.concatenate([np.asarray(x, dtype=float), np.zeros(n_of(tail * (0.5 + size)))])
    wet = np.zeros_like(y)
    for i, c in enumerate([0.0297, 0.0371, 0.0411, 0.0437]):
        wet += _comb(y, n_of(c * (0.6 + size)), 0.72 + 0.12 * size) * (1 if i % 2 == 0 else -1)
    for c in [0.005, 0.0017]:
        wet = _allpass(wet, n_of(c), 0.7)
    wet = lowpass(wet, 5000)
    wet /= (np.max(np.abs(wet)) or 1.0)
    out = y + wet * amount * (np.max(np.abs(x)) or 1.0)
    return fade(out, 0.0, min(0.08, tail / 2))


def fade(x, fade_in=0.002, fade_out=0.01):
    x = np.array(x, dtype=float)
    ni, no = n_of(fade_in) if fade_in else 0, n_of(fade_out) if fade_out else 0
    if ni:
        x[:ni] *= np.linspace(0, 1, ni)
    if no:
        x[-no:] *= np.linspace(1, 0, no)
    return x


def trim(x, threshold_db=-60):
    """Remove leading/trailing near-silence."""
    thr = 10 ** (threshold_db / 20)
    idx = np.where(np.abs(x) > thr)[0]
    if len(idx) == 0:
        return x[:1]
    return x[idx[0] : idx[-1] + 1]


def mix(*parts, at=None):
    """Sum signals of different lengths. `at` = optional list of start times (s)."""
    at = at or [0.0] * len(parts)
    n = max(n_of(t) + len(p) for p, t in zip(parts, at))
    out = np.zeros(n)
    for p, t in zip(parts, at):
        s = n_of(t) if t else 0
        out[s : s + len(p)] += p
    return out


def concat(*parts):
    return np.concatenate(parts)


# ----------------------------------------------------------------------------- loudness

def db(x):
    return 20 * np.log10(max(x, 1e-9))


def peak_db(x):
    return db(np.max(np.abs(x)))


def rms_db(x):
    return db(np.sqrt(np.mean(np.square(x))))


def short_term_db(x, window=0.3):
    """Loudest 300 ms window (RMS, after an 80 Hz high-pass), in dBFS."""
    y = highpass(np.asarray(x, dtype=float), 80)
    w = min(len(y), n_of(window))
    if w <= 0:
        return -120.0
    c = np.concatenate([[0.0], np.cumsum(np.square(y))])
    p = (c[w:] - c[:-w]) / w
    return db(np.sqrt(max(np.max(p), 0.0)))


def _a_weighting_sos():
    # IEC 61672 A-weighting as an analog prototype, mapped with the bilinear transform.
    f1, f2, f3, f4 = 20.598997, 107.65265, 737.86223, 12194.217
    z = [0, 0, 0, 0]
    pz = [-2 * np.pi * f1] * 2 + [-2 * np.pi * f2, -2 * np.pi * f3] + [-2 * np.pi * f4] * 2
    k = (2 * np.pi * f4) ** 2 * 10 ** (1.9997 / 20)
    zd, pd, kd = sps.bilinear_zpk(z, pz, k, SR)
    return sps.zpk2sos(zd, pd, kd)


_A_SOS = None


def loudness_a(x, window=0.05):
    """Perceived loudness proxy: loudest 50 ms window of the A-weighted signal, in dB(A)FS.
    This is what the loudness targets are judged by (dark sounds read lower than their
    plain RMS suggests; bright ones higher)."""
    global _A_SOS
    if _A_SOS is None:
        _A_SOS = _a_weighting_sos()
    y = sps.sosfilt(_A_SOS, np.asarray(x, dtype=float))
    w = min(len(y), n_of(window))
    if w <= 0:
        return -120.0
    c = np.concatenate([[0.0], np.cumsum(np.square(y))])
    p = (c[w:] - c[:-w]) / w
    return db(np.sqrt(max(np.max(p), 0.0)))


def normalize_a(x, target, peak=-1.0):
    """Scale to an A-weighted loudness target (dB(A)), then limit peaks."""
    x = np.array(x, dtype=float)
    x *= 10 ** ((target - loudness_a(x)) / 20)
    return normalize(x, None, peak)


def normalize(x, short_term=None, peak=-1.0):
    """Scale to a target short-term level (dBFS), then limit peaks to `peak` dBFS."""
    x = np.array(x, dtype=float)
    if short_term is not None:
        x *= 10 ** ((short_term - short_term_db(x)) / 20)
    lim = 10 ** (peak / 20)
    m = np.max(np.abs(x))
    if m > lim:
        x = np.tanh(x / lim * 0.98) * lim if m < lim * 1.5 else x * (lim / m)
    return x


# ----------------------------------------------------------------------------- saving

TARGETS = [  # prefix, (min, max) short-term dBFS, (min, max) duration s, (min, max) dB(A)
    ("step_", (-32, -22), (0.06, 0.20), (-26.5, -23.5)),
    ("type_", (-38, -26), (0.02, 0.08), (-35, -31)),
    ("ui_editor_", (-28, -16), (0.2, 0.8), (-20, -15)),  # workbench open/close transitions
    ("ui_", (-28, -16), (0.03, 0.30), (-20, -15)),
    ("sfx_", (-24, -12), (0.2, 2.5), (-20, -13)),
    ("voice_", (-26, -16), (0.05, 0.16), (-22.5, -19.5)),
    ("music_", (-26, -20), (30.0, 70.0), None),
    ("amb_", (-34, -26), (8.0, 20.0), None),
]


def _target(name):
    for prefix, lvl, dur, la in TARGETS:
        if name.startswith(prefix):
            return lvl, dur, la
    return None, None, None


def check(name, x, loop=False):
    problems = []
    lvl, dur, la = _target(name)
    d = len(x) / SR
    loud = loudness_a(x)
    if la and not (la[0] - 0.3 <= loud <= la[1] + 0.3):
        problems.append(f"A-weighted loudness {loud:.1f} dB(A) outside {la}")
    st = short_term_db(x)
    pk = peak_db(x)
    if pk > -0.99:
        problems.append(f"peak {pk:.1f} dBFS > -1 dBFS")
    if lvl and not (lvl[0] - 0.5 <= st <= lvl[1] + 0.5):
        problems.append(f"short-term level {st:.1f} dBFS outside {lvl}")
    if dur and not (dur[0] * 0.9 <= d <= dur[1] * 1.1):
        problems.append(f"duration {d:.3f}s outside {dur}")
    if abs(np.mean(x)) > 0.01:
        problems.append(f"DC offset {np.mean(x):.3f}")
    if loop:
        seam = abs(x[-1] - x[0])
        jump = np.max(np.abs(np.diff(x))) if len(x) > 1 else 0
        if seam > max(0.05, jump * 1.5):
            problems.append(f"loop seam jump {seam:.3f} (click when looping)")
    else:
        if abs(x[0]) > 0.02 or abs(x[-1]) > 0.005:
            problems.append(f"starts/ends off zero ({x[0]:.3f} / {x[-1]:.3f}) -> click")
    if name.startswith("music_"):
        r = rms_db(x)
        if lvl and abs(r - st) > 6:
            problems.append(f"overall RMS {r:.1f} too far below short-term {st:.1f}")
    return problems, {"dur": d, "short_term": st, "peak": pk, "rms": rms_db(x), "loud_a": loud}


def _write(path, x):
    pcm = np.clip(np.round(x * 32767), -32768, 32767).astype("<i2")
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())


def save(name, x, loop=False, gain=None, preview=True):
    """Write assets/audio/<name>.wav. Returns (problems, stats)."""
    x = np.asarray(x, dtype=float)
    _write(OUT / f"{name}.wav", x)
    if gain is not None:
        (OUT / f"{name}.json").write_text('{ "gain": %s }\n' % gain)
    base = name.rsplit("_", 1)[0] if name.rsplit("_", 1)[-1].isdigit() else name
    problems, stats = check(base, x, loop)
    _report(name, problems, stats)
    if preview:
        _preview(name, [x])
    return problems, stats


def save_variants(name, xs, gain=None):
    """Write <name>_0.wav ... <name>_N.wav (one sound with random variants)."""
    for old in OUT.glob(f"{name}_*.wav"):
        if old.stem.rsplit("_", 1)[-1].isdigit():
            old.unlink()
    allp = []
    for i, x in enumerate(xs):
        p, _ = save(f"{name}_{i}", x, preview=False)
        allp += p
    if gain is not None:
        (OUT / f"{name}.json").write_text('{ "gain": %s }\n' % gain)
    levels = [loudness_a(np.asarray(x)) for x in xs]
    spread = max(levels) - min(levels)
    if spread > 3:
        print(f"[{name}] WARNING: variants differ by {spread:.1f} dB(A) in loudness (keep within 3 dB)")
    # Variants should differ audibly: peak normalized cross-correlation <= 0.85.
    worst = 0.0
    for i in range(len(xs)):
        for j in range(i + 1, len(xs)):
            a, b = np.asarray(xs[i]), np.asarray(xs[j])
            c = sps.correlate(a, b, mode="full", method="fft")
            worst = max(worst, float(np.max(np.abs(c)) / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-12)))
    if worst > 0.85:
        print(f"[{name}] WARNING: two variants are too similar (correlation {worst:.2f} > 0.85)")
    _preview(name, xs)
    return allp


def _report(name, problems, s):
    status = "ok" if not problems else "PROBLEMS"
    print(f"[{name}] {status}  dur {s['dur']:.3f}s  loud {s['loud_a']:.1f} dB(A)  short-term {s['short_term']:.1f} dBFS  peak {s['peak']:.1f} dBFS")
    for p in problems:
        print("   -", p)


def _preview(name, xs):
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    n = len(xs)
    fig, axes = plt.subplots(2, n, figsize=(max(4, 2.6 * n), 4.2), squeeze=False)
    for i, x in enumerate(xs):
        x = np.asarray(x)
        t = np.arange(len(x)) / SR
        ax = axes[0][i]
        ax.plot(t, x, lw=0.5, color="#e0b84a")
        ax.set_ylim(-1, 1)
        ax.set_facecolor("#1d1b26")
        ax.set_title(f"{name}{'_' + str(i) if n > 1 else ''}\n{loudness_a(x):.1f} dB(A)", fontsize=7)
        ax.tick_params(labelsize=6)
        ax = axes[1][i]
        nper = 512 if len(x) > 2048 else max(64, 2 ** int(np.log2(max(len(x) // 4, 64))))
        f, tt, S = sps.spectrogram(x, SR, nperseg=nper, noverlap=nper * 3 // 4)
        ax.pcolormesh(tt, f, 10 * np.log10(S + 1e-12), shading="auto", cmap="magma", vmin=-110, vmax=-20)
        ax.set_ylim(0, 12000)
        ax.tick_params(labelsize=6)
    fig.tight_layout()
    PREVIEWS.mkdir(parents=True, exist_ok=True)
    fig.savefig(PREVIEWS / f"{name}.png", dpi=110, facecolor="#2e2a3a")
    plt.close(fig)


def load(name):
    """Read a saved sound back (e.g. to check how it sits next to another one)."""
    with wave.open(str(OUT / f"{name}.wav"), "rb") as w:
        data = np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").astype(float) / 32767
    return data
