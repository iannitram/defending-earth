# Soldier Service Dress Uniform Rounds (R2)

## Round 1: Body Alignment and Tailored Uniform Meshes
- Measured `source_assets/mpfb2_cc0/3dobjs/base.obj` (`g body`) directly to confirm decimetre scale (`0.1`), neck height, shoulder width, and chest front plane (`front_minY ≈ -0.160 m`).
- Built `load_mpfb2_upper_body(...)` keeping only the upper torso, chest, neck, and shoulders so raw arms and head never clip through the jacket or head rig.
- Layered the shirt (`#b9bfb2`), tie (`#2a2f2b`), matte wool twill jacket (`#39413a`), notched lapels (`collar`, `lapel_l`, `lapel_r`), front placket, `4` front buttons (`#7d776c`), `2` plain shoulder straps with buttons, and `2` flapped pleated chest pockets (`pocket_l`, `pocket_r`).

## Round 2: Head Integration and Proud Physical Ribbon Board
- Imported Portrait Stage 3 directly from `../portraits/stages.json` and seated the `head_lib.py` head cleanly onto the neck/collar height.
- Mounted the dark `2 mm` backing plate and RGBA ribbon texture (`board_example_a.png` `2112x236` or `board_example_b.png` `2112x424`) on the wearer's left chest (`+X`), `8 mm` above `pocket_l`, standing `1.8 mm` proud of the wool so it casts a real contact shadow.

## Round 3: Five-Shot Batch Renderer and Verification Prep
- Added `render.py` generating `01_file.png`, `02_service_record.png`, `03_memorial.png` (saturation `0.40`, quiet vignette, `#17191a` backdrop), `04_board_close.png` (angled close-up with side-raking light), `05_plain.png`, and `contact.png`.
- Checked Python syntax with `python3 -m py_compile` on `build.py` and `render.py`.
- Next step (Wave 22): headless Blender 4.3.2 Cycles render and visual critique check of collar-to-neck seam, lapel symmetry, wool weave scale, and ribbon board contact shadow in `04_board_close.png`.
