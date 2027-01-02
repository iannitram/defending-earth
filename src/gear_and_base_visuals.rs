//! Wave 38 (`Phase 6`): Procedural 3D multi-box meshes & 2D vector icon primitives across all four
//! equipment design steps (`Issue`, `Adapted`, `EnemyTool`, `Derived`), covering all 34 weapons,
//! 6 human armours + 3 freed-refugee harnesses (`ARMORS[0..=8]`), 8 materials/ordnance items,
//! `Q68` `--lights off` legacy lamp ground-square retirement, and the living base interior
//! staff activity generator (including darkened emergency-amber sparking sabotage states).

use crate::data::FacilityType;

/// Equipment design lineage step (`ART_BIBLE.md` / `Phase 6`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesignStep {
    /// Human standard-issue ballistic, dive, and field ordnance (`Step 1`).
    Issue,
    /// Human frames adapted around Spine/Nacre or cored/cavitation barrels (`Step 2`).
    Adapted,
    /// Captured Registrar arc/pressure tools and intact machine cores (`Step 3`).
    EnemyTool,
    /// Late-war human-alien hybrid derived frames, lances, and launchers (`Step 4`).
    Derived,
}

impl DesignStep {
    pub const fn label(self) -> &'static str {
        match self {
            DesignStep::Issue => "ISSUE",
            DesignStep::Adapted => "ADAPTED",
            DesignStep::EnemyTool => "ENEMY_TOOL",
            DesignStep::Derived => "DERIVED",
        }
    }

    pub const fn primary_rgba(self) -> [f32; 4] {
        match self {
            DesignStep::Issue => [0.28, 0.31, 0.34, 1.0],
            DesignStep::Adapted => [0.46, 0.44, 0.36, 1.0],
            DesignStep::EnemyTool => [0.48, 0.42, 0.30, 1.0],
            DesignStep::Derived => [0.22, 0.36, 0.42, 1.0],
        }
    }

    pub const fn accent_rgba(self) -> [f32; 4] {
        match self {
            DesignStep::Issue => [0.58, 0.62, 0.66, 1.0],
            DesignStep::Adapted => [0.82, 0.78, 0.62, 1.0],
            DesignStep::EnemyTool => [1.00, 0.627, 0.118, 1.0], // #ffa01e Registrar amber
            DesignStep::Derived => [0.784, 0.902, 0.118, 1.0],  // #c8e61e Glow lime
        }
    }
}

/// Window-free 3D procedural box primitive (offset & full size in metres, yaw in radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GearBox {
    pub offset: [f32; 3],
    pub size: [f32; 3],
    pub yaw: f32,
    pub color: [f32; 4],
    pub emissive: f32,
}

/// Window-free 2D normalized `[0.0, 1.0]` vector icon rectangle primitive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: [f32; 4],
}

/// Classifies any weapon, armour, harness, salvage material, or tactical ordnance item into its
/// `DesignStep` (`Issue`, `Adapted`, `EnemyTool`, or `Derived`).
pub fn design_step_for_item(name: &str) -> DesignStep {
    let upper = name.trim().to_ascii_uppercase();
    if upper.contains("BROODER CUBE CORE")
        || upper.contains("LATHE SPHERE CORE")
        || upper == "SPINE"
        || upper == "GLOW"
        || upper == "SLAG"
        || upper == "NACRE"
        || upper == "BRINE"
        || upper.contains("STYLUS")
        || upper.contains("ARC CUTTER")
        || upper.contains("ARC TORCH")
        || upper.contains("PRESSURE AWL")
        || upper.contains("PRESSURE BORE")
        || upper.contains("PRESSURE RAM")
    {
        DesignStep::EnemyTool
    } else if upper.contains("SEALED FRAME")
        || upper.contains("DEEP FRAME")
        || upper.contains("REGENT HARNESS")
        || upper.contains("ARC RIFLE")
        || upper.contains("ARC LANCE")
        || upper.contains("ARC PROJECTOR")
        || upper.contains("SLAG")
        || upper.contains("BREACHER")
        || upper.contains("STUN LAUNCHER")
        || upper.contains("COMBAT STIM")
    {
        DesignStep::Derived
    } else if upper.contains("SPINE CARRIER")
        || upper.contains("NACRE DIVE RIG")
        || upper.contains("TENDER HARNESS")
        || upper.contains("LASH HARNESS")
        || upper.contains("CORED")
        || upper.contains("CAV ")
        || upper.contains("NEUTRALISING SPRAY")
    {
        DesignStep::Adapted
    } else {
        DesignStep::Issue
    }
}

/// Builds a procedural 3D multi-box weapon mesh tailored to the weapon's category and `DesignStep`.
pub fn build_weapon_mesh(weapon_name: &str) -> Vec<GearBox> {
    let upper = weapon_name.trim().to_ascii_uppercase();
    let step = design_step_for_item(&upper);
    let body = step.primary_rgba();
    let acc = step.accent_rgba();
    let glow = match step {
        DesignStep::Issue => 0.0,
        DesignStep::Adapted => 0.35,
        DesignStep::EnemyTool => 1.25,
        DesignStep::Derived => 1.50,
    };

    if upper.contains("KNIFE") || upper.contains("ROD") || upper.contains("STYLUS") || upper.contains("AWL") {
        vec![
            GearBox { offset: [0.0, 0.0, -0.06], size: [0.03, 0.035, 0.12], yaw: 0.0, color: body, emissive: 0.0 },
            GearBox { offset: [0.0, 0.0, 0.09], size: [0.015, 0.025, 0.20], yaw: 0.0, color: acc, emissive: glow },
        ]
    } else if upper.contains("PISTOL") {
        vec![
            GearBox { offset: [0.0, -0.04, -0.04], size: [0.032, 0.09, 0.045], yaw: -0.18, color: body, emissive: 0.0 },
            GearBox { offset: [0.0, 0.02, 0.03], size: [0.036, 0.045, 0.18], yaw: 0.0, color: body, emissive: 0.0 },
            GearBox { offset: [0.0, 0.03, 0.08], size: [0.020, 0.018, 0.10], yaw: 0.0, color: acc, emissive: glow },
        ]
    } else if upper.contains("LAUNCHER") || upper.contains("CANNON") || upper.contains("TORCH") || upper.contains("RAM") {
        vec![
            GearBox { offset: [0.0, 0.0, -0.18], size: [0.085, 0.11, 0.26], yaw: 0.0, color: body, emissive: 0.0 },
            GearBox { offset: [0.0, 0.01, 0.14], size: [0.075, 0.075, 0.42], yaw: 0.0, color: body, emissive: 0.0 },
            GearBox { offset: [0.0, -0.06, 0.02], size: [0.045, 0.09, 0.055], yaw: 0.0, color: acc, emissive: 0.0 },
            GearBox { offset: [0.0, 0.05, 0.16], size: [0.035, 0.025, 0.28], yaw: 0.0, color: acc, emissive: glow },
        ]
    } else if upper.contains("HEAVY") || upper.contains("LANCE") {
        vec![
            GearBox { offset: [0.0, -0.01, -0.22], size: [0.055, 0.095, 0.24], yaw: 0.0, color: body, emissive: 0.0 },
            GearBox { offset: [0.0, 0.01, 0.06], size: [0.062, 0.082, 0.34], yaw: 0.0, color: body, emissive: 0.0 },
            GearBox { offset: [0.0, 0.015, 0.36], size: [0.028, 0.028, 0.32], yaw: 0.0, color: acc, emissive: glow },
            GearBox { offset: [0.0, -0.07, 0.05], size: [0.046, 0.10, 0.075], yaw: 0.0, color: acc, emissive: 0.0 },
        ]
    } else {
        // Rifles, Shotguns, Dive Rifles, Arc Cutters, Pressure Bores
        vec![
            GearBox { offset: [0.0, -0.01, -0.18], size: [0.044, 0.082, 0.20], yaw: 0.0, color: body, emissive: 0.0 },
            GearBox { offset: [0.0, 0.01, 0.05], size: [0.048, 0.068, 0.28], yaw: 0.0, color: body, emissive: 0.0 },
            GearBox { offset: [0.0, 0.015, 0.28], size: [0.022, 0.022, 0.22], yaw: 0.0, color: acc, emissive: glow },
            GearBox { offset: [0.0, -0.06, 0.06], size: [0.034, 0.085, 0.052], yaw: 0.12, color: acc, emissive: 0.0 },
        ]
    }
}

/// Builds a 2D vector silhouette icon (`[0, 1]` coordinates) for a weapon.
pub fn build_weapon_icon(weapon_name: &str) -> Vec<IconRect> {
    let upper = weapon_name.trim().to_ascii_uppercase();
    let step = design_step_for_item(&upper);
    let body = step.primary_rgba();
    let acc = step.accent_rgba();
    if upper.contains("PISTOL") {
        vec![
            IconRect { x: 0.28, y: 0.34, w: 0.42, h: 0.14, color: body },
            IconRect { x: 0.30, y: 0.48, w: 0.13, h: 0.22, color: body },
            IconRect { x: 0.46, y: 0.37, w: 0.22, h: 0.05, color: acc },
        ]
    } else if upper.contains("KNIFE") || upper.contains("STYLUS") || upper.contains("AWL") || upper.contains("ROD") {
        vec![
            IconRect { x: 0.20, y: 0.46, w: 0.22, h: 0.09, color: body },
            IconRect { x: 0.42, y: 0.47, w: 0.38, h: 0.06, color: acc },
        ]
    } else {
        vec![
            IconRect { x: 0.12, y: 0.42, w: 0.20, h: 0.14, color: body },
            IconRect { x: 0.32, y: 0.38, w: 0.36, h: 0.15, color: body },
            IconRect { x: 0.68, y: 0.42, w: 0.22, h: 0.06, color: acc },
            IconRect { x: 0.44, y: 0.53, w: 0.09, h: 0.17, color: acc },
        ]
    }
}

/// Canonical names for all 9 `ARMORS` slots (`0..=5` human armours, `6..=8` freed-refugee harnesses).
pub const ARMOR_VISUAL_NAMES: [&str; 9] = [
    "COMBAT UNIFORM",
    "SPINE CARRIER",
    "SEALED FRAME",
    "DIVE RIG",
    "NACRE DIVE RIG",
    "DEEP FRAME",
    "TENDER HARNESS",
    "LASH HARNESS",
    "REGENT HARNESS",
];

/// Builds a procedural 3D torso/pauldron/collar/pack mesh for `ARMORS[armor_idx]` (`0..=8`).
pub fn build_armor_mesh(armor_idx: usize) -> Vec<GearBox> {
    let idx = armor_idx.min(ARMOR_VISUAL_NAMES.len() - 1);
    let step = design_step_for_item(ARMOR_VISUAL_NAMES[idx]);
    let primary = step.primary_rgba();
    let accent = step.accent_rgba();
    match idx {
        // 0: COMBAT UNIFORM
        0 => vec![
            GearBox { offset: [0.0, 1.08, 0.0], size: [0.38, 0.44, 0.24], yaw: 0.0, color: primary, emissive: 0.0 },
            GearBox { offset: [0.0, 0.88, 0.0], size: [0.39, 0.08, 0.25], yaw: 0.0, color: accent, emissive: 0.0 },
        ],
        // 1: SPINE CARRIER
        1 => vec![
            GearBox { offset: [0.0, 1.08, 0.0], size: [0.40, 0.44, 0.26], yaw: 0.0, color: primary, emissive: 0.0 },
            GearBox { offset: [0.0, 1.10, 0.14], size: [0.30, 0.32, 0.05], yaw: 0.0, color: accent, emissive: 0.0 },
            GearBox { offset: [0.0, 1.10, -0.14], size: [0.28, 0.30, 0.05], yaw: 0.0, color: accent, emissive: 0.0 },
        ],
        // 2: SEALED FRAME
        2 => vec![
            GearBox { offset: [0.0, 1.10, 0.0], size: [0.44, 0.48, 0.30], yaw: 0.0, color: primary, emissive: 0.0 },
            GearBox { offset: [-0.25, 1.28, 0.0], size: [0.14, 0.14, 0.26], yaw: 0.0, color: accent, emissive: 0.25 },
            GearBox { offset: [0.25, 1.28, 0.0], size: [0.14, 0.14, 0.26], yaw: 0.0, color: accent, emissive: 0.25 },
            GearBox { offset: [0.0, 1.14, -0.18], size: [0.28, 0.34, 0.12], yaw: 0.0, color: primary, emissive: 0.0 },
        ],
        // 3: DIVE RIG
        3 => vec![
            GearBox { offset: [0.0, 1.08, 0.0], size: [0.40, 0.45, 0.26], yaw: 0.0, color: [0.18, 0.30, 0.38, 1.0], emissive: 0.0 },
            GearBox { offset: [-0.09, 1.12, -0.17], size: [0.10, 0.36, 0.10], yaw: 0.0, color: accent, emissive: 0.0 },
            GearBox { offset: [0.09, 1.12, -0.17], size: [0.10, 0.36, 0.10], yaw: 0.0, color: accent, emissive: 0.0 },
        ],
        // 4: NACRE DIVE RIG
        4 => vec![
            GearBox { offset: [0.0, 1.09, 0.0], size: [0.42, 0.46, 0.28], yaw: 0.0, color: [0.24, 0.38, 0.42, 1.0], emissive: 0.0 },
            GearBox { offset: [0.0, 1.12, 0.15], size: [0.32, 0.34, 0.05], yaw: 0.0, color: [0.76, 0.84, 0.80, 1.0], emissive: 0.2 },
            GearBox { offset: [0.0, 1.12, -0.18], size: [0.26, 0.36, 0.12], yaw: 0.0, color: accent, emissive: 0.0 },
        ],
        // 5: DEEP FRAME
        5 => vec![
            GearBox { offset: [0.0, 1.10, 0.0], size: [0.46, 0.50, 0.32], yaw: 0.0, color: primary, emissive: 0.0 },
            GearBox { offset: [-0.26, 1.28, 0.0], size: [0.15, 0.16, 0.28], yaw: 0.0, color: accent, emissive: 0.4 },
            GearBox { offset: [0.26, 1.28, 0.0], size: [0.15, 0.16, 0.28], yaw: 0.0, color: accent, emissive: 0.4 },
            GearBox { offset: [0.0, 1.44, 0.0], size: [0.30, 0.12, 0.30], yaw: 0.0, color: primary, emissive: 0.0 },
        ],
        // 6: TENDER HARNESS (compact botanical caretaker spine cradle, non-human geometry)
        6 => vec![
            GearBox { offset: [0.0, 0.78, 0.0], size: [0.34, 0.30, 0.28], yaw: 0.0, color: primary, emissive: 0.0 },
            GearBox { offset: [0.0, 0.84, -0.15], size: [0.24, 0.22, 0.08], yaw: 0.0, color: accent, emissive: 0.35 },
            GearBox { offset: [-0.18, 0.82, 0.04], size: [0.06, 0.18, 0.16], yaw: 0.0, color: accent, emissive: 0.0 },
            GearBox { offset: [0.18, 0.82, 0.04], size: [0.06, 0.18, 0.16], yaw: 0.0, color: accent, emissive: 0.0 },
        ],
        // 7: LASH HARNESS (tall asymmetric sniper brace & recoil spine)
        7 => vec![
            GearBox { offset: [0.0, 1.12, 0.0], size: [0.36, 0.48, 0.24], yaw: 0.0, color: primary, emissive: 0.0 },
            GearBox { offset: [0.20, 1.30, 0.04], size: [0.12, 0.18, 0.22], yaw: 0.14, color: accent, emissive: 0.3 },
            GearBox { offset: [0.0, 1.16, -0.14], size: [0.12, 0.44, 0.08], yaw: 0.0, color: accent, emissive: 0.0 },
        ],
        // 8: REGENT HARNESS (psi-resonator collar & floating spine plates, unarmed caster profile)
        _ => vec![
            GearBox { offset: [0.0, 1.14, 0.0], size: [0.40, 0.48, 0.26], yaw: 0.0, color: primary, emissive: 0.0 },
            GearBox { offset: [0.0, 1.42, -0.04], size: [0.38, 0.14, 0.24], yaw: 0.0, color: accent, emissive: 0.85 },
            GearBox { offset: [-0.24, 1.24, 0.0], size: [0.08, 0.26, 0.20], yaw: 0.0, color: accent, emissive: 0.5 },
            GearBox { offset: [0.24, 1.24, 0.0], size: [0.08, 0.26, 0.20], yaw: 0.0, color: accent, emissive: 0.5 },
        ],
    }
}

/// Builds a 2D vector icon for `ARMORS[armor_idx]` (`0..=8`).
pub fn build_armor_icon(armor_idx: usize) -> Vec<IconRect> {
    let idx = armor_idx.min(ARMOR_VISUAL_NAMES.len() - 1);
    let step = design_step_for_item(ARMOR_VISUAL_NAMES[idx]);
    let primary = step.primary_rgba();
    let accent = step.accent_rgba();
    if idx >= 6 {
        // Non-human refugee harness silhouette
        vec![
            IconRect { x: 0.28, y: 0.30, w: 0.44, h: 0.40, color: primary },
            IconRect { x: 0.22, y: 0.24, w: 0.14, h: 0.20, color: accent },
            IconRect { x: 0.64, y: 0.24, w: 0.14, h: 0.20, color: accent },
        ]
    } else {
        vec![
            IconRect { x: 0.26, y: 0.24, w: 0.48, h: 0.52, color: primary },
            IconRect { x: 0.34, y: 0.32, w: 0.32, h: 0.24, color: accent },
        ]
    }
}

/// Canonical 8 materials & tactical ordnance items for Phase 6 visual coverage.
pub const MATERIAL_AND_ORDNANCE_ITEMS_8: [&str; 8] = [
    "SPINE",
    "GLOW",
    "SLAG",
    "BROODER CUBE CORE",
    "LATHE SPHERE CORE",
    "NEUTRALISING SPRAY",
    "SKY FLARE",
    "COMBAT STIM",
];

/// Builds a procedural 3D pickup/bench mesh for salvage materials and tactical ordnance.
pub fn build_material_or_ordnance_mesh(item_name: &str) -> Vec<GearBox> {
    let upper = item_name.trim().to_ascii_uppercase();
    match upper.as_str() {
        "SPINE" | "NACRE" => vec![
            GearBox { offset: [0.0, 0.06, 0.0], size: [0.22, 0.10, 0.14], yaw: 0.2, color: [0.76, 0.72, 0.60, 1.0], emissive: 0.0 },
            GearBox { offset: [0.0, 0.12, 0.0], size: [0.16, 0.06, 0.08], yaw: -0.15, color: [0.88, 0.84, 0.72, 1.0], emissive: 0.15 },
        ],
        "GLOW" | "BRINE" => vec![
            GearBox { offset: [0.0, 0.10, 0.0], size: [0.14, 0.20, 0.14], yaw: 0.0, color: [0.24, 0.28, 0.30, 1.0], emissive: 0.0 },
            GearBox { offset: [0.0, 0.10, 0.0], size: [0.10, 0.14, 0.10], yaw: 0.0, color: [0.784, 0.902, 0.118, 1.0], emissive: 1.8 },
        ],
        "SLAG" => vec![
            GearBox { offset: [0.0, 0.07, 0.0], size: [0.20, 0.14, 0.18], yaw: 0.35, color: [0.32, 0.22, 0.16, 1.0], emissive: 0.0 },
            GearBox { offset: [0.02, 0.11, -0.01], size: [0.10, 0.08, 0.10], yaw: 0.8, color: [0.96, 0.48, 0.14, 1.0], emissive: 1.1 },
        ],
        "BROODER CUBE CORE" => vec![
            GearBox { offset: [0.0, 0.14, 0.0], size: [0.24, 0.24, 0.24], yaw: 0.0, color: [0.22, 0.20, 0.18, 1.0], emissive: 0.0 },
            GearBox { offset: [0.0, 0.14, 0.0], size: [0.16, 0.16, 0.16], yaw: 0.785, color: [1.0, 0.627, 0.118, 1.0], emissive: 2.2 },
        ],
        "LATHE SPHERE CORE" => vec![
            GearBox { offset: [0.0, 0.15, 0.0], size: [0.22, 0.22, 0.22], yaw: 0.0, color: [0.46, 0.50, 0.54, 1.0], emissive: 0.4 },
            GearBox { offset: [0.0, 0.15, 0.0], size: [0.18, 0.18, 0.18], yaw: 0.52, color: [1.0, 0.627, 0.118, 1.0], emissive: 2.4 },
            GearBox { offset: [0.0, 0.15, 0.0], size: [0.26, 0.05, 0.26], yaw: 0.25, color: [0.784, 0.902, 0.118, 1.0], emissive: 1.4 },
        ],
        "NEUTRALISING SPRAY" => vec![
            GearBox { offset: [0.0, 0.12, 0.0], size: [0.12, 0.24, 0.12], yaw: 0.0, color: [0.24, 0.54, 0.58, 1.0], emissive: 0.0 },
            GearBox { offset: [0.0, 0.26, 0.03], size: [0.06, 0.05, 0.10], yaw: 0.0, color: [0.82, 0.88, 0.90, 1.0], emissive: 0.0 },
        ],
        "SKY FLARE" => vec![
            GearBox { offset: [0.0, 0.11, 0.0], size: [0.09, 0.22, 0.09], yaw: 0.0, color: [0.76, 0.36, 0.14, 1.0], emissive: 0.0 },
            GearBox { offset: [0.0, 0.23, 0.0], size: [0.10, 0.04, 0.10], yaw: 0.0, color: [1.0, 0.86, 0.42, 1.0], emissive: 1.6 },
        ],
        "COMBAT STIM" => vec![
            GearBox { offset: [0.0, 0.08, 0.0], size: [0.06, 0.16, 0.06], yaw: 0.0, color: [0.22, 0.34, 0.38, 1.0], emissive: 0.0 },
            GearBox { offset: [0.0, 0.10, 0.0], size: [0.04, 0.08, 0.07], yaw: 0.0, color: [0.35, 0.92, 0.68, 1.0], emissive: 1.3 },
        ],
        _ => {
            let step = design_step_for_item(&upper);
            vec![
                GearBox { offset: [0.0, 0.08, 0.0], size: [0.14, 0.14, 0.14], yaw: 0.0, color: step.primary_rgba(), emissive: 0.0 },
                GearBox { offset: [0.0, 0.16, 0.0], size: [0.08, 0.04, 0.08], yaw: 0.0, color: step.accent_rgba(), emissive: 0.5 },
            ]
        }
    }
}

/// Builds a 2D vector icon for salvage materials and tactical ordnance.
pub fn build_material_or_ordnance_icon(item_name: &str) -> Vec<IconRect> {
    let step = design_step_for_item(item_name);
    vec![
        IconRect { x: 0.30, y: 0.26, w: 0.40, h: 0.48, color: step.primary_rgba() },
        IconRect { x: 0.38, y: 0.36, w: 0.24, h: 0.24, color: step.accent_rgba() },
    ]
}

/// `Q68` cleanup: retires the legacy `--lights off` (`g.dbg_lights == 2`) flat glowing ground square
/// now that all soldiers carry physical chest-mounted lamp housings. Always returns `false`.
pub const fn should_draw_legacy_lamp_ground_square(_dynamic_lights_on: bool) -> bool {
    false
}

/// Personnel category rendered inside a living base facility cutaway.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaseStaffRole {
    Soldier,
    Scientist,
    Engineer,
    Refugee,
}

/// Deterministic animated staff/ambient activity marker inside a 6×6 base facility cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BaseModuleActivity {
    pub role: BaseStaffRole,
    pub local_pos: [f32; 3],
    pub yaw: f32,
    pub action_tag: &'static str,
    pub light_rgb: [f32; 3],
    pub sparking: bool,
}

/// Emergency darkened amber lighting RGB (`#ffa01e` dimmed) used when a module is sabotaged (`disabled_days > 0`).
pub const SABOTAGED_EMERGENCY_AMBER_RGB: [f32; 3] = [0.98, 0.56, 0.10];

/// Generates deterministic living base interior activities for `ftype`.
/// When `sabotaged` is `true`, switches the module to darkened emergency-amber lighting with sparking
/// repair points instead of normal work routines. Guards non-finite `tick` values.
pub fn base_module_activities(
    ftype: FacilityType,
    staff_count: usize,
    sabotaged: bool,
    tick: f32,
) -> Vec<BaseModuleActivity> {
    let t = if tick.is_finite() { tick } else { 0.0 };
    let (default_role, normal_action, normal_light) = match ftype {
        FacilityType::Laboratory | FacilityType::SigintStation => (
            BaseStaffRole::Scientist,
            "ANALYSING_SPECIMEN",
            [0.36, 0.84, 0.96],
        ),
        FacilityType::Workshop | FacilityType::Hangar | FacilityType::ScrubRoom => (
            BaseStaffRole::Engineer,
            "FABRICATING_RIG",
            [0.94, 0.74, 0.32],
        ),
        FacilityType::RefugeeQuarters => (
            BaseStaffRole::Refugee,
            "TENDING_QUARTERS",
            [0.56, 0.86, 0.52],
        ),
        _ => (
            BaseStaffRole::Soldier,
            "PATROL_AND_DRILL",
            [0.72, 0.82, 0.90],
        ),
    };

    if sabotaged {
        let spark_pulse = ((t * 5.5).sin() > 0.15) || staff_count == 0;
        return vec![BaseModuleActivity {
            role: BaseStaffRole::Engineer,
            local_pos: [0.0, 0.0, 0.0],
            yaw: (t * 0.5).rem_euclid(std::f32::consts::TAU),
            action_tag: "EMERGENCY_DAMAGE_CONTROL",
            light_rgb: SABOTAGED_EMERGENCY_AMBER_RGB,
            sparking: spark_pulse,
        }];
    }

    let count = staff_count.clamp(1, 6);
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let phase = t * 0.8 + idx as f32 * 1.37;
        let x = (phase.cos() * 1.35).clamp(-2.0, 2.0);
        let z = (phase.sin() * 1.15).clamp(-2.0, 2.0);
        let yaw = (-phase.sin()).atan2(phase.cos());
        out.push(BaseModuleActivity {
            role: default_role,
            local_pos: [x, 0.0, z],
            yaw,
            action_tag: normal_action,
            light_rgb: normal_light,
            sparking: false,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{ARMORS, GameData};

    #[test]
    fn all_weapons_armors_and_materials_produce_non_empty_meshes_and_icons() {
        let data = GameData::load();
        assert_eq!(data.weapons.len(), 34);
        for w in &data.weapons {
            let mesh = build_weapon_mesh(w.name);
            let icon = build_weapon_icon(w.name);
            assert!(!mesh.is_empty(), "empty mesh for weapon {}", w.name);
            assert!(!icon.is_empty(), "empty icon for weapon {}", w.name);
        }

        assert_eq!(ARMORS.len(), 9);
        for idx in 0..ARMORS.len() {
            let mesh = build_armor_mesh(idx);
            let icon = build_armor_icon(idx);
            assert!(mesh.len() >= 2, "armor idx {} mesh too small", idx);
            assert!(icon.len() >= 2, "armor idx {} icon too small", idx);
        }

        for item in MATERIAL_AND_ORDNANCE_ITEMS_8 {
            let mesh = build_material_or_ordnance_mesh(item);
            let icon = build_material_or_ordnance_icon(item);
            assert!(mesh.len() >= 2, "item {} mesh too small", item);
            assert_eq!(icon.len(), 2, "item {} icon mismatch", item);
        }

        assert_eq!(design_step_for_item("SERVICE RIFLE"), DesignStep::Issue);
        assert_eq!(design_step_for_item("CORED RIFLE"), DesignStep::Adapted);
        assert_eq!(design_step_for_item("BROODER CUBE CORE"), DesignStep::EnemyTool);
        assert_eq!(design_step_for_item("SEALED FRAME"), DesignStep::Derived);
    }

    #[test]
    fn q68_retires_legacy_lamp_ground_square_and_base_activities_handle_sabotage_and_nan() {
        assert!(!should_draw_legacy_lamp_ground_square(true));
        assert!(!should_draw_legacy_lamp_ground_square(false));

        let lab = base_module_activities(FacilityType::Laboratory, 3, false, 1.25);
        assert_eq!(lab.len(), 3);
        assert_eq!(lab[0].role, BaseStaffRole::Scientist);
        assert!(!lab[0].sparking);

        let sab = base_module_activities(FacilityType::Workshop, 4, true, f32::NAN);
        assert_eq!(sab.len(), 1);
        assert_eq!(sab[0].light_rgb, SABOTAGED_EMERGENCY_AMBER_RGB);
        assert_eq!(sab[0].action_tag, "EMERGENCY_DAMAGE_CONTROL");
        assert!(sab[0].local_pos[0].is_finite() && sab[0].yaw.is_finite());
    }
}
