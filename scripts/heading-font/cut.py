#!/usr/bin/env python3
"""Cuts Mirador's heading font from Geologica, and the name drawn in it.

    python3 scripts/heading-font/cut.py <Geologica[CRSV,SHRP,slnt,wght].ttf>

Geologica (Monokrom: Sindre Bremnes, Frode Helland; SIL Open Font License) is one file with
four sliders. This takes one setting of them, its corners cut sharp, as two fixed fonts:
upright, and slanted for the word that stands out ("Connect your *inbox*"). They have a name
of their own, as they are not that font as published, and stay under its license:
assets/fonts/OFL-Heading.txt.

Needs fonttools (`pip install fonttools`). The variable font is
https://github.com/google/fonts/tree/main/ofl/geologica, version 1.010.

It writes assets/fonts/Heading-Regular.ttf, Heading-Italic.ttf and assets/icons/wordmark.svg.
The phones and the engine carry copies of the two fonts: `--copy <checkout>` writes them there.
"""

import argparse
import shutil
from pathlib import Path

from fontTools import subset
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parents[2]
FONTS = ROOT / "assets/fonts"

# The family's name in the files. Not "Mirador": René Bieder sells a typeface called that.
FAMILY = "Lookout Heading"
# Cut corners, a little over medium. The slanted one has handwriting's shapes too.
CUT = {"SHRP": 100, "wght": 520}
UPRIGHT = {"slnt": 0, "CRSV": 0}
SLANTED = {"slnt": -12, "CRSV": 1}

# What the apps' languages are written in: Latin with its accents, Greek and Cyrillic, and the
# punctuation and signs around them. Chinese, Japanese and Korean fall back to the system's.
KEEP = [(0x20, 0x24F), (0x259, 0x259), (0x2B0, 0x36F), (0x370, 0x3FF), (0x400, 0x52F),
        (0x1E00, 0x1EFF), (0x2000, 0x206F), (0x20A0, 0x20BF), (0x2100, 0x214F),
        (0x2190, 0x2193), (0x2212, 0x2212)]


def cut(source: Path, italic: bool) -> TTFont:
    font = TTFont(source)
    font = instancer.instantiateVariableFont(font, {**CUT, **(SLANTED if italic else UPRIGHT)})
    options = subset.Options()
    options.layout_features = ["rvrn", "kern", "liga", "locl", "mark", "mkmk", "ccmp", "calt"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    options.hinting = False
    keep = subset.Subsetter(options)
    keep.populate(unicodes=[c for low, high in KEEP for c in range(low, high + 1)])
    keep.subset(font)

    style = "Italic" if italic else "Regular"
    names = font["name"]
    license_names = {i: names.getDebugName(i) for i in (0, 9, 13, 14) if names.getDebugName(i)}
    names.names = []
    wanted = {
        **license_names,
        1: FAMILY,
        2: style,
        3: f"{FAMILY} {style} 1.0",
        4: f"{FAMILY} {style}",
        5: "Version 1.0; a cut of Geologica 1.010",
        6: f"{FAMILY.replace(' ', '')}-{style}",
    }
    for i, text in sorted(wanted.items()):
        names.setName(text, i, 3, 1, 0x409)
        names.setName(text, i, 1, 0, 0)
    # One weight each: the apps ask for Regular, and Regular's italic.
    os2, head = font["OS/2"], font["head"]
    os2.usWeightClass = 400
    os2.fsSelection = (os2.fsSelection & ~0b1100001) | (0b1 if italic else 0b1000000)
    head.macStyle = 0b10 if italic else 0
    font["post"].italicAngle = float(SLANTED["slnt"] if italic else 0)
    if "STAT" in font:
        del font["STAT"]
    return font


def wordmark(font: TTFont, text: str = "Mirador", height: int = 27) -> str:
    """The name as one outline, as tall as its "d"."""
    glyphs, cmap, widths = font.getGlyphSet(), font.getBestCmap(), font["hmtx"]
    shapes, at = [], 0.0
    tighter = -0.03 * font["head"].unitsPerEm
    for letter in text:
        shapes.append((cmap[ord(letter)], at))
        at += widths[cmap[ord(letter)]][0] + tighter
    bounds = BoundsPen(glyphs)
    for name, x in shapes:
        glyphs[name].draw(TransformPen(bounds, (1, 0, 0, 1, x, 0)))
    left, bottom, right, top = bounds.bounds
    scale = height / (top - bottom)
    pen = SVGPathPen(glyphs, ntos=lambda n: f"{n:.3f}".rstrip("0").rstrip("."))
    for name, x in shapes:
        glyphs[name].draw(
            TransformPen(pen, (scale, 0, 0, -scale, (x - left) * scale, top * scale))
        )
    width = round((right - left) * scale + 0.49)
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}" fill="#000">\n<path d="{pen.getCommands()}"/>\n</svg>\n'
    )


# Where each other repo keeps the two fonts and their license.
COPIES = {
    "Mirador/Resources/Fonts": ("Heading-{}.ttf", "OFL-Heading.txt"),
    "app/src/main/res/font": ("heading_{}.ttf", "../../../../../licenses/OFL-Heading.txt"),
    "crates/mirador-core/assets/fonts": ("Heading-{}.ttf", "OFL-Heading.txt"),
}


def copy(checkout: Path) -> None:
    for folder, (file, license_file) in COPIES.items():
        if (checkout / folder).is_dir():
            for style in ("Regular", "Italic"):
                name = file.format(style.lower() if "_" in file else style)
                shutil.copyfile(FONTS / f"Heading-{style}.ttf", checkout / folder / name)
            shutil.copyfile(FONTS / "OFL-Heading.txt", checkout / folder / license_file)
            print(f"copied to {checkout / folder}")
            return
    raise SystemExit(f"{checkout} is not one of the apps or the engine")


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("source", type=Path, nargs="?", help="the variable Geologica")
    ask.add_argument("--copy", type=Path, action="append", default=[], metavar="CHECKOUT")
    given = ask.parse_args()
    if given.source:
        for style in ("Regular", "Italic"):
            font = cut(given.source, style == "Italic")
            font.save(FONTS / f"Heading-{style}.ttf")
            if style == "Regular":
                (ROOT / "assets/icons/wordmark.svg").write_text(wordmark(font))
    for checkout in given.copy:
        copy(checkout)
