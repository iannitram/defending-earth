# Handoff: Swarm Wave 2 and the Design Fan-Out Queue

Updated 2026-12-17 after Wave 1 (Neon + Hydrogen Builders, Carbon Review & Fix). Supersedes the 2026-11-13
first-round handoff while keeping every standing rule and first-round lesson.
Read `AGENTS.md` first; its rules stand above this file.

## What Wave 1 Finished (2026-12-17)

1. **Full codebase and lore audit (`docs/DESIGN_AUDIT.md`):** audited
   `docs/ROADMAP.md` (Working draft 4) against `src/`, `docs/LORE.md` (through
   the tenth session), `source_assets/scale/scale_sheet.json`,
   `source_assets/blender/creatures/VERDICTS.md`, and `docs/briefs/*.md`.
2. **`D1` companion-doc & rules-reference sync completed in Wave 1 (`Neon` + `Carbon`):** synced `docs/CODE_MAP.md` (verified `src/` line counts and open questions through item 73), `docs/ART_BIBLE.md`, `docs/NAMES.md`, `docs/STATUS.md`, the `docs/LORE.md` open-questions tail, `MECHANICS.md`, and `mechanics.json`.
3. **`docs/ROADMAP.md` upgraded to Working draft 5 (2026-12-17):**
   - Applied all tenth-session (`D1_docs_decisions`) updates in `ROADMAP.md`:
     `2 m` square anchor (`1.8 m` soldier height), 11 ribbons × 5 levels = 55
     designs (`RIFLE` .. `CHARMED`, cloth bar + dull-metal studs + three studs
     inside a level-5 frame), `RIBBON BOARD` / `CITATION` / `BOOK OF CITATIONS`,
     dark grey-green service dress uniform (file, pool service record, memorial
     wall), 24 face sliders in 6 groups of 4 + age + weight on MPFB2 CC0
     shapes, 6 portrait stages (`New` .. `The stare`), multinational
     grey-green starting kit, creature marks and multi-square footprints,
     refugee harnesses deferred until bodies are accepted, Phase 3
     flashlight/flare progress and Package 0 step 1 + slice 1 committed
     status, questions 26 / 35 / 39 / 60 marked answered, and items 62 to 73
     reconciled without duplicates (including light steadying fear-of-the-dark
     numbers in Q70).
   - Expanded concrete engineering designs for:
     - Phase 3 light & shadow arbitration (`24` lamps, `4` shadow tiles,
       hand-flare 4-way round shadow preemption, `<= 6` merged fire lamps,
       `<= 8` Glow pool lamps, `SkyLamp` `-1.5` stop hold-back, and `G5` Poly
       Haven EXR sky measurement with `state_look_hand` fallback).
     - Phase 4 `.dem` binary model, animation, and 4-slot baked texture atlas
       + `BonePalette` contract fitting miniquad's `12`-texture-slot and
       `60,000`-vertex (`MB_MAX`) / `65,535`-index ceilings, paired with
       `VERDICTS.md` second-pass creature fixes.
     - Two-step `2 m` square & multi-square unit rollout (`K1` drawing-only
       first; Step B rule migration + single-unit hit deduplication in
       `walk_line`, `fly_stray`, `explode`, and `tick_smoke_and_fire`).
     - Package 0 headless simulation Slices 2–5, Decision G child `Dice`
       streams (`world_dice`, `recruit_dice`, `crew_dice`, `trait_dice`,
       `spot_dice`), `SaveEnvelope` (`IRON MAN MODE`, `FIXED DICE`), and
       `--bench` / `--agent-play` + 3 structured calibration/coverage reports.
     - `2 m` modular map recipes (`40–80` pieces, gated on a single-building
       frame-time and `65,535`-vertex test) and 3-state breakable props
       (`Whole` -> `Damaged` -> `Wreck`).
     - Proposed package homes (to confirm in Q45) for Ribbon History,
       Shielding, Bonds & Partner-Loss Roll, Moment of the Battle, Memorial
       Wall, and Deployments; non-colliding item-slot lookup for kind-11 human
       worker (avoiding occupied slots `61` `LIVE TENDER` and `72` `SPINE`);
       and the Swarm Wave Schedule.
   - **Dependency fix found in audit:** `H1_soldier_kit` loads
     `source_assets/mpfb2_cc0/3dobjs/`, which does not exist until
     `P1_mpfb_fetch` runs. `H1` now explicitly waits on `P1` alongside `H2`.

## Where Everything Is

| What | Where |
|---|---|
| 2026-12-17 code & design gap audit | `docs/DESIGN_AUDIT.md` |
| Master plan, engineering designs & Swarm Wave Schedule | `docs/ROADMAP.md` (Working draft 5, 2026-12-17) |
| Open questions for the owner, numbered | `docs/ROADMAP.md`, "Still to decide with the user", items 1 to 73 (tenth-session & audit items: 61 to 73) |
| Current snapshot & known flaws | `docs/STATUS.md` |
| Every settled lore & design answer | `docs/LORE.md` (sessions 1 to 10) |
| Every on-screen name & fixed-order table warning | `docs/NAMES.md` |
| Visual rules & first-round lighting/model lessons | `docs/ART_BIBLE.md` |
| Code layout, shader pipeline & tuned constants | `docs/CODE_MAP.md` |
| Per-job briefs & runner | `docs/briefs/` (`README.md`, `run_job.sh`) |
| Scale sheet & Python helpers | `source_assets/scale/scale_sheet.json`, `scale_lib.py`, `size_chart.py` |
| First-round creature verdicts (`C01`–`C08`) | `source_assets/blender/creatures/VERDICTS.md` |

## Standing Rules for Every Wave

1. **Original work only.** Never name, copy, or allude to any existing
   commercial game, film, or real military unit.
2. **Lore belongs to the owner.** Never invent lore, names, or rules. Ask
   open decisions with recommended option first; record answers in
   `docs/LORE.md`.
3. **Strict lane isolation.** Shared files (`src/`, data tables,
   `docs/NAMES.md`, `docs/CODE_MAP.md`) are edited by **one builder at a
   time**, never two concurrently. Folder-lane jobs write only inside their
   assigned `source_assets/...` folder.
4. **Keep the engine.** Rust + `macroquad 0.4.16` (`miniquad 0.4.11`). Stay at
   or below `65,535` vertices per drawcall (`MB_MAX = 60_000`) and `12`
   textures per shader pass (`scene_mat` uses `8` today).
5. **No job launches the game window.** Every launch flashes on the owner's
   display (`DISPLAY=:0`). Only the lead launches sparingly for screenshot
   judging or `--self-test`.
6. **Point `--self-test` at a scratch file** (for example
   `/tmp/selftest_result.json`), never at tracked files in `checks/`.
7. **Background Flatpak Blender only:**
   `flatpak run org.blender.Blender -b --python "<full repo path>/<script>.py"`.
   Flatpak Blender cannot read `/tmp`; keep scripts inside the job's folder
   and remove `__pycache__` afterwards.
8. **Commit or push only when asked.** Never commit personal details, real
   people's names/photos, or `pool.json` / save files.

## Wave 2 Queue (Immediate Next)

Wave 2 pairs the `src/` code-hygiene + `2 m` square + fire/Glow work with the
independent folder-lane asset jobs. Because `K1`, `G3`, and `G4` all touch
`src/tactical.rs`, the `src/` steps run **strictly sequentially** while up to
four isolated folder jobs run alongside them.

### A. `src/` Lane (Strictly Sequential: Step 1 -> Step 2 -> Step 3 -> Step 4)

1. **Compiler Warning Cleanup (`Neon`, small pre-step):**
   - Clear the 2 dead-code warnings when compiling `examples/lightlab.rs`
     (`SkyState::{ALL, name, index, from_name}` at `src/sky.rs:198` and
     `globe_sun_dir` at `src/sky.rs:324`) and the `Cargo.toml` unused
     `serde` warning so `cargo build --release` and
     `cargo build --release --example lightlab` compile with **zero warnings**.
   - Touch no rules and no dice.
2. **`K1_two_metre_squares` (`Neon` / Opus — brief: `docs/briefs/K1_two_metre_squares.md`):**
   - Set `pub const TILE: f32 = 2.0;` in `src/tactical.rs` (check main shadow
     radius `34.0` -> `42.0 m` (`21.0 * TILE`) so the `52 m × 52 m` board corners and low-sun shadows stay
     covered).
   - Preserve exact rule behaviour via `RULE_SQUARE_M: f32 = 1.65` wherever
     `TILE` enters a rule (`stray_miss_squares`, `src/tactical.rs` lines
     614–618).
   - Scale the procedural box soldier in `draw_soldier` from `~1.72 m` to
     `1.80 m` tall to match `scale_sheet.json`.
   - Add a unit test checking `(TILE - square_m).abs() < 1e-6` against
     `source_assets/scale/scale_sheet.json`.
   - Update the `TILE` line in `docs/CODE_MAP.md`.
   - Gate: `cargo test --release` passes and `--self-test /tmp/selftest.json`
     is unchanged.
3. **`G3_fire` (`Hydrogen` / Fable — brief: `docs/briefs/G3_fire.md`):**
   - Camera-facing scrolling-noise flame sheets (`30` white-hot base -> yellow
     -> `6` orange -> dark red wisps; `1.5 m` ground flames, `1.5×` height on
     trees/bushes), darkening grey-brown smoke rising `>= 15 m` (lit orange
     below, sky above), rising embers, scorch colour, and `--fx fire` (`3×3`
     burning patch + nearest tree/bush).
   - Merge neighbouring burning squares into at most **6** fire-group point
     lamps (`1.2 m` high, `(1.0, 0.55, 0.22)` pushed warm, `16 m` reach,
     `/ 35` night-scaled strength, `20%` flicker at `3–7 Hz`, `0.3 m`
     position wander). Keep `3×3` patch + tree under `2 ms`.
4. **`G4_glow` (`Hydrogen` / Fable — brief: `docs/briefs/G4_glow.md`):**
   - Sick yellow-green (`0.78, 0.90, 0.12`) uneven ragged pools (surface
     radiance `3.5` so it never clips white, drifting veins, `10 cm` dark wet
     rim, `±8%` 4 s pulse) and `5 m` broken spit streak, plus `--fx glow`
     (`0.8 m`, `1.6 m`, `2.4 m` pools + spit streak).
   - Cap Glow point lamps to the **8** pools nearest `cam.target` while
     drawing all pool surfaces, and wire the 24-lamp priority budget in
     `tactical::draw` (`1` round-shadow flare + `<= 6` fire + `<= 8` Glow +
     remaining cone flashlights, keeping `FLASH_POOL`, `FLARE_*`, `SKY_*`, and
     `SKY_NIGHT_STOPS` intact).

### B. Folder Lane (Parallel Asset Jobs — Isolated Folders, At Most 4 At Once)

Start immediately in Wave 2 (no unbuilt dependencies):
- **`P1_mpfb_fetch`** (Sonnet — `docs/briefs/P1_mpfb_fetch.md`): fetch MPFB2
  `v2.0.18` `3dobjs/`, `targets/`, `mesh_metadata/`, and licence files into
  `source_assets/mpfb2_cc0/`, verify explicit CC0 wording, ensure **zero
  `.py` files** are kept, write `SOURCE.md`, and add `## Human base mesh` to
  `CREDITS.md`. *(Run first so `H1` and `H2` unblock quickly.)*
- **`C09_taker`** (Fable — `docs/briefs/C09_taker.md`): build the taker
  (Brooder) in 4 forms (`travel`, `scout`, `spit`, `melt`) + wreck in
  `source_assets/blender/creatures/taker/` using the exact same 12 etched
  triangular plates, 3 ring arcs, and `0.4 m` black cube core.
- **`C10_builder`** (Fable — `docs/briefs/C10_builder.md`): build the builder
  (Lathe) in 4 forms (`travel`, `repair`, `make_cover`, `build_taker`) + wreck
  in `source_assets/blender/creatures/builder/` (`2×2` spread, 6 curved
  `2.6 m` blades, `0.7 m` collar, `0.5 m` black sphere core).
- **`R1_ribbons`** (Fable — `docs/briefs/R1_ribbons.md`): generate all `55`
  ribbon bar PNGs (`11` ribbons × `5` levels at `700×200`), `sheet_all.png`,
  `board_full.png`, `board_example_a/b.png`, `board_small.png` (`96 px`), and
  `ribbons.json` in `source_assets/ribbons/`.

## Wave 3 Queue (Immediately After Wave 2 & `P1` Complete)

1. **`G5_skies` (`Hydrogen` / Fable — `docs/briefs/G5_skies.md`):**
   - Download 2k EXRs `overcast_soil_puresky`, `mud_road_puresky`, and
     `kloppenheim_02_puresky` into `source_assets/polyhaven/skies/` with
     `SOURCE.md` (requires active network / Tailscale exit node if on the
     restricted home network; use plain user-agent `asset-fetch`).
   - Run `source_assets/blender/sky/make_photo_looks.py` ->
     `photo_states.json`, wire `Overcast`, `Storm` (`30%` overcast brightness,
     `R × 0.90`, `B × 1.08`), and `Night` (scaled to full-moon baseline,
     keeping `moon_lit` dimming) into `src/gfx.rs` while keeping
     `state_look_hand` as fallback, and credit the three skies in
     `CREDITS.md`. **Closes Graphics Phase 3.**
2. **Dependent Soldier & Dress-Uniform Chain (Folder Lane, Fable):**
   - **`H1_soldier_kit`** (`source_assets/blender/soldier/body_kit/`, waits on
     `P1`): `1.8 m` standing soldier in plain grey-green multinational kit
     (`<= 30,000` tris), including `08_aerial_squad.png`.
   - **`H2_head`** (`source_assets/blender/soldier/head/`, waits on `P1`):
     `head_lib.py`, `sliders.json`, and check sheets for the `24 + 2` sliders
     (neutral, 6 group sheets, age/weight, 12 random faces, 6 extremes) for
     owner review of the final slider list (Q39).
   - **`H3_portraits`** (`source_assets/blender/soldier/portraits/`, waits on
     `H2`): 6 service stages (`New` .. `The stare`) + eyebrow scar example on
     seeds 11 and 23, plus `stages.json`.
   - **`R2_dress_uniform`** (`source_assets/blender/soldier/dress/`, waits on
     `H2`, `H3`, `R1`, `P1`): dark grey-green service dress renders for
     `01_file.png`, `02_service_record.png`, `03_memorial.png`,
     `04_board_close.png`, and `05_plain.png`.
3. **Automatic Size Checks (`Neon` / Sonnet — `docs/briefs/S1_size_checks.md`,
   waits on `C09`, `C10`, `H1`):**
   - Write and run `source_assets/scale/check_sizes.py` ->
     `source_assets/scale/size_report.md` across all 10 creatures and the
     soldier.
4. **`tactical.rs` Simulation/Draw Split & Package 0 Slices 2–3 (`Neon`):**
   - Split `src/tactical.rs` into simulation (`src/tactical.rs`) and rendering
     (`src/tactical_draw.rs`) and build Package 0 Slices 2 & 3 (unifying unit
     facing convention and symmetric `OVERWATCH`) so `Neon` and `Hydrogen`
     never contend on one file again. (`D1` companion doc sync finished in Wave 1.)

## Things That Bit Round 1 (Keep In Sight)

- **Divide brief ground-light strengths by `35`** before putting them into
  `Lamp.strength`, then verify in a night screenshot. Leave emissive core
  values (`30` flame core, `3.5` Glow surface) unscaled.
- **Do not touch eye-tuned constants** in `src/tactical.rs`: `FLASH_POOL`
  (`0.07`), `FLARE_*`, `SKY_*`, and `SKY_NIGHT_STOPS` (`-1.5`).
- **`--frametime` prints `0.00 ms` under `--screenshot`.** Measure frame cost
  in a timed live run (`--t` / interactive loop), including the still-owed
  frame-cost measurements for flashlights and flares and the two owed
  flashlight shots (dusk duststorm and noon `--lights on`).
- **Second-pass creature fixes (`VERDICTS.md`) wait for the texture pass** and
  owner answers on Q65 (Maul `3.5 m` height + dead spike) and Q66 (moss/plant
  growth).

## Carbon Gate Checklist (Run Before Closing Any Wave)

- [ ] `cargo build --release` and `cargo build --release --example lightlab` —
      **0 warnings, 0 errors**.
- [ ] `cargo test --release` — all unit tests pass (including `TILE == 2.0`
      scale-sheet test after `K1`).
- [ ] `DISPLAY=:0 ./target/release/defending_earth --self-test /tmp/selftest_result.json`
      (on owner machine, sparingly) — matches expected baseline.
- [ ] `git status` & diff review — no stray files outside job scope, no
      `__pycache__`, no personal/pool data, fixed-order table slots intact.
- [ ] Visual judging by eye on every `renders/contact.png` and every new
      `--fx` / sky screenshot (3 harsh art-director rounds).
