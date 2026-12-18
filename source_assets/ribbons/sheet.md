# Ribbons and the Ribbon Board

Soldiers earn ribbons as they specialise in battle. Each ribbon has five levels,
and earning a higher level replaces the lower bar on the soldier's dress uniform.
The eleven names below are final and match the words shown on screen.

## The ribbon bar

Every bar is a flat piece of woven cloth 35 mm wide and 10 mm tall. Each bar
picture (`bars/<name>_<level>.png`) is drawn straight on at 700 by 200 pixels
on a clear background, with 20 pixels of clear margin round all four sides
(active bar 660 by 160 pixels, or 18.86 pixels per millimetre horizontally).

The cloth has a fine ribbed weave running from top to bottom, soft woven edges,
and matte colours lit softly from the upper left. All stripes run from top to
bottom and sit symmetrically about the middle (17.5 mm) except on `CHARMED`.

## The eleven ribbons

| Order | Name | Base colour | Stripes (across the 35 mm bar) |
|---|---|---|---|
| 1 | `RIFLE` | dark green `#3d4a36` | two thin sand `#b5a27a` stripes, 1.5 mm wide, 3 mm in from each end (3.0–4.5 mm and 30.5–32.0 mm) |
| 2 | `SHOTGUN` | rust `#7a3b22` | one wide black `#1c1c1c` band in the centre, 9 mm wide (13.0–22.0 mm) |
| 3 | `KNIFE` | steel grey `#6d7378` | one thin dark red `#7d1f1f` line in the centre, 1.5 mm wide (16.75–18.25 mm) |
| 4 | `EXPLOSIVES` | black `#1c1c1c` | two burnt orange `#b8571c` bands, 4 mm wide each, centred 7 mm either side of middle (8.5–12.5 mm and 22.5–26.5 mm) |
| 5 | `MEDIC` | off-white `#cfc8b6` | one dark red `#6e1b1b` band in the centre, 7 mm wide (14.0–21.0 mm) |
| 6 | `SCOUT` | sand `#a8946a` | three thin dark green `#3d4a36` lines in the centre, 1.5 mm wide with 1.5 mm gaps (13.75–15.25 mm, 16.75–18.25 mm, 19.75–21.25 mm) |
| 7 | `OVERWATCH` | navy `#26324a` | two pale grey `#b9bcc0` stripes, 2 mm wide, flush at each end (0.0–2.0 mm and 33.0–35.0 mm) |
| 8 | `REACH` | deep violet `#3b2a4f` | one thin dull gold `#9a7b2e` line in the centre, 1.5 mm wide (16.75–18.25 mm) |
| 9 | `SURVIVOR` | dark grey `#3a3a3a` | two pale blue `#8fa3b0` stripes, 5 mm wide, flush at each end (0.0–5.0 mm and 30.0–35.0 mm) |
| 10 | `CREATURES` | brown-purple `#45303a` | two amber-brown `#b27a1e` lines, 2 mm wide each, centred 5 mm either side of middle (11.5–13.5 mm and 21.5–23.5 mm) |
| 11 | `CHARMED` | bottle green `#1f4a3a` | one silver-white `#c9c9c4` line, 2 mm wide, off centre at 10 mm from the left end (9.0–11.0 mm) |

## The five levels

Every level uses the same woven cloth for that ribbon and adds dull grey-brown
matte metal (`#7d776c`, never shiny and never gold):

- **Level 1:** bare cloth.
- **Level 2:** one metal stud in the centre (17.5 mm).
- **Level 3:** two metal studs, 6 mm apart, centred (14.5 mm and 20.5 mm).
- **Level 4:** three metal studs, 6 mm apart, centred (11.5 mm, 17.5 mm and 23.5 mm).
- **Level 5:** three metal studs as at level 4, plus a 0.6 mm matte metal frame
  with square corners all round the edge of the bar.

Each stud is a low circular dome 2.2 mm across with a soft highlight on its
upper-left side and a small contact shadow where it presses into the cloth.

## The ribbon board

Ribbons are mounted on a dark matte backing (`#23272a`) in rows of three:

- Bars keep the fixed order of the table above, filling each row from top left.
- Gaps are 1.5 mm between bars in a row and 1.5 mm between rows.
- Backing shows 2 mm wide round the outer edges.
- If the last row has one or two bars, that row is centred horizontally.

## Files in this folder

- `ribbons.json` — machine-readable sizes, hex colours, stripe positions in millimetres, level rules and board rules.
- `build.py` — repeatable Python script (`python3 source_assets/ribbons/build.py`) that draws all 55 bars, the overview sheet and the four board pictures.
- `bars/<name>_<level>.png` — all 55 individual bars (`rifle_1.png` to `charmed_5.png`).
- `sheet_all.png` — 11 by 5 labelled grid on a mid-grey background.
- `board_full.png` — all 11 ribbons at level 1 on one board.
- `board_example_a.png` — `RIFLE 4`, `MEDIC 2`, `SURVIVOR 1`.
- `board_example_b.png` — `RIFLE 2`, `SCOUT 3`, `OVERWATCH 5` on the top row, and `CREATURES 2`, `CHARMED 1` centred on the second row.
- `board_small.png` — `board_example_b.png` reduced in linear light to 96 pixels wide.
- `rounds.md` — notes from the three visual judging and refinement rounds.
