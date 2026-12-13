#!/usr/bin/env python3
"""Draw the README graphics (docs/img/*.webp) from docs/img/src.

The numbers live in docs/img/src/figures.toml; each graphic is a Typst file using CeTZ. For a new release, update
the numbers and run:

    python scripts/render-graphics.py            # all graphics
    python scripts/render-graphics.py banner     # one graphic
    python scripts/render-graphics.py --png      # also keep the PNGs next to the WebPs

Needs typst (0.14 or newer; it downloads CeTZ on first use), Pillow with WebP support, and the Inter font with its
static weights (400, 600, 700, 800). The variable Inter font is not enough: Typst would fall back to one weight. Pass
--font-path to use fonts from a folder instead of the installed ones.
"""

import argparse
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = ROOT / "docs" / "img" / "src"
OUT = ROOT / "docs" / "img"
PPI = 144  # pages are laid out in points: 1 pt = 2 px
NEEDED_WEIGHTS = {400, 600, 700, 800}


def fail(msg):
    sys.exit(f"render-graphics: {msg}")


def typst_cmd(args):
    typst = shutil.which("typst")
    if not typst:
        fail("typst not found; install it from https://typst.app or your package manager")
    cmd = [typst, *args]
    return cmd


def check_inter(font_path):
    args = ["fonts", "--variants"]
    if font_path:
        args += ["--font-path", str(font_path)]
    out = subprocess.run(typst_cmd(args), capture_output=True, text=True, check=True).stdout
    weights, in_inter = set(), False
    # family names stand alone on a line; their variants follow, indented (0.15) or starting with "- " (0.14)
    for line in out.splitlines():
        if line and not line[0].isspace() and not line.startswith(("├", "│", "└", "-")):
            in_inter = line.strip() == "Inter"
            continue
        if in_inter and "Style: Normal" in line and "Weight:" in line:
            weights.add(int(line.split("Weight:")[1].split(",")[0].strip()))
    missing = NEEDED_WEIGHTS - weights
    if missing:
        fail(
            f"the Inter font lacks weights {sorted(missing)} (found {sorted(weights) or 'none'}); install the static "
            "Inter fonts (e.g. fonts-inter on Debian) or pass --font-path"
        )


def render(name, font_path, keep_png):
    from PIL import Image

    with tempfile.TemporaryDirectory() as tmp:
        png = pathlib.Path(tmp) / f"{name}.png"
        args = ["compile", "--root", str(ROOT), "--format", "png", "--ppi", str(PPI)]
        if font_path:
            args += ["--font-path", str(font_path)]
        args += [str(SRC / f"{name}.typ"), str(png)]
        res = subprocess.run(typst_cmd(args), capture_output=True, text=True)
        if res.returncode != 0 or "warning" in res.stderr:
            sys.stderr.write(res.stderr)
        if res.returncode != 0:
            fail(f"typst could not compile {name}.typ")
        img = Image.open(png).convert("RGB")
        webp = OUT / f"{name}.webp"
        img.save(webp, "WEBP", quality=90, method=6)
        if keep_png:
            shutil.copy(png, OUT / f"{name}.png")
        print(f"{webp.relative_to(ROOT)}  {img.width} x {img.height}  {webp.stat().st_size / 1024:.0f} KiB")


def main():
    graphics = sorted(p.stem for p in SRC.glob("*.typ") if p.stem != "theme")
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("names", nargs="*", metavar="name", help="graphics to draw (default: all): " + ", ".join(graphics))
    ap.add_argument("--font-path", type=pathlib.Path, help="extra folder of fonts for typst")
    ap.add_argument("--png", action="store_true", help="also write the PNG next to each WebP")
    a = ap.parse_args()
    unknown = [n for n in a.names if n not in graphics]
    if unknown:
        fail(f"no graphic {', '.join(unknown)}; there are {', '.join(graphics)}")
    try:
        from PIL import features
    except ImportError:
        fail("Pillow is not installed (pip install pillow)")
    if not features.check("webp"):
        fail("this Pillow has no WebP support")
    check_inter(a.font_path)
    for name in a.names or graphics:
        render(name, a.font_path, a.png)


if __name__ == "__main__":
    main()
