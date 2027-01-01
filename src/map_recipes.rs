//! Wave 25b — Modular 2.0 m place recipes, clutter grammar, and live `breakable::OnBreak` transitions.

use crate::breakable::{breakable_state_for_hp, prop_break_spec, BreakableState, OnBreak};

pub const GRID_SQUARE_M: f32 = 2.0;
pub const LAMP_SPACING_SQ: i32 = 5;
pub const MB_MAX: usize = 60_000;
pub const EVAC_BAY_MIN_X: i32 = 1;
pub const EVAC_BAY_MAX_X: i32 = 9;
pub const EVAC_BAY_MIN_Y: i32 = 10;
pub const EVAC_BAY_MAX_Y: i32 = 15;

pub const OBS_LOW_WALL: u8 = 1;
pub const OBS_TREE: u8 = 2;
pub const OBS_CANOPY_POST: u8 = 3;
pub const OBS_WINDOW_WALL: u8 = 4;
pub const OBS_VOLATILE_PUMP: u8 = 5;
pub const OBS_CRATE: u8 = 6;
pub const OBS_LAMP: u8 = 8;
pub const OBS_GENERATOR: u8 = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceRecipeKind {
    RoadsideFuelStation,
    Farmstead,
    ResearchOutpost,
    TownCrossroads,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecipePlacement {
    pub dx: i32,
    pub dy: i32,
    pub obstacle_kind: u8,
    pub hp: i32,
    pub is_doorway: bool,
    pub label: &'static str,
}

#[derive(Clone, Debug)]
pub struct PlaceRecipe {
    pub kind: PlaceRecipeKind,
    pub width_sq: i32,
    pub depth_sq: i32,
    pub placements: Vec<RecipePlacement>,
}

fn p(dx: i32, dy: i32, obs: u8, hp: i32, door: bool, label: &'static str) -> RecipePlacement {
    RecipePlacement {
        dx,
        dy,
        obstacle_kind: obs,
        hp,
        is_doorway: door,
        label,
    }
}

pub fn build_recipe(kind: PlaceRecipeKind) -> PlaceRecipe {
    let mut ps = Vec::new();
    match kind {
        PlaceRecipeKind::RoadsideFuelStation => {
            for dx in 0..=2 {
                for dy in 0..=3 {
                    if !(dx == 0 || dx == 2 || dy == 0 || dy == 3) {
                        continue;
                    }
                    if dx == 1 && dy == 3 {
                        ps.push(p(dx, dy, 0, 0, true, "shop_door"));
                    } else {
                        ps.push(p(dx, dy, OBS_WINDOW_WALL, 80, false, "shop_wall"));
                    }
                }
            }
            for (dx, dy) in [(4, 1), (4, 6), (7, 1), (7, 6)] {
                ps.push(p(dx, dy, OBS_CANOPY_POST, 60, false, "canopy_post"));
            }
            for (dx, dy) in [(5, 2), (5, 4), (6, 3)] {
                ps.push(p(dx, dy, OBS_VOLATILE_PUMP, 35, false, "fuel_pump"));
            }
            for dx in 4..=7 {
                ps.push(p(dx, 8, OBS_LOW_WALL, 50, false, "forecourt_wall"));
            }
            ps.push(p(9, 1, OBS_CRATE, 45, false, "road_sign"));
            for lx in [0, 5, 10] {
                ps.push(p(lx, 9, OBS_LAMP, 30, false, "road_lamp"));
            }
            PlaceRecipe {
                kind,
                width_sq: 12,
                depth_sq: 10,
                placements: ps,
            }
        }
        PlaceRecipeKind::Farmstead => {
            for dx in 0..=3 {
                for dy in 0..=4 {
                    if !(dx == 0 || dx == 3 || dy == 0 || dy == 4) {
                        continue;
                    }
                    if dy == 4 && (dx == 1 || dx == 2) {
                        ps.push(p(dx, dy, 0, 0, true, "barn_door"));
                    } else {
                        ps.push(p(dx, dy, OBS_WINDOW_WALL, 80, false, "barn_wall"));
                    }
                }
            }
            for dx in 5..=9 {
                ps.push(p(dx, 2, OBS_LOW_WALL, 50, false, "paddock"));
            }
            for dy in 3..=6 {
                ps.push(p(9, dy, OBS_LOW_WALL, 50, false, "paddock"));
            }
            for (dx, dy) in [(4, 1), (5, 5), (6, 5)] {
                ps.push(p(dx, dy, OBS_CRATE, 45, false, "crate"));
            }
            for (dx, dy) in [(1, 8), (8, 8)] {
                ps.push(p(dx, dy, OBS_TREE, 40, false, "tree"));
            }
            PlaceRecipe {
                kind,
                width_sq: 10,
                depth_sq: 9,
                placements: ps,
            }
        }
        PlaceRecipeKind::ResearchOutpost => {
            for dx in 0..=3 {
                for dy in 0..=3 {
                    if !(dx == 0 || dx == 3 || dy == 0 || dy == 3) {
                        continue;
                    }
                    if dx == 3 && dy == 2 {
                        ps.push(p(dx, dy, 0, 0, true, "lab_door"));
                    } else {
                        ps.push(p(dx, dy, OBS_WINDOW_WALL, 80, false, "lab_wall"));
                    }
                }
            }
            ps.push(p(6, 2, OBS_GENERATOR, 120, false, "generator_core"));
            for (dx, dy) in [(0, 6), (1, 6), (2, 6), (5, 6), (6, 6), (7, 6)] {
                ps.push(p(dx, dy, OBS_LOW_WALL, 50, false, "barrier"));
            }
            ps.push(p(8, 1, OBS_LAMP, 35, false, "sensor_mast"));
            PlaceRecipe {
                kind,
                width_sq: 9,
                depth_sq: 7,
                placements: ps,
            }
        }
        PlaceRecipeKind::TownCrossroads => {
            for sx in [0_i32, 7_i32] {
                for dx in 0..=3 {
                    for dy in 0..=2 {
                        if !(dx == 0 || dx == 3 || dy == 0 || dy == 2) {
                            continue;
                        }
                        if dx == 1 && dy == 2 {
                            ps.push(p(sx + dx, dy, 0, 0, true, "shop_door"));
                        } else {
                            ps.push(p(sx + dx, dy, OBS_WINDOW_WALL, 80, false, "shop_wall"));
                        }
                    }
                }
            }
            for lx in [0, 5, 10] {
                ps.push(p(lx, 5, OBS_LAMP, 30, false, "street_lamp"));
            }
            for (dx, dy) in [(4, 3), (5, 3), (4, 7), (6, 7)] {
                ps.push(p(dx, dy, OBS_LOW_WALL, 50, false, "planter"));
            }
            PlaceRecipe {
                kind,
                width_sq: 11,
                depth_sq: 8,
                placements: ps,
            }
        }
    }
}

pub fn select_recipe_for_biome(biome: u8, seed: u64) -> PlaceRecipeKind {
    let pick = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(biome);
    match biome {
        0 => {
            if pick.is_multiple_of(2) {
                PlaceRecipeKind::RoadsideFuelStation
            } else {
                PlaceRecipeKind::TownCrossroads
            }
        }
        1 => PlaceRecipeKind::Farmstead,
        5 | 9 => PlaceRecipeKind::ResearchOutpost,
        _ => match pick % 4 {
            0 => PlaceRecipeKind::RoadsideFuelStation,
            1 => PlaceRecipeKind::Farmstead,
            2 => PlaceRecipeKind::ResearchOutpost,
            _ => PlaceRecipeKind::TownCrossroads,
        },
    }
}

pub fn stamp_recipe_placements(
    kind: PlaceRecipeKind,
    ox: i32,
    oy: i32,
    bw: i32,
    bh: i32,
) -> Vec<(i32, i32, u8, i32)> {
    build_recipe(kind)
        .placements
        .into_iter()
        .filter_map(|it| {
            if it.is_doorway || it.obstacle_kind == 0 {
                return None;
            }
            let (x, y) = (ox + it.dx, oy + it.dy);
            if x < 0 || y < 0 || x >= bw || y >= bh {
                return None;
            }
            if (EVAC_BAY_MIN_X..=EVAC_BAY_MAX_X).contains(&x)
                && (EVAC_BAY_MIN_Y..=EVAC_BAY_MAX_Y).contains(&y)
            {
                return None;
            }
            Some((x, y, it.obstacle_kind, it.hp))
        })
        .collect()
}

pub fn estimate_town_batch_vertices(copies: usize, kind: PlaceRecipeKind) -> usize {
    let solid = build_recipe(kind)
        .placements
        .iter()
        .filter(|it| !it.is_doorway && it.obstacle_kind != 0)
        .count();
    copies.saturating_mul(solid).saturating_mul(128)
}

pub fn resolve_obstacle_damage_step(
    obstacle_kind: u8,
    prev_hp: i32,
    damage: i32,
) -> (i32, u8, BreakableState, Option<OnBreak>) {
    if prev_hp <= 0 {
        return (0, 0, BreakableState::Destroyed, None);
    }
    let spec = prop_break_spec(obstacle_kind);
    let eff = if damage > 0 {
        (damage - spec.armor).max(0)
    } else {
        0
    };
    let new_hp = (prev_hp - eff).max(0);
    let st = breakable_state_for_hp(obstacle_kind, new_hp);
    if new_hp > 0 {
        return (new_hp, obstacle_kind, st, None);
    }
    let trigger = Some(spec.on_break);
    if spec.wreck_provides_light_cover && !matches!(spec.on_break, OnBreak::Explode { .. }) {
        (18, OBS_LOW_WALL, BreakableState::Destroyed, trigger)
    } else {
        (0, 0, BreakableState::Destroyed, trigger)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuel_station_spec() {
        let r = build_recipe(PlaceRecipeKind::RoadsideFuelStation);
        assert!((2..=4).contains(
            &r.placements
                .iter()
                .filter(|x| x.obstacle_kind == OBS_VOLATILE_PUMP)
                .count()
        ));
        assert_eq!(
            r.placements
                .iter()
                .filter(|x| x.obstacle_kind == OBS_CANOPY_POST)
                .count(),
            4
        );
        assert_eq!(r.placements.iter().filter(|x| x.is_doorway).count(), 1);
    }

    #[test]
    fn crossroads_lamp_spacing() {
        let xs: Vec<i32> = build_recipe(PlaceRecipeKind::TownCrossroads)
            .placements
            .iter()
            .filter(|x| x.obstacle_kind == OBS_LAMP)
            .map(|x| x.dx)
            .collect();
        for w in xs.windows(2) {
            assert_eq!(w[1] - w[0], LAMP_SPACING_SQ);
        }
    }

    #[test]
    fn stamp_excludes_evac_bay() {
        for (x, y, obs, _) in
            stamp_recipe_placements(PlaceRecipeKind::RoadsideFuelStation, 2, 10, 20, 20)
        {
            assert_ne!(obs, 0);
            assert!(
                !((EVAC_BAY_MIN_X..=EVAC_BAY_MAX_X).contains(&x)
                    && (EVAC_BAY_MIN_Y..=EVAC_BAY_MAX_Y).contains(&y))
            );
        }
    }

    #[test]
    fn batch_budget_under_mb_max() {
        for k in [
            PlaceRecipeKind::RoadsideFuelStation,
            PlaceRecipeKind::Farmstead,
            PlaceRecipeKind::ResearchOutpost,
            PlaceRecipeKind::TownCrossroads,
        ] {
            assert!(estimate_town_batch_vertices(7, k) < MB_MAX);
        }
    }

    #[test]
    fn damage_fires_on_break_once() {
        let (hp, obs, _, b1) = resolve_obstacle_damage_step(OBS_VOLATILE_PUMP, 35, 10);
        assert!(hp > 0 && obs == OBS_VOLATILE_PUMP && b1.is_none());
        let (hp2, obs2, st2, b2) = resolve_obstacle_damage_step(OBS_VOLATILE_PUMP, hp, 999);
        assert_eq!((hp2, obs2, st2), (0, 0, BreakableState::Destroyed));
        assert!(matches!(b2, Some(OnBreak::Explode { .. })));
        assert!(resolve_obstacle_damage_step(OBS_VOLATILE_PUMP, 0, 50).3.is_none());
    }

    #[test]
    fn biome_selection_deterministic() {
        assert_eq!(select_recipe_for_biome(1, 9), PlaceRecipeKind::Farmstead);
        assert_eq!(select_recipe_for_biome(0, 7), select_recipe_for_biome(0, 7));
    }

    #[test]
    fn outpost_has_generator() {
        assert!(build_recipe(PlaceRecipeKind::ResearchOutpost)
            .placements
            .iter()
            .any(|x| x.obstacle_kind == OBS_GENERATOR));
    }

    #[test]
    fn farmstead_has_door_and_trees() {
        let r = build_recipe(PlaceRecipeKind::Farmstead);
        assert!(
            r.placements.iter().any(|x| x.is_doorway)
                && r.placements.iter().any(|x| x.obstacle_kind == OBS_TREE)
        );
    }
}
