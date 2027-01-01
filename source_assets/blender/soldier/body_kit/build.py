"""Builds the H1 soldier in full kit from MPFB2 CC0 body data and saves model.blend.

Run from anywhere:
  blender -b --python "<full path>/build.py"

Writes:
  model.blend  (collections: `model` visible)
  size.json    (scale check metadata)
  soldier.dem  (DEM1 v1 skinned mesh + 24 Hz procedural clips via rig_lib)
"""
import math
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
HEAD_DIR = os.path.normpath(os.path.join(HERE, "..", "head"))
BLENDER_DIR = os.path.normpath(os.path.join(HERE, "..", ".."))
SCALE_DIR = os.path.normpath(os.path.join(HERE, "..", "..", "..", "scale"))

for p in (HEAD_DIR, BLENDER_DIR, SCALE_DIR):
    if p not in sys.path:
        sys.path.insert(0, p)

import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

import head_lib as hl
import rig_lib
import scale_lib as sl

NAME = "soldier"
SHEET = sl.thing(NAME)
TARGET_HEIGHT = float(SHEET["height_m"])  # 1.80 m
TARGET_WIDTH = float(SHEET["width_m"])    # 0.70 m
TARGET_DEPTH = float(SHEET["depth_m"])    # 0.45 m
FOOTPRINT = tuple(SHEET["footprint"])     # (1, 1)


def _hex_lin(hex_str: str):
    h = hex_str.strip().lstrip("#")

    def s2l(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return (s2l(int(h[0:2], 16) / 255.0), s2l(int(h[2:4], 16) / 255.0), s2l(int(h[4:6], 16) / 255.0), 1.0)


def make_cloth_mat(name: str, hex_col: str, roughness: float = 0.88, wear_dust: bool = False):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nodes, links = nt.nodes, nt.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    out.location = (560, 0)
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (260, 0)
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Specular IOR Level"].default_value = 0.25
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    base = _hex_lin(hex_col)
    tc = nodes.new("ShaderNodeTexCoord")
    tc.location = (-560, 0)

    weave = nodes.new("ShaderNodeTexNoise")
    weave.location = (-340, -180)
    weave.inputs["Scale"].default_value = 340.0
    weave.inputs["Detail"].default_value = 4.0
    weave.inputs["Roughness"].default_value = 0.65
    links.new(tc.outputs["Object"], weave.inputs["Vector"])

    if wear_dust:
        macro = nodes.new("ShaderNodeTexNoise")
        macro.location = (-340, 140)
        macro.inputs["Scale"].default_value = 9.0
        macro.inputs["Detail"].default_value = 5.0
        links.new(tc.outputs["Object"], macro.inputs["Vector"])

        ramp = nodes.new("ShaderNodeMapRange")
        ramp.location = (-120, 140)
        ramp.inputs["From Min"].default_value = 0.48
        ramp.inputs["From Max"].default_value = 0.82
        ramp.inputs["To Min"].default_value = 0.0
        ramp.inputs["To Max"].default_value = 0.28
        ramp.clamp = True
        links.new(macro.outputs["Fac"], ramp.inputs["Value"])

        mix = nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.location = (60, 140)
        mix.inputs["A"].default_value = base
        mix.inputs["B"].default_value = (
            base[0] * 1.18 + 0.025,
            base[1] * 1.12 + 0.02,
            base[2] * 0.98 + 0.015,
            1.0,
        )
        links.new(ramp.outputs["Result"], mix.inputs["Factor"])
        links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    else:
        bsdf.inputs["Base Color"].default_value = base

    bump = nodes.new("ShaderNodeBump")
    bump.location = (40, -180)
    bump.inputs["Strength"].default_value = 0.11
    bump.inputs["Distance"].default_value = 0.0012
    links.new(weave.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def make_matte_mat(name: str, hex_col: str, roughness: float = 0.65, metallic: float = 0.0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = _hex_lin(hex_col)
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Specular IOR Level"].default_value = 0.38
    return mat


def _rot_around_pivot(pt: Vector, pivot: Vector, euler_xyz) -> Vector:
    rm = Euler(euler_xyz, "XYZ").to_matrix()
    return pivot + rm @ (pt - pivot)


def _smoothstep(edge0: float, edge1: float, x: float) -> float:
    if edge1 == edge0:
        return 1.0 if x >= edge1 else 0.0
    t = max(0.0, min(1.0, (x - edge0) / (edge1 - edge0)))
    return t * t * (3.0 - 2.0 * t)


def _pose_body_verts(verts_obj, jc_obj, scale: float):
    """Pose base.obj body vertices from relaxed A-pose into standing alert pose."""

    def to_bl(p):
        return hl.obj_to_blender(p[0], p[1], p[2], scale=scale)

    sh_l = to_bl(jc_obj["joint-l-shoulder"])
    sh_r = to_bl(jc_obj["joint-r-shoulder"])
    el_l = to_bl(jc_obj["joint-l-elbow"])
    el_r = to_bl(jc_obj["joint-r-elbow"])
    hip_l = to_bl(jc_obj["joint-l-upper-leg"])
    hip_r = to_bl(jc_obj["joint-r-upper-leg"])
    knee_l = to_bl(jc_obj["joint-l-knee"])
    knee_r = to_bl(jc_obj["joint-r-knee"])

    sh_rot_l = (math.radians(22.0), math.radians(40.0), math.radians(-14.0))
    sh_rot_r = (math.radians(18.0), math.radians(-42.0), math.radians(12.0))
    el_l_posed = _rot_around_pivot(el_l, sh_l, sh_rot_l)
    el_r_posed = _rot_around_pivot(el_r, sh_r, sh_rot_r)

    posed = []
    for vx, vy, vz in verts_obj:
        p = to_bl((vx, vy, vz))

        if p.z < hip_l.z + 0.08:
            leg_w = 1.0 - _smoothstep(hip_l.z - 0.14, hip_l.z + 0.05, p.z)
            if p.x > 0.02:
                p_rot = _rot_around_pivot(p, hip_l, (0.0, math.radians(-5.2), 0.0))
                p = p.lerp(p_rot, leg_w)
                kw = 1.0 - _smoothstep(knee_l.z - 0.06, knee_l.z + 0.06, p.z)
                p_k = _rot_around_pivot(p, knee_l, (math.radians(-2.5), 0.0, 0.0))
                p = p.lerp(p_k, kw * 0.6)
            elif p.x < -0.02:
                p_rot = _rot_around_pivot(p, hip_r, (0.0, math.radians(5.2), 0.0))
                p = p.lerp(p_rot, leg_w)
                kw = 1.0 - _smoothstep(knee_r.z - 0.06, knee_r.z + 0.06, p.z)
                p_k = _rot_around_pivot(p, knee_r, (math.radians(-2.5), 0.0, 0.0))
                p = p.lerp(p_k, kw * 0.6)

        p_orig = to_bl((vx, vy, vz))
        if p_orig.x > sh_l.x - 0.03 and p_orig.z > hip_l.z - 0.05 and p_orig.z < sh_l.z + 0.12:
            w_sh = _smoothstep(sh_l.x - 0.02, sh_l.x + 0.07, p_orig.x)
            p_upper = _rot_around_pivot(p, sh_l, sh_rot_l)
            p = p.lerp(p_upper, w_sh)
            w_el = _smoothstep(el_l.x - 0.04, el_l.x + 0.06, p_orig.x)
            p_fore = _rot_around_pivot(p, el_l_posed, (math.radians(28.0), math.radians(24.0), math.radians(-38.0)))
            p = p.lerp(p_fore, w_el)
        elif p_orig.x < sh_r.x + 0.03 and p_orig.z > hip_r.z - 0.05 and p_orig.z < sh_r.z + 0.12:
            w_sh = _smoothstep(sh_r.x + 0.02, sh_r.x - 0.07, p_orig.x)
            p_upper = _rot_around_pivot(p, sh_r, sh_rot_r)
            p = p.lerp(p_upper, w_sh)
            w_el = _smoothstep(el_r.x + 0.04, el_r.x - 0.06, p_orig.x)
            p_fore = _rot_around_pivot(p, el_r_posed, (math.radians(34.0), math.radians(-18.0), math.radians(44.0)))
            p = p.lerp(p_fore, w_el)

        posed.append(p)

    min_z = min(p.z for p in posed)
    dz = -min_z if abs(min_z) > 1e-5 else 0.0
    if dz != 0.0:
        posed = [Vector((p.x, p.y, p.z + dz)) for p in posed]

    joints_world = {
        "pelvis": Vector((0.0, 0.0, 0.5 * (hip_l.z + hip_r.z) + dz)),
        "spine": Vector((0.0, 0.0, 1.12 + dz)),
        "chest": Vector((0.0, 0.0, 1.32 + dz)),
        "head": Vector((0.0, -0.01, 1.52 + dz)),
        "arm_l": Vector((sh_l.x, sh_l.y, sh_l.z + dz)),
        "forearm_l": Vector((el_l_posed.x, el_l_posed.y, el_l_posed.z + dz)),
        "arm_r": Vector((sh_r.x, sh_r.y, sh_r.z + dz)),
        "forearm_r": Vector((el_r_posed.x, el_r_posed.y, el_r_posed.z + dz)),
        "thigh_l": Vector((hip_l.x, hip_l.y, hip_l.z + dz)),
        "shin_l": Vector((knee_l.x - 0.035, knee_l.y, knee_l.z + dz)),
        "foot_l": Vector((knee_l.x - 0.045, 0.0, 0.09 + dz)),
        "thigh_r": Vector((hip_r.x, hip_r.y, hip_r.z + dz)),
        "shin_r": Vector((knee_r.x + 0.035, knee_r.y, knee_r.z + dz)),
        "foot_r": Vector((knee_r.x + 0.045, 0.0, 0.09 + dz)),
    }
    return posed, joints_world


def _make_joint(name: str, world_pos: Vector, parent_obj, parent_world: Vector, coll):
    j = bpy.data.objects.new(name, None)
    j.empty_display_type = "PLAIN_AXES"
    j.empty_display_size = 0.05
    j.location = world_pos - parent_world
    j.parent = parent_obj
    coll.objects.link(j)
    return j


def _build_body_subset(
    name: str,
    posed_verts,
    faces_raw,
    face_pred,
    coll,
    mat,
    parent,
    parent_world: Vector,
    normal_offset_m: float = 0.0,
    decimate_ratio: float = 0.44,
):
    kept = [f for f in faces_raw if face_pred(f)]
    if not kept:
        return None
    remap = {}
    nv = []
    nf = []
    for f in kept:
        row = []
        for vi in f:
            idx = remap.get(vi)
            if idx is None:
                idx = len(nv)
                remap[vi] = idx
                pw = posed_verts[vi] - parent_world
                nv.append((pw.x, pw.y, pw.z))
            row.append(idx)
        nf.append(row)

    mesh = bpy.data.meshes.new(name + "_mesh")
    mesh.from_pydata(nv, [], nf)
    mesh.update()

    if normal_offset_m != 0.0:
        for v in mesh.vertices:
            v.co = v.co + v.normal * normal_offset_m
        mesh.update()

    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(mat)
    obj.parent = parent
    coll.objects.link(obj)

    if decimate_ratio < 0.99 and len(mesh.polygons) >= 32:
        dec = obj.modifiers.new("decimate", "DECIMATE")
        dec.ratio = decimate_ratio
    return obj


def _add_bevel_box(name, size_xyz, world_loc_xyz, rot_deg, mat, parent, parent_world: Vector, coll, bevel_w=0.008, segs=2):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Diagonal((size_xyz[0], size_xyz[1], size_xyz[2], 1.0)))
    if bevel_w > 0.0:
        bmesh.ops.bevel(
            bm,
            geom=list(bm.edges),
            offset=bevel_w,
            segments=segs,
            profile=0.5,
            affect="EDGES",
            clamp_overlap=True,
        )
    mesh = bpy.data.meshes.new(name + "_mesh")
    bm.to_mesh(mesh)
    bm.free()
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    obj = bpy.data.objects.new(name, mesh)
    obj.location = Vector(world_loc_xyz) - parent_world
    obj.rotation_euler = Euler([math.radians(a) for a in rot_deg], "XYZ")
    obj.data.materials.append(mat)
    obj.parent = parent
    coll.objects.link(obj)
    return obj


def _add_cyl(name, radius, depth, world_loc_xyz, rot_deg, mat, parent, parent_world: Vector, coll, verts=14):
    bm = bmesh.new()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=verts,
        radius1=radius,
        radius2=radius,
        depth=depth,
    )
    mesh = bpy.data.meshes.new(name + "_mesh")
    bm.to_mesh(mesh)
    bm.free()
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    obj = bpy.data.objects.new(name, mesh)
    obj.location = Vector(world_loc_xyz) - parent_world
    obj.rotation_euler = Euler([math.radians(a) for a in rot_deg], "XYZ")
    obj.data.materials.append(mat)
    obj.parent = parent
    coll.objects.link(obj)
    return obj


def _add_helmet(head_joint, head_world: Vector, coll, skull_center: Vector, head_top_z: float, mat_cover, mat_strap, mat_rail):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=22, v_segments=14, radius=1.0)
    to_del = []
    for v in bm.verts:
        x, y, z = v.co.x, v.co.y, v.co.z
        cut = -0.22 if y < -0.20 else (-0.48 if y > 0.25 else -0.36)
        if z < cut:
            to_del.append(v)
        else:
            flare = 1.0 + 0.06 * max(0.0, (-z - 0.05) * 2.0)
            v.co.x *= 0.120 * flare
            v.co.y *= 0.142 * flare
            v.co.z *= 0.118
            wr = 0.0022 * math.sin(18.0 * x + 9.0 * y) * math.cos(14.0 * z)
            v.co.x += wr
            v.co.y += wr
    bmesh.ops.delete(bm, geom=to_del, context="VERTS")

    mesh = bpy.data.meshes.new("kevlar_cover_mesh")
    bm.to_mesh(mesh)
    bm.free()
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))

    shell = bpy.data.objects.new("kevlar_cover", mesh)
    shell.location = Vector((skull_center.x, skull_center.y + 0.006, head_top_z + 0.015 - 0.118)) - head_world
    shell.data.materials.append(mat_cover)
    sol = shell.modifiers.new("shell_thick", "SOLIDIFY")
    sol.thickness = 0.009
    sol.offset = 1.0
    shell.parent = head_joint
    coll.objects.link(shell)

    for side, sgn in (("l", 1.0), ("r", -1.0)):
        _add_bevel_box(
            f"chin_strap_{side}",
            (0.012, 0.008, 0.132),
            (skull_center.x + sgn * 0.072, skull_center.y - 0.032, head_top_z - 0.145),
            (18.0, sgn * -22.0, 0.0),
            mat_strap,
            head_joint,
            head_world,
            coll,
            bevel_w=0.002,
            segs=1,
        )
        _add_bevel_box(
            f"rail_mount_{side}",
            (0.014, 0.072, 0.022),
            (skull_center.x + sgn * 0.120, skull_center.y - 0.004, head_top_z - 0.082),
            (0.0, 0.0, sgn * 8.0),
            mat_rail,
            head_joint,
            head_world,
            coll,
            bevel_w=0.002,
            segs=1,
        )
    return shell


def _add_rifle_placeholder(parent, parent_world: Vector, coll, mat_rifle):
    gun_world = Vector((-0.03, -0.175, 1.16))
    gun_root = bpy.data.objects.new("carbine_assy", None)
    gun_root.empty_display_type = "PLAIN_AXES"
    gun_root.empty_display_size = 0.04
    gun_root.location = gun_world - parent_world
    gun_root.rotation_euler = Euler((math.radians(-14.0), math.radians(40.0), math.radians(-6.0)), "XYZ")
    gun_root.parent = parent
    coll.objects.link(gun_root)

    zero = Vector((0.0, 0.0, 0.0))
    _add_bevel_box("carbine_stock", (0.22, 0.036, 0.075), (-0.25, 0.0, -0.010), (0, 0, 0), mat_rifle, gun_root, zero, coll, 0.004, 1)
    _add_bevel_box("carbine_receiver", (0.22, 0.046, 0.068), (-0.03, 0.0, 0.006), (0, 0, 0), mat_rifle, gun_root, zero, coll, 0.004, 1)
    _add_bevel_box("carbine_handguard", (0.24, 0.042, 0.052), (0.20, 0.0, 0.008), (0, 0, 0), mat_rifle, gun_root, zero, coll, 0.004, 1)
    _add_cyl("carbine_barrel", 0.011, 0.22, (0.38, 0.0, 0.012), (0, 90, 0), mat_rifle, gun_root, zero, coll, verts=10)
    _add_bevel_box("carbine_grip", (0.036, 0.028, 0.098), (-0.11, 0.0, -0.062), (0, -18, 0), mat_rifle, gun_root, zero, coll, 0.003, 1)
    _add_bevel_box("carbine_mag", (0.054, 0.028, 0.135), (0.03, 0.0, -0.088), (0, 10, 0), mat_rifle, gun_root, zero, coll, 0.003, 1)
    return gun_root


def _total_world_bounds(objs):
    depsgraph = bpy.context.evaluated_depsgraph_get()
    xs, ys, zs = [], [], []
    for o in objs:
        if o.type != "MESH":
            continue
        eo = o.evaluated_get(depsgraph)
        me = eo.to_mesh()
        for v in me.vertices:
            w = eo.matrix_world @ v.co
            xs.append(w.x)
            ys.append(w.y)
            zs.append(w.z)
        eo.to_mesh_clear()
    return (min(xs), max(xs)), (min(ys), max(ys)), (min(zs), max(zs))


def _total_triangles(objs):
    depsgraph = bpy.context.evaluated_depsgraph_get()
    tris = 0
    for o in objs:
        if o.type != "MESH":
            continue
        eo = o.evaluated_get(depsgraph)
        me = eo.to_mesh()
        me.calc_loop_triangles()
        tris += len(me.loop_triangles)
        eo.to_mesh_clear()
    return tris


def main():
    sl.reset_scene()
    model_coll = bpy.data.collections.new("model")
    bpy.context.scene.collection.children.link(model_coll)

    root = bpy.data.objects.new(NAME, None)
    root.empty_display_type = "PLAIN_AXES"
    root.empty_display_size = 0.1
    model_coll.objects.link(root)
    zero = Vector((0.0, 0.0, 0.0))

    data = hl.load_base_obj()
    base_verts = data["verts"]
    group_faces = data["group_faces"]
    jc = data["joint_centers"]

    scale = hl.BODY_SCALE
    posed, jw = _pose_body_verts(base_verts, jc, scale=scale)

    j_pelvis = _make_joint("pelvis", jw["pelvis"], root, zero, model_coll)
    j_spine = _make_joint("spine", jw["spine"], j_pelvis, jw["pelvis"], model_coll)
    j_chest = _make_joint("chest", jw["chest"], j_spine, jw["spine"], model_coll)
    j_head = _make_joint("head", jw["head"], j_chest, jw["chest"], model_coll)

    j_arm_l = _make_joint("arm_l", jw["arm_l"], j_chest, jw["chest"], model_coll)
    j_fore_l = _make_joint("forearm_l", jw["forearm_l"], j_arm_l, jw["arm_l"], model_coll)
    j_arm_r = _make_joint("arm_r", jw["arm_r"], j_chest, jw["chest"], model_coll)
    j_fore_r = _make_joint("forearm_r", jw["forearm_r"], j_arm_r, jw["arm_r"], model_coll)

    j_thigh_l = _make_joint("thigh_l", jw["thigh_l"], j_pelvis, jw["pelvis"], model_coll)
    j_shin_l = _make_joint("shin_l", jw["shin_l"], j_thigh_l, jw["thigh_l"], model_coll)
    j_foot_l = _make_joint("foot_l", jw["foot_l"], j_shin_l, jw["shin_l"], model_coll)

    j_thigh_r = _make_joint("thigh_r", jw["thigh_r"], j_pelvis, jw["pelvis"], model_coll)
    j_shin_r = _make_joint("shin_r", jw["shin_r"], j_thigh_r, jw["thigh_r"], model_coll)
    j_foot_r = _make_joint("foot_r", jw["foot_r"], j_shin_r, jw["shin_r"], model_coll)

    mat_fatigues = make_cloth_mat("fatigues_mat", "#5c6455", roughness=0.88, wear_dust=True)
    mat_carrier = make_cloth_mat("carrier_mat", "#4b5245", roughness=0.86, wear_dust=True)
    mat_belt = make_cloth_mat("belt_mat", "#3c4137", roughness=0.84, wear_dust=False)
    mat_strap = make_cloth_mat("strap_mat", "#3b3e38", roughness=0.84, wear_dust=False)
    mat_gear_dark = make_matte_mat("gear_dark_mat", "#2f3133", roughness=0.76)
    mat_rail = make_matte_mat("rail_mat", "#2b2d2c", roughness=0.58, metallic=0.25)
    mat_boots = make_matte_mat("boots_mat", "#2a2622", roughness=0.78)
    mat_rifle = make_matte_mat("rifle_mat", "#282b2d", roughness=0.54, metallic=0.35)
    mat_skin = hl._build_skin_material(
        "soldier_skin_mat",
        hl.resolve_skin_tone(3),
        head_center_obj_bl=hl.obj_to_blender(0.0, 7.28, 1.24, scale=scale),
        scale=scale,
    )
    mat_eye = hl._build_eye_material("soldier_eye_mat", hl.IRIS_COLOURS["brown"])

    def _fmean(f):
        n = float(len(f))
        return (
            sum(base_verts[vi][0] for vi in f) / n,
            sum(base_verts[vi][1] for vi in f) / n,
            sum(base_verts[vi][2] for vi in f) / n,
        )

    body_faces = group_faces["body"]

    _build_body_subset("face_mesh", posed, body_faces, lambda f: _fmean(f)[1] >= 5.75, model_coll, mat_skin, j_head, jw["head"], 0.0, 0.45)
    _build_body_subset("jacket_chest", posed, body_faces, lambda f: (0.72 <= _fmean(f)[1] < 5.75) and (abs(_fmean(f)[0]) < 1.65), model_coll, mat_fatigues, j_chest, jw["chest"], 0.008, 0.42)
    _build_body_subset("sleeve_upper_l", posed, body_faces, lambda f: (0.72 <= _fmean(f)[1] < 5.75) and (1.65 <= _fmean(f)[0] < 2.85), model_coll, mat_fatigues, j_arm_l, jw["arm_l"], 0.008, 0.44)
    _build_body_subset("sleeve_fore_l", posed, body_faces, lambda f: (0.72 <= _fmean(f)[1] < 5.75) and (2.85 <= _fmean(f)[0] < 4.02), model_coll, mat_fatigues, j_fore_l, jw["forearm_l"], 0.008, 0.44)
    _build_body_subset("glove_l", posed, body_faces, lambda f: (_fmean(f)[0] >= 4.02) and (0.72 <= _fmean(f)[1] < 5.75), model_coll, mat_gear_dark, j_fore_l, jw["forearm_l"], 0.006, 0.45)
    _build_body_subset("sleeve_upper_r", posed, body_faces, lambda f: (0.72 <= _fmean(f)[1] < 5.75) and (-2.85 < _fmean(f)[0] <= -1.65), model_coll, mat_fatigues, j_arm_r, jw["arm_r"], 0.008, 0.44)
    _build_body_subset("sleeve_fore_r", posed, body_faces, lambda f: (0.72 <= _fmean(f)[1] < 5.75) and (-4.02 < _fmean(f)[0] <= -2.85), model_coll, mat_fatigues, j_fore_r, jw["forearm_r"], 0.008, 0.44)
    _build_body_subset("glove_r", posed, body_faces, lambda f: (_fmean(f)[0] <= -4.02) and (0.72 <= _fmean(f)[1] < 5.75), model_coll, mat_gear_dark, j_fore_r, jw["forearm_r"], 0.006, 0.45)

    _build_body_subset("trousers_hips", posed, body_faces, lambda f: -0.65 <= _fmean(f)[1] < 0.72, model_coll, mat_fatigues, j_pelvis, jw["pelvis"], 0.009, 0.42)
    _build_body_subset("trousers_thigh_l", posed, body_faces, lambda f: (-3.65 <= _fmean(f)[1] < -0.65) and (_fmean(f)[0] >= 0.0), model_coll, mat_fatigues, j_thigh_l, jw["thigh_l"], 0.009, 0.42)
    _build_body_subset("trousers_shin_l", posed, body_faces, lambda f: (-6.52 <= _fmean(f)[1] < -3.65) and (_fmean(f)[0] >= 0.0), model_coll, mat_fatigues, j_shin_l, jw["shin_l"], 0.009, 0.42)
    _build_body_subset("boot_l", posed, body_faces, lambda f: (_fmean(f)[1] < -6.52) and (_fmean(f)[0] >= 0.0), model_coll, mat_boots, j_foot_l, jw["foot_l"], 0.011, 0.46)
    _build_body_subset("trousers_thigh_r", posed, body_faces, lambda f: (-3.65 <= _fmean(f)[1] < -0.65) and (_fmean(f)[0] < 0.0), model_coll, mat_fatigues, j_thigh_r, jw["thigh_r"], 0.009, 0.42)
    _build_body_subset("trousers_shin_r", posed, body_faces, lambda f: (-6.52 <= _fmean(f)[1] < -3.65) and (_fmean(f)[0] < 0.0), model_coll, mat_fatigues, j_shin_r, jw["shin_r"], 0.009, 0.42)
    _build_body_subset("boot_r", posed, body_faces, lambda f: (_fmean(f)[1] < -6.52) and (_fmean(f)[0] < 0.0), model_coll, mat_boots, j_foot_r, jw["foot_r"], 0.011, 0.46)

    min_z_raw = min(hl.obj_to_blender(*v, scale=scale).z for v in base_verts)
    dz_eye = -min_z_raw if abs(min_z_raw) > 1e-5 else 0.0
    for side in ("l", "r"):
        gname = f"helper-{side}-eye"
        origin = hl.obj_to_blender(*jc[gname], scale=scale)
        eobj = hl._create_mesh_from_group(
            f"eye_{side}", base_verts, group_faces[gname], scale=scale, collection=model_coll, origin_bl=origin, smooth=True
        )
        eobj.data.materials.append(mat_eye)
        eobj.parent = j_head
        eobj.location = Vector((origin.x, origin.y, origin.z + dz_eye)) - jw["head"]

    for side, j_foot, fw_key in (("l", j_foot_l, "foot_l"), ("r", j_foot_r, "foot_r")):
        foot_pts = [
            posed[vi]
            for f in body_faces
            for vi in f
            if (base_verts[vi][1] < -6.52) and ((base_verts[vi][0] >= 0.0) if side == "l" else (base_verts[vi][0] < 0.0))
        ]
        fx0, fx1 = min(p.x for p in foot_pts), max(p.x for p in foot_pts)
        fy0, fy1 = min(p.y for p in foot_pts), max(p.y for p in foot_pts)
        fcx, fcy = 0.5 * (fx0 + fx1), 0.5 * (fy0 + fy1)
        fw, fd = (fx1 - fx0) + 0.020, (fy1 - fy0) + 0.024
        _add_bevel_box(f"boot_sole_{side}", (fw, fd, 0.036), (fcx, fcy, 0.018), (0, 0, 0), mat_boots, j_foot, jw[fw_key], model_coll, 0.010, 2)
        _add_bevel_box(f"boot_vamp_{side}", (fw * 0.92, fd * 0.72, 0.056), (fcx, fy0 + fd * 0.38, 0.042), (-8, 0, 0), mat_boots, j_foot, jw[fw_key], model_coll, 0.016, 2)

    body_set = {vi for f in body_faces for vi in f}
    head_top_z = max(posed[i].z for i in body_set)
    cranium_pts = [posed[i] for i in body_set if posed[i].z >= head_top_z - 0.13]
    skull_center = Vector((
        0.5 * (min(p.x for p in cranium_pts) + max(p.x for p in cranium_pts)),
        0.5 * (min(p.y for p in cranium_pts) + max(p.y for p in cranium_pts)),
        head_top_z,
    ))
    _add_helmet(j_head, jw["head"], model_coll, skull_center, head_top_z, mat_fatigues, mat_strap, mat_rail)

    _add_bevel_box("plate_carrier_front", (0.29, 0.068, 0.34), (0.0, -0.145, 1.255), (4, 0, 0), mat_carrier, j_chest, jw["chest"], model_coll, 0.014, 2)
    _add_bevel_box("plate_carrier_back", (0.29, 0.062, 0.35), (0.0, 0.098, 1.265), (-3, 0, 0), mat_carrier, j_chest, jw["chest"], model_coll, 0.014, 2)
    for sgn, lbl in ((1.0, "l"), (-1.0, "r")):
        _add_bevel_box(f"carrier_strap_{lbl}", (0.062, 0.255, 0.032), (sgn * 0.115, -0.025, 1.445), (0, 0, 0), mat_carrier, j_chest, jw["chest"], model_coll, 0.006, 1)
        _add_bevel_box(f"carrier_side_{lbl}", (0.048, 0.245, 0.165), (sgn * 0.165, -0.020, 1.190), (0, 0, 0), mat_carrier, j_chest, jw["chest"], model_coll, 0.008, 1)
    for i, wz in enumerate((1.355, 1.295, 1.235, 1.175), start=1):
        _add_bevel_box(f"webbing_f_{i}", (0.265, 0.014, 0.018), (0.0, -0.180, wz), (0, 0, 0), mat_belt, j_chest, jw["chest"], model_coll, 0.002, 1)
    for i, px in enumerate((-0.088, 0.0, 0.088), start=1):
        _add_bevel_box(f"mag_pouch_{i}", (0.072, 0.048, 0.138), (px, -0.194, 1.168), (5, 0, 0), mat_carrier, j_chest, jw["chest"], model_coll, 0.006, 1)

    _add_bevel_box("belt", (0.37, 0.26, 0.056), (0.0, -0.018, 0.995), (0, 0, 0), mat_belt, j_pelvis, jw["pelvis"], model_coll, 0.012, 2)
    _add_bevel_box("med_pouch_l", (0.085, 0.118, 0.118), (0.215, -0.012, 0.985), (0, 0, 0), mat_carrier, j_pelvis, jw["pelvis"], model_coll, 0.008, 1)
    _add_bevel_box("util_pouch_r", (0.072, 0.095, 0.102), (-0.208, -0.010, 0.985), (0, 0, 0), mat_carrier, j_pelvis, jw["pelvis"], model_coll, 0.008, 1)
    _add_cyl("canteen_r", 0.046, 0.145, (-0.168, 0.125, 0.985), (0, 0, 12), mat_belt, j_pelvis, jw["pelvis"], model_coll, verts=12)

    _add_bevel_box("pack_bag", (0.29, 0.140, 0.41), (0.0, 0.152, 1.245), (-2, 0, 0), mat_carrier, j_chest, jw["chest"], model_coll, 0.020, 2)
    _add_cyl("mat_roll", 0.046, 0.32, (0.0, 0.162, 1.005), (0, 90, 0), mat_strap, j_chest, jw["chest"], model_coll, verts=14)
    _add_bevel_box("radio_pouch_l", (0.082, 0.072, 0.165), (0.145, 0.145, 1.385), (0, 0, 10), mat_belt, j_chest, jw["chest"], model_coll, 0.006, 1)
    _add_cyl("radio_aerial", 0.005, 0.16, (0.155, 0.152, 1.545), (-6, 5, 0), mat_rail, j_chest, jw["chest"], model_coll, verts=8)

    _add_bevel_box("pad_l", (0.108, 0.052, 0.128), (0.125, -0.095, 0.515), (4, 0, 0), mat_gear_dark, j_shin_l, jw["shin_l"], model_coll, 0.016, 2)
    _add_bevel_box("pad_r", (0.108, 0.052, 0.128), (-0.125, -0.095, 0.515), (4, 0, 0), mat_gear_dark, j_shin_r, jw["shin_r"], model_coll, 0.016, 2)

    _add_rifle_placeholder(j_fore_r, jw["forearm_r"], model_coll, mat_rifle)

    bpy.context.view_layer.update()
    mesh_objs = [o for o in model_coll.all_objects if o.type == "MESH"]
    (xmin, xmax), (ymin, ymax), (zmin, zmax) = _total_world_bounds(mesh_objs)
    cur_h = zmax - zmin
    if cur_h > 0.1:
        sf = TARGET_HEIGHT / cur_h
        root.scale = (sf, sf, sf)
        root.location.z = -zmin * sf
        bpy.context.view_layer.update()

    (xmin, xmax), (ymin, ymax), (zmin, zmax) = _total_world_bounds(mesh_objs)
    tri_count = _total_triangles(mesh_objs)
    print(
        f"[soldier] bounds X=[{xmin:.3f},{xmax:.3f}] (w={xmax-xmin:.3f}m), "
        f"Y=[{ymin:.3f},{ymax:.3f}] (d={ymax-ymin:.3f}m), "
        f"Z=[{zmin:.3f},{zmax:.3f}] (h={zmax-zmin:.3f}m), tris={tri_count}"
    )

    size_json_path = os.path.join(HERE, "size.json")
    sl.write_size_json(size_json_path, NAME, [root])
    print(f"Wrote {size_json_path}")

    out_blend = os.path.join(HERE, "model.blend")
    bpy.ops.wm.save_as_mainfile(filepath=out_blend)
    print(f"Saved {out_blend}")

    dem_path = os.path.join(HERE, "soldier.dem")
    rig_lib.rig_collection_and_export_dem(
        NAME,
        list(model_coll.all_objects),
        dem_path,
        footprint=FOOTPRINT,
        kind="soldier",
        max_bones=16,
    )
    print(f"Wrote {dem_path}")


if __name__ == "__main__":
    main()
