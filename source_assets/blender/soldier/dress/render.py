"""Render all 5 dress uniform pictures plus contact.png inside renders/.

Outputs:
  01_file.png
  02_service_record.png
  03_memorial.png
  04_board_close.png
  05_plain.png
  contact.png
"""

from __future__ import annotations

import os
import sys
from typing import List, Tuple

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
import importlib.util as _importlib_util

if HERE not in sys.path:
    sys.path.insert(0, HERE)

def _load_dress_build():
    mod_name = "_soldier_dress_build"
    if mod_name in sys.modules:
        return sys.modules[mod_name]
    spec = _importlib_util.spec_from_file_location(
        mod_name, os.path.join(HERE, "build.py")
    )
    assert spec is not None and spec.loader is not None
    mod = _importlib_util.module_from_spec(spec)
    sys.modules[mod_name] = mod
    spec.loader.exec_module(mod)
    return mod

db = _load_dress_build()

RENDERS_DIR = os.path.join(HERE, "renders")


def _load_font(size: int):
    from PIL import ImageFont

    for path in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ):
        if os.path.exists(path):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def _make_contact(tiles: List[Tuple[str, str]], out_path: str) -> None:
    from PIL import Image, ImageDraw

    thumb_w = 360
    thumb_h = 450
    pad = 18
    label_h = 34
    cols = 3
    rows = 2
    canvas_w = pad + cols * (thumb_w + pad)
    canvas_h = pad + rows * (thumb_h + label_h + pad)
    sheet = Image.new("RGB", (canvas_w, canvas_h), (24, 26, 28))
    draw = ImageDraw.Draw(sheet)
    font = _load_font(18)

    for idx, (label, path) in enumerate(tiles):
        r = idx // cols
        c = idx % cols
        x = pad + c * (thumb_w + pad)
        y = pad + r * (thumb_h + label_h + pad)
        if os.path.exists(path):
            img = Image.open(path).convert("RGB").resize((thumb_w, thumb_h), Image.Resampling.LANCZOS)
            sheet.paste(img, (x, y))
        draw.text((x + 4, y + thumb_h + 7), label, fill=(230, 232, 234), font=font)

    sheet.save(out_path)
    print(f"Wrote {out_path}")


def _parse_args():
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []
    samples = 64
    width = 768
    height = 960
    for i, a in enumerate(argv):
        if a == "--samples" and i + 1 < len(argv):
            samples = int(argv[i + 1])
        elif a == "--width" and i + 1 < len(argv):
            width = int(argv[i + 1])
        elif a == "--height" and i + 1 < len(argv):
            height = int(argv[i + 1])
    return samples, width, height


def main() -> None:
    os.makedirs(RENDERS_DIR, exist_ok=True)
    spp, w, h = _parse_args()

    jobs = [
        (
            "01_file.png",
            "01 File (s11, board A)",
            dict(
                seed=11,
                skin_tone=2,
                iris="brown",
                board_filename="board_example_a.png",
                backdrop_hex="#6d7072",
                saturation_scale=1.0,
                vignette_strength=0.0,
                close_board=False,
            ),
        ),
        (
            "02_service_record.png",
            "02 Service record (s23, board B)",
            dict(
                seed=23,
                skin_tone=5,
                iris="dark_brown",
                board_filename="board_example_b.png",
                backdrop_hex="#6d7072",
                saturation_scale=1.0,
                vignette_strength=0.0,
                close_board=False,
            ),
        ),
        (
            "03_memorial.png",
            "03 Memorial (s11, board A, -60% sat)",
            dict(
                seed=11,
                skin_tone=2,
                iris="brown",
                board_filename="board_example_a.png",
                backdrop_hex="#17191a",
                saturation_scale=0.40,
                vignette_strength=0.42,
                close_board=False,
            ),
        ),
        (
            "04_board_close.png",
            "04 Board close-up (board B)",
            dict(
                seed=11,
                skin_tone=2,
                iris="brown",
                board_filename="board_example_b.png",
                backdrop_hex="#6d7072",
                saturation_scale=1.0,
                vignette_strength=0.0,
                close_board=True,
            ),
        ),
        (
            "05_plain.png",
            "05 Plain (s11, no board)",
            dict(
                seed=11,
                skin_tone=2,
                iris="brown",
                board_filename=None,
                backdrop_hex="#6d7072",
                saturation_scale=1.0,
                vignette_strength=0.0,
                close_board=False,
            ),
        ),
    ]

    tiles: List[Tuple[str, str]] = []
    for filename, label, kwargs in jobs:
        out_path = os.path.join(RENDERS_DIR, filename)
        db.build_dress_scene(samples=spp, width=w, height=h, **kwargs)
        bpy.context.scene.render.filepath = out_path
        bpy.ops.render.render(write_still=True)
        print(f"Rendered {out_path}")
        tiles.append((label, out_path))

    _make_contact(tiles, os.path.join(RENDERS_DIR, "contact.png"))


if __name__ == "__main__":
    main()
