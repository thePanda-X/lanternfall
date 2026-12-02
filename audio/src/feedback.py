import sys, pathlib; sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1])); from sfx import *

# Lanternfall feedback sounds. Motifs (SOUND.md): lanterns/success = warm kalimba & bell
# plucks in D major pentatonic; Ferrous/machines = small metallic clockwork ticks.
# Failure is gentle: soft, low, resolving to D (home), never a buzzer.


# ----------------------------------------------------------------------------- voices

def kalimba(name, dur=0.8, level=1.0, bright=0.5):
    """Warm kalimba pluck: sine body, quick octave, faint inharmonic tine partial,
    a tiny soft thumb-noise at the attack."""
    f = note(name) if isinstance(name, str) else name
    t = tvec(dur)
    x = (np.sin(2 * np.pi * f * t)
         + bright * 0.4 * np.sin(2 * np.pi * 2 * f * t) * np.exp(-t / 0.06)
         + bright * 0.15 * np.sin(2 * np.pi * 5.4 * f * t) * np.exp(-t / 0.012))
    x *= perc(dur, attack=0.003, decay=dur / 4.5)
    thumb = lowpass(noise(0.012, "pink", seed=int(f)), 2500) * perc(0.012, 0.002) * 0.15
    return mix(x, thumb) * level


def bell(name, dur=1.2, level=1.0, bright=0.5):
    """Soft bell: harmonic-ish partials (1, 2, 3, 4.2) with faster-decaying highs."""
    f = note(name) if isinstance(name, str) else name
    t = tvec(dur)
    parts = [(1.0, 1.0, 1.0), (2.0, 0.5, 0.5), (3.0, 0.25, 0.3), (4.2, 0.12, 0.18)]
    x = sum(a * (bright if r > 1 else 1) * np.sin(2 * np.pi * f * r * t) * np.exp(-t / (dur * d / 3))
            for r, a, d in parts)
    return x * perc(dur, attack=0.004, decay=dur / 3) * level


def gear_tick(freq=3200, dur=0.025, seed=0, level=1.0):
    """Small metallic clockwork tick: a ringing partial pair + a noise snap."""
    t = tvec(dur)
    ring = (np.sin(2 * np.pi * freq * t) + 0.5 * np.sin(2 * np.pi * freq * 1.47 * t)) * np.exp(-t / 0.005)
    snap = bandpass(noise(dur, "white", seed=seed), 1500, 5000) * np.exp(-t / 0.002)
    return (0.6 * ring + 0.5 * snap) * perc(dur, attack=0.002, decay=dur / 3) * level


def finish(x, level, amount=0.18, tail=0.3, cutoff=8000):
    """Shared chain: 60 Hz HP, gentle LP, the one room (size 0.5), A-weighted level."""
    x = lowpass(highpass(x, 60), cutoff)
    x = fade(x, 0.002, 0.01)
    x = room(x, amount=amount, size=0.5, tail=tail)
    return normalize_a(x, level)


# ----------------------------------------------------------------------------- sounds

def make_run():
    # Ferrous's forge: a whirr spinning up (ticking ratchet, rising hum) then a 'clunk-click'
    d = 0.42
    hum = osc("tri", glide(note("D3"), note("A3"), d, curve=0.7), d)
    hum = lowpass(hum, 900) * env_points(d, [(0, 0), (0.15, 0.5), (0.8, 0.6), (1, 0)]) * 0.5
    air = bandpass(noise(d, "pink", seed=3), 400, 2500) * env_points(d, [(0, 0), (0.3, 0.3), (0.85, 0.35), (1, 0)])
    ticks = []
    times = []
    t, gap, i = 0.02, 0.055, 0
    while t < d - 0.03:
        ticks.append(gear_tick(2600 + 150 * (i % 3), seed=10 + i, level=0.35 + 0.4 * t / d))
        times.append(t)
        t += gap
        gap *= 0.86
        i += 1
    clunk = kalimba("A3", 0.18, level=0.6, bright=0.2)
    click = gear_tick(3000, 0.03, seed=99, level=1.0)
    x = mix(hum, air * 0.6, *ticks, clunk, click, at=[0, 0, *times, d - 0.01, d - 0.01])
    return finish(x, -18, amount=0.18, tail=0.15, cutoff=7000)


def make_success():
    # happy rising kalimba arpeggio D5 F#5 A5 D6, last note doubled with a bell
    notes = ["D5", "F#5", "A5", "D6"]
    step = 0.09
    parts = [kalimba(n, 0.55 if i < 3 else 1.1, level=0.7 + 0.1 * i, bright=0.6) for i, n in enumerate(notes)]
    top = bell("D6", 1.0, level=0.35, bright=0.4)
    sparkle = bell("A6", 0.6, level=0.12, bright=0.2)
    x = mix(*parts, top, sparkle, at=[i * step for i in range(4)] + [3 * step, 3 * step + 0.04])
    return finish(x, -15, amount=0.22, tail=0.5)


def make_error():
    # gentle two-note low "bonk-bonk": soft wooden marimba-ish A3 then F#3, tiny pitch drop
    def bonk(name, dur, level):
        f = note(name)
        fc = f * glide(1.03, 1.0, 0.015)
        fc = np.concatenate([fc, np.full(n_of(dur) - len(fc), f)])
        t = tvec(dur)
        # body + 2nd/3rd harmonics put energy at 200-700 Hz so it reads over the music pad
        body = (osc("sine", fc, dur) + 0.4 * osc("sine", 2 * fc, dur) * np.exp(-t / 0.12)
                + 0.2 * osc("sine", 3 * fc, dur) * np.exp(-t / 0.06))
        wood = np.sin(2 * np.pi * 4 * f * t) * np.exp(-t / 0.02) * 0.6
        return (body + wood) * perc(dur, attack=0.004, decay=0.07) * level
    x = mix(bonk("A3", 0.3, 0.9), bonk("F#3", 0.42, 1.0), at=[0, 0.16])
    return finish(x, -19.5, amount=0.18, tail=0.25, cutoff=5000)


def make_fail():
    # soft descending pluck A4 F#4 E4 -> D4, landing on home (D) so it feels "try again"
    notes = ["A4", "F#4", "E4", "D4"]
    step = 0.12
    parts = [kalimba(n, 0.5 if i < 3 else 0.9, level=0.85, bright=0.3) for i, n in enumerate(notes)]
    x = mix(*parts, at=[i * step for i in range(4)])
    return finish(x, -18.5, amount=0.2, tail=0.4, cutoff=5000)


def make_hint():
    # light sparkle: quick high bell twinkles A6 D7 B6 F#7 with a soft airy shimmer
    notes = ["A6", "D7", "B6", "F#7"]
    times = [0.0, 0.05, 0.11, 0.16]
    parts = [bell(n, 0.45, level=lv, bright=0.08) for n, lv in zip(notes, [0.7, 0.9, 0.6, 0.45])]
    air = bandpass(noise(0.4, "white", seed=7), 4000, 7000) * env_points(0.4, [(0, 0), (0.2, 1), (1, 0)]) * 0.04
    x = mix(*parts, air, at=times + [0.0])
    return finish(x, -18, amount=0.25, tail=0.4, cutoff=7000)


def make_upgrade():
    # clockwork winding up (accelerating ticks + rising whirr), resolving into a D chime
    d = 0.7
    hum = osc("tri", glide(note("D3"), note("D4"), d, curve=1.5), d)
    hum = lowpass(hum, 1200) * env_points(d, [(0, 0), (0.2, 0.4), (0.9, 0.6), (1, 0)]) * 0.4
    ticks, times = [], []
    t, gap, i = 0.0, 0.08, 0
    while t < d - 0.02:
        ticks.append(gear_tick(2400 + 120 * (i % 4), seed=40 + i, level=0.3 + 0.5 * t / d))
        times.append(t)
        t += gap
        gap = max(0.022, gap * 0.85)
        i += 1
    chime_at = d
    chord = [bell("D5", 0.9, 0.55, 0.5), bell("A5", 0.9, 0.45, 0.4), bell("D6", 0.9, 0.5, 0.5),
             kalimba("F#6", 0.6, 0.25, 0.3)]
    click = gear_tick(3000, 0.03, seed=77, level=0.9)
    x = mix(hum, *ticks, click, *chord,
            at=[0, *times, chime_at - 0.01, chime_at, chime_at + 0.02, chime_at + 0.04, chime_at + 0.08])
    return finish(x, -15, amount=0.22, tail=0.45, cutoff=7000)


def make_beacon():
    # warm swelling D chord (D3 A3 D4 F#4 A4) of soft detuned triangles, a bell at the crest
    d = 2.1
    pad = np.zeros(n_of(d))
    for i, (n, a) in enumerate([("D3", 0.6), ("A3", 0.5), ("D4", 0.5), ("F#4", 0.4), ("A4", 0.3)]):
        for det in (-0.004, 0.004):
            pad += a * osc("tri", note(n) * (1 + det), d, phase=0.37 * i + det * 50)
    vib = 1 + 0.06 * np.sin(2 * np.pi * 4.5 * tvec(d))
    pad = lowpass(pad * vib, 1600) * env_points(d, [(0, 0), (0.35, 1.0), (0.55, 0.85), (1, 0)]) * 0.3
    crest = 0.7
    bells = [bell("D5", 1.4, 0.6), bell("A5", 1.3, 0.4), kalimba("F#5", 1.0, 0.35, 0.4),
             bell("D6", 1.2, 0.3, 0.3)]
    x = mix(pad, *bells, at=[0, crest, crest + 0.06, crest + 0.12, crest + 0.2])
    return finish(x, -14, amount=0.28, tail=0.4)


def make_sail():
    # sail flap (fluttering canvas noise bursts) over a soft rising/falling water swell
    d = 1.4
    t = tvec(d)
    flutter = 0.15 + 0.85 * np.sin(2 * np.pi * (18 + 6 * t) * t) ** 2
    canvas = bandpass(noise(d, "pink", seed=21), 250, 2200) * flutter
    flap_env = env_points(d, [(0, 0), (0.02, 1.0), (0.12, 0.35), (0.18, 0.8), (0.3, 0.25), (0.55, 0.0), (1, 0)])
    thump = lowpass(noise(0.08, "brown", seed=22), 400) * perc(0.08, 0.01) * 0.8
    water = lowpass(noise(d, "pink", seed=23), 1200)
    water = highpass(water, 120) * env_points(d, [(0, 0), (0.25, 0.3), (0.6, 0.6), (1, 0)])
    x = mix(canvas * flap_env, thump, thump * 0.6, water * 1.2, at=[0, 0.0, 0.25, 0])
    return finish(x, -18, amount=0.18, tail=0.2, cutoff=4500)


def make_gate():
    # wooden creak (stick-slip pulse train through wood resonances) + a soft low thunk
    d = 0.65
    f = glide(95, 150, d, curve=0.8) * (1 + 0.06 * np.sin(2 * np.pi * 7 * tvec(d)))
    pulses = osc("saw", f, d) * 0.5 + 0.5 * osc("square", f, d, duty=0.15)
    # wood resonances tuned to the key: D5, F#6, E7 (~600/1400/2600 Hz)
    creak = formants(pulses, [note("D5"), note("F#6"), note("E7")], q=10, gains=[1.0, 0.7, 0.35])
    creak = lowpass(creak, 4500, order=4)
    creak *= env_points(d, [(0, 0), (0.1, 0.6), (0.5, 1.0), (0.85, 0.7), (1, 0)]) * 2.2
    fth = glide(note("A2"), note("D2"), 0.4, curve=0.5)
    thunk = (osc("sine", fth, 0.4) + 0.5 * osc("sine", 2 * fth, 0.4)) * perc(0.4, 0.003, 0.07) * 0.35
    knock = bandpass(noise(0.4, "pink", seed=31), 200, 1500) * perc(0.4, 0.002, 0.02) * 0.5
    x = mix(creak, thunk + knock, at=[0, d - 0.05])
    return finish(x, -19.5, amount=0.2, tail=0.3, cutoff=6000)


def make_item():
    # "you got an item!": accent at t=0 (bright D6 kalimba + D5 bell + A6/D7 sparkle),
    # a quick rising run D5 E5 F#5 A5 B5, then a held D major chord (D4 A4 D5 F#5 A5,
    # soft triangle pad + rolled bells) with a D7 bell on top. Sibling of success/upgrade.
    accent = [kalimba("D6", 0.6, 0.9, 0.7), bell("D5", 0.7, 0.5, 0.4),
              bell("A6", 0.4, 0.18, 0.1), bell("D7", 0.35, 0.12, 0.08)]
    air = bandpass(noise(0.35, "white", seed=55), 4000, 7000) * env_points(0.35, [(0, 0), (0.03, 1), (1, 0)]) * 0.04
    run_notes = ["D5", "E5", "F#5", "A5", "B5"]
    run_at = [0.24 + 0.065 * i for i in range(len(run_notes))]
    run = [kalimba(n, 0.35, 0.45 + 0.08 * i, 0.5) for i, n in enumerate(run_notes)]
    c = run_at[-1] + 0.09  # resolution
    d = 1.1
    pad = np.zeros(n_of(d))
    for i, (n, a) in enumerate([("D4", 0.6), ("A4", 0.45), ("D5", 0.45), ("F#5", 0.35), ("A5", 0.25)]):
        for det in (-0.003, 0.003):
            pad += a * osc("tri", note(n) * (1 + det), d, phase=0.29 * i + det * 40)
    pad = lowpass(pad, 1800) * env_points(d, [(0, 0), (0.04, 1.0), (0.35, 0.7), (1, 0)]) * 0.16
    chord = [bell("D5", 1.1, 0.55, 0.5), kalimba("F#5", 0.95, 0.45, 0.5), bell("A5", 1.05, 0.4, 0.4),
             bell("D6", 1.05, 0.45, 0.5), bell("D7", 0.85, 0.16, 0.1)]
    chord_at = [c, c + 0.02, c + 0.04, c + 0.06, c + 0.12]
    x = mix(*accent, air, *run, pad, *chord,
            at=[0, 0, 0.015, 0.03, 0, *run_at, c, *chord_at])
    return finish(x, -14, amount=0.24, tail=0.35, cutoff=7500)


def make_static():
    # The Static (antagonist): a swelling burst of crackly filtered static, a falling
    # "tuning-the-radio" whistle, and a low D3 + G#3 tritone underneath (the one deliberate
    # out-of-key exception, see SOUND.md). Spooky-cozy, not a horror stinger.
    d = 1.15
    t = tvec(d)
    r = rng(66)
    hiss = bandpass(noise(d, "white", seed=61), 800, 4500)
    # crackle: sparse random spikes, smoothed so each is a soft 'tk' rather than a click
    spikes = (r.random(n_of(d)) < 0.0025) * r.uniform(0.3, 1.0, n_of(d)) * r.choice([-1, 1], n_of(d))
    crackle = bandpass(spikes, 600, 5000)
    flick = 0.55 + 0.45 * lowpass(r.standard_normal(n_of(d)), 25) / 0.15  # wavering signal strength
    flick = np.clip(flick, 0.1, 1.0)
    swell = env_points(d, [(0, 0), (0.45, 1.0), (0.7, 0.6), (1, 0)])
    static = lowpass((0.35 * hiss * flick + 1.2 * crackle) * swell, 6000, order=4)
    # falling tuning sweep: a thin whistle 2200 -> 400 Hz with a little wobble, plus its noise band
    sw = glide(2200, 400, d, curve=0.8) * (1 + 0.01 * np.sin(2 * np.pi * 6 * t))
    whistle = osc("sine", sw, d) * env_points(d, [(0, 0), (0.15, 0.5), (0.6, 0.6), (1, 0)]) * 0.12
    # low unsettling dyad D3 + G#3, soft triangles with a slow uneasy tremolo
    dy = (osc("tri", note("D3"), d) + 0.8 * osc("tri", note("G#3"), d, phase=0.3))
    dy = lowpass(dy, 900) * (0.8 + 0.2 * np.sin(2 * np.pi * 3.3 * t))
    dy *= env_points(d, [(0, 0), (0.3, 0.7), (0.65, 1.0), (1, 0)]) * 0.12
    x = static + whistle + dy
    return finish(x, -18, amount=0.22, tail=0.3, cutoff=6500)


for _name, _fn in [("sfx_run", make_run), ("sfx_success", make_success), ("sfx_error", make_error),
                   ("sfx_fail", make_fail), ("sfx_hint", make_hint), ("sfx_upgrade", make_upgrade),
                   ("sfx_beacon", make_beacon), ("sfx_sail", make_sail), ("sfx_gate", make_gate),
                   ("sfx_item", make_item),
                   ("sfx_static", make_static)]:
    save(_name, _fn())
