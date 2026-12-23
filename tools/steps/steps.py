"""Собирает assets/steps/*.wav из настоящих записей в tools/steps/src.
Откуда записи и на каких условиях, написано в assets/steps/ЛИЦЕНЗИИ.txt.

    python tools/steps/steps.py

Нужны numpy, scipy и ffmpeg.
"""
import subprocess
from pathlib import Path

import numpy as np
from scipy import signal

RATE = 32000
HERE = Path(__file__).resolve().parents[2] / "assets" / "steps"
SRC = Path(__file__).resolve().parent / "src"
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
    """Громкость самого громкого места, 30 мс."""
    n = int(0.03 * RATE)
    return np.sqrt(np.convolve(x**2, np.ones(n) / n).max()) + 1e-9


def trim(x):
    """Начать с первого касания."""
    on = np.argmax(np.abs(x) > np.abs(x).max() * 0.06)
    return x[max(0, on - 64) :]


def touch(x, hold, tau):
    """Оставить само касание: через hold секунд звук быстро гаснет, а шорох и комната в записи уходят.
    Длинный шумный хвост за каждым шагом слышится как толпа, идущая в ногу."""
    t = np.arange(len(x)) / RATE
    x = x * np.where(t < hold, 1, np.exp(-(t - hold) / tau))
    n = int(0.006 * RATE)
    env = np.sqrt(np.convolve(x**2, np.ones(n) / n, "same")) + 1e-9
    x = x * np.minimum(1, (env / (0.35 * env.max())) ** 0.9)
    k = int(0.002 * RATE)
    x[:k] *= 0.5 - 0.5 * np.cos(np.linspace(0, np.pi, k))
    return x[: int((hold + tau * 5) * RATE)]


def bend(x, k):
    """Чуть другая нога: быстрее или медленнее в k раз."""
    return np.interp(np.arange(0, len(x) - 1, k), np.arange(len(x)), x)


def mix(*parts):
    """Слои (звук, сила от пика, опоздание в секундах)."""
    out = np.zeros(max(len(x) + int(late * RATE) for x, _, late in parts))
    for x, gain, late in parts:
        i = int(late * RATE)
        out[i : i + len(x)] += x / np.abs(x).max() * gain
    return out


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


def pool(mask):
    return [trim(read(f)) for f in sorted(SRC.glob(mask))]


shoe, grit, metal, sand, leaf = map(pool, ("step_cloth*", "gravel*", "default_metal*", "default_sand*", "default_dig_snappy*"))


def step(i, low=140, high=3500):
    """Лёгкая обувь: сухое касание пятки, за ним тихий носок. Этот шаг выбрал автор игры, остальные сделаны из него."""
    return bend(touch(cut(shoe[i % len(shoe)], low, high), 0.028, 0.03), 0.95 if i < len(shoe) else 1.05)


def under(layer, i, low, high, hold=0.03, tau=0.018):
    """Что хрустит или звенит под подошвой: так же коротко, как сам шаг."""
    return bend(touch(cut(layer[i * 3 % len(layer)], low, high), hold, tau), dice.uniform(0.93, 1.07))


HERE.mkdir(parents=True, exist_ok=True)
EIGHT = range(8)
# Доска под подошвой чуть гудит вокруг пятисот герц.
hum = lambda x: x + 0.8 * signal.sosfilt(signal.butter(1, (430, 620), "band", fs=RATE, output="sos"), x)
save("hard", [step(i) for i in EIGHT])
save("wood", [hum(step(i, 150, 2200)) for i in EIGHT])
save("grass", [mix((step(i, 150, 1100), 0.7, 0), (under(sand, i, 400, 3000, 0.045, 0.03), 0.35, 0.004), (under(leaf, i, 1200, 7000, 0.04, 0.025), 0.22, 0.02)) for i in EIGHT])
save("gravel", [mix((step(i, 150, 2500), 0.7, 0), (under(grit, i, 500, 6000, 0.05, 0.03), 0.5, 0.008)) for i in EIGHT])
save("metal", [mix((step(i, 150, 2500), 0.9, 0), (under(metal, i, 350, 2600, 0.02, 0.03), 0.35, 0)) for i in EIGHT])


def drag(i):
    """Зомби ног не поднимает: долгое ровное шарканье без удара, с шагом человека его не спутать."""
    x = cut(bend(sand[i % len(sand)], dice.uniform(0.62, 0.8)), 180, 1900)[: int(0.34 * RATE)]
    n = int(0.05 * RATE)
    env = np.sqrt(np.convolve(x**2, np.ones(n) / n, "same"))
    x = x / (env + 0.05 * env.max()) ** 0.8
    return x * np.sin(np.linspace(0, np.pi, len(x))) ** 0.7


save("drag", [drag(i) for i in range(6)])
