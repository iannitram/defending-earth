# Soldier Service Dress Uniform Sheet (R2)

Plain summary of the tailored service dress uniform worn over the MPFB2 upper torso with a Stage 3 portrait head.
No flags, rank insignia, badges, name tapes, candles, ribbons, or real-world symbols appear anywhere on the uniform or memorial backdrop.
Hair is a later job; the plain dark grey close-fitting cap (`#343739`) from `head_lib.py` is worn for now.

## Body, Head, and Framing

| Setting | Value |
| --- | --- |
| Base torso mesh | `source_assets/mpfb2_cc0/3dobjs/base.obj` (`g body`), metric scale `0.1` |
| Head rig | `head_lib.py` with `include_cap=True`, Portrait Stage 3 from `../portraits/stages.json` |
| Pose | Square to camera facing `-Y`, shoulders level, arms down at sides out of frame |
| Output size | `768 x 960` px (4:5) |
| Lens | `85 mm`, level with the chin |
| Framing | Top of head to just below the chest pockets via `cam.data.shift_y` |
| Render engine | Cycles CPU, `64` default / `96` final samples, OIDN denoising, `AgX` |

## Uniform Parts and Materials

| Part | Colour | Roughness | Notes |
| --- | --- | --- | --- |
| Shirt | `#b9bfb2` | `0.82` | Crisp collar and V-opening framing the neck |
| Tie | `#2a2f2b` | `0.86` | Simple triangular knot and flat blade tucked into jacket V |
| Jacket | `#39413a` | `0.90` | Matte wool twill weave bump, overlapping front placket, notched lapels (`collar`, `lapel_l`, `lapel_r`) |
| Buttons | `#7d776c` | `0.55` | `4` front buttons, `2` shoulder-strap buttons, `2` chest-pocket flap buttons |
| Shoulder straps | `#39413a` | `0.90` | `2` plain epaulettes, 1 small button near collar on each |
| Chest pockets | `#39413a` | `0.90` | `2` flapped chest pockets (`pocket_l`, `pocket_r`) with pleated patch |

## Physical Ribbon Board Mounting

| Property | Value |
| --- | --- |
| Position | Wearer's left chest (`+X`, right side of rendered image) |
| Clearance above pocket | `8 mm` (`0.008 m`) above left chest pocket flap |
| Standoff from cloth | `1.8 mm` (`0.0018 m`) proud of wool surface for real contact shadow |
| Backing plate | `2 mm` (`0.002 m`) dark backing (`#181a19`) |
| Single bar size | `35 mm x 10 mm` (`0.035 m x 0.010 m`) |
| `board_example_a.png` | `2112 x 236` RGBA, 1 row of 3 bars (`105 mm x 10 mm`) |
| `board_example_b.png` | `2112 x 424` RGBA, 2 rows of 3 bars (`105 mm x 20 mm`) |

## Render Set (`renders/`)

| File | Seed | Skin tone | Backdrop | Ribbon board | Treatment |
| --- | --- | --- | --- | --- | --- |
| `01_file.png` | `11` | `2` | `#6d7072` | `board_example_a.png` | Standard Stage 3 file photo |
| `02_service_record.png` | `23` | `5` | `#6d7072` | `board_example_b.png` | Steady gaze, 2-row board |
| `03_memorial.png` | `11` | `2` | `#17191a` | `board_example_a.png` | Saturation cut `60%` (`0.40`), quiet corner vignette |
| `04_board_close.png` | `11` | `2` | `#6d7072` | `board_example_b.png` | Angled close-up proving proud physical mount and shadow |
| `05_plain.png` | `11` | `2` | `#6d7072` | None | Unadorned uniform jacket |
| `contact.png` | — | — | — | — | All 5 images tiled with labels |
