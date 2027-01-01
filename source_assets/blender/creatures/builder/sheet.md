# Builder — `LATHE` (`C10_builder`)

## Plain description
A cold field machine made from dark metal that repairs broken gear, raises low cover walls, and assembles new units on the ground. It has no flesh, no face, no electrical arcs, and no living signs. Every form uses the same small set of parts: one smooth black sphere in the middle, one thin floating black ring around it, six tall curved leaf blades hovering symmetrically around the ring with clean air gaps, and (when working) one hair-thin steady amber beam descending straight from the bottom of the sphere to the work piece.

## Scale and footprint
Numbers come from `source_assets/scale/scale_sheet.json`:

| Field | Value |
|---|---|
| Footprint | 2 × 2 squares (4.0 m × 4.0 m) |
| Spread (Form 2, Repair) | 3.60 m diameter across the six pointed feet |
| Blade length target | 2.60 m along the curved spine |
| Blade max width / thickness | 0.35 m wide at belly / 0.03 m thick |
| Core sphere | 0.50 m diameter, perfectly smooth black sphere |
| Floating collar | 0.70 m outer diameter, thin black ring |
| Closed bud (Form 1, Travel) | 1.80 m outer diameter |
| Working beam | Hair-thin 3.8 mm radius steady amber beam |
| Triangle budget | Under 22,000 triangles per single form |

## Materials and colour
- **Core (`mat_core_metal`)**: Dark metal `#0b0b0c`, metallic 1.0, roughness 0.30, smooth shaded.
- **Blade legs (`mat_blade_metal`)**: Dark metal `#0b0b0c`, metallic 1.0, roughness 0.35.
- **Floating collar (`mat_collar_metal`)**: Dark metal `#0b0b0c`, metallic 1.0, roughness 0.35.
- **Outer blade etching (`mat_blade_gold`)**: Dull gold `#8a6a2a`, non-glowing, metallic 0.85, roughness 0.42. Three fine measuring circles, one spine line, and four cross ticks raised 1.5 mm proud on the outer face.
- **Light seams and beam (`mat_amber_glow`)**: Steady amber `#ffa01e`, emission strength 6.0. Used only in the three hairline latitude seams on the core (`-28°`, `0°`, `+28°`), one hairline seam along each blade's inner edge, and the hair-thin working beam. The core never glows as a whole.
- **Dead seams (`mat_amber_dark`)**: Dark unlit brown-black `#1c1206`, no emission, used in the `dead` wreck.
- **Glow pool (`mat_glow_pool`)**: Yellow-green `#c8e61e`, emission strength 5.0, used beside the cage in Form 4 (`build_taker`).

## Five forms in `model.blend`
1. **Travel (`travel`, root `builder_travel`)**: Six blades folded into a closed bud 1.80 m across hiding the core inside. Three alternating blades (`0, 2, 4`) reach 0.40 m below the bud down to `Z = 0.00 m`; the other three (`1, 3, 5`) clasp over the top.
2. **Repair (`model`, root `builder`, primary `2×2` form)**: Six blades spread wide at `60°` intervals with feet planted on `Z = 0.00 m` across a 3.60 m circle. The core hangs low with its bottom at `Z = 0.60 m` (centre `Z = 0.85 m`) inside the floating 0.70 m collar. Blade crests arch up to `Z ≈ 1.80 m`. The hair-thin amber beam hits a flat black 0.75 m cracked triangular plate on `Z = 0.01 m` (kept unparented as `repair_workpiece` so `size.json` measures only the machine).
3. **Make cover (`make_cover`, root `builder_make_cover`)**: Four rear/side blades planted on `Z = 0.00 m`, two front blades reaching forward toward a low wall 1.50 m in front (`y = -1.50 m`). The wall (`make_cover_wall`) uses exact 0.50 m × 0.25 m × 0.25 m dark blocks stacked 2.00 m wide by 1.00 m tall with the top row half-finished (two blocks). The core hovers at `Z = 1.20 m` with the amber beam touching the last placed block.
4. **Build a taker (`build_taker`, root `builder_build_taker`)**: All six blades stand close in a 1.60 m vertical cage around a half-built unit (`build_taker_target`: a hovering 0.40 m black cube at `Z = 0.90 m` with seven triangular plates hanging around it and five stacked neatly below). The core hovers at `Z = 2.00 m` sending the amber beam straight down onto the cube. Beside the cage sits a 1.20 m wide pool of yellow-green Glow (`build_taker_glow_pool`).
5. **Wreck (`dead`, root `dead_builder`)**: Shut down flat on `Z = 0.00 m`. Six curved blades lie outward like petals of a dead flower, the 0.70 m collar rests tilted beside the centre, and the 0.50 m smooth black sphere sits whole in the middle (`Z = 0.25 m` centre) with all seams dark and unlit.

## Check pictures
- `01_front.png`, `02_side.png`, `03_threequarter.png`, `04_aerial.png` (2×2 footprint outline), `05_size.png` (soldier stand-in + 1 m bar)
- `06_night.png`: Form 4 at night, lit only by amber seams, working beam, and Glow pool
- `07_detail.png`: Close view of core sphere, latitude seams, floating collar, and hovering blade crowns in Form 2
- `08_dead.png`: Wreck from three-quarter view at 35° elevation
- `09_travel.png`: Form 1 closed bud
- `10_make_cover.png`: Form 3 with half-finished block wall
- `11_build_taker.png`: Form 4 cage with half-built cube and Glow pool
- `12_forms_row.png`: All four active forms lined up in orthographic side view with soldier stand-in and 1 m bar
- `contact.png`: Four-column contact sheet combining all views
