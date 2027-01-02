//! Pure, window-free visual specification and pose/clip binding module
//! for all 10 active surface creatures plus the kind=11 Human Worker.

pub const ACTIVE_SURFACE_CREATURE_KINDS: [usize; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 9, 10];
pub const RESERVED_TRESTLE_KIND: usize = 8;
pub const HUMAN_WORKER_KIND: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreaturePose {
    Idle,
    Walk,
    Attack,
    WorkExposed,
    BuriedSign,
    Stunned,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceCreatureVisualSpec {
    pub kind: usize,
    pub name: &'static str,
    pub scale_sheet_id: &'static str,
    pub dem_asset_path: &'static str,
    pub footprint_squares: (u8, u8),
    pub height_m: f32,
    pub has_registrar_hardware: bool,
    pub has_foliage_clumps: bool,
    pub emissive_rgb: [f32; 3],
    pub clips: &'static [&'static str],
}

const CLIPS_BASE: &[&str] = &["idle", "walk", "attack", "stunned", "dead"];
const CLIPS_WORK: &[&str] = &["idle", "walk", "attack", "work_exposed", "stunned", "dead"];
const CLIPS_BURROW: &[&str] = &["idle", "walk", "attack", "buried_sign", "stunned", "dead"];

pub fn surface_creature_visual_spec(kind: usize) -> Option<SurfaceCreatureVisualSpec> {
    match kind {
        0 => Some(SurfaceCreatureVisualSpec {
            kind: 0,
            name: "Tender",
            scale_sheet_id: "SC-00-TENDER",
            dem_asset_path: "assets/creatures/tender.dem",
            footprint_squares: (1, 1),
            height_m: 1.15,
            has_registrar_hardware: false,
            has_foliage_clumps: false,
            emissive_rgb: [0.35, 0.78, 0.95],
            clips: CLIPS_BASE,
        }),
        1 => Some(SurfaceCreatureVisualSpec {
            kind: 1,
            name: "Kite",
            scale_sheet_id: "SC-01-KITE",
            dem_asset_path: "assets/creatures/kite.dem",
            footprint_squares: (1, 1),
            height_m: 1.90,
            has_registrar_hardware: false,
            has_foliage_clumps: false,
            emissive_rgb: [0.42, 0.86, 0.92],
            clips: CLIPS_BASE,
        }),
        2 => Some(SurfaceCreatureVisualSpec {
            kind: 2,
            name: "Lash",
            scale_sheet_id: "SC-02-LASH",
            dem_asset_path: "assets/creatures/lash.dem",
            footprint_squares: (1, 2),
            height_m: 1.05,
            has_registrar_hardware: false,
            has_foliage_clumps: true,
            emissive_rgb: [0.85, 0.62, 0.25],
            clips: CLIPS_BASE,
        }),
        3 => Some(SurfaceCreatureVisualSpec {
            kind: 3,
            name: "Maul",
            scale_sheet_id: "SC-03-MAUL",
            dem_asset_path: "assets/creatures/maul.dem",
            footprint_squares: (2, 2),
            height_m: 3.50,
            has_registrar_hardware: true,
            has_foliage_clumps: false,
            emissive_rgb: [0.95, 0.45, 0.14],
            clips: CLIPS_BASE,
        }),
        4 => Some(SurfaceCreatureVisualSpec {
            kind: 4,
            name: "Regent",
            scale_sheet_id: "SC-04-REGENT",
            dem_asset_path: "assets/creatures/regent.dem",
            footprint_squares: (1, 1),
            height_m: 2.15,
            has_registrar_hardware: true,
            has_foliage_clumps: false,
            emissive_rgb: [0.92, 0.68, 0.28],
            clips: CLIPS_BASE,
        }),
        5 => Some(SurfaceCreatureVisualSpec {
            kind: 5,
            name: "Brooder",
            scale_sheet_id: "SC-05-BROODER",
            dem_asset_path: "assets/creatures/brooder.dem",
            footprint_squares: (1, 1),
            height_m: 2.30,
            has_registrar_hardware: true,
            has_foliage_clumps: false,
            emissive_rgb: [0.784, 0.902, 0.118],
            clips: CLIPS_WORK,
        }),
        6 => Some(SurfaceCreatureVisualSpec {
            kind: 6,
            name: "Lathe",
            scale_sheet_id: "SC-06-LATHE",
            dem_asset_path: "assets/creatures/lathe.dem",
            footprint_squares: (2, 2),
            height_m: 2.40,
            has_registrar_hardware: true,
            has_foliage_clumps: false,
            emissive_rgb: [0.96, 0.62, 0.16],
            clips: CLIPS_WORK,
        }),
        7 => Some(SurfaceCreatureVisualSpec {
            kind: 7,
            name: "Gorger",
            scale_sheet_id: "SC-07-GORGER",
            dem_asset_path: "assets/creatures/gorger.dem",
            footprint_squares: (1, 5),
            height_m: 2.60,
            has_registrar_hardware: false,
            has_foliage_clumps: false,
            emissive_rgb: [0.80, 0.36, 0.18],
            clips: CLIPS_BURROW,
        }),
        9 => Some(SurfaceCreatureVisualSpec {
            kind: 9,
            name: "Bloat",
            scale_sheet_id: "SC-09-BLOAT",
            dem_asset_path: "assets/creatures/bloat.dem",
            footprint_squares: (1, 1),
            height_m: 1.50,
            has_registrar_hardware: false,
            has_foliage_clumps: false,
            emissive_rgb: [0.84, 0.30, 0.24],
            clips: CLIPS_BASE,
        }),
        10 => Some(SurfaceCreatureVisualSpec {
            kind: 10,
            name: "Cinder",
            scale_sheet_id: "SC-10-CINDER",
            dem_asset_path: "assets/creatures/cinder.dem",
            footprint_squares: (1, 1),
            height_m: 0.78,
            has_registrar_hardware: false,
            has_foliage_clumps: false,
            emissive_rgb: [0.98, 0.42, 0.08],
            clips: CLIPS_BASE,
        }),
        _ => None,
    }
}

pub fn human_worker_visual_spec() -> SurfaceCreatureVisualSpec {
    SurfaceCreatureVisualSpec {
        kind: HUMAN_WORKER_KIND,
        name: "Human Worker",
        scale_sheet_id: "SC-11-WORKER",
        dem_asset_path: "assets/creatures/human_worker.dem",
        footprint_squares: (1, 1),
        height_m: 1.80,
        has_registrar_hardware: true,
        has_foliage_clumps: false,
        emissive_rgb: [0.58, 0.52, 0.44],
        clips: CLIPS_BASE,
    }
}

pub fn resolve_creature_pose(
    alive: bool,
    is_stun_ko: bool,
    buried: bool,
    work_turns: u8,
    moving: bool,
    attacking: bool,
) -> CreaturePose {
    if !alive {
        CreaturePose::Dead
    } else if is_stun_ko {
        CreaturePose::Stunned
    } else if buried {
        CreaturePose::BuriedSign
    } else if work_turns > 0 {
        CreaturePose::WorkExposed
    } else if attacking {
        CreaturePose::Attack
    } else if moving {
        CreaturePose::Walk
    } else {
        CreaturePose::Idle
    }
}

pub fn clip_name_for_pose(pose: CreaturePose) -> &'static str {
    match pose {
        CreaturePose::Idle => "idle",
        CreaturePose::Walk => "walk",
        CreaturePose::Attack => "attack",
        CreaturePose::WorkExposed => "work_exposed",
        CreaturePose::BuriedSign => "buried_sign",
        CreaturePose::Stunned => "stunned",
        CreaturePose::Dead => "dead",
    }
}

pub fn cinder_side_m(growth: u8) -> f32 {
    let t = (growth.min(5) as f32 / 5.0).clamp(0.0, 1.0);
    0.55 + 0.45 * t
}

pub fn maul_has_intact_stake(spike_intact: bool, is_wild: bool) -> bool {
    spike_intact && !is_wild
}

pub fn buried_heave_offset(time_s: f32) -> f32 {
    0.035 + 0.025 * (time_s * 1.15).sin()
}

pub fn buried_dust_wisp_alpha(time_s: f32) -> f32 {
    let phase = time_s.rem_euclid(4.0);
    if phase < 1.2 {
        let u = phase / 1.2;
        (u * std::f32::consts::PI).sin().max(0.0) * 0.55
    } else {
        0.0
    }
}

/// Second-pass silhouette and material constraints codified from
/// `source_assets/blender/creatures/VERDICTS.md` (Wave 51).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CreatureSecondPassRules {
    pub kind: usize,
    /// Minimum limb read thickness in metres from the tactical camera (Regent >= 0.10 m).
    pub min_limb_thickness_m: f32,
    /// Minimum PBR matte roughness floor (Lash >= 0.78 to avoid shiny reptile hide).
    pub matte_roughness_min: f32,
    /// Tender: rounded asymmetric sensory plate, no avian beak.
    pub non_beak_head_plate: bool,
    /// Gorger: beveled dry-riverbed stone slab read.
    pub stone_beveled_plates: bool,
    /// Kite: organic tensioned membrane with curved wing spars (no straight metal struts).
    pub curved_wing_spars: bool,
    /// Bloat: off-center pale seam, zero central cyclops eye.
    pub asymmetric_non_eye_patch: bool,
    /// Maul: asymmetric collar lens & stake (no sword-hilt crossguard).
    pub asymmetric_collar_lens_stake: bool,
    /// Optional strict bounding-side cap in metres (Cinder <= 1.00 m across all growth 0..=255).
    pub max_side_cap_m: Option<f32>,
}

/// Returns the second-pass `VERDICTS.md` visual rules for any active surface creature `kind`.
pub fn creature_second_pass_rules(kind: usize) -> Option<CreatureSecondPassRules> {
    if !ACTIVE_SURFACE_CREATURE_KINDS.contains(&kind) {
        return None;
    }
    let (min_limb_thickness_m, matte_roughness_min) = match kind {
        4 => (0.10, 0.55), // Regent: >= 10 cm minimum leg read
        2 => (0.06, 0.78), // Lash: matte botanical hide >= 0.78
        _ => (0.05, 0.55),
    };
    Some(CreatureSecondPassRules {
        kind,
        min_limb_thickness_m,
        matte_roughness_min,
        non_beak_head_plate: kind == 0,
        stone_beveled_plates: kind == 7,
        curved_wing_spars: kind == 1,
        asymmetric_non_eye_patch: kind == 9,
        asymmetric_collar_lens_stake: kind == 3,
        max_side_cap_m: if kind == 10 { Some(1.00) } else { None },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ten_surface_creatures_present_and_well_formed() {
        assert_eq!(ACTIVE_SURFACE_CREATURE_KINDS.len(), 10);
        for &kind in &ACTIVE_SURFACE_CREATURE_KINDS {
            let spec = surface_creature_visual_spec(kind).expect("active surface creature");
            assert_eq!(spec.kind, kind);
            assert!(spec.dem_asset_path.starts_with("assets/creatures/"));
            assert!(spec.height_m > 0.0);
            assert!(spec.clips.contains(&"idle"));
        }
        assert!(surface_creature_visual_spec(RESERVED_TRESTLE_KIND).is_none());
    }

    #[test]
    fn cinder_zero_registrar_hardware_and_pose_precedence() {
        let cinder = surface_creature_visual_spec(10).unwrap();
        assert!(!cinder.has_registrar_hardware);
        assert!((cinder_side_m(0) - 0.55).abs() < 1e-4);
        assert!((cinder_side_m(5) - 1.00).abs() < 1e-4);
        assert_eq!(human_worker_visual_spec().kind, 11);
        assert_eq!(
            resolve_creature_pose(true, false, true, 1, true, true),
            CreaturePose::BuriedSign
        );
        assert_eq!(
            resolve_creature_pose(true, false, false, 2, true, false),
            CreaturePose::WorkExposed
        );
    }

    #[test]
    fn wave_51_second_pass_verdict_rules_and_cinder_cap() {
        let tender = creature_second_pass_rules(0).unwrap();
        assert!(tender.non_beak_head_plate);

        let kite = creature_second_pass_rules(1).unwrap();
        assert!(kite.curved_wing_spars);

        let lash_spec = surface_creature_visual_spec(2).unwrap();
        let lash = creature_second_pass_rules(2).unwrap();
        assert!(lash.matte_roughness_min >= 0.78);
        assert!(lash_spec.has_foliage_clumps);

        let maul = creature_second_pass_rules(3).unwrap();
        assert!(maul.asymmetric_collar_lens_stake);

        let regent = creature_second_pass_rules(4).unwrap();
        assert!(regent.min_limb_thickness_m >= 0.10);

        let gorger = creature_second_pass_rules(7).unwrap();
        assert!(gorger.stone_beveled_plates);

        let bloat = creature_second_pass_rules(9).unwrap();
        assert!(bloat.asymmetric_non_eye_patch);

        let cinder = creature_second_pass_rules(10).unwrap();
        assert_eq!(cinder.max_side_cap_m, Some(1.00));
        for g in 0u8..=255 {
            assert!(
                cinder_side_m(g) <= 1.00 + 1e-6,
                "cinder growth {} exceeded 1.00 m cap: {}",
                g,
                cinder_side_m(g)
            );
        }
        assert!(creature_second_pass_rules(RESERVED_TRESTLE_KIND).is_none());
    }
}
