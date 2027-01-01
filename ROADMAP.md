# Defending Earth — Root Roadmap

Updated: 2027-01-01

> **Note:** This root file tracks structured `1.0` delivery milestones and platform packaging. For full design, lore, and systems detail, see `docs/ROADMAP.md` (Working Draft 5).

features:
- bench-and-dice: Window-free logged Dice, child streams, and headless 1,000-campaign --bench-campaigns calibration (release: 1.0)
- graphics-and-models: 2.0 m tactical grid, DEM1 v1 binary skinning pipeline, Q71 flare shadow arbitration, and 3-state breakables (release: 1.0)
- creatures-and-tactical: 10 surface creatures, Q70/Q72/Q73 settled tactical rules, and Slice 1-5 window-free battle resolvers (release: 1.0)
- soldiers-and-pool: 6-stage worn portraits, 11 cloth-and-metal ribbons, Book of Citations, and external OS user-data Soldier Pool (release: 1.0)
- campaign-and-base: Systems Packages 0-10 strategic base, hunger/infection/scrubbing, signposts, and lunar vote finale loop (release: 1.0)
- save-relay-and-packaging: Checksummed SaveEnvelope (Iron Man & Fixed Dice), save-relay v1.0.0-rc.5 sync, 3-OS archives, releasecheck.py, and Hangar depot spec (release: 1.0)
- design-pass: Shared design system token palette, typography floor, relay modals, and controller/keyboard focus pass (release: 1.0)
- merged-land-and-sea: Unified land and sea campaign in one war (release: after-1.0)
- android-mobile: Native Android and mobile touch/controller build (release: after-1.0)

sections:
- base: Core simulation, tactical rules, campaign loop, graphics pipeline, and external user-data persistence
- linux: SteamOS / Linux x86_64 AppImage and portable zip build and release verification
- windows: Windows x86_64 portable zip build and release verification
- macos: macOS .app bundle build and release verification
- repo: Docs, Hangar depot metadata, automated tests, and Shared design system alignment

## Critical Path (Waves 8–17 -> 1.0 Release Candidate)

| Wave | Focus | Feature IDs | Status | Exit Gate |
|------|-------|-------------|--------|-----------|
| Wave 8 | Root pipeline docs (`PIPELINE.md`, `SPEC.md`, `ROADMAP.md`, `CHANGELOG.md`, `PEERS.md`) and `MECHANICS.md` Q70–Q73 codification | `repo` | Complete | Docs merged; `docs/ROADMAP.md` untouched; zero R01 violations |
| Waves 9–10 | Tactical settlement (`Q70` light steadying, `Q71` flare shadow arbitration, `Q72` `kind = 11` worker debrief routing, `Q73` cover tie-break) + `DEM1` validators & `breakable.rs` | `creatures-and-tactical`, `graphics-and-models` | Complete | All Q70–Q73 and `DEM1`/breakable unit tests passing with logged `Dice` |
| Waves 11–12 | `creatures_vis.rs` `10` surface creatures + `kind = 11` worker, 6-stage portrait labels, 11 ribbons × 5 levels, `DiceSnapshot` & `saves.rs` checksummed `SaveEnvelope` (`IRON MAN MODE` + `FIXED DICE`) | `soldiers-and-pool`, `creatures-and-tactical`, `save-relay-and-packaging` | Complete | Zero writes to repo/`cwd` during gameplay or `--self-test` |
| Wave 13 | `campaign_bench.rs` headless `1,000`-campaign `--bench-campaigns 1000` calibration engine | `bench-and-dice`, `campaign-and-base` | Complete | Reproducible `--bench-campaigns 1000 --seed 2027` passes all 5 balance gates |
| Wave 14 | `relay.rs` integrating `iannitram/save-relay` `v1.0.0-rc.5` (`http,keyring,hub`) session controller, lock/conflict UI hooks, and hard headless guard | `save-relay-and-packaging` | Complete | Pull/lock/conflict/push verified; disabled in `--demo`, `--self-test`, `--bench*` |
| Wave 15 | `design_tokens.rs` Shared design system token pass, WCAG contrast, `12h` clock, relay modals, and Steam Deck `1280x800` + `1920x1080`/`4K` focus navigation | `design-pass` | Complete | Focus rings non-overlapping and contrast ratios verified |
| Wave 16 | 3-OS packaging (`linux` AppImage + zip, `windows` zip, `macos` `.app`), `.github/workflows/release.yml`, `docs/hangar-depot-entry.json`, and `scripts/releasecheck.py` | `linux`, `windows`, `macos`, `save-relay-and-packaging` | Complete | Clean-folder `releasecheck.py` proves `--self-test` writes zero files into launch directory |
| Wave 17 | `tests/soak_1_0.rs` integration soak suite, Carbon Gate B full reconciliation, and `docs/CODE_MAP.md` & `docs/STATUS.md` RC sync | `bench-and-dice`, `repo` | Complete | `cargo clippy --all-targets -- -D warnings` + `cargo test --all-targets` green |
| Waves 18–22 | CC0 MPFB2 `v2.0.18` base provenance, `taker` (Brooder) & `builder` (Lathe) Blender models, 26-slider soldier head/portraits/dress/body_kit suite, and `DEM1` v1 `24 Hz` rigging (`166` tests) | `graphics-and-models`, `soldiers-and-pool` | Complete (`a8fe6d31`) | `check_sizes.py` 11/11 pass; `dem_assets_smoke` green |
| Waves 23–27 (Train 1) | `machines_and_footprints.rs` (Brooder & Lathe 4-form AI, exposed core armor, Step B `2.0 m` multi-square footprints & single-hit dedup), `dem_cache.rs` (`DEM1` `24 Hz` runtime skinning + `LOD0`/`LOD1` `> 38 m`, `--clock` globe header, CRT overlay removal), `base_interior.rs` (`26x26` indoor `BaseDefense`) & `map_recipes.rs` (4 surface place recipes + `OnBreak::Explode` / `Burn`), `refugees.rs` (`CONTROL_REMOVAL`, freed `Tender`/`Lash`/`Regent` & harnesses), and `head_sliders.rs` (26-slider in-game character designer + `SaveEnvelope` `roster_meta`) | `creatures-and-tactical`, `graphics-and-models`, `soldiers-and-pool`, `campaign-and-base` | Complete | `228/228` tests + `clippy -D warnings` green; Carbon-A/B Train 1 fixes verified |
| Waves 28–32 (Train 2) | `signposts.rs` (5 campaign signposts, `MissionGoal::Rescue`, Batch `1..=3` `kind = 11` workers, `Empath` disguise reveal, pool-face privacy), `worker_voice_and_ui.rs` (`22,050 Hz` procedural WAV calls, word-wrapped `SignpostStoryModal`, `ORDER TO CRAFT [V]`, `1280x800`/`1920x1080` HUD rects & kerning), `moon.rs` (`SEED_LOCATION` gating, far-side crater/4-pylon map, `LUNAR_CLIMB_TU_COST = 2`, Tender vote & `"There are many."`), `stories_and_agent.rs` (`Ranger`/`Breacher`/`Guardian`/`Ghost` perks, `ShieldingRecord`, `BondTable`, `Moment of the Battle`, `FootprintTracker`, `--agent-play` CLI & 3 calibration auditors), and Wave 32 codemap/roadmap/mechanics sync | `campaign-and-base`, `bench-and-dice`, `creatures-and-tactical`, `repo` | Complete | `237/237` tests + `--bench 20` + `--bench-campaigns 1000` + `--agent-play` + `releasecheck.py` green |

## Development Stages

| Stage | Scope | Status | Target |
|-------|-------|--------|--------|
| Proposal & Design Drafts | Order 45 identity, core mechanics, Working Draft 5 (`docs/ROADMAP.md`) | Complete | `2026-11-13` |
| Waves 1–7 Baseline | `2.0 m` grid, G3 fire, G4 Glow, G5 photo skies, Package 0 Slices 1–5 + `--bench`, Packages 1/2/3/4a-4b/5a/10a, `DEM1` v1 loader (117 unit tests) | Complete (`de28d236`) | `2026-12-18` |
| Dev Loop (Waves 8–16) | Root docs, Q70–Q73 code, `lib.rs`, `breakable.rs`, `creatures_vis.rs`, `saves.rs`, `relay.rs` (`save-relay` `v1.0.0-rc.5`), `campaign_bench.rs` (`--bench-campaigns 1000`), 3-OS archives, `scripts/releasecheck.py` | Complete | `2026-12-30` |
| Design Pass & RC Soak (Wave 17) | `design-pass` — `design_tokens.rs`, Shared design system tokens, relay modals, controller/keyboard focus, `tests/soak_1_0.rs`, `docs/CODE_MAP.md` & `docs/STATUS.md` RC sync | Complete | `2026-12-30` |
| Blender & DEM1 Rigging (Waves 18–22) | `P1`, `C09`, `C10`, `S1`, `H1`–`H3`, `R2`, `rig_all.py`, `tests/dem_assets_smoke.rs` | Complete (`a8fe6d31`) | `2026-12-31` |
| Systems, Signposts, Moon & Agent CLI (Waves 23–32) | Stacked Trains 1 & 2 (`machines_and_footprints`, `dem_cache`, `base_interior`, `map_recipes`, `refugees`, `head_sliders`, `signposts`, `worker_voice_and_ui`, `moon`, `stories_and_agent`, `--agent-play`, codemap & roadmaps synced) | Complete | `2027-01-01` |
| Post-1.0 | `merged-land-and-sea` (`2.0`), `android-mobile` (`After 1.0`) | Deferred | After `1.0` |
