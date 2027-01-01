# Defending Earth — Code Map

Written 2026-11-13, 3pm, and checked against `main` again on 2026-12-17
after graphics phase 3 jobs G1 (flashlights) and G2 (flares), package 0
step 1 (`src/dice.rs` and `ShotOdds`), ninth-session slice 1 (shot rules,
stray shots, cover hits, friendly fire), and the tenth-session design
fan-out (`docs/LORE.md`). For whoever (person or AI session) picks the work
up next. Line numbers match `main` (`b50f9db`) and drift when code moves;
find things again with
`grep -n "^fn \|^pub fn \|^pub struct " src/<file>.rs`.

Two sections near the end are new: "On screen / in code" (the words the
player sees against the words the code uses) and "Where the planned systems
will go" (the work that is decided in `LORE.md` but not built yet).

Read first: `STATUS.md` (where the work stands), `ROADMAP.md` (what comes
next and how), `ART_BIBLE.md` (the look), `LORE.md` (story, co-designed with
the user), `NAMES.md` (every name in the game).

## Ground rules that are not in the code

- Engine stays Rust + macroquad 0.4.16 (miniquad 0.4.11). Anything that cannot
  be done in it gets raised with the user before swapping anything.
- The code lives in a public git repository, https://github.com/iannitram/defending-earth
  (created 2026-11-13 at the user's request, earlier than first planned).
  The project folder is the repository. Commit before a risky refactor so there is a
  state to go back to.
- Original work only. The old investigation material was
  deleted on 2026-11-13.
- All questions to the user go through the question tool; times are written
  7am / 4:45pm. The user is building their first game: explain plainly.
- Creature lore is decided with the user, not for them.
- The game opens a real window: scripts need `DISPLAY=:0`, and every launch
  flashes on the user's screen.
- Downloads: Poly Haven only works with the user's Tailscale exit node on
  (the user switches it; we do not touch network settings). CC0 files go in
  `source_assets/polyhaven/` with a `SOURCE.md`.
- Python helpers: `python3 -P` for our own scripts (Pillow is installed),
  `python3 -I` for anything that reads downloaded files.

## Commands

```
cargo build --release
DISPLAY=:0 ./target/release/defending_earth                      # play
DISPLAY=:0 ./target/release/defending_earth --self-test out.json # scripted battle, must pass
DISPLAY=:0 ./target/release/defending_earth --demo tactical --screenshot shots/x.png
DISPLAY=:0 ./target/release/defending_earth --ai-test            # headless-ish AI run, prints counters
./target/release/defending_earth --bench 20 --seed 2027          # window-free tactical bench
./target/release/defending_earth --bench-campaigns 1000 --seed 2027 # window-free 1,000-campaign calibration
python3 -P scripts/releasecheck.py --binary ./target/release/defending_earth --repo-root .
cargo build --release --example lightlab
DISPLAY=:0 ./target/release/examples/lightlab --view tele --clock "2026-06-21 8am" --frames 40 --screenshot out.png
```

`--demo <name>`: title, map (situation map), campaign, base (also `equip`),
facilities, research, workshop, market, fleet, finances, launch, assembly,
editor, dogfight (also `interception`), debrief, tactical, water; prefix
`sea-` for the underwater campaign. `--screenshot <file>` saves a picture
at frame 15 (or after `--t` seconds, if that is later) and exits; without
`--demo` it shows the situation map. `--self-test` needs a path argument.
`--dump-map` writes the decoded world map to `shots/worldmap.png` and exits.

Debug flags (read first, so they can go anywhere on the line): `--clock
"2027-06-21 8am"` (local solar time at the battle site; UTC for the globe),
`--weather clear|rain|snow|dust|storm|blizzard|duststorm` (the last three
are the heavy forms), `--site <lat,lon>` (moves the battle to that place:
biome from the world map there, season from the latitude and the month),
`--biome <n>` (forces the ground type; see the biome list under
`tactical.rs`), `--seed <n>`, `--view wide|tele|low`, `--t <seconds before
the screenshot>`, `--frametime` (readout on screen and `FRAMETIME avg`
printed at exit), `--lights auto|on|off` (the soldiers' flashlights: `auto`
switches them on in the dark and is the default, `on` forces them on at any
hour, `off` forces them off and draws the battle as it was before
flashlights existed), `--fx <list>` (effects to show in a battle, separated
by commas: `flare` puts one burning hand flare on the ground four squares
from the middle of the map, toward the camera's starting side; `skyflare`
hangs one sky flare over the middle of the map, 45 m up and sinking; `fire`
puts a 3 by 3 patch of burning ground five squares from the middle of the map
and sets the nearest tree or bush alight, with flames, darkening smoke, embers
and merged fire-group point lamps; `glow` puts three ragged pools of Glow fluid
— 0.8 m, 1.6 m and 2.4 m across — near the middle of the map with a 5 m broken
spit streak leading to the largest, 10 cm dark wet rims, drifting internal veins
and yellow-green under-lighting). `--biome`, `--weather` and `--fx` do nothing under
water, and `--site` there only moves the place.

The lab has its own flags: `--view wide|tele|site|low|top`, `--clock`,
`--lat`, `--lon`, `--cover` (cloud, 0–1), `--storm` (0–1), `--wet` (0–1),
`--seed`, `--frames <n>`, `--speed <game minutes per second>`,
`--screenshot <file>`.

Two limits to remember: one drawn mesh holds at most 60,000 corner points
(`MB_MAX` in `tactical.rs`; `Geo` in `gfx.rs` splits at the same number),
and the draw buffer set in `main.rs` with
`gl_set_drawcall_buffer_capacity(65_535, 400_000)` must keep its first
number at 65,535 or lower, otherwise big meshes merge and scramble (this
caused a full white screen in blizzards). `data::world_index` reads the
world map with its left edge at 180° west. Before phase 2 it was half a
world off, so every site in the game now gets different (correct) terrain.

## Layout

```
Defending Earth/
  Cargo.toml            macroquad 0.4, serde_json
  src/                  the game (below)
  examples/lightlab.rs  the lighting test scene; the reference for how to drive gfx.rs
  assets/               shipped files: earth_albedo/data/lights.png, fonts
                        (ui.ttf, ui_bold.ttf), selftest.json,
                        ground/*.png (5 packed Poly Haven grains), sky/looks.txt
  source_assets/        originals and bake scripts: blender/ (export_dem.py,
                        rig_lib.py, sky/, creatures/<name>/ all 10 surface
                        creatures + rig_all.py + rig_manifest.json,
                        soldier/{head,portraits,dress,body_kit}/; VERDICTS.md),
                        mpfb2_cc0/ (SOURCE.md for CC0 MPFB2 v2.0.18 mesh/targets),
                        ribbons/ (ribbons.json, build.py), scale/ (scale_sheet.json,
                        scale_lib.py, check_sizes.py, size_report.md),
                        polyhaven/ (make_ground.py, skies/SOURCE.md), nasa_black_marble/
  docs/                 the five documents above, this file, HANDOFF.md (what
                        the next session does), briefs/ (the design job briefs),
                        lore_refs/ (user's pictures)
  reference/            the owner's creature reference pictures
  checks/               self-test outputs
  shots/                screenshots (phase 1 and the last round of phase 2)
  MECHANICS.md, mechanics.json   rules reference
  README.md, CREDITS.md          front page and asset credits
  target/               build output (made by cargo; never edit)
```

## Source files

| File | Lines | What it is |
|---|---|---|
| `main.rs` | 4346 | `Screen` enum (including `Screen::Pool`), `SiteKind`, `Site`, `UfoKind`, `Ufo`, `BaseFacility`, `CraftInstance`, `ActiveResearch`, `ActiveProduction`, `Base`, `MissionSpec` (`MissionKind`, `gravity`, `kind_and_gravity_for`), `Game` struct (including `lost_soldiers`, `story_flags`, `pool`, `interactive_pool_active`, `memorial_mode`); `make_soldier_with_dice` / `Game::make_soldier` / `Game::hire_recruit` / `Game::start_interactive_campaign`; `finish_battle*` + window-free zero-dice `award_post_battle_ribbons` + `apply_post_battle_outcome_to_roster` + `update_specific_survivors_after_battle`; `monthly_tick` + `run_monthly_review`; `daily_tick`; `Game::update`, `Game::draw`, `window_conf`, and `campaign_tests`. |
| `pool.rs` | 1341 | Package 10a & 3f external player Soldier Pool and cross-campaign `BOOK OF CITATIONS`: `PoolFile`, `PoolSoldier`, OS user-data path resolution strictly outside the repository (`resolve_pool_path_for_os`, `default_pool_path`), human-readable JSON `load_pool_from` / `save_pool_to` (non-fatal empty fallback on missing/corrupted files), `apply_pool_to_starting_roster`, isolated-`Rng` `maybe_apply_pool_on_hire`, `Screen::Pool` UI (`update_pool`, `draw_pool`), and `pool::tests`. |
| `bench.rs` | 1595 | Package 0 Step 6 headless no-window tactical test bench: pre-window CLI intercept (`try_run_cli_from_env`, `--bench [N]`, `--seed`, `--bench-tier`, `--bench-sea`, `--bench-max-turns`, `--bench-out`), pure `Battle::new_headless` battle setup, deterministic Hearth & alien tactical policies driving Slice 1–5 rule APIs, plain-English and JSON summary reporting, and `bench::tests`. |
| `model.rs` | 730 | Graphics Phase 4 `DEM1` v1 binary model & animation container: `96 B` header, `32 B` `DemStaticVertex` & `40 B` `DemSkinnedVertex` (4 joints/weights), `<= 60,000` vertex cap (`MB_MAX` safe), `<= 48` bone hierarchy, `24 Hz` `3x4` `DemAnimClip` interpolation (`evaluate_clip_palette`, `pack_palette_rgba32f`), `LOD0`/`LOD1` `emit_to_geo` into `gfx::Geo` (`lit` + `mat::EMISSIVE` `glow`), `validate_against_scale_sheet`, and `model::tests` (interoperating with `source_assets/blender/export_dem.py`). |
| `debrief_ui.rs` | 823 | `DebriefUiState`, `draw_seed_bar` on `Screen::CampaignSelect` (decimal / `0x` hex seed entry + `NEW SEED`), `draw_debrief_roll_log` modal on `Screen::Debrief` (filter tabs `ALL` / `SHOTS & DAMAGE` / `MORALE & REACH` / `OTHER`, `INCIDENTS` summary, keyboard & wheel scroll), pure seed/roll helpers, and `debrief_ui::tests`. |
| `dice.rs` | 177 | Rule dice. `Roll` (10), `Dice` (37): logs every draw (who, what, odds, roll, passed). `from_seed` (43), `for_battle(campaign_seed, battle_number)` (49), `check` (60) and `check_roll` (65, percent check on `0..=99`), `range` (73), `index` (80), `generator` (90, hands out a plain `Rng` for building maps, weather, faces or names and logs one 30-bit draw for it), `log` (99), `take_log` (101). Unit tests at 105–177. A battle replays only from the same campaign seed, battle number, mission spec and roster: the campaign dice are drawn on clock and click timing, so the roster itself can differ between runs with the same `--seed`. |
| `data.rs` | 2147 | Tables and rules: `Rng` & `isolated_soldier_rng`, `ItemRec`, `SURFACE_ITEMS` and `WATER_ITEMS`, `Env`, `Cat`, `WeaponDef`, `GameData`, `world_index`, soldiers (`Gender`, `Ethnicity`, `Look`, `Stats`, `Strength` (`8`), `Fear` (`6`), `deal_soldier_traits`, `EarnedTrait` (`7`), `evaluate_earned_traits`, `PortraitWear` (`0..=5` stages, scars, veteran pip, memorial desaturation), `RibbonKind` (`11`), `RibbonAward`, `CitationKind` (`4`), `SoldierBattleDeeds`, `award_soldier_ribbons`, `SoldierHistory` storing all persistent Package 10a/3 fields so `Soldier` top-level literals stay unchanged, `Soldier`, `recovery_days_for_soldier`, `MissionKind`, `LostKind`, `LostSoldier`, `RANKS`), `ARMORS`, `CapturedAlienSpec`, `AlienKind`, `Month`/`Date`, `hit_chance`, `tu_cost`, `roll_damage`, `DAMAGE_MODS*`, `FACILITY_CATALOG`, `CRAFT_CATALOG`, `CRAFT_WEAPONS`, `RESEARCH_*`, `WORKSHOP_BLUEPRINTS`, `NATIONS_SURFACE`/`BLOCS_WATER`, `COUNTRY_BORDERS`, `evaluate_force_promotions`, `MonthlyReport`. |
| `tactical.rs` | 3847 | Battle types (`Battle` with `withdrawn` & `withdraw_armed`, `Unit` with `throwing`, `overwatch`, `status: CreatureStatus`, `is_stun_knockout`, `is_alien_roster`, and `draw_xy`/`draw_facing`/`draw_alive`, `CreatureStatus` & `initial_creature_status`, `WithdrawSummary`, `PostBattleOutcome`, `Tile`, `TILE = 2.0`, `RULE_SQUARE_M = 1.65`), `facing_angle` / `facing_forward`, `MoveEvent`, `PanicKind`, `TurnEvent`, `ReachAction` / `ReachEvent`, `ExplosionEvent`, `ThrowEvent`, `GroundShotEvent`, visibility, line of fire, shot odds, `is_in_evac_zone`, `max_throw_range`, `apply_creature_turn_hook`, shared 8-direction step rule (`can_step_between`), `path_to`, `path_toward`, Dijkstra `reachable`, pure window-free `resolve_turn_start`, `play_turn_events`, submodule wiring (`actions`, `scene`, `lighting`, `hud`), and `odds_tests` (43 unit tests). |
| `tactical/actions.rs` | 2394 | Shooting (`resolve_shot`, `fly_stray`, `play_shot`, right-handed armour arc in `hit_unit`), natural creature melee (`alien_melee_weapon`, `resolve_melee`), symmetric `OVERWATCH` (suppressed while `dazed > 0`), pure window-free `resolve_move` + visual playback, `resolve_reach`, `resolve_explosion`, `resolve_throw` (`max_throw_range` gravity scaling), `resolve_ground_shot`, `apply_creature_ai_hook` + `update_ai`, gravity-scaled debris fall in `update_effects`, two-press `WITHDRAW` (`KeyCode::X`, `press_withdraw`, `withdraw`, pure window-free `resolve_withdraw`), `resolve_post_battle_outcome` / `resolve_post_battle` + `finalize`, trauma kit, input handling, and `--self-test` driver. |
| `tactical/scene.rs` | 1424 | 3D mesh batcher (`MB`), long-lens camera, ground/cliffs/props (`build_scene`), weather particles, landing craft, `1.80 m` procedural box soldier (`SOLDIER_HEIGHT_M`), and creature figures reading interpolated `draw_xy` / `draw_facing` / `draw_alive`. |
| `tactical/lighting.rs` | 621 | Ground & air texture maps, weapon-mounted auto flashlights (using `facing_forward(u.draw_facing())`), hand & sky flares, and `scene_light`. |
| `tactical/hud.rs` | 712 | Frame render pass order (`pub fn draw`, `21.0 * TILE = 42.0 m` shadow radius, back-to-front `FX_LEVEL` composition), 2D HUD (`OVERWATCH [O]`, two-press `WITHDRAW [X]` / `CONFIRM [X]`, and `END TURN` buttons, `WITHDRAWN` / armed-evac top banner, `OW` squad strip badges, overwatch readiness readout), inventory, and Reach overlays. |
| `base.rs` | 2617 | Base screens (`update`, `draw`, `draw_soldiers` with 6-stage `portrait_worn` / `portrait_card`, hidden-until-seen Strength/Fear, Earned Traits, Citations, `RIBBON BOARD` with `RibbonAward` mission/date/deed caption, and `MEMORIAL` wall view for KIA & MIA `LostSoldier`s; `draw_facilities`, `draw_research`, `draw_workshop`, `draw_market`, `draw_fleet`, `draw_finances`, `draw_launch`), shared `draw_look_controls`, and keyboard-editable `update_editor` / `draw_editor`. 2D, uses `ui.rs`. |
| `dogfight.rs` | 798 | Interception minigame: `DogfightStance` (8), `DogfightPhase` (17), `DogfightState` (69, `new` 107, `tick` 241, `update_combat` 276, `finish_combat` 459, `render` 534), `update` (784), `draw` (792). |
| `globe.rs` | 463 | Situation-map globe: GLSL 100 shaders `VERT` (5) and `FRAG` (21, ray-sphere), `ZoomDir` (255), `ZoomAnim` (257), `Globe` (269, `new` 289, `project` 338, `screen_to_latlon` 354, `handle_input` 367, `start_zoom` 406, `update_anim` 423, `draw` 437). Sun comes from `Globe.sun`, set every frame in `Game::draw` (`main.rs` 1580) from the campaign clock (`sky::globe_sun_dir`); city lights from `assets/earth_lights.png`, brighter places switching on first as night deepens. A shader that fails to compile prints `globe shader failed` and falls back to a flat disc. |
| `ui.rs` | 692 | Colour constants `BG`..`WHITE` + `RIBBON_METAL` (`#7d776c`) & `RIBBON_BOARD_BG` (`#23272a`), `Ui`, `panel`, `hline`, `bar`, `Btn`, `button`, `icon_button`, printable-ASCII keyboard input helpers (`sanitize_pool_text`, `poll_focused_text_input`, `text_input_box`), `glow`, `scanlines`, `vignette`, `grad_v`, `wrap`, 6-stage `portrait_worn` / `portrait_card` / `portrait`, and settled tenth-session `35:10` cloth-and-metal `draw_ribbon_bar`. |
| `audio.rs` | 424 | Every sound is generated in code: `SoundEffects` (4, `load` 27, `play_*` 54–72), `make_wav` (80), `gen_*` (102–405 → WAV bytes). |
| `gfx.rs` | 2166 | The lighting pipeline (`mat` 20, `Geo` 32, `SkyLook` 188, `Light` 232, `Lamp` 338, `SkyLamp` 397, `Lens` 414, `Gfx` 509, GLSL 3.30 shaders 1156–1949, `baked_look` 1955, `state_look` 1976, `state_look_hand` 2004, `light_at` 2021, and sky-state unit `tests` 2058). Used by `tactical::draw` since 2026-11-13 (`Game.gfx`). See below. |
| `fx_lights.rs` | 1935 | Phase 3 battle effects and moving-lamp arbitration (drawing only): named tuning constants block at the top; job `G3_fire` (`--fx fire`, `FX_FIRE = 4`: scorched charcoal ground, scrolling-noise camera-facing flame sheets, darkening layered grey-brown smoke rising 17.5 m, cooling embers, and `<= 6` merged fire-group point lamps); job `G4_glow` (`--fx glow`, `FX_GLOW = 8`: sick yellow-green `(0.78, 0.90, 0.12)` ragged pools at 3.5 radiance with drifting 4.2 veins, 4 s `±8%` breathing swell, 10 cm dark wet soil rims, rain sheen, 5 m broken spit streak, and `<= 8` nearest Glow point lamps); `arbitrate_lamps` (deterministic `<= 24` priority cap: hand flares with `round` 4-way shadows → fire groups `<= 6` → Glow lamps `<= 8` → flashlights with selected-soldier claim and 1.5 m panning hysteresis); unit `tests`. |
| `examples/lightlab.rs` | 203 | The lighting test scene (`TW`/`TILE`/`STEP` 13–15, `conf` 17, `Site` 25, `build` 30, `main` 131). Builds its own test site and drives `gfx.rs` and `sky.rs` directly. |
| `sky.rs` | 417 | Sun/moon position from date, time, place (`day_of_year` 18, `days_since_2000` 30, `Moment` 46, `SkyPos` 151); `SkyState` (185) and `clear_sky_blend` (237); `parse_clock` (269), `clock_text` (310), `globe_sun_dir` (324); unit `tests` (331–417). |
| `lib.rs` | 3830 | Library crate root exposing headless simulation, tactical, persistence, relay, design-token, and calibration modules alongside thin `main.rs` (`3` lines). |
| `breakable.rs` | 367 | Pure window-free 3-state breakable prop lifecycle (`Intact -> Damaged -> Destroyed`), `OnBreak` triggers, and `2.0 m` tactical square footprint helpers. |
| `creatures_vis.rs` | 271 | Pure window-free visual specifications, scale-sheet IDs, and pose/clip bindings for the `10` active surface creatures (`0..=7, 9, 10`) alongside `kind = 11` human workers. |
| `saves.rs` | 840 | Versioned, checksummed `DE1S` v1 `SaveEnvelope` persistence with atomic `IRON MAN MODE` single-slot + `.bak` recovery, roll-preserving `FIXED DICE`, external OS user-data path resolution (`$XDG_DATA_HOME/defending-earth` / `~/.local/share/defending-earth`, `%APPDATA%\DefendingEarth`, `~/Library/Application Support/DefendingEarth`), and `BookOfCitations`. |
| `campaign_bench.rs` | 1309 | Window-free `--bench-campaigns 1000` full-campaign calibration harness exercising strategic base, hunger/infection/scrubbing, freed Tenders, lunar vote finale, and 5 balance gates. |
| `relay.rs` | 1001 | `iannitram/save-relay` `v1.0.0-rc.5` (`http,keyring,hub`) `SaveRelaySession` controller handling pull-on-boot, active-device open-elsewhere lock, pre-choice `conflict_backups/` snapshot + two-card conflict modal, push-on-save/clean-exit, and hard headless guard disabling relay calls under `--demo`, `--self-test`, `--bench*`, `--ai-test`, and `--screenshot`. |
| `design_tokens.rs` | 544 | Shared design system dark-theme palette, WCAG contrast helpers, `12h` human clock formatter, relay modals, and focus-ring layout helpers across `1280x800` (16:10) and `1920x1080` / `4K` (16:9). |
| `tests/soak_1_0.rs` | 439 | `1.0` RC end-to-end deterministic soak and integration test suite (`8` tests covering `FIXED DICE`, `IRON MAN MODE`, `Q70–Q73`, `save-relay` headless guard, Shared design system tokens, breakables, and OS user-data isolation). |

### tactical.rs in detail

Simulation (keep behaviour identical; `--self-test` guards it):
- 8–12: `TW = TH = 26` tiles, `TILE = 2.0` m for drawing (moved from `1.65` m
  in job `K1`), `RULE_SQUARE_M = 1.65` m for rule distances (`stray_miss_squares`)
  until a dedicated rules slice moves them to `2.0` m. Tile height step is
  0.62 m (written as a literal `0.62` in many places).
- 13 `Phase`, 16 `Side` (`Player`, `Alien`), 19–29 `Tile` (h, kind = ground
  biome, obstacle, obstacle_hp, smoke, fire, scorched, visible, explored).
  Obstacles: 1 rock, 2 tree, 3 stone block, 4 wall with windows, 10 our
  craft's hull, 12 enemy hull, 13 enemy power plant, other = crystal.
- 32–84 `Unit`, 87 `Effect` (tracers, blasts, flashes, floating text,
  debris), 95 `SelfTest`, 113 `ShotMode`, 119–196 `Battle` (everything about
  one fight, including camera: `cam_yaw`, `cam_zoom`, `cam_pan`,
  `view_level`, and flashlight frame counters `lamp_dark`, `lamp_bright`).
- 224 `biome_ground(kind, x, y, seed)` ground colour per biome.
- Biome numbers. The world map (`assets/earth_data.png`) holds seven land
  biomes: 0 temperate, 1 farmland, 5 mountain, 6 rain forest, 7 desert,
  9 ice, 11 northern forest. The code also accepts 2 (drawn like 6) and 4
  and 8 (drawn like 7); any other number draws as temperate with its own
  ground colour. 13 (and 14) is the sea floor used by the `water` demo.
- 250 `season_at(month, lat)`: 0 winter, 1 spring, 2 summer, 3 autumn; the
  tropics count as summer all year. 257 `weather_heavy` (true for downpour,
  blizzard, storm). 262 `snow_amount` (how much of the ground lies under
  snow; drawing only).
- 276 `compute_environment(spec, rng)` picks the weather (0 clear, 1 rain,
  2 snow, 3 dust, 4 underwater drift) from the biome, the season and the
  hour, on its own dice. The old weather picker still runs inside it, only
  so the mission's random numbers stay the same; its answer is thrown
  away. It also builds the header text (`weather_desc`: region, season or
  WET SEASON / DRY SEASON in the tropics, MORNING / MIDDAY / AFTERNOON /
  EVENING / NIGHT, the time, the weather name). The heavy forms are told
  apart only by that name. The old-style sun/ambient/fog values it returns
  are no longer used for lighting; `scene_light` and `gfx::light_at` do
  that.
- 392–772: shot odds, line of fire, and the shot rules' free functions,
  constants (`RANGE_*` 419–426, `COVER_*` 428–430, `STRAY_HIT_*` 580–586,
  `FF_MORALE_*` 588–590) and event types (`ShotOdds` 392, `CoverKind` 459,
  `CoverThing` 474, `LineCell` 486, `LineOfFire` 501, `LineSteps` 511,
  `walk_line` 533, `round_outcome` 566, `Harm` 654, `Refusal` 674,
  `RoundOutcome` 684, `Struck` 699, `ObstacleChange` 711, `HitVia` 723,
  `ShotEvent` 728, `IncidentKind` 752, `Incident` 761; see "Shot odds" and
  "Shot rules" below).
- 774–2434 `impl Battle`: map generation, movement, line of sight, shooting,
  reaction fire, alien turn, inventory, and the Reach attacks. `Battle::new`
  (914–1028) applies the debug flags `--site`, `--biome`, `--clock`,
  `--seed`, `--weather`.
- Inside it, the ones the planned work touches most: 780 `gen_map`, 1035
  `compute_visibility`, 1056 `los` (line of sight), 1062 `line_of_fire`,
  1086 `shot_odds` (1091 `shot_detail`), 1139 `walk_cost`, 1154 `path_to`,
  1210 `reachable`, 1234 `order_move`, 1250 `team_leadership`, 1260
  `check_unit_panic`, 1277 `on_unit_death` (1310 `kill_unit` is its rule
  part), 1331 `tick_smoke_and_fire`, 1386 `start_player_turn`, 1412
  `start_alien_turn`, 1443 `fire` (1457 `resolve_shot`, 1524 `fly_stray`,
  1580 `strike_scenery`, 1596 `damage_obstacle`, 1612 `damage_unit`, 1622
  `hit_unit`, 1684 `play_shot`), 1779 `check_end`, 1893 `explode`, 2033
  `throw_grenade`, 2046 `throw_smoke`, 2059 `use_trauma_kit`, 2079
  `update_ai` (the enemy turn), 2150 `update_units`, 2183 `opportunity_fire`
  (reaction fire), 2231 `handle_input`, 2362 `reload_selected`, 2378
  `update_selftest`.
- Reach on screen is "psi" in the code. The three attacks are 1818
  `execute_psi_probe` (shown as REACH READ), 1834 `execute_psi_panic` (REACH
  ROUT) and 1863 `execute_psi_control` (REACH TAKE). The battle button reads
  "REACH"; the key is still P (2273).
- 2448 `alien_def`: the creature table. One row per creature kind, 0–10 on
  land (2466–2477) and 0–8 under water (2453–2462).
- 2503 `force_end_turn`, 2507 `start`, 2513 `start_selftest`, 2540 `update`,
  2574 `finalize`.

Drawing as of phase 3 G1/G2 (2026-11-13). The second list further down
descrips... wait NO!