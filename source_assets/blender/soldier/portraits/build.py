"""Build and stage helper module for cumulative soldier portraits (H3).

Imports head_lib from ../head and applies non-destructive wear-stage material
overlays, eye-gaze rotation, upper-lid pose, mouth-part shading, collar dust,
level eye-line framing (eyes exact 1/3 down from top), lighting, and AgX
compositor grading. Never mutates any of the 26 face shape slider values.
"""

from __future__ import annotations

import json
import math
import os
import sys
from typing import Any, Dict, Optional, Tuple

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
HEAD_DIR = os.path.normpath(os.path.join(HERE, "..", "head"))
if HEAD_DIR not in sys.path:
    sys.path.insert(0, HEAD_DIR)

STAGES_PATH = os.path.join(HERE, "stages.json")


def load_stages(path: str = STAGES_PATH) -> Dict[str, Any]:
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)


def get_stage_cfg(data: Dict[str, Any], stage_num: int) -> Dict[str, Any]:
    for s in data["stages"]:
        if int(s["stage"]) == int(stage_num):
            return s
    raise KeyError(f"Portrait stage {stage_num} not found in stages.json")


def srgb_to_linear(c: float) -> float:
    c = max(0.0, min(1.0, c))
    if c <= 0.04045:
        return c / 12.92
    return ((c + 0.055) / 1.055) ** 2.4


def hex_to_linear(hex_str: str) -> Tuple[float, float, float]:
    h = hex_str.lstrip("#")
    if len(h) != 6:
        raise ValueError(f"Expected #RRGGBB color, got {hex_str!r}")
    r = srgb_to_linear(int(h[0:2], 16) / 255.0)
    g = srgb_to_linear(int(h[2:4], 16) / 255.0)
    b = srgb_to_linear(int(h[4:6], 16) / 255.0)
    return (r, g, b)


def clear_scene() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)


def world_bbox(objs) -> Tuple[Vector, Vector]:
    mins = Vector((1e9, 1e9, 1e9))
    maxs = Vector((-1e9, -1e9, -1e9))
    found = False
    for obj in objs:
        if obj is None or obj.type != "MESH":
            continue
        found = True
        for corner in obj.bound_box:
            wc = obj.matrix_world @ Vector(corner)
            mins.x = min(mins.x, wc.x)
            mins.y = min(mins.y, wc.y)
            mins.z = min(mins.z, wc.z)
            maxs.x = max(maxs.x, wc.x)
            maxs.y = max(maxs.y, wc.y)
            maxs.z = max(maxs.z, wc.z)
    if not found:
        return Vector((-0.1, -0.1, 0.0)), Vector((0.1, 0.1, 0.25))
    return mins, maxs


def _collect_hierarchy(root_obj: bpy.types.Object):
    out = [root_obj]
    for ch in root_obj.children_recursive:
        out.append(ch)
    return out


def _as_vector(val: Any) -> Optional[Vector]:
    if val is None:
        return None
    if isinstance(val, Vector):
        return val.copy()
    if isinstance(val, (tuple, list)) and len(val) == 3:
        return Vector((float(val[0]), float(val[1]), float(val[2])))
    if hasattr(val, "matrix_world"):
        return val.matrix_world.translation.copy()
    return None


def inspect_head(res: Any) -> Dict[str, Any]:
    """Normalize head_lib.build_head(...) return (dict or bpy.types.Object)."""
    info: Dict[str, Any] = {
        "root": None,
        "head": None,
        "eye_l": None,
        "eye_r": None,
        "cap": None,
        "brow_l": None,
        "brow_r": None,
        "all_meshes": [],
        "eye_mid": None,
        "chin": None,
    }
    if isinstance(res, dict):
        info["root"] = res.get("root")
        info["head"] = res.get("head")
        info["eye_l"] = res.get("eye_l")
        info["eye_r"] = res.get("eye_r")
        info["cap"] = res.get("cap")
        info["brow_l"] = res.get("brow_l")
        info["brow_r"] = res.get("brow_r")
        info["eye_mid"] = _as_vector(res.get("eye_mid"))
        info["chin"] = _as_vector(res.get("chin"))
        seen = set()
        for v in res.values():
            if isinstance(v, bpy.types.Object):
                for o in _collect_hierarchy(v):
                    if o.type == "MESH" and o.name not in seen:
                        seen.add(o.name)
                        info["all_meshes"].append(o)
    elif isinstance(res, bpy.types.Object):
        info["root"] = res
        objs = _collect_hierarchy(res)
        for o in objs:
            if o.type != "MESH":
                continue
            info["all_meshes"].append(o)
            nl = o.name.lower()
            if info["eye_l"] is None and "eye" in nl and ("_l" in nl or ".l" in nl or "left" in nl):
                info["eye_l"] = o
            elif info["eye_r"] is None and "eye" in nl and ("_r" in nl or ".r" in nl or "right" in nl):
                info["eye_r"] = o
            elif info["cap"] is None and ("cap" in nl or "hat" in nl or "beanie" in nl):
                info["cap"] = o
            elif info["brow_l"] is None and "brow" in nl and ("_l" in nl or ".l" in nl or "left" in nl):
                info["brow_l"] = o
            elif info["brow_r"] is None and "brow" in nl and ("_r" in nl or ".r" in nl or "right" in nl):
                info["brow_r"] = o
            elif info["head"] is None and ("head" in nl or "face" in nl or "skull" in nl):
                info["head"] = o
        if info["head"] is None and info["all_meshes"]:
            info["head"] = max(info["all_meshes"], key=lambda o: len(o.data.vertices))
    else:
        raise TypeError(f"Unsupported head_lib.build_head return type: {type(res)!r}")

    bpy.context.view_layer.update()
    target_meshes = [info["head"]] if info["head"] is not None else info["all_meshes"]
    bmin, bmax = world_bbox(target_meshes)

    if info["eye_mid"] is None:
        if info["eye_l"] is not None and info["eye_r"] is not None:
            info["eye_mid"] = 0.5 * (
                info["eye_l"].matrix_world.translation + info["eye_r"].matrix_world.translation
            )
        else:
            info["eye_mid"] = Vector((0.5 * (bmin.x + bmax.x), bmin.y + 0.04, bmax.z - 0.125))

    if info["chin"] is None:
        info["chin"] = Vector((0.5 * (bmin.x + bmax.x), bmin.y + 0.02, info["eye_mid"].z - 0.118))

    # Measure cranium width/height strictly above the chin so shoulder vertices never inflate head_width
    chin_z = info["chin"].z
    cranium_pts = []
    if info["head"] is not None and info["head"].type == "MESH":
        mw = info["head"].matrix_world
        cranium_pts = [mw @ v.co for v in info["head"].data.vertices if (mw @ v.co).z >= chin_z - 0.004]
    if cranium_pts:
        cmin_x = min(p.x for p in cranium_pts)
        cmax_x = max(p.x for p in cranium_pts)
        cmin_y = min(p.y for p in cranium_pts)
        cmax_y = max(p.y for p in cranium_pts)
        cmax_z = max(p.z for p in cranium_pts)
        head_w = max(0.13, cmax_x - cmin_x)
        head_h = max(0.20, cmax_z - chin_z)
        info["head_min"] = Vector((cmin_x, cmin_y, chin_z))
        info["head_max"] = Vector((cmax_x, cmax_y, cmax_z))
        info["head_center_x"] = 0.5 * (cmin_x + cmax_x)
        info["front_y"] = cmin_y
    else:
        head_h = max(0.18, bmax.z - bmin.z)
        head_w = max(0.12, min(0.20, bmax.x - bmin.x))
        info["head_min"] = bmin
        info["head_max"] = bmax
        info["head_center_x"] = 0.5 * (bmin.x + bmax.x)
        info["front_y"] = bmin.y

    # Measure actual neck center Y and radius just below chin
    neck_pts = []
    if info["head"] is not None and info["head"].type == "MESH":
        mw = info["head"].matrix_world
        neck_pts = [
            mw @ v.co for v in info["head"].data.vertices
            if (chin_z - 0.042) <= (mw @ v.co).z <= (chin_z - 0.014) and abs((mw @ v.co).x) < 0.085
        ]
    if neck_pts:
        ny_min = min(p.y for p in neck_pts)
        ny_max = max(p.y for p in neck_pts)
        nx_max = max(abs(p.x - info["head_center_x"]) for p in neck_pts)
        info["neck_center_y"] = 0.5 * (ny_min + ny_max)
        info["neck_rx"] = max(0.056, nx_max + 0.004)
        info["neck_ry"] = max(0.060, 0.5 * (ny_max - ny_min) + 0.005)
    else:
        info["neck_center_y"] = info["front_y"] + 0.105
        info["neck_rx"] = 0.062
        info["neck_ry"] = 0.066

    info["head_height"] = head_h
    info["head_width"] = head_w
    return info


def build_soldier_head(
    seed: int,
    skin_tone: int,
    iris: str = "brown",
    include_cap: bool = True,
    cut_y_dm: float = 5.42,
    collection: Optional[bpy.types.Collection] = None,
) -> Dict[str, Any]:
    """Import head_lib dynamically and build one deterministic soldier head."""
    import head_lib as hl

    values = hl.random_values(seed)
    res = hl.build_head(
        values,
        skin_tone,
        iris=iris,
        seed=seed,
        collection=collection,
        include_cap=include_cap,
        cut_y_dm=cut_y_dm,
    )
    info = inspect_head(res)
    info["values"] = values
    info["seed"] = seed
    info["skin_tone"] = skin_tone
    info["iris"] = iris
    return info


def _link_object(obj: bpy.types.Object, collection: Optional[bpy.types.Collection]) -> None:
    col = collection if collection is not None else bpy.context.scene.collection
    if obj.name not in col.objects:
        col.objects.link(obj)


def _create_fatigues_collar_material(collar_hex: str, collar_dust: float, roughness: float) -> bpy.types.Material:
    mat = bpy.data.materials.new(name="Portrait_Fatigues_Collar")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (700, 0)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (400, 0)
    bsdf.inputs["Roughness"].default_value = min(0.98, roughness + 0.06 * collar_dust)
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.25

    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    tex_coord.location = (-750, 0)

    # Subtle fabric weave bump
    wave_u = nt.nodes.new("ShaderNodeTexWave")
    wave_u.location = (-480, -240)
    wave_u.wave_type = "BANDS"
    wave_u.bands_direction = "X"
    wave_u.inputs["Scale"].default_value = 140.0
    wave_u.inputs["Distortion"].default_value = 0.6
    nt.links.new(tex_coord.outputs["Object"], wave_u.inputs["Vector"])

    bump = nt.nodes.new("ShaderNodeBump")
    bump.location = (140, -240)
    bump.inputs["Strength"].default_value = 0.14
    bump.inputs["Distance"].default_value = 0.002
    nt.links.new(wave_u.outputs["Fac"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    # Dust trapped in creases via noise + Ambient Occlusion
    base_col = hex_to_linear(collar_hex)
    dust_col = hex_to_linear("#8f8371")
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.location = (-480, 120)
    noise.inputs["Scale"].default_value = 34.0
    noise.inputs["Detail"].default_value = 6.0
    noise.inputs["Roughness"].default_value = 0.65
    nt.links.new(tex_coord.outputs["Object"], noise.inputs["Vector"])

    ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
    ao.location = (-480, 300)
    ao.samples = 8
    ao.inputs["Distance"].default_value = 0.035

    inv_ao = nt.nodes.new("ShaderNodeMath")
    inv_ao.location = (-260, 240)
    inv_ao.operation = "SUBTRACT"
    inv_ao.inputs[0].default_value = 1.0
    nt.links.new(ao.outputs["AO"], inv_ao.inputs[1])

    mul_noise = nt.nodes.new("ShaderNodeMath")
    mul_noise.location = (-100, 180)
    mul_noise.operation = "MULTIPLY"
    nt.links.new(inv_ao.outputs["Value"], mul_noise.inputs[0])
    nt.links.new(noise.outputs["Fac"], mul_noise.inputs[1])

    mul_amt = nt.nodes.new("ShaderNodeMath")
    mul_amt.location = (50, 180)
    mul_amt.operation = "MULTIPLY"
    mul_amt.inputs[1].default_value = max(0.0, min(1.0, collar_dust * 1.4))
    nt.links.new(mul_noise.outputs["Value"], mul_amt.inputs[0])

    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.location = (220, 120)
    mix.inputs["A"].default_value = (*base_col, 1.0)
    mix.inputs["B"].default_value = (*dust_col, 1.0)
    nt.links.new(mul_amt.outputs["Value"], mix.inputs["Factor"])
    nt.links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])

    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat


def build_fatigues_collar(
    head_info: Dict[str, Any],
    collar_hex: str = "#5c6455",
    collar_dust: float = 0.0,
    roughness: float = 0.88,
    collection: Optional[bpy.types.Collection] = None,
) -> bpy.types.Object:
    """Build a snug grey-green military fatigues tunic and folded collar under the head."""
    chin = head_info["chin"]
    cx = head_info["head_center_x"]
    nrx = float(head_info.get("neck_rx", 0.062))
    nry = float(head_info.get("neck_ry", 0.066))
    neck_y = float(head_info.get("neck_center_y", head_info["front_y"] + 0.105))
    top_z = chin.z - 0.022
    bottom_z = top_z - 0.27

    bm = bmesh.new()
    # Dark crew-neck undershirt visible just inside the front collar V-notch
    segs = 40
    rings = [
        (bottom_z, 0.255, 0.145, -0.022),
        (top_z - 0.165, 0.248, 0.138, -0.020),
        (top_z - 0.095, 0.232, 0.122, -0.014),
        (top_z - 0.055, 0.168, 0.098, -0.008),
        (top_z - 0.026, nrx * 1.18, nry * 1.14, -0.003),
        (top_z, nrx * 1.08, nry * 1.06, 0.000),
    ]
    ring_verts = []
    for rz, rx, ry, y_shift in rings:
        rv = []
        for i in range(segs):
            ang = 2.0 * math.pi * i / segs
            ca = math.cos(ang)
            sa = math.sin(ang)
            front_amt = max(0.0, -sa)
            z_drop = 0.0
            if rz > top_z - 0.055:
                frac = (rz - (top_z - 0.055)) / 0.055
                z_drop = 0.032 * frac * (front_amt ** 3)
            # Squared military shoulder profile on lower rings
            px = math.copysign(abs(ca) ** 0.85, ca) * rx if rx > 0.15 else ca * rx
            py = math.copysign(abs(sa) ** 0.88, sa) * ry if rx > 0.15 else sa * ry
            rv.append(bm.verts.new((cx + px, neck_y + y_shift + py, rz - z_drop)))
        ring_verts.append(rv)

    for r_idx in range(len(ring_verts) - 1):
        r0 = ring_verts[r_idx]
        r1 = ring_verts[r_idx + 1]
        for i in range(segs):
            j = (i + 1) % segs
            bm.faces.new((r0[i], r0[j], r1[j], r1[i]))

    # Neat folded tunic collar band hugging the neck
    flap_top_z = top_z
    flap_outer_verts = []
    flap_inner_verts = []
    for i in range(segs):
        ang = 2.0 * math.pi * i / segs
        ca = math.cos(ang)
        sa = math.sin(ang)
        front_amt = max(0.0, -sa)
        z_drop = 0.034 * (front_amt ** 3)
        rx_in = nrx * 1.08
        ry_in = nry * 1.06
        rx_out = rx_in + 0.024 + 0.012 * (front_amt ** 2)
        ry_out = ry_in + 0.020 + 0.014 * (front_amt ** 2)
        vi = bm.verts.new((cx + ca * rx_in, neck_y + sa * ry_in, flap_top_z - z_drop))
        vo = bm.verts.new((cx + ca * rx_out, neck_y + sa * ry_out, flap_top_z - 0.034 - z_drop * 0.55))
        flap_inner_verts.append(vi)
        flap_outer_verts.append(vo)

    for i in range(segs):
        j = (i + 1) % segs
        bm.faces.new((flap_inner_verts[i], flap_inner_verts[j], flap_outer_verts[j], flap_outer_verts[i]))

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new("Portrait_Fatigues_Collar_Mesh")
    bm.to_mesh(mesh)
    bm.free()

    for poly in mesh.polygons:
        poly.use_smooth = True

    obj = bpy.data.objects.new("Portrait_Fatigues_Collar", mesh)
    mod_solid = obj.modifiers.new(name="Thickness", type="SOLIDIFY")
    mod_solid.thickness = 0.004
    mod_solid.offset = 1.0
    mod_sub = obj.modifiers.new(name="Subsurf", type="SUBSURF")
    mod_sub.levels = 1
    mod_sub.render_levels = 2

    mat = _create_fatigues_collar_material(collar_hex, collar_dust, roughness)
    obj.data.materials.append(mat)
    _link_object(obj, collection)
    return obj


def _make_gaussian_mask(nt, coord_out, center: Tuple[float, float, float], radii: Tuple[float, float, float], loc=(0, 0)):
    """Return a float socket computing exp(-0.5 * sum(((p - c) / r)^2))."""
    x0, y0 = loc
    sub = nt.nodes.new("ShaderNodeVectorMath")
    sub.location = (x0, y0)
    sub.operation = "SUBTRACT"
    sub.inputs[1].default_value = center
    nt.links.new(coord_out, sub.inputs[0])

    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    sep.location = (x0 + 160, y0)
    nt.links.new(sub.outputs["Vector"], sep.inputs["Vector"])

    # Normalize each component by radius and square
    sq_nodes = []
    for idx, (comp, rad) in enumerate(zip(("X", "Y", "Z"), radii)):
        div = nt.nodes.new("ShaderNodeMath")
        div.location = (x0 + 320, y0 + (1 - idx) * 100)
        div.operation = "DIVIDE"
        div.inputs[1].default_value = max(0.001, rad)
        nt.links.new(sep.outputs[comp], div.inputs[0])

        sq = nt.nodes.new("ShaderNodeMath")
        sq.location = (x0 + 470, y0 + (1 - idx) * 100)
        sq.operation = "POWER"
        sq.inputs[1].default_value = 2.0
        nt.links.new(div.outputs["Value"], sq.inputs[0])
        sq_nodes.append(sq)

    add1 = nt.nodes.new("ShaderNodeMath")
    add1.location = (x0 + 620, y0 + 40)
    add1.operation = "ADD"
    nt.links.new(sq_nodes[0].outputs["Value"], add1.inputs[0])
    nt.links.new(sq_nodes[1].outputs["Value"], add1.inputs[1])

    add2 = nt.nodes.new("ShaderNodeMath")
    add2.location = (x0 + 760, y0)
    add2.operation = "ADD"
    nt.links.new(add1.outputs["Value"], add2.inputs[0])
    nt.links.new(sq_nodes[2].outputs["Value"], add2.inputs[1])

    neg = nt.nodes.new("ShaderNodeMath")
    neg.location = (x0 + 900, y0)
    neg.operation = "MULTIPLY"
    neg.inputs[1].default_value = -0.5
    nt.links.new(add2.outputs["Value"], neg.inputs[0])

    expn = nt.nodes.new("ShaderNodeMath")
    expn.location = (x0 + 1040, y0)
    expn.operation = "EXPONENT"
    nt.links.new(neg.outputs["Value"], expn.inputs[0])
    return expn.outputs["Value"]


def _mix_rgba(nt, a_sock_or_val, b_col_lin, fac_sock, scale: float, loc=(0, 0)):
    """Mix RGBA color A toward B using fac_sock * scale."""
    x0, y0 = loc
    mul = nt.nodes.new("ShaderNodeMath")
    mul.location = (x0, y0 - 100)
    mul.operation = "MULTIPLY"
    mul.use_clamp = True
    mul.inputs[1].default_value = max(0.0, min(1.0, scale))
    nt.links.new(fac_sock, mul.inputs[0])

    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.location = (x0 + 160, y0)
    if isinstance(a_sock_or_val, tuple):
        mix.inputs["A"].default_value = (*a_sock_or_val[:3], 1.0)
    else:
        nt.links.new(a_sock_or_val, mix.inputs["A"])
    mix.inputs["B"].default_value = (*b_col_lin[:3], 1.0)
    nt.links.new(mul.outputs["Value"], mix.inputs["Factor"])
    return mix.outputs["Result"]


def _get_skin_material(head_obj: Optional[bpy.types.Object]) -> Optional[bpy.types.Material]:
    if head_obj is None or head_obj.type != "MESH" or not head_obj.data.materials:
        return None
    for mat in head_obj.data.materials:
        if mat and mat.use_nodes and "cap" not in mat.name.lower() and "eye" not in mat.name.lower():
            return mat
    return head_obj.data.materials[0]


def _apply_skin_wear_nodes(
    head_info: Dict[str, Any],
    stage_cfg: Dict[str, Any],
    has_stubble: bool,
    scar_cfg: Optional[Dict[str, Any]],
) -> None:
    head_obj = head_info.get("head")
    mat = _get_skin_material(head_obj)
    if mat is None:
        return

    nt = mat.node_tree
    bsdf = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if bsdf is None:
        return

    # Find current Base Color input (socket or default)
    base_in = bsdf.inputs["Base Color"]
    if base_in.is_linked:
        cur_col = base_in.links[0].from_socket
        nt.links.remove(base_in.links[0])
    else:
        c = base_in.default_value
        cur_col = (float(c[0]), float(c[1]), float(c[2]))

    # Use world-space position so overlays match exact eye_mid / chin / cheek coordinates
    geom = nt.nodes.new("ShaderNodeNewGeometry")
    geom.location = (-2200, 600)
    pos = geom.outputs["Position"]

    eye_mid = head_info["eye_mid"]
    chin = head_info["chin"]
    hw = head_info["head_width"]
    hh = head_info["head_height"]
    fy = head_info["front_y"]
    cx = head_info["head_center_x"]
    ez = eye_mid.z
    cz = chin.z

    # High-frequency skin grime/line breakup noise
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.location = (-1950, 900)
    noise.inputs["Scale"].default_value = 95.0
    noise.inputs["Detail"].default_value = 6.0
    noise.inputs["Roughness"].default_value = 0.65
    nt.links.new(pos, noise.inputs["Vector"])

    # Stage 2: subtle dirt smudge on wearer's left cheek (+X_bl)
    smudge = float(stage_cfg.get("smudge_left_cheek", 0.0))
    if smudge > 0.0:
        cheek_m = _make_gaussian_mask(
            nt,
            pos,
            center=(cx + 0.24 * hw, fy + 0.032, cz + 0.42 * (ez - cz)),
            radii=(0.15 * hw, 0.08, 0.022),
            loc=(-1900, 200),
        )
        mod_n = nt.nodes.new("ShaderNodeMath")
        mod_n.location = (-680, 220)
        mod_n.operation = "MULTIPLY"
        nt.links.new(cheek_m, mod_n.inputs[0])
        nt.links.new(noise.outputs["Fac"], mod_n.inputs[1])
        cur_col = _mix_rgba(nt, cur_col, hex_to_linear("#4d3f32"), mod_n.outputs["Value"], smudge * 0.85, loc=(-480, 260))

    # Stage 2: thin line of dust along brow under cap
    brow_dust = float(stage_cfg.get("brow_dust", 0.0))
    if brow_dust > 0.0:
        brow_m = _make_gaussian_mask(
            nt,
            pos,
            center=(cx, fy + 0.030, ez + 0.22 * hh),
            radii=(0.36 * hw, 0.09, 0.012),
            loc=(-1900, -140),
        )
        mod_b = nt.nodes.new("ShaderNodeMath")
        mod_b.location = (-680, -120)
        mod_b.operation = "MULTIPLY"
        nt.links.new(brow_m, mod_b.inputs[0])
        nt.links.new(noise.outputs["Fac"], mod_b.inputs[1])
        cur_col = _mix_rgba(nt, cur_col, hex_to_linear("#5b4e40"), mod_b.outputs["Value"], brow_dust * 0.80, loc=(-480, -80))

    # Stage 3: weathered skin redness + rougher surface + fine crow's-feet
    weather_red = float(stage_cfg.get("weather_redness", 0.0))
    if weather_red > 0.0:
        w_m = _make_gaussian_mask(
            nt,
            pos,
            center=(cx, fy + 0.028, cz + 0.62 * (ez - cz)),
            radii=(0.35 * hw, 0.11, 0.24 * hh),
            loc=(-1900, -480),
        )
        cur_col = _mix_rgba(nt, cur_col, hex_to_linear("#9c4f44"), w_m, weather_red * 0.32, loc=(-480, -420))

    rough_add = float(stage_cfg.get("roughness_add", 0.0))
    if rough_add > 0.0:
        r_in = bsdf.inputs["Roughness"]
        if r_in.is_linked:
            r_src = r_in.links[0].from_socket
            nt.links.remove(r_in.links[0])
            r_math = nt.nodes.new("ShaderNodeMath")
            r_math.operation = "ADD"
            r_math.use_clamp = True
            r_math.inputs[1].default_value = rough_add
            r_math.location = (-200, -900)
            nt.links.new(r_src, r_math.inputs[0])
            nt.links.new(r_math.outputs["Value"], r_in)
        else:
            r_in.default_value = min(0.95, float(r_in.default_value) + rough_add)

    # Bump chain accumulator for eye-corner lines, brow furrow lines, and healed scar
    bump_total = None

    def _accum_bump(sock, strength: float):
        nonlocal bump_total
        mul = nt.nodes.new("ShaderNodeMath")
        mul.operation = "MULTIPLY"
        mul.inputs[1].default_value = strength
        nt.links.new(sock, mul.inputs[0])
        if bump_total is None:
            bump_total = mul.outputs["Value"]
        else:
            add = nt.nodes.new("ShaderNodeMath")
            add.operation = "ADD"
            nt.links.new(bump_total, add.inputs[0])
            nt.links.new(mul.outputs["Value"], add.inputs[1])
            bump_total = add.outputs["Value"]

    eye_lines = float(stage_cfg.get("eye_corner_lines", 0.0))
    if eye_lines > 0.0:
        wave_cf = nt.nodes.new("ShaderNodeTexWave")
        wave_cf.location = (-1200, -820)
        wave_cf.wave_type = "BANDS"
        wave_cf.bands_direction = "Z"
        wave_cf.inputs["Scale"].default_value = 260.0
        wave_cf.inputs["Distortion"].default_value = 1.4
        nt.links.new(pos, wave_cf.inputs["Vector"])
        for side in (-1.0, 1.0):
            m_cf = _make_gaussian_mask(
                nt,
                pos,
                center=(cx + side * 0.29 * hw, fy + 0.042, ez),
                radii=(0.08 * hw, 0.06, 0.011),
                loc=(-1900, -820 - int(side > 0) * 320),
            )
            prod = nt.nodes.new("ShaderNodeMath")
            prod.operation = "MULTIPLY"
            nt.links.new(m_cf, prod.inputs[0])
            nt.links.new(wave_cf.outputs["Fac"], prod.inputs[1])
            cur_col = _mix_rgba(nt, cur_col, hex_to_linear("#3a2a22"), prod.outputs["Value"], eye_lines * 0.42, loc=(-480, -760))
            _accum_bump(prod.outputs["Value"], -0.35 * eye_lines)

    # Stage 4: darker tired skin under eyes
    under_eye = float(stage_cfg.get("under_eye_dark", 0.0))
    if under_eye > 0.0:
        for side in (-1.0, 1.0):
            m_ue = _make_gaussian_mask(
                nt,
                pos,
                center=(cx + side * 0.18 * hw, fy + 0.032, ez - 0.013),
                radii=(0.11 * hw, 0.07, 0.0085),
                loc=(-1900, -1480 - int(side > 0) * 320),
            )
            cur_col = _mix_rgba(nt, cur_col, hex_to_linear("#352427"), m_ue, under_eye * 0.58, loc=(-480, -1100))

    # Stage 4: hollower-looking cheeks purely through shading (zero mesh change)
    cheek_hollow = float(stage_cfg.get("cheek_hollow_shade", 0.0))
    if cheek_hollow > 0.0:
        for side in (-1.0, 1.0):
            m_ch = _make_gaussian_mask(
                nt,
                pos,
                center=(cx + side * 0.28 * hw, fy + 0.048, cz + 0.34 * (ez - cz)),
                radii=(0.13 * hw, 0.09, 0.022),
                loc=(-1900, -2120 - int(side > 0) * 320),
            )
            cur_col = _mix_rgba(nt, cur_col, hex_to_linear("#2e211b"), m_ch, cheek_hollow * 0.34, loc=(-480, -1420))

    # Stage 4: day's stubble shadow on jaw (enabled only if has_stubble is True)
    stubble = float(stage_cfg.get("stubble", 0.0)) if has_stubble else 0.0
    if stubble > 0.0:
        jaw_m = _make_gaussian_mask(
            nt,
            pos,
            center=(cx, fy + 0.045, cz + 0.20 * (ez - cz)),
            radii=(0.30 * hw, 0.10, 0.038),
            loc=(-1900, -2760),
        )
        stb_n = nt.nodes.new("ShaderNodeTexNoise")
        stb_n.location = (-1200, -2760)
        stb_n.inputs["Scale"].default_value = 950.0
        stb_n.inputs["Detail"].default_value = 2.0
        nt.links.new(pos, stb_n.inputs["Vector"])

        stb_prod = nt.nodes.new("ShaderNodeMath")
        stb_prod.operation = "MULTIPLY"
        nt.links.new(jaw_m, stb_prod.inputs[0])
        nt.links.new(stb_n.outputs["Fac"], stb_prod.inputs[1])
        cur_col = _mix_rgba(nt, cur_col, hex_to_linear("#1d1a18"), stb_prod.outputs["Value"], stubble * 0.68, loc=(-480, -1740))

    # Stage 5: two vertical frown creases between brows
    brow_furrow = float(stage_cfg.get("brow_furrow_lines", 0.0))
    if brow_furrow > 0.0:
        for side in (-1.0, 1.0):
            m_bf = _make_gaussian_mask(
                nt,
                pos,
                center=(cx + side * 0.008, fy + 0.024, ez + 0.026),
                radii=(0.0028, 0.05, 0.015),
                loc=(-1900, -3100 - int(side > 0) * 320),
            )
            cur_col = _mix_rgba(nt, cur_col, hex_to_linear("#35261f"), m_bf, brow_furrow * 0.55, loc=(-480, -2060))
            _accum_bump(m_bf, -0.60 * brow_furrow)

    # Event mark: 3 cm pale healed scar (#dfc7b6) obliquely through outer end of wearer's left brow (+X_bl)
    if scar_cfg:
        length_m = float(scar_cfg.get("length_m", 0.03))
        width_m = float(scar_cfg.get("width_m", 0.0026))
        angle_rad = math.radians(float(scar_cfg.get("angle_deg", -28.0)))
        scar_col = hex_to_linear(scar_cfg.get("color_hex", "#dfc7b6"))
        indent = float(scar_cfg.get("indent_strength", 0.35))

        mapping = nt.nodes.new("ShaderNodeMapping")
        mapping.location = (-1600, -3700)
        mapping.inputs["Location"].default_value = (-(cx + 0.24 * hw), -(fy + 0.030), -(ez + 0.023))
        mapping.inputs["Rotation"].default_value = (0.0, angle_rad, 0.0)
        nt.links.new(pos, mapping.inputs["Vector"])

        scar_m = _make_gaussian_mask(
            nt,
            mapping.outputs["Vector"],
            center=(0.0, 0.0, 0.0),
            radii=(0.5 * length_m, 0.05, 0.5 * width_m),
            loc=(-1400, -3700),
        )
        cur_col = _mix_rgba(nt, cur_col, scar_col, scar_m, 0.92, loc=(-480, -2380))
        _accum_bump(scar_m, -indent)

    # Stage 1 subtle mouth-part shadow line at exact lip cleft (ez - 0.0752 m)
    mouth_part_mm = float(stage_cfg.get("mouth_part_mm", 0.0))
    if mouth_part_mm > 0.0:
        mouth_z = ez - 0.0752
        m_mp = _make_gaussian_mask(
            nt,
            pos,
            center=(cx, fy + 0.014, mouth_z),
            radii=(0.11 * hw, 0.018, max(0.0009, 0.0004 * mouth_part_mm)),
            loc=(-1900, -4050),
        )
        cur_col = _mix_rgba(nt, cur_col, hex_to_linear("#261514"), m_mp, 0.55, loc=(-480, -2680))

    if isinstance(cur_col, tuple):
        base_in.default_value = (*cur_col, 1.0)
    else:
        nt.links.new(cur_col, base_in)

    if bump_total is not None:
        bump_node = nt.nodes.new("ShaderNodeBump")
        bump_node.location = (180, -600)
        bump_node.inputs["Strength"].default_value = 0.45
        bump_node.inputs["Distance"].default_value = 0.0025
        nt.links.new(bump_total, bump_node.inputs["Height"])
        norm_in = bsdf.inputs["Normal"]
        if norm_in.is_linked:
            prev_n = norm_in.links[0].from_socket
            nt.links.remove(norm_in.links[0])
            nt.links.new(prev_n, bump_node.inputs["Normal"])
        nt.links.new(bump_node.outputs["Normal"], norm_in)


def _apply_brow_scar_gap(head_info: Dict[str, Any], scar_cfg: Optional[Dict[str, Any]]) -> None:
    """Break the left eyebrow mesh/material along the healed scar line when requested."""
    if not scar_cfg or not scar_cfg.get("brow_gap", True):
        return
    brow_l = head_info.get("brow_l")
    if brow_l is None or brow_l.type != "MESH" or not brow_l.data.materials:
        return
    mat = brow_l.data.materials[0]
    if not mat or not mat.use_nodes:
        return
    nt = mat.node_tree
    bsdf = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if bsdf is None or "Alpha" not in bsdf.inputs:
        return
    eye_mid = head_info["eye_mid"]
    hw = head_info["head_width"]
    fy = head_info["front_y"]
    cx = head_info["head_center_x"]
    ez = eye_mid.z
    width_m = float(scar_cfg.get("width_m", 0.0026))
    angle_rad = math.radians(float(scar_cfg.get("angle_deg", -28.0)))

    geom = nt.nodes.new("ShaderNodeNewGeometry")
    mapping = nt.nodes.new("ShaderNodeMapping")
    mapping.inputs["Location"].default_value = (-(cx + 0.24 * hw), -(fy + 0.030), -(ez + 0.023))
    mapping.inputs["Rotation"].default_value = (0.0, angle_rad, 0.0)
    nt.links.new(geom.outputs["Position"], mapping.inputs["Vector"])

    gap_m = _make_gaussian_mask(nt, mapping.outputs["Vector"], (0.0, 0.0, 0.0), (0.015, 0.05, width_m * 0.7))
    inv = nt.nodes.new("ShaderNodeMath")
    inv.operation = "SUBTRACT"
    inv.use_clamp = True
    inv.inputs[0].default_value = 1.0
    nt.links.new(gap_m, inv.inputs[1])
    nt.links.new(inv.outputs["Value"], bsdf.inputs["Alpha"])


def _apply_eye_gaze(head_info: Dict[str, Any], stage_cfg: Dict[str, Any], cam_dist: float) -> None:
    """Rotate eye objects for yaw and vergence (parallel gaze at focus_distance_m=100)."""
    eye_l = head_info.get("eye_l")
    eye_r = head_info.get("eye_r")
    yaw_deg = float(stage_cfg.get("gaze_yaw_deg", 0.0))
    focus_d = stage_cfg.get("focus_distance_m")
    if focus_d is None:
        focus_d = max(0.5, cam_dist)
    else:
        focus_d = float(focus_d)

    # Inter-pupillary distance estimate from actual eye positions
    if eye_l is not None and eye_r is not None:
        ipd = (eye_l.matrix_world.translation - eye_r.matrix_world.translation).length
    else:
        ipd = 0.063

    # Positive convergence turns left eye (+X) inward toward -X (negative yaw), right eye opposite
    conv_rad = math.atan2(0.5 * ipd, max(0.5, focus_d)) if focus_d < 50.0 else 0.0
    yaw_rad = math.radians(yaw_deg)

    if eye_l is not None:
        eye_l.rotation_euler = Euler((0.0, 0.0, yaw_rad - conv_rad), "XYZ")
    if eye_r is not None:
        eye_r.rotation_euler = Euler((0.0, 0.0, yaw_rad + conv_rad), "XYZ")


def apply_portrait_stage(
    head_info: Dict[str, Any],
    stage_cfg: Dict[str, Any],
    has_stubble: bool = True,
    scar_cfg: Optional[Dict[str, Any]] = None,
    cam_dist: float = 1.6,
) -> None:
    """Apply wear-stage overlays, gaze, and scar mark without altering face sliders."""
    _apply_skin_wear_nodes(head_info, stage_cfg, has_stubble=has_stubble, scar_cfg=scar_cfg)
    _apply_brow_scar_gap(head_info, scar_cfg=scar_cfg)
    _apply_eye_gaze(head_info, stage_cfg, cam_dist=cam_dist)

    # Subtle lid openness cue via any upper lid objects if present in head_lib
    lid_open = float(stage_cfg.get("lid_open", 0.0))
    if abs(lid_open) > 1e-4:
        for obj in head_info.get("all_meshes", []):
            nl = obj.name.lower()
            if "upper" in nl and "lid" in nl:
                obj.location.z += lid_open * 0.004


def setup_portrait_camera(
    head_info: Dict[str, Any],
    lens_mm: float = 85.0,
    width: int = 768,
    height: int = 960,
    eye_y_norm_from_top: float = 1.0 / 3.0,
    framing_height_m: Optional[float] = None,
) -> Tuple[bpy.types.Object, float]:
    """Place a level 85 mm camera at eye height so eyes sit exact 1/3 from top."""
    eye_mid = head_info["eye_mid"]
    head_h = head_info["head_height"]
    sensor_w = 36.0
    sensor_h = sensor_w * (height / float(width))

    # Show full head + cap + collar + shoulders neatly
    frame_h = framing_height_m if framing_height_m is not None else head_h * 1.88
    cam_dist = frame_h * (lens_mm / sensor_h)

    cam_data = bpy.data.cameras.new("Portrait_Camera")
    cam_data.lens = lens_mm
    cam_data.sensor_width = sensor_w
    cam_data.sensor_fit = "HORIZONTAL"
    cam_data.clip_start = 0.05
    cam_data.clip_end = 150.0

    # Blender shift_y shifts the sensor window in fractions of the largest image dimension (height here).
    # For a level camera aimed at Z = eye_z, putting the eyes at y_norm from top (1/3) means shifting
    # the optical center DOWN in image space by (0.5 - y_norm) of the frame height.
    aspect_max = max(width, height)
    cam_data.shift_y = -(0.5 - eye_y_norm_from_top) * (height / float(aspect_max))

    cam_obj = bpy.data.objects.new("Portrait_Camera", cam_data)
    cam_obj.location = (eye_mid.x, eye_mid.y - cam_dist, eye_mid.z)
    # Level, facing straight +Y (Euler X=90 deg, Y=0, Z=0)
    cam_obj.rotation_euler = Euler((math.radians(90.0), 0.0, 0.0), "XYZ")
    bpy.context.scene.collection.objects.link(cam_obj)
    bpy.context.scene.camera = cam_obj
    return cam_obj, cam_dist


def _add_area_light(name: str, loc: Tuple[float, float, float], target: Vector, energy: float, size: float, color=(1.0, 1.0, 1.0)):
    ld = bpy.data.lights.new(name=name, type="AREA")
    ld.energy = energy
    ld.shape = "DISK" if size < 0.4 else "RECTANGLE"
    ld.size = size
    ld.color = color
    lo = bpy.data.objects.new(name=name, object_data=ld)
    lo.location = loc
    direction = target - Vector(loc)
    lo.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(lo)
    return lo


def setup_portrait_lighting(head_info: Dict[str, Any], stage_cfg: Dict[str, Any]) -> None:
    """Create stage-driven key, fill, rim lights and flat tone-matched backdrop."""
    target = head_info["eye_mid"] + Vector((0.0, 0.02, -0.02))
    az = math.radians(float(stage_cfg["key_azimuth_deg"]))
    el = math.radians(float(stage_cfg["key_elevation_deg"]))
    key_energy = float(stage_cfg.get("key_energy", 40.0))
    key_size = float(stage_cfg.get("key_size_m", 1.0))
    fill_ratio = float(stage_cfg.get("fill_ratio", 0.50))
    rim_ratio = float(stage_cfg.get("rim_ratio", 0.18))
    dist = 2.0

    # Key light on camera-left (+X_bl for azimuth > 0? Keep negative X = viewer left)
    kx = target.x - dist * math.cos(el) * math.sin(az)
    ky = target.y - dist * math.cos(el) * math.cos(az)
    kz = target.z + dist * math.sin(el)
    _add_area_light("Portrait_Key", (kx, ky, kz), target, key_energy, key_size, (1.0, 0.985, 0.96))

    # Opposite soft fill
    fx = target.x + 1.9 * math.cos(math.radians(8.0)) * math.sin(math.radians(38.0))
    fy = target.y - 1.9 * math.cos(math.radians(8.0)) * math.cos(math.radians(38.0))
    fz = target.z + 0.15
    _add_area_light("Portrait_Fill", (fx, fy, fz), target, key_energy * fill_ratio, 1.5, (0.94, 0.97, 1.0))

    # Subtle rear-top rim separation
    _add_area_light(
        "Portrait_Rim",
        (target.x + 0.85, target.y + 1.35, target.z + 0.95),
        target,
        key_energy * rim_ratio,
        0.9,
        (0.96, 0.98, 1.0),
    )

    # Low neutral world so shadows stay crisp in Stage 5 and Stage 6
    world = bpy.data.worlds.new("Portrait_World")
    bpy.context.scene.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0.04, 0.04, 0.042, 1.0)
        bg.inputs["Strength"].default_value = 0.25 if fill_ratio <= 0.15 else 0.55

    # Flat backdrop plane behind head with emission set to exact backdrop_hex (camera-ray only)
    bd_lin = hex_to_linear(stage_cfg["backdrop_hex"])
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=2.2)
    mesh = bpy.data.meshes.new("Portrait_Backdrop_Mesh")
    bm.to_mesh(mesh)
    bm.free()
    bd = bpy.data.objects.new("Portrait_Backdrop", mesh)
    bd.location = (target.x, target.y + 1.6, target.z - 0.1)
    bd.rotation_euler = Euler((math.radians(90.0), 0.0, 0.0), "XYZ")
    bpy.context.scene.collection.objects.link(bd)

    mat = bpy.data.materials.new("Portrait_Backdrop_Mat")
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


def configure_cycles(scene: bpy.types.Scene, width: int, height: int, samples: int) -> None:
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = int(samples)
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.02
    scene.cycles.use_denoising = True
    try:
        scene.cycles.denoiser = "OPENIMAGEDENOISE"
    except Exception:
        pass
    scene.render.resolution_x = int(width)
    scene.render.resolution_y = int(height)
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "AgX"
    try:
        scene.view_settings.look = "None"
    except Exception:
        pass
    scene.view_settings.exposure = 0.0


def setup_compositor_grade(
    scene: bpy.types.Scene,
    saturation_scale: float = 1.0,
    cool_tint: Tuple[float, float, float] = (1.0, 1.0, 1.0),
    vignette_strength: float = 0.0,
) -> None:
    """Apply optional saturation drain, subtle cool tint, and quiet corner vignette."""
    if abs(saturation_scale - 1.0) < 1e-4 and all(abs(c - 1.0) < 1e-4 for c in cool_tint) and vignette_strength <= 1e-4:
        scene.use_nodes = False
        return

    scene.use_nodes = True
    nt = scene.node_tree
    nt.nodes.clear()

    rl = nt.nodes.new("CompositorNodeRLayers")
    rl.location = (-500, 0)
    cur = rl.outputs["Image"]

    if abs(saturation_scale - 1.0) >= 1e-4:
        hsv = nt.nodes.new("CompositorNodeHueSat")
        hsv.location = (-240, 0)
        hsv.inputs["Saturation"].default_value = max(0.0, min(2.0, saturation_scale))
        nt.links.new(cur, hsv.inputs["Image"])
        cur = hsv.outputs["Image"]

    if any(abs(c - 1.0) >= 1e-4 for c in cool_tint):
        bal = nt.nodes.new("CompositorNodeColorBalance")
        bal.location = (0, 0)
        bal.correction_method = "LIFT_GAMMA_GAIN"
        bal.gain = (float(cool_tint[0]), float(cool_tint[1]), float(cool_tint[2]))
        nt.links.new(cur, bal.inputs["Image"])
        cur = bal.outputs["Image"]

    if vignette_strength > 1e-4:
        mask = nt.nodes.new("CompositorNodeEllipseMask")
        mask.location = (-240, -260)
        mask.width = 0.88
        mask.height = 0.94
        blur = nt.nodes.new("CompositorNodeBlur")
        blur.location = (-40, -260)
        blur.filter_type = "GAUSS"
        blur.size_x = 180
        blur.size_y = 220
        nt.links.new(mask.outputs["Mask"], blur.inputs["Image"])

        map_v = nt.nodes.new("CompositorNodeMapRange")
        map_v.location = (140, -260)
        map_v.use_clamp = True
        map_v.inputs["From Min"].default_value = 0.0
        map_v.inputs["From Max"].default_value = 1.0
        map_v.inputs["To Min"].default_value = max(0.25, 1.0 - vignette_strength)
        map_v.inputs["To Max"].default_value = 1.0
        nt.links.new(blur.outputs["Image"], map_v.inputs["Value"])

        mix = nt.nodes.new("CompositorNodeMixRGB")
        mix.blend_type = "MULTIPLY"
        mix.location = (320, 0)
        mix.inputs["Fac"].default_value = 1.0
        nt.links.new(cur, mix.inputs[1])
        nt.links.new(map_v.outputs["Value"], mix.inputs[2])
        cur = mix.outputs["Image"]

    comp = nt.nodes.new("CompositorNodeComposite")
    comp.location = (560, 0)
    nt.links.new(cur, comp.inputs["Image"])


def build_portrait_scene(
    seed: int = 11,
    skin_tone: int = 2,
    iris: str = "brown",
    has_stubble: bool = True,
    stage_num: int = 1,
    scar_cfg: Optional[Dict[str, Any]] = None,
    samples: Optional[int] = None,
    width: Optional[int] = None,
    height: Optional[int] = None,
) -> Dict[str, Any]:
    """Build a complete portrait scene for one soldier and one wear stage."""
    data = load_stages()
    rc = data["render"]
    ac = data["attire"]
    stage_cfg = get_stage_cfg(data, stage_num)

    w = int(width or rc["width"])
    h = int(height or rc["height"])
    spp = int(samples or rc["samples_default"])

    clear_scene()
    scene = bpy.context.scene

    head_info = build_soldier_head(
        seed=seed,
        skin_tone=skin_tone,
        iris=iris,
        include_cap=True,
    )
    collar_obj = build_fatigues_collar(
        head_info,
        collar_hex=ac["collar_hex"],
        collar_dust=float(stage_cfg.get("collar_dust", 0.0)),
        roughness=float(ac["collar_roughness"]),
    )
    _, cam_dist = setup_portrait_camera(
        head_info,
        lens_mm=float(rc["lens_mm"]),
        width=w,
        height=h,
        eye_y_norm_from_top=float(rc["eye_y_norm_from_top"]),
    )
    apply_portrait_stage(
        head_info,
        stage_cfg,
        has_stubble=has_stubble,
        scar_cfg=scar_cfg,
        cam_dist=cam_dist,
    )
    setup_portrait_lighting(head_info, stage_cfg)
    configure_cycles(scene, w, h, spp)
    setup_compositor_grade(
        scene,
        saturation_scale=float(stage_cfg.get("saturation_scale", 1.0)),
        cool_tint=tuple(stage_cfg.get("cool_tint", [1.0, 1.0, 1.0])),
    )
    return {
        "head_info": head_info,
        "collar": collar_obj,
        "stage_cfg": stage_cfg,
        "cam_dist": cam_dist,
    }


def _parse_args():
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []
    out_path = os.path.join(HERE, "model.blend")
    stage_num = 1
    seed = 11
    tone = 2
    for i, a in enumerate(argv):
        if a == "--out" and i + 1 < len(argv):
            out_path = argv[i + 1]
        elif a == "--stage" and i + 1 < len(argv):
            stage_num = int(argv[i + 1])
        elif a == "--seed" and i + 1 < len(argv):
            seed = int(argv[i + 1])
        elif a == "--tone" and i + 1 < len(argv):
            tone = int(argv[i + 1])
    return out_path, stage_num, seed, tone


def main() -> None:
    out_path, stage_num, seed, tone = _parse_args()
    build_portrait_scene(seed=seed, skin_tone=tone, stage_num=stage_num)
    bpy.ops.wm.save_as_mainfile(filepath=out_path)
    print(f"Saved portrait blend: {out_path} (seed={seed}, tone={tone}, stage={stage_num})")


if __name__ == "__main__":
    main()
