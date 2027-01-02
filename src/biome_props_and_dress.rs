//! Wave 39 (`Phase 7` + `Phase 8.5` + `Phase 8.7`): 7-biome × 4-season procedural prop & foliage
//! palettes, wind-swaying trees, `AD-07` NaN-guarded low-sun foliage specular clamp, beveled cliffs,
//! organic crop rows, faceted boulders, enterable 2-room building layouts with 3-state breakable
//! walls/roofs, 30 field clutter props, civilian outfit meshes + `#c8e61e` Glow-melt corrosion
//! overlay, and 12 regional world dress palettes (`DriveSide`, road markings, roof/wall colours,
//! and 6 geometric local-script street-sign stroke rhythms — zero real commercial brands).

/// Canonical 7 surface battlefield biomes for Phase 7 prop & foliage palettes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiomeKind {
    Temperate,
    Boreal,
    Arid,
    Tropical,
    Tundra,
    Urban,
    Industrial,
}

pub const ALL_BIOMES_7: [BiomeKind; 7] = [
    BiomeKind::Temperate,
    BiomeKind::Boreal,
    BiomeKind::Arid,
    BiomeKind::Tropical,
    BiomeKind::Tundra,
    BiomeKind::Urban,
    BiomeKind::Industrial,
];

/// Canonical 4 seasons for foliage, ground, and crop tinting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeasonKind {
    Spring,
    Summer,
    Autumn,
    Winter,
}

pub const ALL_SEASONS_4: [SeasonKind; 4] = [
    SeasonKind::Spring,
    SeasonKind::Summer,
    SeasonKind::Autumn,
    SeasonKind::Winter,
];

/// Biome × season material palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiomeSeasonPalette {
    pub biome: BiomeKind,
    pub season: SeasonKind,
    pub ground_rgb: [f32; 3],
    pub foliage_rgb: [f32; 3],
    pub rock_rgb: [f32; 3],
    pub snow_cover: f32,
}

/// Window-free 3D prop box primitive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropBox {
    pub offset: [f32; 3],
    pub size: [f32; 3],
    pub yaw: f32,
    pub color: [f32; 4],
    pub emissive: f32,
}

/// Returns the deterministic procedural palette for any of the 28 `(BiomeKind × SeasonKind)` pairs.
pub fn biome_season_palette(biome: BiomeKind, season: SeasonKind) -> BiomeSeasonPalette {
    let (mut g, mut f, r, mut snow): ([f32; 3], [f32; 3], [f32; 3], f32) = match biome {
        BiomeKind::Temperate => ([0.26, 0.34, 0.20], [0.22, 0.42, 0.18], [0.46, 0.45, 0.43], 0.0_f32),
        BiomeKind::Boreal => ([0.22, 0.28, 0.20], [0.16, 0.32, 0.20], [0.42, 0.44, 0.46], 0.15),
        BiomeKind::Arid => ([0.58, 0.48, 0.34], [0.44, 0.46, 0.26], [0.62, 0.50, 0.38], 0.0),
        BiomeKind::Tropical => ([0.24, 0.32, 0.18], [0.16, 0.48, 0.20], [0.40, 0.42, 0.38], 0.0),
        BiomeKind::Tundra => ([0.42, 0.44, 0.40], [0.32, 0.38, 0.30], [0.50, 0.52, 0.55], 0.45),
        BiomeKind::Urban => ([0.34, 0.35, 0.37], [0.24, 0.40, 0.22], [0.52, 0.52, 0.54], 0.0),
        BiomeKind::Industrial => ([0.30, 0.29, 0.28], [0.28, 0.34, 0.22], [0.48, 0.46, 0.44], 0.0),
    };
    match season {
        SeasonKind::Spring => {
            f[1] = (f[1] + 0.06).min(0.85);
        }
        SeasonKind::Summer => {}
        SeasonKind::Autumn => {
            if !matches!(biome, BiomeKind::Tropical | BiomeKind::Arid) {
                f = [(f[0] + 0.22).min(0.78), (f[1] * 0.82).clamp(0.15, 0.65), (f[2] * 0.70).max(0.10)];
                g[0] = (g[0] + 0.06).min(0.70);
            }
        }
        SeasonKind::Winter => {
            if !matches!(biome, BiomeKind::Tropical | BiomeKind::Arid) {
                snow = (snow + 0.55).min(1.0);
                g = [
                    g[0] * (1.0 - snow) + 0.82 * snow,
                    g[1] * (1.0 - snow) + 0.85 * snow,
                    g[2] * (1.0 - snow) + 0.88 * snow,
                ];
            }
        }
    }
    BiomeSeasonPalette {
        biome,
        season,
        ground_rgb: g,
        foliage_rgb: f,
        rock_rgb: r,
        snow_cover: snow,
    }
}

/// Deterministic wind-sway horizontal canopy offset `[dx, dz]` in metres for trees at `(tx, ty)`.
/// Guards non-finite `time` inputs (`[0.0, 0.0]`).
pub fn tree_wind_sway_offset(time: f32, tx: i32, ty: i32, storm_level: u8) -> [f32; 2] {
    if !time.is_finite() {
        return [0.0, 0.0];
    }
    let amp = match storm_level {
        0 => 0.035,
        1 => 0.085,
        _ => 0.165,
    };
    let phase = time * (1.4 + 0.45 * f32::from(storm_level.min(3)))
        + (tx.wrapping_mul(31).wrapping_add(ty.wrapping_mul(17)) as f32) * 0.19;
    [phase.sin() * amp, (phase * 0.73).cos() * amp * 0.65]
}

/// Carbon `AD-07` NaN-safe low-sun foliage specular clamp: eliminates grazing horizon specular
/// blow-out when solar elevation is `<= 12 deg` and smoothly ramps up to `30 deg` (capped at `0.35`).
pub fn clamped_foliage_specular(sun_elev_deg: f32, base_spec: f32) -> f32 {
    if !sun_elev_deg.is_finite() || !base_spec.is_finite() || sun_elev_deg <= 12.0 || base_spec <= 0.0 {
        return 0.0;
    }
    let ramp = ((sun_elev_deg - 12.0) / 18.0).clamp(0.0, 1.0);
    (base_spec.min(0.35)) * ramp
}

/// Builds beveled multi-step cliff transition ledges for elevation delta `h_diff` (`1..=4`).
pub fn build_beveled_cliff_boxes(h_diff: i32, biome: BiomeKind) -> Vec<PropBox> {
    let steps = h_diff.clamp(1, 4);
    let pal = biome_season_palette(biome, SeasonKind::Summer);
    let c = [pal.rock_rgb[0], pal.rock_rgb[1], pal.rock_rgb[2], 1.0];
    let mut out = Vec::with_capacity(steps as usize + 1);
    for s in 0..steps {
        let y = (s as f32 + 0.5) * 0.62;
        let inset = s as f32 * 0.08;
        out.push(PropBox {
            offset: [0.0, y, inset * 0.5],
            size: [2.0 - inset, 0.62, 0.42 + inset],
            yaw: 0.0,
            color: c,
            emissive: 0.0,
        });
    }
    // Top bevel chamfer lip
    out.push(PropBox {
        offset: [0.0, steps as f32 * 0.62 - 0.06, 0.18],
        size: [1.92, 0.14, 0.28],
        yaw: 0.0,
        color: [c[0] * 1.06, c[1] * 1.05, c[2] * 1.04, 1.0],
        emissive: 0.0,
    });
    out
}

/// Organic jittered crop-row tuft offsets inside tile `(tx, ty)` so fields read as planted furrows
/// rather than rigid chessboard grids.
pub fn crop_row_offsets(tx: i32, ty: i32, season: SeasonKind) -> Vec<[f32; 3]> {
    if season == SeasonKind::Winter {
        return vec![[0.0, 0.04, 0.0]];
    }
    let h = (tx as u32).wrapping_mul(0x9E37_79B9) ^ (ty as u32).wrapping_mul(0x85EB_CA6B);
    let mut out = Vec::with_capacity(6);
    for row in 0..3 {
        let rz = -0.58 + row as f32 * 0.58;
        for col in 0..2 {
            let jx = (((h >> ((row * 2 + col) * 4)) & 0xF) as f32 / 15.0 - 0.5) * 0.22;
            let jz = (((h >> ((row * 2 + col) * 4 + 2)) & 0xF) as f32 / 15.0 - 0.5) * 0.14;
            out.push([-0.38 + col as f32 * 0.76 + jx, 0.22, rz + jz]);
        }
    }
    out
}

/// Faceted multi-box boulder cluster replacing single axis-aligned cubes.
pub fn faceted_boulder_boxes(seed_hash: u32, biome: BiomeKind) -> Vec<PropBox> {
    let pal = biome_season_palette(biome, SeasonKind::Summer);
    let r = pal.rock_rgb;
    let yaw0 = (seed_hash & 0xFF) as f32 / 255.0 * std::f32::consts::TAU;
    vec![
        PropBox {
            offset: [0.0, 0.42, 0.0],
            size: [1.18, 0.84, 0.96],
            yaw: yaw0,
            color: [r[0], r[1], r[2], 1.0],
            emissive: 0.0,
        },
        PropBox {
            offset: [0.22, 0.62, -0.14],
            size: [0.74, 0.56, 0.68],
            yaw: yaw0 + 0.65,
            color: [r[0] * 1.08, r[1] * 1.07, r[2] * 1.06, 1.0],
            emissive: 0.0,
        },
        PropBox {
            offset: [-0.28, 0.28, 0.20],
            size: [0.62, 0.48, 0.54],
            yaw: yaw0 - 0.52,
            color: [r[0] * 0.90, r[1] * 0.90, r[2] * 0.92, 1.0],
            emissive: 0.0,
        },
    ]
}

/// 3-state breakable wall visual state (`Intact` full wall + lintel, `CrumbledLow` waist-high jagged
/// masonry cover, `Breached` floor sill rubble).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallVisualState {
    Intact,
    CrumbledLow,
    Breached,
}

pub const fn wall_visual_state(obstacle: u8, hp: i32) -> WallVisualState {
    if obstacle == 4 && hp > 40 {
        WallVisualState::Intact
    } else if (obstacle == 4 || obstacle == 3) && hp > 0 {
        WallVisualState::CrumbledLow
    } else {
        WallVisualState::Breached
    }
}

/// Enterable 2-room building footprint with exterior doorway, interior partition doorway, and window tiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwoRoomBuildingLayout {
    pub min_xy: (i32, i32),
    pub max_xy: (i32, i32),
    pub exterior_door: (i32, i32),
    pub partition_door: (i32, i32),
    pub wall_tiles: Vec<(i32, i32)>,
    pub floor_tiles: Vec<(i32, i32)>,
}

pub fn build_two_room_layout(origin_x: i32, origin_y: i32, seed: u32) -> TwoRoomBuildingLayout {
    let w = 6;
    let h = 4;
    let max_x = origin_x + w;
    let max_y = origin_y + h;
    let part_x = origin_x + 3;
    let ext_door = if seed.is_multiple_of(2) {
        (origin_x + 1, origin_y)
    } else {
        (origin_x + 4, max_y)
    };
    let part_door = (part_x, origin_y + 2);
    let mut wall_tiles = Vec::new();
    let mut floor_tiles = Vec::new();
    for y in origin_y..=max_y {
        for x in origin_x..=max_x {
            let on_perim = x == origin_x || x == max_x || y == origin_y || y == max_y;
            let on_part = x == part_x;
            if (x, y) == ext_door || (x, y) == part_door {
                floor_tiles.push((x, y));
            } else if on_perim || on_part {
                wall_tiles.push((x, y));
            } else {
                floor_tiles.push((x, y));
            }
        }
    }
    TwoRoomBuildingLayout {
        min_xy: (origin_x, origin_y),
        max_xy: (max_x, max_y),
        exterior_door: ext_door,
        partition_door: part_door,
        wall_tiles,
        floor_tiles,
    }
}

pub fn build_wall_segment_boxes(
    state: WallVisualState,
    wall_rgb: [f32; 3],
    roof_rgb: [f32; 3],
) -> Vec<PropBox> {
    let wc = [wall_rgb[0], wall_rgb[1], wall_rgb[2], 1.0];
    let rc = [roof_rgb[0], roof_rgb[1], roof_rgb[2], 1.0];
    match state {
        WallVisualState::Intact => vec![
            PropBox { offset: [0.0, 1.15, 0.0], size: [1.96, 2.30, 0.34], yaw: 0.0, color: wc, emissive: 0.0 },
            PropBox { offset: [0.0, 2.36, 0.0], size: [2.02, 0.14, 0.44], yaw: 0.0, color: rc, emissive: 0.0 },
        ],
        WallVisualState::CrumbledLow => vec![
            PropBox { offset: [-0.32, 0.46, 0.0], size: [1.18, 0.92, 0.36], yaw: 0.0, color: wc, emissive: 0.0 },
            PropBox { offset: [0.46, 0.32, 0.03], size: [0.76, 0.64, 0.38], yaw: 0.08, color: wc, emissive: 0.0 },
        ],
        WallVisualState::Breached => vec![
            PropBox { offset: [-0.45, 0.08, 0.08], size: [0.48, 0.16, 0.38], yaw: 0.35, color: wc, emissive: 0.0 },
            PropBox { offset: [0.38, 0.06, -0.10], size: [0.42, 0.12, 0.32], yaw: -0.42, color: rc, emissive: 0.0 },
        ],
    }
}

/// Metadata for each of the 30 generic non-branded procedural field/raid clutter props.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldClutterSpec {
    pub id: &'static str,
    pub size: [f32; 3],
    pub base_rgb: [f32; 3],
    pub accent_rgb: [f32; 3],
}

pub const FIELD_CLUTTER_PROPS_30: [FieldClutterSpec; 30] = [
    FieldClutterSpec { id: "WOOD_PALLET", size: [1.10, 0.16, 1.10], base_rgb: [0.48, 0.36, 0.22], accent_rgb: [0.38, 0.28, 0.18] },
    FieldClutterSpec { id: "CARGO_CRATE", size: [0.92, 0.86, 0.92], base_rgb: [0.36, 0.40, 0.32], accent_rgb: [0.54, 0.56, 0.46] },
    FieldClutterSpec { id: "FUEL_DRUM", size: [0.58, 0.92, 0.58], base_rgb: [0.64, 0.24, 0.18], accent_rgb: [0.84, 0.72, 0.24] },
    FieldClutterSpec { id: "WATER_CISTERN", size: [1.20, 1.15, 1.20], base_rgb: [0.24, 0.44, 0.62], accent_rgb: [0.62, 0.68, 0.72] },
    FieldClutterSpec { id: "CONCRETE_JERSEY", size: [1.80, 0.88, 0.54], base_rgb: [0.56, 0.56, 0.54], accent_rgb: [0.84, 0.62, 0.16] },
    FieldClutterSpec { id: "STREET_LAMP_POST", size: [0.22, 3.40, 0.22], base_rgb: [0.32, 0.34, 0.38], accent_rgb: [0.96, 0.88, 0.64] },
    FieldClutterSpec { id: "PARK_BENCH", size: [1.50, 0.78, 0.58], base_rgb: [0.44, 0.30, 0.20], accent_rgb: [0.24, 0.26, 0.28] },
    FieldClutterSpec { id: "TRANSIT_SHELTER", size: [1.90, 2.20, 1.10], base_rgb: [0.30, 0.36, 0.42], accent_rgb: [0.62, 0.76, 0.84] },
    FieldClutterSpec { id: "UTILITY_CABINET", size: [0.84, 1.38, 0.52], base_rgb: [0.42, 0.46, 0.44], accent_rgb: [0.86, 0.68, 0.18] },
    FieldClutterSpec { id: "TRANSFORMER_BOX", size: [1.15, 1.45, 0.96], base_rgb: [0.34, 0.38, 0.36], accent_rgb: [0.76, 0.42, 0.20] },
    FieldClutterSpec { id: "WASTE_SKIP", size: [1.65, 1.18, 1.08], base_rgb: [0.22, 0.42, 0.30], accent_rgb: [0.18, 0.20, 0.22] },
    FieldClutterSpec { id: "PLANTER_TROUGH", size: [1.45, 0.68, 0.64], base_rgb: [0.54, 0.48, 0.42], accent_rgb: [0.26, 0.50, 0.24] },
    FieldClutterSpec { id: "CHAIN_FENCE_SPAN", size: [1.92, 1.70, 0.14], base_rgb: [0.48, 0.50, 0.54], accent_rgb: [0.36, 0.38, 0.40] },
    FieldClutterSpec { id: "STONE_WALL_LOW", size: [1.90, 0.84, 0.44], base_rgb: [0.50, 0.48, 0.44], accent_rgb: [0.40, 0.42, 0.36] },
    FieldClutterSpec { id: "HAY_BALE_ROUND", size: [1.22, 1.10, 1.22], base_rgb: [0.72, 0.62, 0.34], accent_rgb: [0.58, 0.48, 0.26] },
    FieldClutterSpec { id: "IRRIGATION_REEL", size: [1.30, 1.24, 0.92], base_rgb: [0.28, 0.48, 0.60], accent_rgb: [0.66, 0.68, 0.70] },
    FieldClutterSpec { id: "GRAIN_HOPPER", size: [1.55, 2.10, 1.55], base_rgb: [0.62, 0.64, 0.66], accent_rgb: [0.44, 0.46, 0.48] },
    FieldClutterSpec { id: "TOOL_SHED_LOCKER", size: [1.28, 1.75, 0.82], base_rgb: [0.46, 0.38, 0.30], accent_rgb: [0.30, 0.32, 0.34] },
    FieldClutterSpec { id: "PIPE_STACK", size: [1.75, 0.72, 0.88], base_rgb: [0.44, 0.42, 0.40], accent_rgb: [0.58, 0.38, 0.24] },
    FieldClutterSpec { id: "CABLE_SPOOL", size: [1.05, 1.05, 0.78], base_rgb: [0.46, 0.34, 0.22], accent_rgb: [0.22, 0.24, 0.26] },
    FieldClutterSpec { id: "GENERATOR_SKID", size: [1.42, 1.08, 0.84], base_rgb: [0.68, 0.54, 0.18], accent_rgb: [0.26, 0.28, 0.30] },
    FieldClutterSpec { id: "SANDBAG_PARAPET", size: [1.76, 0.82, 0.62], base_rgb: [0.58, 0.52, 0.38], accent_rgb: [0.48, 0.42, 0.30] },
    FieldClutterSpec { id: "TRAFFIC_BOLLARD_PAIR", size: [0.90, 0.86, 0.28], base_rgb: [0.30, 0.32, 0.34], accent_rgb: [0.92, 0.74, 0.18] },
    FieldClutterSpec { id: "MARKET_AWNING_CART", size: [1.58, 1.65, 0.96], base_rgb: [0.48, 0.36, 0.26], accent_rgb: [0.74, 0.28, 0.22] },
    FieldClutterSpec { id: "BICYCLE_RACK", size: [1.48, 0.82, 0.46], base_rgb: [0.46, 0.50, 0.54], accent_rgb: [0.28, 0.42, 0.56] },
    FieldClutterSpec { id: "ROOF_HVAC_UNIT", size: [1.24, 0.88, 1.12], base_rgb: [0.56, 0.58, 0.60], accent_rgb: [0.32, 0.34, 0.36] },
    FieldClutterSpec { id: "SOLAR_PANEL_STAND", size: [1.60, 1.15, 0.95], base_rgb: [0.16, 0.24, 0.38], accent_rgb: [0.62, 0.66, 0.70] },
    FieldClutterSpec { id: "FIRE_HYDRANT_POST", size: [0.36, 0.74, 0.36], base_rgb: [0.76, 0.22, 0.18], accent_rgb: [0.84, 0.84, 0.82] },
    FieldClutterSpec { id: "POST_DROP_BOX", size: [0.56, 1.14, 0.52], base_rgb: [0.20, 0.36, 0.58], accent_rgb: [0.82, 0.84, 0.86] },
    FieldClutterSpec { id: "FIELD_ANTENNA_TRIPOD", size: [0.94, 2.10, 0.94], base_rgb: [0.38, 0.42, 0.38], accent_rgb: [0.88, 0.58, 0.18] },
];

pub fn build_clutter_prop_boxes(idx: usize) -> Vec<PropBox> {
    let spec = FIELD_CLUTTER_PROPS_30[idx % FIELD_CLUTTER_PROPS_30.len()];
    let b = spec.base_rgb;
    let a = spec.accent_rgb;
    vec![
        PropBox {
            offset: [0.0, spec.size[1] * 0.5, 0.0],
            size: spec.size,
            yaw: 0.0,
            color: [b[0], b[1], b[2], 1.0],
            emissive: 0.0,
        },
        PropBox {
            offset: [0.0, spec.size[1] * 0.86, 0.0],
            size: [spec.size[0] * 0.82, spec.size[1] * 0.22, spec.size[2] * 0.82],
            yaw: 0.0,
            color: [a[0], a[1], a[2], 1.0],
            emissive: 0.0,
        },
    ]
}

/// `#c8e61e` (`[0.784, 0.902, 0.118, 1.0]`) Glow-melt corrosion overlay colour (`Phase 8.5`).
pub const GLOW_MELT_RGBA: [f32; 4] = [0.784, 0.902, 0.118, 1.0];

/// Builds a civilian multi-box outfit mesh (`outfit_variant` selects coat/apron/vest silhouette)
/// and appends emissive `#c8e61e` Glow-melt corrosion patches whenever `melt_stacks > 0`.
pub fn build_civilian_outfit_boxes(outfit_variant: u8, melt_stacks: u8) -> Vec<PropBox> {
    let coat = match outfit_variant % 4 {
        0 => [0.24, 0.34, 0.46, 1.0],
        1 => [0.46, 0.36, 0.24, 1.0],
        2 => [0.30, 0.38, 0.30, 1.0],
        _ => [0.44, 0.26, 0.24, 1.0],
    };
    let mut boxes = vec![
        PropBox { offset: [0.0, 1.04, 0.0], size: [0.36, 0.44, 0.22], yaw: 0.0, color: coat, emissive: 0.0 },
        PropBox { offset: [0.0, 0.56, 0.0], size: [0.32, 0.52, 0.20], yaw: 0.0, color: [0.16, 0.18, 0.22, 1.0], emissive: 0.0 },
    ];
    if melt_stacks > 0 {
        let intensity = (0.85 + 0.35 * f32::from(melt_stacks.min(4))).min(2.25);
        boxes.push(PropBox {
            offset: [0.08, 1.08, 0.12],
            size: [0.16, 0.18, 0.03],
            yaw: 0.0,
            color: GLOW_MELT_RGBA,
            emissive: intensity,
        });
        boxes.push(PropBox {
            offset: [-0.09, 0.68, 0.11],
            size: [0.12, 0.14, 0.03],
            yaw: 0.0,
            color: GLOW_MELT_RGBA,
            emissive: intensity,
        });
    }
    boxes
}

/// Regional traffic side (`Phase 8.7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveSide {
    Left,
    Right,
}

/// Geometric street-sign stroke rhythm family (pure abstract typographic cadence, zero real brands).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignScript {
    Latin,
    Cyrillic,
    Arabic,
    Devanagari,
    Cjk,
    KanaHangul,
}

/// Regional dress specification for each of the 12 world regions (`Phase 8.7`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionalDressSpec {
    pub region_id: &'static str,
    pub drive_side: DriveSide,
    pub center_line_rgb: [f32; 3],
    pub roof_rgb: [f32; 3],
    pub wall_rgb: [f32; 3],
    pub sign_bg_rgb: [f32; 3],
    pub script: SignScript,
}

pub const REGIONAL_DRESS_12: [RegionalDressSpec; 12] = [
    RegionalDressSpec {
        region_id: "NORTH_AMERICA",
        drive_side: DriveSide::Right,
        center_line_rgb: [0.92, 0.74, 0.16],
        roof_rgb: [0.34, 0.32, 0.30],
        wall_rgb: [0.68, 0.56, 0.48],
        sign_bg_rgb: [0.10, 0.42, 0.26],
        script: SignScript::Latin,
    },
    RegionalDressSpec {
        region_id: "SOUTH_AMERICA",
        drive_side: DriveSide::Right,
        center_line_rgb: [0.90, 0.72, 0.18],
        roof_rgb: [0.66, 0.32, 0.22],
        wall_rgb: [0.82, 0.78, 0.68],
        sign_bg_rgb: [0.14, 0.34, 0.62],
        script: SignScript::Latin,
    },
    RegionalDressSpec {
        region_id: "BRITISH_ISLES",
        drive_side: DriveSide::Left,
        center_line_rgb: [0.88, 0.88, 0.86],
        roof_rgb: [0.30, 0.32, 0.36],
        wall_rgb: [0.58, 0.42, 0.36],
        sign_bg_rgb: [0.10, 0.38, 0.24],
        script: SignScript::Latin,
    },
    RegionalDressSpec {
        region_id: "WESTERN_EUROPE",
        drive_side: DriveSide::Right,
        center_line_rgb: [0.90, 0.90, 0.88],
        roof_rgb: [0.62, 0.30, 0.22],
        wall_rgb: [0.78, 0.74, 0.66],
        sign_bg_rgb: [0.12, 0.32, 0.64],
        script: SignScript::Latin,
    },
    RegionalDressSpec {
        region_id: "NORDIC_BALTIC",
        drive_side: DriveSide::Right,
        center_line_rgb: [0.90, 0.90, 0.88],
        roof_rgb: [0.24, 0.26, 0.30],
        wall_rgb: [0.64, 0.28, 0.24],
        sign_bg_rgb: [0.12, 0.34, 0.60],
        script: SignScript::Latin,
    },
    RegionalDressSpec {
        region_id: "EURASIA_STEPPE",
        drive_side: DriveSide::Right,
        center_line_rgb: [0.90, 0.88, 0.84],
        roof_rgb: [0.32, 0.38, 0.34],
        wall_rgb: [0.70, 0.70, 0.68],
        sign_bg_rgb: [0.14, 0.34, 0.64],
        script: SignScript::Cyrillic,
    },
    RegionalDressSpec {
        region_id: "LEVANT_ARABIA",
        drive_side: DriveSide::Right,
        center_line_rgb: [0.90, 0.86, 0.76],
        roof_rgb: [0.74, 0.66, 0.54],
        wall_rgb: [0.82, 0.74, 0.60],
        sign_bg_rgb: [0.12, 0.36, 0.58],
        script: SignScript::Arabic,
    },
    RegionalDressSpec {
        region_id: "SUB_SAHARAN_AFRICA",
        drive_side: DriveSide::Left,
        center_line_rgb: [0.90, 0.78, 0.22],
        roof_rgb: [0.54, 0.34, 0.24],
        wall_rgb: [0.74, 0.60, 0.46],
        sign_bg_rgb: [0.12, 0.42, 0.26],
        script: SignScript::Latin,
    },
    RegionalDressSpec {
        region_id: "SOUTH_ASIA",
        drive_side: DriveSide::Left,
        center_line_rgb: [0.90, 0.88, 0.82],
        roof_rgb: [0.58, 0.44, 0.36],
        wall_rgb: [0.80, 0.72, 0.58],
        sign_bg_rgb: [0.12, 0.38, 0.56],
        script: SignScript::Devanagari,
    },
    RegionalDressSpec {
        region_id: "EAST_ASIA_MAINLAND",
        drive_side: DriveSide::Right,
        center_line_rgb: [0.92, 0.76, 0.18],
        roof_rgb: [0.28, 0.30, 0.34],
        wall_rgb: [0.72, 0.72, 0.70],
        sign_bg_rgb: [0.10, 0.40, 0.28],
        script: SignScript::Cjk,
    },
    RegionalDressSpec {
        region_id: "JAPAN_KOREA_ARCHIPELAGO",
        drive_side: DriveSide::Left,
        center_line_rgb: [0.92, 0.92, 0.90],
        roof_rgb: [0.24, 0.28, 0.34],
        wall_rgb: [0.78, 0.78, 0.76],
        sign_bg_rgb: [0.12, 0.34, 0.62],
        script: SignScript::KanaHangul,
    },
    RegionalDressSpec {
        region_id: "OCEANIA_AUSTRALASIA",
        drive_side: DriveSide::Left,
        center_line_rgb: [0.90, 0.90, 0.88],
        roof_rgb: [0.56, 0.28, 0.24],
        wall_rgb: [0.78, 0.74, 0.66],
        sign_bg_rgb: [0.10, 0.44, 0.26],
        script: SignScript::Latin,
    },
];

/// Selects one of the 12 regional world dress palettes from `(lat, lon)`.
pub fn regional_dress_for_latlon(lat: f32, lon: f32) -> RegionalDressSpec {
    let la = if lat.is_finite() { lat } else { 0.0 };
    let lo = if lon.is_finite() { ((lon + 540.0) % 360.0) - 180.0 } else { 0.0 };
    let idx = if lo < -30.0 {
        if la >= 12.0 { 0 } else { 1 }
    } else if lo < 30.0 {
        if la >= 50.0 && lo < 2.0 {
            2
        } else if la >= 55.0 {
            4
        } else if la >= 34.0 {
            3
        } else {
            7
        }
    } else if lo < 62.0 {
        if la >= 44.0 { 5 } else if la >= 12.0 { 6 } else { 7 }
    } else if lo < 96.0 {
        if la >= 42.0 { 5 } else { 8 }
    } else if la < -8.0 {
        11
    } else if lo >= 126.0 && la >= 28.0 {
        10
    } else {
        9
    };
    REGIONAL_DRESS_12[idx]
}

/// Builds abstract geometric `[x, y, w, h]` stroke bars in `[0, 1]` sign-board coordinates
/// reproducing each local script's visual cadence (top headline bar for Devanagari, flowing
/// baseline ribbon + dots for Arabic, square glyph blocks for CJK, syllabic blocks + circles for
/// Kana/Hangul, vertical stem rhythm for Cyrillic and Latin) with zero real words or brands.
pub fn build_street_sign_strokes(script: SignScript) -> Vec<[f32; 4]> {
    match script {
        SignScript::Latin => vec![
            [0.12, 0.36, 0.14, 0.28],
            [0.30, 0.42, 0.12, 0.22],
            [0.46, 0.36, 0.16, 0.28],
            [0.66, 0.42, 0.20, 0.22],
        ],
        SignScript::Cyrillic => vec![
            [0.10, 0.34, 0.16, 0.30],
            [0.30, 0.34, 0.14, 0.30],
            [0.48, 0.34, 0.18, 0.30],
            [0.70, 0.34, 0.16, 0.30],
        ],
        SignScript::Arabic => vec![
            [0.14, 0.54, 0.72, 0.08],
            [0.24, 0.36, 0.10, 0.18],
            [0.48, 0.38, 0.08, 0.16],
            [0.68, 0.34, 0.12, 0.20],
            [0.50, 0.26, 0.05, 0.05],
        ],
        SignScript::Devanagari => vec![
            [0.12, 0.32, 0.76, 0.06],
            [0.16, 0.38, 0.12, 0.26],
            [0.36, 0.38, 0.14, 0.26],
            [0.58, 0.38, 0.12, 0.26],
            [0.76, 0.38, 0.10, 0.26],
        ],
        SignScript::Cjk => vec![
            [0.12, 0.30, 0.20, 0.38],
            [0.40, 0.30, 0.20, 0.38],
            [0.68, 0.30, 0.20, 0.38],
        ],
        SignScript::KanaHangul => vec![
            [0.12, 0.32, 0.16, 0.34],
            [0.32, 0.36, 0.14, 0.26],
            [0.52, 0.32, 0.16, 0.34],
            [0.72, 0.36, 0.14, 0.26],
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_season_matrix_ad07_specular_clamp_and_tree_sway_are_finite() {
        for &b in &ALL_BIOMES_7 {
            for &s in &ALL_SEASONS_4 {
                let p = biome_season_palette(b, s);
                assert!(p.ground_rgb.iter().all(|v| v.is_finite() && *v >= 0.0));
                assert!(p.foliage_rgb.iter().all(|v| v.is_finite() && *v >= 0.0));
            }
        }
        // Carbon AD-07: NaN, Inf, and low-sun (<= 12 deg) clamp cleanly to 0.0.
        assert_eq!(clamped_foliage_specular(f32::NAN, 0.5), 0.0);
        assert_eq!(clamped_foliage_specular(25.0, f32::NAN), 0.0);
        assert_eq!(clamped_foliage_specular(f32::NEG_INFINITY, 0.5), 0.0);
        assert_eq!(clamped_foliage_specular(8.0, 0.8), 0.0);
        assert_eq!(clamped_foliage_specular(12.0, 0.8), 0.0);
        let mid = clamped_foliage_specular(21.0, 0.8);
        assert!(mid > 0.10 && mid <= 0.35);

        assert_eq!(tree_wind_sway_offset(f32::NAN, 4, 5, 2), [0.0, 0.0]);
        let sway = tree_wind_sway_offset(2.5, 4, 5, 2);
        assert!(sway[0].is_finite() && sway[1].is_finite());
    }

    #[test]
    fn walls_clutter_civilian_glow_melt_and_12_regional_dress_palettes_work() {
        assert_eq!(wall_visual_state(4, 90), WallVisualState::Intact);
        assert_eq!(wall_visual_state(3, 25), WallVisualState::CrumbledLow);
        assert_eq!(wall_visual_state(0, 0), WallVisualState::Breached);

        let bld = build_two_room_layout(4, 6, 1);
        assert!(bld.floor_tiles.contains(&bld.exterior_door));
        assert!(bld.floor_tiles.contains(&bld.partition_door));
        assert!(!bld.wall_tiles.is_empty());

        assert_eq!(FIELD_CLUTTER_PROPS_30.len(), 30);
        for i in 0..30 {
            assert_eq!(build_clutter_prop_boxes(i).len(), 2);
        }

        let clean_civ = build_civilian_outfit_boxes(0, 0);
        let melted_civ = build_civilian_outfit_boxes(0, 2);
        assert_eq!(clean_civ.len(), 2);
        assert_eq!(melted_civ.len(), 4);
        assert_eq!(melted_civ[2].color, GLOW_MELT_RGBA);
        assert!(melted_civ[2].emissive > 1.0);

        assert_eq!(REGIONAL_DRESS_12.len(), 12);
        assert!(REGIONAL_DRESS_12.iter().any(|r| r.drive_side == DriveSide::Left));
        assert!(REGIONAL_DRESS_12.iter().any(|r| r.drive_side == DriveSide::Right));
        for r in &REGIONAL_DRESS_12 {
            assert!(!build_street_sign_strokes(r.script).is_empty());
        }
        assert_eq!(regional_dress_for_latlon(39.7, -105.0).drive_side, DriveSide::Right);
        assert_eq!(regional_dress_for_latlon(35.6, 139.7).drive_side, DriveSide::Left);
    }
}
