//! Wave 41 (`Phase 9`): Four deterministic headless player-skill bot tiers
//! (`Rookie`, `Regular`, `Veteran`, `Commander`) and `--bench N --skill <tier|all>`
//! calibration matrix exercising Slice 1–9 rule paths (including `weather_sight_rules_enabled`,
//! true solar-elevation `is_dark`, handheld radar, sky flares, neutralising spray, combat stims,
//! Reach, and `>= 6`-square friendly-stand-off trip mines) without altering the default
//! `--bench` zero-dice-drift path.

use crate::bench::{
    BenchOutcomeKind, RoundEventCounter, build_bench_setup, friend_on_ray,
    friendly_near_tile, mode_tu_cost, step_alien_ai_with_counter, step_wild_ai_with_counter,
    visible_enemies_for,
};
use crate::data::{Cat, GameData};
use crate::dice::Dice;
use crate::sky;
use crate::tactical::{
    Battle, IncidentKind, Phase, ReachAction, ReachEvent, ShotEvent, ShotMode, Side, TH, TW,
};

const SKILL_FX_SEED: u64 = 0x5C11_CAFE_2027_0009;

/// Four calibrated player tactical skill tiers (`Phase 9`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillTier {
    Rookie,
    Regular,
    Veteran,
    Commander,
}

pub const ALL_SKILL_TIERS: [SkillTier; 4] = [
    SkillTier::Rookie,
    SkillTier::Regular,
    SkillTier::Veteran,
    SkillTier::Commander,
];

impl SkillTier {
    pub const fn as_str(self) -> &'static str {
        match self {
            SkillTier::Rookie => "rookie",
            SkillTier::Regular => "regular",
            SkillTier::Veteran => "veteran",
            SkillTier::Commander => "commander",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            SkillTier::Rookie => "ROOKIE",
            SkillTier::Regular => "REGULAR",
            SkillTier::Veteran => "VETERAN",
            SkillTier::Commander => "COMMANDER",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "rookie" => Some(SkillTier::Rookie),
            "regular" => Some(SkillTier::Regular),
            "veteran" => Some(SkillTier::Veteran),
            "commander" => Some(SkillTier::Commander),
            _ => None,
        }
    }
}

/// CLI `--skill` target selection (`single tier` or `all` 4-tier calibration matrix).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillSelection {
    Single(SkillTier),
    All,
}

impl SkillSelection {
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.trim().eq_ignore_ascii_case("all") {
            Some(SkillSelection::All)
        } else {
            SkillTier::parse(raw).map(SkillSelection::Single)
        }
    }
}

/// Aggregated metrics for one `SkillTier` across `battles_run` deterministic headless battles.
#[derive(Clone, Debug, PartialEq)]
pub struct SkillTierSummary {
    pub skill: SkillTier,
    pub battles_run: usize,
    pub hearth_wins: u32,
    pub hearth_losses: u32,
    pub timeouts: u32,
    pub win_rate_pct: f64,
    pub total_turns: u32,
    pub mean_turns: f64,
    pub shots_fired: u32,
    pub aimed_hits: u32,
    pub hit_rate_pct: f64,
    pub friendly_fire_incidents: u32,
    pub overwatch_reaction_shots: u32,
    pub hearth_kia: u32,
    pub aliens_killed: u32,
    pub sky_flares_launched: u32,
    pub sprays_used: u32,
    pub trip_mines_placed: u32,
    pub stims_used: u32,
    pub radar_scans: u32,
    pub total_logged_rolls: usize,
}

/// Full calibration report produced by `--bench N --skill <tier|all>`.
#[derive(Clone, Debug, PartialEq)]
pub struct SkillMatrixReport {
    pub seed: u64,
    pub underwater: bool,
    pub tier: Option<u32>,
    pub max_turns: u32,
    pub battles_per_skill: usize,
    pub tiers: Vec<SkillTierSummary>,
}

#[derive(Default)]
struct SkillActionTelemetry {
    sky_flares_launched: u32,
    sprays_used: u32,
    trip_mines_placed: u32,
    stims_used: u32,
    radar_scans: u32,
}

fn is_surface_mission_dark(lat: f32, lon: f32, month_idx: i32, minute_of_day: i32) -> bool {
    let moment = sky::Moment::new(2027, month_idx.clamp(1, 12), 15, minute_of_day as f32);
    moment.sun_at(lat, lon).elevation.to_degrees() < -2.0
}

fn step_skill_bot_turn(
    b: &mut Battle,
    data: &GameData,
    skill: SkillTier,
    is_dark: bool,
    stim_doses: &mut Vec<u8>,
    counter: &mut RoundEventCounter,
    telem: &mut SkillActionTelemetry,
) {
    if stim_doses.len() < b.units.len() {
        stim_doses.resize(b.units.len(), 0);
    }
    let unit_count = b.units.len();
    for i in 0..unit_count {
        if b.phase != Phase::Player {
            break;
        }
        if !b.units[i].alive || b.units[i].side != Side::Player || b.units[i].tu <= 0.0 {
            continue;
        }

        // 1. Medical & Combat Stim doctrine (Regular+ uses Trauma Kit; Veteran+ uses Combat Stim).
        if skill != SkillTier::Rookie {
            if b.units[i].medkits > 0
                && b.units[i].tu >= 10.0
                && (b.units[i].wounds > 0 || b.units[i].hp * 2 <= b.units[i].max_hp)
            {
                b.use_trauma_kit(data, i);
            }
        }
        if matches!(skill, SkillTier::Veteran | SkillTier::Commander)
            && stim_doses[i] == 0
            && (b.units[i].stun >= 10 || b.units[i].tu <= 14.0)
            && b.units[i].hp > 8
        {
            if let Ok(out) = b.resolve_use_combat_stim(i, stim_doses[i]) {
                stim_doses[i] = out.doses_used;
                telem.stims_used += 1;
            }
        }

        // 2. Reload check (all tiers reload when empty; Veteran/Commander reload proactively when <= 2 rounds).
        if !data.weapons[b.units[i].weapon].infinite
            && b.units[i].spare > 0
            && b.units[i].tu >= 15.0
        {
            let threshold = if matches!(skill, SkillTier::Veteran | SkillTier::Commander) { 2 } else { 0 };
            if b.units[i].ammo <= threshold {
                let _ = b.resolve_reload(data, i);
            }
        }

        // 3. Veteran & Commander sensor / flare / spray / mine preparation.
        if matches!(skill, SkillTier::Veteran | SkillTier::Commander) {
            let (ux, uy) = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
            // Handheld Radar / Sonar scan if any buried contact lies within 11 squares.
            let has_buried_near = b.units.iter().any(|u| {
                u.alive
                    && u.is_player_hostile()
                    && u.status.buried
                    && ((u.x.round() as i32 - ux).pow(2) + (u.y.round() as i32 - uy).pow(2) <= 121)
            });
            if b.units[i].has_scanner && has_buried_near {
                if let Ok(rev) = b.resolve_radar_scan(i) {
                    telem.radar_scans += 1;
                    counter.radar_reveals += rev.len() as u32;
                }
            }

            // Sky Flare on dark surface maps when none active yet.
            if !b.underwater && is_dark && b.sky_flare_zones.is_empty() && b.units[i].tu >= 32.0 {
                let fx = (ux + 8).clamp(2, TW - 3);
                let fy = uy.clamp(2, TH - 3);
                if b.resolve_launch_sky_flare(i, fx, fy).is_ok() {
                    telem.sky_flares_launched += 1;
                }
            }

            // Neutralising Spray when standing directly on fire/Glow pool or adjacent to a live Husk.
            if !b.underwater && b.units[i].tu >= 28.0 && ux >= 0 && uy >= 0 && ux < TW && uy < TH {
                let self_tidx = (uy * TW + ux) as usize;
                let on_fire_or_pool = b.tiles[self_tidx].fire > 0 || b.tiles[self_tidx].pool > 0;
                let adj_live_husk = b.husk_nodes.iter().any(|h| {
                    !h.neutralised && !h.burst && (h.x - ux).abs() + (h.y - uy).abs() <= 1
                });
                if on_fire_or_pool || adj_live_husk {
                    if let Ok(res) = b.resolve_use_neutralising_spray(i, ux, uy) {
                        if res.pools_cleared + res.fires_quenched > 0 || adj_live_husk {
                            telem.sprays_used += 1;
                        }
                    }
                }
            }
        }

        // Commander: place at most 1 defensive Trip Mine when advancing out of LOS with strict >= 6-square friendly stand-off!
        if skill == SkillTier::Commander
            && !b.underwater
            && b.armed_trip_mines.is_empty()
            && b.units[i].tu >= 36.0
            && visible_enemies_for(b, i).is_empty()
        {
            let (ux, uy) = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
            let candidate = (ux + 7, uy);
            if candidate.0 >= 1
                && candidate.0 < TW - 1
                && candidate.1 >= 1
                && candidate.1 < TH - 1
                && !friendly_near_tile(b, Side::Player, candidate.0, candidate.1, 6.0)
                && b.unit_at(candidate.0, candidate.1).is_none()
            {
                if b.resolve_place_trip_mine(i, candidate.0, candidate.1).is_ok() {
                    telem.trip_mines_placed += 1;
                }
            }
        }

        // 4. Commander Reach (`Take` / `Rout`) against visible high-threat foes.
        if skill == SkillTier::Commander && b.units[i].psi_skill > 0 && b.units[i].tu >= 25.0 {
            let vis = visible_enemies_for(b, i);
            if let Some(&(enemy_idx, _)) = vis.first() {
                let action = if b.units[enemy_idx].psi_strength <= 45 {
                    ReachAction::Take
                } else {
                    ReachAction::Rout
                };
                let rev = b.resolve_reach(data, i, enemy_idx, action);
                if rev.iter().any(|e| matches!(e, ReachEvent::Refused { .. })) {
                    // ignore refused Reach
                }
            }
        }

        if b.phase != Phase::Player || !b.units[i].alive {
            continue;
        }

        // 5. Movement when no enemies are currently in LOS (or Rookie blindly rushing closer!).
        let mut visible = visible_enemies_for(b, i);
        let rookie_rush = skill == SkillTier::Rookie
            && visible.first().map(|&(_, d)| d > 6.5).unwrap_or(true);
        if visible.is_empty() || rookie_rush {
            let nearest_foe = b
                .units
                .iter()
                .enumerate()
                .filter(|(_, u)| u.alive && u.is_player_hostile() && !u.status.buried)
                .map(|(idx, u)| {
                    let d = ((u.x - b.units[i].x).powi(2) + (u.y - b.units[i].y).powi(2)).sqrt();
                    (idx, (u.x.round() as i32, u.y.round() as i32), d)
                })
                .min_by(|a, c| a.2.partial_cmp(&c.2).unwrap_or(std::cmp::Ordering::Equal));

            if let Some((_, goal, _)) = nearest_foe {
                let reserve = match skill {
                    SkillTier::Rookie => 4.0,
                    SkillTier::Regular => b.snap_shot_cost(data, i).unwrap_or(12) as f32,
                    SkillTier::Veteran | SkillTier::Commander => {
                        b.snap_shot_cost(data, i).unwrap_or(14) as f32 + 4.0
                    }
                };
                let move_budget = (b.units[i].tu - reserve).max(0.0);
                let step_cap = match skill {
                    SkillTier::Rookie => 7,
                    SkillTier::Regular => 5,
                    SkillTier::Veteran => 4,
                    SkillTier::Commander => 4,
                };
                if move_budget >= 4.0 {
                    let from = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
                    let path: Vec<(i32, i32)> = b
                        .path_toward(from, goal, move_budget)
                        .into_iter()
                        .take(step_cap)
                        .collect();
                    if !path.is_empty() {
                        let mev = b.resolve_move(data, i, &path);
                        counter.observe_moves(&mev);
                        b.check_end();
                    }
                }
            }
            if b.phase != Phase::Player || !b.units[i].alive {
                continue;
            }
            visible = visible_enemies_for(b, i);
        }

        // 6. Kneel discipline before firing (Veteran & Commander kneel whenever engaging at range; Rookie never kneels).
        if matches!(skill, SkillTier::Veteran | SkillTier::Commander)
            && !visible.is_empty()
            && !b.units[i].kneeling
            && b.units[i].tu >= 22.0
        {
            b.kneel(data, i);
        }

        // 7. Commander safe frag grenade lob on clustered/entrenched enemies (`>= 4.5` sq friendly stand-off).
        if skill == SkillTier::Commander
            && b.units[i].grenades > 0
            && b.units[i].tu >= (b.units[i].max_tu / 4.0).max(1.0) + 12.0
        {
            if let Some(&(ti, _dist)) = visible.iter().find(|&&(_, d)| (5.0..=11.0).contains(&d)) {
                let (tx, ty) = (b.units[ti].x.round() as i32, b.units[ti].y.round() as i32);
                if !friendly_near_tile(b, Side::Player, tx, ty, 4.5) {
                    let tev = b.resolve_throw(data, i, tx, ty, false);
                    for te in &tev {
                        if let crate::tactical::ThrowEvent::Thrown { explosion, .. } = te {
                            counter.observe_explosions(explosion);
                        }
                    }
                    b.check_end();
                    visible = visible_enemies_for(b, i);
                }
            }
        }

        // 8. Primary firearm / melee engagement loop.
        for _ in 0..4 {
            if b.phase != Phase::Player || !b.units[i].alive {
                break;
            }
            if !data.weapons[b.units[i].weapon].infinite && b.units[i].ammo <= 0 {
                if b.units[i].spare > 0 && b.units[i].tu >= 15.0 {
                    let _ = b.resolve_reload(data, i);
                } else {
                    break;
                }
            }
            visible = visible_enemies_for(b, i);
            if visible.is_empty() {
                break;
            }

            // Adjacent close-quarters blade/melee check.
            if let Some(&(adj_idx, adj_dist)) = visible.first() {
                if adj_dist <= 1.65 && b.can_melee_sidearm(data, i) {
                    if let Some(mcost) = b.melee_tu_cost(data, i) {
                        if b.units[i].tu >= mcost as f32 {
                            let sev = b.resolve_melee(data, i, adj_idx);
                            let fired = sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. }));
                            counter.observe_shots(&sev);
                            b.check_end();
                            if fired {
                                continue;
                            }
                        }
                    }
                }
            }

            // Target selection:
            // - Rookie: closest enemy, even if a friendly is near the ray!
            // - Regular: closest unblocked enemy without friendly directly on ray.
            // - Veteran/Commander: focus-fires lowest-HP or exposed-core (`work_turns > 0`) enemy with clear LOF & zero friendly ray risk.
            let chosen_target = match skill {
                SkillTier::Rookie => visible
                    .iter()
                    .copied()
                    .find(|&(ti, _)| !b.shot_odds(data, i, ti, ShotMode::Snap).blocked),
                SkillTier::Regular => visible.iter().copied().find(|&(ti, _)| {
                    let (tx, ty) = (b.units[ti].x.round() as i32, b.units[ti].y.round() as i32);
                    !friend_on_ray(b, i, tx, ty)
                        && !b.shot_odds(data, i, ti, ShotMode::Snap).blocked
                }),
                SkillTier::Veteran | SkillTier::Commander => visible
                    .iter()
                    .copied()
                    .filter(|&(ti, _)| {
                        let (tx, ty) = (b.units[ti].x.round() as i32, b.units[ti].y.round() as i32);
                        let wd = &data.weapons[b.units[i].weapon];
                        let explosive = wd.cat == Cat::Launcher
                            || wd.cat == Cat::Cannon
                            || data.weapon_damage_type(wd) == 2;
                        !friend_on_ray(b, i, tx, ty)
                            && (!explosive || !friendly_near_tile(b, Side::Player, tx, ty, 4.5))
                            && !b.shot_odds(data, i, ti, ShotMode::Snap).blocked
                    })
                    .min_by_key(|&(ti, d)| {
                        let exposed_bonus = if b.units[ti].status.work_turns > 0 { -25 } else { 0 };
                        b.units[ti].hp + exposed_bonus + (d as i32) * 2
                    }),
            };

            let Some((target_idx, dist)) = chosen_target else {
                break;
            };

            let ow_reserve = 0i32;

            let mode = match skill {
                SkillTier::Rookie => {
                    if let Some(c) = mode_tu_cost(data, b, i, ShotMode::Auto) {
                        if dist > 9.0 && b.units[i].tu >= c as f32 {
                            ShotMode::Auto
                        } else if mode_tu_cost(data, b, i, ShotMode::Snap)
                            .map(|sc| b.units[i].tu >= sc as f32)
                            .unwrap_or(false)
                        {
                            ShotMode::Snap
                        } else {
                            break;
                        }
                    } else if mode_tu_cost(data, b, i, ShotMode::Snap)
                        .map(|sc| b.units[i].tu >= sc as f32)
                        .unwrap_or(false)
                    {
                        ShotMode::Snap
                    } else {
                        break;
                    }
                }
                SkillTier::Regular => {
                    if dist <= 6.0
                        && mode_tu_cost(data, b, i, ShotMode::Auto)
                            .map(|c| b.units[i].tu >= c as f32)
                            .unwrap_or(false)
                    {
                        ShotMode::Auto
                    } else if dist >= 12.0
                        && mode_tu_cost(data, b, i, ShotMode::Aimed)
                            .map(|c| b.units[i].tu >= c as f32)
                            .unwrap_or(false)
                    {
                        ShotMode::Aimed
                    } else if mode_tu_cost(data, b, i, ShotMode::Snap)
                        .map(|c| b.units[i].tu >= c as f32)
                        .unwrap_or(false)
                    {
                        ShotMode::Snap
                    } else {
                        break;
                    }
                }
                SkillTier::Veteran | SkillTier::Commander => {
                    let auto_ok = dist <= 7.5
                        && mode_tu_cost(data, b, i, ShotMode::Auto)
                            .map(|c| b.units[i].tu >= (c + ow_reserve) as f32)
                            .unwrap_or(false);
                    let aimed_ok = dist >= 10.5
                        && mode_tu_cost(data, b, i, ShotMode::Aimed)
                            .map(|c| b.units[i].tu >= (c + ow_reserve) as f32)
                            .unwrap_or(false)
                        && b.shot_odds(data, i, target_idx, ShotMode::Snap).percent < 68;
                    let snap_ok = mode_tu_cost(data, b, i, ShotMode::Snap)
                        .map(|c| b.units[i].tu >= (c + ow_reserve) as f32)
                        .unwrap_or(false);
                    if auto_ok {
                        ShotMode::Auto
                    } else if aimed_ok {
                        ShotMode::Aimed
                    } else if snap_ok {
                        ShotMode::Snap
                    } else {
                        break;
                    }
                }
            };

            let sev = b.resolve_shot(data, i, target_idx, mode);
            let fired = sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. }));
            counter.observe_shots(&sev);
            b.check_end();
            if !fired {
                break;
            }
        }

        // 9. End-of-unit posture & symmetric Overwatch (`Rookie` never sets overwatch).
        if b.phase == Phase::Player && b.units[i].alive && skill != SkillTier::Rookie {
            if matches!(skill, SkillTier::Veteran | SkillTier::Commander)
                && !b.units[i].kneeling
                && b.units[i].tu >= 4.0
            {
                let snap_need = b.snap_shot_cost(data, i).unwrap_or(0) as f32;
                if b.units[i].tu >= snap_need + 4.0 {
                    b.kneel(data, i);
                }
            }
            if b.can_overwatch(data, i) {
                b.units[i].overwatch = true;
            }
        }
    }
}

/// Runs `battles` deterministic headless battles for one `SkillTier` with full Slice 1–9 weather/night
/// sight radii (`weather_sight_rules_enabled = true`) and true solar-elevation `is_dark`.
pub fn run_skill_tier_bench(
    data: &GameData,
    battles: usize,
    seed: u64,
    tier_override: Option<u32>,
    underwater: bool,
    max_turns: u32,
    skill: SkillTier,
) -> SkillTierSummary {
    let mut setup_dice = Dice::from_seed(seed ^ 0xB34C_2027_5EED_A11Eu64);
    let mut next_id = 1usize;
    let max_t = max_turns.max(1);

    let mut wins = 0u32;
    let mut losses = 0u32;
    let mut timeouts = 0u32;
    let mut total_turns = 0u32;
    let mut shots_fired = 0u32;
    let mut aimed_hits = 0u32;
    let mut ff_inc = 0u32;
    let mut ow_shots = 0u32;
    let mut hearth_kia = 0u32;
    let mut aliens_killed = 0u32;
    let mut total_rolls = 0usize;
    let mut telem = SkillActionTelemetry::default();

    for idx in 0..battles {
        let battle_number = (idx + 1) as u32;
        let tier = tier_override.unwrap_or(((idx % 6) + 1) as u32).clamp(1, 6);
        let (mut soldiers, spec) =
            build_bench_setup(data, &mut setup_dice, &mut next_id, battle_number, tier, underwater);
        let dark = !underwater
            && is_surface_mission_dark(
                spec.lat,
                spec.lon,
                spec.month as i32 + 1,
                spec.minute_of_day,
            );
        let mut b = Battle::new_headless(
            data,
            seed,
            battle_number,
            &soldiers,
            spec,
            SKILL_FX_SEED ^ (battle_number as u64),
        );
        b.weather_sight_rules_enabled = true;
        b.compute_visibility();

        let mut stim_doses = vec![0u8; b.units.len()];
        let mut counter = RoundEventCounter::default();
        while !matches!(b.phase, Phase::Victory | Phase::Defeat) && b.turn <= max_t {
            step_skill_bot_turn(&mut b, data, skill, dark, &mut stim_doses, &mut counter, &mut telem);
            b.check_end();
            if matches!(b.phase, Phase::Victory | Phase::Defeat) {
                break;
            }
            let aev = b.resolve_turn_start(Side::Alien);
            counter.observe_turn_events(&aev);
            b.check_end();
            if matches!(b.phase, Phase::Victory | Phase::Defeat) {
                break;
            }
            step_alien_ai_with_counter(&mut b, data, &mut counter);
            b.check_end();
            if matches!(b.phase, Phase::Victory | Phase::Defeat) {
                break;
            }
            let _ = b.step_all_civilians_raid_ai();
            if b.has_wild_turn_units() {
                let wev = b.resolve_turn_start(Side::Wild);
                counter.observe_turn_events(&wev);
                b.check_end();
                if matches!(b.phase, Phase::Victory | Phase::Defeat) {
                    break;
                }
                step_wild_ai_with_counter(&mut b, data, &mut counter);
                b.check_end();
                if matches!(b.phase, Phase::Victory | Phase::Defeat) {
                    break;
                }
            }
            if b.turn >= max_t {
                break;
            }
            let pev = b.resolve_turn_start(Side::Player);
            counter.observe_turn_events(&pev);
            b.check_end();
        }

        let outcome = match b.phase {
            Phase::Victory => BenchOutcomeKind::HearthWin,
            Phase::Defeat => BenchOutcomeKind::HearthLoss,
            _ => BenchOutcomeKind::Timeout,
        };
        match outcome {
            BenchOutcomeKind::HearthWin => wins += 1,
            BenchOutcomeKind::HearthLoss => losses += 1,
            BenchOutcomeKind::Timeout => timeouts += 1,
        }
        let post = b.resolve_post_battle_outcome(&mut soldiers);
        total_turns += b.turn;
        shots_fired += b.shots_fired;
        aimed_hits += b.hits;
        ff_inc += b
            .incidents
            .iter()
            .filter(|inc| inc.kind == IncidentKind::FriendlyFire)
            .count() as u32;
        ow_shots += b.reaction_shots;
        hearth_kia += post.kia;
        aliens_killed += post.kills;
        total_rolls += b.dice.log().len();
    }

    let denom = battles.max(1) as f64;
    SkillTierSummary {
        skill,
        battles_run: battles,
        hearth_wins: wins,
        hearth_losses: losses,
        timeouts,
        win_rate_pct: (wins as f64 * 100.0) / denom,
        total_turns,
        mean_turns: total_turns as f64 / denom,
        shots_fired,
        aimed_hits,
        hit_rate_pct: if shots_fired > 0 {
            (aimed_hits as f64 * 100.0) / (shots_fired as f64)
        } else {
            0.0
        },
        friendly_fire_incidents: ff_inc,
        overwatch_reaction_shots: ow_shots,
        hearth_kia,
        aliens_killed,
        sky_flares_launched: telem.sky_flares_launched,
        sprays_used: telem.sprays_used,
        trip_mines_placed: telem.trip_mines_placed,
        stims_used: telem.stims_used,
        radar_scans: telem.radar_scans,
        total_logged_rolls: total_rolls,
    }
}

/// Runs the 4-tier (`Rookie`, `Regular`, `Veteran`, `Commander`) skill calibration matrix on the
/// identical mission & setup seed stream.
pub fn run_skill_calibration_matrix(
    data: &GameData,
    battles: usize,
    seed: u64,
    tier_override: Option<u32>,
    underwater: bool,
    max_turns: u32,
) -> SkillMatrixReport {
    let tiers = ALL_SKILL_TIERS
        .into_iter()
        .map(|sk| run_skill_tier_bench(data, battles, seed, tier_override, underwater, max_turns, sk))
        .collect();
    SkillMatrixReport {
        seed,
        underwater,
        tier: tier_override,
        max_turns: max_turns.max(1),
        battles_per_skill: battles,
        tiers,
    }
}

/// Formats a human-readable summary table for `--bench N --skill <tier|all>`.
pub fn format_skill_matrix_report(r: &SkillMatrixReport) -> String {
    let theatre = if r.underwater {
        "UNDERTOW (UNDERWATER)"
    } else {
        "LANDFALL (SURFACE)"
    };
    let mut out = format!(
        "DEFENDING EARTH — PHASE 9 SKILL-TIER CALIBRATION BENCH\n\
         seed:        {} (0x{:X})\n\
         theatre:     {}\n\
         battles/bot: {} (max {} turns)\n\
         ---------------------------------------------------------------------------------\n\
         SKILL       W-L-T      WIN%   TURNS   HIT%    KIA   OW   FF   FLR/SPR/MIN/STM/RDR\n\
         ---------------------------------------------------------------------------------\n",
        r.seed, r.seed, theatre, r.battles_per_skill, r.max_turns
    );
    for t in &r.tiers {
        out.push_str(&format!(
            "{:<10}  {:>2}-{:<2}-{:<2}  {:>5.1}%  {:>5.1}  {:>5.1}%  {:>4}  {:>3}  {:>3}   {}/{}/{}/{}/{}\n",
            t.skill.label(),
            t.hearth_wins,
            t.hearth_losses,
            t.timeouts,
            t.win_rate_pct,
            t.mean_turns,
            t.hit_rate_pct,
            t.hearth_kia,
            t.overwatch_reaction_shots,
            t.friendly_fire_incidents,
            t.sky_flares_launched,
            t.sprays_used,
            t.trip_mines_placed,
            t.stims_used,
            t.radar_scans,
        ));
    }
    out
}

/// Serializes `SkillMatrixReport` to pretty-printed JSON (`--bench-out`).
pub fn skill_matrix_report_to_json(r: &SkillMatrixReport) -> String {
    let rows: Vec<serde_json::Value> = r
        .tiers
        .iter()
        .map(|t| {
            serde_json::json!({
                "skill": t.skill.as_str(),
                "battles_run": t.battles_run,
                "hearth_wins": t.hearth_wins,
                "hearth_losses": t.hearth_losses,
                "timeouts": t.timeouts,
                "win_rate_pct": (t.win_rate_pct * 100.0).round() / 100.0,
                "total_turns": t.total_turns,
                "mean_turns": (t.mean_turns * 1000.0).round() / 1000.0,
                "shots_fired": t.shots_fired,
                "aimed_hits": t.aimed_hits,
                "hit_rate_pct": (t.hit_rate_pct * 100.0).round() / 100.0,
                "friendly_fire_incidents": t.friendly_fire_incidents,
                "overwatch_reaction_shots": t.overwatch_reaction_shots,
                "hearth_kia": t.hearth_kia,
                "aliens_killed": t.aliens_killed,
                "sky_flares_launched": t.sky_flares_launched,
                "sprays_used": t.sprays_used,
                "trip_mines_placed": t.trip_mines_placed,
                "stims_used": t.stims_used,
                "radar_scans": t.radar_scans,
                "total_logged_rolls": t.total_logged_rolls,
            })
        })
        .collect();
    let doc = serde_json::json!({
        "seed": r.seed,
        "seed_hex": format!("0x{:X}", r.seed),
        "underwater": r.underwater,
        "tier": r.tier,
        "max_turns": r.max_turns,
        "battles_per_skill": r.battles_per_skill,
        "tiers": rows,
    });
    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::DEFAULT_BENCH_MAX_TURNS;

    #[test]
    fn skill_tiers_parse_and_matrix_runs_deterministically_with_ordered_doctrine() {
        assert_eq!(SkillSelection::parse("all"), Some(SkillSelection::All));
        assert_eq!(
            SkillSelection::parse("commander"),
            Some(SkillSelection::Single(SkillTier::Commander))
        );
        assert_eq!(SkillSelection::parse("bogus"), None);

        let data = GameData::load();
        let rep = run_skill_calibration_matrix(&data, 4, 2027, None, false, DEFAULT_BENCH_MAX_TURNS);
        let rep2 = run_skill_calibration_matrix(&data, 4, 2027, None, false, DEFAULT_BENCH_MAX_TURNS);
        assert_eq!(rep, rep2, "skill calibration matrix must be 100% deterministic");
        assert_eq!(rep.tiers.len(), 4);

        let rookie = &rep.tiers[0];
        let regular = &rep.tiers[1];
        let veteran = &rep.tiers[2];
        let commander = &rep.tiers[3];
        assert_eq!(
            rookie.sky_flares_launched
                + rookie.sprays_used
                + rookie.trip_mines_placed
                + rookie.stims_used
                + rookie.radar_scans,
            0,
            "Rookie never uses advanced sensor/ordnance/stim tools"
        );
        assert!(
            commander.hearth_wins >= regular.hearth_wins
                && regular.hearth_wins >= rookie.hearth_wins
                && veteran.hearth_wins >= regular.hearth_wins
                && commander.hearth_kia < rookie.hearth_kia,
            "Skill tiers must show calibrated superiority over Rookie: {:?}",
            rep.tiers
        );

        let txt = format_skill_matrix_report(&rep);
        assert!(txt.contains("PHASE 9 SKILL-TIER CALIBRATION BENCH"));
        let js: serde_json::Value =
            serde_json::from_str(&skill_matrix_report_to_json(&rep)).expect("valid skill json");
        assert_eq!(js["battles_per_skill"].as_u64(), Some(4));
        assert_eq!(js["tiers"].as_array().map(|a| a.len()), Some(4));
    }
}
