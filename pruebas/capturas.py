"""Lo que acompaña a capturas.mjs: archivos de ejemplo inventados, en inglés, y el marco de cada captura.
   python capturas.py archivos <carpeta>      python capturas.py marco <carpeta con capturas> <destino>"""
import glob, io, os, random, sys, time
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

random.seed(7)


def scene(n, w=960, h=600):
    """Un paisaje inventado: cielo, sol y montañas en capas."""
    g = np.random.default_rng(n)
    skies = [((18, 24, 58), (240, 128, 92)), ((40, 90, 160), (236, 214, 190)), ((12, 16, 40), (92, 70, 150)), ((70, 130, 180), (250, 236, 200)), ((60, 24, 60), (250, 150, 90)), ((20, 70, 90), (170, 220, 200))]
    top, low = (np.array(c, float) for c in skies[n % len(skies)])
    y, x = np.mgrid[0:h, 0:w]
    img = top + (low - top) * np.clip(y / (h * .72), 0, 1)[..., None]
    sx, sy, r = g.uniform(.2, .8) * w, g.uniform(.25, .5) * h, g.uniform(22, 46)
    d = np.hypot(x - sx, y - sy)
    img += np.exp(-np.clip(d - r, 0, None) / 70)[..., None] * np.array([90, 75, 50])
    for k in range(4):
        f = np.cumsum(g.normal(0, 1, w)); f = np.convolve(f, np.ones(41) / 41, "same")
        line = h * (.52 + k * .12) + f * (1.6 - k * .2) + np.sin(np.arange(w) / g.uniform(60, 160) + k) * 16
        color = low * (.62 - k * .15) + top * .18
        img = np.where((y > line)[..., None], color, img)
    return Image.fromarray(np.clip(img + g.normal(0, 2, (h, w, 1)), 0, 255).astype("uint8"))


def files(root):
    def put(name, data, age):
        p = os.path.join(root, name); os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "wb") as f: f.write(data)
        t = time.time() - age * 86400; os.utime(p, (t, t))
    def photo(n, q=88):
        b = io.BytesIO(); scene(n).save(b, "JPEG", quality=q); return b.getvalue()
    junk = lambda kb: random.randbytes(int(kb * 1024))
    names = ["Sunset at the lake", "Mountain trail", "Old lighthouse", "Morning fog", "Desert road", "Northern pines", "Harbor at dusk", "Spring valley", "Snowy ridge", "City lights", "Canyon view", "Quiet beach", "Autumn hills", "Blue hour", "Wild river"]
    for i, n in enumerate(names[:6]): put(f"{n}.jpg", photo(i), 2 + i * 17)
    for i, n in enumerate(names): put(f"Photos/{n}.jpg", photo(i + 20), 5 + i * 11)
    for i in range(7): put(f"Screenshot {i + 1}.png", photo(i + 50), 1 + i * 9)
    for n, kb, age in [("Invoice March.pdf", 212, 40), ("Invoice April.pdf", 198, 12), ("Train tickets.pdf", 333, 6), ("Rental contract.pdf", 520, 120), ("Washing machine manual.pdf", 2900, 300),
                       ("Budget 2026.xlsx", 84, 9), ("Expenses.csv", 22, 30), ("Cover letter.docx", 61, 55), ("Team talk.pptx", 4300, 21), ("Shopping list.txt", 1, 3), ("Podcast episode.mp3", 38000, 14), ("Holiday video.mp4", 96000, 33),
                       ("Fonts.zip", 7400, 64), ("Website backup.7z", 21000, 90), ("Player setup.exe", 33000, 200), ("Editor setup.msi", 28000, 260), ("Desk lamp.stl", 1800, 75)]: put(n, junk(kb), age)
    logo = photo(90)
    for n, age in [("Logo.png", 90), ("Logo (1).png", 50), ("Logo (2).png", 4)]: put(n, logo, age)
    put("my-project/package.json", b'{"name":"my-project"}', 8); put("my-project/index.html", b"<h1>Hello</h1>", 8); put("my-project/style.css", junk(6), 8)
    put("Old stuff/Lecture notes.pdf", junk(700), 800); put("Old stuff/First website.zip", junk(9000), 1500)


def wallpaper(w, h):
    """El escritorio de detrás: bandas suaves, hechas aquí."""
    y, x = np.mgrid[0:h, 0:w] / h
    img = np.zeros((h, w, 3)) + np.array([13, 12, 22])
    for k, (c, f, p) in enumerate([((118, 70, 190), 1.5, .2), ((44, 96, 190), 1.1, 1.6), ((190, 80, 140), 1.9, 2.9), ((60, 160, 170), .9, 4.2)]):
        line = .5 + .3 * np.sin(x * f * 2 + p) + .12 * np.sin(x * f * 5 + p * 2) + (k - 1.5) * .2
        d = y - line
        img += (np.exp(-np.abs(d) * (20 if k % 2 else 12)) * .5 + np.exp(-np.clip(d, 0, None) * 3.4) / (1 + np.exp(-d * 60)) * .36)[..., None] * np.array(c)
    img = 205 * (1 - np.exp(-img / 190))  # sin quemar los cruces
    return Image.fromarray(np.clip(img + np.random.default_rng(1).normal(0, 1, (h, w, 1)), 0, 255).astype("uint8"))


def frame(source, target):
    edge, r = 66, 15
    os.makedirs(target, exist_ok=True)
    for f in sorted(glob.glob(os.path.join(source, "*.png"))):
        page = Image.open(f).convert("RGBA"); w, h = page.size
        desk = wallpaper(w + edge * 2, h + edge * 2)
        # Lo mismo que hace Windows con la ventana: difuminar lo de detrás. El color y la opacidad vienen en la captura.
        glass = desk.filter(ImageFilter.GaussianBlur(44)).crop((edge, edge, edge + w, edge + h)).convert("RGBA")
        window = Image.alpha_composite(glass, page)
        mask = Image.new("L", (w * 2, h * 2)); ImageDraw.Draw(mask).rounded_rectangle((0, 0, w * 2 - 1, h * 2 - 1), r * 2, fill=255); mask = mask.resize((w, h), Image.LANCZOS)
        dark = Image.new("L", desk.size); dark.paste(mask.point(lambda v: v * 150 // 255), (edge, edge + 14)); dark = dark.filter(ImageFilter.GaussianBlur(26))
        desk.paste((0, 0, 0), mask=dark); desk.paste(window.convert("RGB"), (edge, edge), mask)
        ImageDraw.Draw(desk).rounded_rectangle((edge, edge, edge + w - 1, edge + h - 1), r, outline=(84, 84, 92))
        desk.save(os.path.join(target, os.path.basename(f)), optimize=True)


{"archivos": lambda: files(sys.argv[2]), "marco": lambda: frame(sys.argv[2], sys.argv[3])}[sys.argv[1]]()
