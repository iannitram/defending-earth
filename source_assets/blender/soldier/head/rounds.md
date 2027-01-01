# Head (H2) Build Rounds

## Round 1: Verified Data Wiring and Core Builder
- Connected `head_lib.py` and `sliders.json` to the verified CC0 files in `source_assets/mpfb2_cc0/` (`base.obj`, `basemesh_vertex_groups.json`, and 64 `.target.gz` morph files across 26 sliders).
- Added the right-handed decimetre-to-metre transform (`+X` left, `-Y` front, `+Z` up) so face winding and outward normals stay intact.
- Cut `g body` cleanly above the upper shoulders (`cut_y_dm = 4.55`) and excluded all `helper-*` and `joint-*` rig cubes except the two eyeballs.

## Round 2: Eye Socket Tracking, Shaders, and Skull Cap
- Added mean-delta tracking from surrounding eyelid and socket rim vertices to translate `helper-l-eye` and `helper-r-eye` after every morph so eyeballs never clip or sink behind morphed sockets.
- Built procedural Principled BSDF skin shader (subsurface scattering, subtle cheek/nose warmth, lip zone tint, pore-scale bump and roughness variation) plus non-geometric wear hooks (`wear_stage`, `scar`, `stubble`) for H3 and R2.
- Built procedural eye shader aligned to local `-Y` front (sclera, limbus ring, iris fibres, dark pupil, clearcoat sheen) and a close-fitting dark grey matte cloth skull cap offset slightly outside the upper cranium.

## Round 3: Conservative Limits, Extreme Damping, and Photo-Booth Sheets
- Tuned per-slider caps (`0.65`–`0.70`) and L2-norm damping when more than 8 sliders are pushed at once so all-`±1` extreme faces stay readable and free of self-intersection.
- Authored `render.py` with soft front-left key light, weak fill, subtle rim, mid-grey `#747678` backdrop, and `85 mm` lens to produce neutral hero portraits, six 4×3 slider sheets, the Age/Weight sheet, twelve seeded faces, six extreme seeds, and `contact.png`.
- Note: Headless Blender Cycles render and visual critique are executed in Wave 22.
