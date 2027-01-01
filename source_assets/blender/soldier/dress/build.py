"""Build script for the soldier service dress uniform scene (R2).

Loads the upper torso, chest, neck, and shoulders from MPFB2 base.obj (g body),
attaches a head from head_lib.py wearing Portrait Stage 3 from
../portraits/stages.json, and dresses the body in a plain matte wool service
jacket, shirt, tie, buttons, epaulettes, chest pockets, and optional physical
ribbon board mounted proud of the left chest cloth.

Zero flags, badges, rank insignia, name tapes, or national symbols.
Hair is a later job; the plain dark grey cap from head_lib is worn for now.
"""

from __future__ import annotations

import math
import os
import sys
from typing import Any, Dict, List, Optional, Tuple

import bmesh
import bpy
from mathutils import Euler, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
SOLDIER_DIR = os.path.normpath(os.path.join(HERE, ".."))
PORTRAITS_DIR = os.path.join(SOLDIER_DIR, "portraits")
REPO_ROOT = os.path.normpath(os.path.join(HERE, "..", "..", "..", ".."))
BASE_OBJ_PATH = os.path.join(REPO_ROOT, "source_assets", "mpfb2_cc0", "3dobjs", "base.obj")
RIBBONS_DIR = os.path.join(REPO_ROOT, "source_assets", "ribbons")

import importlib.util as _importlib_util

if PORTRAITS_DIR not in sys.path:
    sys.path.insert(0, PORTRAITS_DIR)

def _load_portraits_build():
    mod_name = "_soldier_portraits_build"
    if mod_name in sys.modules:
        return sys.modules[mod_name]
    spec = _importlib_util.spec_from_file_location(
        mod_name, os.path.join(PORTRAITS_DIR, "build.py")
    )
    assert spec is not None and spec.loader is not None
    mod = _importlib_util.module_from_spec(spec)
    sys.modules[mod_name] = mod
    spec.loader.exec_module(mod)
    return mod

pb = _load_portraits_build()

# Service dress palette (R01-clean, plain matte tones)
COL_SHIRT = "#b9bfb2"
COL_TIE = "#2a2f2b"
COL_JACKET = "#39413a"
COL_BUTTON = "#7d776c"
COL_PLATE = "#181a19"

# Exact ribbon bar geometry (matches source_assets/ribbons/ribbons.json)
BAR_W_M = 0.035
BAR_H_M = 0.010
BOARD_STANDOFF_M = 0.0018
BOARD_THICKNESS_M = 0.0020
BOARD_ABOVE_POCKET_M = 0.0080

# MPFB2 base.obj metric scale matching head_lib.py BODY_SCALE = 0.1045 and GROUND_Y_OBJ = -8.1676
MPFB2_SCALE = 0.1045
GROUND_Y_OBJ = -8.1676


def _link(obj: bpy.types.Object, col: Optional[bpy.types.Collection] = None) -> bpy.types.Object:
    target = col if col is not None else bpy.context.scene.collection
    if obj.name not in target.objects:
        target.objects.link(obj)
    return obj


def _make_fabric_material(
    name: str,
    hex_color: str,
    roughness: float,
    weave_scale: float = 0.0,
    bump_strength: float = 0.0,
    metallic: float = 0.0,
) -> bpy.types.Material:
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (620, 0)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (300, 0)
    lin = pb.hex_to_linear(hex_color)
    bsdf.inputs["Base Color"].default_value = (*lin, 1.0)
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.25 if metallic < 0.1 else 0.55

    if weave_scale > 0.0 and bump_strength > 0.0:
        tc = nt.nodes.new("ShaderNodeTexCoord")
        tc.location = (-700, -180)

        w_u = nt.nodes.new("ShaderNodeTexWave")
        w_u.location = (-440, -100)
        w_u.wave_type = "BANDS"
        w_u.bands_direction = "DIAGONAL"
        w_u.inputs["Scale"].default_value = weave_scale
        w_u.inputs["Distortion"].default_value = 0.25
        w_u.inputs["Detail"].default_value = 2.0
        nt.links.new(tc.outputs["Object"], w_u.inputs["Vector"])

        w_v = nt.nodes.new("ShaderNodeTexWave")
        w_v.location = (-440, -320)
        w_v.wave_type = "BANDS"
        w_v.bands_direction = "X"
        w_v.inputs["Scale"].default_value = weave_scale * 1.15
        w_v.inputs["Distortion"].default_value = 0.2
        w_v.inputs["Detail"].default_value = 2.0
        nt.links.new(tc.outputs["Object"], w_v.inputs["Vector"])

        mix_h = nt.nodes.new("ShaderNodeMath")
        mix_h.location = (-180, -210)
        mix_h.operation = "MULTIPLY"
        nt.links.new(w_u.outputs["Fac"], mix_h.inputs[0])
        nt.links.new(w_v.outputs["Fac"], mix_h.inputs[1])

        bump = nt.nodes.new("ShaderNodeBump")
        bump.location = (50, -210)
        bump.inputs["Strength"].default_value = bump_strength
        bump.inputs["Distance"].default_value = 0.0012
        nt.links.new(mix_h.outputs["Value"], bump.inputs["Height"])
        nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat


def _make_mesh_object(name: str, bm: bmesh.types.BMesh, mat: bpy.types.Material, smooth: bool = True) -> bpy.types.Object:
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name + "_Mesh")
    bm.to_mesh(mesh)
    bm.free()
    if smooth:
        for poly in mesh.polygons:
            poly.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(mat)
    return _link(obj)


def _add_box_to_bm(bm: bmesh.types.BMesh, center: Tuple[float, float, float], size: Tuple[float, float, float]) -> None:
    cx, cy, cz = center
    sx, sy, sz = size
    verts = []
    for dz in (-0.5 * sz, 0.5 * sz):
        for dy in (-0.5 * sy, 0.5 * sy):
            for dx in (-0.5 * sx, 0.5 * sx):
                verts.append(bm.verts.new((cx + dx, cy + dy, cz + dz)))
    faces = [
        (0, 1, 3, 2),
        (4, 6, 7, 5),
        (0, 4, 5, 1),
        (2, 3, 7, 6),
        (0, 2, 6, 4),
        (1, 5, 7, 3),
    ]
    for f in faces:
        bm.faces.new([verts[i] for i in f])


def load_mpfb2_upper_body(obj_path: str = BASE_OBJ_PATH, skin_hex: str = "#c99f81") -> Tuple[bpy.types.Object, Dict[str, float]]:
    """Parse g body from MPFB2 base.obj, convert to Blender Z-up facing -Y, keep upper torso/neck."""
    raw_verts: List[Tuple[float, float, float]] = []
    body_faces: List[List[int]] = []
    cur_group = ""

    with open(obj_path, "r", encoding="utf-8") as f:
        for line in f:
            if line.startswith("v "):
                parts = line.split()
                raw_verts.append((float(parts[1]), float(parts[2]), float(parts[3])))
            elif line.startswith("g "):
                cur_group = line[2:].strip()
            elif line.startswith("f ") and cur_group == "body":
                idx_list = [int(tok.split("/")[0]) - 1 for tok in line.split()[1:]]
                if len(idx_list) >= 3:
                    body_faces.append(idx_list)

    used_idx = {i for f in body_faces for i in f}

    # Convert OBJ (X, Y-up, Z-front) -> Blender (X, -Z front is -Y, Z-up) at exact head_lib scale
    bverts: Dict[int, Tuple[float, float, float]] = {}
    for i in used_idx:
        ox, oy, oz = raw_verts[i]
        bverts[i] = (ox * MPFB2_SCALE, -oz * MPFB2_SCALE, (oy - GROUND_Y_OBJ) * MPFB2_SCALE)

    # Keep underlying torso strictly inside the wool jacket so zero bare shoulder/throat skin protrudes
    keep_z_min = 1.10
    keep_z_max = 1.430
    keep_x_max = 0.185

    bm = bmesh.new()
    vmap: Dict[int, bmesh.types.BMVert] = {}
    for f in body_faces:
        pts = [bverts[i] for i in f]
        if any(p[2] < keep_z_min or p[2] > keep_z_max or abs(p[0]) > keep_x_max for p in pts):
            continue
        b_f = []
        for i in f:
            if i not in vmap:
                vmap[i] = bm.verts.new(bverts[i])
            b_f.append(vmap[i])
        try:
            bm.faces.new(b_f)
        except ValueError:
            pass

    mat = _make_fabric_material("Dress_Body_Skin", skin_hex, roughness=0.58)
    body_obj = _make_mesh_object("Dress_MPFB2_Torso", bm, mat, smooth=True)

    # Measure key landmarks in unified BODY_SCALE = 0.1045 coordinates
    torso_pts = [p for p in bverts.values() if 1.20 <= p[2] <= 1.40 and abs(p[0]) <= 0.14]
    chest_front_y = min(p[1] for p in torso_pts) if torso_pts else -0.150
    neck_pts = [p for p in bverts.values() if 1.45 <= p[2] <= 1.49 and abs(p[0]) <= 0.08]
    neck_y = 0.5 * (min(p[1] for p in neck_pts) + max(p[1] for p in neck_pts)) if neck_pts else -0.025

    metrics = {
        "neck_top_z": 1.496,
        "neck_base_z": 1.450,
        "neck_center_y": neck_y,
        "shoulder_z": 1.418,
        "shoulder_half_w": 0.228,
        "chest_front_y": chest_front_y,
        "torso_center_y": -0.040,
    }
    return body_obj, metrics


def _build_dress_jacket(metrics: Dict[str, float], mat_jacket: bpy.types.Material) -> Tuple[bpy.types.Object, float]:
    """Build tailored matte wool single-breasted service jacket covering shoulders and upper torso."""
    cy = metrics["torso_center_y"]
    ny = metrics["neck_center_y"]
    front_y = metrics["chest_front_y"] - 0.018
    back_y = 0.078

    bm = bmesh.new()
    segs = 48
    slices = [
        (1.100, 0.178, front_y + 0.008, back_y - 0.012),
        (1.175, 0.184, front_y + 0.003, back_y - 0.006),
        (1.250, 0.192, front_y, back_y),
        (1.330, 0.204, front_y + 0.003, back_y + 0.004),
        (1.388, 0.232, front_y + 0.016, back_y + 0.002),
        (1.422, 0.224, front_y + 0.036, back_y - 0.010),
        (1.448, 0.138, ny - 0.072, ny + 0.068),
        (1.464, 0.076, ny - 0.068, ny + 0.062),
    ]
    rings = []
    for rz, half_w, fy, by in slices:
        rv = []
        ry_mid = 0.5 * (fy + by)
        ry_rad = 0.5 * (by - fy)
        for i in range(segs):
            ang = 2.0 * math.pi * i / segs
            ca = math.cos(ang)
            sa = math.sin(ang)
            rx = math.copysign(abs(ca) ** 0.82, ca) * half_w
            ry = ry_mid + math.copysign(abs(sa) ** 0.86, sa) * ry_rad
            # Open clean front V-notch above z = 1.298 revealing shirt bib & tie
            z_out = rz
            if sa < -0.72 and rz > 1.298:
                front_frac = max(0.0, (-sa - 0.72) / 0.28)
                if abs(rx) < 0.058:
                    z_out = min(z_out, 1.298 + 0.155 * (abs(rx) / 0.058) * (1.0 - 0.30 * front_frac))
            rv.append(bm.verts.new((rx, ry, z_out)))
        rings.append(rv)

    for r_idx in range(len(rings) - 1):
        r0 = rings[r_idx]
        r1 = rings[r_idx + 1]
        for i in range(segs):
            j = (i + 1) % segs
            bm.faces.new((r0[i], r0[j], r1[j], r1[i]))

    # Full tailored upper sleeves blending smoothly out of the shoulder cap
    for side in (-1.0, 1.0):
        s_rings = []
        sx_base = side * 0.218
        for sz, rx_s, ry_s, x_off in [
            (1.418, 0.052, 0.068, -side * 0.006),
            (1.375, 0.062, 0.075, side * 0.008),
            (1.260, 0.062, 0.072, side * 0.018),
            (1.100, 0.058, 0.066, side * 0.024),
        ]:
            srv = []
            for i in range(22):
                ang = 2.0 * math.pi * i / 22
                srv.append(bm.verts.new((sx_base + x_off + math.cos(ang) * rx_s, cy + 0.006 + math.sin(ang) * ry_s, sz)))
            s_rings.append(srv)
        # Cap top of sleeve dome so shoulder seam is completely closed
        top_center = bm.verts.new((sx_base - side * 0.012, cy + 0.006, 1.425))
        for i in range(22):
            j = (i + 1) % 22
            if side > 0:
                bm.faces.new((s_rings[0][i], s_rings[0][j], top_center))
            else:
                bm.faces.new((s_rings[0][j], s_rings[0][i], top_center))
        for r_idx in range(len(s_rings) - 1):
            r0 = s_rings[r_idx]
            r1 = s_rings[r_idx + 1]
            for i in range(22):
                j = (i + 1) % 22
                bm.faces.new((r0[i], r0[j], r1[j], r1[i]))

    # Single-breasted overlapping front placket
    _add_box_to_bm(bm, (0.008, front_y - 0.004, 1.198), (0.036, 0.008, 0.195))

    jacket_obj = _make_mesh_object("Dress_Jacket", bm, mat_jacket, smooth=True)
    mod_s = jacket_obj.modifiers.new("Solidify", "SOLIDIFY")
    mod_s.thickness = 0.005
    mod_s.offset = 1.0
    mod_sub = jacket_obj.modifiers.new("Subsurf", "SUBSURF")
    mod_sub.levels = 1
    mod_sub.render_levels = 2
    return jacket_obj, front_y


def _build_collar_and_lapels(metrics: Dict[str, float], front_y: float, mat_jacket: bpy.types.Material) -> List[bpy.types.Object]:
    """Build named collar, lapel_l, and lapel_r notched lapel meshes."""
    objs = []
    ny = metrics["neck_center_y"]

    bm_c = bmesh.new()
    segs = 28
    in_r = []
    out_r = []
    for i in range(segs + 1):
        ang = math.radians(-50.0 + 280.0 * (i / segs))
        ca = math.cos(ang)
        sa = math.sin(ang)
        in_r.append(bm_c.verts.new((ca * 0.068, ny + sa * 0.068, 1.472)))
        out_r.append(bm_c.verts.new((ca * 0.094, ny + sa * 0.090, 1.442)))
    for i in range(segs):
        bm_c.faces.new((in_r[i], in_r[i + 1], out_r[i + 1], out_r[i]))
    collar_obj = _make_mesh_object("collar", bm_c, mat_jacket, smooth=True)
    mod = collar_obj.modifiers.new("Solidify", "SOLIDIFY")
    mod.thickness = 0.0045
    objs.append(collar_obj)

    for side, name in ((1.0, "lapel_l"), (-1.0, "lapel_r")):
        bm = bmesh.new()
        pts = [
            (side * 0.012, front_y - 0.006, 1.296),
            (side * 0.058, front_y + 0.032, 1.442),
            (side * 0.096, front_y + 0.024, 1.428),
            (side * 0.075, front_y + 0.010, 1.404),
            (side * 0.090, front_y + 0.002, 1.390),
            (side * 0.050, front_y - 0.008, 1.302),
        ]
        vs = [bm.verts.new(p) for p in pts]
        bm.faces.new(vs if side > 0 else list(reversed(vs)))
        l_obj = _make_mesh_object(name, bm, mat_jacket, smooth=False)
        ms = l_obj.modifiers.new("Solidify", "SOLIDIFY")
        ms.thickness = 0.0055
        ms.offset = 1.0
        mb = l_obj.modifiers.new("Bevel", "BEVEL")
        mb.width = 0.0018
        mb.segments = 2
        objs.append(l_obj)

    return objs


def _build_shirt_and_tie(metrics: Dict[str, float], front_y: float) -> Tuple[bpy.types.Object, bpy.types.Object]:
    ny = metrics["neck_center_y"]
    mat_shirt = _make_fabric_material("Dress_Shirt_Mat", COL_SHIRT, roughness=0.82, weave_scale=180.0, bump_strength=0.06)
    mat_tie = _make_fabric_material("Dress_Tie_Mat", COL_TIE, roughness=0.86, weave_scale=210.0, bump_strength=0.08)

    # Shirt collar hugging the neck + seamless front shirt bib inside the jacket V
    bm_s = bmesh.new()
    segs = 32
    r_bot = []
    r_mid = []
    r_top = []
    for i in range(segs):
        ang = 2.0 * math.pi * i / segs
        ca = math.cos(ang)
        sa = math.sin(ang)
        front_amt = max(0.0, -sa)
        r_bot.append(bm_s.verts.new((ca * 0.082, ny + sa * 0.086 - 0.045 * front_amt, 1.416 - 0.025 * front_amt)))
        r_mid.append(bm_s.verts.new((ca * 0.066, ny + sa * 0.068 - 0.016 * front_amt, 1.450 - 0.008 * front_amt)))
        r_top.append(bm_s.verts.new((ca * 0.059, ny + sa * 0.062 - 0.012 * front_amt, 1.482 - 0.012 * (front_amt ** 2))))
    for i in range(segs):
        j = (i + 1) % segs
        bm_s.faces.new((r_bot[i], r_bot[j], r_mid[j], r_mid[i]))
        bm_s.faces.new((r_mid[i], r_mid[j], r_top[j], r_top[i]))

    # Full shirt bib panel behind tie extending all the way up into the collar band (zero gaps)
    bib_pts = [
        (-0.082, ny - 0.052, 1.472),
        (0.082, ny - 0.052, 1.472),
        (0.084, front_y + 0.014, 1.275),
        (-0.084, front_y + 0.014, 1.275),
    ]
    bm_s.faces.new([bm_s.verts.new(p) for p in bib_pts])

    # Crisp folded dress-shirt collar wings framing the tie knot
    for side in (-1.0, 1.0):
        c_pts = [
            (side * 0.004, ny - 0.073, 1.470),
            (side * 0.054, ny - 0.054, 1.480),
            (side * 0.056, front_y + 0.016, 1.432),
            (side * 0.016, front_y + 0.012, 1.440),
        ]
        cvs = [bm_s.verts.new(p) for p in c_pts]
        bm_s.faces.new(cvs if side > 0 else list(reversed(cvs)))
    shirt_obj = _make_mesh_object("Dress_Shirt", bm_s, mat_shirt, smooth=True)
    ms = shirt_obj.modifiers.new("Solidify", "SOLIDIFY")
    ms.thickness = 0.0035

    # Dark grey-green tie: neat four-in-hand knot under collar points + flat blade tucked into jacket V
    bm_t = bmesh.new()
    k_pts = [
        (-0.016, ny - 0.074, 1.464),
        (0.016, ny - 0.074, 1.464),
        (0.010, front_y + 0.010, 1.432),
        (-0.010, front_y + 0.010, 1.432),
    ]
    k_back = [(x, y + 0.014, z) for x, y, z in k_pts]
    vf = [bm_t.verts.new(p) for p in k_pts]
    vb = [bm_t.verts.new(p) for p in k_back]
    bm_t.faces.new(vf)
    bm_t.faces.new(list(reversed(vb)))
    for i in range(4):
        j = (i + 1) % 4
        bm_t.faces.new((vf[i], vb[i], vb[j], vf[j]))

    b_pts = [
        (-0.009, front_y + 0.011, 1.432),
        (0.009, front_y + 0.011, 1.432),
        (0.023, front_y + 0.004, 1.292),
        (-0.023, front_y + 0.004, 1.292),
    ]
    bf = [bm_t.verts.new(p) for p in b_pts]
    bm_t.faces.new(bf)
    tie_obj = _make_mesh_object("Dress_Tie", bm_t, mat_tie, smooth=False)
    mt = tie_obj.modifiers.new("Solidify", "SOLIDIFY")
    mt.thickness = 0.0045
    return shirt_obj, tie_obj


def _build_button(name: str, loc: Tuple[float, float, float], radius: float, mat: bpy.types.Material, rot_x_deg: float = 90.0) -> bpy.types.Object:
    bm = bmesh.new()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=20,
        radius1=radius,
        radius2=radius * 0.96,
        depth=0.0042,
    )
    obj = _make_mesh_object(name, bm, mat, smooth=True)
    obj.location = loc
    obj.rotation_euler = Euler((math.radians(rot_x_deg), 0.0, 0.0), "XYZ")
    return obj


def _build_epaulettes_and_pockets(
    metrics: Dict[str, float],
    front_y: float,
    mat_jacket: bpy.types.Material,
    mat_button: bpy.types.Material,
) -> Dict[str, float]:
    """Build 2 plain shoulder straps with buttons, 4 front buttons, and 2 flapped chest pockets."""
    ny = metrics["neck_center_y"]

    for idx, bz in enumerate((1.278, 1.226, 1.174, 1.122), start=1):
        _build_button(f"Dress_Button_Front_{idx}", (0.008, front_y - 0.011, bz), 0.0095, mat_button, rot_x_deg=90.0)

    for side, tag in ((1.0, "l"), (-1.0, "r")):
        bm = bmesh.new()
        _add_box_to_bm(bm, (0.0, 0.0, 0.0), (0.110, 0.042, 0.006))
        ep = _make_mesh_object(f"epaulette_{tag}", bm, mat_jacket, smooth=False)
        ep.location = (side * 0.148, ny - 0.008, 1.432)
        ep.rotation_euler = Euler((0.0, side * math.radians(8.0), 0.0), "XYZ")
        _build_button(
            f"Dress_Button_Epaulette_{tag}",
            (side * 0.102, ny - 0.008, 1.445),
            0.0062,
            mat_button,
            rot_x_deg=0.0,
        )

    # 2 flapped chest pockets (pocket_l = wearer's left = +X = viewer right)
    pocket_top_z = 1.312
    pocket_h = 0.118
    pocket_w = 0.108
    flap_h = 0.036
    pocket_center_z = pocket_top_z - 0.5 * pocket_h
    flap_center_z = pocket_top_z - 0.5 * flap_h
    pocket_x_abs = 0.098
    pocket_y = front_y - 0.003

    for side, name in ((1.0, "pocket_l"), (-1.0, "pocket_r")):
        bm = bmesh.new()
        # Patch pocket body
        _add_box_to_bm(bm, (side * pocket_x_abs, pocket_y, pocket_center_z), (pocket_w, 0.008, pocket_h))
        # Subtle central vertical pleat strip
        _add_box_to_bm(bm, (side * pocket_x_abs, pocket_y - 0.003, pocket_center_z - 0.012), (0.018, 0.004, pocket_h - 0.026))
        # Buttoned top flap standing slightly proud of patch
        _add_box_to_bm(bm, (side * pocket_x_abs, pocket_y - 0.005, flap_center_z), (pocket_w + 0.004, 0.007, flap_h))
        p_obj = _make_mesh_object(name, bm, mat_jacket, smooth=False)
        mb = p_obj.modifiers.new("Bevel", "BEVEL")
        mb.width = 0.0014
        mb.segments = 2
        _build_button(
            f"Dress_Button_{name}",
            (side * pocket_x_abs, pocket_y - 0.010, flap_center_z - 0.004),
            0.0062,
            mat_button,
            rot_x_deg=90.0,
        )

    return {
        "pocket_l_x": pocket_x_abs,
        "pocket_top_z": pocket_top_z,
        "jacket_front_y": front_y,
    }


def _build_ribbon_board(board_png_path: str, mount_info: Dict[str, float]) -> Optional[bpy.types.Object]:
    """Mount a physical 2 mm dark backing plate + RGBA ribbon board PNG 1.8 mm proud of left chest."""
    if not board_png_path or not os.path.exists(board_png_path):
        print(f"Ribbon board PNG not found or omitted: {board_png_path}")
        return None

    img = bpy.data.images.load(board_png_path, check_existing=True)
    img_w, img_h = img.size[0], img.size[1]
    # Infer row count from aspect (board_example_a: 2112x236 = 1 row; board_example_b: 2112x424 = 2 rows)
    rows = 2 if img_h >= 340 else 1
    cols = 3
    board_w = cols * BAR_W_M  # 0.105 m
    board_h = rows * BAR_H_M  # 0.010 m or 0.020 m

    cx = mount_info["pocket_l_x"]
    bottom_z = mount_info["pocket_top_z"] + BOARD_ABOVE_POCKET_M  # 8 mm above left pocket flap
    cz = bottom_z + 0.5 * board_h
    # Back face of plate stands exact 1.8 mm proud of the wool cloth
    plate_back_y = mount_info["jacket_front_y"] - BOARD_STANDOFF_M
    plate_front_y = plate_back_y - BOARD_THICKNESS_M

    # Dark backing plate (casts real crisp contact shadow onto wool jacket)
    bm_plate = bmesh.new()
    _add_box_to_bm(bm_plate, (cx, 0.5 * (plate_back_y + plate_front_y), cz), (board_w + 0.002, BOARD_THICKNESS_M, board_h + 0.002))
    mat_plate = _make_fabric_material("Dress_Ribbon_Plate_Mat", COL_PLATE, roughness=0.42, metallic=0.25)
    plate_obj = _make_mesh_object("Ribbon_Board_Plate", bm_plate, mat_plate, smooth=False)

    # Ribbon face quad with clean UV mapping + RGBA alpha transparency
    bm_face = bmesh.new()
    uv_layer = bm_face.loops.layers.uv.new("UVMap")
    # Small outer margin compensation so transparent outer border matches ribbons.json bar size
    aspect = img_w / max(1.0, float(img_h))
    quad_w = board_w * 1.02
    quad_h = quad_w / aspect
    fy = plate_front_y - 0.0003
    v0 = bm_face.verts.new((cx - 0.5 * quad_w, fy, cz - 0.5 * quad_h))
    v1 = bm_face.verts.new((cx + 0.5 * quad_w, fy, cz - 0.5 * quad_h))
    v2 = bm_face.verts.new((cx + 0.5 * quad_w, fy, cz + 0.5 * quad_h))
    v3 = bm_face.verts.new((cx - 0.5 * quad_w, fy, cz + 0.5 * quad_h))
    face = bm_face.faces.new((v0, v1, v2, v3))
    uvs = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
    for loop, uv in zip(face.loops, uvs):
        loop[uv_layer].uv = uv

    mat_rib = bpy.data.materials.new("Dress_Ribbon_Board_Mat")
    mat_rib.use_nodes = True
    nt = mat_rib.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (550, 0)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (220, 0)
    bsdf.inputs["Roughness"].default_value = 0.72
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.22

    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.location = (-220, 0)
    tex.image = img
    tex.extension = "CLIP"
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    nt.links.new(tex.outputs["Alpha"], bsdf.inputs["Alpha"])
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    face_obj = _make_mesh_object("Ribbon_Board_Face", bm_face, mat_rib, smooth=False)
    face_obj.parent = plate_obj
    return plate_obj


def _seat_head_on_neck(head_info: Dict[str, Any], metrics: Dict[str, float]) -> Dict[str, Any]:
    """Head is already built at native MPFB2 BODY_SCALE=0.1045; keep natural neck alignment."""
    return head_info


def _setup_dress_camera(head_info: Dict[str, Any], width: int, height: int, close_board: bool = False, mount_info: Optional[Dict[str, float]] = None) -> float:
    chin = head_info["chin"]
    head_top_z = head_info["head_max"].z
    cam_data = bpy.data.cameras.new("Dress_Camera")
    cam_data.lens = 85.0
    cam_data.sensor_width = 36.0
    cam_data.sensor_fit = "HORIZONTAL"
    cam_data.clip_start = 0.04
    cam_data.clip_end = 150.0
    sensor_h = 36.0 * (height / float(width))

    cam_obj = bpy.data.objects.new("Dress_Camera", cam_data)
    if close_board and mount_info is not None:
        # Angled macro close-up proving ribbon board sits proud of wool cloth with real shadow
        target = Vector((mount_info["pocket_l_x"], mount_info["jacket_front_y"] - 0.002, mount_info["pocket_top_z"] + 0.004))
        cam_dist = 0.42
        cam_obj.location = (target.x + 0.14, target.y - cam_dist, target.z + 0.065)
        cam_obj.rotation_euler = (target - cam_obj.location).to_track_quat("-Z", "Y").to_euler()
    else:
        # Top of head to just below chest pockets, camera level with the chin
        frame_bottom_z = 1.115
        frame_top_z = head_top_z + 0.045
        frame_h = frame_top_z - frame_bottom_z
        frame_mid_z = 0.5 * (frame_top_z + frame_bottom_z)
        cam_dist = frame_h * (85.0 / sensor_h)

        aspect_max = max(width, height)
        cam_data.shift_y = (frame_mid_z - chin.z) / frame_h * (height / float(aspect_max))
        cam_obj.location = (0.0, chin.y - cam_dist, chin.z)
        cam_obj.rotation_euler = Euler((math.radians(90.0), 0.0, 0.0), "XYZ")

    _link(cam_obj)
    bpy.context.scene.camera = cam_obj
    return cam_dist


def _setup_dress_lighting(head_info: Dict[str, Any], backdrop_hex: str, is_memorial: bool = False, close_board: bool = False) -> None:
    target = Vector((0.0, -0.06, head_info["chin"].z - 0.08))
    if close_board:
        target = Vector((0.10, -0.17, 1.27))

    def _area(name: str, loc, energy: float, size: float, col=(1.0, 1.0, 1.0)):
        ld = bpy.data.lights.new(name=name, type="AREA")
        ld.energy = energy
        ld.shape = "RECTANGLE" if size >= 0.4 else "DISK"
        ld.size = size
        ld.color = col
        lo = bpy.data.objects.new(name=name, object_data=ld)
        lo.location = loc
        lo.rotation_euler = (target - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
        _link(lo)

    if close_board:
        # Side-raking key light so the 1.8 mm board standoff casts a crisp real contact shadow
        _area("Dress_Key", (0.55, -0.45, 1.56), 24.0, 0.25, (1.0, 0.985, 0.96))
        _area("Dress_Fill", (-0.45, -0.58, 1.32), 5.5, 0.9, (0.94, 0.97, 1.0))
    else:
        key_e = 36.0 if not is_memorial else 32.0
        _area("Dress_Key", (-0.95, -1.75, 2.02), key_e, 1.15, (1.0, 0.985, 0.96))
        _area("Dress_Fill", (1.25, -1.65, 1.55), key_e * (0.22 if is_memorial else 0.30), 1.4, (0.94, 0.97, 1.0))
        _area("Dress_Rim", (0.75, 1.25, 2.15), key_e * 0.16, 0.95, (0.96, 0.98, 1.0))

    world = bpy.data.worlds.new("Dress_World")
    bpy.context.scene.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0.03, 0.03, 0.032, 1.0)
        bg.inputs["Strength"].default_value = 0.22 if is_memorial else 0.45

    # Flat backdrop behind uniform (camera ray only)
    bd_lin = pb.hex_to_linear(backdrop_hex)
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=2.6)
    mesh = bpy.data.meshes.new("Dress_Backdrop_Mesh")
    bm.to_mesh(mesh)
    bm.free()
    bd = bpy.data.objects.new("Dress_Backdrop", mesh)
    bd.location = (0.0, 1.45, 1.35)
    bd.rotation_euler = Euler((math.radians(90.0), 0.0, 0.0), "XYZ")
    _link(bd)

    mat = bpy.data.materials.new("Dress_Backdrop_Mat")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    emit = nt.nodes.new("ShaderNodeEmission")
    emit.inputs["Color"].default_value = (*bd_lin, 1.0)
    emit.inputs["Strength"].default_value = 1.0
    lp = nt.nodes.new("ShaderNodeLightPath")
    transp = nt.nodes.new("ShaderNodeBsdfTransparent")
    mix = nt.nodes.new("ShaderNodeMixShader")
    nt.links.new(lp.outputs["Is Camera Ray"], mix.inputs["Fac"])
    nt.links.new(transp.outputs["BSDF"], mix.inputs[1])
    nt.links.new(emit.outputs["Emission"], mix.inputs[2])
    nt.links.new(mix.outputs["Shader"], out.inputs["Surface"])
    bd.data.materials.append(mat)


def build_dress_scene(
    seed: int = 11,
    skin_tone: int = 2,
    iris: str = "brown",
    board_filename: Optional[str] = "board_example_a.png",
    backdrop_hex: str = "#6d7072",
    saturation_scale: float = 1.0,
    vignette_strength: float = 0.0,
    close_board: bool = False,
    samples: int = 64,
    width: int = 768,
    height: int = 960,
) -> Dict[str, Any]:
    """Assemble the complete dress uniform scene applying Portrait Stage 3."""
    pb.clear_scene()
    scene = bpy.context.scene

    stages_data = pb.load_stages()
    stage3_cfg = pb.get_stage_cfg(stages_data, 3)

    body_obj, metrics = load_mpfb2_upper_body(skin_hex="#c99f81" if skin_tone <= 2 else "#6f4a33")
    mat_jacket = _make_fabric_material("Dress_Jacket_Wool_Mat", COL_JACKET, roughness=0.90, weave_scale=240.0, bump_strength=0.18)
    mat_button = _make_fabric_material("Dress_Button_Mat", COL_BUTTON, roughness=0.55, metallic=0.35)

    jacket_obj, front_y = _build_dress_jacket(metrics, mat_jacket)
    _build_collar_and_lapels(metrics, front_y, mat_jacket)
    _build_shirt_and_tie(metrics, front_y)
    mount_info = _build_epaulettes_and_pockets(metrics, front_y, mat_jacket, mat_button)

    board_obj = None
    if board_filename:
        board_path = os.path.join(RIBBONS_DIR, board_filename)
        board_obj = _build_ribbon_board(board_path, mount_info)

    head_info = pb.build_soldier_head(seed=seed, skin_tone=skin_tone, iris=iris, include_cap=True, cut_y_dm=5.42)
    head_info = _seat_head_on_neck(head_info, metrics)

    cam_dist = _setup_dress_camera(head_info, width, height, close_board=close_board, mount_info=mount_info)
    pb.apply_portrait_stage(head_info, stage3_cfg, has_stubble=False, scar_cfg=None, cam_dist=cam_dist)

    _setup_dress_lighting(head_info, backdrop_hex=backdrop_hex, is_memorial=(vignette_strength > 0.0), close_board=close_board)
    pb.configure_cycles(scene, width, height, samples)
    pb.setup_compositor_grade(
        scene,
        saturation_scale=saturation_scale,
        cool_tint=(1.0, 1.0, 1.0),
        vignette_strength=vignette_strength,
    )
    return {
        "body": body_obj,
        "jacket": jacket_obj,
        "head_info": head_info,
        "board": board_obj,
        "mount_info": mount_info,
    }


def main() -> None:
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []
    out_path = os.path.join(HERE, "model.blend")
    for i, a in enumerate(argv):
        if a == "--out" and i + 1 < len(argv):
            out_path = argv[i + 1]
    build_dress_scene()
    bpy.ops.wm.save_as_mainfile(filepath=out_path)
    print(f"Saved dress uniform blend: {out_path}")


if __name__ == "__main__":
    main()
