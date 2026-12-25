"""Makes the soldier's patrol walk and writes check strips into renders/.

  flatpak run org.blender.Blender -b --python "<full path>/walk.py"

Opens ../body_kit/model.blend, keys one walk cycle on its skeleton as the
action "walk", saves motions.blend next to this file, and renders two strips:
eight evenly spaced frames from the side and from the front.

The walk is made in place. The game moves the soldier; STRIDE below is how far
one whole cycle carries them, so the feet do not slide.

How it is made. Each foot's ankle follows a path: flat on the ground and
moving straight back while it carries the weight, then lifted and swung
forward. The hip, knee and ankle angles are solved from that path, so the
planted foot stays planted. The timing and the shapes of the poses were set
against the reference named in sheet.md.
"""
import math
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(HERE, "..", "..", "..", "scale")))

import bpy
from mathutils import Matrix, Vector

import scale_lib as sl

OUT = os.path.join(HERE, "renders")
FPS = 24
FRAMES = 26                 # one cycle: two steps, a little over a second
STRIDE = 1.30               # metres travelled in one cycle
STANCE = 0.62               # share of the cycle each foot is on the ground
LIFT = 0.115                # highest the ankle rises in the swing
BOB_LOW, BOB_HIGH = -0.022, 0.010
SWAY = 0.020                # hips move toward the standing leg
HIP_YAW_DEG = 5.0
CHEST_YAW_DEG = 3.5
LEAN_DEG = 3.0
HEEL_STRIKE_DEG = 16.0      # toes up at contact
TOE_OFF_DEG = 38.0          # heel up as the foot leaves


def smooth(t):
    t = max(0.0, min(1.0, t))
    return t * t * (3 - 2 * t)


def foot_path(phase):
    """Ankle offset (forward, up) and foot pitch (degrees, toes down positive)
    for a foot whose heel strikes at phase 0."""
    half = STRIDE / 2.0 * STANCE / 1.0
    if phase < STANCE:                                  # on the ground, moving back
        u = phase / STANCE
        fwd = half * (1 - 2 * u)
        if u < 0.14:                                    # heel strike rolling flat
            pitch = -HEEL_STRIKE_DEG * (1 - u / 0.14)
            up = 0.0
        elif u < 0.62:
            pitch, up = 0.0, 0.0
        else:                                           # heel rises, weight on the ball
            k = smooth((u - 0.62) / 0.38)
            pitch = TOE_OFF_DEG * k
            up = 0.105 * math.sin(math.radians(pitch))
            fwd += 0.045 * (1 - math.cos(math.radians(pitch)))
        return fwd, up, pitch
    u = (phase - STANCE) / (1 - STANCE)                 # in the air, swinging forward
    fwd = -half + 2 * half * smooth(u) + 0.045 * (1 - math.cos(math.radians(TOE_OFF_DEG))) * (1 - u)
    up = 0.105 * math.sin(math.radians(TOE_OFF_DEG)) * (1 - smooth(u * 2.2)) + LIFT * math.sin(math.pi * u) ** 1.3
    if u < 0.35:
        pitch = TOE_OFF_DEG * (1 - 0.35 * u / 0.35)
    else:
        pitch = TOE_OFF_DEG * 0.65 + (-HEEL_STRIKE_DEG - TOE_OFF_DEG * 0.65) * smooth((u - 0.35) / 0.65)
    return fwd, up, pitch


def two_bone(root, target, a, b, pole):
    d = target - root
    dist = min(d.length, (a + b) * 0.9995)
    d.normalize()
    target = root + d * dist
    x = (a * a - b * b + dist * dist) / (2 * dist)
    h = math.sqrt(max(a * a - x * x, 0.0))
    p = Vector(pole)
    p = (p - d * p.dot(d)).normalized()
    return root + d * x + p * h, target


def main():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(HERE, "..", "body_kit", "model.blend"))
    sc = bpy.context.scene
    arm = bpy.data.objects["soldier"]
    bpy.context.view_layer.objects.active = arm
    pbs = arm.pose.bones
    for pb in pbs:
        pb.rotation_mode = "QUATERNION"
    base = {pb.name: pb.matrix_basis.copy() for pb in pbs}

    def W(pb):
        return arm.matrix_world @ pb.matrix

    def upd():
        bpy.context.view_layer.update()

    def set_world(pb, m):
        pb.matrix = arm.matrix_world.inverted() @ m
        upd()

    def aim(name, direction):
        upd()
        pb = pbs[name]
        m = W(pb)
        cur = m.to_3x3() @ Vector((0, 1, 0))
        q = cur.rotation_difference(Vector(direction).normalized())
        head = m.translation.copy()
        set_world(pb, Matrix.Translation(head) @ q.to_matrix().to_4x4() @ Matrix.Translation(-head) @ m)

    def turn(name, axis, deg):
        """Turn a bone about a world axis through its head."""
        upd()
        pb = pbs[name]
        m = W(pb)
        head = m.translation.copy()
        set_world(pb, Matrix.Translation(head) @ Matrix.Rotation(math.radians(deg), 4, axis)
                  @ Matrix.Translation(-head) @ m)

    upd()
    stand = {}
    for side in ("L", "R"):
        stand[side] = {
            "ankle": W(pbs["foot_" + side]).translation.copy(),
            "foot": W(pbs["foot_" + side]).to_3x3() @ Vector((0, 1, 0)),
            "toe": W(pbs["toe_" + side]).to_3x3() @ Vector((0, 1, 0)),
            "a": pbs["thigh_" + side].length, "b": pbs["shin_" + side].length,
        }
    pelvis_stand = W(pbs["pelvis"]).copy()

    arm.animation_data_create()
    act = bpy.data.actions.new("walk")
    arm.animation_data.action = act
    sc.render.fps = FPS
    sc.frame_start, sc.frame_end = 1, FRAMES

    for f in range(FRAMES + 1):
        t = f / FRAMES
        for pb in pbs:
            pb.matrix_basis = base[pb.name].copy()
        upd()
        # hips: bob, sway toward the standing leg, turn with the leading leg, lean into the walk
        bob = (BOB_LOW + BOB_HIGH) / 2 - (BOB_HIGH - BOB_LOW) / 2 * math.cos(4 * math.pi * (t - 0.035))
        sway = SWAY * math.sin(2 * math.pi * (t - 0.02))
        yaw = -HIP_YAW_DEG * math.cos(2 * math.pi * t)
        m = Matrix.Translation((sway, 0.0, bob)) @ pelvis_stand
        set_world(pbs["pelvis"], m)
        turn("pelvis", "Z", yaw)
        turn("pelvis", "X", LEAN_DEG * 0.4)
        turn("spine_1", "Z", -yaw * 0.5)
        turn("chest", "Z", -yaw * 0.5 - CHEST_YAW_DEG * math.cos(2 * math.pi * t) * -1.0 * 0.0)
        turn("chest", "X", LEAN_DEG * 0.6)
        turn("head", "Z", 0.0)
        # legs: the left heel strikes at t = 0, the right half a cycle later
        for side, off in (("L", 0.0), ("R", 0.5)):
            fwd, up, pitch = foot_path((t + off) % 1.0)
            s = stand[side]
            ankle = s["ankle"] + Vector((0.0, -fwd, up))
            hip = W(pbs["thigh_" + side]).translation.copy()
            knee, ankle = two_bone(hip, ankle, s["a"] * arm.scale.x, s["b"] * arm.scale.x, (0.0, -1.0, 0.12))
            aim("thigh_" + side, knee - hip)
            aim("shin_" + side, ankle - W(pbs["shin_" + side]).translation)
            rot = Matrix.Rotation(math.radians(pitch), 3, "X")          # toes down about the side axis
            aim("foot_" + side, rot @ s["foot"])
            on_ground = ((t + off) % 1.0) < STANCE
            aim("toe_" + side, s["toe"] if on_ground else rot @ s["toe"])
        for pb in pbs:
            pb.keyframe_insert("rotation_quaternion", frame=f + 1)
            if pb.name == "pelvis":
                pb.keyframe_insert("location", frame=f + 1)
    # keep the turn the short way round between keys
    for fc in act.fcurves if hasattr(act, "fcurves") else []:
        for kp in fc.keyframe_points:
            kp.interpolation = "LINEAR"
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "motions.blend"))

    # ---- check strips --------------------------------------------------------------
    os.makedirs(OUT, exist_ok=True)
    sl.make_ground(footprint=(1, 1))
    sl.day_light()
    parts = [o for o in bpy.data.collections["model"].objects if o.type == "MESH"]
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 20
    sc.render.resolution_x, sc.render.resolution_y = 330, 620
    shots = []
    for view in ("side", "front"):
        sc.frame_set(1)
        upd()
        if view == "side":
            sl.cam_ortho_side(parts, margin=2.05)
        else:
            sl.cam_front(parts, margin=2.7)
        for i in range(8):
            sc.frame_set(1 + round(i * FRAMES / 8))
            p = os.path.join(OUT, "walk_%s_%d.png" % (view, i + 1))
            sl.render(p)
            shots.append(p)
    print("WALK strips:", len(shots))


main()
