# Soldier Body and Kit (H1) Build Rounds

## Round 1: CC0 Body Import, Alert Pose, and Triangle Budget
- Loaded `g body` and eyeballs from `source_assets/mpfb2_cc0/3dobjs/base.obj` using the shared `head_lib.obj_to_blender` transform (`+X` left, `-Y` front, `+Z` up).
- Applied smooth joint-pivot posing from `basemesh_vertex_groups.json` to move from the relaxed A-pose into the standing alert pose: feet `~0.30 m` apart on `Z = 0`, arms bent across the lower chest to hold the angled rifle block.
- Partitioned body vertices into `body_skin`, `fatigues_jacket`, `fatigues_trousers`, `gloves`, and `boots` with `DECIMATE` ratios (`0.42–0.46`) so total post-modifier triangles stay well under `26,000`.

## Round 2: Full Tactical Kit and Grounding
- Added helmet shell with wrinkled cloth cover, plain chin strap, and empty short side rail stubs.
- Added plate carrier (front/back plates, shoulder straps, sides, webbing loops), three front magazine pouches, left-hip medical pouch, right-hip utility pouch, high left-back radio pouch with short stub aerial, `~25 L` backpack with rolled mat underneath, wide belt with right-rear canteen, kneepads, and the plain `0.85 m` dark-grey rifle placeholder angled down-left.
- Normalized root scale so the top of the covered helmet lands at exact `Z = 1.800 m` with boot soles on `Z = 0`.

## Round 3: Size Metadata, DEM Rig Export, and Check Renders
- Wrote `size.json` via `sl.write_size_json` before calling `rig_lib.rig_collection_and_export_dem(..., footprint=(1, 1), kind="soldier")` to export `soldier.dem`, keeping the `rigged` collection hidden from renders.
- Authored `render.py` to generate `01_front`, `02_side`, `03_threequarter`, `04_aerial` (with `1×1` footprint), `05_size` (with reference soldier, `1 m` scale bar, and `1.0 × 2.1 m` door frame from `scale_sheet.json`), `06_back`, `07_detail`, `08_aerial_squad` (6 copies across adjacent `2.0 m` squares), and `contact.png`.
- Note: Headless Blender Cycles render and visual critique are executed in Wave 22.
