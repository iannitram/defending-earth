//! Wave 23 — Package 4b Slice 2 machines (Brooder, Lathe) and Step B 2.0 m multi-square footprints.
//! Pure, window-free, deterministic rules.

/// Brooder (`kind == 5`, the taker) stance/form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrooderForm {
    /// Closed travelling shell; retains full armor.
    Travel,
    /// Unfolded sensor posture; exposes the 0.4 m black cube core.
    Scout,
    /// Unfolded acid/glow spitter posture; exposes the 0.4 m black cube core.
    Spit,
    /// Unfolded corpse-melting posture; exposes the 0.4 m black cube core.
    Melt,
}

/// Armor penalty applied to all facings when a Brooder exposes its 0.4 m black cube core.
pub const BROODER_EXPOSED_ARMOR_PENALTY: i32 = 12;
pub const BROODER_SPIT_TU: i32 = 20;
pub const BROODER_SPIT_RANGE_SQ: i32 = 8;
pub const BROODER_MELT_TU: i32 = 16;
pub const GLOW_POOL_DURATION_TURNS: u8 = 5;
pub const FEAR_GLOW_MORALE_LOSS: i32 = 18;
pub const FEAR_GLOW_RANGE_SQ: i32 = 10;

/// Persistent corrosive glow pool created by a Brooder spit or melted wreck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowPool {
    pub x: i32,
    pub y: i32,
    pub radius_m: f32,
    pub turns_left: u8,
}

/// Returns effective armor across `[front, side, rear, under, top]` for a Brooder form.
pub fn effective_brooder_armor(base: [i32; 5], form: BrooderForm) -> [i32; 5] {
    match form {
        BrooderForm::Travel => base,
        BrooderForm::Scout | BrooderForm::Spit | BrooderForm::Melt => {
            base.map(|v| (v - BROODER_EXPOSED_ARMOR_PENALTY).max(0))
        }
    }
}

/// Resolves a Brooder spit at `(tx, ty)`.
/// Spawns or refreshes a `1.6 m` `GlowPool` and returns `melt_turns = 2`.
pub fn resolve_brooder_spit(pools: &mut Vec<GlowPool>, tx: i32, ty: i32) -> u8 {
    let radius_m = 1.6;
    if let Some(existing) = pools.iter_mut().find(|p| p.x == tx && p.y == ty) {
        existing.radius_m = existing.radius_m.max(radius_m);
        existing.turns_left = GLOW_POOL_DURATION_TURNS;
    } else {
        pools.push(GlowPool {
            x: tx,
            y: ty,
            radius_m,
            turns_left: GLOW_POOL_DURATION_TURNS,
        });
    }
    2
}

/// Resolves a Brooder melting a corpse or wreck at `(cx, cy)` into a `2.4 m` `GlowPool`.
pub fn resolve_brooder_melt_corpse(pools: &mut Vec<GlowPool>, cx: i32, cy: i32) -> GlowPool {
    let pool = GlowPool {
        x: cx,
        y: cy,
        radius_m: 2.4,
        turns_left: GLOW_POOL_DURATION_TURNS,
    };
    if let Some(existing) = pools.iter_mut().find(|p| p.x == cx && p.y == cy) {
        existing.radius_m = existing.radius_m.max(pool.radius_m);
        existing.turns_left = pool.turns_left;
        *existing
    } else {
        pools.push(pool);
        pool
    }
}

/// Decrements remaining duration of all glow pools and removes expired ones.
pub fn tick_glow_pools(pools: &mut Vec<GlowPool>) {
    for p in pools.iter_mut() {
        p.turns_left = p.turns_left.saturating_sub(1);
    }
    pools.retain(|p| p.turns_left > 0);
}

/// Returns `true` if a unit at `unit_xy` can see any active glow pool or melting unit
/// within `FEAR_GLOW_RANGE_SQ` (Euclidean distance check on grid).
pub fn fear_of_glow_triggered(
    unit_xy: (i32, i32),
    pools: &[GlowPool],
    melting_units: &[(i32, i32)],
    mut has_los: impl FnMut(i32, i32, i32, i32) -> bool,
) -> bool {
    let (ux, uy) = unit_xy;
    let max_d2 = FEAR_GLOW_RANGE_SQ * FEAR_GLOW_RANGE_SQ;
    for p in pools {
        let dx = p.x - ux;
        let dy = p.y - uy;
        if p.turns_left > 0 && dx * dx + dy * dy <= max_d2 && has_los(ux, uy, p.x, p.y) {
            return true;
        }
    }
    for &(mx, my) in melting_units {
        let dx = mx - ux;
        let dy = my - uy;
        if dx * dx + dy * dy <= max_d2 && has_los(ux, uy, mx, my) {
            return true;
        }
    }
    false
}

/// Lathe (`kind == 6`, the builder) stance/form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatheForm {
    /// Folded `1x1` travel mode; full armor.
    Travel,
    /// Spread `2x2` repair mode; exposes the 0.5 m sphere core.
    Repair,
    /// Spread `2x2` cover-printing mode; exposes the 0.5 m sphere core.
    MakeCover,
    /// Spread `2x2` Brooder-fabricating mode; exposes the 0.5 m sphere core.
    BuildTaker,
}

pub const LATHE_EXPOSED_ARMOR_PENALTY: i32 = 14;
pub const LATHE_REPAIR_TU: i32 = 18;
pub const LATHE_REPAIR_HP: i32 = 20;
pub const LATHE_MAKE_COVER_TU: i32 = 22;
pub const LATHE_COVER_OBSTACLE_KIND: u8 = 3;
pub const LATHE_COVER_OBSTACLE_HP: i32 = 60;
pub const LATHE_BUILD_TAKER_TURNS: u8 = 3;

/// Returns effective armor across `[front, side, rear, under, top]` for a Lathe form.
pub fn effective_lathe_armor(base: [i32; 5], form: LatheForm) -> [i32; 5] {
    match form {
        LatheForm::Travel => base,
        LatheForm::Repair | LatheForm::MakeCover | LatheForm::BuildTaker => {
            base.map(|v| (v - LATHE_EXPOSED_ARMOR_PENALTY).max(0))
        }
    }
}

/// Advances Lathe Brooder-construction progress toward `LATHE_BUILD_TAKER_TURNS`.
/// Returns `(next_work_turns, spawned_taker)`.
pub fn advance_lathe_build_taker(work_turns: u8) -> (u8, bool) {
    let next = work_turns.saturating_add(1);
    if next >= LATHE_BUILD_TAKER_TURNS {
        (0, true)
    } else {
        (next, false)
    }
}

/// Step B tactical grid square size in meters.
pub const STEP_B_RULE_SQUARE_M: f32 = 2.0;

/// Computes how many `2.0 m` rule squares a missed shot strays off target.
pub fn stray_miss_squares_2m(roll: i32, odds: i32, dist_squares: f32) -> f32 {
    let dev = (roll - odds).max(1);
    let dist_m = (dist_squares * STEP_B_RULE_SQUARE_M).max(1.0);
    ((dev as f32 * (dist_m * 0.5)) / 200.0).clamp(0.45, 2.8) / STEP_B_RULE_SQUARE_M
}

/// Returns `(width_squares, height_squares)` footprint for a unit.
/// Underwater units always stay `(1, 1)`.
pub fn unit_footprint_squares(
    underwater: bool,
    kind: usize,
    gorger_surfaced_or_dead: bool,
    lathe_working: bool,
) -> (u8, u8) {
    if underwater {
        return (1, 1);
    }
    match kind {
        2 => (1, 2), // Lash
        3 => (2, 2), // Maul
        6 if lathe_working => (2, 2),
        7 if gorger_surfaced_or_dead => (1, 5),
        _ => (1, 1),
    }
}

/// Expands an anchor tile and footprint into all in-bounds occupied tiles.
pub fn footprint_tiles(
    anchor_x: i32,
    anchor_y: i32,
    footprint: (u8, u8),
    board_w: i32,
    board_h: i32,
) -> Vec<(i32, i32)> {
    let (fw, fh) = footprint;
    let mut out = Vec::with_capacity((fw as usize) * (fh as usize));
    for dy in 0..(fh as i32) {
        for dx in 0..(fw as i32) {
            let x = anchor_x + dx;
            let y = anchor_y + dy;
            if x >= 0 && y >= 0 && x < board_w && y < board_h {
                out.push((x, y));
            }
        }
    }
    out
}

/// Checks whether the full footprint fits within board bounds and has no blocked tile.
pub fn footprint_fits(
    anchor_x: i32,
    anchor_y: i32,
    footprint: (u8, u8),
    board_w: i32,
    board_h: i32,
    mut tile_blocked: impl FnMut(i32, i32) -> bool,
) -> bool {
    let expected = (footprint.0 as usize) * (footprint.1 as usize);
    let tiles = footprint_tiles(anchor_x, anchor_y, footprint, board_w, board_h);
    if tiles.len() != expected {
        return false;
    }
    tiles.into_iter().all(|(x, y)| !tile_blocked(x, y))
}

/// Deduplicates friendly unit indices along a line of fire using a `u64` bitset.
/// Skips `shooter_idx` and `target_idx`.
pub fn dedup_friendly_cover_units(
    line_tiles: &[(i32, i32)],
    shooter_idx: usize,
    target_idx: usize,
    unit_at: impl Fn(i32, i32) -> Option<(usize, bool)>,
) -> Vec<usize> {
    let mut seen_mask: u64 = 0;
    let mut out = Vec::new();
    for &(x, y) in line_tiles {
        if let Some((idx, is_friendly)) = unit_at(x, y) {
            if !is_friendly || idx == shooter_idx || idx == target_idx {
                continue;
            }
            if idx < 64 {
                let bit = 1u64 << idx;
                if seen_mask & bit != 0 {
                    continue;
                }
                seen_mask |= bit;
            } else if out.contains(&idx) {
                continue;
            }
            out.push(idx);
        }
    }
    out
}

/// Minimum Euclidean distance from `blast_xy` to any square occupied by a unit.
/// Ensures multi-square units take one blast hit at their closest tile.
pub fn min_explosion_distance_to_unit(blast_xy: (f32, f32), unit_tiles: &[(i32, i32)]) -> f32 {
    if unit_tiles.is_empty() {
        return f32::INFINITY;
    }
    let (bx, by) = blast_xy;
    unit_tiles
        .iter()
        .map(|&(tx, ty)| {
            let dx = bx - tx as f32;
            let dy = by - ty as f32;
            (dx * dx + dy * dy).sqrt()
        })
        .fold(f32::INFINITY, f32::min)
}

/// Returns the maximum fire intensity across all squares occupied by a unit,
/// ensuring at most one burn tick per turn.
pub fn hottest_fire_under_unit(unit_tiles: &[(i32, i32)], fire_at: impl Fn(i32, i32) -> u8) -> u8 {
    unit_tiles
        .iter()
        .map(|&(tx, ty)| fire_at(tx, ty))
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brooder_travel_keeps_full_armor() {
        let base = [30, 26, 22, 18, 24];
        assert_eq!(effective_brooder_armor(base, BrooderForm::Travel), base);
    }

    #[test]
    fn brooder_working_forms_expose_core() {
        let base = [30, 20, 10, 8, 24];
        let expected = [18, 8, 0, 0, 12];
        assert_eq!(effective_brooder_armor(base, BrooderForm::Scout), expected);
        assert_eq!(effective_brooder_armor(base, BrooderForm::Spit), expected);
        assert_eq!(effective_brooder_armor(base, BrooderForm::Melt), expected);
    }

    #[test]
    fn brooder_spit_spawns_and_refreshes_pool() {
        let mut pools = Vec::new();
        let melt_turns = resolve_brooder_spit(&mut pools, 5, 6);
        assert_eq!(melt_turns, 2);
        assert_eq!(pools.len(), 1);
        assert!((pools[0].radius_m - 1.6).abs() < 1e-4);
        assert_eq!(pools[0].turns_left, GLOW_POOL_DURATION_TURNS);

        pools[0].turns_left = 1;
        resolve_brooder_spit(&mut pools, 5, 6);
        assert_eq!(pools.len(), 1);
        assert_eq!(pools[0].turns_left, GLOW_POOL_DURATION_TURNS);
    }

    #[test]
    fn brooder_melt_corpse_creates_larger_pool() {
        let mut pools = Vec::new();
        let created = resolve_brooder_melt_corpse(&mut pools, 3, 4);
        assert!((created.radius_m - 2.4).abs() < 1e-4);
        assert_eq!(pools.len(), 1);
        assert_eq!(pools[0], created);
    }

    #[test]
    fn tick_glow_pools_expires_after_duration() {
        let mut pools = Vec::new();
        resolve_brooder_spit(&mut pools, 1, 1);
        for _ in 0..(GLOW_POOL_DURATION_TURNS - 1) {
            tick_glow_pools(&mut pools);
            assert_eq!(pools.len(), 1);
        }
        tick_glow_pools(&mut pools);
        assert!(pools.is_empty());
    }

    #[test]
    fn fear_of_glow_respects_range_and_los() {
        let pool = GlowPool {
            x: 8,
            y: 8,
            radius_m: 1.6,
            turns_left: 3,
        };
        assert!(fear_of_glow_triggered((4, 5), &[pool], &[], |_, _, _, _| true));
        assert!(!fear_of_glow_triggered((4, 5), &[pool], &[], |_, _, _, _| false));
        assert!(!fear_of_glow_triggered((20, 20), &[pool], &[], |_, _, _, _| true));
        assert!(fear_of_glow_triggered((2, 2), &[], &[(4, 4)], |_, _, _, _| true));
    }

    #[test]
    fn lathe_armor_and_build_taker_cycle() {
        let base = [36, 32, 28, 20, 30];
        assert_eq!(effective_lathe_armor(base, LatheForm::Travel), base);
        let exposed = [22, 18, 14, 6, 16];
        assert_eq!(effective_lathe_armor(base, LatheForm::Repair), exposed);
        assert_eq!(effective_lathe_armor(base, LatheForm::MakeCover), exposed);
        assert_eq!(effective_lathe_armor(base, LatheForm::BuildTaker), exposed);

        assert_eq!(advance_lathe_build_taker(0), (1, false));
        assert_eq!(advance_lathe_build_taker(1), (2, false));
        assert_eq!(advance_lathe_build_taker(2), (0, true));
    }

    #[test]
    fn stray_miss_uses_2m_square_scale() {
        let near = stray_miss_squares_2m(50, 45, 2.0);
        let far = stray_miss_squares_2m(95, 20, 10.0);
        assert!(near >= 0.22);
        assert!(far > near);
    }

    #[test]
    fn unit_footprints_match_species_and_environment() {
        assert_eq!(unit_footprint_squares(true, 3, true, true), (1, 1));
        assert_eq!(unit_footprint_squares(false, 2, false, false), (1, 2));
        assert_eq!(unit_footprint_squares(false, 3, false, false), (2, 2));
        assert_eq!(unit_footprint_squares(false, 6, false, false), (1, 1));
        assert_eq!(unit_footprint_squares(false, 6, false, true), (2, 2));
        assert_eq!(unit_footprint_squares(false, 7, false, false), (1, 1));
        assert_eq!(unit_footprint_squares(false, 7, true, false), (1, 5));
        assert_eq!(unit_footprint_squares(false, 0, false, false), (1, 1));
    }

    #[test]
    fn footprint_tiles_and_fits_validate_bounds_and_blocks() {
        let tiles = footprint_tiles(5, 5, (2, 2), 10, 10);
        assert_eq!(tiles, vec![(5, 5), (6, 5), (5, 6), (6, 6)]);
        assert!(footprint_fits(5, 5, (2, 2), 10, 10, |_, _| false));
        assert!(!footprint_fits(9, 9, (2, 2), 10, 10, |_, _| false));
        assert!(!footprint_fits(5, 5, (2, 2), 10, 10, |x, y| x == 6 && y == 6));
    }

    #[test]
    fn dedup_friendly_cover_counts_multi_tile_unit_once() {
        let line = vec![(1, 1), (2, 1), (3, 1), (4, 1), (5, 1)];
        let cover = dedup_friendly_cover_units(&line, 0, 9, |x, _| match x {
            1 => Some((0, true)),
            2 | 3 => Some((2, true)),
            4 => Some((5, false)),
            5 => Some((9, false)),
            _ => None,
        });
        assert_eq!(cover, vec![2]);
    }

    #[test]
    fn explosion_distance_and_fire_dedup_multi_square_unit() {
        let maul = vec![(4, 4), (5, 4), (4, 5), (5, 5)];
        let d = min_explosion_distance_to_unit((3.0, 4.0), &maul);
        assert!((d - 1.0).abs() < 1e-4);

        let hottest = hottest_fire_under_unit(&maul, |x, y| {
            if x == 5 && y == 5 {
                4
            } else if x == 4 && y == 4 {
                1
            } else {
                0
            }
        });
        assert_eq!(hottest, 4);
    }
}
