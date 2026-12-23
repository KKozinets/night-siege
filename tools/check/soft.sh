#!/bin/bash
# Игра на Linux без видеокарты и без экрана: снимки и замер на программном рисовании (llvmpipe).
# bash tools/check/soft.sh --seed 3 --size 960x540 --quality 0 --shot кадр.png --at 648,9,498,0,0 --hour 13 --frames 40
# Нужны xvfb, mesa-vulkan-drivers, libasound2-dev, libudev-dev. Кадр рисуется 0,1–0,5 с, поэтому сравнивать можно только
# сборки между собой и число треугольников, а не с настоящей видеокартой. Звука нет.
repo=$(cd "$(dirname "$0")/../.." && pwd)
export BEVY_ASSET_ROOT=$repo NIGHT_SIEGE_LOOPBACK=1 XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/tmp}
VK_ICD_FILENAMES=$(ls /usr/share/vulkan/icd.d/lvp_icd*.json | head -1)
export VK_ICD_FILENAMES
exec xvfb-run -a -s "-screen 0 2560x1600x24" "${NIGHT_SIEGE_EXE:-$repo/target/release/night-siege}" "$@"
