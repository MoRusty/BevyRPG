"""Makes every sound in assets/sounds out of noise and sine waves. Run from the
project folder with any Python that has numpy, such as Blender's own.
"""
import wave

import numpy as np

RATE = 44100
random = np.random.default_rng(9)


def clock(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def noise(seconds):
    return random.standard_normal(int(seconds * RATE))


def band(sound, low, high, soft=0.35):
    """Keeps what lies between two pitches, with soft shoulders in octaves."""
    pitch = np.maximum(np.fft.rfftfreq(len(sound), 1 / RATE), 1.0)
    keep = 1 / (1 + (low / pitch) ** (2 / soft)) / (1 + (pitch / high) ** (2 / soft))
    return np.fft.irfft(np.fft.rfft(sound) * keep, len(sound))


def level(sound):
    return sound / max(np.abs(sound).max(), 1e-9)


def sweep(seconds, start, end, bend=1.0):
    t = clock(seconds) / seconds
    pitch = start * (end / start) ** (t ** bend)
    return np.sin(2 * np.pi * np.cumsum(pitch) / RATE)


def bump(seconds, peak, sharp=2.0):
    """Swells to a peak at a share of the time, then dies away."""
    t = clock(seconds) / seconds
    return np.where(t < peak, t / peak, (1 - t) / (1 - peak)).clip(0) ** sharp


def fall(seconds, rate):
    return np.exp(-clock(seconds) * rate)


def ring(seconds, base, ratios, rate, wobble=0.004):
    """Struck metal: partials that don't line up, the high ones dying first."""
    t = clock(seconds)
    total = np.zeros_like(t)
    for i, ratio in enumerate(ratios):
        pitch = base * ratio * (1 + random.uniform(-wobble, wobble))
        beat = 1 + 0.3 * np.sin(2 * np.pi * random.uniform(3, 9) * t)
        total += np.sin(2 * np.pi * pitch * t + random.uniform(0, 6)) * np.exp(-t * rate * (1 + 0.45 * i)) * beat / (1 + 0.5 * i)
    return level(total)


def mix(*layers):
    """Layers of (seconds in, loudness, sound)."""
    out = np.zeros(max(int(at * RATE) + len(sound) for at, _, sound in layers))
    for at, loud, sound in layers:
        start = int(at * RATE)
        out[start:start + len(sound)] += loud * sound
    return out


def echo(sound, seconds, wet, dark=3500):
    """The air around it: a tail of dying noise."""
    tail = band(noise(seconds), 120, dark) * fall(seconds, 5 / seconds)
    size = len(sound) + len(tail)
    air = np.fft.irfft(np.fft.rfft(sound, size) * np.fft.rfft(tail, size), size)
    return np.pad(sound, (0, len(tail))) + wet * level(air) * np.abs(sound).max()


def save(name, sound, loud=0.85):
    # Gentle saturation holds the peaks down and thickens what is below them.
    sound = level(np.tanh(level(sound) * 1.6)) * loud
    fade = min(len(sound), 400)
    sound[-fade:] *= np.linspace(1, 0, fade)
    with wave.open(f"assets/sounds/{name}.wav", "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes((sound * 32767).astype("<i2").tobytes())


STEEL = [1, 1.51, 2.27, 2.96, 4.13, 5.31, 6.79]
for take in range(3):
    lift = 1 + 0.09 * (take - 1)
    air = level(band(noise(0.30), 700 * lift, 4200 * lift)) * bump(0.30, 0.42, 2.4)
    save(f"swing_{take}", mix((0, 1, air), (0.05, 0.25, ring(0.25, 3100 * lift, STEEL[:3], 16) * bump(0.25, 0.3))), 0.5)
    big = level(band(noise(0.46), 220 * lift, 1900 * lift)) * bump(0.46, 0.5, 2.2)
    save(f"heavy_swing_{take}", mix((0, 1, big), (0.06, 0.4, sweep(0.4, 190 * lift, 70) * bump(0.4, 0.4))), 0.7)

    slap = level(band(noise(0.09), 900, 7000)) * fall(0.09, 60)
    wet = level(band(noise(0.22), 250 * lift, 1500)) * fall(0.22, 20)
    save(f"hit_{take}", mix((0, 0.8, slap), (0.004, 0.8, wet), (0, 1.0, sweep(0.2, 170 * lift, 55, 0.5) * fall(0.2, 16))), 0.75)
    crack = level(band(noise(0.14), 500, 6000)) * fall(0.14, 38)
    crush = level(band(noise(0.5), 90, 900 * lift)) * fall(0.5, 9)
    save(f"heavy_hit_{take}", echo(mix((0, 0.9, crack), (0.006, 0.8, crush),
                                       (0, 1.5, sweep(0.55, 130 * lift, 32, 0.45) * fall(0.55, 6))), 0.5, 0.25), 0.95)
    tick = level(band(noise(0.03), 2500, 12000)) * fall(0.03, 150)
    save(f"parry_{take}", echo(mix((0, 0.9, tick), (0, 1, ring(1.1, 1180 * lift, STEEL, 4.5)),
                                   (0, 0.6, sweep(0.12, 260, 90, 0.5) * fall(0.12, 25))), 0.9, 0.3, 6000), 0.8)

    # Qi let go: a tearing rush over a falling tone.
    rush = level(band(noise(0.8), 350 * lift, 5200)) * bump(0.8, 0.09, 1.6)
    hum = (sweep(0.8, 720 * lift, 150, 0.6) + 0.5 * sweep(0.8, 1086 * lift, 226, 0.6)) * bump(0.8, 0.06, 1.8)
    save(f"wave_{take}", echo(mix((0, 1, rush), (0, 0.45, hum)), 0.7, 0.35), 0.75)
    # A sword of qi leaving: a short bright whistle.
    dart = level(sweep(0.34, 1500 * lift, 3400 * lift, 0.5) + 0.7 * sweep(0.34, 2250 * lift, 5000 * lift, 0.5)) * bump(0.34, 0.12, 2)
    save(f"launch_{take}", echo(mix((0, 0.5, dart), (0, 0.9, level(band(noise(0.34), 1800, 9000)) * bump(0.34, 0.15, 2.4))), 0.4, 0.3, 7000), 0.5)

t = clock(1.25)
chord = sum(np.sin(2 * np.pi * p * t * (1 + 0.10 * t)) for p in (146.8, 220, 293.7, 440, 587.3)) * (t / 1.25) ** 1.7
chime = ring(1.4, 1760, [1, 1.5, 2.0, 3.01, 4.02], 3.2)
save("charge", echo(mix((0, 1, level(chord) * np.minimum(1, (1.25 - t) * 14)), (0, 0.5, level(band(noise(1.25), 300, 3000)) * (t / 1.25) ** 2.4),
                        (0, 0.28, chime)), 1.0, 0.4), 0.6)
boom = mix((0, 1.6, sweep(1.8, 95, 24, 0.4) * fall(1.8, 2.6)), (0, 0.9, level(band(noise(0.25), 400, 8000)) * fall(0.25, 26)),
           (0.01, 1.0, level(band(noise(1.8), 50, 700)) * fall(1.8, 3.2)))
for at in np.cumsum(random.uniform(0.03, 0.11, 14)) + 0.12:
    # Stones coming down.
    boom = mix((0, 1, boom), (at, 0.22 * (1 - at / 1.8), level(band(noise(0.08), random.uniform(500, 1500), 4500)) * fall(0.08, 55)))
save("boom", echo(boom, 1.6, 0.45, 1800), 1.0)
save("break", echo(mix((0, 1.0, ring(1.5, 640, [1, 1.41, 2.09, 2.83, 3.77, 5.1, 7.3], 3.0)), (0, 1.0, level(band(noise(0.2), 1500, 11000)) * fall(0.2, 24)),
                       (0, 1.4, sweep(0.9, 150, 38, 0.4) * fall(0.9, 5))), 1.2, 0.4), 0.95)
save("execute", echo(mix((0, 0.8, ring(1.2, 2090, STEEL[:5], 3.4)), (0, 1.2, sweep(1.1, 110, 28, 0.4) * fall(1.1, 4)),
                         (0, 0.9, level(band(noise(0.5), 180, 2600)) * fall(0.5, 9))), 1.5, 0.5), 1.0)
glass = mix(*[(0.045 * i, 0.8 - 0.1 * i, ring(1.0, p, [1, 2.0, 3.0], 5)) for i, p in enumerate((1174.7, 1480, 1760, 2349.3))])
save("slip", echo(mix((0, 0.5, glass), (0, 0.8, sweep(0.7, 420, 90, 0.7) * bump(0.7, 0.1, 1.5))), 1.0, 0.45, 6000), 0.65)
# Wind through grass, made to loop: the end is folded over the start.
wind = level(band(noise(9), 110, 750, 0.8) * (1 + 0.55 * np.sin(2 * np.pi * clock(9) / 4.5)))
over = RATE
wind[:over] = wind[:over] * np.linspace(0, 1, over) ** 0.5 + wind[-over:] * np.linspace(1, 0, over) ** 0.5
save("wind", np.pad(wind[:-over], (0, 0)), 0.5)
