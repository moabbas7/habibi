"""Shrink showcase PNGs for the repo: a 256-colour palette (the interface is
flat colour, so text stays crisp). The logo and social preview have gradients,
so they keep full colour and are only optimised. Usage, from app/:
    uv run --with pillow showcase/compress.py <raw dir> ../docs/media
"""

import sys
from pathlib import Path

from PIL import Image

src, dst = Path(sys.argv[1]), Path(sys.argv[2])
dst.mkdir(parents=True, exist_ok=True)
names = sys.argv[3:] or sorted(p.stem for p in src.glob("*.png"))
for name in names:
    img = Image.open(src / f"{name}.png")
    if name in ("logo", "social-preview"):
        out = img
    else:
        out = img.convert("RGB").quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    path = dst / f"{name}.png"
    out.save(path, optimize=True)
    print(f"{name}: {(src / f'{name}.png').stat().st_size // 1024} KB -> {path.stat().st_size // 1024} KB")
