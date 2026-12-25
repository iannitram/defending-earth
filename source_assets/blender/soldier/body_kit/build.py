"""Builds the starting soldier, body and issue kit, and saves model.blend.

  flatpak run org.blender.Blender -b --python "<full path>/build.py"

The body is the CC0 base mesh in source_assets/mpfb2_cc0/3dobjs/base.obj,
read directly by this script (no add-on). The mesh file also marks where the
joints are, so the script builds a plain skeleton from those marks, binds the
body to it, and uses it to put the soldier in the standing pose. The skeleton
stays in the file for the later rig and motion jobs.

Collections:
  model   the soldier (root object "soldier", an armature)
"""
import math
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scale"))

import bpy
import bmesh
from mathutils import Matrix, Vector

import scale_lib as sl

NAME = "soldier"
S = sl.thing(NAME)
HEIGHT = float(S["height_m"])                 # top of helmet, in boots
BASE_OBJ = os.path.join(ROOT, "mpfb2_cc0", "3dobjs", "base.obj")

# ---- sizes and facts from the job text (not in the sheet) -----------------
FEET_APART = 0.3
RIFLE_LEN = 0.85
FATIGUE = "#5c6455"
CARRIER = "#4b5245"
BOOT = "#2a2622"
DARK_GREY = "#2f3133"

# ---- choices this script makes ---------------------------------------------
SOLE = 0.028               # boot sole under the foot
HELMET_OVER = 0.042        # helmet shell and cover above the skull
SKIN = "#8f6b55"
TRI_LIMIT = 30000


# ----------------------------------------------------------------------------
# read the base mesh
# ----------------------------------------------------------------------------
def read_base():
    """Returns body vertices (Blender axes, metres, unscaled), body faces, and
    the centre of every joint marker."""
    verts, faces, groups = [], [], {}
    cur = None
    for line in open(BASE_OBJ):
        if line.startswith("v "):
            x, y, z = (float(t) for t in line.split()[1:4])
            verts.append(Vector((x * 0.1, -z * 0.1, y * 0.1)))     # decimetres, Y up -> metres, Z up
        elif line.startswith("g "):
            cur = line.split()[1]
        elif line.startswith("f "):
            ids = [int(t.split("/")[0]) - 1 for t in line.split()[1:]]
            groups.setdefault(cur, []).append(ids)
    joints = {}
    for g, fs in groups.items():
        if g.startswith("joint-"):
            ids = {i for f in fs for i in f}
            joints[g[6:]] = sum((verts[i] for i in ids), Vector()) / len(ids)
    used = sorted({i for f in groups["body"] for i in f})
    remap = {old: new for new, old in enumerate(used)}
    body_v = [verts[i] for i in used]
    body_f = [[remap[i] for i in f] for f in groups["body"]]
    return body_v, body_f, joints


BONES = [  # name, head joint, tail joint, parent
    ("pelvis", "pelvis", "spine-3", None),
    ("spine_1", "spine-3", "spine-2", "pelvis"),
    ("spine_2", "spine-2", "spine-1", "spine_1"),
    ("chest", "spine-1", "neck", "spine_2"),
    ("neck", "neck", "head", "chest"),
    ("head", "head", "head-2", "neck"),
]
for side, s in (("L", "l"), ("R", "r")):
    BONES += [
        ("clavicle_" + side, s + "-clavicle", s + "-shoulder", "chest"),
        ("upper_arm_" + side, s + "-shoulder", s + "-elbow", "clavicle_" + side),
        ("forearm_" + side, s + "-elbow", s + "-hand", "upper_arm_" + side),
        ("hand_" + side, s + "-hand", s + "-finger-3-2", "forearm_" + side),
        ("thigh_" + side, s + "-upper-leg", s + "-knee", "pelvis"),
        ("shin_" + side, s + "-knee", s + "-ankle", "thigh_" + side),
        ("foot_" + side, s + "-ankle", s + "-foot-1", "shin_" + side),
        ("toe_" + side, s + "-foot-1", s + "-foot-2", "foot_" + side),
    ]


def link(coll, ob):
    coll.objects.link(ob)
    return ob


def make_armature(coll, joints):
    arm = bpy.data.armatures.new("soldier_skeleton")
    ob = link(coll, bpy.data.objects.new(NAME, arm))
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.mode_set(mode="EDIT")
    made = {}
    for name, a, b, parent in BONES:
        eb = arm.edit_bones.new(name)
        eb.head, eb.tail = joints[a], joints[b]
        if parent:
            eb.parent = made[parent]
            eb.use_connect = (made[parent].tail - eb.head).length < 1e-4
        made[name] = eb
    bpy.ops.object.mode_set(mode="OBJECT")
    return ob


def bind(mesh_ob, arm_ob):
    """Bind with Blender's automatic weights."""
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    mesh_ob.select_set(True)
    arm_ob.select_set(True)
    bpy.context.view_layer.objects.active = arm_ob
    bpy.ops.object.parent_set(type="ARMATURE_AUTO")
    n = len(mesh_ob.vertex_groups)
    weighted = sum(1 for v in mesh_ob.data.vertices if v.groups)
    print("SOLDIER bind: groups", n, "weighted verts", weighted, "of", len(mesh_ob.data.vertices))
    assert n >= len(BONES) and weighted > 0.98 * len(mesh_ob.data.vertices), "automatic weights failed"


# ----------------------------------------------------------------------------
# posing
# ----------------------------------------------------------------------------
def aim(arm, name, direction):
    """Turn a pose bone about its head so it points along a world direction."""
    bpy.context.view_layer.update()
    pb = arm.pose.bones[name]
    m = arm.matrix_world @ pb.matrix
    cur = m.to_3x3() @ Vector((0, 1, 0))
    q = cur.rotation_difference(Vector(direction).normalized())
    head = m.translation.copy()
    pb.matrix = arm.matrix_world.inverted() @ (Matrix.Translation(head) @ q.to_matrix().to_4x4()
                                               @ Matrix.Translation(-head) @ m)
    bpy.context.view_layer.update()


def bone_head(arm, name):
    bpy.context.view_layer.update()
    return (arm.matrix_world @ arm.pose.bones[name].matrix).translation.copy()


def bone_tail(arm, name):
    bpy.context.view_layer.update()
    pb = arm.pose.bones[name]
    return arm.matrix_world @ pb.tail


def two_bone(root, target, a, b, pole):
    """Elbow position for a two-bone limb from root to target."""
    d = target - root
    dist = min(d.length, (a + b) * 0.999)
    d.normalize()
    target = root + d * dist
    x = (a * a - b * b + dist * dist) / (2 * dist)
    h = math.sqrt(max(a * a - x * x, 0.0))
    p = Vector(pole)
    p = (p - d * p.dot(d)).normalized()
    return root + d * x + p * h, target


def pose_arm(arm, side, hand_target, pole):
    up, fore = "upper_arm_" + side, "forearm_" + side
    root = bone_head(arm, up)
    a = arm.pose.bones[up].length * arm.scale.x
    b = arm.pose.bones[fore].length * arm.scale.x
    elbow, hand = two_bone(root, Vector(hand_target), a, b, pole)
    aim(arm, up, elbow - root)
    aim(arm, fore, hand - bone_head(arm, fore))
    return hand


# ----------------------------------------------------------------------------
# mesh helpers
# ----------------------------------------------------------------------------
def mats():
    m = {}
    m["fatigue"] = cloth("fatigue_cloth", FATIGUE, dust=True)
    m["carrier"] = cloth("carrier_cloth", CARRIER)
    m["boot"] = sl.new_material("boot_leather", BOOT, roughness=0.75)[0]
    m["dark"] = sl.new_material("dark_grey_gear", DARK_GREY, roughness=0.8)[0]
    m["skin"] = sl.new_material("skin", SKIN, roughness=0.6)[0]
    m["rifle"] = sl.new_material("rifle_placeholder", "#26282a", roughness=0.55, metallic=0.3)[0]
    return m


def cloth(name, hexc, dust=False):
    """Matte, a little worn cloth: faint weave bump and uneven colour. With
    dust, the knees and the lower legs are paler."""
    mat, bsdf = sl.new_material(name, hexc, roughness=0.92)
    nt = mat.node_tree
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 38.0
    noise.inputs["Detail"].default_value = 6.0
    mix = nt.nodes.new("ShaderNodeMixRGB")
    mix.inputs["Color1"].default_value = sl.rgb(hexc)
    c = sl.rgb(hexc)
    mix.inputs["Color2"].default_value = (c[0] * 0.72, c[1] * 0.72, c[2] * 0.72, 1.0)
    ramp = nt.nodes.new("ShaderNodeMapRange")
    ramp.inputs["From Min"].default_value = 0.35
    ramp.inputs["From Max"].default_value = 0.75
    nt.links.new(noise.outputs["Fac"], ramp.inputs["Value"])
    nt.links.new(ramp.outputs["Result"], mix.inputs["Fac"])
    last = mix
    if dust:
        geo = nt.nodes.new("ShaderNodeNewGeometry")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        nt.links.new(geo.outputs["Position"], sep.inputs[0])
        low = nt.nodes.new("ShaderNodeMapRange")          # 1 near the ground, 0 above the knee
        low.inputs["From Min"].default_value = 0.62
        low.inputs["From Max"].default_value = 0.18
        nt.links.new(sep.outputs["Z"], low.inputs["Value"])
        big = nt.nodes.new("ShaderNodeTexNoise")
        big.inputs["Scale"].default_value = 7.0
        amount = nt.nodes.new("ShaderNodeMath")
        amount.operation = "MULTIPLY"
        nt.links.new(low.outputs["Result"], amount.inputs[0])
        nt.links.new(big.outputs["Fac"], amount.inputs[1])
        dustmix = nt.nodes.new("ShaderNodeMixRGB")
        dustmix.inputs["Color2"].default_value = sl.rgb("#8a8370")
        nt.links.new(mix.outputs["Color"], dustmix.inputs["Color1"])
        nt.links.new(amount.outputs[0], dustmix.inputs["Fac"])
        last = dustmix
    nt.links.new(last.outputs["Color"], bsdf.inputs["Base Color"])
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.25
    bump.inputs["Distance"].default_value = 0.002
    fine = nt.nodes.new("ShaderNodeTexNoise")
    fine.inputs["Scale"].default_value = 900.0
    nt.links.new(fine.outputs["Fac"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def box(name, size, mat, bevel=0.008):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Diagonal((size[0], size[1], size[2], 1.0)))
    if bevel:
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=min(bevel, min(size) * 0.3), segments=2, affect="EDGES")
    for f in bm.faces:
        f.smooth = False
    me = bpy.data.meshes.new(name + "_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    return me


def cyl(name, radius, depth, mat, segments=20):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=segments, radius1=radius, radius2=radius, depth=depth)
    for f in bm.faces:
        f.smooth = len(f.verts) == 4
    me = bpy.data.meshes.new(name + "_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    return me


def on_bone(coll, arm, bone, name, mesh, world):
    """A rigid part that follows one bone, placed by a world matrix."""
    ob = link(coll, bpy.data.objects.new(name, mesh))
    ob.parent = arm
    ob.parent_type = "BONE"
    ob.parent_bone = bone
    bpy.context.view_layer.update()
    ob.matrix_world = world
    return ob


# ----------------------------------------------------------------------------
def main():
    sl.reset_scene()
    M = mats()
    coll = bpy.data.collections.new("model")
    bpy.context.scene.collection.children.link(coll)

    body_v, body_f, joints = read_base()
    ground = joints["ground"].z
    top = max(v.z for v in body_v)
    k = (HEIGHT - SOLE - HELMET_OVER) / (top - ground)          # scale: helmet top lands on HEIGHT

    def fit(p):
        return Vector((p.x * k, p.y * k, (p.z - ground) * k + SOLE))

    body_v = [fit(v) for v in body_v]
    joints = {n: fit(p) for n, p in joints.items()}
    print("SOLDIER scale", round(k, 4), "skull top", round(max(v.z for v in body_v), 3))

    me = bpy.data.meshes.new("body_mesh")
    me.from_pydata([tuple(v) for v in body_v], [], body_f)
    me.update()
    for p in me.polygons:
        p.use_smooth = True
    body = link(coll, bpy.data.objects.new("body", me))
    arm = make_armature(coll, joints)
    bind(body, arm)

    # ---- which bone owns each vertex, for cutting the kit out of the body ----
    gname = {g.index: g.name for g in body.vertex_groups}
    owner = []
    for v in me.vertices:
        best = max(v.groups, key=lambda g: g.weight, default=None)
        owner.append(gname[best.group] if best else "")
    Z = {n: joints[n].z for n in ("l-knee", "l-ankle", "neck", "spine-1", "spine-2", "spine-3", "pelvis",
                                  "l-shoulder", "l-upper-leg", "head")}
    waist = (Z["spine-3"] + Z["pelvis"]) / 2 + 0.03
    collar = Z["l-shoulder"] + 0.035
    torso = {"pelvis", "spine_1", "spine_2", "chest"}

    def region(poly):
        vs = [me.vertices[i] for i in poly.vertices]
        own = [owner[i] for i in poly.vertices]
        z = sum(v.co.z for v in vs) / len(vs)
        y = sum(v.co.y for v in vs) / len(vs)
        x = sum(v.co.x for v in vs) / len(vs)
        if all(o in ("head", "neck") for o in own):
            return "skin"
        if all(o.startswith("hand") for o in own):
            return "glove"
        if z < Z["l-ankle"] + 0.20 and all(o.startswith(("foot", "toe", "shin")) for o in own):
            return "boot"
        return "fatigue"

    idx = {"fatigue": 0, "skin": 1, "glove": 2, "boot": 3}
    for mname in ("fatigue", "skin", "dark", "boot"):
        me.materials.append(M[mname])
    regions = [region(p) for p in me.polygons]
    for p, r in zip(me.polygons, regions):
        p.material_index = idx[r]

    # cloth and leather sit a little proud of the skin
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.verts.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    bm.normal_update()
    push = {}
    blouse_z = Z["l-ankle"] + 0.235                    # where the trousers gather into the boots
    for f in bm.faces:
        for v in f.verts:
            o = owner[v.index]
            if f.material_index == 0:                  # fatigues: loose cloth, not a second skin
                amt = 0.020 if o.startswith(("thigh", "shin")) else (0.015 if "arm" in o else 0.012)
                if o.startswith("shin"):
                    amt += 0.022 * math.exp(-((v.co.z - blouse_z) / 0.045) ** 2)
            else:
                amt = {1: 0.0, 2: 0.004, 3: 0.014}[f.material_index]
            push[v.index] = max(push.get(v.index, 0.0), amt)
    for v in bm.verts:
        v.co += v.normal * push.get(v.index, 0.0)

    def shell(name, test, mat, thick, decimate=0.6):
        """A piece of kit cut from the body's own faces, so it fits and bends
        with the body. `test(centre, owners)` picks the faces."""
        sb = bm.copy()
        sb.faces.ensure_lookup_table()
        kill = []
        for f in sb.faces:
            c = f.calc_center_median()
            own = [owner[v.index] for v in f.verts]
            if not test(c, own):
                kill.append(f)
        bmesh.ops.delete(sb, geom=kill, context="FACES")
        m2 = bpy.data.meshes.new(name + "_mesh")
        sb.to_mesh(m2)
        sb.free()
        m2.materials.append(mat)
        for p in m2.polygons:
            p.material_index = 0
            p.use_smooth = True
        ob = link(coll, bpy.data.objects.new(name, m2))
        for g in body.vertex_groups:
            if g.name not in ob.vertex_groups:
                ob.vertex_groups.new(name=g.name)
        ob.parent = arm
        if decimate < 1.0:
            d = ob.modifiers.new("lighter", "DECIMATE")
            d.ratio = decimate
        s = ob.modifiers.new("thick", "SOLIDIFY")
        s.thickness = thick
        s.offset = 1.0
        a = ob.modifiers.new("skeleton", "ARMATURE")
        a.object = arm
        return ob

    def is_torso(own):
        return all(o in torso for o in own)

    def is_trunk(own):
        return all(o in torso or o.startswith("clavicle") or o == "neck" for o in own)

    half_w = abs(joints["l-shoulder"].x) - 0.012
    shell("plate_carrier", lambda c, o: is_trunk(o) and waist + 0.05 < c.z and abs(c.x) < half_w - 0.02
          and (c.z < collar - 0.05 or (0.045 < abs(c.x) < 0.115 and c.z < collar + 0.02)),
          M["carrier"], 0.030, decimate=1.0)
    shell("belt", lambda c, o: is_torso(o) and waist - 0.045 < c.z < waist + 0.012, M["dark"], 0.012)
    for side, sx in (("L", 1), ("R", -1)):
        kz, ky = joints[("l" if sx > 0 else "r") + "-knee"].z, joints["l-knee"].y
        shell("knee_pad_" + side,
              lambda c, o, kz=kz, ky=ky, sx=sx: c.x * sx > 0 and abs(c.z - kz - 0.005) < 0.075 and c.y < ky - 0.012
              and all(q.startswith(("thigh", "shin")) for q in o), M["dark"], 0.016, decimate=1.0)
    bm.to_mesh(me)
    bm.free()
    me.update()
    dec = body.modifiers.new("lighter", "DECIMATE")
    dec.ratio = 0.52
    bpy.ops.object.modifier_move_to_index({"object": body}, modifier="lighter", index=0) if False else None
    # put the decimate before the skeleton so the body bends after it is lightened
    with bpy.context.temp_override(object=body, active_object=body):
        bpy.ops.object.modifier_move_to_index(modifier="lighter", index=0)

    # ---- rigid kit, placed in the rest pose and tied to one bone each -----------
    chest_front = min(v.co.y for v in me.vertices if abs(v.co.z - (Z["spine-1"] - 0.02)) < 0.03 and abs(v.co.x) < 0.1)
    back = max(v.co.y for v in me.vertices if abs(v.co.z - Z["spine-1"]) < 0.04 and abs(v.co.x) < 0.1)
    belly_front = min(v.co.y for v in me.vertices if abs(v.co.z - (waist + 0.12)) < 0.03 and abs(v.co.x) < 0.1)
    hip_half = max(abs(v.co.x) for v in me.vertices if abs(v.co.z - waist) < 0.03 and owner[v.index] in torso)
    skull_top = max(v.co.z for v in me.vertices)
    head_c = Vector((0.0, joints["head"].y - 0.008, joints["head"].z + 0.07))

    def T(x, y, z):
        return Matrix.Translation((x, y, z))

    for i, x in enumerate((-0.095, 0.0, 0.095)):                 # three magazine pouches
        on_bone(coll, arm, "spine_2", "mag_pouch_%d" % (i + 1), box("mag_pouch", (0.078, 0.042, 0.135), M["carrier"]),
                T(x, belly_front - 0.047, waist + 0.155) @ Matrix.Rotation(math.radians(-6), 4, "X"))
    for i in range(5):                                            # a row of webbing loops
        on_bone(coll, arm, "chest", "webbing_%d" % (i + 1), box("webbing", (0.045, 0.008, 0.022), M["carrier"], bevel=0.002),
                T(-0.12 + 0.06 * i, chest_front - 0.036, Z["spine-1"] - 0.035))
    on_bone(coll, arm, "pelvis", "medical_pouch", box("medical_pouch", (0.05, 0.11, 0.11), M["carrier"]),
            T(hip_half + 0.034, 0.0, waist - 0.075))
    on_bone(coll, arm, "pelvis", "utility_pouch", box("utility_pouch", (0.04, 0.085, 0.075), M["carrier"]),
            T(-(hip_half + 0.028), -0.02, waist - 0.06))
    on_bone(coll, arm, "pelvis", "canteen", cyl("canteen", 0.05, 0.15, M["dark"]),
            T(-0.10, back + 0.03, waist - 0.085))
    # pack, about 25 litres, and the rolled mat under it
    pack_c = Vector((0.0, back + 0.095, (Z["spine-1"] + waist) / 2 + 0.07))
    on_bone(coll, arm, "chest", "pack", box("pack", (0.29, 0.15, 0.43), M["carrier"], bevel=0.035), T(*pack_c))
    on_bone(coll, arm, "chest", "pack_lid", box("pack_lid", (0.27, 0.15, 0.06), M["carrier"], bevel=0.02),
            T(pack_c.x, pack_c.y - 0.005, pack_c.z + 0.235))
    on_bone(coll, arm, "chest", "pack_pocket", box("pack_pocket", (0.2, 0.04, 0.2), M["carrier"], bevel=0.015),
            T(pack_c.x, pack_c.y + 0.09, pack_c.z - 0.06))
    on_bone(coll, arm, "chest", "rolled_mat", cyl("rolled_mat", 0.062, 0.36, M["fatigue"]),
            T(0.0, pack_c.y + 0.01, pack_c.z - 0.275) @ Matrix.Rotation(math.pi / 2, 4, "Y"))
    for sx in (-1, 1):
        on_bone(coll, arm, "chest", "mat_strap_%s" % ("L" if sx > 0 else "R"),
                box("mat_strap", (0.025, 0.135, 0.135), M["dark"], bevel=0.003),
                T(sx * 0.10, pack_c.y + 0.01, pack_c.z - 0.272))
    # radio pouch high on the back of the left shoulder, with a stub aerial
    rx, ry, rz = 0.115, back + 0.035, collar - 0.035
    on_bone(coll, arm, "chest", "radio_pouch", box("radio_pouch", (0.07, 0.045, 0.13), M["carrier"]), T(rx, ry, rz))
    on_bone(coll, arm, "chest", "radio_aerial", cyl("radio_aerial", 0.005, 0.12, M["dark"], segments=8),
            T(rx + 0.015, ry, rz + 0.12))

    # ---- helmet: shell with a cloth cover, short brim line, rail stubs, chin strap
    hb = bmesh.new()
    bmesh.ops.create_uvsphere(hb, u_segments=40, v_segments=20, radius=1.0)
    rx_h = 0.126
    ry_h = 0.152
    rz_h = skull_top + HELMET_OVER - head_c.z
    for v in list(hb.verts):
        cut = -0.42 if v.co.y > 0 else (-0.42 + 0.50 * min(1.0, -v.co.y / 0.8))   # deeper at the back, raised over the face
        if v.co.z < cut:
            hb.verts.remove(v)
    for v in hb.verts:
        ear = math.exp(-((v.co.y - 0.05) / 0.45) ** 2) if v.co.z < 0.05 else 0.0
        v.co.x *= rx_h * (1.0 + 0.05 * ear)
        v.co.y *= ry_h
        v.co.z *= rz_h
    for f in hb.faces:
        f.smooth = True
    hm = bpy.data.meshes.new("helmet_mesh")
    hb.to_mesh(hm)
    hb.free()
    hm.materials.append(M["fatigue"])
    helmet = on_bone(coll, arm, "head", "helmet", hm, T(*head_c))
    so = helmet.modifiers.new("shell", "SOLIDIFY")
    so.thickness = 0.012
    so.offset = -1.0
    dp = helmet.modifiers.new("wrinkle", "DISPLACE")           # the cover is a little wrinkled
    tex = bpy.data.textures.new("cover_wrinkle", "CLOUDS")
    tex.noise_scale = 0.035
    dp.texture = tex
    dp.strength = 0.0045
    dp.mid_level = 0.5
    for sx in (-1, 1):
        on_bone(coll, arm, "head", "helmet_rail_%s" % ("L" if sx > 0 else "R"),
                box("helmet_rail", (0.012, 0.055, 0.016), M["dark"], bevel=0.002),
                T(sx * (rx_h * 0.985), head_c.y + 0.015, head_c.z + 0.012))
    face_low = [v.co for v in me.vertices if owner[v.index] == "head" and v.co.y < joints["head"].y - 0.05]
    chin_z = min(c.z for c in face_low) - 0.004
    chin_y = min(c.y for c in face_low if c.z < chin_z + 0.03) + 0.03
    rim_z = head_c.z - 0.16 * rz_h
    sb = bmesh.new()
    prev = None
    for i in range(25):
        t = math.pi * i / 24
        x = (rx_h - 0.004) * math.cos(t)
        y = head_c.y - 0.01 + (chin_y - head_c.y + 0.01) * math.sin(t)
        z = rim_z + (chin_z - rim_z) * math.sin(t) ** 0.8
        cur = (sb.verts.new((x, y - 0.008, z)), sb.verts.new((x, y + 0.008, z)))
        if prev:
            sb.faces.new([prev[0], prev[1], cur[1], cur[0]])
        prev = cur
    sm = bpy.data.meshes.new("chin_strap_mesh")
    sb.to_mesh(sm)
    sb.free()
    sm.materials.append(M["dark"])
    strap = on_bone(coll, arm, "head", "chin_strap", sm, Matrix.Identity(4))
    st = strap.modifiers.new("thick", "SOLIDIFY")
    st.thickness = 0.003
    # boot soles
    for side, s in (("L", "l"), ("R", "r")):
        a, t1, t2 = joints[s + "-ankle"], joints[s + "-foot-1"], joints[s + "-foot-2"]
        heel_y = a.y + 0.06
        toe_y = t2.y - 0.03
        cap = bmesh.new()
        bmesh.ops.create_uvsphere(cap, u_segments=20, v_segments=12, radius=1.0)
        for v in cap.verts:
            v.co.x *= 0.056
            v.co.y *= (heel_y - toe_y) * 0.36
            v.co.z *= 0.062
            if v.co.z < -0.03:
                v.co.z = -0.03
        for f in cap.faces:
            f.smooth = True
        cm = bpy.data.meshes.new("boot_toe_mesh")
        cap.to_mesh(cm)
        cap.free()
        cm.materials.append(M["boot"])
        on_bone(coll, arm, "foot_" + side, "boot_toe_" + side, cm,
                T(a.x, toe_y + (heel_y - toe_y) * 0.33, SOLE + 0.036))
        on_bone(coll, arm, "foot_" + side, "sole_" + side,
                box("sole", (0.105, heel_y - toe_y, SOLE + 0.012), M["boot"], bevel=0.008),
                T(a.x, (heel_y + toe_y) / 2, (SOLE + 0.012) / 2 - 0.004))

    # ---- the pose ------------------------------------------------------------------
    bpy.context.view_layer.objects.active = arm
    foot_dir = {}
    for side in ("L", "R"):
        foot_dir[side] = (bone_tail(arm, "foot_" + side) - bone_head(arm, "foot_" + side),
                          bone_tail(arm, "toe_" + side) - bone_head(arm, "toe_" + side))
    for side, sx in (("L", 1), ("R", -1)):
        hip = bone_head(arm, "thigh_" + side)
        ankle = bone_head(arm, "foot_" + side)
        want = Vector((sx * FEET_APART / 2, ankle.y, ankle.z))
        aim(arm, "thigh_" + side, want - hip)
        aim(arm, "shin_" + side, want - bone_head(arm, "shin_" + side))
        aim(arm, "foot_" + side, foot_dir[side][0])
        aim(arm, "toe_" + side, foot_dir[side][1])
    # the rifle line: from the right hand on the grip, down to the left hand on the fore-end
    sh_r = bone_head(arm, "upper_arm_R")
    sh_l = bone_head(arm, "upper_arm_L")
    grip = Vector((-0.115, belly_front - 0.115, waist + 0.085))
    fore = Vector((0.150, belly_front - 0.150, waist - 0.035))
    hr = pose_arm(arm, "R", grip, (-0.9, 0.55, -0.35))
    hl = pose_arm(arm, "L", fore, (0.9, 0.45, -0.45))
    line = (hl - hr).normalized()
    aim(arm, "hand_R", line + Vector((0, -0.2, -0.25)))
    aim(arm, "hand_L", -line + Vector((0, -0.25, -0.2)))
    aim(arm, "head", (bone_tail(arm, "head") - bone_head(arm, "head")))     # head level

    # ---- the placeholder rifle, along the line of the hands ---------------------------
    y = line
    x = y.cross(Vector((0, 0, 1))).normalized()
    z = x.cross(y)
    frame = Matrix((x, y, z)).transposed().to_4x4()
    mid = (hr + hl) / 2 + z * 0.045 + Vector((0, -0.02, 0))
    start = mid - y * (RIFLE_LEN * 0.47)                           # butt end

    def rifle_part(name, size, along, up=0.0):
        m = frame.copy()
        m.translation = start + y * along + z * up
        return on_bone(coll, arm, "hand_R", name, box(name, size, M["rifle"], bevel=0.004), m)

    rifle_part("rifle_stock", (0.035, 0.24, 0.085), 0.12, -0.012)
    rifle_part("rifle_body", (0.04, 0.26, 0.07), 0.36)
    rifle_part("rifle_grip", (0.03, 0.04, 0.09), 0.27, -0.07)
    rifle_part("rifle_magazine", (0.026, 0.05, 0.12), 0.40, -0.085)
    rifle_part("rifle_handguard", (0.042, 0.20, 0.05), 0.585)
    rifle_part("rifle_barrel", (0.018, 0.17, 0.018), 0.765, 0.004)
    rifle_part("rifle_sight", (0.012, 0.12, 0.022), 0.40, 0.045)

    bpy.context.view_layer.update()
    parts = [o for o in coll.objects if o.type == "MESH"]
    m = sl.measure(parts)
    print("SOLDIER", m)
    assert m["triangles"] <= TRI_LIMIT, "over the triangle limit: %d" % m["triangles"]
    # stand on the ground and centre the footprint
    lo = Vector(m["min"])
    hi = Vector(m["max"])
    arm.location = (-(lo.x + hi.x) / 2, -(lo.y + hi.y) / 2, -lo.z)
    bpy.context.view_layer.update()
    # the size on record is the soldier and kit without the placeholder rifle
    sl.write_size_json(os.path.join(HERE, "size.json"), NAME, [o for o in parts if not o.name.startswith("rifle")])
    print("SOLDIER without rifle", sl.measure([o for o in parts if not o.name.startswith("rifle")]))
    print("SOLDIER final", sl.measure(parts))
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "model.blend"))


main()
