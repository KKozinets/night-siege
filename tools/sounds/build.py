"""Собирает assets/sounds/*.ogg из исходных записей.

python tools/sounds/build.py папка_с_записями [имя…]
Записи скачивает tools/sounds/fetch.py, музыку в папка/score собирают menu.py, finale.py и kit.py из tools/music. Откуда каждая и на каких условиях — assets/sounds/ЛИЦЕНЗИИ.txt.
В файле лежат все варианты звука подряд, их длины в отсчётах — в assets/sounds/cuts.txt.
"""
import os, sys
from multiprocessing import Pool
import numpy as np
from cut import *

RAW, ONLY = sys.argv[1], sys.argv[2:]
OUT = os.path.join(os.path.dirname(__file__), '../../assets/sounds')
Z = 'zombies-sound-pack/zombies/zombies/zombie-%d.wav'
Y = 'zombie-skeleton-monster-voice-effects/*/*/'
G = 'the-free-firearm-sound-library/*/*/**/%s.wav'
BF = '75-cc0-breaking-falling-hit-sfx/*/bfh1_'
MW = '100-cc0-metal-and-wood-sfx/*/'
CR = '35-wooden-crackshitsdestructions/*/*/'
S1, S2 = '100-cc0-sfx/*/', '100-cc0-sfx-2/*/sfx100v2_'
JOB = {}


def put(name, takes, src, secs=1.0, **k):
    JOB[name] = (takes, src, secs, k)


# --- Шаги. Одна обувь и одна дорожка на весь набор, иначе соседние шаги делают разные люди.
put('step', 12, ['f273115'], 0.30, cut=True, hp=60)
put('boot', 12, ['f273116'], 0.32, cut=True, hp=50)
put('bare', 10, ['f273102'], 0.28, cut=True, hp=60)
put('lino', 12, ['f272547'], 0.30, cut=True, hp=60)
put('plank', 12, ['f273406'], 0.34, cut=True, hp=45)
put('rug', 10, ['f271925'], 0.32, cut=True, hp=50)
put('dirt', 12, ['f278925'], 0.34, cut=True, hp=50)
put('rustle', 12, ['20-rustles-dry-leaves/*/*/*.flac'], 0.3, hp=150, one=True)
put('gravel', 10, ['f398778', 'f422758', 'f422747', 'f422743'], 0.36, cut=True, hp=70)
put('snow', 10, ['4-dry-snow-steps/*/*/*.flac', '9-wet-snow-steps/*/*/*.flac'], 0.45, hp=60, one=True)
put('iron', 10, ['f219303'], 0.45, cut=True, hp=60)
put('splash', 10, ['f249911', 'f249930'], 0.5, cut=True, hp=80)
put('drag', 10, ['f273384', 'f221650'], 0.6, cut=True, hp=110, gap=0.45, flat=True)

# --- Тела.
put('groan', 14, ['zombie-moans/*.ogg', 'scorchers-foley-sounds/zombie_moaning.wav', 'zombie-moans-01-by-emopreben/*/*Track*.wav', 'undead-moans/*/undead-*.ogg', 'f196718', 'f196721', 'f196723', 'f196720'], 2.6, voice=True, hp=70)
put('growl', 12, [Z % i for i in (1, 15, 16, 17, 18, 20, 21, 23)] + ['zomby-sfx-pack/0[2367]*.mp3', 'f193759'], 1.6, hp=70)
put('snarl', 12, [Z % i for i in (2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 22, 24)], 0.9, hp=70)
put('wheeze', 8, ['f426229', 'f377337'], 1.8, voice=True, hp=90)
put('spotted', 5, [Z % i for i in (9, 11, 13, 19)] + ['zomby-sfx-pack/04*.mp3'], 1.3, hp=110)
put('dying', 6, [Y + 'zombieDeath*.wav', Z % 17, Z % 21], 1.2, hp=70)
put('fall', 5, ['f346692', 'f346693', 'f346694', 'f346695', 'f187136'], 0.9, hp=40, lead=True)
put('pant', 5, ['f317478', 'f240365', 'f343920'], 1.0, voice=True, hp=150)
put('hurt', 8, ['15-vocal-male-strainhurtpainjump-sounds/*/*.flac'], 0.8, hp=90)

# --- Удары.
put('hit', 10, ['37-hitspunches/*/*/hit%02d.mp3.flac' % i for i in (3, 4, 6, 7, 13, 16, 22, 26, 28, 33)], 0.5, hp=45, lead=True)
put('gore', 8, ['40-wet-towel-clubpoundhitattack-sounds/*/*/*-%02d.flac' % i for i in (5, 10, 20, 30)] + ['fleshy-bone-breaksnap-sfx/*/Wet Break %d.wav' % i for i in (1, 3, 5, 9)], 0.6, hp=80)
put('swing', 10, ['swish-bamboo-stick-weapon-swhoshes/*/swosh-%02d.flac' % i for i in (5, 10, 15, 20, 25, 28, 33, 38, 40, 42)], 0.45, hp=90)
put('knock', 8, [MW + 'wood_hit_0[1-8].ogg'], 0.4, hp=60)
put('stone', 6, [BF + 'rock_hit_01.ogg', BF + 'rock_falling_0[1-5].ogg'], 0.5, hp=70)
put('tink', 8, [MW + 'metal_hit_0[1-5].ogg', 'metal-impact-sounds/clink*.wav'], 0.6, hp=120)
put('nail', 10, ['f420054', 'f420105'], 0.35, cut=True, hp=70, gap=0.3)
put('pound', 9, ['f412857', 'f422639', 'f422640'], 0.6, cut=True, hp=40, gap=0.25)
put('clatter', 8, ['f340496', 'f340533', 'f400866'], 0.9, cut=True, hp=60, gap=0.5)
put('crash', 6, [CR + 'impactwood%02d.mp3.flac' % i for i in (1, 6, 8, 10, 13, 15)], 2.2, hp=45, lead=True)
put('splinter', 6, [CR + 'crack%02d.mp3.flac' % i for i in (1, 3, 4, 6, 8, 10)], 1.6, hp=70)

# --- Холодное оружие: лезвие свистит и режет, тяжёлое гудит и ломает.
put('blade', 9, ['f395264', 'f395265', 'f395266', 'f394877', 'f380488', 'f254866'], 0.45, cut=True, gap=0.5, hp=120)
put('stab', 8, ['f259559', 'f259547', 'f269484'], 0.4, cut=True, gap=0.3, hp=70)
put('chop', 7, ['f101733', 'f269483'], 0.5, cut=True, gap=0.35, hp=60)
put('crunch', 7, ['f234235', 'f395423', 'f257926', 'f145362'], 0.55, cut=True, gap=0.5, hp=120)
put('hew', 7, ['f386222', 'f386223', 'f386224', 'f419928', 'f249158', 'f378296'], 0.6, cut=True, gap=0.5, hp=55)
put('ring', 4, ['f326800', 'f326848', 'f326782', 'f326795'], 0.9, hp=200)
put('draw', 2, ['f387957', 'f429148'], 0.9, hp=200)

# --- Двери.
put('open', 6, ['door-open-door-close-set/*/*/flac/qubodup-DoorOpen0[1-8].flac'], 0.9, hp=60)
put('close', 6, ['door-open-door-close-set/*/*/flac/qubodup-DoorClose0[1-9].flac'], 0.9, hp=50)
put('creak', 8, ['f264154', 'f264135', 'f390124', 'f164494', 'f156602', 'f159645'], 1.8, voice=True, hp=120)
put('gate', 3, ['f48980', 'f334683', 'f209772'], 1.8, hp=50, lead=True)

# --- Стекло, железо, обвал.
put('glass', 6, ['f173600', 'f173601', 'f173608', 'f173611', 'f245410', 'f321139'], 2.2, hp=110, lead=True)
put('dishes', 4, ['f430702', 'f156578', S1 + 'dishes_0[12].ogg'], 1.6, hp=120, lead=True)
put('clang', 5, ['f414848', 'f209772', MW + 'metal_sheet_0[1-3].ogg'], 1.8, hp=60, lead=True)
put('rubble', 4, [BF + 'rock_breaking_0[13].ogg', 'f132929', 'f366086'], 3.4, hp=40, lead=True)
put('branch', 5, ['f164472', 'f144945', 'f319231', 'f144890'], 1.0, hp=100, lead=True)

# --- Оружие: свой ствол у каждого. Микрофон у ствола даёт удар, дальний — раскат, вместе они и есть выстрел.
for name, near, far in ('pistol', 'X_39P', 'X_31P'), ('heavy', 'A_42P', 'A_34P'), ('revolver', 'V_27P', 'V_22P'), ('shotgun', 'N_30P', 'N_26P'), \
        ('sawnoff', 'O_21P', 'O_17P'), ('carbine', 'U_14P', 'U_19P'), ('rifle', 'D_32P', 'D_24P'), ('machine', 'C_28P', 'M_26P'):
    put(name, 4, [G % near, G % far], 1.6, shot=True, hp=35)
put('distant', 4, ['f431822', 'f431827', 'f431828'], 2.0, hp=60, lead=True)
put('silencer', 1, ['hollywood-style-pistol-silencer-sound-effect/silencer.wav'], 0.7, hp=60)
put('magazine', 4, ['handgun-reload-sound-effect/reload.wav', 'gun-reload-sounds/assaultriflereload1_0.wav', 'gun-reload-sounds/gunreload1.wav', '2-gun-reloads/*/gun_reload.2.ogg'], 1.6, hp=90)
put('clack', 8, ['handgun-reload-sound-effect/reload.wav', 'gun-reload-sounds/assaultriflereload1_0.wav', 'gun-reload-sounds/gunreload1.wav', 'gun-reload-sound-effects/clipload1.wav'], 0.22, cut=True, gap=0.12, hp=120)
put('shell', 4, ['shotgun-reload-sound-effects/*/*/4 Shell Reload.mp3'], 0.75, cut=True, gap=0.7, hp=90)
put('rack', 2, ['shotgun-reload-sound-effects/*/*/Rack.mp3', 'gun-reload-sounds/shotguncock_0.wav'], 0.8, hp=80)
put('dry', 4, ['gun-reload-sound-effects/clipload2.wav', 'gun-reload-sound-effects/singlebullet1.wav', 'button-click-sound-effect-cc0public-domain/*/*/qubodup-click[12].wav'], 0.25, hp=150)
put('brass', 8, ['f337233'], 0.7, cut=True, gap=0.7, hp=400)
put('bow', 3, ['f394185', 'f394178', 'f394180'], 0.6, hp=60)
put('trap', 3, ['f81265'], 0.7, cut=True, gap=0.7, hp=90)
put('blast', 3, ['f388329', 'f367622', 'f132929'], 4.5, hp=25, lead=True)
put('pop', 4, ['gunshots/22 Pistol.wav', 'gunshots/22 Magnum.wav', S1 + 'shot_0[12].ogg'], 0.8, hp=60, lead=True)
put('ignite', 2, ['f386379', 'f422851'], 1.2, hp=60)

# --- Мелочи.
put('loot', 6, ['f416286', 'f388572', 'f396429', 'scorchers-foley-sounds/paper_rustling.wav', S1 + 'paper_0[12].ogg'], 0.8, hp=110)
put('drink', 5, ['liquid-bottle-drink-set/*/*/swallow-0*.flac'], 0.9, hp=90)
put('drip', 8, ['f389656', 'f418009', 'f418016'], 0.6, cut=True, gap=0.35, hp=200)

# --- Живой фон.
put('crow', 5, ['f250094', 'f250095', 'f346318'], 2.4, voice=True, hp=250)
put('bird', 4, ['f429156', 'f389742', 'f245704'], 2.6, voice=True, hp=1200)
put('cricket', 4, ['f428679'], 2.8, spans=(1.0, 6.5, 12.0, 17.5), hp=1500)
put('howl', 2, ['f398430', 'f399184'], 6.0, voice=True, hp=130, gap=1.2)
put('owl', 1, ['f398734'], 3.8, voice=True, hp=150, gap=1.5)
put('bark', 6, ['f328729', 'f413544', 'dog-sounds/*/*/Dog [1-4].wav'], 1.4, voice=True, hp=130)
put('hum', 1, ['f434344'], 3.0, hp=40, a=2.0)

# --- Петли.
put('wind', 1, ['f422859'], 0, loop=(4.2, 11.2), hp=40)
put('night', 1, ['f220281'], 0, loop=(4.0, 16.0), hp=400)
put('gust', 1, ['f407013'], 0, loop=(0.5, 13.5), hp=60)
put('fire', 1, ['f400414'], 0, loop=(1.0, 12.0), hp=190)
put('rain', 1, ['f395937'], 0, loop=(3.0, 15.0), hp=60)
put('roof', 1, ['f433614'], 0, loop=(3.0, 15.0), hp=50)
# Будильник и магнитолу партия дёргает раз в секунду: куски идут подряд и чуть находят друг на друга.
put('alarm', 1, ['f14262'], 1.06, spans=(1.0,), hp=300)
put('radio', 12, ['../score/finale2.wav'], 1.06, spans=[20.95 + k for k in range(12)], hp=380, lp=3600, drive=5)
put('siren', 1, ['f150981'], 6.0, spans=(1.0,), hp=200)
put('radial', 1, ['f184723'], 0, loop=(0.5, 9.0), hp=35)
put('diesel', 1, ['f328615'], 0, loop=(4.0, 12.0), hp=35)
put('truck', 1, ['f186959'], 2.8, hp=40)
put('peal', 4, ['f427417', 'f240793', 'f253953', 'f394070'], 9.0, hp=30, lead=True)
put('rumble', 3, ['f414064', 'f341947', 'f237409'], 10.0, hp=25)

# Толпа издали: сотни ног и глоток, которых по одной уже не различить. Складываем из тех же записей.
put('march', 1, ('dirt', 'step', 'drag', 'boot'), 9.0, crowd=16, lp=2600)
put('moans', 1, ('groan', 'growl', 'wheeze'), 14.0, crowd=2.6, lp=3000)

# Вещь тянут по полосе: трение из сотен коротких касаний.
for name, src, rate, top in ('scrape', ('gravel', 'drag', 'tink'), 26, 6500), ('drum', ('clatter', 'gravel'), 14, 5000), ('timber', ('drag', 'knock', 'plank'), 18, 5000), \
        ('tin', ('tink', 'gravel', 'clang'), 20, 8000), ('leaves', ('rustle',), 16, 9000), ('soft', ('rug', 'drag'), 18, 3000):
    put('haul-' + name, 1, src, 5.0, crowd=rate, lp=top)

# --- Инструменты для музыки, которую игра играет сама.
for name in 'bow keys jab drum rim horn shiver'.split():
    put('kit-' + name, 99, 'kit-' + name, 0, kit=True)

TARGET = 10 ** (-15 / 20)


def takes(name):
    n, src, secs, k = JOB[name]
    out = []
    if k.get('kit'):
        with np.load(os.path.join(RAW, 'score', src + '.npz')) as f:
            return list(f.values())
    if 'crowd' in k:
        return [throng(src, secs, k['crowd'], k['lp'])]
    files = [p for s in src for p in find(RAW, s)]
    each = -(-n // len(files))
    for p in files:
        x = cutoff(load(p), k.get('hp'), 'high')
        x = cutoff(x, k.get('lp'), 'low')
        if 'loop' in k:
            out.append(loop(level(x), *k['loop'], join=k.get('join', 0.6)))
        elif k.get('cut'):
            got = hits(clean(x), secs, k.get('gap', 0.28), n if len(files) == 1 else each + 2 if not k.get('flat') else n)
            # Шарканье — ровный шорох, а не стук: оставляем то, где нет острого пика.
            out += sorted(got, key=lambda y: np.abs(y).max() / loud(y))[:each] if k.get('flat') else got
        elif k.get('shot'):
            out.append([y / loud(y) for y in hits(x, secs, 0.9, 4, 0.3)])
        elif 'spans' in k:
            x = np.tanh(x / np.abs(x).max() * k['drive']) if 'drive' in k else clean(x)
            out += [x[int(a * R):int((a + secs) * R)] for a in k['spans']]
        elif k.get('voice'):
            out += phrases(clean(x), secs, k.get('gap', 0.25))
        else:
            x = trim(x[int(k.get('a', 0) * R):])
            if k.get('lead'):  # до удара бывает тихий шорох: начинаем с самого удара
                e, m = env(x, 5)
                first = np.where(e > e.max() * 0.3)[0][0] * m
                x = x[max(0, first - int(0.02 * R)):]
            out.append(x[:int(secs * R)])
    if k.get('shot'):
        near, far = out
        out = [mix(near[i % len(near)], far[(i // len(near) + i) % len(far)]) for i in range(n)]
    if len(out) > n:  # берём равномерно из всех источников
        out = [out[int(i * len(out) / n)] for i in range(n)]
    return out


def throng(names, secs, rate, top):
    r = np.random.default_rng(6)
    n = int(secs * R)
    out = np.zeros(n)
    all = [y for m in names for y in even(m, takes(m))]
    for _ in range(int(secs * rate)):
        y = all[r.integers(len(all))]
        t = np.arange(0, len(y) - 1, r.uniform(0.82, 1.12))
        y = np.interp(t, np.arange(len(y)), y) * r.uniform(0.15, 1) ** 1.5
        # Конец петли продолжается в её начале.
        np.add.at(out, (r.integers(n) + np.arange(len(y))) % n, y)
    return cutoff(np.tile(out, 3), top, 'low', 2)[n:2 * n]


def mix(near, far):
    n = min(len(near), len(far))
    x = near[:n] + far[:n] * 0.75
    x *= 0.6 / loud(x)
    return np.tanh(x) * np.exp(-np.maximum(np.arange(n) / R - 0.9, 0) * 4)


def phrases(x, secs, gap):
    """Отдельные возгласы между паузами."""
    e, m = env(x, 20)
    on = e > np.percentile(e, 98) * 0.09
    g = max(1, int(gap * R / m))
    out, a, last = [], None, None
    for i, v in enumerate(np.append(on, [False] * (g + 1))):
        if v:
            a, last = i if a is None else a, i
        elif a is not None and i - last > g:
            if (last - a) * m > 0.12 * R:
                p, q = max(0, a - 2) * m, min((last + 3) * m, len(x))
                out.append(x[p:min(q, p + int(secs * R))])
            a = None
    return out


def even(name, all):
    k = JOB[name][3]
    if k.get('kit'):
        return all
    if 'loop' in k or 'crowd' in k:
        return [limit(x * 0.11 / np.sqrt(np.mean(x ** 2)), 0.9) for x in all]
    gain = [TARGET / loud(x) for x in all]
    mid = np.exp(np.mean(np.log(gain)))
    # Живой разброс остаётся, но втрое меньший, чем был между записями.
    small = 0.3 if k.get('cut') else 0.0
    tail = 0.5 if len(all[0]) > R * 1.4 else 0.12 if len(all[0]) > R * 0.6 else 0.05
    return [limit(fade(x * g ** (1 - small) * mid ** small, b=tail), 0.93, 0.02 if k.get('shot') else 0.06) for x, g in zip(all, gain)]


def make(name):
    all = even(name, takes(name))
    path = os.path.join(OUT, name + '.ogg')
    ogg(path, all[0] if {'loop', 'crowd'} & JOB[name][3].keys() else np.concatenate([np.pad(x, (0, GAP)) for x in all]), 0.4)
    print(f'{name:10} {len(all):2}/{JOB[name][0]:2}  {min(map(len, all)) / R:.2f}–{max(map(len, all)) / R:.2f} с  {os.path.getsize(path) // 1024} КБ', flush=True)
    return name, ' '.join(str(len(x)) for x in all)


def song(name):
    x, r = sf.read(os.path.join(RAW, 'score', name + '.wav'), always_2d=True)
    assert r == R
    path = os.path.join(OUT, '../music', name + '.ogg')
    ogg(path, x, 0.45)
    print(f'{name:10} {len(x) / R:.1f} с  {os.path.getsize(path) // 1024} КБ', flush=True)


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    book = os.path.join(OUT, 'cuts.txt')
    was = dict(l.split(' ', 1) for l in open(book, encoding='utf8').read().splitlines()) if os.path.exists(book) else {}
    with Pool(4) as pool:
        if not ONLY:
            os.makedirs(os.path.join(OUT, '../music'), exist_ok=True)
            pool.map_async(song, ['menu', 'finale0', 'finale1', 'finale2'])
        was |= dict(pool.map(make, ONLY or JOB, chunksize=1))
        pool.close()
        pool.join()
    open(book, 'w', encoding='utf8', newline='\n').write(''.join(f'{k} {was[k]}\n' for k in JOB if k in was))
