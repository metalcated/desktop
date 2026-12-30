#!/usr/bin/env python3
"""The app icon as the pictures Windows takes from the package (windows/msix/Assets).

    scripts/windows-msix-images.py

Made from the icon's own pictures (scripts/app-icons.py makes those): the small sizes are the
ones drawn for them in assets/windows/mirador.ico, the rest assets/app-icons/mirador-light.png.
Needs Pillow. Run it again when the icon changes; scripts/windows-msix.sh packs what is there.
"""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "windows/msix/Assets"

# The Dock's picture has the icon, 412 px, in the middle of 512.
dock = Image.open(ROOT / "assets/app-icons/mirador-light.png").convert("RGBA")
LARGE = dock.crop((50, 50, 462, 462))
ICO = Image.open(ROOT / "assets/windows/mirador.ico").ico


def icon(size: int) -> Image.Image:
    """The icon `size` px wide, drawn for that size where there is such a one."""
    if (size, size) in ICO.sizes() and size < 128:
        return ICO.getimage((size, size)).convert("RGBA")
    return LARGE.resize((size, size), Image.Resampling.LANCZOS)


def save(name: str, canvas: int, share: float = 1.0) -> None:
    """`name`.png, `canvas` px square and clear, with the icon on `share` of it."""
    picture = Image.new("RGBA", (canvas, canvas))
    size = round(canvas * share)
    at = (canvas - size) // 2
    picture.paste(icon(size), (at, at))
    picture.save(OUT / f"{name}.png", optimize=True)


OUT.mkdir(parents=True, exist_ok=True)
for scale in (100, 150, 200, 400):
    # The tile (Start's own on Windows 10), with the icon in its middle.
    save(f"Square150x150Logo.scale-{scale}", 150 * scale // 100, 0.5)
    save(f"Square44x44Logo.scale-{scale}", 44 * scale // 100)
    # The Store's and the installer's window.
    save(f"StoreLogo.scale-{scale}", 50 * scale // 100)
# Start, the taskbar and the title of a window: the icon alone, on no plate of a colour.
for size in (16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256):
    for form in ("", "_altform-unplated", "_altform-lightunplated"):
        save(f"Square44x44Logo.targetsize-{size}{form}", size)
