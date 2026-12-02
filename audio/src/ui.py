import sys, pathlib; sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1])); from sfx import *

# Lanternfall UI sounds: one family = a soft little "glass kalimba" pluck.
# Every ui_* sound is built from tick() and is tuned to D major pentatonic.
# Brightness rises with importance: move/next/slider dull, select brighter.

LEVEL = -17.5  # family level in dB(A) (target -20..-15); ui_move, the most repeated, sits lowest


def tick(name, dur=0.09, bright=0.5, level=1.0, decay=None):
    """One family pluck: sine body + soft octave + a faint inharmonic tine partial,
    a 3 ms attack and an exponential decay to exact silence."""
    f = note(name)
    t = tvec(dur)
    body = np.sin(2 * np.pi * f * t)
    octave = np.sin(2 * np.pi * 2 * f * t) * np.exp(-t / 0.018)
    tine = np.sin(2 * np.pi * 5.4 * f * t) * np.exp(-t / 0.006)
    x = body + bright * 0.45 * octave + bright * 0.12 * tine
    x *= perc(dur, attack=0.003, decay=decay or dur / 4)
    return x * level


def finish(x, cutoff=7000, amount=0.12, level=LEVEL):
    x = lowpass(highpass(x, 120), cutoff)
    x = fade(x, 0.002, 0.004)
    x = room(x, amount=amount, size=0.5, tail=0.1)
    return normalize_a(x, level)


# cursor moves: tiny, dull A5
ui_move = finish(tick("A5", 0.07, bright=0.25), cutoff=5500, level=-19.5)

# confirm: brighter rising fourth A5 -> D6 (higher & brighter than ui_move)
ui_select = finish(mix(tick("A5", 0.06, bright=0.6, level=0.7),
                       tick("D6", 0.12, bright=0.9), at=[0, 0.045]), cutoff=8000, level=-15.5)

# cancel/close: descending, darker B5 -> F#5
ui_back = finish(mix(tick("B5", 0.06, bright=0.3, level=0.8),
                     tick("F#5", 0.11, bright=0.2), at=[0, 0.05]), cutoff=5000, level=-18)

# switch: a quick latch, E6 tap then E5 (same pitch class, an octave apart)
ui_toggle = finish(mix(tick("E6", 0.035, bright=0.5, level=0.6),
                       tick("E5", 0.08, bright=0.4), at=[0, 0.03]), cutoff=6500, level=-18)

# one slider notch: tiny but clearly pitched so the volume is audible
ui_slider = finish(tick("A5", 0.04, bright=0.3, decay=0.012), cutoff=6000, amount=0.1, level=-18.5)

# menu opens: rising D5 F#5 A5; menu closes: the exact mirror A5 F#5 D5
_pause_notes = ["D5", "F#5", "A5"]


def arp(notes, step=0.045, last=0.11):
    parts = [tick(n, 0.07 if i < len(notes) - 1 else last, bright=0.4,
                  level=0.75 if i < len(notes) - 1 else 1.0)
             for i, n in enumerate(notes)]
    return mix(*parts, at=[i * step for i in range(len(notes))])


ui_pause = finish(arp(_pause_notes), cutoff=6500)
ui_resume = finish(arp(_pause_notes[::-1]), cutoff=6500)

# start talking: a friendly "hm?" upward fifth D5 -> A5, slightly rounder (more octave)
ui_talk = finish(mix(tick("D5", 0.07, bright=0.5, level=0.8),
                     tick("A5", 0.12, bright=0.5), at=[0, 0.06]), cutoff=6000, level=-17)

# advance a dialogue line: a single soft, low F#5 tap (very repetitive -> very plain)
ui_next = finish(tick("F#5", 0.06, bright=0.2), cutoff=5000, level=-18.5)

# ---- workbench (code editor) open/close: synced to the 0.45 s unfold / 0.3 s fold animation

def swept_noise(dur, f0, f1, env, seed=0, q=1.6):
    """Paper/wood slide: pink noise through a band-pass whose centre glides f0 -> f1
    (overlap-added 20 ms Hann blocks, each with its own band)."""
    src = noise(dur + 0.04, "pink", seed=seed)
    n, hop = n_of(0.02), n_of(0.01)
    out = np.zeros(len(src))
    win = np.hanning(n)
    for start in range(0, len(src) - n, hop):
        fc = f0 * (f1 / f0) ** (start / max(1, len(src) - n))
        seg = bandpass(src[max(0, start - n):start + n], fc / q, min(fc * q, 9000))[-n:]
        out[start:start + n] += seg * win
    out = out[:n_of(dur)]
    return out / (np.max(np.abs(out)) or 1.0) * env


def wb_tick(level=1.0):
    """Faint clockwork tick for Ferrous's workbench, ringing on E7 / B7 (in key)."""
    t = tvec(0.018)
    ring = (np.sin(2 * np.pi * note("E7") * t) + 0.5 * np.sin(2 * np.pi * note("B7") * t)) * np.exp(-t / 0.004)
    return ring * perc(0.018, attack=0.002, decay=0.005) * level


def editor_open():
    d = 0.4
    whoosh = swept_noise(d, 350, 1800, env_points(d, [(0, 0), (0.85, 1.0), (1, 0)]), seed=81) * 0.35
    return mix(whoosh, wb_tick(0.25), wb_tick(0.35),
               tick("A5", 0.12, bright=0.5, level=0.75), tick("D6", 0.18, bright=0.6),
               at=[0, 0.12, 0.24, 0.34, 0.40])


def editor_close():
    d = 0.16
    whoosh = swept_noise(d, 1800, 400, env_points(d, [(0, 0), (0.15, 1.0), (1, 0)]), seed=82) * 0.3
    return mix(whoosh, tick("D6", 0.07, bright=0.4, level=0.8), tick("A5", 0.13, bright=0.3),
               at=[0, 0.02, 0.08])


ui_editor_open = finish(editor_open(), cutoff=7000, level=-17)
ui_editor_close = finish(editor_close(), cutoff=6000, level=-19)

for _name in ["ui_move", "ui_select", "ui_back", "ui_toggle", "ui_slider",
              "ui_pause", "ui_resume", "ui_talk", "ui_next", "ui_editor_open", "ui_editor_close"]:
    save(_name, globals()[_name])
