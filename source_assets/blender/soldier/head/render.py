"""Renders the H2 soldier head photo-booth check sheets into renders/.

  blender -b --python "<full path>/render.py"

Outputs:
  01_neutral_front.png, 02_neutral_side.png, 03_neutral_threequarter.png
  04_sliders_group1.png .. 09_sliders_group6.png (4 rows x 3 cols: -1, 0, +1)
  10_age_weight.png (2 rows x 3 cols: -1, 0, +1)
  11_twelve_faces.png (4x3 grid, seeds 1..12, skin tones 1..6 spread evenly)
  12_extremes.png (3x2 grid, seeds 101..106, every slider at -1 or +1)
  contact.png (tiling 01..12 with labels)
"""
import math
import os
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import bpy
from mathutils import Vector

try:
    from PIL import Image, ImageDraw, ImageFont
    HAS_PIL = True
except ImportError:
    HAS_PIL = False

import head_lib as hl

OUT = os.path.join(HERE, "renders")
FONT_PATH = os.path.normpath(os.path.join(HERE, "..", "..", "..", "..", "assets", "ui_bold.ttf"))
PICTURES = [
    "01_neutral_front",
    "02_neutral_side",
    "03_neutral_threequarter",
    "04_sliders_group1",
    "05_sliders_group2",
    "06_sliders_group3",
    "07_sliders_group4",
    "08_sliders_group5",
    "09_sliders_group6",
    "10_age_weight",
    "11_twelve_faces",
    "12_extremes",
]

RES_W = 768
RES_H = 960
TILE_W = int(os.environ.get("DE_HEAD_TILE_W", "384"))
TILE_H = int(os.environ.get("DE_HEAD_TILE_H", "480"))
BACKDROP_HEX = "#747678"
HERO_SAMPLES = int(os.environ.get("DE_RENDER_SAMPLES", "64"))
TILE_SAMPLES = int(os.environ.get("DE_RENDER_SAMPLES", "48"))


def _hex_lin(h):
    h = h.lstrip("#")
    def s2l(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    return (s2l(int(h[0:2], 16) / 255.0), s2l(int(h[2:4], 16) / 255.0), s2l(int(h[4:6], 16) / 255.0), 1.0)


def _load_font(size):
    if HAS_PIL and os.path.exists(FONT_PATH):
        try:
            return ImageFont.truetype(FONT_PATH, size)
        except Exception:
            pass
    return ImageFont.load_default() if HAS_PIL else None


def setup_scene(samples=HERO_SAMPLES, w=RES_W, h=RES_H):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.denoiser = "OPENIMAGEDENOISE"
    scene.render.resolution_x = w
    scene.render.resolution_y = h
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"

    world = bpy.data.worlds.new("booth_world")
    scene.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = _hex_lin(BACKDROP_HEX)
        bg.inputs["Strength"].default_value = 0.85

    key_data = bpy.data.lights.new("key_light", type="AREA")
    key_data.energy = 110.0
    key_data.shape = "RECTANGLE"
    key_data.size = 0.85
    key_data.size_y = 0.95
    key_data.color = (1.0, 0.97, 0.93)
    key = bpy.data.objects.new("key_light", key_data)
    scene.collection.objects.link(key)

    fill_data = bpy.data.lights.new("fill_light", type="AREA")
    fill_data.energy = 28.0
    fill_data.shape = "RECTANGLE"
    fill_data.size = 1.1
    fill_data.size_y = 1.1
    fill_data.color = (0.88, 0.93, 1.0)
    fill = bpy.data.objects.new("fill_light", fill_data)
    scene.collection.objects.link(fill)

    rim_data = bpy.data.lights.new("rim_light", type="AREA")
    rim_data.energy = 24.0
    rim_data.size = 0.7
    rim_data.color = (0.95, 0.97, 1.0)
    rim = bpy.data.objects.new("rim_light", rim_data)
    scene.collection.objects.link(rim)

    cam_data = bpy.data.cameras.new("booth_cam")
    cam_data.lens = 85.0
    cam_data.sensor_width = 36.0
    cam = bpy.data.objects.new("booth_cam", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam

    return scene, cam, key, fill, rim


def aim_object(obj, target):
    direction = Vector(target) - obj.location
    obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()


def place_booth_rig(bundle, cam, key, fill, rim, azimuth_deg=0.0, dist=0.92):
    bpy.context.view_layer.update()
    _, _, eye_mid, chin = hl.get_eye_center_world(bundle)
    target = Vector((eye_mid.x, eye_mid.y, (eye_mid.z + chin.z) * 0.5 + 0.015))
    rad = math.radians(azimuth_deg)
    cam.location = Vector((
        target.x + dist * math.sin(rad),
        target.y - dist * math.cos(rad),
        target.z + 0.01,
    ))
    aim_object(cam, target)

    key.location = Vector((target.x - 0.65, target.y - 0.75, target.z + 0.42))
    aim_object(key, target)
    fill.location = Vector((target.x + 0.75, target.y - 0.60, target.z + 0.12))
    aim_object(fill, target)
    rim.location = Vector((target.x + 0.15, target.y + 0.75, target.z + 0.55))
    aim_object(rim, target)


def render_to(scene, out_path):
    scene.render.filepath = out_path
    bpy.ops.render.render(write_still=True)


def clear_head_collection(coll):
    for obj in list(coll.objects):
        data = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        if data is not None and data.users == 0:
            if isinstance(data, bpy.types.Mesh):
                bpy.data.meshes.remove(data)


def render_single_portrait(coll, scene, cam, key, fill, rim, out_path, values, skin_tone=3, iris="brown", seed=None, azimuth_deg=0.0, dist=0.92):
    clear_head_collection(coll)
    bundle = hl.build_head(
        values=values,
        skin_tone=skin_tone,
        iris=iris,
        seed=seed,
        collection=coll,
        include_cap=True,
        cut_y_dm=4.55,
    )
    place_booth_rig(bundle, cam, key, fill, rim, azimuth_deg=azimuth_deg, dist=dist)
    render_to(scene, out_path)


def compose_grid(tiles, labels, cols, rows, out_path, header=None, bg_rgb=(116, 118, 120)):
    if not HAS_PIL:
        print(f"PIL unavailable; skipping grid compose for {out_path}")
        return
    pad = 12
    lbl_h = 34
    hdr_h = 46 if header else 0
    cell_w, cell_h = Image.open(tiles[0]).size
    canvas_w = cols * cell_w + (cols + 1) * pad
    canvas_h = hdr_h + rows * (cell_h + lbl_h) + (rows + 1) * pad
    canvas = Image.new("RGB", (canvas_w, canvas_h), bg_rgb)
    draw = ImageDraw.Draw(canvas)
    font_hdr = _load_font(26)
    font_lbl = _load_font(18)

    if header:
        draw.text((pad, 10), header, fill=(242, 242, 242), font=font_hdr)

    for idx, (tpath, lbl) in enumerate(zip(tiles, labels)):
        r = idx // cols
        c = idx % cols
        x = pad + c * (cell_w + pad)
        y = hdr_h + pad + r * (cell_h + lbl_h + pad)
        img = Image.open(tpath).convert("RGB")
        canvas.paste(img, (x, y))
        draw.text((x + 6, y + cell_h + 6), lbl, fill=(238, 238, 238), font=font_lbl)

    canvas.save(out_path)
    print(f"Wrote {out_path}")


def wanted():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        return PICTURES, True
    return [p for p in PICTURES if any(p.startswith(a) for a in args)], True


def main():
    os.makedirs(OUT, exist_ok=True)
    todo, do_contact = wanted()
    specs = hl.load_slider_specs()

    hero_needed = [p for p in ("01_neutral_front", "02_neutral_side", "03_neutral_threequarter") if p in todo]
    if hero_needed:
        scene, cam, key, fill, rim = setup_scene(samples=HERO_SAMPLES, w=RES_W, h=RES_H)
        coll = bpy.data.collections.new("head_work")
        scene.collection.children.link(coll)
        for name, az in (
            ("01_neutral_front", 0.0),
            ("02_neutral_side", 90.0),
            ("03_neutral_threequarter", 36.0),
        ):
            if name in todo:
                render_single_portrait(
                    coll, scene, cam, key, fill, rim,
                    os.path.join(OUT, name + ".png"),
                    values={}, skin_tone=3, iris="brown", azimuth_deg=az, dist=0.92,
                )

    with tempfile.TemporaryDirectory() as tmp:
        group_map = {
            "04_sliders_group1": (1, "Group 1: Head shape"),
            "05_sliders_group2": (2, "Group 2: Brow and eyes"),
            "06_sliders_group3": (3, "Group 3: Nose"),
            "07_sliders_group4": (4, "Group 4: Mouth and lips"),
            "08_sliders_group5": (5, "Group 5: Jaw and chin"),
            "09_sliders_group6": (6, "Group 6: Cheeks and ears"),
            "10_age_weight": (7, "Age and Weight"),
        }
        any_group = any(k in todo for k in group_map) or "11_twelve_faces" in todo or "12_extremes" in todo
        if any_group:
            scene, cam, key, fill, rim = setup_scene(samples=TILE_SAMPLES, w=TILE_W, h=TILE_H)
            coll = bpy.data.collections.new("head_tiles")
            scene.collection.children.link(coll)

            for out_name, (gid, title) in group_map.items():
                if out_name not in todo:
                    continue
                g_specs = [s for s in specs if s["group"] == gid]
                tiles = []
                labels = []
                for s in g_specs:
                    for val, tag in ((-1.0, "-1"), (0.0, "0"), (1.0, "+1")):
                        tpath = os.path.join(tmp, f"{out_name}_{s['key']}_{tag}.png")
                        vals = {} if val == 0.0 else {s["key"]: val}
                        az = 28.0 if s["key"] in ("head_depth", "nose_bridge", "nose_tip", "chin_forward", "brow_ridge", "ear_angle") else 0.0
                        render_single_portrait(
                            coll, scene, cam, key, fill, rim, tpath,
                            values=vals, skin_tone=3, iris="brown", azimuth_deg=az, dist=0.92,
                        )
                        tiles.append(tpath)
                        labels.append(f"{s['name']}  ({tag})")
                compose_grid(tiles, labels, cols=3, rows=len(g_specs), out_path=os.path.join(OUT, out_name + ".png"), header=title)

            if "11_twelve_faces" in todo:
                tones = [1, 2, 3, 4, 5, 6, 1, 2, 3, 4, 5, 6]
                tiles, labels = [], []
                for idx, seed in enumerate(range(1, 13)):
                    tone = tones[idx]
                    tpath = os.path.join(tmp, f"seed_{seed}.png")
                    render_single_portrait(
                        coll, scene, cam, key, fill, rim, tpath,
                        values=None, skin_tone=tone, iris=None, seed=seed, azimuth_deg=12.0, dist=0.92,
                    )
                    tiles.append(tpath)
                    labels.append(f"Seed {seed}  (tone {tone})")
                compose_grid(tiles, labels, cols=4, rows=3, out_path=os.path.join(OUT, "11_twelve_faces.png"), header="Twelve random faces (seeds 1-12)")

            if "12_extremes" in todo:
                tones = [2, 4, 6, 1, 3, 5]
                tiles, labels = [], []
                for idx, seed in enumerate(range(101, 107)):
                    tone = tones[idx]
                    vals = hl.random_values(seed, binary_extremes=True)
                    tpath = os.path.join(tmp, f"extreme_{seed}.png")
                    render_single_portrait(
                        coll, scene, cam, key, fill, rim, tpath,
                        values=vals, skin_tone=tone, iris=None, seed=seed, azimuth_deg=12.0, dist=0.92,
                    )
                    tiles.append(tpath)
                    labels.append(f"Extreme seed {seed} (tone {tone})")
                compose_grid(tiles, labels, cols=3, rows=2, out_path=os.path.join(OUT, "12_extremes.png"), header="Extreme combinations (all sliders -1 or +1)")

    if do_contact and HAS_PIL:
        existing = [os.path.join(OUT, p + ".png") for p in PICTURES if os.path.exists(os.path.join(OUT, p + ".png"))]
        if existing:
            thumb_w, thumb_h = 320, 360
            cols = 4
            rows = (len(existing) + cols - 1) // cols
            pad = 10
            lbl_h = 26
            canvas = Image.new("RGB", (cols * thumb_w + (cols + 1) * pad, rows * (thumb_h + lbl_h) + (rows + 1) * pad), (42, 44, 46))
            draw = ImageDraw.Draw(canvas)
            font = _load_font(15)
            for idx, pth in enumerate(existing):
                img = Image.open(pth).convert("RGB")
                img.thumbnail((thumb_w, thumb_h))
                r, c = idx // cols, idx % cols
                x = pad + c * (thumb_w + pad) + (thumb_w - img.width) // 2
                y = pad + r * (thumb_h + lbl_h + pad) + (thumb_h - img.height) // 2
                canvas.paste(img, (x, y))
                draw.text((pad + c * (thumb_w + pad) + 4, pad + r * (thumb_h + lbl_h + pad) + thumb_h + 4), os.path.basename(pth), fill=(230, 230, 230), font=font)
            canvas.save(os.path.join(OUT, "contact.png"))
            print(f"Wrote {os.path.join(OUT, 'contact.png')}")


if __name__ == "__main__":
    main()
