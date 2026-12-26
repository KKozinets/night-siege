"""Скачивает исходные записи по списку sources.txt: python tools/sounds/fetch.py папка.

Всё, что в списке, — CC0. Музыка собирается из папка/vsco, звуки из папка/git и папка/fsd.
"""
import os, sys, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor


def job(line):
    kind, rest = line.split(' ', 1)
    if kind == 'fsd':
        part, name = rest.split(' ')
        return f'fsd/{name}.wav', f'https://huggingface.co/datasets/Fhrozen/FSD50k/resolve/main/clips/{part}/{name}.wav'
    if kind == 'git':
        repo, path = rest.split(' ', 1)
        return 'git/' + path, f'https://raw.githubusercontent.com/zuujis-cc0/{repo}/HEAD/' + urllib.parse.quote(path)
    return 'vsco/' + rest, 'https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/' + urllib.parse.quote(rest)


def fetch(line):
    path, url = job(line)
    to = os.path.join(sys.argv[1], path)
    if os.path.exists(to):
        return 0
    os.makedirs(os.path.dirname(to), exist_ok=True)
    for _ in range(3):
        try:
            data = urllib.request.urlopen(url, timeout=60).read()
        except OSError as e:
            bad = e
            continue
        with open(to + '.part', 'wb') as f:
            f.write(data)
        os.replace(to + '.part', to)
        return len(data)
    print('не скачалось', path, bad)
    return 0


if __name__ == '__main__':
    lines = open(os.path.join(os.path.dirname(__file__), 'sources.txt'), encoding='utf8').read().splitlines()
    with ThreadPoolExecutor(8) as pool:
        print(sum(pool.map(fetch, lines)) // 10**6, 'МБ')
