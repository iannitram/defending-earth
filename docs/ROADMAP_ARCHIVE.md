# DEFENDING EARTH — ROADMAP ARCHIVE

Moved out of `ROADMAP.md` on 2026-12-24. These sections describe work that
is finished, or schedules that have been replaced by the wave queue in
`ROADMAP.md`. Kept as a record of how things were done. Line numbers and
function names here are as they were when each section was written.

#### Phase 1 work order (done 2026-11-13)
All eleven steps are done; kept as a record of how the port was made.
Result and leftovers are in `STATUS.md`. File and function names are in `CODE_MAP.md`.
Phase 2 has since changed three things in this list: weather is now drawn
in 3D (steps 3 and 7 say 2D), `--weather` has three heavy forms and
`--site` was added (step 10).

1. `src/main.rs`: add `mod sky; mod gfx;`; give `Game` a `gfx: gfx::Gfx`
   made with `Gfx::new(1920, 1080)` after the window exists; add debug
   fields (clock override, cover/storm override, view name, frame-time
   readout on/off).
2. `src/tactical.rs`, mesh builder: `MB` keeps its `quad/tri/bx` calls (so
   the hundreds of call sites survive) but writes lighting-format vertices:
   real face normal, a current material (`mb.mat = gfx::mat::BUILT` etc.),
   unlit colour, ambient occlusion in alpha. Two buffers: `lit` (drawn in
   shadow and scene passes) and `over` (see-through, drawn in overlay
   passes: smoke, move tiles, selection ring, halo) plus `glow` (fire,
   embers, enemy hull lights, power-plant core). A colour with alpha < 1
   routes to `over` automatically. Split into meshes of at most 60,000
   vertices.
3. Remove the old lighting: `shade` and `fogged` return the colour
   unchanged, `bx` stops darkening sides, `cast_shadow` and the unit blob
   discs are deleted, `sky()` and the grading rectangles in
   `draw_surface_fx` go (rain/snow/dust streaks stay as 2D for now; phase 2
   redoes weather).
4. Ground: fill a 26×26 ground map from `biome_ground` per tile and call
   `set_ground_map`; add wide apron quads (about 260 m) around the map in a
   matching colour so the battlefield sits in country instead of floating.
5. Light: build a `sky::Moment` from `Game.date` (or `--clock`), site
   latitude/longitude from `MissionSpec`; cover/storm from weather (clear 0,
   rain cover 1 + wet 1, snow cover 0.8, dust cover 0.3; `--weather`
   overrides). Underwater: fixed hand-made look (dim blue-green sun from
   above, heavy haze) through the same passes.
6. Camera in `make_camera` only: same aim point, about 3.3× further back,
   field of view about 14°, `z_near`/`z_far` set around the distance.
   Check mouse picking (`screen_to_tile`) and name tags (`project`) still
   line up; they use the same function.
7. `draw()`: shadow_begin → lit meshes → scene_begin → lit meshes →
   overlay_begin(0) → `over` + tracers → overlay_begin(glow) → `glow` →
   finish → 2D weather → overlays → HUD.
8. Build, run `--self-test` (must still pass: drawing only changed), then
   `--demo tactical --screenshot`.
9. Globe (`src/globe.rs` + situation map in `Game::draw`): pass
   `sky::globe_sun_dir(moment)` as the sun instead of the frozen one; add
   `assets/earth_lights.png` as a texture, lit on the night side with a
   brightness threshold that falls as the sun gets lower, so big cities
   come on first.
10. Debug flags in `main`: `--clock "2027-06-21 8am"`, `--t <seconds to run
    before the screenshot>`, `--biome <n>`, `--weather <clear|rain|snow|dust>`,
    `--seed <n>`, `--view <wide|default|tele|low>`, `--frametime`.
11. Three judged rounds, frame-time check, report; update `STATUS.md`.

Risks seen in advance: per-frame mesh rebuild is drawn twice (shadow and
scene) so watch frame time; unit and prop boxes have no ambient occlusion,
so they may look pasted on until contact darkening is added under them;
the old 44° view showed a horizon, the long lens shows only ground, so the
apron must look good.

#### Phase 2 record (done 2026-11-13)
What it delivered. Result, best view and known flaws are in `STATUS.md`.

- Weather drawn in 3D inside the scene (`draw_weather` in
  `src/tactical.rs`): rain streaks with splashes and puddles, snowfall with
  blowing drift, dust. Heavy forms: storm, blizzard, duststorm.
- Rain streaks are drawn as if the shutter were open 1/30 of a second.
  The art bible asks for 1/100, but shorter streaks look like white specks
  from this height.
- Snow lies on ground, roofs, trees and crates; sand has wind ripples. The
  ground shader (the small program that colours the ground) gets the
  amounts through one setting called `surf` in `src/gfx.rs`.
- All seven land biomes in the world map (`assets/earth_data.png`) draw and
  follow the season: 0 temperate, 1 farmland, 5 mountain, 6 rain forest,
  7 desert, 9 ice, 11 northern forest.
- `--site <lat,lon>` picks a real place. The battle screen labels the hour
  (MIDDAY, EVENING and so on) and, in the tropics, WET SEASON or DRY SEASON.
- Game rule change: the world-map lookup was 180° of longitude off, so
  every site got the terrain of the far side of the planet. Fixed in
  `data::world_index`. Missions everywhere now get the right terrain.
- Two things to keep: the draw buffer set in `src/main.rs`
  (`gl_set_drawcall_buffer_capacity(65_535, 400_000)`) must stay at or
  under 65,535 vertices (corner points) or drawing breaks; and the lens
  has an exposure offset (`ev_bias` in `gfx::Lens`) that brightens snow
  scenes.
- 5.56 ms per frame at 1920×1080. Self-test passes.

Mechanical gaps found during the code read, to schedule inside 1.0:
- No save or continue.
- Fog of war is computed but not drawn; enemies show on unseen tiles.
- The battlefield is a single height layer: no stacked floors, roofs or doors.
- The generator ignores mission type, craft size and time; every map has the
  same layout.
- Fire does not spread and nothing has a flammability value.
- Only the enemy gets reaction fire.

More gaps found on 2026-11-13. The game systems track below fixes them:
- A soldier's mission count never goes up, and wounded soldiers never
  actually rest (package 1).
- Every win pays the same fixed Spine and Glow and one generic corpse.
  Nothing is read from the battlefield (package 2).
- Every enemy kind behaves the same way (packages 1 and 4).
- There are only two sides. Civilians and wild animals do not exist yet
  (packages 1c and 4).
- Soldiers have no working close-quarters attack. A stun baton is in the
  weapon list, but no rule makes it need a target on the next tile
  (package 2).
- The final land mission is still placed on Earth's globe and is won by
  killing everything (package 8).

Three more, found while planning the third-session decisions:
- The game writes nothing to disk that belongs to the player. The soldier
  pool will be its first player file (package 10).
- A soldier cannot be lost alive. A knocked-out soldier counts as dead,
  nobody can withdraw, and the enemy never takes anyone. So the Registrar
  can never "read" a soldier (package 1a-2).
- There is no map of the inside of a base, so no battle can start there
  (package 5b).

### Design fan-out, first round (2026-11-13)

The first round of design jobs was run by the lead through the `claude`
command line, at most four at once, each job writing only in its own
folder. The lead judged every result by eye. Full notes for the next
session are in `docs/HANDOFF.md`; the briefs are in `docs/briefs/`.

**Done and accepted:** the scale sheet (S0); flashlights (G1) and flares
(G2), which are the first two parts of graphics phase 3; first models of
the Regent, Tender, Lash, Gorger, Kite, Bloat, Maul and Cinder (C01 to
C08). Verdicts: `source_assets/blender/creatures/VERDICTS.md`.

**Not started, in this order:**

| Job | What | Model | Waits for |
|---|---|---|---|
| G3 | Fire | Fable | nothing |
| G4 | Glow | Fable | G3 |
| G5 | Night, overcast and storm skies | Fable | G4 |
| K1 | Two-metre squares: rule code | Opus | G5 (all five touch `src/`, one at a time) |
| D1 | Documents for the decisions (`ROADMAP`, `CODE_MAP`, `ART_BIBLE`, `NAMES`, `STATUS`, `LORE`, `MECHANICS`) | Sonnet | Done in Wave 1 (2026-12-17) |
| C09 | The taker | Fable | nothing |
| C10 | The builder | Fable | nothing |
| R1 | Ribbons | Fable | nothing |
| P1 | Fetch the body model | Sonnet | nothing |
| H1 | Soldier kit | Fable | P1 (loads `mpfb2_cc0/3dobjs/`) |
| H2 | The head | Fable | P1 |
| H3 | Portraits | Fable | H2 |
| R2 | Dress uniform and ribbon board | Fable | H2, H3, R1, P1 |
| S1 | Size checks of every model | Sonnet | all creatures |


#### Graphics Phase 3 Light & Shadow Arbitration Design (2026-12-17)

`src/gfx.rs` compiles fixed shader arrays of **`MAX_LAMPS = 24`** moving lamps
and **`MAX_LAMP_SHADOWS = 4`** `1024×1024` shadow tiles packed inside one
`2048×2048` `Depth32` texture (`LampShadow`), alongside one `4096×4096`
`ShadowMap` (sun by day, `SkyLamp` parachute flare at night). Once `G3_fire`
and `G4_glow` join flashlights and flares, candidate lamps can exceed `24`.
Arbitration in `tactical::draw` is deterministic:

- **Tuned baselines stay locked:** `FLASH_POOL = 0.07`, `FLARE_LIGHT_UP = 0.8`,
  `FLARE_COLOUR = (1.0, 0.13, 0.09)`, `FLARE_GROUND = 0.5`,
  `SKY_SHARE = 1.0 / 40.0`, and `SKY_NIGHT_STOPS = -1.5` (holding night
  auto-exposure back when a `SkyLamp` casts shadows). Brief lamp strengths
  divide by `~35` for this camera; emissive core radiances (`30.0` fire base,
  `3.5` Glow pool surface) stay unscaled.
- **`G3_fire` (`--fx fire`, `<= 6` merged fire-group point lamps):**
  - Camera-facing scrolling-noise flame sheets (`30` white-hot base -> yellow ->
    `6` orange -> dark red tips; `1.5 m` ground flames, `1.5×` height on
    burning trees/bushes), darkening grey-brown smoke rising `>= 15 m` (lit
    warm orange near the base and by sky above), rising cooling embers, and
    matte charcoal scorched ground (`0.05` brightness).
  - Adjacent burning squares cluster into at most **6** merged fire-group
    `Lamp::point` lights at `1.2 m` height (`FIRE_LIGHT_UP`), colour
    `(1.0, 0.55, 0.22)` pushed warm, reach `16.0 m`, strength scaled by cluster
    tile count (`<= 4` tiles linear, saturating) divided by `35`, `±20%`
    `3–7 Hz` smooth flicker, and `0.3 m` horizontal wander.
- **`G4_glow` (`--fx glow`, `<= 8` nearest pool point lamps):**
  - Sick yellow-green `(0.78, 0.90, 0.12)` (`#c8e61e`) ragged uneven pools
    (`0.8 m`, `1.6 m`, `2.4 m`) plus `5 m` broken spit streak, surface radiance
    capped at **`3.5`** so pools read yellow-green instead of clipping white,
    with slow internal veins, a `10 cm` dark wet rim (`0.3×` ground albedo,
    `wet = 1`), and a `4 s` `±8%` breathing pulse.
  - Every pool surface draws in the scene, while point lamps (`GLOW_LIGHT_UP`
    named constant `0.35 m`, reach `3.5–6.0 m`, strength from `1.2 / 35` at
    `1 m` outside the rim) are capped to the **8** pools nearest `cam.target`.
- **24-lamp & 4-shadow-tile priority budget:**
  1. **Hand flares (`<= 3`):** nearest burning hand flare claims the `round`
     4-way horizontal shadow slot (`set_lamps_round`, preempting cone shadows;
     whether fire or Glow ever preempts cone shadows is Q71).
  2. **Merged fire groups (`<= 6`):** sorted by cluster intensity / focus
     distance.
  3. **Glow pools (`<= 8`):** nearest `cam.target`.
  4. **Weapon flashlights (remaining `7..24` slots):** selected soldier first,
     then active beams with `1.5 m` previous-frame distance hysteresis so
     camera panning never pops beams on and off; top `4` nearest cones cast
     `1024²` shadows whenever no hand flare holds `round`.

#### Swarm Wave Execution Schedule (From Wave 2 Onward)

- **`Neon` Lane (Systems, Rules, Code Hygiene & Checks):** `Cargo.toml`,
  `src/dice.rs`, `src/data.rs`, `src/base.rs`, `src/dogfight.rs`, simulation
  rules in `src/tactical.rs`, headless/save/pool/bench modules, `P1`, `S1`.
- **`Hydrogen` Lane (Graphics, Shaders, Asset Pipeline & Docs):** `src/gfx.rs`,
  `src/sky.rs`, `examples/lightlab.rs`, `src/model.rs`, tactical drawing/lights,
  `G3`–`G5`, `C09`, `C10`, `R1`, `H1`–`H3`, `R2`, architecture docs.
- **`Carbon` Adversarial Review & Verification Gate:** zero compiler warnings
  across game and `lightlab`, `cargo test --release`, `--self-test
  /tmp/selftest_result.json` invariance, fixed-order table and privacy audit,
  and GitHub PR line-level review + fix before merge.

| Wave | `Neon` Lane (Systems / Hygiene / Checks) | `Hydrogen` Lane (Graphics / Blender / Docs) | `Carbon` Gate & Checkpoints |
|---|---|---|---|
| **Wave 1** *(done 2026-12-17)* | Codebase audit, `CODE_MAP.md`, `D1` companion docs (`ART_BIBLE.md`, `NAMES.md`, `STATUS.md`, `LORE.md` tail), `MECHANICS.md` & `mechanics.json` sync | `DESIGN_AUDIT.md`, `ROADMAP.md` (Working draft 5), `HANDOFF.md` | Carbon PR #2 review, 6-point fix, and merge to `main` |
| **Wave 2** *(next)* | 1. Fix 3 compiler warnings (`src/sky.rs` `lightlab` dead-code items, `Cargo.toml` `serde` warning). 2. `K1_two_metre_squares` (`TILE = 2.0`, `RULE_SQUARE_M = 1.65`, `1.80 m` box soldier, `scale_sheet.json` test). 3. Folder job `P1_mpfb_fetch` | 1. `G3_fire` (`--fx fire`, `<= 6` merged fire lamps) & `G4_glow` (`--fx glow`, `<= 8` yellow-green pool lamps + 24-lamp priority arbitration). 2. Parallel folder jobs: `C09_taker`, `C10_builder`, `R1_ribbons` | Zero warnings; `cargo test`; `--self-test /tmp/selftest.json` unchanged; owner screenshot rounds for `K1`, `G3`, `G4` |
| **Wave 3** | 1. Split `src/tactical.rs` into simulation (`src/tactical.rs`) and rendering (`src/tactical_draw.rs`). 2. Package 0 Slices 2 & 3 (8-dir `reachable`, discrete `resolve_move`, symmetric `OVERWATCH`, pure morale/fear/bond hooks). 3. `S1_size_checks` | 1. `G5_skies` (3 Poly Haven 2k EXRs -> `photo_states.json` -> `src/gfx.rs` with `state_look_hand` fallback). 2. Dependent chain after `P1`: `H1_soldier_kit` & `H2_head` -> `H3_portraits` -> `R2_dress_uniform`. | Zero warnings; self-test check; `check_sizes.py` exit 0; owner check on `H2` slider sheet (Q39) and Phase 3 sky shots |
| **Wave 4** | Package 0 Slices 4 & 5 (`dt`-free AI, per-creature dispatch, 1-roll Reach, pure `BlastEvent`s + friendly-blast `incidents`, `BattleOutcome`), Decision G child `Dice` streams, `SaveEnvelope` (`IRON MAN MODE`, `FIXED DICE`), `--bench` & `--agent-play` | Phase 4 `.dem` exporter & `src/model.rs` loader, 4-slot baked atlas + `BonePalette` GPU skinning in `src/gfx.rs`, proven on 1 walking `H1` soldier and 1 single-building map-recipe benchmark (`< 12 ms`, `< 60,000` verts) | 1,000-battle `--bench` dice calibration (`|z| <= 3.0`); atomic save/reload & `FIXED DICE` cursor tests; 60 fps model gate |
| **Wave 5** | Package `1` (`1a`, `1a-2`, `1b` Trestle `RESERVED`, `1c` hooks & `Wild`/`Civilian` sides), Step B `2.0 m` rule migration + multi-square deduplication (after Q64), Package `10a` (`pool.json`, typing, arrival), Package `2` (`SHOTGUN`, `KNIFE`, `SLAG`, loot) | Creature texture pass & `VERDICTS.md` second-pass fixes (after Q65, Q66), Phase 6 weapon/item models, `Screen::Pool` & debrief `ROLL LOG` / Moment-of-the-Battle UI | Multi-square unit tests; pool privacy audit (off in debug modes); bench loot economy check |
| **Wave 6** | Package `3` (`3a`–`3g` strengths, fears with light-steadying Q70, earned traits, `3f` 11 ribbons + citations + ribbon history + shielding + bonds) & Package `4` (Bloat, Kite, Gorger + radar, Maul + spike, Cinder, Brooder + pools, Lathe) | Package `10b` in-game 3D slider head builder + 6 portrait stages + `R1`/`R2` ribbon board & dress uniform rendering + creature rigs and motions | Bench zero-fire coverage report across all traits, fears, ribbons, and 10 creatures; portrait & motion judging |
| **Wave 7** | Package `5a`/`5b` (Mess Hall, Scrub Room, Refugee Quarters, hunger/infection, base-interior map, Memorial Wall), Package `6` (Refugees & harnesses), Package `7` (5 signposts & kind-11 human worker item-slot helper), Package `8` (Moon low-gravity finale & Tender curve), Package `10c` | Phase 7 base interiors, Phase 8 `40–80` piece map-recipe kit & 3-state breakables (after Q67), Phase 9 craft, lunar heightmap & dark-side Registrar lighting, Tender merge ending | Full 1,000-campaign `--bench campaign`; `1.0` save freeze; final visual sign-off |
