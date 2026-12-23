"""Вывески новых зданий: assets/signs.png. Запуск из корня: python3 tools/signs/signs.py, нужен Pillow.

Строки идут в порядке citygen::Civic::ALL, новые только в конец. Доска стоит посередине строки, вокруг неё прозрачно:
ширину доски клиент узнаёт по картинке. Краски те же, что на машинах (assets/livery.png).
"""
from PIL import Image, ImageDraw, ImageFont

W, H = 1024, 128  # Строка: 128 точек на 1,5 блока.
CREAM, DARK = "#ede9e1", "#1a1b1c"
BLUE, RED, YELLOW, GREEN = "#1b4184", "#ac1e1a", "#e0c352", "#2e613f"
BROWN, SLATE, GREY, WHEAT, RUST = "#7a3d27", "#34475e", "#cac5bd", "#e0c38a", "#63331a"
# Надпись, доска, буквы, самая большая ширина доски в точках: у автосервиса и элеватора фасад узкий.
ROWS = [
    ("ВОКЗАЛ", SLATE, CREAM, W),
    ("ТОРГОВЫЙ ЦЕНТР", RED, CREAM, W),
    ("БАНК", GREEN, WHEAT, W),
    ("АВТОСЕРВИС", YELLOW, DARK, 600),
    ("ПОЧТАМТ", BLUE, CREAM, W),
    ("БАНЯ", BROWN, CREAM, W),
    ("КРАЕВЕДЧЕСКИЙ МУЗЕЙ", WHEAT, RUST, W),
    ("ЦИРК", RED, YELLOW, W),
    ("ЭЛЕВАТОР", GREY, DARK, 600),
    ("БИЗНЕС-ЦЕНТР", CREAM, BLUE, W),
    ("СЛЕДСТВЕННЫЙ ИЗОЛЯТОР", CREAM, DARK, 920),
]

sheet = Image.new("RGBA", (W, H * len(ROWS)), (0, 0, 0, 0))
draw = ImageDraw.Draw(sheet)
for i, (text, plate, ink, most) in enumerate(ROWS):
    size, gap = 84, 30
    while True:
        font = ImageFont.truetype("assets/fonts/Oswald.ttf", size)
        font.set_variation_by_axes([600])
        wide = draw.textlength(text, font=font)
        if wide + 2 * gap <= most:
            break
        size -= 1
    half = (int(wide) + 2 * gap + 1) // 2
    top = i * H
    draw.rectangle((W // 2 - half, top, W // 2 + half - 1, top + H - 1), fill=plate)
    # По высоте выравниваем прописные: хвосты Ц и Щ свисают ниже строки.
    cap = font.getbbox("Н", anchor="ls")
    draw.text((W / 2, top + H / 2 - (cap[1] + cap[3]) / 2), text, font=font, fill=ink, anchor="ms")
    print(text, size, half * 2)
sheet.save("assets/signs.png", optimize=True)
