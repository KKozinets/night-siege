"""Нарезка записей: найти отдельные удары, срезать гул, выровнять громкость, склеить петлю."""
import glob, os
import numpy as np, soundfile as sf
from scipy import signal

R = 44100
GAP = 2048  # тишина между вариантами в одном файле: при сжатии звук чуть расплывается за свой край


def load(path):
    x, r = sf.read(path, always_2d=True, dtype='float32')
    x = x[:, np.argmax((x ** 2).sum(0))]  # один микрофон: сумма двух звенит
    if r != R:
        g = np.gcd(int(r), R)
        x = signal.resample_poly(x, R // g, r // g)
    return x.astype(np.float64)


def cutoff(x, hz, kind, order=4):
    return signal.sosfilt(signal.butter(order, hz, kind, fs=R, output='sos'), x) if hz else x


def env(x, ms=5):
    n = int(R * ms / 1000)
    k = max(len(x) // n, 1)
    x = np.pad(x, (0, max(0, k * n - len(x))))
    return np.sqrt((x[:k * n].reshape(k, n) ** 2).mean(1) + 1e-14), n


_ear = signal.butter(2, 150, 'high', fs=R, output='sos')


def loud(x, ms=50):
    """Самые громкие `ms` миллисекунд, низы слышны слабее."""
    y = signal.sosfilt(_ear, np.pad(x, (0, R // 10)))
    y = y + 0.6 * np.diff(y, prepend=0)
    n = int(R * ms / 1000)
    p = np.convolve(y ** 2, np.ones(n) / n, 'valid')
    return np.sqrt(p.max() + 1e-14)


def limit(x, top=0.93, back=0.06):
    """Пики выше `top` прижимаются заранее, без хруста."""
    n = 32
    peak = np.abs(np.pad(x, (0, -len(x) % n))).reshape(-1, n).max(1)
    need = np.minimum(1, top / np.maximum(peak, 1e-9))
    hold = np.lib.stride_tricks.sliding_window_view(np.pad(need, 2, mode='edge'), 5).min(1)
    k, g, out = np.exp(-n / (back * R)), 1.0, np.empty(len(hold))
    for i, h in enumerate(hold):
        g = h if h < g else h + (g - h) * k
        out[i] = g
    gain = np.interp(np.arange(len(x)), np.arange(len(out)) * n + n / 2, out)
    return np.clip(x * gain, -top, top)


def trim(x, down=45, pre=0.004):
    e, n = env(x, 4)
    on = np.where(e > e.max() * 10 ** (-down / 20))[0]
    a, b = max(0, on[0] * n - int(pre * R)), min(len(x), (on[-1] + 2) * n)
    return x[a:b]


def fade(x, a=0.002, b=0.03):
    x, a, b = x.copy(), int(a * R), min(int(b * R), len(x) // 2)
    x[:a] *= np.linspace(0, 1, a)
    x[len(x) - b:] *= np.cos(np.linspace(0, np.pi / 2, b)) ** 2
    return x


def hits(x, secs, gap=0.2, most=99, floor=0.12):
    """Отдельные удары в длинной записи. Берём те, у которых до удара тихо, а сила обычная для записи."""
    e, n = env(x, 5)
    s = np.convolve(e, np.ones(3) / 3, 'same')
    top = np.percentile(s, 99)
    peaks, _ = signal.find_peaks(s, height=top * floor, distance=int(gap * R / n))
    found = []
    for i, p in enumerate(peaks):
        a = p
        while a > 0 and p - a < 12 and s[a] > s[p] * 0.12:
            a -= 1
        nxt = peaks[i + 1] - 6 if i + 1 < len(peaks) else len(s)
        b = min(a + int(secs * R / n), nxt, len(s))
        if b - a < min(secs, 0.12) * R / n * 0.7:
            continue
        quiet = s[max(0, a - 8):a + 1].min() / s[p]
        tail = s[max(a, b - 2):b].mean() / s[p] if b > a else 1
        found.append((20 * np.log10(s[p]), quiet, tail, a * n, b * n))
    if not found:
        return []
    mid = np.median([f[0] for f in found])
    found.sort(key=lambda f: abs(f[0] - mid) * 0.5 + 30 * f[1] + 25 * f[2])
    best = sorted(found[:most], key=lambda f: f[3])
    return [x[f[3]:f[4]] for f in best]


def loop(x, a, b, join=0.6):
    """Кусок записи, концы которого наложены друг на друга равной силой."""
    j = int(join * R)
    p, q = int(a * R), int(b * R)
    x = x[p:q].copy()
    # Громкость ровная: провалы и порывы внутри петли слышны как повтор.
    k = np.linspace(0, np.pi / 2, j)
    out = x[:len(x) - j].copy()
    out[:j] = out[:j] * np.sin(k) + x[len(x) - j:] * np.cos(k)
    return out


def level(x, amount=0.7, secs=0.5):
    """Выровнять медленные перепады громкости."""
    p = np.sqrt(signal.sosfiltfilt(signal.butter(1, 1 / secs, 'low', fs=R, output='sos'), x ** 2).clip(1e-12))
    return x * (np.median(p) / p) ** amount


def clean(x, floor=0.07, over=2.2):
    """Убрать ровный шум дорожки: в каждой полосе он известен по самым тихим местам записи."""
    f, t, z = signal.stft(x, R, nperseg=1024, noverlap=768)
    m = np.abs(z)
    hiss = np.percentile(m, 15, axis=1, keepdims=True) * over
    k = np.clip(1 - (hiss / np.maximum(m, 1e-12)) ** 2, floor, 1)
    k = signal.convolve2d(k, np.ones((5, 3)) / 15, 'same', 'symm')
    return signal.istft(z * k, R, nperseg=1024, noverlap=768)[1][:len(x)]


def ogg(path, x, q=0.45):
    """q — качество 0..1. Сжатие поднимает пики: если вылезли за единицу, всё пишется чуть тише."""
    for _ in range(4):
        with sf.SoundFile(path, 'w', R, 1 if x.ndim == 1 else x.shape[1], format='OGG', subtype='VORBIS', compression_level=1 - q) as f:
            for i in range(0, len(x), R):  # длинный кусок целиком роняет libsndfile
                f.write(x[i:i + R])
        peak = np.abs(sf.read(path)[0]).max()
        if peak <= 0.985:
            break
        x = x * (0.97 / peak)


def find(raw, name):
    """f123 — запись FSD50K, остальное — путь внутри паков, можно со звёздочками."""
    if name[0] == 'f' and name[1:].isdigit():
        return [os.path.join(raw, 'fsd', name[1:] + '.wav')]
    got = sorted(glob.glob(os.path.join(raw, 'git', name), recursive=True))
    assert got, name
    return got
