"""Gera assets/icon.ico e assets/icon.png (ícone do app). Rodar: python assets/make_icon.py"""
from pathlib import Path
from PIL import Image, ImageDraw

S = 1024  # desenha grande e reduz, para bordas suaves
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)

# Fundo: círculo escuro com anel verde (mesma cor do destaque de fala).
d.ellipse((24, 24, S - 24, S - 24), fill=(18, 22, 28, 255))
d.ellipse((24, 24, S - 24, S - 24), outline=(70, 210, 120, 255), width=56)

# Microfone branco.
white = (245, 245, 245, 255)
cx = S // 2 - 70
d.rounded_rectangle((cx - 105, 250, cx + 105, 610), radius=105, fill=white)
d.arc((cx - 175, 380, cx + 175, 700), start=0, end=180, fill=white, width=44)
d.rectangle((cx - 22, 700, cx + 22, 790), fill=white)
d.rounded_rectangle((cx - 120, 770, cx + 120, 812), radius=20, fill=white)

# Ondas de som verdes à direita.
green = (70, 210, 120, 255)
for i, r in enumerate((150, 250)):
    box = (cx + 120 - r, 440 - r, cx + 120 + r, 440 + r)
    d.arc(box, start=-40, end=40, fill=green, width=46)

out = Path(__file__).parent
img.resize((512, 512), Image.LANCZOS).save(out / "icon.png")
img.save(out / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print("ok")
