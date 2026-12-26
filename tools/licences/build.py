#!/usr/bin/env python3
"""Собирает assets/ЛИЦЕНЗИИ.txt: чьи звуки, шрифты и библиотеки внутри игры и на каких условиях.
Лицензии шрифтов и библиотек требуют, чтобы их текст шёл вместе с игрой. Файл кладут рядом с exe и внутрь APK
(files.yml, android/build.sh), в самой игре его не показывают: так решил автор 26.12.2026.

python3 tools/licences/build.py          # записать заново, когда менялись зависимости
python3 tools/licences/build.py --check  # ничего не писать, ошибка — если файл устарел

Берёт то, что попадает в сборку для Windows и Android. Где лицензию можно выбрать, выбрана Apache 2.0:
её текст один на всех. Остальные библиотеки идут со своим текстом, в нём имя автора.
"""
import json, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/ЛИЦЕНЗИИ.txt"
BUILDS = [("Cargo.toml", "x86_64-pc-windows-msvc"), ("android/Cargo.toml", "aarch64-linux-android")]
FILES = re.compile(r"(licen[sc]e|copying|unlicense)", re.I)
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so{0}

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
# Библиотека не положила текст рядом с кодом, а лицензия его требует.
PLAIN = {
    "MIT": "MIT License\n\n{who}\n\n" + MIT.format(", subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the\nSoftware."),
    "MIT-0": "MIT No Attribution\n\n{who}\n\n" + MIT.format("."),
}


def used():
    """Все библиотеки сборки: имя и версия → запись cargo. Свои крейты и то, что нужно только при сборке, не в счёт."""
    out = {}
    for path, target in BUILDS:
        cmd = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target, "--manifest-path", str(ROOT / path)]
        m = json.loads(subprocess.run(cmd, check=True, capture_output=True).stdout)
        packs, nodes = {p["id"]: p for p in m["packages"]}, {n["id"]: n for n in m["resolve"]["nodes"]}
        todo, seen = [m["resolve"]["root"]], set()
        while todo:
            i = todo.pop()
            if i in seen:
                continue
            seen.add(i)
            todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
        for p in (packs[i] for i in seen):
            if p["license"] or p["license_file"]:
                out[p["name"], p["version"]] = p
    return out


def apache(p):
    """Хватает одной Apache 2.0: она стоит в списке на выбор и ничего не прибавлено через AND."""
    expr = (p["license"] or "").replace("/", " OR ")
    return " AND " not in expr and "Apache-2.0" in [x.strip(" ()") for x in expr.split(" OR ")]


def texts(p):
    d = pathlib.Path(p["manifest_path"]).parent
    # aws-lc — чужой код на C внутри библиотеки, у него свои условия.
    all = sorted(f for f in [*d.iterdir(), *d.glob("aws-lc/*")] if f.is_file() and FILES.search(f.name))
    # Из набора на выбор хватает MIT.
    expr = p["license"] or ""
    if " AND " not in expr and "MIT" in expr:
        all = [f for f in all if "mit" in f.name.lower()] or all
    out = [tidy(f.read_text("utf-8", "replace")) for f in all]
    if out:
        return out
    name = {"Apache-2.0": None}.get(expr, expr)
    who = "Copyright (c) " + (", ".join(re.sub(r"\s*<.*?>", "", a) for a in p["authors"]) or "авторы " + p["name"])
    if name in PLAIN:
        return [PLAIN[name].format(who=who)]
    # Та же лицензия есть у соседей: BSL-1.0 одинакова у всех.
    return [SHARED[name]] if name in SHARED else sys.exit(f"{p['name']}: нет текста лицензии {expr}")


def whole(t):
    return "TERMS AND CONDITIONS FOR USE" in t and "APPENDIX" in t


def tidy(s):
    s = "\n".join(l.rstrip() for l in s.replace("\r\n", "\n").replace("\ufeff", "").replace("\f", "\n").split("\n"))
    return re.sub(r"\n{3,}", "\n\n", s).strip()


SHARED = {}


def build():
    all = used()
    names = lambda ps: ", ".join(f"{n} {v}" for n, v in sorted(ps))
    ours = [k for k, p in all.items() if apache(p)]
    full = next(t for t in (tidy(f.read_text("utf-8", "replace")) for k in sorted(ours) for f in sorted(pathlib.Path(all[k]["manifest_path"]).parent.glob("LICENSE-APACHE*"))) if whole(t))
    rest = {}
    for k in sorted(all):
        if (all[k]["license"] or "") == "BSL-1.0" and "BSL-1.0" not in SHARED:
            found = [t for j in all if all[j]["license"] == "BSL-1.0" for d in [pathlib.Path(all[j]["manifest_path"]).parent] for f in d.iterdir() if FILES.search(f.name) and f.is_file() for t in [tidy(f.read_text("utf-8", "replace"))]]
            SHARED["BSL-1.0"] = found[0]
        if not apache(all[k]):
            for t in texts(all[k]):
                # Полный текст Apache стоит один раз, в начале.
                ours.append(k) if whole(t) and t.startswith("Apache License") and len(t) < 12500 else rest.setdefault(t, []).append(k)
    notes = []
    for k in sorted(ours):
        for f in sorted(pathlib.Path(all[k]["manifest_path"]).parent.glob("NOTICE*")):
            notes.append(f"{k[0]}:\n{tidy(f.read_text('utf-8', 'replace'))}")
    sounds = [l for l in (ROOT / "assets/sounds/ЛИЦЕНЗИИ.txt").read_text("utf-8").replace("\r\n", "\n").split("\n") if "tools/sounds" not in l]
    fonts = [tidy(f.read_text("utf-8")) for f in sorted((ROOT / "assets/fonts").glob("*-OFL.txt"))]
    line = "=" * 100
    out = [f"{line}\nЗВУКИ И МУЗЫКА\n{line}", tidy("\n".join(sounds)).replace(" (tools/music)", "")]
    out += [f"{line}\nШРИФТЫ: Caveat, Oswald, Roboto Condensed\n{line}", *fonts]
    out += [f"{line}\nБИБЛИОТЕКИ НА УСЛОВИЯХ APACHE 2.0\n{line}", f"Стандартная библиотека Rust, {names(ours)}.", *notes, full]
    for t, ks in sorted(rest.items(), key=lambda e: e[1]):
        out += [f"{line}\n{names(dict.fromkeys(ks))}\n{line}", t]
    return "\n\n".join(out) + "\n"


if __name__ == "__main__":
    s = build()
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text("utf-8").replace("\r\n", "\n") != s:
            sys.exit("assets/ЛИЦЕНЗИИ.txt устарел: python3 tools/licences/build.py")
    else:
        OUT.parent.mkdir(parents=True, exist_ok=True)
        OUT.write_text(s, "utf-8", newline="\n")
        print(f"{len(s)} знаков")
