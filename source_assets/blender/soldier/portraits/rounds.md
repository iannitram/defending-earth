# Soldier Portraits Wear Rounds (H3)

## Round 1: Stage Spec and Non-Destructive Pipeline
- Defined `stages.json` covering Stages 1 to 6 plus the `scar_left_brow` event mark.
- Locked all 26 face sliders untouched across stages so identity stays identical from Stage 1 to Stage 6.
- Added `inspect_head(...)` normalization in `build.py` so `portraits/` and `dress/` work whether `head_lib.build_head(...)` returns a metadata dict or a root Blender object.

## Round 2: Framing, Cumulative Overlays, and Gaze
- Set level `85 mm` camera at `Z = eye_z` with `cam.data.shift_y` placing the eyes exactly one-third down from the top of the `768 x 960` frame.
- Implemented world-space procedural overlays spliced onto the head Principled BSDF for left-cheek smudge, brow dust, weathering redness, added roughness, crow's-feet lines, under-eye darkening, shading-only cheek hollowing, per-soldier stubble, vertical brow furrows, mouth-part line, and the `3 cm` pale healed eyebrow scar with brow gap.
- Added eye yaw (`-6 deg` in Stage 1, `0 deg` in Stages 2 to 6) and vergence control (`focus_distance_m = 100.0` in Stage 6 for the parallel stare).

## Round 3: Batch Render and Verification Prep
- Added `render.py` to generate all 12 stage images, `s11_stage4_scar.png`, `row_s11.png`, `row_s23.png`, and `contact.png`.
- Checked Python syntax with `python3 -m py_compile` on `build.py` and `render.py`.
- Next step (Wave 22): headless Blender 4.3.2 Cycles render and visual critique check of eye-line placement, lighting contrast at Stage 5 (`70 deg`), saturation cut at Stage 6 (`0.55`), and scar legibility.
