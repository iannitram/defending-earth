# Defending Earth — Root Roadmap

Updated: 2026-12-30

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

## Development Stages

| Stage | Scope | Status | Target |
|-------|-------|--------|--------|
| Proposal & Design Drafts | Order 45 identity, core mechanics, Working Draft 5 (`docs/ROADMAP.md`) | Complete | `2026-11-13` |
| Waves 1–7 Baseline | `2.0 m` grid, G3 fire, G4 Glow, G5 photo skies, Package 0 Slices 1–5 + `--bench`, Packages 1/2/3/4a-4b/5a/10a, `DEM1` v1 loader (117 unit tests) | Complete (`de28d236`) | `2026-12-18` |
| Dev Loop (Waves 8–16) | Root docs, Q70–Q73 code, `lib.rs`, `breakable.rs`, `creatures_vis.rs`, `saves.rs`, `relay.rs` (`save-relay` `v1.0.0-rc.5`), `campaign_bench.rs` (`--bench-campaigns 1000`), 3-OS archives, `scripts/releasecheck.py` | Complete | `2026-12-30` |
| Design Pass & RC Soak (Wave 17) | `design-pass` — `design_tokens.rs`, Shared design system tokens, relay modals, controller/keyboard focus, `tests/soak_1_0.rs`, `docs/CODE_MAP.md` & `docs/STATUS.md` RC sync | Complete | `2026-12-30` |
| Post-1.0 | `merged-land-and-sea` (`2.0`), `android-mobile` (`After 1.0`) | Deferred | After `1.0` |
