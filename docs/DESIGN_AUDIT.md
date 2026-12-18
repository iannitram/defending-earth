# DEFENDING EARTH — DESIGN & ARCHITECTURE AUDIT

Written 2026-12-17 (Wave 1, Hydrogen Builder) against `main` commit `b50f9db689e83b1328a0e4c81d700407d8335863`.

This audit compares `docs/ROADMAP.md` (Working draft 4, 2026-11-13) and `docs/HANDOFF.md` against the actual Rust code in `src/`, the settled decisions in `docs/LORE.md` (through the tenth session), the scale sheet (`source_assets/scale/scale_sheet.json`), the first-round creature verdicts (`source_assets/blender/creatures/VERDICTS.md`), and the second-round briefs (`docs/briefs/*.md`).

---

## 1. What in `docs/ROADMAP.md` Was Out of Date Against `src/` and `docs/LORE.md`

### 1.1 Tenth-Session Decisions Still Marked "To Settle" in `ROADMAP.md`

The owner answered six rounds of design questions in the tenth session (`docs/LORE.md`, lines 1093–1234), and twelve first-round jobs ran and were judged (`S0`, `G1`, `G2`, `C01` to `C08`). Job `D1_docs_decisions` had not run yet, leaving Draft 4 of `ROADMAP.md` stale in ten places:

| Area | Stale text in `ROADMAP.md` (Draft 4) | Actual state in `LORE.md`, `source_assets/`, and `src/` |
|---|---|---|
| Scale sheet anchor | Lines 86–87, 258–259, and Q26 (line 1634) say the battlefield square size is "to settle with the user before modelling starts". | Settled at `2 m` across with `1.8 m` soldier height (`LORE.md` line 1106; `source_assets/scale/scale_sheet.json` `anchor.square_m = 2.0`). `src/tactical.rs` line 10 still holds `TILE = 1.65`, waiting for job `K1`. |
| Graphics Phase 3 status | Lines 18–19 and 70–74 list all of Phase 3 ("flashlights, flares, fire") as unstarted next work. | Weapon-mounted flashlights (`G1`, `FLASH_*`, lines 4113–4210) and both flares (`G2`, `FLARE_*` hand flare and `SKY_*` parachute sky flare, `set_lamps_round`, `SkyLamp`, `SKY_NIGHT_STOPS = -1.5`, lines 4220–4570) are built and committed in `src/gfx.rs` and `src/tactical.rs`. Fire (`G3`), yellow-green Glow (`G4`), and the three Poly Haven sky photographs (`G5`) remain. |
| Ribbons count, names, and levels | Line 81, catalogue line 144, and Q35/Q60 say "ten ribbons, five levels each, 50 designs" and mark ribbon names, level visuals, and the luck ribbon's name "to settle". | Settled at **11 ribbons × 5 levels = 55 designs**: `RIFLE`, `SHOTGUN`, `KNIFE`, `EXPLOSIVES`, `MEDIC`, `SCOUT`, `OVERWATCH`, `REACH`, `SURVIVOR`, `CREATURES`, and `CHARMED` (`LORE.md` lines 1176–1183, `R1_ribbons.md`). Each bar is woven cloth (`35 mm × 10 mm`): bare cloth at level 1, 1/2/3 dull-metal studs (`#7d776c`) at levels 2–4, and three dull-metal studs inside a thin `0.6 mm` dull-metal frame at level 5. `RIBBON BOARD`, `CITATION`, and `BOOK OF CITATIONS` are final on-screen names. What `CHARMED` gives in play remains Q61. |
| Dress uniform and placement | Catalogue line 145 marks dress uniform look and where it is seen as "to settle". | Settled (`LORE.md` lines 1184–1189, `R2_dress_uniform.md`): plain dark grey-green service dress jacket (`#39413a`), pale grey-green shirt, dark tie, no flag or real insignia, `RIBBON BOARD` on the left chest. Shown as a head-and-chest picture on the soldier's file, the pool page's service record, and for the fallen on the memorial wall (colour cut by 60 percent against near-black `#17191a`). |
| 3D head base and face sliders | Catalogue line 143, `10b` line 1511, and Q39 mark the slider list open and list MPFB2 only as a research note. | Settled (`LORE.md` lines 1153–1160, `P1_mpfb_fetch.md`, `H2_head.md`): built directly on MPFB2 `v2.0.18` CC0 base mesh and shape targets (data only; no GPL add-on code shipped), driven by **24 face sliders in 6 groups of 4** (head shape, brow and eyes, nose, mouth and lips, jaw and chin, cheeks and ears) **plus age and weight** (26 total; exact list confirmed when the `H2` head sheet is shown). |
| Six portrait stages | `3e` (line 1032) and `ART_BIBLE.md` leave the six stages undescribed. | Settled (`LORE.md` lines 1161–1168, `H3_portraits.md`): face geometry never changes across service; wear builds through skin, eyes, grime, and light across `1. New`, `2. Blooded`, `3. Seasoned`, `4. Worn`, `5. Hard`, and `6. The stare`. |
| Starting soldier kit | Not recorded in the Phase 4 catalogue row. | Settled (`LORE.md` lines 1169–1173, `H1_soldier_kit.md`): one plain multinational kit across all biomes — muted grey-green fatigues (`#5c6455`), darker green-grey plate carrier (`#4b5245`), cloth-covered helmet, pouches, and 25 L pack, with no flag or real pattern. |
| Creature marks, signs, and footprints | Catalogue lines 147–149 leave Cinder marks, Maul spike shape, buried Gorger sign strength, multi-square footprints, and refugee harness timing open. | Settled (`LORE.md` lines 1115–1147, `scale_sheet.json`): Lash confirmed; Bloat look settled (`1.5 m` stretched translucent amber-grey gas sac veined in red, dark Spine ribs, limp feelers); Cinder shows **no Registrar marks at all**; Maul carries a black square-sided stake (`~1.0 m` proud on the upper back, broken `0.7 m` ring collar, amber lenses); buried Gorger sign is faint (`~1` square slowly heaving `4 cm` + thin dust wisp); footprints settled (`2×2` Maul and Lathe, `1×2` Lash, `1×1` head-out / `1×5` surfaced or dead Gorger, `1×1` Regent at `3.6 m` tall, `1×1` others); refugee harnesses wait until Regent, Tender, and Lash bodies are accepted. |
| Glow colour and fear-of-the-dark light rule | Line 1007 says a soldier afraid of the dark is afraid for the whole night battle; items 62–69 omit the light-steadying numbers question. | Settled (`LORE.md` lines 1203–1209): Glow is sick yellow-green (`#c8e61e`, distinct from Registrar amber and fire/Maul/Cinder orange). Standing in light from a flare, flashlight beam, or fire steadies the fear of the dark in Package 3 (fire light does not help a soldier who also fears fire); exact numbers are to settle (added as Q70). |
| Folder-lane `H1` dependency bug | `ROADMAP.md` line 511 (`Waits for: nothing`) and `HANDOFF.md` line 88 say `H1_soldier_kit` and `P1_mpfb_fetch` can start at once. | `H1_soldier_kit.md` line 176 loads `source_assets/mpfb2_cc0/3dobjs/`, which does not exist in `source_assets/` until `P1_mpfb_fetch` downloads and verifies it. Starting `H1` before `P1` finishes forces an immediate `UNDECIDED:` stop. `H1` must wait for `P1`. |

### 1.2 Committed Code Status Out of Date in `ROADMAP.md`

- **Package 0 Step 1 and Battle-Rules Slice 1 are already committed on `main` (`b50f9db`).**
  - `ROADMAP.md` line 625 ("Nothing has been built yet"), line 812 ("Built 2026-11-13, not yet committed"), and line 818 ("Built 2026-11-13, not yet committed") predate the commit of `src/dice.rs` and the Slice 1 shot pipeline in `src/tactical.rs`.
  - What is live in `src/` today:
    1. `src/dice.rs` (177 lines): `Dice` with `Roll` logging (`who`, `what`, `odds`, `roll`, `passed`), `from_seed`, `for_battle(campaign_seed, battle_number)`, `check`, `check_roll`, `range`, `index`, and `generator` (7 unit tests).
    2. `ShotOdds` and `Battle::shot_odds` / `shot_detail` / `line_of_fire` / `walk_line` (`src/tactical.rs` lines 392–554, 1055–1122): single formula for shown and rolled hit chance (`0..=100` clamp only, height `±10`, weapon comfortable ranges, `-10` light cover, `-25` heavy cover including friendly units).
    3. `Battle::resolve_shot` -> `Vec<ShotEvent>` and `Battle::play_shot` (`src/tactical.rs` lines 674–770, 1443–1756): window-free trigger-pull resolution, `round_outcome` single-roll band split, `fly_stray` tracer-aligned stray walk, scenery HP damage (`strike_scenery`, `damage_obstacle`), `50..=150%` `roll_damage` (`src/data.rs` line 599), `hit_unit`, `kill_unit`, friendly-fire morale fractions (`25%` unhurt, `50%` hurt, `100%` death), and `Battle.incidents` (`IncidentKind`, 19 unit tests in `odds_tests` (`33` total unit tests across `dice`, `sky`, and `tactical`)).
  - What in Package 0 is **not** built yet: Slices 2 to 5, campaign state extraction and Decision G child dice streams, `BattleOutcome` struct, `SaveEnvelope` (`IRON MAN MODE` and `FIXED DICE`), the new-campaign `SEED` input and debrief `ROLL LOG` screen, and `--bench` / `--agent-play`.

---

## 2. Architectural & Integration Gaps Found Against `src/`

### 2.1 Moving-Lamp (`MAX_LAMPS = 24`) and Shadow-Atlas (`MAX_LAMP_SHADOWS = 4`) Contention

In `src/gfx.rs` (lines 329–333, 579–588, 797–838) and `src/tactical.rs` (lines 4636–4665):
- The scene and beam shaders compile fixed uniform arrays of `MAX_LAMPS = 24` moving lamps and `MAX_LAMP_SHADOWS = 4` shadow view-projection matrices (`1024×1024` tiles packed `2×2` inside one `2048×2048` `Depth32` texture, `LampShadow`).
- Today `tactical::draw` pushes all active soldier flashlights (`flashlights`) followed by all ground hand flares (`hand_flare_lamps`) and passes the hand flare nearest `cam.target` as `round` to `set_lamps_round`.
- **Contention gap 1 (shadow preemption):** When `round` is `Some(i)`, `set_lamps_round` sets `self.lamp_round = true` and uses all four `1024×1024` tiles for one point flare's `+X, +Z, -X, -Z` horizontal frustums (`ROUND_NEAR = 0.15`). Every cone flashlight loses shadows while even one hand flare burns, and a second hand flare casts no shadows at all.
- **Contention gap 2 (24-lamp overflow & camera-pan popping):** Adding `G3` fire (up to 6 merged fire-group lamps) and `G4` Glow (up to 8 pool lamps, plus spit streaks) alongside 8–12 human flashlights and 1–3 thrown hand flares pushes candidate lamps past `24` (`12 + 2 + 6 + 8 = 28+`). Today `set_lamps_round` truncates purely by distance to `cam.target`, with no per-class reservation and no hysteresis (stickiness for lamps already lit last frame). Panning the camera across a firefight can abruptly wink out a fire group or the selected soldier's beam.
- **Contention gap 3 (low-lamp grazing attenuation in `G4`):** `ART_BIBLE.md` line 353 and the post-flare addendum in `G4_glow.md` line 154 warn that a point light `0.25 m` above ground skims at grazing `N·L` angles (`dot(n, l) = h / sqrt(r^2 + h^2)`) and dies within `3 m`, whereas `G4_glow.md` line 113 places each Glow pool lamp `0.2 m` high with reach up to `6 m`. Computing `lamp.strength` from the target brightness `1 m` outside the pool's rim (`1.2 / 35` in night-scaled radiance) partially compensates at `1 m`, but `GLOW_LIGHT_UP` must be kept as a dedicated named constant so eye-tuning can lift it (`0.35–0.60 m`) if wider pools starve at `3–6 m`.
- **Contention gap 4 (whole-map night exposure):** `SkyLamp` claims the `4096×4096` `ShadowMap` at night and requires `SKY_NIGHT_STOPS = -1.5` on `Lens.ev_bias` (`tactical.rs` line 4688) so centre-weighted auto-exposure (`METER_FS`) does not expose night up to flat grey daylight. Package 8's dark-side Moon lighting will face the exact same metering trap unless every whole-map night light declares an explicit `ev_bias` hold-back.

### 2.2 Miniquad 12-Texture-Slot Ceiling & 65,535-Vertex Draw Buffer Budget

- **Texture-slot ceiling (`12` max in `miniquad 0.4.11`):**
  - `Gfx::new` (`src/gfx.rs` line 629) already binds **8 textures** on `scene_mat`:
    `0: ShadowMap`, `1: GroundMap`, `2: GrassA`, `3: GrassB`, `4: Soil`, `5: Mud`, `6: Gravel`, `7: LampShadow`.
  - That leaves **4 texture slots (`8..11`)** if lit 3D models draw inside `scene_mat`, or requires a paired `scene_model_mat` that drops the 5 ground-only grain samplers (`GrassA..Gravel`) when drawing non-ground meshes (`v_mat >= 1.0`). Designing the model pipeline around **3 baked PBR/emission/tint atlas textures + 1 GPU bone-matrix palette texture = 4 slots** fits inside the existing 12-slot ceiling even in a single unified material, while dropping `GrassA..Gravel` in a dedicated model material keeps 5 extra slots in reserve if multi-page atlases are ever needed.
- **Vertex & draw-pass ceiling (`60,000` chunk split / `65,535` hard cap):**
  - `src/main.rs` line 2326 calls `gl_set_drawcall_buffer_capacity(65_535, 400_000)`. `MB_MAX = 60_000` (`tactical.rs` line 2606) and `Geo` (`gfx.rs` line 50) split 16-bit `u16` indexed meshes at `60,000` vertices; exceeding `65,535` scrambles indices across merged macroquad batches.
  - Today `build_scene` rebuilds all geometry on the CPU every frame and draws `&sm.lit` up to **6 times per frame** (`1` sun/skyflare shadow pass + up to `4` lamp shadow passes + `1` HDR scene pass).
  - First-round Blender source models allow up to `40,000` triangles (`30,000` for `H1` soldier). Twelve soldiers plus sixteen creatures at raw `30k–40k` triangles would approach `1,000,000` triangles × `6` passes = `6,000,000` triangles per frame, blowing the `16.6 ms` (`60 fps`) budget.
  - The Phase 4 model exporter must therefore bake high-detail normals/AO from the `30k–40k` sculpt onto **decimated game-ready meshes** (`1,500–3,500` tris LOD0 for units, `35–45%` LOD1 for shadow passes, `150–600` tris for modular building pieces) held in persistent GPU meshes rather than CPU-rebuilt `MB` vectors.

### 2.3 Multi-Square Unit Footprints & Single-Unit Hit Deduplication

`scale_sheet.json` settles multi-square footprints (`2×2` Maul and Lathe, `1×2` Lash, `1×5` surfaced/dead Gorger vs `1×1` head-out). Every spatial rule in `src/tactical.rs` currently assumes `1×1` point units (`u.x.round() as i32, u.y.round() as i32`):
1. **`unit_at(x, y)` (line 1124) & `square_of(i)` (line 1518):** check only a single rounded coordinate.
2. **`walk_line` / `line_of_fire` (lines 533, 1062):**
   - A line crossing two squares of one friendly `2×2` or `1×2` unit would add `CoverKind::Friend(u)` twice (`-50` penalty instead of `-25`, and two cover-hit slices).
   - A shot aimed at a `2×2` target's anchor square can cross another square of that *same target* before reaching the anchor; without excluding all target footprint squares from cover/blocking, a `2×2` target would block or penalize shots aimed at itself.
3. **`fly_stray` (lines 1524–1576):**
   - `stray_squares(from, aim, reach, at)` skips only the single `at` square. For a multi-square target, the tracer continuing past `at` enters the target's adjacent footprint square and would roll `"stray hits unit"` against the aimed target, violating rule `T2` ("a stray never hits the unit it was aimed at").
   - A stray slicing diagonally across a `2×2` Maul or lengthwise down a `1×5` Gorger visits 2 to 5 of its squares and would roll `"stray hits unit"` up to 5 times for one bullet unless deduplicated with a per-round `tested_units` bitset.
4. **`explode` (lines 1998–2024):**
   - Currently measures Euclidean distance from `(tx, ty)` to the single point `(u.x, u.y)`. When units occupy multiple squares, distance must be `min` distance from `(tx, ty)` to any square in `unit_squares(i)`, evaluated **once per unit** in the unit loop (never inside the `dx/dy` tile loop, which would apply 4 or 5 blast damage rolls to one Maul or Gorger).
5. **`tick_smoke_and_fire` (lines 1333–1354):**
   - Currently loops over all `26×26` burning tiles and damages `self.unit_at(x, y)` per tile. A `1×5` Gorger lying across 4 burning tiles would take 4 separate burn hits and `-32` morale in one turn start unless burn damage iterates over `units` once (using the hottest burning square under the unit's footprint).
6. **`walk_cost`, `path_to`, and `reachable` (lines 1139–1232):**
   - Must sweep the full destination `w × d` footprint (oriented by facing for `1×2` Lash and `1×5` Gorger), ignoring the moving unit's own current squares while checking bounds, `obstacle == 0`, cliff limits, and other living units.
7. **Visual overhang vs rule footprint (`VERDICTS.md` & `C10_builder.md`, Q64):**
   - Wild Maul (`4.01 m` > `4.0 m`), dead Maul (`~3×3` squares), dead Lathe wreck (`6 × 2.6 m` fallen blades > `5.2 m` across), Bloat dead stain (`2.5 m`), Kite threads (`0.7 m` overhang), and Lash rifle barrel (`scale_sheet.json` cheats) spill outside their rule footprints and need a clean separation between rule occupancy squares and non-blocking visual bounds.

### 2.4 Kind-11 Human Worker Item-Slot Collision (`SURFACE_ITEMS` Slots 61 and 72)

In `src/data.rs` (lines 72–124):
- Land creature kinds today are `0..=10` (`Tender` = 0 .. `Cinder` = 10, with `8` = `Trestle` to be marked `RESERVED` in Package 1b).
- Corpse items sit at `50 + kind` (slots `50..=60`).
- Live captive items sit at `61 + kind` (slots `61..=71`).
- **Slot `61` is `"LIVE TENDER"`** (`61 + 0`), and **slot `72` is `"SPINE"`** (with slot `73` = `"GLOW"`).
- Package 7b appends the human worker as creature **`kind = 11`**. Naive arithmetic gives corpse slot `50 + 11 = 61` (**overwriting/granting `"LIVE TENDER"`**) and captive slot `61 + 11 = 72` (**overwriting/granting `"SPINE"`**).
- **Mandatory safeguard:** Ban raw `50 + kind` / `61 + kind` arithmetic across `src/`. Provide `GameData::corpse_item_slot(underwater: bool, kind: u8) -> Option<u8>` and `GameData::captive_item_slot(underwater: bool, kind: u8) -> Option<u8>` returning `Some(50 + kind)` / `Some(61 + kind)` only for `kind <= 10 && kind != 8`, and for `kind == 11` returning either `None` (recommended default: fallen/stunned copies do not enter warehouse stores as alien specimens) or dedicated free land slots `74` and `75` if the owner chooses to store them (added as Q72).

### 2.5 Deterministic Child-Dice Isolation & `--self-test` Invariance

In `src/dice.rs`, `src/main.rs` (lines 361–368, 528–674, 705–719, 798–924), and `src/tactical.rs` (lines 2513–2538):
- **Shared `Game.dice` stream breaks Decision G:** Today `Game.dice` is shared by `make_soldier` (draws child `generator` calls for `Look` and `Stats`), `spawn_ufo`, `roll_alien`, interception/dogfight rolls, and monthly ticks. Any player click that hires a soldier or scrambles an interceptor at a different minute shifts every later UFO spawn and alien crew roll.
- **`--self-test` calls `new_campaign(0)` before `start_selftest`:** `new_campaign(0)` creates 8 starting soldiers via `make_soldier`. If Package 3a deals a Strength and a Fear using `Game.dice`, or Package 10a rolls pool arrival on `Game.dice`, `Game.dice` shifts (and if any battle roll ever touches soldier creation or passive per-step checks like Package 4 Gorger spotting on `Battle.dice`, `Battle.dice` shifts).
- **Mandatory architecture:**
  1. Split campaign randomness into independent domain streams derived from `mix64(campaign_seed ^ TAG)`: `world_dice`, `recruit_dice`, `crew_dice(site_id)`, and `trait_dice(campaign_seed, soldier_id)`.
  2. Keep `Battle.dice` (`Dice::for_battle(campaign_seed, battle_number)`) strictly for active combat resolution, and isolate passive per-tile perception checks (such as buried Gorger sign spotting) onto a deterministic child stream `spot_dice(campaign_seed, battle_number)` so adding passive checks never perturbs existing shot/damage roll sequences in `--self-test`.

### 2.6 Remaining `&mut Game` Couplings, Frame-Time Simulation Leakage, Live `src/` Bugs & Compiler Warnings

1. **~25 `tactical.rs` methods still take `g: &mut Game`:** While `resolve_shot` is window-free, movement (`update_units`, `opportunity_fire`), morale/turn ticks (`start_player_turn`, `tick_smoke_and_fire`, `check_unit_panic`), alien AI (`update_ai`, `alien_fire`), Reach (`execute_psi_probe/panic/control`), and blasts (`explode`, `throw_grenade`, `throw_smoke`) remain coupled to `Game` (`audio`, `ui`, `effects`, `screen_flash`).
2. **Frame-time (`dt`) leakage into rules:**
   - `update_units(g, dt)` (`tactical.rs` lines 2150–2181) advances units at `3.1 * dt` tiles/sec and only deducts `walk_cost`, recomputes visibility, and fires `opportunity_fire` when `dist <= speed * dt`.
   - `update_ai(g, dt)` (`tactical.rs` lines 2079–2148) waits `0.40 s` of wall-clock `dt` per alien (`self.alien_timer < 0.40`).
   - Both violate the Fifth-Session rule (*"the rules resolve each action at once and the picture plays it back at its own speed, so frame rate cannot change an outcome"*) and block fast headless benchmarking in Package 0.
3. **Asymmetric Reach, movement highlight, facing, economy, and blast bugs still live in `src/`:**
   - `reachable` (line 1217) only searches 4 cardinal neighbours and truncates at `.take(90)`, while `path_to` (line 1188) walks all 8 directions including diagonals (`×1.5` cost).
   - `opportunity_fire` (line 2183) fires automatically for any non-moving side without an `OVERWATCH` state; in practice only aliens react during `Phase::Player` (`line 2172` gates `opportunity_fire` on `u.side == Side::Player && self.phase == Phase::Player`!).
   - Player Reach (`execute_psi_panic`, line 1846) and alien Reach (`update_ai`, line 2106) use different defence and morale-drain formulas instead of one shared Reach roll.
   - Alien close combat (`update_ai`, line 2120) still clones `g.data.weapons[0]` (`SERVICE PISTOL`) instead of a per-creature natural weapon.
   - **Facing-angle axis mismatch (`tactical.rs:1246` vs `1634, 2674, 3743, 4206`):** `order_move` computes `facing = dy.atan2(dx)` (`0 rad = +X` East), whereas `hit_unit` armour facing, `draw_soldier`, and `flashlights` read `(facing.sin(), facing.cos())` (`0 rad = +Y` South) — aiming front armour and weapon flashlights 90° off walk direction and misorienting `1×2`/`1×5` footprints unless unified in Slice 2.
   - **`SEPARATE TERMS` funding-delta ordering bug (`main.rs:1098–1103`):** `monthly_tick` zeroes `n.funding = 0` before computing `n.last_delta = -n.funding`, recording `0` instead of the lost monthly contribution.
   - **Unchecked ground-click blast (`tactical.rs:2325–2346`):** right-clicking empty ground with `Cat::Cannon` or `Cat::Launcher` calls `explode` directly with no line-of-fire, range, or hit roll (Slice 5 fix).
   - **`opportunity_fire` early `break` & duplicate shooter (`tactical.rs:2189–2211`):** `break` exits the defender loop after the first reaction shot attempt even when it misses, while a single defender can react repeatedly on consecutive tiles of one walk (Slice 2 `OVERWATCH` fix).
   - **Stun threshold & dead-captive resale bug (`tactical.rs:1313, 1658, 2576`; `main.rs:1215`; `base.rs:1424`):** `hit_unit` checks `stun >= max_hp` while `kill_unit` and `finalize` check `stun >= hp`, and finishing a live-captive study logs that the captive died without removing it from `Base.captured_aliens`, leaving dead captives sellable as `"LIVE ALIEN CAPTIVE"` for $45,000.
4. **Current compiler warnings (`cargo check`):**
   - `examples/lightlab.rs` includes `src/sky.rs` directly and emits 2 dead-code warnings (`SkyState::{ALL, name, index, from_name}` at `src/sky.rs:198` and `globe_sun_dir` at `src/sky.rs:324`).
   - `Cargo.toml:8` emits 1 `unused_dependencies` warning on `serde` because no struct derives `Serialize`/`Deserialize` yet (until `SaveEnvelope` and `PoolSoldier` land, or Wave 2 cleans up warnings).

### 2.7 Unassigned Seventh- and Eighth-Session Story Systems

Six owner-approved story mechanics sit in `docs/LORE.md` (Seventh Session lines 827–873; Eighth Session later part lines 938–945) without assigned package homes or data-flow specs in `ROADMAP.md` (flagged by Q45):
1. **Ribbon History** (mission, date, and tipping deed per ribbon level) -> belongs in **Package `3f`** (`Soldier.ribbon_history`).
2. **Shielding** (standing in line of fire causes an enemy shot at a friend behind to miss inside the friend's `-25` cover band; counts toward `GUARDIAN`, bond, and battle moment) -> detection hook already exists in Slice 1's `RoundCause::Cover` / `ShotOdds`; recording and rewards belong in **Package `3f`**.
3. **Bonds & Partner-Loss Roll** (shared missions, heals, and shielding build a bond; nearby partner steadies morale, hurt/killed partner hits morale and rolls shaken vs hardened; friendly fire damages trust into a grudge) -> proximity/shock hooks sit on **Package `0` Slice 3** morale, while bond records and post-battle rolls belong in **Package `3d` / `3f`**.
4. **Moment of the Battle** (one standout roll-log event picked on debrief and saved to service record) -> deterministic selector belongs on **Package `0`** debrief (`BattleOutcome` + `last_roll_log`), stored in **Package `1a`** (`Soldier.history`) and synced to **Package `10a`** (`pool.json`).
5. **Memorial Wall** (base screen of fallen soldiers with date, place, cause, ribbon board, bonded partner, and desaturated `R2` dress-uniform portrait; preserved in finished campaign saves) -> UI and campaign list belong in **Package `5a`** (base screens, fed by `1a`), archived by **Package `0`** finished saves and **Package `10a`**.
6. **Deployments** (past campaigns listed on `pool.json` service record as `DEPLOYMENTS`, plus a non-stat veteran mark on the dress uniform) -> storage in **Package `10a`**, visual mark in **Package `3f` / `R2`**.

*(All six placements are written into `ROADMAP.md` Working draft 5 as proposed engineering homes, explicitly marked "to confirm with the owner in Q45".)*
