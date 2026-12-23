"""Собирает assets/haul/*.wav: как хлам скребёт, катится и падает на полосе. Откуда записи, написано в assets/haul/ЛИЦЕНЗИИ.txt.

    python tools/haul/haul.py ПАПКА

В папке лежит распакованный пакет Ubuntu 24.04 minetest-data (dpkg-deb -x пакет ПАПКА). Нужны numpy, scipy и ffmpeg.
Скрежет — много коротких кусочков записи внахлёст, поэтому он не повторяется на слух и сходится в петлю без щелчка.
"""
import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy import signal

RATE = 32000
HERE = Path(__file__).resolve().parents[2] / "assets" / "haul"
SRC = Path(sys.argv[1]) / "usr/share/games/minetest/games/minetest_game/mods/default/sounds"
dice = np.random.default_rng(41)


def read(name):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", SRC / f"default_{name}.ogg", "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    x = np.frombuffer(raw, "<f4").astype(float)
    return x / (np.abs(x).max() + 1e-9)


def cut(x, low=None, high=None):
    if low:
        x = signal.sosfilt(signal.butter(2, low, "high", fs=RATE, output="sos"), x)
    if high:
        x = signal.sosfilt(signal.butter(2, high, "low", fs=RATE, output="sos"), x)
    return x


def bend(x, k):
    return np.interp(np.arange(0, len(x) - 1, k), np.arange(len(x)), x)


def rms(x):
    return np.sqrt((x**2).mean()) + 1e-9


def grind(sources, secs, grain, per, pitch, pulse=None):
    """Петля: per кусочков в секунду длиной grain из записей. pulse(t) — громкость по кругу, с целым числом волн."""
    n = int(secs * RATE)
    out = np.zeros(n)
    m = int(grain * RATE)
    count = int(per * secs)
    for i in range(count):
        s = sources[dice.integers(len(sources))]
        s = bend(s, dice.uniform(*pitch))
        loud = np.convolve(np.abs(s), np.ones(400) / 400, "same")
        # Кусочек берём там, где в записи что-то есть.
        ok = np.nonzero(loud > loud.max() * 0.25)[0]
        a = int(np.clip(dice.choice(ok) - m // 2, 0, max(0, len(s) - m)))
        g = s[a : a + m]
        g = g / rms(g) * np.hanning(len(g)) * dice.uniform(0.5, 1.0)
        at = int((i + dice.uniform(0, 1)) / count * n)
        np.add.at(out, (at + np.arange(len(g))) % n, g)
    if pulse:
        out *= pulse(np.arange(n) / n)
    return out


def ring(freqs, falls, gains, secs, hit):
    """Гулкое тело: удар hit через несколько узких полос."""
    x = np.concatenate([hit, np.zeros(int(secs * RATE))])
    out = np.zeros(len(x))
    for f, fall, g in zip(freqs, falls, gains):
        r = np.exp(-1 / (fall * RATE))
        w = 2 * np.pi * f / RATE
        out += signal.lfilter([1 - r], [1, -2 * r * np.cos(w), r * r], x) * g
    return out


def mix(*parts):
    out = np.zeros(max(len(x) + int(late * RATE) for x, _, late in parts))
    for x, gain, late in parts:
        i = int(late * RATE)
        out[i : i + len(x)] += x / np.abs(x).max() * gain
    return out


def ulaw(x):
    x = np.clip(x, -1, 1) * 8031
    s = (x < 0).astype(int)
    v = np.minimum(np.abs(x) + 33, 8191).astype(int)
    e = np.clip(np.floor(np.log2(v)).astype(int) - 5, 0, 7)
    m = (v >> (e + 1)) & 15
    return (~((s << 7) | (e << 4) | m) & 255).astype(np.uint8)


def save(name, x, peak=0.9):
    # Половина частоты: выше восьми килогерц у скрежета только шипение.
    half = signal.resample_poly(np.concatenate([x, x, x]) if name.endswith("loop") else x, 1, 2)
    if name.endswith("loop"):
        n = len(half) // 3
        half = half[n : 2 * n]
    half = half / np.abs(half).max() * peak
    data = ulaw(half).tobytes()
    head = b"RIFF" + (50 + len(data)).to_bytes(4, "little") + b"WAVEfmt " + (18).to_bytes(4, "little")
    head += (7).to_bytes(2, "little") + (1).to_bytes(2, "little") + (RATE // 2).to_bytes(4, "little") * 2
    head += (1).to_bytes(2, "little") + (8).to_bytes(2, "little") + b"\0\0"
    head += b"fact" + (4).to_bytes(4, "little") + len(data).to_bytes(4, "little") + b"data" + len(data).to_bytes(4, "little")
    (HERE / f"{name}.wav").write_bytes(head + data)
    print(name, len(data), "байт", round(len(half) / (RATE / 2), 2), "с")


HERE.mkdir(parents=True, exist_ok=True)
gravel = [read(f"gravel_dig.{i}") for i in (1, 2)] + [read(f"gravel_dug.{i}") for i in (1, 2, 3)]
sand = [read(f"sand_footstep.{i}") for i in (1, 2, 3)]
metal = [read(f"dug_metal.{i}") for i in (1, 2)]
plate = [read(f"place_node_metal.{i}") for i in (1, 2)]
step = [read(f"metal_footstep.{i}") for i in (1, 2, 3)]
wood = [read(f"dig_choppy.{i}") for i in (1, 2, 3)]
twigs = [read("dig_snappy")]


def pulls(n, deep):
    """Рывки: n за петлю."""
    return lambda t: 1 - deep * (0.5 + 0.5 * np.cos(2 * np.pi * n * t)) ** 2


def layers(*all):
    return sum(x / rms(x) * g for x, g in all)


# Железо по бетону: щебень снизу, железо сверху, без звона.
save("scrape_loop", layers((cut(grind(gravel, 1.8, 0.09, 70, (0.55, 0.8)), 90, 3000), 1.0), (cut(grind(metal + step, 1.8, 0.10, 45, (0.5, 0.75)), 250, 3600), 0.8)) * pulls(3, 0.55)(np.linspace(0, 1, int(1.8 * RATE), endpoint=False)))
# Бочка: камешки под боком и гулкое нутро, два толчка на оборот от зигов.
roll = grind(gravel, 1.6, 0.06, 45, (0.6, 0.9), pulls(2, 0.5))
save("drum_loop", layers((cut(roll, 120, 2600), 0.7), (ring((92, 171, 263, 388), (0.05, 0.04, 0.03, 0.02), (1.0, 0.8, 0.5, 0.35), 0, np.concatenate([roll, roll]))[len(roll) :], 1.0)))
save("timber_loop", layers((cut(grind(wood, 1.6, 0.08, 34, (0.5, 0.75)), 80, 2600), 0.8), (cut(grind(gravel + sand, 1.6, 0.09, 50, (0.6, 0.85)), 120, 2400), 1.0)) * pulls(3, 0.45)(np.linspace(0, 1, int(1.6 * RATE), endpoint=False)))
save("tin_loop", layers((cut(grind(plate + metal, 1.6, 0.13, 46, (0.7, 1.15)), 300, 5200), 1.0), (cut(grind(gravel, 1.6, 0.07, 55, (0.8, 1.1)), 300, 4000), 0.6)) * pulls(4, 0.6)(np.linspace(0, 1, int(1.6 * RATE), endpoint=False)))
save("leaves_loop", layers((cut(grind(twigs, 1.8, 0.16, 26, (0.75, 1.15)), 200, 6500), 1.0), (cut(grind(sand, 1.8, 0.12, 30, (0.6, 0.9)), 150, 3000), 0.6)) * pulls(3, 0.5)(np.linspace(0, 1, int(1.8 * RATE), endpoint=False)))
save("soft_loop", layers((cut(grind(sand, 1.4, 0.10, 36, (0.55, 0.8)), 80, 1800), 1.0), (cut(grind(gravel, 1.4, 0.07, 26, (0.6, 0.8)), 150, 1800), 0.4)) * pulls(3, 0.5)(np.linspace(0, 1, int(1.4 * RATE), endpoint=False)))

# Легла на землю. Низ удара — тот же дуб или железо, замедленные вдвое.
for i in (0, 1):
    k = 1 + 0.12 * i
    low = lambda x, f, k=k: cut(bend(x, 0.5 * k), 50, f)
    save(f"scrape{i}", mix((low(metal[i], 1500), 1.0, 0), (cut(gravel[i], 100, 3000), 0.5, 0.03), (low(plate[i], 2200), 0.35, 0.09))[: int(0.8 * RATE)])
    save(f"drum{i}", mix((ring((88 * k, 167 * k, 251 * k, 402 * k), (0.16, 0.11, 0.08, 0.05), (1.0, 0.8, 0.5, 0.3), 0.5, wood[i][:3000]), 1.0, 0), (low(plate[i], 1800), 0.4, 0.0), (cut(gravel[i], 120, 2500), 0.25, 0.05))[: int(0.9 * RATE)])
    save(f"timber{i}", mix((low(wood[i], 1600), 1.0, 0), (low(wood[2], 2200), 0.5, 0.11), (cut(sand[i], 100, 2500), 0.3, 0.05))[: int(0.7 * RATE)])
    save(f"tin{i}", mix((bend(plate[i], 0.62 * k), 1.0, 0), (bend(metal[i], 0.7), 0.6, 0.08), (bend(plate[1 - i], 0.8), 0.35, 0.21))[: int(0.9 * RATE)])
    save(f"leaves{i}", mix((cut(bend(twigs[0], 0.8 * k), 150, 6000), 1.0, 0), (low(wood[i], 900), 0.45, 0.02))[: int(0.6 * RATE)])
    save(f"soft{i}", mix((low(wood[i], 420), 1.0, 0), (cut(sand[i], 100, 1600), 0.45, 0.01))[: int(0.5 * RATE)])
