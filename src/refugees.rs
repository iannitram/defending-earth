//! Wave 26 — Package 6 freed aliens ("refugees") as squad soldiers and workshop harnesses.

use crate::data::{ArmorDef, Cat, ProductionBlueprint, ResearchTopic, Stats};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Species {
    #[default]
    Human,
    Tender,
    Lash,
    Regent,
}

impl Species {
    pub fn id(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Tender => "tender",
            Self::Lash => "lash",
            Self::Regent => "regent",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "tender" => Self::Tender,
            "lash" => Self::Lash,
            "regent" => Self::Regent,
            _ => Self::Human,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Human => "HUMAN",
            Self::Tender => "TENDER",
            Self::Lash => "LASH",
            Self::Regent => "REGENT",
        }
    }

    pub fn alien_kind_index(self) -> Option<usize> {
        match self {
            Self::Human => None,
            Self::Tender => Some(0),
            Self::Lash => Some(2),
            Self::Regent => Some(4),
        }
    }

    pub fn from_captive_kind(underwater: bool, kind: usize) -> Option<Self> {
        if underwater {
            return None;
        }
        match kind {
            0 => Some(Self::Tender),
            2 => Some(Self::Lash),
            4 => Some(Self::Regent),
            _ => None,
        }
    }
}

pub const CONTROL_REMOVAL_TECH_ID: &str = "CONTROL_REMOVAL";
pub const NO_WEAPON_SLOT: usize = usize::MAX;
pub const ARMOR_IDX_TENDER_HARNESS: u8 = 6;
pub const ARMOR_IDX_LASH_HARNESS: u8 = 7;
pub const ARMOR_IDX_REGENT_HARNESS: u8 = 8;
pub const TENDER_SENSE_RADIUS_SQ: i32 = 10;
pub const LASH_PARDON_EXTRA_TU: i32 = 12;

pub fn control_removal_research_topic() -> ResearchTopic {
    ResearchTopic {
        id: CONTROL_REMOVAL_TECH_ID,
        name: "CONTROL HARDWARE REMOVAL",
        game: 0,
        points: 260,
        prereqs: &["STUDY_TENDER", "LATTICE"],
        category: "Biology",
        description: "Cutting the Registrar's receiver out of a living captive without stopping the nervous system underneath.",
        unlocks: "Holding Block: Free Captive; Workshop: Refugee Harnesses",
    }
}

pub fn refugee_harness_armors() -> [ArmorDef; 3] {
    [
        ArmorDef {
            name: "TENDER HARNESS",
            front: 22,
            side: 18,
            rear: 14,
            under: 10,
            armor_class: 1,
            weight: 4,
            underwater: false,
            unlock: 0,
            color: [0.50, 0.48, 0.40],
        },
        ArmorDef {
            name: "LASH HARNESS",
            front: 36,
            side: 28,
            rear: 24,
            under: 18,
            armor_class: 2,
            weight: 7,
            underwater: false,
            unlock: 0,
            color: [0.44, 0.46, 0.38],
        },
        ArmorDef {
            name: "REGENT HARNESS",
            front: 32,
            side: 26,
            rear: 22,
            under: 16,
            armor_class: 2,
            weight: 6,
            underwater: false,
            unlock: 0,
            color: [0.48, 0.44, 0.46],
        },
    ]
}

pub fn refugee_harness_blueprints() -> [ProductionBlueprint; 3] {
    [
        ProductionBlueprint {
            id: "TENDER_HARNESS",
            name: "TENDER HARNESS",
            game: 0,
            tech_req: CONTROL_REMOVAL_TECH_ID,
            engineer_hours: 180,
            cost: 8_000,
            structure: 1,
            power: 0,
            slag: 0,
            desc: "Canvas and cut-Spine harness tailored for a freed Tender.",
        },
        ProductionBlueprint {
            id: "LASH_HARNESS",
            name: "LASH HARNESS",
            game: 0,
            tech_req: CONTROL_REMOVAL_TECH_ID,
            engineer_hours: 260,
            cost: 12_000,
            structure: 2,
            power: 0,
            slag: 0,
            desc: "Segmented trunk harness tailored for a freed Lash.",
        },
        ProductionBlueprint {
            id: "REGENT_HARNESS",
            name: "REGENT HARNESS",
            game: 0,
            tech_req: CONTROL_REMOVAL_TECH_ID,
            engineer_hours: 280,
            cost: 14_000,
            structure: 2,
            power: 1,
            slag: 0,
            desc: "Mantle collar-shield tailored for a freed Regent.",
        },
    ]
}

pub fn species_starting_stats(sp: Species) -> Stats {
    match sp {
        Species::Human => Stats {
            tu: 54,
            stamina: 60,
            health: 38,
            bravery: 45,
            reactions: 45,
            firing: 52,
            throwing: 58,
            strength: 40,
            psi_skill: 0,
            psi_strength: 50,
        },
        Species::Tender => Stats {
            tu: 68,
            stamina: 65,
            health: 28,
            bravery: 40,
            reactions: 64,
            firing: 48,
            throwing: 52,
            strength: 24,
            psi_skill: 18,
            psi_strength: 68,
        },
        Species::Lash => Stats {
            tu: 56,
            stamina: 70,
            health: 54,
            bravery: 55,
            reactions: 52,
            firing: 82,
            throwing: 50,
            strength: 58,
            psi_skill: 0,
            psi_strength: 55,
        },
        Species::Regent => Stats {
            tu: 52,
            stamina: 58,
            health: 40,
            bravery: 65,
            reactions: 50,
            firing: 30,
            throwing: 35,
            strength: 32,
            psi_skill: 38,
            psi_strength: 60,
        },
    }
}

pub fn can_species_equip_armor(sp: Species, idx: u8, uw: bool) -> bool {
    match sp {
        Species::Human => {
            if uw {
                (3..=5).contains(&idx)
            } else {
                idx <= 2
            }
        }
        Species::Tender => !uw && (idx == 0 || idx == ARMOR_IDX_TENDER_HARNESS),
        Species::Lash => !uw && (idx == 0 || idx == ARMOR_IDX_LASH_HARNESS),
        Species::Regent => !uw && (idx == 0 || idx == ARMOR_IDX_REGENT_HARNESS),
    }
}

pub fn can_species_use_weapon(sp: Species, name: &str, cat: Cat) -> bool {
    match sp {
        Species::Human => true,
        Species::Regent => false,
        Species::Tender => {
            matches!(cat, Cat::Pistol | Cat::Heal | Cat::Grenade)
                || name.eq_ignore_ascii_case("ARC STYLUS")
        }
        Species::Lash => {
            matches!(cat, Cat::Rifle | Cat::Heavy | Cat::Pistol)
                || name.eq_ignore_ascii_case("ARC CUTTER")
        }
    }
}

pub fn lash_shot_tu_with_pardon(base_tu: i32, mask: u64, tgt: usize) -> (i32, u64, bool) {
    if tgt < 64 {
        let b = 1u64 << tgt;
        if mask & b == 0 {
            return (base_tu + LASH_PARDON_EXTRA_TU, mask | b, true);
        }
    }
    (base_tu, mask, false)
}

pub fn tender_senses_unit(
    a: (i32, i32),
    b: (i32, i32),
    psi: i32,
    kind: Option<usize>,
) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    dx * dx + dy * dy <= TENDER_SENSE_RADIUS_SQ * TENDER_SENSE_RADIUS_SQ
        && (psi > 0 || matches!(kind, Some(4..=6)))
}

pub fn can_free_captive(
    tech: bool,
    uw: bool,
    kind: usize,
    studied: bool,
    cur: i32,
    berths: i32,
) -> Result<Species, &'static str> {
    if !tech {
        return Err("CONTROL HARDWARE REMOVAL research required");
    }
    if studied {
        return Err("Captive already consumed by live study");
    }
    if cur >= berths {
        return Err("REFUGEE QUARTERS berth required");
    }
    Species::from_captive_kind(uw, kind).ok_or("Species cannot be freed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn species_roundtrip_and_captive_mapping() {
        for s in [Species::Human, Species::Tender, Species::Lash, Species::Regent] {
            assert_eq!(Species::from_id(s.id()), s);
        }
        assert_eq!(Species::from_captive_kind(false, 0), Some(Species::Tender));
        assert_eq!(Species::from_captive_kind(false, 2), Some(Species::Lash));
        assert_eq!(Species::from_captive_kind(false, 4), Some(Species::Regent));
        assert_eq!(Species::from_captive_kind(false, 3), None);
        assert_eq!(Species::from_captive_kind(true, 0), None);
    }

    #[test]
    fn catalog_additions_match_indices() {
        assert_eq!(control_removal_research_topic().id, CONTROL_REMOVAL_TECH_ID);
        assert_eq!(refugee_harness_armors().len(), 3);
        assert_eq!(refugee_harness_blueprints().len(), 3);
    }

    #[test]
    fn species_stats_and_equipment_permissions() {
        assert_eq!(species_starting_stats(Species::Tender).health, 28);
        assert_eq!(species_starting_stats(Species::Lash).firing, 82);
        assert_eq!(species_starting_stats(Species::Regent).psi_strength, 60);
        assert_eq!(species_starting_stats(Species::Regent).psi_skill, 38);
        assert!(can_species_equip_armor(Species::Tender, ARMOR_IDX_TENDER_HARNESS, false));
        assert!(!can_species_equip_armor(Species::Human, ARMOR_IDX_TENDER_HARNESS, false));
        assert!(!can_species_use_weapon(Species::Regent, "SERVICE RIFLE", Cat::Rifle));
        assert!(can_species_use_weapon(Species::Tender, "ARC STYLUS", Cat::Melee));
        assert!(can_species_use_weapon(Species::Lash, "ARC CUTTER", Cat::Melee));
    }

    #[test]
    fn lash_pardon_and_tender_sense_and_free_gate() {
        let (t1, m, a1) = lash_shot_tu_with_pardon(20, 0, 5);
        assert!(a1 && t1 == 32);
        assert!(!lash_shot_tu_with_pardon(20, m, 5).2);

        assert!(tender_senses_unit((0, 0), (6, 6), 0, Some(5)));
        assert!(!tender_senses_unit((0, 0), (12, 0), 50, Some(4)));

        assert_eq!(can_free_captive(true, false, 2, false, 0, 2), Ok(Species::Lash));
        assert!(can_free_captive(true, false, 0, true, 0, 2).is_err());
        assert!(can_free_captive(false, false, 0, false, 0, 2).is_err());
        assert!(can_free_captive(true, false, 0, false, 2, 2).is_err());
    }
}
