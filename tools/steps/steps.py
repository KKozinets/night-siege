"""Собирает assets/steps/*.wav из настоящих записей шагов. Откуда записи и на каких условиях, написано в assets/steps/ЛИЦЕНЗИИ.txt.

    python tools/steps/steps.py ПАПКА

В папке лежат распакованные пакеты Ubuntu 24.04 cdogs-sdl-data, crossfire-client и minetest-data (dpkg-deb -x пакет ПАПКА).
Нужны numpy, scipy и ffmpeg.
"""
import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy import signal

RATE = 32000
HERE = Path(__file__).resolve().parents[2] / "assets" / "steps"
SRC = Path(sys.argv[1])
CDOGS = SRC / "usr/share/games/cdogs-sdl/sounds/footsteps"
CROSS = SRC / "usr/share/games/crossfire-client/sounds"
MINE = SRC / "usr/share/games/minetest/games/minetest_game/mods/default/sounds"
dice = np.random.default_rng(7)


def read(path):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, "<f4").astype(float)


def cut(x, low=None, high=None):
    """Оставить полосу от low до high герц."""
    x = np.concatenate([x, np.zeros(1600)])
    if low:
        x = signal.sosfilt(signal.butter(3, low, "high", fs=RATE, output="sos"), x)
    if high:
        x = signal.sosfilt(signal.butter(2, high, "low", fs=RATE, output="sos"), x)
    return x


def level(x):
    """Громкость по самым громким 60 мс."""
    n = int(0.06 * RATE)
    return np.sqrt(np.convolve(x**2, np.ones(n) / n).max()) + 1e-9


def trim(x):
    """Начать с первого касания."""
    on = np.argmax(np.abs(x) > np.abs(x).max() * 0.06)
    return x[max(0, on - 64) :]


def soften(x, rise, over):
    """Пятка касается мягко: нарастание за rise секунд, а всё, что громче доли over от пика, прижато к перекату."""
    n = int(0.004 * RATE)
    env = np.sqrt(np.convolve(x**2, np.hanning(n) / np.hanning(n).sum(), "same")) + 1e-9
    x = x * np.minimum(1, (over * env.max() / env) ** 0.3)
    k = int(rise * RATE)
    x[:k] *= 0.5 - 0.5 * np.cos(np.linspace(0, np.pi, k))
    return x


def bend(x, k):
    """Чуть другая нога: быстрее или медленнее в k раз."""
    return np.interp(np.arange(0, len(x) - 1, k), np.arange(len(x)), x)


def mix(*parts):
    """Слои (звук, громкость, опоздание в секундах)."""
    out = np.zeros(max(len(x) + int(late * RATE) for x, _, late in parts))
    for x, gain, late in parts:
        i = int(late * RATE)
        out[i : i + len(x)] += x / level(x) * gain
    return out


def done(x, secs):
    x = trim(x)[: int(secs * RATE)]
    x[-int(0.05 * RATE) :] *= np.linspace(1, 0, min(len(x), int(0.05 * RATE))) ** 2
    return x


def ulaw(x):
    """G.711: восемь бит на отсчёт, файл вдвое меньше."""
    v = np.clip(x * 32767, -32635, 32635).astype(int)
    m = np.abs(v) + 132
    e = np.floor(np.log2(m)).astype(int) - 7
    return (~(np.where(v < 0, 128, 0) | e << 4 | (m >> (e + 3) & 15)) & 255).astype("u1").tobytes()


def save(name, takes):
    # Громкость у шагов одна, остаток разницы между ними живой: не больше полутора децибел.
    takes = [x / level(x) * 10 ** (dice.uniform(-0.75, 0.75) / 20) for x in takes]
    top = max(np.abs(x).max() for x in takes)
    for i, x in enumerate(takes):
        b = ulaw(x / top * 0.95)
        head = b"RIFF" + (50 + len(b)).to_bytes(4, "little") + b"WAVEfmt " + (18).to_bytes(4, "little") + b"\x07\0\x01\0" + RATE.to_bytes(4, "little") * 2 + b"\x01\0\x08\0\0\0"
        (HERE / f"{name}{i}.wav").write_bytes(head + b"fact" + (4).to_bytes(4, "little") + len(b).to_bytes(4, "little") + b"data" + len(b).to_bytes(4, "little") + b)


pack = lambda where, mask: [read(f) for f in sorted(where.glob(mask))]
shoe = [trim(x) for x in pack(CROSS, "step_lth*.ogg")]
grit = pack(CDOGS / "gravel", "*.ogg")
metal = pack(MINE, "default_metal_footstep*.ogg")
sand = pack(MINE, "default_sand_footstep*.ogg")
leaf = pack(MINE, "default_dig_snappy.ogg")
TAKES = 6


def step(i, rise=0.004, over=0.45, high=4500, shelf=0.68):
    """Шаг в обуви: пятка, носок, шорох кожи. Низ убавлен: с ним пятка стучит, как кулак в дверь."""
    x = cut(shoe[i % len(shoe)], 150, high)
    x = x - shelf * cut(x[:-1600], None, 380)
    return bend(soften(x, rise, over), dice.uniform(0.92, 1.08))


HERE.mkdir(parents=True, exist_ok=True)
some = lambda pool, i: bend(pool[i * 3 % len(pool)], dice.uniform(0.93, 1.07))
save("hard", [done(mix((step(i), 1.0, 0), (cut(some(grit, i), 500, 5000), 0.24, 0.02)), 0.26) for i in range(TAKES)])
save("grass", [done(mix((soften(cut(some(sand, i), 220, 3200), 0.025, 0.5), 0.8, 0), (step(i, 0.02, 0.35, 1500), 0.7, 0), (soften(cut(some(leaf, i), 900, 7500), 0.02, 0.5), 0.35, 0.02)), 0.3) for i in range(TAKES)])
save("gravel", [done(mix((soften(cut(some(grit, i), 180, 7000), 0.012, 0.5), 1.0, 0.01), (step(i), 0.4, 0)), 0.28) for i in range(TAKES)])
# Доска под подошвой гудит вокруг пятисот герц и глотает верха.
hum = lambda x: x + 0.45 * signal.sosfilt(signal.butter(1, (430, 620), "band", fs=RATE, output="sos"), x)
save("wood", [done(hum(step(i, high=2400, shelf=0.75)), 0.28) for i in range(TAKES)])
save("metal", [done(mix((step(i, high=3000), 1.0, 0), (soften(cut(some(metal, i), 250, 2600), 0.008, 0.4), 0.55, 0)), 0.28) for i in range(TAKES)])
save("drag", [done(soften(cut(mix((some(sand, i), 1.0, 0), (step(i, 0.03, 0.35, 1800), 0.8, 0.05)), 150, 2600), 0.04, 0.6), 0.32) for i in range(TAKES)])
