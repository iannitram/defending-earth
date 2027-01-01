"""Render all 6 cumulative portrait stages for both example soldiers plus scar mark.

Outputs inside renders/:
  s11_stage1.png .. s11_stage6.png
  s23_stage1.png .. s23_stage6.png
  s11_stage4_scar.png
  row_s11.png
  row_s23.png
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

def _load_portraits_build():
    mod_name = "_soldier_portraits_build"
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

pb = _load_portraits_build()

RENDERS_DIR = os.path.join(HERE, "renders")


def _load_font(size: int):
    from PIL import ImageFont

    candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    for path in candidates:
        if os.path.exists(path):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def _make_row(tiles: List[Tuple[str, str]], out_path: str, thumb_w: int = 320, thumb_h: int = 400) -> None:
    from PIL import Image, ImageDraw

    pad = 16
    label_h = 34
    canvas_w = pad + len(tiles) * (thumb_w + pad)
    canvas_h = pad + thumb_h + label_h + pad
    sheet = Image.new("RGB", (canvas_w, canvas_h), (28, 30, 32))
    draw = ImageDraw.Draw(sheet)
    font = _load_font(18)

    for idx, (label, path) in enumerate(tiles):
        x = pad + idx * (thumb_w + pad)
        y = pad
        if os.path.exists(path):
            img = Image.open(path).convert("RGB").resize((thumb_w, thumb_h), Image.Resampling.LANCZOS)
            sheet.paste(img, (x, y))
        draw.text((x + 4, y + thumb_h + 7), label, fill=(230, 232, 234), font=font)

    sheet.save(out_path)
    print(f"Wrote {out_path}")


def _make_contact(row_a: str, row_b: str, scar_path: str, out_path: str) -> None:
    from PIL import Image, ImageDraw

    im_a = Image.open(row_a).convert("RGB")
    im_b = Image.open(row_b).convert("RGB")
    pad = 20
    scar_w = 320
    scar_h = 400
    canvas_w = max(im_a.width, im_b.width) + scar_w + pad * 3
    canvas_h = im_a.height + im_b.height + pad * 3
    canvas = Image.new("RGB", (canvas_w, canvas_h), (22, 24, 26))
    draw = ImageDraw.Draw(canvas)
    font = _load_font(20)

    canvas.paste(im_a, (pad, pad))
    canvas.paste(im_b, (pad, pad * 2 + im_a.height))

    if os.path.exists(scar_path):
        sx = pad * 2 + max(im_a.width, im_b.width)
        sy = pad + 40
        scar_im = Image.open(scar_path).convert("RGB").resize((scar_w, scar_h), Image.Resampling.LANCZOS)
        canvas.paste(scar_im, (sx, sy))
        draw.text((sx, sy + scar_h + 10), "s11 Stage 4 + 3 cm brow scar", fill=(235, 224, 210), font=font)

    canvas.save(out_path)
    print(f"Wrote {out_path}")


def _parse_args():
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []
    samples = None
    width = None
    height = None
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
    data = pb.load_stages()
    samples, width, height = _parse_args()
    spp = int(samples or data["render"]["samples_default"])
    w = int(width or data["render"]["width"])
    h = int(height or data["render"]["height"])

    for ex in data["examples"]:
        ex_id = ex["id"]
        tiles: List[Tuple[str, str]] = []
        for st in data["stages"]:
            st_num = int(st["stage"])
            out_file = os.path.join(RENDERS_DIR, f"{ex_id}_stage{st_num}.png")
            pb.build_portrait_scene(
                seed=int(ex["seed"]),
                skin_tone=int(ex["skin_tone"]),
                iris=str(ex.get("iris", "brown")),
                has_stubble=bool(ex.get("has_stubble", False)),
                stage_num=st_num,
                samples=spp,
                width=w,
                height=h,
            )
            bpy.context.scene.render.filepath = out_file
            bpy.ops.render.render(write_still=True)
            print(f"Rendered {out_file}")
            tiles.append((f"{st_num}. {st['name']}", out_file))

        row_path = os.path.join(RENDERS_DIR, f"row_{ex_id}.png")
        _make_row(tiles, row_path)

    # Event mark: Seed 11 at Stage 4 with 3 cm pale healed scar through outer left eyebrow
    scar = data["event_marks"]["scar_left_brow"]
    s11 = next(e for e in data["examples"] if e["id"] == scar["example_id"])
    scar_out = os.path.join(RENDERS_DIR, scar["output_file"])
    pb.build_portrait_scene(
        seed=int(s11["seed"]),
        skin_tone=int(s11["skin_tone"]),
        iris=str(s11.get("iris", "brown")),
        has_stubble=bool(s11.get("has_stubble", True)),
        stage_num=int(scar["stage"]),
        scar_cfg=scar,
        samples=spp,
        width=w,
        height=h,
    )
    bpy.context.scene.render.filepath = scar_out
    bpy.ops.render.render(write_still=True)
    print(f"Rendered {scar_out}")

    _make_contact(
        os.path.join(RENDERS_DIR, "row_s11.png"),
        os.path.join(RENDERS_DIR, "row_s23.png"),
        scar_out,
        os.path.join(RENDERS_DIR, "contact.png"),
    )


if __name__ == "__main__":
    main()
