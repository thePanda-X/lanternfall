"""Lanternfall music & ambience: music_title, music_island, music_workshop, amb_waves.

The scores are written below as plain data (chord charts + bar-by-bar melodies), then
rendered with a small shared instrument set:
  lead    soft low-passed square/triangle with a lazy vibrato
  pad     the same square/triangle voice, detuned, slow attack, darker filter
  bass    triangle (+ a little sine body)
  kalimba sine + inharmonic partials with a fast decay (bell/kalimba pluck)
  shaker  band-passed noise tick (island only)
Everything goes through the shared room() (and a little delay on plucks/lead).

Seamless loops: each piece is rendered for its exact loop length *plus* a few seconds of
reverb/delay tail, then the tail is folded (added) back onto the start, which is exactly
what you'd hear on the 2nd, 3rd, ... pass of the loop. The waves are built from
periodic (FFT-shaped) noise and circular envelopes, so they wrap by construction.

Run: python audio/src/music.py   (writes assets/audio/*.wav, audio/previews/*.png,
plus a piano roll of each score in audio/previews/music_*_score.png)
"""
import sys, pathlib, functools; print = functools.partial(print, flush=True); sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1])); from sfx import *

# ============================================================================ theory

PC = {"C": 0, "C#": 1, "D": 2, "E": 4, "F#": 6, "G": 7, "A": 9, "B": 11}
PENTA_PCS = {2, 4, 6, 9, 11}          # D E F# A B
DMAJ_PCS = PENTA_PCS | {7, 1}         # + G, C#
NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]

CHORDS = {  # root first
    "D": ["D", "F#", "A"],
    "Dadd9": ["D", "F#", "A", "E"],
    "Bm": ["B", "D", "F#"],
    "Bm7": ["B", "D", "F#", "A"],
    "G": ["G", "B", "D"],
    "Gadd9": ["G", "B", "D", "A"],
    "A": ["A", "C#", "E"],
    "Asus4": ["A", "D", "E"],
    "Em7": ["E", "G", "B", "D"],
    "F#m": ["F#", "A", "C#"],
    "F#m7": ["F#", "A", "C#", "E"],
}


def midi(name):
    return int(round(69 + 12 * np.log2(note(name) / 440.0)))


def hz(m):
    return 440.0 * 2 ** ((m - 69) / 12)


def mname(m):
    return f"{NAMES[m % 12]}{m // 12 - 1}"


# ============================================================================ score parsing

class Note:
    def __init__(self, part, beat, dur, m, vel=1.0):
        self.part, self.beat, self.dur, self.m, self.vel = part, beat, dur, m, vel


def parse_melody(part, text, vel=1.0, beats_per_bar=4):
    """'A4:.5 D5:.5 F#5 r:2 | ...'  (default duration 1 beat, 'r' = rest, '|' = bar)."""
    out = []
    for b, bar in enumerate(text.split("|")):
        t = 0.0
        for tok in bar.split():
            name, _, d = tok.partition(":")
            d = float(d) if d else 1.0
            if name != "r":
                out.append(Note(part, b * beats_per_bar + t, d, midi(name), vel))
            t += d
        assert abs(t - beats_per_bar) < 1e-6, f"{part} bar {b + 1} has {t} beats"
    return out


def parse_chords(text, beats_per_bar=4):
    """'D | Bm7 | G | Asus4 A' -> [(beat, dur, symbol)], chords split evenly in a bar."""
    out = []
    for b, bar in enumerate(text.split("|")):
        syms = bar.split()
        d = beats_per_bar / len(syms)
        for i, s in enumerate(syms):
            out.append((b * beats_per_bar + i * d, d, s))
    return out


def voice_chords(chart, lo=54, hi=74, center=64):
    """Pad voicings with smooth voice leading: each chord takes the voicing (one note per
    chord tone, within lo..hi, spread <= an octave + a 3rd) closest to the previous one."""
    from itertools import product
    merged = []                       # a chord repeated over several bars is held, not re-struck
    for beat, dur, sym in chart:
        if merged and merged[-1][2] == sym:
            merged[-1][1] += dur
        else:
            merged.append([beat, dur, sym])
    prev, out = None, []
    for beat, dur, sym in merged:
        pcs = [PC[n] for n in CHORDS[sym]]
        cands = []
        for combo in product(*[[m for m in range(lo, hi + 1) if m % 12 == pc] for pc in pcs]):
            v = sorted(combo)
            if v[-1] - v[0] > 15 or len(set(v)) < len(v):
                continue
            if any(b - a < 2 for a, b in zip(v, v[1:])):   # no seconds clusters at the bottom
                if v[1] - v[0] < 2:
                    continue
            cost = abs(np.mean(v) - center) * 0.3
            if prev is not None:
                if len(prev) == len(v):
                    cost += sum(abs(a - b) for a, b in zip(prev, v))
                else:
                    cost += sum(min(abs(a - b) for b in prev) for a in v)
            cands.append((cost, v))
        prev = min(cands)[1]
        out.append((beat, dur, sym, prev))
    return out


def chord_notes(part, voiced, vel=1.0):
    return [Note(part, b, d, m, vel) for b, d, s, v in voiced for m in v]


def bass_root(sym, lo=38):
    pc = PC[CHORDS[sym][0]]
    m = lo
    while m % 12 != pc:
        m += 1
    return m


# ============================================================================ instruments

def kalimba(f, vel=1.0, bright=1.0, attack=0.003, length=None):
    tau = 1.0 * (440.0 / f) ** 0.35
    length = length or min(3.5, tau * 5.5)
    t = tvec(length)
    x = np.sin(2 * np.pi * f * t) * np.exp(-t / tau)
    x += 0.10 * np.sin(2 * np.pi * 2.0 * f * t + 0.3) * np.exp(-t / (tau * 0.45))
    for ratio, amp, k in [(5.4, 0.16, 0.07), (8.93, 0.06, 0.035), (3.1, 0.05, 0.15)]:
        if ratio * f < 9000:
            x += bright * amp * np.sin(2 * np.pi * ratio * f * t) * np.exp(-t / k)
    na = n_of(attack)
    x[:na] *= np.linspace(0, 1, na)
    tick = lowpass(noise(0.012, "white", seed=int(f)), 2500) * perc(0.012, attack=0.002) * 0.08 * bright
    x[: len(tick)] += tick
    return fade(x * vel, 0, 0.05)


def lead(f, dur, vel=1.0, cutoff=2200):
    rel = 0.18
    total = dur + rel
    t = tvec(total)
    vib = 1 + 0.0035 * np.sin(2 * np.pi * 5.0 * t) * np.clip(t / 0.5, 0, 1)
    fr = f * vib
    x = 0.55 * osc("square", fr, total) + 0.45 * osc("tri", fr, total)
    x = lowpass(lowpass(x, cutoff), cutoff * 1.2)
    env = adsr(total, a=0.03, d=0.3, s=0.6, r=rel)
    return x * env * vel


def pad(f, dur, vel=1.0, attack=0.8, release=1.4, cutoff=1000):
    total = dur + release
    t = tvec(total)
    x = np.zeros_like(t)
    for det, ph in [(-0.0025, 0.0), (0.0025, 0.37)]:
        fr = f * (1 + det) * (1 + 0.0015 * np.sin(2 * np.pi * 0.23 * t + ph * 5))
        x += 0.4 * osc("square", fr, total, phase=ph) + 0.6 * osc("tri", fr, total, phase=ph)
    x = lowpass(lowpass(x, cutoff), cutoff)
    env = adsr(total, a=min(attack, dur * 0.7), d=0.4, s=0.85, r=release)
    return x * env * vel * 0.5


def bass(f, dur, vel=1.0, attack=0.012, release=0.12):
    total = dur + release
    x = osc("tri", f, total) + 0.4 * osc("sine", f, total)
    x = lowpass(x, 700)
    env = adsr(total, a=attack, d=0.5, s=0.65, r=release)
    return x * env * vel


def shaker(vel=1.0, seed=0):
    d = 0.13
    x = bandpass(noise(d, "white", seed=seed), 3800, 9000)
    return x * perc(d, attack=0.006, decay=0.03) * vel


# ============================================================================ rendering

TAIL = 6.0   # seconds of extra render for reverb/delay tails (folded back onto the start)
PRE = 0.05   # head-room before beat 0 so humanized early notes don't fall off


def place(buf, sig, t):
    s = int(round((t + PRE) * SR))
    buf[s : s + len(sig)] += sig[: max(0, len(buf) - s)]


def fold(x, L):
    """Wrap everything past the loop end back onto the start (= steady-state looping)."""
    shift = n_of(PRE)
    y = np.zeros(L)
    for i in range(0, len(x), L):
        seg = x[i : i + L]
        y[: len(seg)] += seg
    return np.roll(y, -shift)


def render(piece):
    bpm, bars = piece["bpm"], piece["bars"]
    spb = 60.0 / bpm
    loop_s = bars * 4 * spb
    L = int(round(loop_s * SR))
    n = L + n_of(TAIL + PRE)
    r = rng(piece["seed"])
    buses = {}
    for nt in piece["notes"]:
        part = nt.part
        inst, opts = piece["parts"][part]
        jitter = r.uniform(-0.008, 0.008) if inst in ("kalimba", "lead", "shaker") else 0.0
        t = nt.beat * spb + jitter
        v = nt.vel * r.uniform(0.9, 1.0)
        if inst == "kalimba":
            sig = kalimba(hz(nt.m), v, **opts)
        elif inst == "lead":
            sig = lead(hz(nt.m), nt.dur * spb * 0.95, v, **opts)
        elif inst == "pad":
            sig = pad(hz(nt.m), nt.dur * spb, v, **opts)
        elif inst == "bass":
            sig = bass(hz(nt.m), nt.dur * spb * 0.97, v, **opts)
        elif inst == "shaker":
            sig = shaker(v, seed=int(r.integers(1 << 30)))
        buses.setdefault(part, np.zeros(n))
        place(buses[part], sig, t)
    out = np.zeros(n)
    for part, x in buses.items():
        g, fx = piece["mix"][part]
        if "delay" in fx:
            dt, fb, mx = fx["delay"]
            x = delay(x, dt * spb, fb, mx, tail=0)[:n]
        out += g * x
    out = highpass(out, 45)
    # shared room; tail=0 because the render already carries its own 6 s tail (no fade)
    out = room(out, amount=piece.get("room", 0.25), size=0.6, tail=0.0)[:n]
    out = lowpass(out, piece.get("master_lp", 9000))
    out = drive(out * 1.2, 1.2) / 1.2      # gentle tape-ish rounding
    resid = peak_db(out[-n_of(0.5):]) - peak_db(out)
    assert resid < -60, f"tail not decayed before the end of the render ({resid:.0f} dB)"
    y = fold(out, L)
    y -= np.mean(y)
    return normalize(y, short_term=piece["level"])


# ============================================================================ checks & piano roll

def check_score(name, piece):
    notes, ok = piece["notes"], True
    notes = [nt for nt in notes if piece["parts"][nt.part][0] != "shaker"]
    for nt in notes:
        if nt.part in piece.get("pentatonic", []) and nt.m % 12 not in PENTA_PCS:
            print(f"  [{name}] {nt.part} {mname(nt.m)} @beat {nt.beat} not pentatonic"); ok = False
        if nt.m % 12 not in DMAJ_PCS:
            print(f"  [{name}] {nt.part} {mname(nt.m)} @beat {nt.beat} out of key"); ok = False
    # semitone clashes between simultaneously sounding notes of different parts
    clashes = 0
    for i, a in enumerate(notes):
        for b in notes[i + 1 :]:
            if a.part == b.part:
                continue
            lo, hi = max(a.beat, b.beat), min(a.beat + a.dur, b.beat + b.dur)
            if hi - lo > 0.05 and (a.m - b.m) % 12 in (1, 11):
                clashes += 1
                print(f"  [{name}] clash {a.part} {mname(a.m)} vs {b.part} {mname(b.m)} @beat {lo}")
    print(f"  [{name}] score: {len(notes)} notes, {'in key' if ok else 'KEY PROBLEMS'}, {clashes} semitone clashes")


def piano_roll(name, piece):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from matplotlib.patches import Rectangle
    colors = {"pad": "#5b6fa8", "bass": "#7a9a5a", "lead": "#e0b84a", "kalimba": "#e08a5a", "shaker": "#999999"}
    fig, ax = plt.subplots(figsize=(18, 6))
    ax.set_facecolor("#1d1b26")
    beats = piece["bars"] * 4
    ms = [nt.m for nt in piece["notes"] if piece["parts"][nt.part][0] != "shaker"]
    lo, hi = min(ms) - 2, max(ms) + 4
    for nt in piece["notes"]:
        inst = piece["parts"][nt.part][0]
        y = lo + 0.5 if inst == "shaker" else nt.m
        ax.add_patch(Rectangle((nt.beat, y - 0.4), max(nt.dur, 0.12), 0.8,
                               color=colors[inst], alpha=0.85 if inst != "pad" else 0.6, lw=0))
    for b in range(0, beats + 1, 4):
        ax.axvline(b, color="#ffffff30", lw=0.6)
    for beat, dur, sym in piece["chart"]:
        ax.text(beat + 0.1, hi - 1, sym, color="#ffffffb0", fontsize=8)
    for m in range(lo, hi + 1):
        if m % 12 == 2:
            ax.axhline(m, color="#ffffff18", lw=0.5)
    ax.set_xlim(0, beats)
    ax.set_ylim(lo, hi)
    ax.set_yticks([m for m in range(lo, hi + 1) if m % 12 in PENTA_PCS])
    ax.set_yticklabels([mname(m) for m in range(lo, hi + 1) if m % 12 in PENTA_PCS], fontsize=6)
    ax.set_xticks(range(0, beats + 1, 4))
    ax.set_xticklabels([str(b // 4 + 1) for b in range(0, beats + 1, 4)], fontsize=7)
    ax.set_xlabel("bar")
    sec = ", ".join(f"{k}={v}" for k, v in piece.get("form", {}).items())
    ax.set_title(f"{name}  {piece['bpm']} BPM, {piece['bars']} bars  ({sec})   "
                 "pad=blue bass=green lead=yellow kalimba=orange shaker=grey", fontsize=9)
    fig.tight_layout()
    PREVIEWS.mkdir(parents=True, exist_ok=True)
    fig.savefig(PREVIEWS / f"{name}_score.png", dpi=90, facecolor="#2e2a3a")
    plt.close(fig)


# ============================================================================ the scores

def title_piece():
    """Night, hopeful. 72 BPM, 16 bars (53.3 s). A (bars 1-8) kalimba tune over a pad;
    A' (9-16) the tune climbs higher and a soft low kalimba arpeggio joins."""
    chart = parse_chords(
        "D | Bm7 | G | Asus4 A | D | F#m7 | Em7 | Asus4 A |"
        "Bm7 | G | D | A | Bm7 | Em7 | G | Asus4 A")
    mel = parse_melody("mel",
        "r A4 D5 F#5 | E5:2 D5 B4 | D5:3 r | A4 B4 E5:2 |"
        "r A4 D5 F#5 | A5:2 F#5 E5 | E5:2 D5 B4 | A4:3 r |"
        "r F#5 B5 A5 | B5:2 A5:2 | F#5:2 E5 D5 | E5:3 r |"
        "r D5 F#5 B5 | B5 A5 E5:2 | D5:3 B4 | A4:2 r:2", vel=0.9)
    voiced = voice_chords(chart, lo=54, hi=71, center=62)
    notes = mel + chord_notes("pad", voiced, 0.55)
    for beat, dur, sym in chart:                      # bass: long roots
        notes.append(Note("bass", beat, dur, bass_root(sym), 0.7))
    for beat, dur, sym, v in voiced:                  # second half: quiet broken chord
        if beat >= 32:
            tones = sorted(v)
            for k, off in enumerate(np.arange(0.5, dur, 1.0)):
                notes.append(Note("arp", beat + off, 0.5, tones[(k + 1) % len(tones)], 0.3))
    return dict(name="music_title", bpm=72, bars=16, seed=72, level=-22.5, chart=chart, notes=notes,
                pentatonic=["mel"], form={"A": "1-8", "A'": "9-16"},
                parts={"mel": ("kalimba", {}), "arp": ("kalimba", {"bright": 0.5}),
                       "pad": ("pad", {"attack": 1.2, "release": 1.8, "cutoff": 900}),
                       "bass": ("bass", {"attack": 0.08, "release": 0.4})},
                mix={"mel": (1.0, {"delay": (0.75, 0.38, 0.32)}), "arp": (0.8, {"delay": (0.75, 0.3, 0.25)}),
                     "pad": (0.55, {}), "bass": (0.5, {})},
                room=0.32, master_lp=8000)


# the island tune (also quoted by the credits and, as a fragment, the lighthouse finale)
ISLAND_A = ("A4:.5 D5:.5 F#5 E5:.5 D5:.5 E5 | F#5:1.5 E5:.5 D5 B4 | D5:1.5 E5:.5 D5:.5 B4:.5 A4 | B4 A4:2 r |"
            "A4:.5 D5:.5 F#5 E5:.5 D5:.5 E5 | F#5 A5 B5:1.5 A5:.5 | B5 A5 F#5 E5 | D5:3 r")
ISLAND_A2 = ("A4:.5 D5:.5 F#5 E5:.5 D5:.5 E5 | F#5:1.5 E5:.5 D5 B4 | D5:1.5 E5:.5 D5:.5 B4:.5 A4 | B4 A4:2 r |"
             "A4:.5 D5:.5 F#5 A5 F#5 | E5:1.5 F#5:.5 A5 E5 | D5 B4 D5 E5 | E5:3 r")
ISLAND_B = ("B5:2 A5 E5 | A5:1.5 B5:.5 A5 E5 | F#5:3 r | r D5 E5 F#5 |"
            "B5:2 A5 E5 | A5:1.5 B5:.5 A5 E5 | F#5 D5 E5 D5 | D5 E5 A4:2")
TITLE_PHRASE = "r A4 D5 F#5 | E5:2 D5 B4 | D5:3 r | A4 B4 E5:2"   # title, bars 1-4


def island_piece():
    """Cozy daytime walk. 96 BPM, 24 bars (60 s). A (1-8) theme, A' (9-16) theme with a
    lifted answer ending on the V, B (17-24) a broader bridge that turns back home."""
    chart = parse_chords(
        "D | Bm | G | A | D | Bm | G A | D |"
        "D | Bm | G | A | D | F#m | G | A |"
        "G | A | F#m | Bm | G | A | Bm G | Asus4 A")
    mel = parse_melody("mel", ISLAND_A + "|" + ISLAND_A2 + "|" + ISLAND_B, vel=0.8)
    voiced = voice_chords(chart, lo=54, hi=71, center=61)
    notes = mel + chord_notes("pad", voiced, 0.4)
    for beat, dur, sym in chart:                       # bass: root - fifth bounce
        root = bass_root(sym)
        fifth = root + 7 if root + 7 <= 52 else root - 5
        if dur >= 4:
            notes += [Note("bass", beat, 1.5, root, 0.8), Note("bass", beat + 1.5, 0.5, fifth, 0.55),
                      Note("bass", beat + 2, 1.5, root, 0.7), Note("bass", beat + 3.5, 0.5, fifth, 0.5)]
        else:
            notes += [Note("bass", beat, 1.5, root, 0.8), Note("bass", beat + 1.5, 0.5, fifth, 0.55)]
    for beat, dur, sym, v in voiced:                   # kalimba off-beat plucks under the tune
        tones = sorted(v)
        for k, off in enumerate(np.arange(0, dur, 1.0)):
            notes.append(Note("arp", beat + off + 0.5, 0.5, tones[(k + 1) % len(tones)], 0.3))
    for b in range(24 * 8):                            # shaker eighths, off-beats a bit stronger
        accent = [0.35, 0.7, 0.45, 0.8][b % 4]
        notes.append(Note("shk", b * 0.5, 0.25, 0, accent))
    return dict(name="music_island", bpm=96, bars=24, seed=96, level=-22.0, chart=chart, notes=notes,
                pentatonic=["mel"], form={"A": "1-8", "A'": "9-16", "B": "17-24"},
                parts={"mel": ("lead", {"cutoff": 2300}), "arp": ("kalimba", {"bright": 0.6}),
                       "pad": ("pad", {"attack": 0.5, "release": 1.0, "cutoff": 1100}),
                       "bass": ("bass", {}), "shk": ("shaker", {})},
                mix={"mel": (0.62 * 10 ** (-1.5 / 20), {"delay": (0.75, 0.25, 0.18)}), "arp": (0.75, {"delay": (0.75, 0.25, 0.2)}),
                     "pad": (0.4, {}), "bass": (0.55, {}), "shk": (0.12, {})},
                room=0.25, master_lp=9000)


def workshop_piece():
    """Coding focus. 76 BPM, 16 bars (50.5 s). Two-bar chords, a slow bass, a dark pad and
    a few soft, far-apart kalimba notes; no melody line to follow."""
    chart = parse_chords(
        "Dadd9 | Dadd9 | Bm7 | Bm7 | Gadd9 | Gadd9 | Asus4 | Asus4 |"
        "Dadd9 | Dadd9 | F#m7 | F#m7 | Em7 | Em7 | Gadd9 | Asus4")
    # sparse plucks: (bar, beat, note) -- chord tones only, far apart, no tune to follow
    plucks = [(1, 2.5, "A5"), (2, 1.0, "F#5"), (3, 3.0, "B5"), (5, 1.5, "D6"), (6, 3.0, "A5"),
              (7, 2.0, "E5"), (9, 2.5, "F#5"), (10, 1.5, "A5"), (11, 3.0, "E5"), (13, 1.0, "B5"),
              (14, 2.5, "D5"), (15, 1.0, "A5"), (16, 2.0, "E5")]
    notes = [Note("pluck", (b - 1) * 4 + t, 1.5, midi(nm), 0.5) for b, t, nm in plucks]
    voiced = voice_chords(chart, lo=52, hi=69, center=60)
    notes += chord_notes("pad", voiced, 0.6)
    # bass: one long root per chord, merged across repeated bars
    merged = []
    for beat, dur, sym in chart:
        if merged and merged[-1][2] == sym:
            merged[-1][1] += dur
        else:
            merged.append([beat, dur, sym])
    for beat, dur, sym in merged:
        notes.append(Note("bass", beat, dur, bass_root(sym), 0.6))
    # a very soft lead "breath" holding a chord tone every 4 bars (same voice as the island tune)
    for bar, nm in [(1, "F#4"), (5, "D4"), (9, "A4"), (13, "B3")]:
        notes.append(Note("hold", (bar - 1) * 4, 7, midi(nm), 0.25))
    return dict(name="music_workshop", bpm=76, bars=16, seed=76, level=-23.0, chart=chart, notes=notes,
                pentatonic=["pluck", "hold"], form={"A": "1-8", "A'": "9-16"},
                parts={"pluck": ("kalimba", {"bright": 0.25, "attack": 0.015}),
                       "pad": ("pad", {"attack": 2.0, "release": 2.5, "cutoff": 800}),
                       "bass": ("bass", {"attack": 0.4, "release": 1.0}),
                       "hold": ("lead", {"cutoff": 1200})},
                mix={"pluck": (0.55, {"delay": (1.5, 0.4, 0.3)}), "pad": (0.7, {}), "bass": (0.45, {}),
                     "hold": (0.5, {})},
                room=0.3, master_lp=5000)


def lighthouse_piece():
    """Finale overworld (building the server). 88 BPM, 20 bars (54.5 s), B minor / D major.
    A (1-8) vi-IV-I-V with a pulsing bass and the island hook's opening (A-D-F#) answered
    on kalimba; A' (9-16) the lead takes a broader, "heroic" version of the hook (dotted,
    climbing to B5), shaker and off-beat plucks join; B (17-20) G-A-Bm lift to a high D6,
    then G-A turns back to Bm for the loop."""
    chart = parse_chords(
        "Bm | G | D | A | Bm | G | D | A |"
        "Bm | G | D | A | Bm | G | Em7 | Asus4 A |"
        "G | A | Bm | G A")
    kal = parse_melody("kal",
        "r:2 B4:.5 D5:.5 F#5 | E5:2 D5 B4 | r:2 A4:.5 D5:.5 F#5 | E5:3 r |"
        "r:2 B4:.5 D5:.5 F#5 | A5:2 E5 D5 | F#5:2 E5 D5 | E5:2 r:2 |"
        + "|".join(["r:4"] * 8) + "|"
        "B5:1.5 A5:.5 B5 D6 | A5:2 B5:.5 A5:.5 E5 | F#5:1.5 E5:.5 D5 B4 | B4 D5 E5:2", vel=0.75)
    lead = parse_melody("mel",
        "|".join(["r:4"] * 8) + "|"
        "B4:.5 D5:.5 F#5:1.5 E5:.5 D5 | E5:1.5 D5:.5 B4:2 | A4:.5 D5:.5 F#5 A5:2 | B5:1.5 A5:.5 E5:2 |"
        "B4:.5 D5:.5 F#5:1.5 E5:.5 D5 | E5:1.5 A5:.5 B5:2 | A5:1.5 B5:.5 A5 E5 | D5 E5 A5:2 |"
        "B5:1.5 A5:.5 B5 D6 | A5:2 B5:.5 A5:.5 E5 | F#5:1.5 E5:.5 D5 B4 | B4 D5 E5:2", vel=0.8)
    for nt in kal:                                    # in B the kalimba doubles the lead softly
        if nt.beat >= 64:
            nt.vel = 0.4
    voiced = voice_chords(chart, lo=54, hi=71, center=61)
    notes = kal + lead + chord_notes("pad", voiced, 0.45)
    pulse = [1.0, 0.5, 0.7, 0.5, 0.85, 0.5, 0.7, 0.6]
    for beat, dur, sym in chart:                      # pulsing eighth-note bass, growing a little
        root = bass_root(sym)
        lift = 0.75 if beat < 32 else 0.9
        for k in range(int(dur * 2)):
            notes.append(Note("bass", beat + k * 0.5, 0.45, root, pulse[k % 8] * lift))
    for beat, dur, sym, v in voiced:                  # off-beat plucks from A' on
        if beat >= 32:
            tones = sorted(v)
            for k, off in enumerate(np.arange(0.5, dur, 1.0)):
                notes.append(Note("arp", beat + off, 0.5, tones[(k + 1) % len(tones)], 0.28))
    for b in range(64, 160):                          # shaker from A', fuller in B
        accent = [0.3, 0.6, 0.4, 0.7][b % 4] * (1.0 if b >= 128 else 0.75)
        notes.append(Note("shk", b * 0.5, 0.25, 0, accent))
    return dict(name="music_lighthouse", bpm=88, bars=20, seed=88, level=-22.0, chart=chart, notes=notes,
                pentatonic=["kal", "mel"], form={"A": "1-8", "A'": "9-16", "B": "17-20"},
                parts={"kal": ("kalimba", {}), "mel": ("lead", {"cutoff": 2200}),
                       "arp": ("kalimba", {"bright": 0.6}),
                       "pad": ("pad", {"attack": 0.6, "release": 1.2, "cutoff": 950}),
                       "bass": ("bass", {"attack": 0.006, "release": 0.06}), "shk": ("shaker", {})},
                mix={"kal": (0.9, {"delay": (0.75, 0.3, 0.25)}),
                     "mel": (0.52, {"delay": (0.75, 0.25, 0.18)}),
                     "arp": (0.7, {"delay": (0.75, 0.25, 0.2)}),
                     "pad": (0.45, {}), "bass": (0.5, {}), "shk": (0.11, {})},
                room=0.27, master_lp=8500)


def credits_piece():
    """Ending theme. 80 BPM, 20 bars (60 s). A (1-8) the island tune on the title's kalimba
    over pad and long bass; A' (9-16) the full arrangement: the lead sings the tune with
    the kalimba doubling it, root-fifth bass, off-beat plucks and a light shaker; coda
    (17-20) the title's opening phrase on kalimba, whose Asus4-A turns back to the tune."""
    chart = parse_chords(
        "D | Bm | G | A | D | Bm | G A | D |"
        "D | Bm | G | A | D | F#m | G | A |"
        "D | Bm7 | G | Asus4 A")
    kal = parse_melody("kal", ISLAND_A + "|" + ISLAND_A2 + "|" + TITLE_PHRASE, vel=0.85)
    for nt in kal:
        if 32 <= nt.beat < 64:
            nt.vel = 0.4                              # doubles the lead in A'
    lead = parse_melody("mel", "|".join(["r:4"] * 8) + "|" + ISLAND_A2 + "|" + "|".join(["r:4"] * 4), vel=0.8)
    voiced = voice_chords(chart, lo=54, hi=71, center=61)
    notes = kal + lead + chord_notes("pad", voiced, 0.5)
    for beat, dur, sym in chart:
        root = bass_root(sym)
        if 32 <= beat < 64:                           # A': the island's root-fifth bounce
            fifth = root + 7 if root + 7 <= 52 else root - 5
            notes += [Note("bass", beat, 1.5, root, 0.8), Note("bass", beat + 1.5, 0.5, fifth, 0.55)]
            if dur >= 4:
                notes += [Note("bass", beat + 2, 1.5, root, 0.7), Note("bass", beat + 3.5, 0.5, fifth, 0.5)]
        else:                                         # A and coda: long warm roots
            notes.append(Note("bass", beat, dur, root, 0.7))
    for beat, dur, sym, v in voiced:                  # off-beat plucks, quieter outside A'
        tones = sorted(v)
        for k, off in enumerate(np.arange(0.5, dur, 1.0)):
            vel = 0.3 if 32 <= beat < 64 else 0.2
            notes.append(Note("arp", beat + off, 0.5, tones[(k + 1) % len(tones)], vel))
    for b in range(64, 128):                          # shaker in A' only
        notes.append(Note("shk", b * 0.5, 0.25, 0, [0.3, 0.6, 0.4, 0.7][b % 4]))
    return dict(name="music_credits", bpm=80, bars=20, seed=80, level=-22.0, chart=chart, notes=notes,
                pentatonic=["kal", "mel"], form={"A": "1-8", "A'": "9-16", "coda": "17-20"},
                parts={"kal": ("kalimba", {}), "mel": ("lead", {"cutoff": 2200}),
                       "arp": ("kalimba", {"bright": 0.5}),
                       "pad": ("pad", {"attack": 0.9, "release": 1.6, "cutoff": 1000}),
                       "bass": ("bass", {"attack": 0.03, "release": 0.25}), "shk": ("shaker", {})},
                mix={"kal": (1.0, {"delay": (0.75, 0.35, 0.3)}),
                     "mel": (0.52, {"delay": (0.75, 0.25, 0.18)}),
                     "arp": (0.75, {"delay": (0.75, 0.3, 0.22)}),
                     "pad": (0.5, {}), "bass": (0.5, {}), "shk": (0.1, {})},
                room=0.3, master_lp=8500)


# ============================================================================ waves

def periodic_noise(L, lo, hi, seed, tilt=1.0):
    """Noise that is exactly periodic over L samples, band-shaped in the frequency domain."""
    X = np.fft.rfft(rng(seed).standard_normal(L))
    f = np.fft.rfftfreq(L, 1 / SR)
    f[0] = 1.0
    H = 1 / np.sqrt(1 + (lo / f) ** 4) / np.sqrt(1 + (f / hi) ** 4) * (f / lo) ** (-tilt / 2)
    H[0] = 0
    x = np.fft.irfft(X * H, L)
    return x / np.sqrt(np.mean(x ** 2))


def circ_swell(t, period, center, rise, fall):
    """One wave envelope repeating every `period` s: smooth rise to a crest, slower
    exponential fall. Summed over neighbouring periods so it wraps exactly."""
    out = np.zeros_like(t)
    for k in range(-4, 5):
        d = t - center - k * period
        out += np.where(d < 0, np.exp(-2.5 * (d / rise) ** 2), np.exp(-np.maximum(d, 0) / fall))
    return out


def waves():
    dur = 16.0
    L = n_of(dur)
    t = np.arange(L) / SR
    # overlapping swell layers with periods 16, 8 and 5.33 s (all divide the loop), at
    # uneven offsets and sizes, plus one-off big waves inside the 16 s cycle
    env = 0.18
    env += 0.55 * circ_swell(t, 16.0, 3.1, 1.6, 2.6)
    env += 0.75 * circ_swell(t, 16.0, 11.4, 2.0, 3.2)
    env += 0.35 * circ_swell(t, 8.0, 6.6, 1.3, 1.9)
    env += 0.22 * circ_swell(t, 16 / 3, 1.0, 1.1, 1.5)
    env += 0.05 * np.sin(2 * np.pi * t / 16 + 1.3)
    env = np.clip(env, 0.05, None)
    # foam follows each crest by ~0.5 s and lingers (circular smoothing)
    lag = np.roll(env, n_of(0.5))
    k = n_of(0.6)
    foam_env = np.real(np.fft.ifft(np.fft.fft(lag) * np.fft.fft(np.r_[np.ones(k), np.zeros(L - k)] / k)))
    body = periodic_noise(L, 110, 700, 1, tilt=1.0) * env
    wash = periodic_noise(L, 500, 2400, 2, tilt=1.0) * env ** 1.6
    foam = periodic_noise(L, 2500, 6000, 3, tilt=0.8) * np.clip(foam_env - 0.25, 0, None) ** 1.5
    x = 0.9 * body + 0.45 * wash + 0.22 * foam + 0.03 * periodic_noise(L, 2500, 6000, 4, tilt=0.8)
    x -= np.mean(x)
    return normalize(x, short_term=-30.0), env


# ============================================================================ main

if __name__ == "__main__":
    for make in (title_piece, island_piece, workshop_piece, lighthouse_piece, credits_piece):
        p = make()
        check_score(p["name"], p)
        piano_roll(p["name"], p)
        y = render(p)
        _, st = save(p["name"], y, loop=True)
        print(f"   overall RMS {st['rms']:.1f} dBFS (short-term {st['short_term']:.1f}); "
              f"seam |x[-1]-x[0]| = {abs(y[-1] - y[0]):.4f}")
    w, _ = waves()
    save("amb_waves", w, loop=True)
    print(f"   seam |x[-1]-x[0]| = {abs(w[-1] - w[0]):.4f}")
