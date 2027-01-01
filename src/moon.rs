//! Wave 30 (`Package 8`): Lunar Far-Side Finale — crater/ridge heightmap with 4 destructible
//! Seed core pylons, `LUNAR_CLIMB_TU_COST = 2`, no-pass-mark freed-Tender scaling curve,
//! once-per-turn 2-turn core Tender override vote, and `"There are many."` ending copy.

use crate::data::Rng;
use crate::refugees::Species;

pub const LUNAR_MAP_SIZE: usize = 26;
pub const LUNAR_CLIMB_TU_COST: i32 = 2;
pub const SEED_CORE_TILE: (i32, i32) = (13, 13);
pub const SEED_VOTE_RADIUS_SQ: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LunarForceSpec {
    pub living_freed_tenders: usize,
    pub enemy_count: usize,
    pub enemy_tier: u32,
    pub pylon_shield_armor_bonus: i32,
    pub reach_jam_penalty: i32,
}

pub fn lunar_seed_force_for_tenders(living_freed_tenders: usize) -> LunarForceSpec {
    let (enemy_count, enemy_tier, pylon_shield_armor_bonus, reach_jam_penalty) =
        match living_freed_tenders {
            0 => (16, 6, 24, 25),
            1 => (14, 6, 16, 18),
            2 => (12, 5, 10, 12),
            3 => (10, 5, 5, 6),
            4 => (8, 4, 2, 2),
            _ => (7, 4, 0, 0),
        };
    LunarForceSpec {
        living_freed_tenders,
        enemy_count,
        enemy_tier,
        pylon_shield_armor_bonus,
        reach_jam_penalty,
    }
}

#[derive(Clone, Debug)]
pub struct LunarMapData {
    pub heights: [[f32; LUNAR_MAP_SIZE]; LUNAR_MAP_SIZE],
    pub obstacles: [[u8; LUNAR_MAP_SIZE]; LUNAR_MAP_SIZE],
    pub core_pylons: Vec<(i32, i32)>,
    pub dark_side_lighting: bool,
}

pub fn generate_lunar_farside_map(seed: u64) -> LunarMapData {
    let mut rng = Rng::new(seed);
    let mut heights = [[0.0_f32; LUNAR_MAP_SIZE]; LUNAR_MAP_SIZE];
    let mut obstacles = [[0_u8; LUNAR_MAP_SIZE]; LUNAR_MAP_SIZE];
    let steps = [0.0_f32, 0.62, 1.24, 1.86, 2.48];
    for (y, row) in heights.iter_mut().enumerate() {
        for (x, h) in row.iter_mut().enumerate() {
            let d = ((x as f32 - 13.0).powi(2) + (y as f32 - 13.0).powi(2)).sqrt();
            *h = steps[if d < 4.5 {
                0
            } else if d < 7.5 {
                1
            } else if d < 10.5 {
                2
            } else if d < 13.0 {
                3
            } else {
                4
            }];
            if d > 4.5 && d < 12.5 && rng.chance(9) {
                obstacles[y][x] = 1;
            }
        }
    }
    let core_pylons = vec![(10, 13), (16, 13), (13, 10), (13, 16)];
    for &(px, py) in &core_pylons {
        obstacles[py as usize][px as usize] = 13;
    }
    LunarMapData {
        heights,
        obstacles,
        core_pylons,
        dark_side_lighting: true,
    }
}

/// Evaluates once-per-turn lunar core vote progress (`active_pylons <= 1`).
/// - When any living freed `Species::Tender` is deployed on the squad, at least one living freed
///   `Tender` must stand within `SEED_VOTE_RADIUS_SQ` (`3` squares) of `(13, 13)`.
/// - When `0` living freed Tenders remain (`no-pass-mark` rule), any living squad unit at the core
///   may hold the 2-turn manual override once `<= 1` pylon remains.
pub fn check_lunar_vote_completion(
    squad: &[(i32, i32, Species, bool)],
    active_pylons: usize,
    current_turns_at_core: u8,
) -> (u8, bool) {
    if active_pylons > 1 {
        return (0, false);
    }
    let any_living_tender = squad
        .iter()
        .any(|&(_, _, sp, alive)| alive && sp == Species::Tender);
    let max_d2 = SEED_VOTE_RADIUS_SQ * SEED_VOTE_RADIUS_SQ;
    let at_core = squad.iter().any(|&(x, y, sp, alive)| {
        alive
            && (!any_living_tender || sp == Species::Tender)
            && (x - SEED_CORE_TILE.0).pow(2) + (y - SEED_CORE_TILE.1).pow(2) <= max_d2
    });
    if !at_core {
        return (0, false);
    }
    let next = current_turns_at_core.saturating_add(1);
    (next, next >= 2)
}

pub struct LunarEndingCopy {
    pub title: &'static str,
    pub summary: &'static str,
    pub last_words: &'static str,
}

pub fn lunar_victory_copy() -> LunarEndingCopy {
    LunarEndingCopy {
        title: "THE MOON IS SILENT",
        summary: "The freed Tenders gathered at the Seed's core, voted, and merged into a maker no one had seen before. The Registrar was overruled, not killed.",
        last_words: "There are many.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lunar_curve_map_and_vote_rules() {
        assert_eq!(lunar_seed_force_for_tenders(0).enemy_count, 16);
        assert_eq!(lunar_seed_force_for_tenders(5).reach_jam_penalty, 0);
        let m = generate_lunar_farside_map(7);
        assert_eq!(m.core_pylons.len(), 4);
        assert!(m.dark_side_lighting && m.obstacles[13][10] == 13);
        assert_eq!(m.heights[13][13], 0.0);

        // When a living Tender is deployed, a Human at core does NOT advance the Tender vote.
        let mixed = [(13, 13, Species::Human, true), (2, 2, Species::Tender, true)];
        assert_eq!(check_lunar_vote_completion(&mixed, 1, 0), (0, false));
        // Tender at core advances and wins on turn 2.
        let tender_core = [(13, 12, Species::Tender, true)];
        assert_eq!(check_lunar_vote_completion(&tender_core, 2, 0), (0, false));
        assert_eq!(check_lunar_vote_completion(&tender_core, 1, 0), (1, false));
        assert_eq!(check_lunar_vote_completion(&tender_core, 1, 1), (2, true));
        // No-pass-mark: 0 living Tenders allows human manual core override after pylons fall.
        let human_only = [(13, 13, Species::Human, true)];
        assert_eq!(check_lunar_vote_completion(&human_only, 0, 1), (2, true));
        assert_eq!(lunar_victory_copy().last_words, "There are many.");
        assert_eq!(LUNAR_CLIMB_TU_COST, 2);
    }
}
