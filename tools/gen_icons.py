"""Genera los iconos de CarniGest (verde, azul y rojo) para Tauri."""

from PIL import Image, ImageDraw
import os

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src-tauri", "icons")
OUT = os.path.abspath(OUT)
os.makedirs(OUT, exist_ok=True)

S = 1024
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)

# Fondo: cuadrado redondeado verde oscuro con degradado vertical sutil.
radius = int(S * 0.22)
for y in range(S):
    t = y / S
    r = int(27 + (46 - 27) * (1 - t))
    g = int(94 + (125 - 94) * (1 - t))
    b = int(32 + (50 - 32) * (1 - t))
    d.line([(0, y), (S, y)], fill=(r, g, b, 255))
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=radius, fill=255)
img.putalpha(mask)

d = ImageDraw.Draw(img)

# Hoja del cuchillo de carnicero (blanco hueso) en diagonal.
cleaver = Image.new("RGBA", (S, S), (0, 0, 0, 0))
cd = ImageDraw.Draw(cleaver)
blade = [
    (250, 610),
    (640, 300),
    (760, 360),
    (700, 470),
    (420, 700),
    (330, 720),
]
cd.polygon(blade, fill=(250, 246, 236, 255))
# Reflejo del filo.
cd.line([(268, 640), (470, 705), (700, 500)], fill=(255, 255, 255, 255), width=10)
# Mango azul.
cd.rounded_rectangle([620, 250, 800, 350], radius=42, fill=(21, 101, 192, 255))
# Remache rojo.
cd.ellipse([690, 282, 726, 318], fill=(198, 40, 40, 255))
cleaver = cleaver.rotate(-8, resample=Image.BICUBIC, center=(500, 500))
img.alpha_composite(cleaver)

# Banda roja inferior como acento (peso/ticket).
d.rounded_rectangle([180, 800, 844, 852], radius=26, fill=(198, 40, 40, 255))
d.rounded_rectangle([180, 800, 470, 852], radius=26, fill=(46, 125, 50, 255))

img.save(os.path.join(OUT, "icon.png"), "PNG")

sizes = {
    "32x32.png": 32,
    "128x128.png": 128,
    "128x128@2x.png": 256,
    "icon-256.png": 256,
    "icon-512.png": 512,
}
for name, size in sizes.items():
    img.resize((size, size), Image.LANCZOS).save(os.path.join(OUT, name), "PNG")

# Icono .ico multi-tamaño.
icon_sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
img.resize((256, 256), Image.LANCZOS).save(
    os.path.join(OUT, "icon.ico"), format="ICO", sizes=icon_sizes
)

# Icono de la ventana (Tauri también usa icon.png).
print("Iconos generados en", OUT)
