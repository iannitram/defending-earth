# Defending Earth — Status

Updated 2027-01-01 (Waves 43–52 — Stacked Trains 1–6, `1.0.0-rc.2`: PRs #14 & #15 Merged, Live Ordnance/Stim/Husk Loop, Package 10c Photo-Fit UI, Active CI, Phases 6–9 Live 3D/HUD/Base/Lighting Wiring & Second-Pass `VERDICTS.md` Rules). Where the work stands, so anyone (or any later
session) can pick it up. Plans are in `ROADMAP.md` (phase 1 has a numbered
work order), the code is explained in `CODE_MAP.md`, look in `ART_BIBLE.md`,
story in `LORE.md`, names in `NAMES.md`.

**2027-01-01 (Waves 1–52, `1.0.0-rc.2`):** Stacked Trains 1–4 are merged onto `main` (`PR #11`, `PR #13`, `PR #14` `246532b`, `PR #15` `18a6145`) and Trains 5–6 (`Waves 43–52`) complete live tactical, UI, base, scene, lighting, second-pass creature rules, and active GitHub Actions CI:
- **Train 1 (Waves 23–27):** Brooder & Lathe 4-form machine AI + exposed core armor + Step B `2.0 m` multi-square footprints (`src/machines_and_footprints.rs`), lazy `DEM1` `24 Hz` runtime skinning + `> 38 m` `LOD1` + `--clock` globe header + tactical CRT removal (`src/dem_cache.rs`, `src/tactical/scene.rs`), `26x26` indoor `BaseDefense` facility converter (`src/base_interior.rs`) + 4 surface raid place recipes & `OnBreak::Explode`/`Burn` chains (`src/map_recipes.rs`), freed `Tender`/`Lash`/`Regent` squad operatives + `CONTROL_REMOVAL` + harnesses (`src/refugees.rs`), and 26-slider MPFB2 character designer + `SaveEnvelope` `roster_meta` persistence (`src/head_sliders.rs`, `src/pool.rs`, `src/saves.rs`).
- **Train 2 (Waves 28–32):** 5 campaign signposts + `MissionGoal::Rescue` + Batch `1..=3` `kind = 11` workers + `Empath` disguise reveal + pool-face privacy (`src/signposts.rs`), procedural `22,050 Hz` worker call WAVs + word-wrapped `SignpostStoryModal` + `[V] ORDER TO CRAFT` + non-overlapping `1280x800`/`1920x1080` HUD rects & punctuation kerning (`src/worker_voice_and_ui.rs`), `SEED_LOCATION`-gated Lunar Far-Side 4-pylon crater finale + `LUNAR_CLIMB_TU_COST = 2` + once-per-turn freed-Tender vote + `"There are many."` ending (`src/moon.rs`), active `Ranger`/`Breacher`/`Guardian`/`Ghost` combat perks + `ShieldingRecord` + `BondTable` + `Moment of the Battle` + `FootprintTracker` + `--agent-play` + 3 calibration report auditors (`src/stories_and_agent.rs`, `src/bench.rs`), and full codemap/roadmap/mechanics sync.
- **Train 3 (Waves 33–37, merged `PR #14` `246532b`):** Dynamic weather/night/underwater/lunar sight radii + effective-sight overwatch gate + dogfight accuracy return fire + `Dive Rig` underwater start + complete salvage pricing (`src/sight_and_detection.rs`, `src/dogfight.rs`), `SKY FLARE` + `NEUTRALISING SPRAY` + `TRIP MINE` + intact `BROODER CUBE CORE` & `LATHE SPHERE CORE` recovery (`src/ordnance_and_cores.rs`), daily freed-refugee Gorger-meat upkeep & auto-butchering + `-6/day` capped `-24` unfed morale + `COMBAT STIM` (`src/refugee_upkeep_and_stims.rs`), Registrar `HuskNode`s & deterministic `Civilian` raid evac AI (`src/husks_and_civilians.rs`), and standalone zero-retention PNG/JPEG -> 26-slider `photo_fit_10c` (`src/photo_fit_10c.rs`).
- **Train 4 (Waves 38–42, merged `PR #15` `18a6145`):** 4-step procedural 3D/2D gear meshes for all 34 weapons, 9 armours/harnesses & 8 materials/ordnance + `Q68` `--lights off` ground-square retirement + living base module activities (`src/gear_and_base_visuals.rs`, `src/tactical/scene.rs`), 7×4 biome/season palettes + `AD-07` low-sun specular clamp + 2-room breakable buildings + 30 clutter props + `#c8e61e` civilian Glow-melt overlay + 12 regional dress palettes & 6 local-script sign rhythms (`src/biome_props_and_dress.rs`), 10 player craft + 5 enemy craft + 8 civilian vehicles + `AD-08` dark-side Lunar rig + `0.166 g` dust + `0`/`1`/`2+` Tender `LunarFinaleScene` (`src/craft_and_lunar_scene.rs`, `src/lib.rs`), 4-tier `--bench N --skill <rookie|regular|veteran|commander|all>` calibration bots (`src/skill_bots.rs`, `src/bench.rs`), and full Wave 42 documentation sync (`253/253` Cargo tests green).
- **Train 5 (Waves 43–47, `1.0.0-rc.2`):** Live tactical keyboard hotkeys (`[Y]` Sky Flare, `[U]` Neutralising Spray, `[M]` Trip Mine, `[J]` Combat Stim), persisted `CreatureStatus::stim_doses_used` (`Battle::resolve_use_combat_stim`), `--agent-play` `flare`/`spray`/`mine`/`stim`/`evac` orders, deterministic `Battle::spawn_deterministic_husks` + ranged/blast `damage_husk` + fire-tile quenching + automatic end-of-turn `step_all_civilians_raid_ai` + post-battle Charter `apply_raid_evac_satisfaction_bonus`, Workshop `deliver_workshop_ordnance_item` (`+2` batches for `NEUTRALISING_SPRAY`, `SKY_FLARE`, `COMBAT_STIM`) + intact core store credit, `--bench-campaigns` auditors (`audit_shown_vs_rolled_dice`, `audit_event_coverage`) & Wave 34–45 counters, Package `10c` external OS `<user_data>/import` photo-fit UI on `Screen::Pool`/`Screen::Editor` (`ZeroizeBytes`), and active `scripts/release.yml` Linux CI + 5 new `tests/soak_1_0.rs` Waves 43–47 integration tests.
- **Train 6 (Waves 48–52, `1.0.0-rc.2`):** Live Phases 6–9 visual wiring across `src/tactical/scene.rs`, `src/tactical/hud.rs`, `src/tactical/lighting.rs`, and `src/base.rs` (4-step `build_weapon_mesh`/`build_armor_mesh`, 3D `ArmedTripMine`/`HuskNode`/`SkyFlareZone` meshes, 2D vector gear icons & ordnance counters, living `base_module_activities` + `SABOTAGED_EMERGENCY_AMBER_RGB` + `MessHall` Gorger-meat readout, 7×4 `biome_season_palette`, `tree_wind_sway_offset`, `AD-07` `clamped_foliage_specular`, 12 regional civilian outfits + `#c8e61e` Glow-melt overlay, 10 player / 5 enemy / 8 civilian craft + `0.166 g` `lunar_dust_pos` + `b.sky_flare_zones` `SkyLamp` & `AD-08` `lunar_farside_lighting`), second-pass `VERDICTS.md` `CreatureSecondPassRules` (`src/creatures_vis.rs`) + headless `MB_MAX = 60,000` vertex budget verification, and full Wave 52 docs sync.

**Historical log (2026-11-13):** graphics phases 1 and 2 are finished. Phase 3 is under way: flashlights and flares are built; fire, glow and the skies are next (see `HANDOFF.md`). Lore: land roster settled and creature names
final; sea campaign deferred by the user until the land campaign is much
further along. A second and a third lore session were held on 2026-11-13
(see the two notes below). The third closed most of the open questions and
added the soldier pool. None of the third session is built.

**2026-11-13:** the test bench (a no-window way to run battles and print
reports) is now package 0, the first systems package, and the scale sheet
(one sheet of real-world sizes) opens graphics phase 4. Neither is built.
See `ROADMAP.md`.

**2026-11-13:** an architecture review ran and six rule fixes were decided (see `LORE.md`, "Fourth session"). No code has changed.

**2026-11-13:** the architecture review's designs for dice, shot odds, battle rules and saves are decided and recorded (`LORE.md`, "Fifth session"); an animation list is proposed in the roadmap; no code has changed.

**2026-11-13:** a sixth lore session decided the character designer for the soldier pool (hand-driven sliders first, optional photo later, no photo stored), ribbons with hidden citations, and footprints (`LORE.md`, "Sixth session"). This replaces the one-picture-per-soldier plan. No code has changed.

**2026-11-13:** a seventh lore session decided six ways for players to find their own stories: ribbon history, bonds, losing a bonded partner, a moment of the battle in each debrief, a memorial wall, and deployments for pool soldiers (`LORE.md`, "Seventh session"). Nothing is built; no code has changed.

**2026-11-13:** package 0 step 1 was built and committed on `main`: three kinds of dice with a roll log (`src/dice.rs`), and one shot-odds rule for the shown and rolled number with height, range and cover. Builds; 22 unit tests passed at that step; the self-test passed (re-run after range and cover were added). The ROLL LOG screen, the seed on the new-campaign page, saves, IRON MAN MODE and FIXED DICE are not built.

**2026-11-13 (after the eighth session):** friendly fire and shielding were decided and are not built. A miss can now hit anyone or anything near its path, with no warning on screen; the shooter may gain a bad trait, the victim may lose trust, and the squad takes a morale hit. Shielding counts toward GUARDIAN and bonds. This changes two earlier decisions (`LORE.md`, "Eighth session, later part"). No code has changed.

**2026-11-13 (ninth session):** slice 1 of the battle rules is built and committed on `main`: the shot rules return events and need no window. It has stray shots, cover hits, scenery damage, friendly-fire morale and the 50 to 150 percent damage roll. 33 unit tests pass and the self-test passes all three steps. See `LORE.md`, "Ninth session".

**2026-11-13 (tenth session, the design fan-out):** the owner answered six rounds of design questions (`LORE.md`, "Tenth session"), settling the 2 m battlefield square (1.8 m soldier), Lash picture confirmation, Bloat look, Cinder carrying no Registrar marks, Maul spike shape and placement, multi-square creature footprints, faint buried Gorger signs, refugee harnesses waiting until bodies are accepted, 24 face sliders in six groups plus age and weight, the six portrait stages on the same face shape, the 11 ribbon names (including `CHARMED`) with the five-level cloth-and-metal rule, `RIBBON BOARD` / `CITATION` / `BOOK OF CITATIONS` and the dress uniform, two flares, the weapon-mounted auto flashlight, and yellow-green Glow. Those decisions and the roadmap revision are now synced across `ROADMAP.md`, `ART_BIBLE.md`, `NAMES.md`, `CODE_MAP.md` and `LORE.md`. In the first round of `claude` command-line jobs, judged by eye by the lead and agreed by the owner: the scale sheet (`source_assets/scale/`), drawing-only battle flashlights and `--fx` flares (graphics phase 3, first two of five parts), and first Blender models of eight creatures (`source_assets/blender/creatures/`, verdicts in `VERDICTS.md`) were built; 33 unit tests and the self-test pass. Apart from those visual lights, none of the tenth-session rules, 2 m square change or models is in the game yet. Thirteen jobs remain in `docs/briefs/; see `docs/HANDOFF.md`.

**2026-12-18 (Wave 2 — 2 m grid, fire, Glow & 24-lamp arbitration):** zero-warning compiler cleanup (`Cargo.toml` unused `serde` removed; targeted `#[allow(dead_code)]` in `src/sky.rs` for `lightlab`), Job `K1_two_metre_squares` (`TILE = 2.0`, `RULE_SQUARE_M = 1.65` preserving stray-shot spread and rule dice bit-identically, `1.80 m` standing box soldier height, `42.0 m` shadow-map radius), modular `src/tactical/{actions,scene,lighting,hud}.rs` split, and Graphics Phase 3 Jobs `G3_fire` (`--fx fire`) and `G4_glow` (`--fx glow`) with deterministic 24-lamp priority arbitration, per-battle `1.5 m` panning hysteresis, and night gain-hold saturation calibration (`src/fx_lights.rs`). `cargo check --all-targets` and `cargo build --release --all-targets` compile with **0 warnings**, and **42 unit tests** pass.

**2026-12-18 (Wave 3 — Package 0 Slices 2 & 3, G5 measured skies, R1 ribbons & S1 size checks):**
- **Package 0 Slice 2 (`src/tactical.rs`, `src/tactical/*`):** unified `facing_angle(dx, dy) = dx.atan2(dy)` and `facing_forward` with right-handed front/left/right/rear armour arcs, shared 8-direction `can_step_between` across `path_to`, full 8-direction Dijkstra `reachable` (no `.take(90)` truncation), symmetric `OVERWATCH` (`Unit.overwatch`, key `O`, HUD button & `OW` badges, alien end-of-turn snap overwatch), and pure window-free `Battle::resolve_move` routing up to 2 distinct descending-score overwatch reaction shots per step through `resolve_shot(ShotMode::Snap)` with smooth `draw_xy`/`draw_facing`/`draw_alive` visual walk playback.
- **Package 0 Slice 3 (`src/tactical.rs`):** pure window-free `Battle::resolve_turn_start` for wound bleed, deduplicated fire burn, `+15` morale recovery, `unit_in_steadying_light` + `apply_fear_turn_hook` + `apply_bond_turn_hook`, and `"panic hold"` rolls (`morale < 50`).
- **Graphics Phase 3 complete (`G5_skies`):** `overcast`, `storm`, and full-moon `night` measured from CC0 Poly Haven 2k EXRs (`overcast_soil_puresky`, `mud_road_puresky`, `kloppenheim_02_puresky`) via `source_assets/blender/sky/make_photo_looks.py` (`photo_states.json`, `assets/sky/looks.txt`) and wired in `src/gfx.rs` with moon-phase dimming and `state_look_hand` fallback.
- **Design & scale verification (`R1_ribbons`, `S1_size_checks`):** all 11 ribbons × 5 levels + 4 ribbon boards (`source_assets/ribbons/ribbons.json`, `build.py`, `sheet.md`, `rounds.md`) and automated model-size verification (`source_assets/scale/check_sizes.py`, `size_report.md` — 13 `size*.json` passing). **52 unit tests** passing with **0 compiler warnings**.

**2026-12-18 (Wave 4 — Package 0 Slices 4 & 5, campaign bug fixes, Package 1a soldier records & Package 1b Trestle reservation):**
- **Package 0 Slices 4 & 5 (`src/tactical.rs`, `src/tactical/actions.rs`):** extracted pure window-free `Battle::resolve_reach` (`Read`, `Rout`, `Take` at 25 TU with `psi_skill > 0` and LOS validation, wired for both player and alien AI), creature natural melee `Battle::resolve_melee` scaling from `AlienKind.melee` (replacing the `weapons[0]` pistol stand-in while keeping `--self-test` Tender rolls untouched), `Battle::resolve_explosion` & `Battle::resolve_throw`, `Battle::resolve_ground_shot` enforcing LOF and scatter/wall-stop on ground right-click `Cannon`/`Launcher`/blast attacks, unified `Unit::is_stun_knockout()` (`hp > 0 && stun >= max_hp`) across `hit_unit`/`resolve_explosion`/`kill_unit`/`resolve_post_battle`, and `mind_controlled` roster protection in `finalize`.
- **Campaign bug fixes (`src/main.rs`, `src/base.rs`):** `monthly_tick` (`run_monthly_review`) records `lost = -n.funding` before zeroing `n.funding` (reporting `0` thereafter); `daily_tick` (`Base::consume_studied_captive`) removes studied captives from `captured_aliens` when `STUDY_*` completes so holding cells free up, and `src/base.rs` filters `!a.studied` defensively.
- **Package 1a & 1b (`src/data.rs`, `src/main.rs`, `MECHANICS.md`, `mechanics.json`, `docs/*`):** added `SoldierHistory`, `recovery_days_for_soldier`, post-battle `missions` increment and `wounded_days` rest recovery (bumping HP on unhurt `+1 stats.health` promotees so they never enter sickbay), and removed land kind `8` (`Trestle`) from `roll_alien` tier `6+` land spawns (`[3, 4, 4, 9]`) while preserving sea `Hulk` (`8`) and reserving fixed-order slots `58`, `69`, and land `8`. **66 unit tests** passing with **0 compiler warnings**.

**2026-12-18 (Wave 5 — Package 0 Step 6 headless bench & roll-log UI, Package 1a-2 ways to lose a soldier alive & Package 1c creature hooks):**
- **Package 0 Step 6 (`src/bench.rs`, `src/debrief_ui.rs`, `src/main.rs`, `src/tactical.rs`, `src/tactical/actions.rs`):** added true no-window `--bench [N]` headless tactical test bench (`bench::try_run_cli_from_env` running before `macroquad::Window::from_config`, `Battle::new_headless`, `Battle::resolve_reload`, deterministic surface/sea squad & alien AI drivers, plain-English and `--bench-out <path.json>` JSON aggregates), editable decimal/hex `CAMPAIGN SEED` bar on `Screen::CampaignSelect`, and scrollable `ROLL LOG` + `INCIDENTS` modal viewer on `Screen::Debrief`.

- **Package 1a-2 (`src/data.rs`, `src/main.rs`, `src/tactical.rs`, `src/tactical/actions.rs`, `src/tactical/hud.rs`):** added `MissionKind` (`Normal`, `Signpost`, `Moon`) and `gravity` (`1.0` Earth/sea, `0.166` lunar far side) on `MissionSpec` wired into `Battle::max_throw_range` (`12.0` at `1.0 g`, scaling up to `22.0` in low gravity) and `update_effects` debris fall; added `LostKind` (`LeftBehind`, `Taken`, `Abducted`), `LostSoldier`, `Game.lost_soldiers`, and idempotent `Game.story_flags` (`has_story_flag`, `set_story_flag`); implemented two-press `WITHDRAW [X]` (`Battle::is_in_evac_zone` for Heron/Gannet bay & ramp `x: 2..=8, y: 11..=14`, pure window-free `Battle::resolve_withdraw` -> `WithdrawSummary`, HUD button & key `X` with `Escape`/action disarm) and `PostBattleOutcome` (`resolve_post_battle_outcome` + descending-index removal in `apply_post_battle_outcome_to_roster` so returning survivors update without index-shift corruption while non-boarded/taken/stun-abducted soldiers move to `lost_soldiers` instead of KIA).
- **Package 1c (`src/tactical.rs`, `src/tactical/actions.rs`):** added `CreatureStatus` (`dazed`, `marked_by_kite`, `melt`, `buried`, `fullness`, `work_turns`, `spike_intact` initialized `true` on land Maul `kind 3`) on `Unit`, pure window-free `Battle::apply_creature_turn_hook` in `resolve_turn_start` (clearing `marked_by_kite` on `Side::Alien` turn start, wearing `1` point per `melt` stack off `armor_cur[0..4]`, halving TU and suppressing overwatch while `dazed > 0`, and dispatching zero-dice species stubs), and `Battle::apply_creature_ai_hook` in `update_ai`. **85 unit tests** passing with **0 compiler warnings**.

**2026-12-18 (Wave 6 — Package 2 weapons/Slag/loot, Package 5a base modules/hunger/infection/sabotage & Graphics Phase 4 `.dem` model container):**
- **Package 2 (`src/data.rs`, `src/tactical.rs`, `src/tactical/actions.rs`, `src/tactical/hud.rs`, `src/tactical/scene.rs`, `src/fx_lights.rs`, `src/base.rs`, `src/bench.rs`, `src/main.rs`, `MECHANICS.md`, `mechanics.json`):** populated designated free `SURFACE_ITEMS` slots `6` (`SHOTGUN`), `7` (`SHOTGUN SHELLS`, `18` `Kinetic`, clip `8`), `10` (`KNIFE`, `24` `CUT` `dtype = 6`), and `74` (`SLAG`, wt `4`) without shifting fixed indices, and appended `SHOTGUN` (`32`) and `KNIFE` (`33`) at the end of `GameData::load` `weapons` (preserving `0..=31`). Implemented `5`-pellet `SHOTGUN` blasts (`RANGE_SHOTGUN = 5`, `-6%/sq` dropoff beyond `5` squares, `5`-square stray cap, `"N% x5"` HUD/3D odds, remaining pellets continuing downrange past downed targets), sidearm `KNIFE` / `DIVE KNIFE` (`Soldier.has_knife`, `KNIFE [F]` / `KeyCode::F`, `14%` TU adjacent strike spending `0` firearm ammo, armoury `KNIFE: ISSUED/NONE` toggle), and `BattleLoot` (`Tile.pool: u8` live Glow pools wired into `fx_lights`, Maul `1..=4` & Cinder `0..=2` `fullness`-scaled `SLAG` yield, Gorger `+4` `gorger_meat`, `ProductionBlueprint.slag`, `--give-slag <N>`, and species corpse/wreck `SURFACE_ITEMS` `50..=60` / `WATER_ITEMS` `50..=58` recovery & market pricing).
- **Package 5a (`src/data.rs`, `src/base.rs`, `src/main.rs`, `src/tactical.rs`):** added `MessHall` (`MESS HALL` / `GALLEY`, `mess_cap: 48`, starting `MessHall` at `(1, 3)` in `Base::new`), `ScrubRoom` (`SCRUB ROOM` / `SCRUB BAY`, `scrub_cap: 15`), and `RefugeeQuarters` (`REFUGEE QUARTERS` / `REFUGEE BERTHS`, `refugee_cap: 12`) to `FACILITY_CATALOG`, plus `ALIEN_FOOD` (`REFUGEE RATIONS`, `150` pts, prereq `STUDY_TENDER`) in `RESEARCH_SURFACE`. Added daily human ration feeding & auto-resupply (`STARTING_BASE_MEALS = 240`, `Soldier.unfed_days`, `starting_battle_morale` `-5/day` down to `80`, `2x` slower sickbay recovery when unfed), derived-item `Base.infection` (`+8` per derived Spine/Glow/Slag build, `ScrubRoom` daily scrubbing down to floor `1` once infected), low-risk sabotage (`20..=69`: dark module `disabled_days = 5` gating active lab/workshop capacity, `-25` research progress, or grounded craft `grounded_days = 4` blocking both interception and squad transport deployment), high-risk `"HIGH_INFECTION_RISK"` story flag (`>= 70`), and `MonthlyReport.{food_maint, scrub_maint}`.
- **Graphics Phase 4 `.dem` model pipeline (`src/model.rs`, `source_assets/blender/export_dem.py`):** shipped self-contained `DEM1` v1 binary loader/validator/writer (`96 B` header, `32 B` static & `40 B` 4-weight skinned vertices, `<= 60,000` vertex cap, `<= 48` bone hierarchy & `24 Hz` `3x4` animation clips, `LOD0`/`LOD1` submeshes, `emit_to_geo` lit/emissive `gfx::Geo` emitter, and `validate_against_scale_sheet` against `source_assets/scale/scale_sheet.json`) paired with dual-mode Blender/standalone `export_dem.py` (`--self-check`, `--write-sample`). **103 unit tests** passing with **0 compiler warnings**.

**2026-12-18 (Wave 7 — Package 10a Soldier Pool, Package 3a/3d/3e/3f traits/portraits/ribbons/citations & Package 4a/4b Slice 1):**
- **Package 10a (`src/pool.rs`, `src/main.rs`, `src/base.rs`, `src/ui.rs`):** added `PoolFile` (`version`, `next_pool_id`, `soldiers`, cross-campaign `known_citations`) and `PoolSoldier` (`pool_id`, `name`, `nickname`, `bio`, `look`, `favoured_ribbon`, `start_with_me`, `deployments`) stored strictly outside the repository (`$XDG_DATA_HOME/defending-earth/pool.json` or `~/.local/share/defending-earth/pool.json` on Linux, `%APPDATA%` on Windows, `~/Library/Application Support` on macOS, never falling back inside the repo or `cwd`, with non-fatal empty fallback on missing/corrupted JSON). Added `Screen::Pool` and `"SOLDIER POOL"` on `draw_title`, shared `base::draw_look_controls`, printable-ASCII keyboard typing (`22` name, `16` nickname, `60` bio) on both `Screen::Pool` and `Screen::Editor`, interactive-only `apply_pool_to_starting_roster` (overwriting up to the first `8` starting soldiers, granting L1 on `favoured_ribbon`, incrementing `deployments`, and ignored on `--demo`, `--screenshot`, `--self-test`, `--ai-test`, `--bench`), and isolated-`Rng` `maybe_apply_pool_on_hire` (unique `pool_id` across active, KIA, and MIA rosters with zero main `Dice` drift).
- **Packages 3a, 3d, 3e & 3f foundation + Memorial Wall + Package 4a/4b Slice 1 creatures (`src/data.rs`, `src/ui.rs`, `src/main.rs`, `src/base.rs`, `src/tactical.rs`, `src/tactical/*`, `src/bench.rs`):** stored persistent soldier extensions inside `SoldierHistory` (keeping `Soldier` literal construction conflict-free); added isolated-`Rng` `Strength` (`8`) and `Fear` (`6`; `Water` and `Sharks` excluded on land) hidden as `"UNKNOWN"` until seen; added post-battle `EarnedTrait` (`7` milestones including `LoneSurvivor`, `ShellShocked`, `IronNerve`, `Deadeye`, `FieldSurgeon`, `BreachVeteran`, `ApexHunter`), pure 6-stage `PortraitWear::from_soldier` (`0..=5`, wound scars `0..=4`, `shell_shocked`, returning-veteran collar pip, memorial slate-grey desaturation) rendered via `ui::portrait_worn` / `ui::portrait_card`, settled tenth-session `35:10` cloth-and-metal `RibbonKind` (`11` ribbons × levels `0..=5` via `ui::draw_ribbon_bar`, `RibbonAward` mission/date/deed chronicle, `CitationKind` `Ranger`/`Breacher`/`Guardian`/`Ghost` + cross-campaign `BOOK OF CITATIONS` via window-free zero-dice `award_post_battle_ribbons`), Base `MEMORIAL` wall view for fallen KIA and MIA (`LostSoldier`) operatives, and four-side tactical rules (`Side::Wild` & `Side::Civilian`, Bloat choking clouds, Kite mark/daze + Lash indirect spotted shot, buried Gorger + owned `HANDHELD RADAR`/`SONAR` `SCAN [C]`, Maul magma blast/corpse eating/rear & blast control-spike break to `Side::Wild`, and wild Cinder birth/fire trail/growth). **117 unit tests** passing with **0 compiler warnings** (`0` dice drift on `--self-test`, `1,121` logged rolls across `--bench 6 --seed 2027`).

**2026-12-30 (Waves 8–17 — 1.0 Release Candidate `1.0.0-rc.1` build train):** Root pipeline docs (`PIPELINE.md`, `SPEC.md`, root `ROADMAP.md`, `CHANGELOG.md`, `PEERS.md`) are locked and `MECHANICS.md` codifies settled `1.0` rulings `Q70` (fear-of-the-dark tiered light steadying: `0%` flare/daylight, `50%` teammate flashlight or non-feared firelight), `Q71` (nearest burning hand-flare 4-way round horizontal shadow claim with fire groups and Glow pools strictly unshadowed), `Q72` (`kind = 11` human worker `None` specimen routing to `lost_soldiers` and debrief tallies), and `Q73` (single-square cover tie-break `obstacle -> friend -> smoke`). Completed `1.0` RC modules: `lib.rs` + thin `main.rs`, `breakable.rs`, `creatures_vis.rs`, `dice.rs` (`DiceSnapshot` + `child_streams`), `saves.rs` (checksummed `DE1S` v1 `SaveEnvelope`, atomic `IRON MAN MODE`, roll-preserving `FIXED DICE`, external OS user-data `saves/`, `pool.json`, and `citations.json` strictly outside repo/`cwd`), `campaign_bench.rs` (`--bench-campaigns 1000`), `relay.rs` + `assets/save-relay.json` (`iannitram/save-relay` `v1.0.0-rc.5` with features `http,keyring,hub` and hard guard disabling relay/keyring/HTTP/hub during `--demo`, `--self-test`, `--bench`, `--bench-campaigns`, `--ai-test`, and `--screenshot`), `design_tokens.rs` (Shared design system tokens, WCAG contrast, `12h` clock, relay modals, and focus rings for `1280x800` and `1920x1080`/`4K`), and `tests/soak_1_0.rs`. 3-OS desktop + SteamOS packaging (`scripts/package_linux.sh`, `scripts/package_windows.ps1`, `scripts/package_macos.sh`, `scripts/release.yml`), `docs/hangar-depot-entry.json`, and `scripts/releasecheck.py` are verified. `157` unit tests + `8` `soak_1_0` integration tests + `10` `lightlab` tests (`175` total) pass with `0` `cargo clippy --all-targets -- -D warnings` diagnostics. `docs/ROADMAP.md` (Working Draft 5) remains untouched byte-for-byte; merged land + sea campaign is deferred to `2.0` and Android/mobile to `After 1.0`.

**2026-12-31 (Waves 18–22 — Blender Asset Completion, MPFB2 Head/Portrait/Dress Pipeline & Full `DEM1` v1 Rigging):** Completed all remaining tenth-session Blender asset jobs and automated `DEM1` v1 skinning/animation across every tactical unit: `P1_mpfb_fetch` (`source_assets/mpfb2_cc0/SOURCE.md` + `CREDITS.md` CC0 1.0 Universal attribution for MakeHuman/MPFB2 `v2.0.18` data, zero addon `.py` files), `C09_taker` (`source_assets/blender/creatures/taker/`, octahedral obsidian/brass Brooder across 4 forms + wreck), `C10_builder` (`source_assets/blender/creatures/builder/`, 6-limb obsidian/brass Lathe across 4 forms + repair beam + wreck), `H1_soldier_kit` (`source_assets/blender/soldier/body_kit/`, `1.800 m` articulated Hearth soldier with plate carrier, pouches, rifle, radio pack, helmet, and boots), `H2_head` (`source_assets/blender/soldier/head/`, 24 face sliders across 6 groups + `age` and `weight`), `H3_portraits` (`source_assets/blender/soldier/portraits/`, 6 cumulative wear stages on the same 3D face + brow scar), and `R2_dress_uniform` (`source_assets/blender/soldier/dress/`, service dress uniform with proud 1.8 mm standoff ribbon boards). `source_assets/scale/check_sizes.py` passes `11/11` `scale_sheet.json` items across all `16` `size*.json` files (`size_report.md`). Added `source_assets/blender/rig_lib.py`, `source_assets/blender/creatures/rig_all.py`, `source_assets/blender/creatures/rig_manifest.json`, `scripts/rebuild_blender_assets.sh`, and `tests/dem_assets_smoke.rs`, rigging and baking `24 Hz` procedural animation clips (`LOD0` + `LOD1`, `<= 48` bones, normalized 4-lane `u8` weights summing to `255`) for all `11` tactical `.dem` models (`10` surface creatures + `soldier`), verified end-to-end against `src/model.rs` (`166` passing Cargo tests with `DE_DEM_REQUIRE_ALL=1`).

## Third lore session (2026-11-13)

- **Held and written down.** The decisions are in `LORE.md` under "Third
  session (2026-11-13): the open questions".
- **Nothing from it is in the game.** No code, rule, number or picture
  changed. It is all design on paper.
- **Questions it closed:**
  - *Soldier traits.* All eight starter traits are strengths, each with a
    built-in catch. Flaws are fears. A recruit gets one strength and one
    fear.
  - *Which fears.* The dark, fire, tight spaces, the Glow, water and
    sharks. Water and sharks do nothing on land, so they sleep until the
    sea campaign exists.
  - *Portraits.* Six stages, from new recruit to the thousand-yard stare
    (one-line looks on the same face shape settled 2026-11-13, tenth session:
    1. New, 2. Blooded, 3. Seasoned, 4. Worn, 5. Hard, 6. The stare).
    On top come marks from events: scars from wounds, and changes that come
    with earned traits.
  - *The ending.* There is no pass mark. Every living freed Tender the
    player brings to the Moon weakens the Seed's defences. Very few makes
    the last mission nearly impossible; many makes it fair.
  - *How the Maul is controlled.* A control spike, a piece of Registrar
    hardware driven into its molten core (shape and placement settled
    2026-11-13, tenth session: a black, exact, square-sided stake driven into
    the top of the back between crystal clusters, standing about 1 m proud
    with a broken ring-segment collar and amber lenses). Destroy the spike
    and the Maul goes wild and attacks whoever is nearest, the enemy
    included.
  - *Maul and Cinder.* Cinders are wild: nothing controls them, and they
    eat the enemy's dead as readily as ours. A Cinder grows as it eats, but
    it only becomes a full Maul between battles, never during one.
  - *How the Cinder looks.* A glowing, cube-shaped rock that rolls around,
    almost cute, carrying no Registrar marks at all — pure living stone
    (decided 2026-11-13, tenth session). Its cube and the Registrar's cube
    sign must never be confused (the rule is in `ART_BIBLE.md`).
  - *Spotting a buried Gorger.* Faint signs on screen (settled 2026-11-13,
    tenth session: about 1 square of slowly heaving soil with a thin wisp of
    dust every few seconds) that a careful soldier can see from a few tiles
    away. The handheld radar finds one reliably.
  - *The human worker.* It first appears after the Registrar has read one
    of the player's soldiers. Early batches carry no weapon: they run at
    the squad, cling, and call out in broken recorded lines. Late batches
    hide among civilians and use human weapons.
  - *Refugees as soldiers.* A Regent uses Reach and cannot use human
    weapons. A Tender is small and frail, a scout that senses Reach and
    enemy machines. A Lash is the best marksman the player can have, but
    its first shot at any target costs extra time (it asks pardon). None
    can wear human armour; the workshop makes each kind its own harness.
  - *Mess hall.* Dead Gorgers stock it for refugees. Unfed soldiers lose
    morale and recover more slowly. Unfed refugees weaken, then leave.
    Nobody starves to death on screen.
  - *Infection inside the base.* Low risk brings sabotage: a module goes
    dark, research is lost, a craft is grounded. High risk brings a battle
    that starts inside the base with no warning. The Scrub Room pushes the
    risk back down.
  - *Signpost missions.* Four more, so five with "The same face": FIRST
    WORDS (first live capture), THE SPLIT VOTE (first Regent studied),
    ROLL CALL (a late batch of human workers appears) and THE OPEN DOOR
    (infection risk first runs high).
- **New: the soldier pool** (the user's idea).
  - A page reached from the game's starting screen. The player creates
    soldiers there once, with pictures. (Sixth session: made with a
    character designer, photo optional and not stored.)
  - Pool soldiers are mixed at random into the recruits of every campaign
    started afterwards. A "start with me" tick guarantees a place in the
    starting squad.
  - The player makes the name, look and picture (sixth session: the name
    and the designer's sliders). The strength and the fear
    are dealt fresh in every campaign and hidden like anyone else's.
  - One picture per soldier. The game lays the six portrait stages over it.
    *Changed 2026-11-13 (sixth session): the portrait is now a picture of a 3D head built from slider values, and the stages apply to that head. A photo is optional and not stored.*
  - Pool names and slider values stay on the player's machine. They are
    never put in the public repository. No picture is stored.
  - It is not covered by packages 1 to 9 of the game systems track, so it
    needs a package of its own in `ROADMAP.md`.
  - Not built. Today the game has no save file (it only writes screenshots
    and test results), has no box to type a name into, and does not read
    picture files from the player's disk (its own pictures are packed
    inside the program).
  - A risk to handle when it is built: screenshots go to `shots/`, which
    is in the public repository, so a private face could end up there.
    Suggested, not yet agreed with the user: keep the pool switched off
    whenever the game is started with `--demo`, `--screenshot`,
    `--self-test` or `--ai-test`.
- **Still open after the third session** (each is the user's call):
  - *Numbers, left for play.* `LORE.md` says these are set with the test
    bench, then checked by playing, once the systems exist: Slag from a full
    or an empty Maul, how fast it eats, and the hunger and infection figures.
  - *Not yet given a number or a list:* what each strength is worth; how
    many missions each portrait stage takes; how many batches of human
    worker there are; how many Gorgers a refugee needs; what scrubbing
    costs; from how many tiles a soldier spots a buried Gorger.
  - Which earned traits exist beyond shell shock and competence.
  - Multiplayer: what a joined player controls and gains; how players tell
    real chat from the Registrar's; soldiers crossing between games.
  - The order of the reveal that nobody is home, and of the name.
  - ~~Whether the many-legged marksman picture was meant for the Lash.~~
    Closed in the tenth session (2026-11-13): confirmed as the Lash.
  - ~~How the Bloat looks.~~ Closed in the tenth session (2026-11-13): one
    thin-skinned, see-through amber-grey gas bladder about 1.5 m across,
    veined in red, with the dark frame showing as ribs and limp hanging
    feelers. First Blender models exist for both Bloat and Cinder
    (`source_assets/blender/creatures/`).
  - Enemy craft, and the look of the Seed and the Root.
  - Waiting with the sea campaign: the sea roster and the sea Regent
    details.
- **New questions the third session raises.** These came out of checking
  the answers against the code. They are not in `LORE.md` and the user has
  not been asked yet. None is decided:
  1. How does the player aim at the Maul's spike: by shooting it from
     behind, or with a special aimed shot?
  2. Do living wild units (a wild Maul, Cinders) stop a battle from ending?
  3. What does a Cinder that survives a battle do between battles?
  4. A copy wears the face of the soldier it was read from. May a copy wear
     a pool soldier's real photo? (Sixth session: no picture is stored,
     only slider values, so this mostly falls away.) And may a pool
     soldier's head (built from slider values) ever be shown in another
     player's game? (`ART_BIBLE.md` says a soldier's record can later be
     shown in another player's game. `LORE.md` says pool data stays on the
     player's machine.)
  5. Does the fear of the Glow react to a soldier's own cored weapon (its
     core is filled with Glow)?
  6. The photo step (10c): the game can read PNG files today but not JPG,
     which is what phone photos are. Add JPG, or accept PNG only? (Sixth
     session: a photo is optional, read once and thrown away; still to
     settle.)
  7. Does a freed Tender count for the ending if it is alive at base, or
     only if it is aboard the transport to the Moon?
- **Documents synced through the tenth session.** `ART_BIBLE.md`,
  `NAMES.md`, `CODE_MAP.md` and `LORE.md` ("Still to decide") have been
  brought in step with the settled decisions through the tenth session
  (battlefield square 2 m, creature looks and footprints, 24 face sliders +
  age/weight, six portrait stages, 11 ribbon names including `CHARMED`,
  weapon flashlight, two flares, and yellow-green Glow).

## Second lore session (2026-11-13)

- **Held and written down.** The decisions are in `LORE.md` under "Decided
  in the second session".
- **On-screen words renamed in the game.** Only the words changed. No rule
  or number changed.
  - Recovered Lattice is now SPINE. Electrolyte is now GLOW. The Lattice
    Carrier armour is now the SPINE CARRIER.
  - Psi is now REACH everywhere on screen (REACH DAMPER, REACH WING, REACH
    STUDIES, the battle button). The key is still P.
  - Derived Battery is now BREACHER BATTERY.
  - The final land site moved from Mars to the far side of the Moon. The
    map label, the research topic (THE FARSIDE SIGNAL), the win screen and
    the Albatross text all say so.
  - The Heron is described as a twin-rotor transport helicopter.
  - Inside the code the old words remain as internal names (for example
    `lattice`, `electrolyte`, `psi_strength`, research id `SEED_LOCATION`).
    The player never sees them.
- **A game systems track now exists in `ROADMAP.md`.** It is nine packages
  of rules work, each matched to a graphics phase. Nothing in it is built
  yet.
- **Decided but not built yet:**
  - The SLAG material, and collecting Glow from pools (Package 2c/2d built in Wave 6).
  - MESS HALL, SCRUB ROOM and REFUGEE QUARTERS buildings (Package 5a built in Wave 6; refugee feeding awaits Package 5b).
  - SHOTGUN and KNIFE (Package 2a/2b built in Wave 6).
  - Removing the Trestle unit (Package 1b built: removed from land spawn pools; fixed-order slots `58`, `69`, and land kind `8` reserved in place).
  - New rules for the Maul, Brooder (the taker), Lathe (the builder), Kite,
    Bloat, Cinder and Gorger.
  - Soldier traits: one strength and one flaw, hidden until triggered,
    eight starters, earned traits, and fears. Portraits that change with
    service. (The third session settled the details: see above.)
  - Freed aliens ("refugees") as soldiers.
  - Infection tax and scrubbing.
  - The human worker and its improving voice lines ("duck calls").
  - Signpost missions.
  - The Moon finale: low gravity, real lunar surface maps, dark-side
    lighting, the freed Tenders' vote and merge, and the last word that
    there are many.
  - Multiplayer: join or be wiped out.
- **Still open after the second session.** This is the list as it stood
  then. The third session closed most of it; the current list in the
  third session note above.
  - Which of the eight starter traits are strengths and which are flaws,
    and their numbers. Which fears exist beyond water and sharks. Which
    earned traits exist beyond shell shock and competence.
  - Maul: how the Registrar reads and controls it, SLAG yield for a full
    versus an empty corpse, how fast it eats, how it overlaps with the
    Cinder.
  - Mess hall: what happens when it runs out, how many Gorgers a refugee
    needs, and whether they must be dead or alive.
  - Infection tax: the numbers, what scrubbing costs, what an inside
    attack looks like.
  - What each freed species can and cannot do as a soldier.
  - The human worker: its look, when it first appears, its signpost
    mission.
  - More signpost missions and their triggers. The order of the reveal
    that nobody is home, and of the name.
  - Whether the many-legged marksman picture was meant for the Lash.
  - How the Bloat and the Cinder look (no picture for either yet).
  - Enemy craft, and the look of the Seed and the Root.
  - Multiplayer: what a joined player controls and gains; how players tell
    real chat from the Registrar's; soldiers crossing between games.
  - Waiting with the sea campaign: the sea roster and the sea Regent
    details.

## Done

- **0.9 identity swap.** All names, creature roster, item tables and docs
  are ours. Release build clean; `--self-test <file>` passes; leftover-name
  sweeps clean. The two old data files and the backup from before the
  swap were deleted on 2026-11-13.
- **Globe** is the right way up (`src/globe.rs`, the screen y flip in the
  fragment shader).
- **Lighting lab** (`examples/lightlab.rs`, using `src/gfx.rs` and
  `src/sky.rs`, which the game now uses too):
  - Shadow pass (4096, soft edges) → HDR scene pass → overlay pass (smoke,
    fire, tracers, markers) → auto-exposure, bloom, lens.
  - Sun and sky colours for dawn, morning, noon, afternoon, golden hour and
    dusk are measured from Blender atmosphere renders
    (`source_assets/blender/sky/`, table in `assets/sky/looks.txt`). Night,
    overcast and storm are still set by hand.
  - Ground: colours and field types from a per-site map; photographed grain
    from five CC0 Poly Haven surfaces (`source_assets/polyhaven/`, packed by
    `make_ground.py` into `assets/ground/`), laid so it never visibly
    repeats.
  - 5.5 ms per frame at 1920×1080 (the screen's 180 Hz cap).
  - Run: `cargo build --release --example lightlab` then
    `DISPLAY=:0 ./target/release/examples/lightlab --view tele --clock "2026-06-21 8am" --frames 40 --screenshot out.png`
    (views: wide, default, tele, site, low; also `--cover`, `--storm`,
    `--wet`, `--seed`).
- **Graphics phase 1 (2026-11-13).** Battles draw through the lab's
  lighting: real sun and shadows from the mission's date, time and place,
  long-lens camera, photographed ground grain, apron of country around the
  map, glow parts in their own pass. 5.6 ms per frame at 1920×1080 (the
  180 Hz cap) in every view tried. Self-test passes
  (`checks/selftest_phase1.json`). The globe's sun follows the campaign
  clock and real city lights come on as night passes, big cities first.
  Debug flags are listed in `CODE_MAP.md`. Best view:
  `--clock "2027-06-21 7am" --weather clear --view tele --demo tactical`.
  Screenshots: `shots/phase1_*.png`.
- **Graphics phase 2 (2026-11-13).** Weather is drawn in 3D: rain streaks
  with splashes and puddles, snowfall with blowing drift, dust; heavy
  versions `storm`, `blizzard`, `duststorm`. Snow lies on ground, roofs,
  trees and crates; sand has wind ripples. All seven land biomes in the
  world map draw (temperate, farmland, mountain, rain forest, desert, ice,
  northern forest) and follow the season. `--site lat,lon` picks a real
  place. The battle header names the time of day (MIDDAY, EVENING and so
  on) and, in the tropics, WET SEASON or DRY SEASON. 5.56 ms per frame in
  every shot. Self-test passes. Best view:
  `--clock "2027-01-15 3pm" --weather clear --site 30,82 --demo tactical`
  (mountain in winter). Screenshots: `shots/phase2_r3*.png`.
  - **Game rule change, inherited bug fixed:** the world-map lookup was
    180° of longitude off, so every site got the land/water and biome of
    the far side of the planet. Fixed in `data::world_index`. Missions now
    get the right terrain for where they are.
  - Rain is drawn as 1/30 s streaks, not the art bible's 1/100 s shutter,
    because shorter streaks read as white specks from this height.
- **City lights map** for the globe: `assets/earth_lights.png`, built from
  NASA's Earth at Night (`source_assets/nasa_black_marble/`).

## Next, in order

1. **Tenth-session design pass (second round, `docs/HANDOFF.md`).** The
   design pass of the tenth session is under way (scale sheet, ten land
   creatures, soldier kit/head/portraits, 11 ribbons and dress uniform, and
   phase 3 lights/skies). Apart from the drawing-only flashlights and `--fx`
   flares, nothing from the tenth session is in the game yet. Run and judge
   the remaining design jobs in `docs/briefs/`, and ask the owner the open
   build questions (`ROADMAP.md`, items 62 to 73).
2. **Graphics phase 3, the rest:** fire (G3), yellow-green Glow lights (G4),
   then night, overcast and storm skies (G5). Flashlights and flares are
   built.
3. Phases 4–9 as listed in `ROADMAP.md`, which now holds the full list of
   things to design and animate and which AI model does which part.
4. The game systems track in `ROADMAP.md`, alongside the graphics phases.
   Package 1 (groundwork) needs no art and can go with phase 3.
5. Lore: the open and new questions listed under "Third lore session"
   above.

## Known flaws

- Weather: puddles read as pale stickers, they do not mirror the sky;
  storm and dust scenes are flat and low in contrast (they need the real
  overcast and storm skies); falling snow is sparse; crop rows are too
  regular and striped; the grass apron outside the map looks rippled like
  water; hours from 6pm to 9pm are labelled EVENING whatever the sun does.
- Lighting: night is lit only by flashlights and flares; trees, buildings,
  crates and soldiers are still boxes; tree tops glint white at low sun;
  cliff edges show as dark zigzag walls; the mouse was not tested by hand
  against the new camera (name tags line up, and they share its maths).
- Lights (phase 3 so far): a burning hand flare takes all four lamp
  shadows, so flashlights cast none while it burns; the debug sky flare
  never burns out; the cost per frame of flashlights and flares has not
  been measured; pictures of flashlights in a dusk dust storm and at noon
  were not taken; the old glowing ground square still draws under
  `--lights off` (keep or delete: the owner's call).
- Creature models are not in the game. The game cannot load a Blender
  model yet (see "The model loader" in `ROADMAP.md`).
- `--clock` on the globe moves the sun but not the date shown in the header.
- Game (from the 0.9 check): punctuation after Y, P, w or y disappears in
  small text; the target panel covers the controls hint in the field view;
  a few unsold items sell at a flat $700; sea soldiers show COMBAT UNIFORM
  at base.
- Game (records & loot): soldier `missions`, `SoldierHistory`, and post-mission
  `wounded_days` sickbay rest are now built (Wave 4 Package 1a), while every
  won mission still gives the same flat loot (25 Spine and 10 Glow) until
  Package 2.
- The Moon is not drawn. The final assault's marker sits on Earth and the
  battle is an ordinary one. The win screen says the Seed is dead, but the
  decided ending is a vote (the Registrar cannot be killed).
- Rule bugs resolved across Waves 3 and 4: facing unification and symmetric `OVERWATCH` reaction fire (Wave 3), plus `monthly_tick` separate-terms `last_delta` ordering, studied-captive removal, ground right-click `Cannon`/`Launcher` LOF & scatter roll, and unified `stun >= max_hp` knockout checks (Wave 4).
- Battles still get the old stepped screen-edge darkening and scan lines
  drawn over them (`ui::vignette`, `scanlines` in `src/main.rs`), on top of
  the new lens.
- The in-game picture of the rules has no weather or night effect: sight
  stays the same in a blizzard or in the dark.

## Working notes

- The repository is https://github.com/iannitram/defending-earth (public, created
  2026-11-13). The project folder `dev/Defending Earth` is the repository; `target/` is
  left out. Older screenshots
  and the first two rounds of phase 2 were deleted. The git history is now
  the only backup; the first commit is the state after phase 2.
- The game needs `DISPLAY=:0` to open a window from a script. Every launch
  shows on the user's screen for a moment.
- The old investigation folders and backups were deleted on 2026-11-13 at
  the user's request, and the game was moved up out of its `app/` folder,
  so the project folder holds only the game.
- `src/main.rs` sets the draw buffer with
  `gl_set_drawcall_buffer_capacity(65_535, 400_000)`. The first number must
  stay at or below 65,535 (the most points one draw batch can address), or
  shapes come out scrambled.
- Blender 5.3 (a Flatpak) is driven by script; scenes `DE_bake_test` and `DE_sky_bake`
  are ours, `Scene` is the user's.
