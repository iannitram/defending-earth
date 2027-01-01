#!/usr/bin/env python3
"""Headless Blender batch rigger and DEM1 v1 exporter for all 11 tactical units (`rig_all.py`).

Usage:
    blender -b --python source_assets/blender/creatures/rig_all.py
    blender -b --python source_assets/blender/creatures/rig_all.py -- --out-dir target/dem_models --render-sheet

Outputs:
    <out_dir>/<unit>.dem             DEM1 v1 skinned model + 24 Hz clips (all 11 units)
    <out_dir>/rig_manifest.json      Verified header/bounds/bone/clip manifest parsed from wire bytes
    <out_dir>/rig_poses_contact.png  Optional posed verification contact sheet (--render-sheet)
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
import runpy
import struct
import subprocess
import sys
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

REPO_ROOT = Path(__file__).resolve().parents[3]
BLENDER_DIR = REPO_ROOT / "source_assets" / "blender"
SCALE_DIR = REPO_ROOT / "source_assets" / "scale"

for _p in (str(BLENDER_DIR), str(SCALE_DIR)):
    if _p not in sys.path:
        sys.path.insert(0, _p)

try:
    import bpy  # type: ignore
except ImportError:
    bpy = None

import export_dem as ed  # noqa: E402

if bpy is not None:
    import rig_lib  # noqa: E402
    import scale_lib as sl  # noqa: E402
else:
    rig_lib = None
    sl = None

UNIT_SPECS: List[Dict] = [
    {
        "name": "regent",
        "script": "source_assets/blender/creatures/regent/build.py",
        "collection": "model",
        "footprint": (1, 1),
        "kind": "creature",
        "floating": False,
        "joint_blend_radius": 0.08,
        "pose_clip": "attack",
    },
    {
        "name": "tender",
        "script": "source_assets/blender/creatures/tender/build.py",
        "collection": "model",
        "footprint": (1, 1),
        "kind": "creature",
        "floating": False,
        "joint_blend_radius": 0.08,
        "pose_clip": "attack",
    },
    {
        "name": "lash",
        "script": "source_assets/blender/creatures/lash/build.py",
        "collection": "model",
        "footprint": (1, 2),
        "kind": "creature",
        "floating": False,
        "joint_blend_radius": 0.08,
        "pose_clip": "attack",
    },
    {
        "name": "gorger",
        "script": "source_assets/blender/creatures/gorger/build.py",
        "collection": "model",
        "footprint": (1, 5),
        "kind": "creature",
        "floating": False,
        "joint_blend_radius": 0.08,
        "pose_clip": "attack",
    },
    {
        "name": "kite",
        "script": "source_assets/blender/creatures/kite/build.py",
        "collection": "model",
        "footprint": (1, 1),
        "kind": "creature",
        "floating": True,
        "joint_blend_radius": 0.08,
        "pose_clip": "move",
    },
    {
        "name": "bloat",
        "script": "source_assets/blender/creatures/bloat/build.py",
        "collection": "model",
        "footprint": (1, 1),
        "kind": "creature",
        "floating": True,
        "joint_blend_radius": 0.08,
        "pose_clip": "move",
    },
    {
        "name": "maul",
        "script": "source_assets/blender/creatures/maul/build.py",
        "collection": "model",
        "footprint": (2, 2),
        "kind": "creature",
        "floating": False,
        "joint_blend_radius": 0.08,
        "exclude_ground": True,
        "pose_clip": "attack",
    },
    {
        "name": "cinder",
        "script": "source_assets/blender/creatures/cinder/build.py",
        "collection": "model",
        "footprint": (1, 1),
        "kind": "creature",
        "floating": False,
        "joint_blend_radius": 0.08,
        "root_subset": "cinder_middle",
        "center_xy": True,
        "pose_clip": "attack",
    },
    {
        "name": "taker",
        "script": "source_assets/blender/creatures/taker/build.py",
        "collection": "model",
        "footprint": (1, 1),
        "kind": "creature",
        "floating": True,
        "joint_blend_radius": 0.0,
        "pose_clip": "attack",
    },
    {
        "name": "builder",
        "script": "source_assets/blender/creatures/builder/build.py",
        "collection": "model",
        "footprint": (2, 2),
        "kind": "creature",
        "floating": False,
        "joint_blend_radius": 0.0,
        "exclude_ground": True,
        "exclude_workpiece": True,
        "pose_clip": "attack",
    },
    {
        "name": "soldier",
        "script": "source_assets/blender/soldier/body_kit/build.py",
        "collection": "model",
        "footprint": (1, 1),
        "kind": "soldier",
        "floating": False,
        "max_bones": 16,
        "joint_blend_radius": 0.08,
        "pose_clip": "aim",
    },
]

SHEET_UNITS: Tuple[str, ...] = tuple(s["name"] for s in UNIT_SPECS)


def _parse_args() -> argparse.Namespace:
    argv = sys.argv
    if bpy is not None:
        argv = argv[argv.index("--") + 1 :] if "--" in argv else []
    else:
        argv = argv[1:]
    parser = argparse.ArgumentParser(description="Batch-rig all 11 tactical units and export DEM1 v1 binaries.")
    parser.add_argument("--out-dir", type=Path, default=REPO_ROOT / "assets" / "models")
    parser.add_argument("--render-sheet", action="store_true")
    parser.add_argument("--render-only", action="store_true")
    parser.add_argument("--engine", choices=("WORKBENCH", "CYCLES"), default="CYCLES")
    parser.add_argument("--samples", type=int, default=16)
    parser.add_argument("--jobs", type=int, default=max(1, min(4, os.cpu_count() or 1)))
    parser.add_argument("--units", type=str, default="")
    parser.add_argument("--rebuild", action="store_true")
    parser.add_argument("--blender", type=str, default=os.environ.get("BLENDER", "blender"))
    parser.add_argument("--_single-worker", dest="single_worker", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--_stitch-only", dest="stitch_only", action="store_true", help=argparse.SUPPRESS)
    return parser.parse_args(argv)


def _collect_recursive(root) -> List:
    out = []
    seen = set()

    def walk(obj) -> None:
        if obj.name in seen:
            return
        seen.add(obj.name)
        out.append(obj)
        for ch in sorted(obj.children, key=lambda o: o.name):
            walk(ch)

    walk(root)
    return out


def _has_excluded_ancestor(obj, exclude_ground: bool, exclude_workpiece: bool) -> bool:
    cur = obj
    while cur is not None:
        low = cur.name.lower()
        if exclude_ground and (low.endswith("_ground") or low == "ground" or "_ground_" in low):
            return True
        if exclude_workpiece and "workpiece" in low:
            return True
        cur = cur.parent
    return False


def _load_unit_scene(spec: Dict, force_rebuild: bool) -> None:
    script_path = REPO_ROOT / spec["script"]
    blend_path = script_path.parent / "model.blend"
    coll_name = spec["collection"]

    if blend_path.exists() and not force_rebuild:
        sl.reset_scene()
        try:
            with bpy.data.libraries.load(str(blend_path), link=False) as (src, dst):
                if coll_name in src.collections:
                    dst.collections = [coll_name]
            for c in dst.collections:
                if c is not None and c.name not in bpy.context.scene.collection.children:
                    bpy.context.scene.collection.children.link(c)
            if bpy.data.collections.get(coll_name) is not None:
                bpy.context.view_layer.update()
                return
        except (OSError, RuntimeError) as exc:
            print(
                f"[rig_all] Info: {blend_path.name} not readable by this Blender ({exc}); "
                f"rebuilding in-memory via {spec['script']} ...",
                flush=True,
            )

    if not script_path.exists():
        raise FileNotFoundError(f"Missing build script: {script_path}")

    orig_blend_bytes: Optional[bytes] = None
    if blend_path.exists() and not force_rebuild:
        orig_blend_bytes = blend_path.read_bytes()

    sl.reset_scene()
    saved_argv = list(sys.argv)
    saved_path = list(sys.path)
    try:
        sys.argv = [str(script_path)]
        script_dir = str(script_path.parent)
        if script_dir not in sys.path:
            sys.path.insert(0, script_dir)
        runpy.run_path(str(script_path), run_name="__main__")
    finally:
        sys.argv = saved_argv
        sys.path = saved_path
        if orig_blend_bytes is not None:
            blend_path.write_bytes(orig_blend_bytes)


def _gather_unit_objects(spec: Dict) -> List:
    coll_name = spec["collection"]
    coll = bpy.data.collections.get(coll_name)
    if coll is None:
        raise RuntimeError(f"Collection {coll_name!r} not found for {spec['name']}")

    root_subset = spec.get("root_subset")
    if root_subset:
        root_obj = coll.all_objects.get(root_subset) or bpy.data.objects.get(root_subset)
        if root_obj is None:
            raise RuntimeError(f"Expected subset root {root_subset!r} not found for unit {spec['name']}")
        if spec.get("center_xy", False):
            bpy.context.view_layer.update()
            dx = -root_obj.matrix_world.translation.x
            dy = -root_obj.matrix_world.translation.y
            root_obj.location.x += dx
            root_obj.location.y += dy
            bpy.context.view_layer.update()
        raw_objs = _collect_recursive(root_obj)
    else:
        raw_objs = list(coll.all_objects)

    exclude_ground = bool(spec.get("exclude_ground", False))
    exclude_workpiece = bool(spec.get("exclude_workpiece", False))
    filtered = [
        o
        for o in raw_objs
        if not _has_excluded_ancestor(o, exclude_ground=exclude_ground, exclude_workpiece=exclude_workpiece)
    ]
    if not filtered:
        raise RuntimeError(f"No riggable objects remained for unit {spec['name']}")
    return filtered


def _parse_dem_summary(payload: bytes) -> Dict:
    (
        magic,
        ver,
        flags,
        fp0,
        fp1,
        raw_id,
        minx,
        miny,
        minz,
        maxx,
        maxy,
        maxz,
        l0_first,
        l0_cnt,
        l1_first,
        l1_cnt,
        vcount,
        icount,
        bcount,
        ccount,
        _reserved,
    ) = ed.DEM_HEADER_PACK.unpack_from(payload, 0)

    is_skinned = bool(flags & ed.DEM_FLAG_SKINNED)
    vert_stride = 40 if is_skinned else 32
    off = ed.DEM_HEADER_BYTES + vcount * vert_stride + icount * 2
    off += bcount * (1 + ed.MAT3X4_PACK.size)

    clip_names: List[str] = []
    clip_frames: Dict[str, int] = {}
    for _ in range(ccount):
        if off + ed.CLIP_HDR_PACK.size > len(payload):
            break
        raw_name, fcount, _pad = ed.CLIP_HDR_PACK.unpack_from(payload, off)
        off += ed.CLIP_HDR_PACK.size
        cname = raw_name.split(b"\x00", 1)[0].decode("ascii", errors="replace")
        clip_names.append(cname)
        clip_frames[cname] = int(fcount)
        off += fcount * bcount * ed.MAT3X4_PACK.size

    return {
        "magic": magic.decode("ascii", errors="replace"),
        "version": int(ver),
        "flags": int(flags),
        "is_skinned": is_skinned,
        "footprint": [int(fp0), int(fp1)],
        "scale_id": raw_id.split(b"\x00", 1)[0].decode("ascii", errors="replace"),
        "aabb_min": [round(float(minx), 4), round(float(miny), 4), round(float(minz), 4)],
        "aabb_max": [round(float(maxx), 4), round(float(maxy), 4), round(float(maxz), 4)],
        "size_m": [
            round(float(maxx - minx), 4),
            round(float(maxy - miny), 4),
            round(float(maxz - minz), 4),
        ],
        "lod0_first": int(l0_first),
        "lod0_index_count": int(l0_cnt),
        "lod1_first": int(l1_first),
        "lod1_index_count": int(l1_cnt),
        "vertex_count": int(vcount),
        "index_count": int(icount),
        "triangle_count": int(icount // 3),
        "bone_count": int(bcount),
        "clip_count": int(ccount),
        "clips": clip_names,
        "clip_frames": clip_frames,
        "size_bytes": len(payload),
    }


def _srgb_u8_to_hex(r: int, g: int, b: int) -> str:
    return f"#{max(0, min(255, r)):02x}{max(0, min(255, g)):02x}{max(0, min(255, b)):02x}"


def _render_dem_payload_cell(spec: Dict, payload: bytes, out_png: Path, samples: int = 16) -> None:
    (
        _magic,
        _ver,
        flags,
        fp0,
        fp1,
        _raw_id,
        _minx,
        _miny,
        _minz,
        _maxx,
        _maxy,
        _maxz,
        l0_first,
        l0_cnt,
        _l1_first,
        _l1_cnt,
        vcount,
        icount,
        bcount,
        ccount,
        _reserved,
    ) = ed.DEM_HEADER_PACK.unpack_from(payload, 0)

    is_skinned = bool(flags & ed.DEM_FLAG_SKINNED)
    off = ed.DEM_HEADER_BYTES

    raw_verts = []
    for _ in range(vcount):
        (
            px,
            py,
            pz,
            _nx,
            _ny,
            _nz,
            _nw,
            _u,
            _v,
            _ao,
            mat_id,
            _tint,
            cr,
            cg,
            cb,
            _ca,
            em_gain,
            _rsv,
        ) = ed.STATIC_VERT_PACK.unpack_from(payload, off)
        off += ed.STATIC_VERT_PACK.size
        if is_skinned:
            j0, j1, j2, j3, w0, w1, w2, w3 = ed.SKINNED_TAIL_PACK.unpack_from(payload, off)
            off += ed.SKINNED_TAIL_PACK.size
            joints = (j0, j1, j2, j3)
            weights = (w0, w1, w2, w3)
        else:
            joints = (0, 0, 0, 0)
            weights = (255, 0, 0, 0)
        raw_verts.append((px, py, pz, mat_id, (cr, cg, cb), em_gain, joints, weights))

    indices = struct.unpack_from(f"<{icount}H", payload, off)
    off += icount * 2

    rest_palette: List[Tuple[float, ...]] = []
    for _ in range(bcount):
        _parent = struct.unpack_from("<b", payload, off)[0]
        off += 1
        rm = ed.MAT3X4_PACK.unpack_from(payload, off)
        off += ed.MAT3X4_PACK.size
        rest_palette.append(rm)

    target_clip = spec.get("pose_clip", "attack")
    chosen_palette: Optional[List[Tuple[float, ...]]] = None
    for _ in range(ccount):
        raw_name, fcount, _pad = ed.CLIP_HDR_PACK.unpack_from(payload, off)
        off += ed.CLIP_HDR_PACK.size
        cname = raw_name.split(b"\x00", 1)[0].decode("ascii", errors="replace")
        frame_bytes = bcount * ed.MAT3X4_PACK.size
        if cname == target_clip or chosen_palette is None:
            fi = min(max(0, int(round(0.60 * (fcount - 1)))), max(0, fcount - 1))
            f_off = off + fi * frame_bytes
            chosen_palette = [
                ed.MAT3X4_PACK.unpack_from(payload, f_off + bi * ed.MAT3X4_PACK.size)
                for bi in range(bcount)
            ]
        off += fcount * frame_bytes

    palette = chosen_palette if chosen_palette is not None else rest_palette

    bl_verts: List[Tuple[float, float, float]] = []
    for px, py, pz, _mat_id, _rgb, _gain, joints, weights in raw_verts:
        if is_skinned and palette:
            wsum = weights[0] + weights[1] + weights[2] + weights[3]
            winv = 1.0 / float(max(1, wsum))
            gx = gy = gz = 0.0
            for j, w in zip(joints, weights):
                if w > 0 and j < len(palette):
                    wf = float(w) * winv
                    m = palette[j]
                    gx += wf * (m[0] * px + m[1] * py + m[2] * pz + m[3])
                    gy += wf * (m[4] * px + m[5] * py + m[6] * pz + m[7])
                    gz += wf * (m[8] * px + m[9] * py + m[10] * pz + m[11])
        else:
            gx, gy, gz = px, py, pz
        bl_verts.append((gx, -gz, gy))

    sl.reset_scene()
    scene = bpy.context.scene
    tri_indices = indices[l0_first : l0_first + l0_cnt]
    faces: List[Tuple[int, int, int]] = []
    face_mat_slots: List[int] = []
    mat_key_to_slot: Dict[Tuple[Tuple[int, int, int], int, int], int] = {}
    materials = []

    for ti in range(0, len(tri_indices), 3):
        i0, i1, i2 = int(tri_indices[ti]), int(tri_indices[ti + 1]), int(tri_indices[ti + 2])
        if i0 == i1 or i1 == i2 or i0 == i2:
            continue
        _, _, _, mat_id, rgb_u8, em_gain, _, _ = raw_verts[i0]
        gain_bucket = int(round(em_gain / 64.0)) * 64
        mkey = (rgb_u8, int(mat_id), gain_bucket)
        slot = mat_key_to_slot.get(mkey)
        if slot is None:
            slot = len(materials)
            mat_key_to_slot[mkey] = slot
            hexc = _srgb_u8_to_hex(*rgb_u8)
            metallic = 0.85 if mat_id == 2 else 0.0
            roughness = 0.32 if mat_id in (1, 2) else 0.72
            em_hex = hexc if gain_bucket > 0 else None
            em_str = float(gain_bucket) / 256.0 if gain_bucket > 0 else 0.0
            mat, _ = sl.new_material(
                f"dem_mat_{slot}",
                hexc,
                roughness=roughness,
                metallic=metallic,
                emission_hex=em_hex,
                emission_strength=em_str,
            )
            materials.append(mat)
        faces.append((i0, i1, i2))
        face_mat_slots.append(slot)

    me = bpy.data.meshes.new(f"{spec['name']}_dem_mesh")
    me.from_pydata(bl_verts, [], faces)
    for mat in materials:
        me.materials.append(mat)
    for poly, slot in zip(me.polygons, face_mat_slots):
        poly.material_index = slot
        poly.use_smooth = False
    me.update()

    posed_obj = bpy.data.objects.new(f"{spec['name']}_dem_posed", me)
    scene.collection.objects.link(posed_obj)
    if bool(spec.get("floating", False)):
        lo, _ = sl.bounds([posed_obj])
        if lo.z < 0.35:
            posed_obj.location.z += 0.45 - lo.z
    bpy.context.view_layer.update()

    sl.make_ground(footprint=(int(fp0), int(fp1)))
    sl.day_light()
    scene.cycles.samples = max(8, int(samples))
    scene.render.resolution_x = 640
    scene.render.resolution_y = 360
    scene.render.resolution_percentage = 100
    sl.cam_threequarter([posed_obj], elevation_deg=15.0, margin=1.22)
    sl.render(str(out_png))


def _run_single_unit_in_blender(spec: Dict, args: argparse.Namespace, out_dir: Path) -> Dict:
    name = spec["name"]
    out_dem = out_dir / f"{name}.dem"

    if args.render_only and out_dem.is_file():
        payload = out_dem.read_bytes()
    else:
        script_path = REPO_ROOT / spec["script"]
        blend_path = script_path.parent / "model.blend"
        if not blend_path.exists() and not script_path.exists():
            raise FileNotFoundError(f"Missing {spec['script']} and {blend_path}")

        print(f"[rig_all] Loading & rigging {name} ...", flush=True)
        _load_unit_scene(spec, force_rebuild=args.rebuild)

        objs = _gather_unit_objects(spec)
        _arm_obj, _skinned_obj, payload = rig_lib.rig_collection_and_export_dem(
            name=name,
            objs=objs,
            out_dem_path=out_dem,
            footprint=tuple(spec["footprint"]),
            kind=spec["kind"],
            floating=bool(spec["floating"]),
            max_bones=int(spec.get("max_bones", 40)),
            joint_blend_radius=float(spec["joint_blend_radius"]),
        )

    summary = _parse_dem_summary(payload)
    summary["unit"] = name
    summary["dem_file"] = out_dem.name
    summary["source_script"] = spec["script"]
    summary["kind"] = spec["kind"]
    summary["floating"] = bool(spec["floating"])
    summary["joint_blend_radius"] = float(spec["joint_blend_radius"])

    summaries_dir = out_dir / "_summaries"
    summaries_dir.mkdir(parents=True, exist_ok=True)
    (summaries_dir / f"{name}.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")

    print(
        f"[rig_all] OK {name}: {summary['size_bytes']} B, "
        f"{summary['vertex_count']} verts, {summary['triangle_count']} tris, "
        f"{summary['bone_count']} bones, {summary['clip_count']} clips "
        f"({', '.join(summary['clips'])})",
        flush=True,
    )

    if (args.render_sheet or args.render_only) and name in SHEET_UNITS:
        cell_png = out_dir / "_pose_cells" / f"{name}_{spec.get('pose_clip', 'pose')}.png"
        _render_dem_payload_cell(spec=spec, payload=payload, out_png=cell_png, samples=args.samples)
        print(f"[rig_all] Rendered posed DEM1 cell {cell_png}", flush=True)

    return summary


def _stitch_sheet_in_blender(cell_paths: Sequence[Path], out_sheet: Path) -> None:
    sl.reset_scene()
    existing = [str(p) for p in cell_paths if p.exists()]
    if not existing:
        return
    sl.contact_sheet(existing, str(out_sheet), columns=4, cell_width=480)


def main() -> int:
    args = _parse_args()
    out_dir: Path = args.out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    if args.stitch_only:
        if bpy is None:
            raise RuntimeError("--_stitch-only must run inside Blender")
        cells = [
            out_dir / "_pose_cells" / f"{s['name']}_{s.get('pose_clip', 'pose')}.png"
            for s in UNIT_SPECS
            if s["name"] in SHEET_UNITS
        ]
        out_sheet = out_dir / "rig_poses_contact.png"
        _stitch_sheet_in_blender(cells, out_sheet)
        print(f"[rig_all] Wrote {out_sheet}", flush=True)
        return 0

    wanted = {u.strip() for u in args.units.split(",") if u.strip()}
    specs = [s for s in UNIT_SPECS if not wanted or s["name"] in wanted]
    if not specs:
        print(f"ERROR: No matching units for --units={args.units!r}", file=sys.stderr)
        return 1

    if args.single_worker:
        if bpy is None:
            raise RuntimeError("--_single-worker must run inside Blender")
        for spec in specs:
            _run_single_unit_in_blender(spec, args, out_dir)
        return 0

    blender_bin = bpy.app.binary_path if (bpy is not None and getattr(bpy.app, "binary_path", "")) else args.blender
    missing_scripts: List[str] = []
    valid_specs: List[Dict] = []

    for spec in specs:
        script_path = REPO_ROOT / spec["script"]
        blend_path = script_path.parent / "model.blend"
        dem_path = out_dir / f"{spec['name']}.dem"
        if args.render_only and dem_path.is_file():
            valid_specs.append(spec)
        elif not blend_path.exists() and not script_path.exists():
            print(f"WARNING: skipping {spec['name']} (missing {spec['script']})", file=sys.stderr)
            missing_scripts.append(spec["script"])
        else:
            valid_specs.append(spec)

    def _launch_unit(spec: Dict) -> Dict:
        name = spec["name"]
        cmd = [
            str(blender_bin),
            "-b",
            "--factory-startup",
            "--python-exit-code",
            "1",
            "--python",
            str(Path(__file__).resolve()),
            "--",
            "--_single-worker",
            "--out-dir",
            str(out_dir),
            "--units",
            name,
            "--engine",
            args.engine,
            "--samples",
            str(args.samples),
        ]
        if args.render_sheet:
            cmd.append("--render-sheet")
        if args.render_only:
            cmd.append("--render-only")
        if args.rebuild:
            cmd.append("--rebuild")
        subprocess.run(cmd, check=True)
        summary_file = out_dir / "_summaries" / f"{name}.json"
        return json.loads(summary_file.read_text(encoding="utf-8"))

    jobs = max(1, min(int(args.jobs), len(valid_specs)))
    if jobs > 1:
        with ThreadPoolExecutor(max_workers=jobs) as pool:
            manifest_units = list(pool.map(_launch_unit, valid_specs))
    else:
        manifest_units = [_launch_unit(spec) for spec in valid_specs]

    manifest = {
        "schema_version": 1,
        "format": "DEM1",
        "dem_version": ed.DEM_VERSION,
        "anim_hz": ed.DEM_ANIM_HZ,
        "expected_unit_count": len(UNIT_SPECS),
        "exported_unit_count": len(manifest_units),
        "missing_scripts": missing_scripts,
        "units": manifest_units,
    }
    manifest_path = out_dir / "rig_manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(f"[rig_all] Wrote {manifest_path} ({len(manifest_units)}/{len(specs)} units)", flush=True)

    if args.render_sheet or args.render_only:
        cells = [
            out_dir / "_pose_cells" / f"{s['name']}_{s.get('pose_clip', 'pose')}.png"
            for s in valid_specs
            if s["name"] in SHEET_UNITS
        ]
        existing_cells = [p for p in cells if p.exists()]
        if existing_cells:
            out_sheet = out_dir / "rig_poses_contact.png"
            if bpy is not None:
                _stitch_sheet_in_blender(existing_cells, out_sheet)
            else:
                subprocess.run(
                    [
                        str(blender_bin),
                        "-b",
                        "--factory-startup",
                        "--python-exit-code",
                        "1",
                        "--python",
                        str(Path(__file__).resolve()),
                        "--",
                        "--_stitch-only",
                        "--out-dir",
                        str(out_dir),
                    ],
                    check=True,
                )
            print(f"[rig_all] Wrote {out_sheet} ({len(existing_cells)} posed cells)", flush=True)

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
