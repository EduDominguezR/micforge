"""Genera assets/icon.ico (PNG dentro de ICO) e icon.png a partir de icon.svg.
Dibujo vectorial con Pillow: 5 pistas, tiradores escalonados y franja ámbar."""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SIZES = [16, 24, 32, 48, 64, 128, 256]
BG = (55, 71, 79, 255)      # #37474F
TRACK = (207, 216, 220, 255)
GREEN = (47, 210, 139, 255) # #2FD28B
DARK = (38, 50, 56, 255)    # #263238
AMBER = (255, 179, 0, 255)


def draw(size: int) -> Image.Image:
    scale = size / 256
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    r = lambda v: max(1, round(v * scale))
    d.rounded_rectangle((r(8), r(8), r(248), r(248)), radius=r(20), fill=BG)
    xs = [66, 97, 128, 159, 190]
    if size <= 16:
        xs = [66, 128, 190]  # simplificación a 3 pistas a 16 px
    for x in xs:
        d.line((r(x), r(44), r(x), r(196)), fill=TRACK, width=r(10))
    positions = [78, 128, 60, 110, 146]
    for x, y in zip([66, 97, 128, 159, 190], positions):
        if x not in xs:
            continue
        d.rounded_rectangle((r(x-11), r(y), r(x+11), r(y+34)), radius=r(11), fill=GREEN)
    d.rounded_rectangle((r(8), r(204), r(248), r(248)), radius=r(20), fill=DARK)
    d.rectangle((r(8), r(226), r(248), r(248)), fill=DARK)
    for x in [84, 128, 172][:3 if size <= 16 else 3]:
        d.ellipse((r(x-8), r(218), r(x+8), r(234)), fill=AMBER)
    return img


def main() -> None:
    out = ROOT / "assets"
    images = [draw(s) for s in SIZES]
    images[-1].save(out / "icon.png")
    images[-1].save(
        out / "icon.ico",
        format="ICO",
        sizes=[(s, s) for s in SIZES],
    )
    for s in (16, 32):
        draw(s).save(out / f"icon-preview-{s}.png")
    print("icon.ico", (out / "icon.ico").stat().st_size, "bytes")


if __name__ == "__main__":
    main()
