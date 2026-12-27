#!/usr/bin/env python3
"""The app icon and its alternates (Settings › Appearance › App Icon), and the pictures
made from them.

The icon is an Icon Composer document, assets/AppIcon.icon, with a Default (light), a Dark
and a Tinted look: a closed envelope on violet. Its one layer is drawn in
assets/app-icon-source (envelope.svg and envelope-dark.svg), a full 1024 px square picture
with its colours and shading in it, and envelope-mark.svg is what Clear and Tinted show. The
alternates are each a single 1024 px picture.

    scripts/app-icons.py                  # write icon.json and render the pictures
    scripts/app-icons.py --import <dir>   # first take the layers from an export

An export is a folder holding default-light/ and default-dark/, each with every layer as
<layer>.png (envelope: 1024 px, transparent around the art), and each alternate as <key>.png
(1024 px, square, opaque). The alternates' pictures are not kept in the repository: without
--import only the default is rendered again.

Rendering needs Xcode's Icon Composer (ictool) and ImageMagick. It writes:
  assets/app-icons/<key>.png (nimbra-light, nimbra-dark too)  the Dock pictures (512 px, the
                                                            icon 412 px, the Dock's margin)
  assets/app-icon.png, app-icon-dark.png                    Settings › About (192 px)
  assets/windows/nimbra.ico                                 Windows (16 to 256 px)
  .github/assets/app-icon-512.png                           listings (512 px, a shadow)
  .github/assets/icon-light.png, icon-dark.png              the README (256 px)
Linux's are made by scripts/linux-icons.sh, from the same document.
"""

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASE = ROOT / "assets/AppIcon.icon"
OUT = ROOT / "assets/app-icons"
ICTOOL = Path(
    "/Applications/Xcode.app/Contents/Applications/Icon Composer.app"
    "/Contents/Executables/ictool"
)
# Icon Composer can answer in Display P3; the pictures carry no profile, so they are made sRGB.
SRGB = "/System/Library/ColorSync/Profiles/sRGB Profile.icc"
SIZE = 512
# The icon itself, centred in SIZE: the margin every Dock icon has (824 of 1024).
BODY = 412

# The default's backgrounds (top, bottom), under the envelope.
DEFAULT_BG = {"light": ("#8B7CFF", "#4A34C9"), "dark": ("#2C2358", "#120D2B")}
# What the default is drawn from.
SOURCE = ROOT / "assets/app-icon-source"
# The alternates, in the order Settings shows them (src/app_icon.rs).
THEMES = ["daybreak", "borealis", "ember", "tide", "graphite", "paper", "full-moon",
          "synthwave", "sakura", "spectrum", "luxe", "blue-moon", "lunar-tide", "starlight"]

# Groups top to bottom, each with its layers; Icon Composer draws the first on top.
GROUPS = [("Envelope", ["envelope"])]
# Tinted (and Clear) show only the mark, in white, a shape of its own (envelope-mark.svg):
# the art's envelope carries its shading. It is filled, never a stroke: Icon Composer fills
# an open stroke as a closed shape.
TINTED = {}


def srgb(hex_colour):
    r, g, b = (int(hex_colour[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return f"srgb:{r:.5f},{g:.5f},{b:.5f},1.00000"


def gradient(top, bottom):
    return {"linear-gradient": [srgb(top), srgb(bottom)],
            "orientation": {"start": {"x": 0.5, "y": 0}, "stop": {"x": 0.5, "y": 1}}}


# Importing an export

def import_figma(export):
    """The default's layers, with a -dark twin for each that differs in Dark."""
    assets = BASE / "Assets"
    shutil.rmtree(assets, ignore_errors=True)
    assets.mkdir(parents=True)
    for _, layers in GROUPS:
        for layer in layers:
            light = (export / "default-light" / f"{layer}.png").read_bytes()
            dark = (export / "default-dark" / f"{layer}.png").read_bytes()
            (assets / f"{layer}.png").write_bytes(light)
            if dark != light:
                (assets / f"{layer}-dark.png").write_bytes(dark)


def mark_layer(name):
    """A layer only Clear and Tinted show, in white."""
    return {"name": name, "image-name": f"{name}.svg", "glass": False,
            "hidden-specializations": [{"value": True}, {"appearance": "tinted", "value": False}],
            "fill-specializations": [
                {"appearance": "tinted", "value": {"solid": "extended-gray:1.00000,1.00000"}}]}


# icon.json

def group(name, layers):
    return {"name": name, "layers": layers, "shadow": {"kind": "none", "opacity": 0.5},
            "translucency": {"enabled": False, "value": 0.5}}


def default_document():
    """The default. The art carries its own shading, so no layer is glass; a layer that
    differs in Dark has a -dark twin, shown only there."""
    assets = BASE / "Assets"
    groups = []
    for name, names in GROUPS:
        layers = []
        for layer in names:
            in_tinted = layer in TINTED
            if (assets / f"{layer}-dark.png").exists():
                layers.append({"name": f"{layer}-dark", "image-name": f"{layer}-dark.png",
                               "glass": False,
                               "hidden-specializations": [
                                   {"value": True}, {"appearance": "dark", "value": False},
                                   {"appearance": "tinted", "value": True}]})
                hidden = [{"appearance": "dark", "value": True}]
            else:
                hidden = []
            entry = {"name": layer, "image-name": f"{layer}.png", "glass": False}
            if in_tinted:
                grey = f"extended-gray:{TINTED[layer]:.5f},1.00000"
                entry["fill-specializations"] = [
                    {"appearance": "tinted", "value": {"solid": grey}}]
            entry["hidden-specializations"] = hidden + [
                {"appearance": "tinted", "value": not in_tinted}]
            layers.append(entry)
        layers.insert(0, mark_layer(f"{names[0]}-mark"))
        groups.append(group(name, layers))
    return {"fill-specializations": [{"value": gradient(*DEFAULT_BG["light"])},
                                     {"appearance": "dark", "value": gradient(*DEFAULT_BG["dark"])}],
            "groups": groups, "supported-platforms": {"squares": "shared"}}


def alternate_document(doc, picture):
    """An alternate as a throwaway Icon Composer document: its picture, edge to edge, one
    look in every appearance. Icon Composer gives it the system's shape and edge."""
    (doc / "Assets").mkdir(parents=True)
    shutil.copyfile(picture, doc / "Assets/art.png")
    art = {"name": "art", "image-name": "art.png", "glass": False}
    (doc / "icon.json").write_text(json.dumps(
        {"groups": [group("Art", [art])], "supported-platforms": {"squares": "shared"}},
        indent=2) + "\n")


# Rendering

def ictool(doc, out, body, rendition="Default"):
    """Icon Composer's picture of `doc`, `body` px, edge to edge, in sRGB."""
    subprocess.run([str(ICTOOL), str(doc), "--export-image", "--output-file", str(out),
                    "--platform", "macOS", "--rendition", rendition,
                    "--width", str(body), "--height", str(body), "--scale", "1"],
                   check=True, stdout=subprocess.DEVNULL)
    subprocess.run(["magick", str(out), "-profile", SRGB, "-strip", f"PNG32:{out}"], check=True)


def render(doc, out, size, body, rendition="Default"):
    """`doc` at `body` px, centred in a `size` px transparent picture."""
    ictool(doc, out, body, rendition)
    subprocess.run(["magick", str(out), "-background", "none", "-gravity", "center",
                    "-extent", f"{size}x{size}", "-strip", f"PNG32:{out}"], check=True)


def render_extras(scratch):
    # Settings › About: the icon edge to edge, light and dark.
    render(BASE, ROOT / "assets/app-icon.png", 192, 192)
    render(BASE, ROOT / "assets/app-icon-dark.png", 192, 192, "Dark")
    # The README's.
    render(BASE, ROOT / ".github/assets/icon-light.png", 256, 256)
    render(BASE, ROOT / ".github/assets/icon-dark.png", 256, 256, "Dark")
    # Windows: every size from one large picture, with a hair of margin like the old one.
    big = scratch / "windows.png"
    render(BASE, big, 256, 248)
    frames = []
    for s in (256, 128, 64, 48, 32, 24, 16):
        f = scratch / f"ico-{s}.png"
        subprocess.run(["magick", str(big), "-filter", "Lanczos", "-resize", f"{s}x{s}",
                        f"PNG32:{f}"], check=True)
        frames.append(str(f))
    subprocess.run(["magick", *frames, str(ROOT / "assets/windows/nimbra.ico")], check=True)
    # Listings: the dark icon on a soft shadow.
    listing = scratch / "listing.png"
    ictool(BASE, listing, 432, "Dark")
    subprocess.run(["magick", str(listing), "(", "+clone", "-background", "black",
                    "-shadow", "35x10+0+6", ")", "+swap", "-background", "none", "-layers",
                    "merge", "+repage", "-gravity", "center", "-extent", "512x512", "-strip",
                    f"PNG32:{ROOT / '.github/assets/app-icon-512.png'}"], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--import", dest="export", type=Path,
                        help="an export to take the layers from first")
    args = parser.parse_args()
    if not ICTOOL.exists():
        sys.exit(f"Icon Composer's ictool not found at {ICTOOL}")
    if args.export:
        import_figma(args.export)

    shutil.copyfile(SOURCE / "envelope-mark.svg", BASE / "Assets/envelope-mark.svg")
    (BASE / "icon.json").write_text(json.dumps(default_document(), indent=2) + "\n")

    render(BASE, OUT / "nimbra-light.png", SIZE, BODY)
    render(BASE, OUT / "nimbra-dark.png", SIZE, BODY, "Dark")
    with tempfile.TemporaryDirectory() as scratch:
        scratch = Path(scratch)
        for key in THEMES if args.export else []:
            doc = scratch / f"{key}.icon"
            alternate_document(doc, args.export / f"{key}.png")
            render(doc, OUT / f"{key}.png", SIZE, BODY)
            print(f"{key}: {OUT / f'{key}.png'}")
        render_extras(scratch)


if __name__ == "__main__":
    main()
