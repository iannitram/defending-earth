//! Pure, window-free 3-state breakable prop specifications and 2.0 m grid helpers.
//!
//! Covers `Intact -> Damaged -> Destroyed` state transitions, deterministic `OnBreak`
//! triggers (firing at most once on entry into `Destroyed`), and tactical square
//! footprint validation without requiring any GL context.

pub const GRID_SQUARE_M: f32 = 2.0;
pub const ELEVATION_STEP_M: f32 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakableState {
    Intact,
    Damaged,
    Destroyed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnBreak {
    None,
    Burn { fire_intensity: u8 },
    Explode { power: i32, heat: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebrisKind {
    Masonry,
    Wood,
    Metal,
    Glass,
    Crystal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropBreakSpec {
    pub obstacle_kind: u8,
    pub name: &'static str,
    pub max_hp: i32,
    pub damaged_threshold_hp: i32,
    pub armor: i32,
    pub flammability: u8,
    pub breakable_by_shots: bool,
    pub blocks_los_intact: bool,
    pub blocks_los_damaged: bool,
    pub wreck_provides_light_cover: bool,
    pub debris: DebrisKind,
    pub on_break: OnBreak,
    pub footprint_m: (f32, f32, f32),
}

/// Returns the canonical breakable specification for a tactical obstacle kind.
pub fn prop_break_spec(obstacle_kind: u8) -> PropBreakSpec {
    match obstacle_kind {
        1 => PropBreakSpec {
            obstacle_kind: 1,
            name: "Rock / Boulder",
            max_hp: 50,
            damaged_threshold_hp: 25,
            armor: 8,
            flammability: 0,
            breakable_by_shots: true,
            blocks_los_intact: false,
            blocks_los_damaged: false,
            wreck_provides_light_cover: true,
            debris: DebrisKind::Masonry,
            on_break: OnBreak::None,
            footprint_m: (1.8, 1.4, 1.8),
        },
        2 => PropBreakSpec {
            obstacle_kind: 2,
            name: "Tree",
            max_hp: 40,
            damaged_threshold_hp: 20,
            armor: 2,
            flammability: 7,
            breakable_by_shots: true,
            blocks_los_intact: true,
            blocks_los_damaged: false,
            wreck_provides_light_cover: true,
            debris: DebrisKind::Wood,
            on_break: OnBreak::Burn { fire_intensity: 4 },
            footprint_m: (1.6, 3.6, 1.6),
        },
        3 => PropBreakSpec {
            obstacle_kind: 3,
            name: "Low Wall / Stone Block",
            max_hp: 60,
            damaged_threshold_hp: 30,
            armor: 10,
            flammability: 0,
            breakable_by_shots: true,
            blocks_los_intact: false,
            blocks_los_damaged: false,
            wreck_provides_light_cover: true,
            debris: DebrisKind::Masonry,
            on_break: OnBreak::None,
            footprint_m: (1.95, 1.1, 0.9),
        },
        4 => PropBreakSpec {
            obstacle_kind: 4,
            name: "High Wall w/ Windows",
            max_hp: 80,
            damaged_threshold_hp: 40,
            armor: 12,
            flammability: 0,
            breakable_by_shots: true,
            blocks_los_intact: true,
            blocks_los_damaged: false,
            wreck_provides_light_cover: true,
            debris: DebrisKind::Masonry,
            on_break: OnBreak::None,
            footprint_m: (2.0, 2.8, 0.6),
        },
        5 => PropBreakSpec {
            obstacle_kind: 5,
            name: "Fuel Pump / Volatile Drum",
            max_hp: 35,
            damaged_threshold_hp: 17,
            armor: 4,
            flammability: 10,
            breakable_by_shots: true,
            blocks_los_intact: false,
            blocks_los_damaged: false,
            wreck_provides_light_cover: false,
            debris: DebrisKind::Metal,
            on_break: OnBreak::Explode {
                power: 64,
                heat: true,
            },
            footprint_m: (1.2, 1.5, 1.2),
        },
        6 => PropBreakSpec {
            obstacle_kind: 6,
            name: "Roadside Canopy / Crate",
            max_hp: 45,
            damaged_threshold_hp: 22,
            armor: 3,
            flammability: 8,
            breakable_by_shots: true,
            blocks_los_intact: true,
            blocks_los_damaged: false,
            wreck_provides_light_cover: true,
            debris: DebrisKind::Wood,
            on_break: OnBreak::Burn { fire_intensity: 6 },
            footprint_m: (1.9, 1.6, 1.9),
        },
        10 => PropBreakSpec {
            obstacle_kind: 10,
            name: "HEARTH Craft Hull",
            max_hp: 300,
            damaged_threshold_hp: 150,
            armor: 30,
            flammability: 0,
            breakable_by_shots: false,
            blocks_los_intact: true,
            blocks_los_damaged: true,
            wreck_provides_light_cover: true,
            debris: DebrisKind::Metal,
            on_break: OnBreak::None,
            footprint_m: (2.0, 2.4, 2.0),
        },
        12 => PropBreakSpec {
            obstacle_kind: 12,
            name: "Enemy Hull",
            max_hp: 400,
            damaged_threshold_hp: 200,
            armor: 35,
            flammability: 0,
            breakable_by_shots: false,
            blocks_los_intact: true,
            blocks_los_damaged: true,
            wreck_provides_light_cover: true,
            debris: DebrisKind::Metal,
            on_break: OnBreak::Explode {
                power: 48,
                heat: true,
            },
            footprint_m: (2.0, 2.6, 2.0),
        },
        13 => PropBreakSpec {
            obstacle_kind: 13,
            name: "Enemy Power Plant",
            max_hp: 500,
            damaged_threshold_hp: 250,
            armor: 25,
            flammability: 2,
            breakable_by_shots: true,
            blocks_los_intact: true,
            blocks_los_damaged: true,
            wreck_provides_light_cover: true,
            debris: DebrisKind::Metal,
            on_break: OnBreak::Explode {
                power: 80,
                heat: true,
            },
            footprint_m: (2.0, 3.0, 2.0),
        },
        other => PropBreakSpec {
            obstacle_kind: other,
            name: "Crystal",
            max_hp: 30,
            damaged_threshold_hp: 15,
            armor: 2,
            flammability: 0,
            breakable_by_shots: true,
            blocks_los_intact: false,
            blocks_los_damaged: false,
            wreck_provides_light_cover: false,
            debris: DebrisKind::Crystal,
            on_break: OnBreak::None,
            footprint_m: (1.2, 1.8, 1.2),
        },
    }
}

/// Maps current hit points to the canonical 3-state breakable state.
pub fn breakable_state_for_hp(obstacle_kind: u8, current_hp: i32) -> BreakableState {
    if current_hp <= 0 {
        return BreakableState::Destroyed;
    }
    let spec = prop_break_spec(obstacle_kind);
    if current_hp <= spec.damaged_threshold_hp {
        BreakableState::Damaged
    } else {
        BreakableState::Intact
    }
}

/// Resolves visual breakable state from `Tile.obstacle_hp` (treating `0` uninitialized tile HP as `Intact`
/// when `obstacle != 0` so unhurt map tiles render intact, while positive damaged HP <= threshold renders `Damaged`).
pub fn visual_breakable_state(obstacle_kind: u8, tile_obstacle_hp: i32) -> BreakableState {
    if obstacle_kind == 0 {
        return BreakableState::Destroyed;
    }
    if tile_obstacle_hp <= 0 {
        return BreakableState::Intact;
    }
    breakable_state_for_hp(obstacle_kind, tile_obstacle_hp)
}

/// Advances a breakable prop's HP by `damage` (already armor-mitigated upstream).
pub fn step_breakable_damage(
    obstacle_kind: u8,
    current_hp: i32,
    damage: i32,
) -> (BreakableState, BreakableState, i32, Option<OnBreak>) {
    let spec = prop_break_spec(obstacle_kind);
    let clamped_before = current_hp.max(0);
    let before = breakable_state_for_hp(obstacle_kind, clamped_before);
    let applied = damage.max(0);
    let remaining_hp = clamped_before.saturating_sub(applied).max(0);
    let after = breakable_state_for_hp(obstacle_kind, remaining_hp);
    let effect = if before != BreakableState::Destroyed && after == BreakableState::Destroyed {
        match spec.on_break {
            OnBreak::None => None,
            e => Some(e),
        }
    } else {
        None
    };
    (before, after, remaining_hp, effect)
}

/// Projects a tactical square coordinate and elevation level to world-space metres.
pub fn tile_center_world_2m(tx: i32, ty: i32, elev_level: i32) -> [f32; 3] {
    [
        (tx as f32 + 0.5) * GRID_SQUARE_M,
        elev_level as f32 * ELEVATION_STEP_M,
        (ty as f32 + 0.5) * GRID_SQUARE_M,
    ]
}

/// Checks whether a world-space AABB fits within `squares_w x squares_d` on the 2.0 m
/// tactical grid, allowing up to `overhang_allowance_m` metres beyond the nominal box.
pub fn aabb_fits_footprint_2m(
    min: [f32; 3],
    max: [f32; 3],
    squares_w: u8,
    squares_d: u8,
    overhang_allowance_m: f32,
) -> bool {
    if squares_w == 0 || squares_d == 0 {
        return false;
    }
    if !overhang_allowance_m.is_finite() || overhang_allowance_m < 0.0 {
        return false;
    }
    for i in 0..3 {
        if !min[i].is_finite() || !max[i].is_finite() || min[i] > max[i] {
            return false;
        }
    }
    let width_x = max[0] - min[0];
    let depth_z = max[2] - min[2];
    let limit_x = squares_w as f32 * GRID_SQUARE_M + overhang_allowance_m;
    let limit_z = squares_d as f32 * GRID_SQUARE_M + overhang_allowance_m;
    width_x <= limit_x && depth_z <= limit_z
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_cover_all_known_obstacle_kinds() {
        assert_eq!(prop_break_spec(1).max_hp, 50);
        assert_eq!(prop_break_spec(2).max_hp, 40);
        assert_eq!(prop_break_spec(3).max_hp, 60);
        let high_wall = prop_break_spec(4);
        assert_eq!(high_wall.max_hp, 80);
        assert_eq!(high_wall.damaged_threshold_hp, 40);
        assert!(high_wall.blocks_los_intact);
        assert!(!high_wall.blocks_los_damaged);
        assert_eq!(
            prop_break_spec(5).on_break,
            OnBreak::Explode {
                power: 64,
                heat: true
            }
        );
        assert_eq!(
            prop_break_spec(6).on_break,
            OnBreak::Burn { fire_intensity: 6 }
        );
        assert!(!prop_break_spec(10).breakable_by_shots);
        assert!(!prop_break_spec(12).breakable_by_shots);
        assert!(prop_break_spec(13).breakable_by_shots);
        assert_eq!(prop_break_spec(99).debris, DebrisKind::Crystal);
    }

    #[test]
    fn monotonic_transitions_and_single_on_break_trigger() {
        let (b0, a0, hp0, fx0) = step_breakable_damage(5, 35, 10);
        assert_eq!((b0, a0, hp0, fx0), (BreakableState::Intact, BreakableState::Intact, 25, None));

        let (b1, a1, hp1, fx1) = step_breakable_damage(5, hp0, 8);
        assert_eq!((b1, a1, hp1, fx1), (BreakableState::Intact, BreakableState::Damaged, 17, None));

        let (b2, a2, hp2, fx2) = step_breakable_damage(5, hp1, 20);
        assert_eq!(
            (b2, a2, hp2, fx2),
            (
                BreakableState::Damaged,
                BreakableState::Destroyed,
                0,
                Some(OnBreak::Explode {
                    power: 64,
                    heat: true
                })
            )
        );

        let (b3, a3, hp3, fx3) = step_breakable_damage(5, hp2, 50);
        assert_eq!(
            (b3, a3, hp3, fx3),
            (BreakableState::Destroyed, BreakableState::Destroyed, 0, None)
        );
    }

    #[test]
    fn tile_center_and_aabb_footprint_validation() {
        assert_eq!(tile_center_world_2m(0, 0, 0), [1.0, 0.0, 1.0]);
        assert!(aabb_fits_footprint_2m([-0.9, 0.0, -0.9], [0.9, 2.0, 0.9], 1, 1, 0.0));
        assert!(aabb_fits_footprint_2m([-1.1, 0.0, -1.0], [1.1, 2.0, 1.0], 1, 1, 0.25));
        assert!(!aabb_fits_footprint_2m([-1.2, 0.0, -1.0], [1.2, 2.0, 1.0], 1, 1, 0.25));
        assert!(!aabb_fits_footprint_2m([f32::NAN, 0.0, 0.0], [1.0, 1.0, 1.0], 1, 1, 0.0));
    }
}
