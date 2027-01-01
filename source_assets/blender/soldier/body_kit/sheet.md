# Soldier Body and Kit (H1)

A standing alert soldier in full base field kit, built from the verified CC0 base body in `source_assets/mpfb2_cc0/` and procedural gear parts. All colours are plain matte tones with no real flags, badges, camo patterns, or weapon brand names.

## Target Scale and Footprint
- **Scale sheet entry**: `soldier` (`source_assets/scale/scale_sheet.json`)
- **Footprint**: `1 × 1` square (`2.0 m × 2.0 m`)
- **Standing height (with covered helmet)**: `1.800 m` on `Z = 0`
- **Width with kit**: `~0.70 m` (`0.68–0.71 m`)
- **Depth with pack**: `~0.45 m` (`0.43–0.47 m`)
- **Triangle budget**: decimated base garments keep total post-modifier triangles `<= 26,000` (under the `30,000` limit).

## Pose
- Standing alert pose facing `-Y`, character left on `+X`.
- Boots spaced `~0.30 m` apart on `Z = 0`.
- Arms bent naturally across the lower chest holding the `0.85 m` placeholder dark-grey rifle block, muzzle angled down-left (`+X, -Y, -Z`).

## Parts Under Root `soldier`
| Part | Colour | Roughness | Notes |
|------|--------|-----------|-------|
| `body_skin`, `eye_l`, `eye_r` | Skin tone 3 (`#b98a66`), brown iris | `0.42–0.55` | Head, neck, and eyeballs from `head_lib`. |
| `fatigues_jacket`, `fatigues_trousers` | Muted grey-green (`#5c6455`) | `0.88` | Subtle cloth weave bump and faint dust wear; trousers bloused into boots. |
| `helmet`, `chin_strap_l/r`, `helmet_rail_l/r` | Cover `#5c6455`, strap `#3b3e38`, rails `#2b2d2c` | `0.88 / 0.84 / 0.58` | Modern helmet shell with wrinkled cloth cover, plain chin strap, empty short side rail stubs. |
| `plate_carrier_front/back`, `carrier_strap_l/r`, `carrier_side_l/r`, `webbing_f_1..4` | Darker green-grey (`#4b5245`) | `0.86` | Front/back plates, shoulder straps, side cummerbund, horizontal webbing loops. |
| `mag_pouch_1..3` | `#4b5245` | `0.86` | Three front magazine pouches. |
| `med_pouch_l`, `util_pouch_r` | `#4b5245` | `0.86` | Square left-hip medical pouch, small right-hip utility pouch. |
| `radio_pouch_l`, `radio_aerial` | `#3c4137`, `#2b2d2c` | `0.84 / 0.58` | High left-back radio pouch with short stub aerial. |
| `pack`, `mat_roll` | `#4b5245`, `#3b3e38` | `0.86 / 0.84` | ~25 L backpack with strapped rolled mat underneath. |
| `belt`, `canteen_r` | `#3c4137` | `0.84` | Wide waist belt and right-rear canteen. |
| `gloves`, `kneepads` | Matte dark grey (`#2f3133`) | `0.76` | Hands and knee protection. |
| `boots` | Scuffed dark brown-black (`#2a2622`) | `0.78` | Grounded flat on `Z = 0`. |
| `rifle_placeholder` | Dark grey (`#282b2d`) | `0.54` | Plain `0.85 m` block rifle (stock, receiver, handguard, barrel, grip, magazine). |

## Outputs
- `model.blend`: `model` collection (visible) and `rigged` collection (`hide_render = True`).
- `size.json`: written before rigging via `sl.write_size_json`.
- `soldier.dem`: `DEM1` v1 skinned mesh with `24 Hz` procedural clips exported via `rig_lib.rig_collection_and_export_dem`.
