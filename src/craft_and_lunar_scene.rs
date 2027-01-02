//! Wave 40 (`Phase 8` + `Phase 8.6` + `Phase 8.8`): Procedural 3D multi-box craft builders for all
//! 10 player air/sea craft (`HERON` twin-rotor with articulated rear ramp & walkable troop bay,
//! `SWIFT`, `PEREGRINE`, `IBIS`, `ALBATROSS`, `GANNET`, `SKUA`, `CORMORANT`, `RAZORBILL`, `EMPEROR`),
//! 5 botanical enemy craft (`SPORE`, `BURR`, `THORN`, `RHIZOME`, `TAPROOT` in `Landed`, `Crashed`,
//! and cutaway `Interior` states with pulsing `#ffa01e` / `#c8e61e` power plants), 8 civilian
//! ground vehicles (`Parked`, `Burning`, `Wrecked` respecting `DriveSide`), true dark-side Lunar
//! Far-Side lighting rig (`AD-08` NaN-guarded, `0.166 g` dust trajectory), and `LunarFinaleScene`
//! (`0`, `1`, and `2+` surviving freed Tenders).

use crate::UfoKind;
use crate::biome_props_and_dress::DriveSide;
use crate::data::CraftType;

/// Lunar surface gravitational acceleration (`1.625 m/s^2`, `~0.166 g`).
pub const MOON_GRAVITY_MPS2: f32 = 1.625;

/// Registrar amber beacon RGB (`#ffa01e`).
pub const REGISTRAR_AMBER_RGB: [f32; 3] = [1.0, 0.627, 0.118];
/// Glow core lime RGB (`#c8e61e`).
pub const GLOW_LIME_RGB: [f32; 3] = [0.784, 0.902, 0.118];

/// Window-free 3D box primitive for player craft, enemy craft, vehicles, and Lunar finale staging.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CraftBox {
    pub offset: [f32; 3],
    pub size: [f32; 3],
    pub yaw: f32,
    pub color: [f32; 4],
    pub emissive: f32,
}

/// Axis-aligned walkable troop-bay floor bounds `[min_x, max_x, min_z, max_z]` (in local craft metres)
/// inside the `HERON` twin-rotor transport (`Phase 8`).
pub const fn heron_walkable_bay_bounds() -> [f32; 4] {
    [-1.45, 1.45, -3.20, 1.80]
}

/// Builds a procedural 3D multi-box mesh for any of the 10 player air & sea craft (`CraftType`).
/// Guards non-finite `ramp_open` and `rotor_phase` inputs.
pub fn build_player_craft_mesh(
    ctype: CraftType,
    ramp_open: f32,
    rotor_phase: f32,
) -> Vec<CraftBox> {
    let ramp = if ramp_open.is_finite() { ramp_open.clamp(0.0, 1.0) } else { 1.0 };
    let rphase = if rotor_phase.is_finite() { rotor_phase } else { 0.0 };
    match ctype {
        CraftType::Heron => {
            let hull = [0.28, 0.34, 0.32, 1.0];
            let trim = [0.78, 0.58, 0.18, 1.0];
            let glass = [0.22, 0.48, 0.58, 0.88];
            let ramp_y = 0.24 - ramp * 0.20;
            let ramp_z = -3.65 - ramp * 0.65;
            vec![
                // Walkable troop bay floor
                CraftBox { offset: [0.0, 0.20, -0.70], size: [3.10, 0.22, 5.40], yaw: 0.0, color: hull, emissive: 0.0 },
                // Port & starboard cabin walls + overhead spine
                CraftBox { offset: [-1.52, 1.25, -0.70], size: [0.22, 1.90, 5.20], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [1.52, 1.25, -0.70], size: [0.22, 1.90, 5.20], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 2.28, -0.50], size: [3.20, 0.26, 5.60], yaw: 0.0, color: hull, emissive: 0.0 },
                // Nose cockpit & canopy
                CraftBox { offset: [0.0, 1.05, 2.75], size: [2.50, 1.55, 1.80], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 1.38, 3.25], size: [2.10, 0.72, 0.90], yaw: 0.0, color: glass, emissive: 0.25 },
                // Articulated rear boarding ramp
                CraftBox { offset: [0.0, ramp_y, ramp_z], size: [2.68, 0.16, 1.85], yaw: 0.0, color: trim, emissive: 0.0 },
                // Twin tandem rotor pylons & blades
                CraftBox { offset: [0.0, 2.75, 1.85], size: [0.64, 0.72, 0.84], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 3.16, 1.85], size: [5.40, 0.06, 0.28], yaw: rphase, color: trim, emissive: 0.0 },
                CraftBox { offset: [0.0, 2.85, -2.85], size: [0.68, 0.88, 0.92], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 3.34, -2.85], size: [5.40, 0.06, 0.28], yaw: -rphase, color: trim, emissive: 0.0 },
            ]
        }
        CraftType::Swift | CraftType::Peregrine | CraftType::Ibis => {
            let derived = matches!(ctype, CraftType::Peregrine);
            let hull = if derived { [0.22, 0.34, 0.42, 1.0] } else { [0.34, 0.38, 0.42, 1.0] };
            let glow = if derived { 1.2 } else { 0.3 };
            vec![
                CraftBox { offset: [0.0, 0.85, 0.0], size: [1.55, 0.92, 5.80], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 0.82, -0.45], size: [5.20, 0.14, 2.10], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 1.28, 1.10], size: [0.88, 0.48, 1.65], yaw: 0.0, color: [0.24, 0.56, 0.68, 0.9], emissive: 0.3 },
                CraftBox { offset: [0.0, 0.86, -2.95], size: [0.92, 0.46, 0.35], yaw: 0.0, color: [0.95, 0.62, 0.18, 1.0], emissive: glow },
            ]
        }
        CraftType::Albatross => vec![
            CraftBox { offset: [0.0, 1.25, 0.0], size: [3.60, 2.20, 7.20], yaw: 0.0, color: [0.24, 0.36, 0.44, 1.0], emissive: 0.0 },
            CraftBox { offset: [0.0, 1.40, -0.40], size: [7.40, 0.24, 2.40], yaw: 0.0, color: [0.28, 0.40, 0.48, 1.0], emissive: 0.0 },
            CraftBox { offset: [0.0, 0.22 - ramp * 0.16, -3.95], size: [2.90, 0.18, 1.90], yaw: 0.0, color: [0.784, 0.902, 0.118, 1.0], emissive: 0.8 },
            CraftBox { offset: [-2.40, 1.20, -1.20], size: [0.72, 0.72, 1.80], yaw: 0.0, color: [1.0, 0.627, 0.118, 1.0], emissive: 1.4 },
            CraftBox { offset: [2.40, 1.20, -1.20], size: [0.72, 0.72, 1.80], yaw: 0.0, color: [1.0, 0.627, 0.118, 1.0], emissive: 1.4 },
        ],
        CraftType::Gannet | CraftType::Emperor => {
            let heavy = matches!(ctype, CraftType::Emperor);
            let hull = if heavy { [0.20, 0.34, 0.40, 1.0] } else { [0.22, 0.32, 0.38, 1.0] };
            vec![
                CraftBox { offset: [0.0, 1.15, 0.0], size: [3.00, 2.00, if heavy { 7.40 } else { 6.20 }], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 2.45, 0.60], size: [1.10, 0.95, 2.10], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 1.10, 3.15], size: [1.80, 0.70, 0.40], yaw: 0.0, color: [0.32, 0.86, 0.92, 1.0], emissive: 1.1 },
                CraftBox { offset: [0.0, 0.24 - ramp * 0.18, -3.30], size: [2.20, 0.18, 1.60], yaw: 0.0, color: [0.74, 0.64, 0.28, 1.0], emissive: 0.0 },
            ]
        }
        CraftType::Skua | CraftType::Cormorant | CraftType::Razorbill => {
            let derived = matches!(ctype, CraftType::Cormorant);
            let hull = if derived { [0.20, 0.36, 0.42, 1.0] } else { [0.24, 0.32, 0.36, 1.0] };
            vec![
                CraftBox { offset: [0.0, 0.95, 0.0], size: [1.85, 1.45, 5.20], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 1.88, 0.35], size: [0.74, 0.68, 1.45], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 0.95, -0.40], size: [3.40, 0.16, 1.30], yaw: 0.0, color: hull, emissive: 0.0 },
                CraftBox { offset: [0.0, 0.95, 2.62], size: [0.95, 0.45, 0.30], yaw: 0.0, color: [0.34, 0.88, 0.94, 1.0], emissive: if derived { 1.3 } else { 0.8 } },
            ]
        }
    }
}

/// Enemy botanical hull presentation state (`Landed`, `Crashed`, or cutaway `Interior`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftHullState {
    Landed,
    Crashed,
    Interior,
}

/// Builds a procedural 3D multi-box botanical hull mesh for any of the 5 `UfoKind` classes
/// (`Spore`, `Burr`, `Thorn`, `Rhizome`, `Taproot`) with a pulsing `#ffa01e` / `#c8e61e` power plant.
pub fn build_enemy_craft_mesh(kind: UfoKind, state: CraftHullState, pulse_t: f32) -> Vec<CraftBox> {
    let t = if pulse_t.is_finite() { pulse_t } else { 0.0 };
    let pulse = 1.35 + (t * 2.6).sin() * 0.45;
    let (span, height, husk_rgb) = match kind {
        UfoKind::Spore => (3.8, 2.2, [0.34, 0.32, 0.26]),
        UfoKind::Burr => (5.2, 2.8, [0.38, 0.34, 0.24]),
        UfoKind::Thorn => (6.6, 3.4, [0.32, 0.28, 0.24]),
        UfoKind::Rhizome => (5.8, 2.9, [0.26, 0.36, 0.32]),
        UfoKind::Taproot => (7.8, 3.8, [0.24, 0.32, 0.30]),
    };
    let tilt_yaw = if state == CraftHullState::Crashed { 0.28 } else { 0.0 };
    let core_emissive = if state == CraftHullState::Crashed { pulse * 0.55 } else { pulse * 1.4 };
    let core_col = if matches!(kind, UfoKind::Rhizome | UfoKind::Taproot) {
        [GLOW_LIME_RGB[0], GLOW_LIME_RGB[1], GLOW_LIME_RGB[2], 1.0]
    } else {
        [REGISTRAR_AMBER_RGB[0], REGISTRAR_AMBER_RGB[1], REGISTRAR_AMBER_RGB[2], 1.0]
    };
    let shell_col = [husk_rgb[0], husk_rgb[1], husk_rgb[2], 1.0];

    let mut out = vec![
        // Base calyx ring / floor deck
        CraftBox { offset: [0.0, 0.22, 0.0], size: [span, 0.44, span], yaw: tilt_yaw, color: shell_col, emissive: 0.0 },
        // Central pulsing power plant core
        CraftBox { offset: [0.0, height * 0.42, 0.0], size: [span * 0.24, height * 0.52, span * 0.24], yaw: tilt_yaw + 0.785, color: core_col, emissive: core_emissive },
    ];
    // Botanical husk ribs (cutaway omits roof canopy in `CraftHullState::Interior`)
    for rib in 0..4 {
        let ang = rib as f32 * std::f32::consts::FRAC_PI_2 + tilt_yaw;
        let rx = ang.cos() * (span * 0.42);
        let rz = ang.sin() * (span * 0.42);
        let rib_h = if state == CraftHullState::Crashed && rib == 1 { height * 0.48 } else { height * 0.78 };
        out.push(CraftBox {
            offset: [rx, rib_h * 0.5 + 0.22, rz],
            size: [span * 0.20, rib_h, span * 0.34],
            yaw: ang,
            color: shell_col,
            emissive: 0.0,
        });
    }
    if state != CraftHullState::Interior {
        out.push(CraftBox {
            offset: [0.0, height * 0.88, 0.0],
            size: [span * 0.76, height * 0.28, span * 0.76],
            yaw: tilt_yaw + 0.39,
            color: shell_col,
            emissive: 0.0,
        });
    }
    out
}

/// 8 non-branded civilian ground vehicle archetypes (`Phase 8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CivilianVehicleKind {
    Sedan,
    Hatchback,
    Pickup,
    PanelVan,
    BoxTruck,
    TransitBus,
    FarmTractor,
    ServiceCart,
}

pub const ALL_CIVILIAN_VEHICLES_8: [CivilianVehicleKind; 8] = [
    CivilianVehicleKind::Sedan,
    CivilianVehicleKind::Hatchback,
    CivilianVehicleKind::Pickup,
    CivilianVehicleKind::PanelVan,
    CivilianVehicleKind::BoxTruck,
    CivilianVehicleKind::TransitBus,
    CivilianVehicleKind::FarmTractor,
    CivilianVehicleKind::ServiceCart,
];

/// Condition state of a civilian ground vehicle on raid/crash maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleState {
    Parked,
    Burning,
    Wrecked,
}

/// Builds a procedural 3D multi-box civilian vehicle mesh respecting `DriveSide` (`Left` vs `Right`
/// driver helm/mirror/curb-door offset) and `VehicleState` (`Parked`, `Burning`, `Wrecked`).
pub fn build_civilian_vehicle_mesh(
    kind: CivilianVehicleKind,
    state: VehicleState,
    drive_side: DriveSide,
) -> Vec<CraftBox> {
    let (w, h, len, base_rgb) = match kind {
        CivilianVehicleKind::Sedan => (1.76, 1.42, 4.35, [0.26, 0.36, 0.48]),
        CivilianVehicleKind::Hatchback => (1.72, 1.46, 3.85, [0.58, 0.26, 0.22]),
        CivilianVehicleKind::Pickup => (1.88, 1.68, 4.85, [0.34, 0.42, 0.34]),
        CivilianVehicleKind::PanelVan => (1.92, 1.98, 4.75, [0.76, 0.78, 0.80]),
        CivilianVehicleKind::BoxTruck => (2.25, 2.65, 6.20, [0.68, 0.64, 0.56]),
        CivilianVehicleKind::TransitBus => (2.42, 2.85, 8.40, [0.22, 0.44, 0.62]),
        CivilianVehicleKind::FarmTractor => (1.95, 2.15, 3.60, [0.66, 0.48, 0.16]),
        CivilianVehicleKind::ServiceCart => (1.24, 1.52, 2.40, [0.78, 0.68, 0.22]),
    };
    let paint = match state {
        VehicleState::Parked => [base_rgb[0], base_rgb[1], base_rgb[2], 1.0],
        VehicleState::Burning => [base_rgb[0] * 0.42, base_rgb[1] * 0.36, base_rgb[2] * 0.32, 1.0],
        VehicleState::Wrecked => [0.22, 0.21, 0.20, 1.0],
    };
    let driver_x = match drive_side {
        DriveSide::Right => -w * 0.24, // LHD steering on port side for right-hand traffic
        DriveSide::Left => w * 0.24,   // RHD steering on starboard side for left-hand traffic
    };
    let yaw_wreck = if state == VehicleState::Wrecked { 0.11 } else { 0.0 };
    let mut boxes = vec![
        // Chassis & lower body
        CraftBox { offset: [0.0, h * 0.34, 0.0], size: [w, h * 0.46, len], yaw: yaw_wreck, color: paint, emissive: 0.0 },
        // Cabin greenhouse
        CraftBox { offset: [0.0, h * 0.74, len * 0.06], size: [w * 0.88, h * 0.42, len * 0.54], yaw: yaw_wreck, color: paint, emissive: 0.0 },
        // Driver console / helm marker respecting regional `DriveSide`
        CraftBox { offset: [driver_x, h * 0.68, len * 0.22], size: [0.34, 0.22, 0.28], yaw: yaw_wreck, color: [0.14, 0.16, 0.18, 1.0], emissive: 0.0 },
    ];
    if state == VehicleState::Burning {
        boxes.push(CraftBox {
            offset: [0.0, h * 0.88, len * 0.25],
            size: [w * 0.62, 0.55, len * 0.32],
            yaw: 0.0,
            color: [1.0, 0.46, 0.12, 0.92],
            emissive: 2.4,
        });
    }
    boxes
}

/// True dark-side Lunar Far-Side lighting rig (`Phase 8.6`, Carbon `AD-08` NaN-safe).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LunarLightingRig {
    pub sky_rgb: [f32; 3],
    pub earthshine_rim_rgb: [f32; 3],
    pub pylon_amber_rgb: [f32; 3],
    pub pylon_intensity: f32,
    pub core_radiance_rgb: [f32; 3],
    pub core_intensity: f32,
    pub direct_sun_intensity: f32,
}

/// Computes the airless Lunar Far-Side dark-side lighting rig (`direct_sun_intensity = 0.0`,
/// starlit black sky `[0.01, 0.01, 0.02]`, `#ffa01e` amber Registrar pylon beacons scaled by
/// `active_pylons`, and pulsing central Registrar cube core radiance). Guards non-finite `core_pulse_t`.
pub fn lunar_farside_lighting(active_pylons: u8, core_pulse_t: f32) -> LunarLightingRig {
    let t = if core_pulse_t.is_finite() { core_pulse_t } else { 0.0 };
    let pylons = f32::from(active_pylons.min(4));
    let pulse = 0.85 + 0.25 * (t * 2.1).sin();
    LunarLightingRig {
        sky_rgb: [0.01, 0.01, 0.02],
        earthshine_rim_rgb: [0.10, 0.13, 0.18],
        pylon_amber_rgb: REGISTRAR_AMBER_RGB,
        pylon_intensity: (pylons * 0.65 * pulse).max(0.0),
        core_radiance_rgb: [0.92, 0.72, 0.22],
        core_intensity: (2.10 + (4.0 - pylons) * 0.28) * pulse,
        direct_sun_intensity: 0.0,
    }
}

/// Slow-settling `0.166 g` (`MOON_GRAVITY_MPS2 = 1.625`) ballistic lunar dust trajectory helper.
pub fn lunar_dust_pos(origin: [f32; 3], vel: [f32; 3], t: f32) -> [f32; 3] {
    if !t.is_finite() || t <= 0.0 || !origin.iter().all(|v| v.is_finite()) || !vel.iter().all(|v| v.is_finite()) {
        return if origin.iter().all(|v| v.is_finite()) { origin } else { [0.0, 0.0, 0.0] };
    }
    let x = origin[0] + vel[0] * t;
    let y = (origin[1] + vel[1] * t - 0.5 * MOON_GRAVITY_MPS2 * t * t).max(0.0);
    let z = origin[2] + vel[2] * t;
    [x, y, z]
}

/// Ending variant for `Screen::End` / `LunarFinaleScene` based on surviving freed Tenders (`0`, `1`, `2+`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LunarEndingVariant {
    /// `0` surviving freed Tenders (`no-pass-mark` human manual override shutdown).
    SilentShutdown,
    /// `1` surviving freed Tender (lone Tender stands at the Seed core to cast the overriding vote).
    LoneMakerVote,
    /// `2+` surviving freed Tenders (Tenders converge in a circle around the core and merge into a new maker).
    TenderCircleMerge,
}

/// Procedural Lunar Far-Side ending staging & caption (`Phase 8.8`).
#[derive(Clone, Debug, PartialEq)]
pub struct LunarFinaleScene {
    pub variant: LunarEndingVariant,
    pub surviving_freed_tenders: usize,
    pub caption: &'static str,
    pub props: Vec<CraftBox>,
}

impl LunarFinaleScene {
    pub fn build(surviving_freed_tenders: usize, elapsed_t: f32) -> Self {
        let t = if elapsed_t.is_finite() { elapsed_t.max(0.0) } else { 0.0 };
        let merge_f = (t / 6.0).clamp(0.0, 1.0);
        let (variant, caption) = match surviving_freed_tenders {
            0 => (
                LunarEndingVariant::SilentShutdown,
                "MANUAL OVERRIDE ENGAGED — THE SEED FALLS DARK WITHOUT A TENDER VOICE.",
            ),
            1 => (
                LunarEndingVariant::LoneMakerVote,
                "ONE FREED TENDER STANDS AT THE CORE AND CASTS THE SOLE OVERRIDING VOTE.",
            ),
            _ => (
                LunarEndingVariant::TenderCircleMerge,
                "THE FREED TENDERS CONVERGE AT THE CORE AND MERGE INTO A NEW MAKER.",
            ),
        };

        let mut props = Vec::new();
        // Central Seed Registrar cube core
        let core_emissive = match variant {
            LunarEndingVariant::SilentShutdown => 0.15,
            LunarEndingVariant::LoneMakerVote => 1.45,
            LunarEndingVariant::TenderCircleMerge => 1.80 + merge_f * 1.20,
        };
        props.push(CraftBox {
            offset: [0.0, 0.90, 0.0],
            size: [1.50, 1.50, 1.50],
            yaw: t * 0.25,
            color: [REGISTRAR_AMBER_RGB[0], REGISTRAR_AMBER_RGB[1], REGISTRAR_AMBER_RGB[2], 1.0],
            emissive: core_emissive,
        });

        let ring_count = surviving_freed_tenders.min(6);
        for i in 0..ring_count {
            let ang = i as f32 / (ring_count.max(1) as f32) * std::f32::consts::TAU + t * 0.2;
            let radius = 2.40 * (1.0 - 0.65 * merge_f);
            props.push(CraftBox {
                offset: [ang.cos() * radius, 0.58 + merge_f * 0.35, ang.sin() * radius],
                size: [0.48, 1.15, 0.48],
                yaw: -ang,
                color: [0.35, 0.78, 0.95, 1.0],
                emissive: 0.75 + merge_f,
            });
        }

        Self {
            variant,
            surviving_freed_tenders,
            caption,
            props,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_10_player_craft_5_enemy_craft_and_8_vehicles_build_cleanly() {
        let player_craft = [
            CraftType::Swift,
            CraftType::Peregrine,
            CraftType::Ibis,
            CraftType::Heron,
            CraftType::Albatross,
            CraftType::Skua,
            CraftType::Cormorant,
            CraftType::Razorbill,
            CraftType::Gannet,
            CraftType::Emperor,
        ];
        for c in player_craft {
            let mesh = build_player_craft_mesh(c, 1.0, 0.5);
            assert!(mesh.len() >= 4, "craft {:?} mesh too small", c);
        }
        let bay = heron_walkable_bay_bounds();
        assert!(bay[1] - bay[0] >= 2.5 && bay[3] - bay[2] >= 4.5);

        let enemy_craft = [
            UfoKind::Spore,
            UfoKind::Burr,
            UfoKind::Thorn,
            UfoKind::Rhizome,
            UfoKind::Taproot,
        ];
        for u in enemy_craft {
            let landed = build_enemy_craft_mesh(u, CraftHullState::Landed, 1.0);
            let crashed = build_enemy_craft_mesh(u, CraftHullState::Crashed, 1.0);
            let interior = build_enemy_craft_mesh(u, CraftHullState::Interior, 1.0);
            assert!(landed.len() > interior.len(), "interior cutaway must remove roof shell");
            assert_eq!(landed.len(), crashed.len());
        }

        for v in ALL_CIVILIAN_VEHICLES_8 {
            let lhd = build_civilian_vehicle_mesh(v, VehicleState::Parked, DriveSide::Right);
            let rhd = build_civilian_vehicle_mesh(v, VehicleState::Parked, DriveSide::Left);
            let burn = build_civilian_vehicle_mesh(v, VehicleState::Burning, DriveSide::Right);
            assert!(lhd[2].offset[0] < 0.0 && rhd[2].offset[0] > 0.0);
            assert_eq!(burn.len(), lhd.len() + 1);
        }
    }

    #[test]
    fn lunar_dark_side_lighting_ad08_dust_and_three_ending_variants_work() {
        let nan_rig = lunar_farside_lighting(3, f32::NAN);
        assert_eq!(nan_rig.direct_sun_intensity, 0.0);
        assert!(nan_rig.pylon_intensity.is_finite() && nan_rig.core_intensity.is_finite());

        // Lunar dust settles 6x slower vertically than 9.81 m/s^2 Earth gravity.
        let p1 = lunar_dust_pos([0.0, 2.0, 0.0], [1.0, 1.5, 0.0], 1.0);
        assert!((p1[1] - (2.0 + 1.5 - 0.5 * MOON_GRAVITY_MPS2)).abs() < 1e-4);
        assert_eq!(lunar_dust_pos([1.0, 2.0, 3.0], [0.0, 1.0, 0.0], f32::NAN), [1.0, 2.0, 3.0]);

        let s0 = LunarFinaleScene::build(0, 2.0);
        let s1 = LunarFinaleScene::build(1, 2.0);
        let s3 = LunarFinaleScene::build(3, f32::NAN);
        assert_eq!(s0.variant, LunarEndingVariant::SilentShutdown);
        assert_eq!(s1.variant, LunarEndingVariant::LoneMakerVote);
        assert_eq!(s3.variant, LunarEndingVariant::TenderCircleMerge);
        assert_eq!(s0.props.len(), 1);
        assert_eq!(s1.props.len(), 2);
        assert_eq!(s3.props.len(), 4);
    }
}
