"""Builds every ArgentWin icon from assets/brand/argentwin-logo-source.png.

The logo is white and red, so it sits on a dark rounded tile. Small sizes
show only the dragon, because the lettering cannot be read there.

Usage: python scripts/make_icon.py, then python scripts/icon_preview.py
"""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "assets" / "brand"
SETTINGS = ROOT / "apps" / "settings"
ICO_SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)


def tile(art: Image.Image, size: int = 1024) -> Image.Image:
    big = size * 2
    out = Image.new("RGBA", (big, big))
    margin = big * 40 // 1024
    ImageDraw.Draw(out).rounded_rectangle(
        (margin, margin, big - margin, big - margin), radius=big // 5, fill=(23, 22, 26, 255)
    )
    scale = big * 0.80 / max(art.size)
    art = art.resize((round(art.width * scale), round(art.height * scale)), Image.LANCZOS)
    out.alpha_composite(art, ((big - art.width) // 2, (big - art.height) // 2))
    return out.resize((size, size), Image.LANCZOS)


def main() -> None:
    source = Image.open(BRAND / "argentwin-logo-source.png").convert("RGBA")
    logo = source.crop(source.getchannel("A").getbbox())
    # The dragon without the lettering (the top two thirds of the artwork).
    dragon = logo.crop((0, 0, logo.width, logo.height * 66 // 100))
    dragon = dragon.crop(dragon.getchannel("A").getbbox())

    full, small = tile(logo), tile(dragon)
    full.save(BRAND / "argentwin-1024.png")
    full.save(BRAND / "argentwin.png")
    full.resize((256, 256), Image.LANCZOS).save(BRAND / "argentwin-readme.png")
    full.resize((256, 256), Image.LANCZOS).save(SETTINGS / "src" / "assets" / "argentwin-logo.png")
    full.resize((480, 480), Image.LANCZOS).save(ROOT / "apps" / "splash" / "assets" / "logo.png")

    frames = [(small if s <= 48 else full).resize((s, s), Image.LANCZOS) for s in ICO_SIZES]
    for path in (BRAND / "argentwin.ico", SETTINGS / "src-tauri" / "icons" / "icon.ico"):
        frames[-1].save(path, sizes=[(s, s) for s in ICO_SIZES], append_images=frames[:-1])


if __name__ == "__main__":
    main()
