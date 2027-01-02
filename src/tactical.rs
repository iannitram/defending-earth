#![allow(clippy::approx_constant)]
use macroquad::prelude::*;
use crate::ui::{self, *};
use crate::{data::Month, Game, MissionSpec, Screen};
use crate::data::*;
use crate::{gfx, sky};
use crate::dice::Dice;

pub const TW: i32 = 26;
pub const TH: i32 = 26;
pub const TILE: f32 = 2.0;
/// Rule distances stay at 1.65 m per square until a dedicated rules slice moves them to 2.0 m.
pub const RULE_SQUARE_M: f32 = 1.65;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase { Player, Alien, Victory, Defeat }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side { Player, Alien, Wild, Civilian }

/// Non-lethal choking stun added at turn start when standing in a Bloat cloud (to settle).
pub const CHOKE_STUN_PER_TURN: i32 = 6;
/// Radius in squares blanketed by a Bloat's choking gas burst (to settle).
pub const BLOAT_BURST_RADIUS: f32 = 2.5;
/// Minimum smoke and choke density added near the rim of a Bloat burst (to settle).
pub const BLOAT_CLOUD_MIN: u8 = 10;
/// Peak smoke and choke density added at the centre of a Bloat burst (to settle).
pub const BLOAT_CLOUD_PEAK: u8 = 15;
/// Accuracy penalty applied to a Lash indirect shot spotted through a Kite (to settle).
pub const LASH_SPOTTED_PENALTY: i32 = -15;
/// Maximum distance in squares for a Lash indirect shot spotted through a Kite (to settle).
pub const LASH_SPOTTED_MAX_RANGE: i32 = RANGE_RIFLE + 4;
/// Footstep proximity radius in squares that unburies a lurking Gorger with zero dice (to settle).
pub const GORGER_SENSE_RADIUS: i32 = 2;
/// Time-unit cost of activating a HANDHELD RADAR or HANDHELD SONAR sweep (to settle).
pub const RADAR_SCAN_TU: i32 = 15;
/// Detection radius in squares of a HANDHELD RADAR or HANDHELD SONAR sweep (to settle).
pub const RADAR_SCAN_RADIUS: i32 = 9;
/// Starting hit points of a Maul's Registrar control spike (to settle).
pub const MAUL_SPIKE_HP: u8 = 18;
/// Minimum spike damage dealt by any rear-arc hit on a spiked Maul (to settle).
pub const MAUL_SPIKE_MIN_REAR_HIT: u8 = 6;
/// Maximum range in squares of a Maul's magma blast (to settle).
pub const MAUL_MAGMA_RANGE: i32 = 7;
/// Heat explosion power of a Maul's magma blast (to settle).
pub const MAUL_MAGMA_POWER: i32 = 44;
/// Time-unit cost of a Maul's magma blast (to settle).
pub const MAUL_MAGMA_TU: i32 = 28;
/// Corpse-scent radius in squares within which an unengaged Maul walks to feed (to settle).
pub const MAUL_FEED_RADIUS: i32 = 3;
/// Half-turn starting time units of a newly calved Cinder (to settle).
pub const CINDER_BIRTH_TU: f32 = 38.0;
/// Bonus max_hp and current hp gained per corpse meal eaten by a Cinder (to settle).
pub const CINDER_GROWTH_HP: i32 = 8;
/// Bonus natural melee power gained per corpse meal eaten by a Cinder (to settle).
pub const CINDER_GROWTH_MELEE: i32 = 6;
/// Minimum Tile.fire level left behind as a Cinder rolls or fights (to settle).
pub const CINDER_TRAIL_FIRE: u8 = 3;

/// Per-unit status block for species abilities and field conditions (Packages 1c & 4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreatureStatus {
    pub dazed: u8,
    pub dazed_turn: bool,
    pub marked_by_kite: bool,
    pub melt: u8,
    pub buried: bool,
    pub fullness: u8,
    pub work_turns: u8,
    pub spike_intact: bool,
    pub spike_hp: u8,
    pub growth: u8,
    pub burst_done: bool,
    pub consumed: bool,
    pub killed_by_explosion: bool,
    pub ordered_to_craft: bool,
    pub stim_doses_used: u8,
}

impl CreatureStatus {
    /// True while daze stacks remain (`dazed > 0`) or throughout a turn that started while dazed (`dazed_turn`).
    pub fn blocks_overwatch(&self) -> bool {
        self.dazed > 0 || self.dazed_turn
    }
}

pub fn initial_creature_status(underwater: bool, alien_kind: usize) -> CreatureStatus {
    let is_maul = !underwater && alien_kind == 3;
    let is_gorger = !underwater && alien_kind == 7;
    CreatureStatus {
        buried: is_gorger,
        spike_intact: is_maul,
        spike_hp: if is_maul { MAUL_SPIKE_HP } else { 0 },
        ..CreatureStatus::default()
    }
}

/// Summary returned by pure window-free `Battle::resolve_withdraw` (Package 1a-2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WithdrawSummary {
    pub boarded: Vec<usize>,
    pub left_behind: Vec<usize>,
    pub taken: Vec<usize>,
}

// Package 2a & 2d named close-quarters and battlefield loot constants (tuned via `--bench`).
pub const SHOTGUN_PELLETS: u32 = 5;
pub const RANGE_SHOTGUN: i32 = 5;
pub const SHOTGUN_PENALTY_PER_SQUARE: i32 = 6;

pub const BASE_WRECK_SPINE: i32 = 4;
pub const BASE_RAID_SPINE: i32 = 2;
pub const BASE_CORE_GLOW: i32 = 3;
pub const BASE_RAID_GLOW: i32 = 2;
pub const GLOW_PER_POOL_TILE: i32 = 2;
pub const SPINE_PER_ORGANIC_CORPSE: i32 = 1;
pub const SPINE_PER_MACHINE_WRECK: i32 = 3;
pub const SLAG_MAUL_EMPTY: i32 = 1;
pub const SLAG_MAUL_PER_FULLNESS: i32 = 1;
pub const SLAG_MAUL_MAX: i32 = 4;
pub const SLAG_CINDER_PER_FULLNESS: i32 = 1;
pub const SLAG_CINDER_MAX: i32 = 2;
pub const GORGER_MEAT_PER_CORPSE: i32 = 4;

/// Real battlefield salvage recovered on tactical victory (Package 2d).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BattleLoot {
    pub spine_or_nacre: i32,
    pub glow_or_brine: i32,
    pub slag: i32,
    pub gorger_meat: i32,
    pub pool_tiles_collected: u32,
    pub corpses_by_kind: [u32; 12],
    pub intact_brooder_cores: u32,
    pub intact_lathe_cores: u32,
}

/// Maps `(underwater, alien_kind)` to the fixed-order species corpse/wreck item name (`50..=60` land, `50..=58` sea).
/// Settled `Q70` morale penalty for fear of the dark when unsteadied by light.
pub const FEAR_DARK_MORALE_LOSS: i32 = 8;
/// Settled `Q70` hand-flare steadying radius in grid squares (`14.0 m` on `2.0 m` grid).
pub const HAND_FLARE_STEADY_SQUARES: i32 = 7;
/// Settled `Q70` firelight steadying radius in grid squares (`12.0 m` on `2.0 m` grid).
pub const FIRE_STEADY_SQUARES: i32 = 6;
/// Settled `Q72` non-alien surface human worker species slot.
pub const ALIEN_KIND_HUMAN_WORKER: usize = 11;

/// Settled `Q70` fear-of-the-dark light steadying tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightSteadying {
    None,
    Half,
    Full,
}

/// Returns the fear-of-the-dark morale loss after applying the `Q70` steadying multiplier:
/// `Full` -> `0%`, `Half` -> `50%`, `None` -> `100%`.
pub fn fear_of_dark_morale_loss(base_loss: i32, steadying: LightSteadying) -> i32 {
    match steadying {
        LightSteadying::Full => 0,
        LightSteadying::Half => base_loss / 2,
        LightSteadying::None => base_loss,
    }
}

/// Warehouse live-captive item name for a species slot.
/// Explicitly returns `None` for non-capturable machines/wilds (`3, 6, 8, 10`) and for
/// `kind = 11` Human Workers, guarding against `50 + 11 = 61` (`LIVE TENDER`) and `61 + 11 = 72` (`SPINE`).
pub fn captive_item_name(underwater: bool, kind: usize) -> Option<&'static str> {
    if underwater {
        match kind {
            0 => Some("LIVE FATHOM"),
            1 => Some("LIVE WADER"),
            2 => Some("LIVE MANTLE"),
            3 => Some("LIVE DEACON"),
            4 => Some("LIVE BELL"),
            5 => Some("LIVE SILT"),
            7 => Some("LIVE WREATH"),
            8 => Some("LIVE HULK"),
            _ => None,
        }
    } else {
        match kind {
            0 => Some("LIVE TENDER"),
            1 => Some("LIVE KITE"),
            2 => Some("LIVE LASH"),
            4 => Some("LIVE REGENT"),
            5 => Some("LIVE BROODER"),
            7 => Some("LIVE GORGER"),
            9 => Some("LIVE BLOAT"),
            _ => None,
        }
    }
}

/// Debrief outcome record for a `kind = 11` human worker (never a warehouse item).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerResolution {
    pub worker_name: String,
    pub lost_soldier_id: Option<usize>,
    pub stunned: bool,
}

/// Reconciles `kind = 11` human worker outcomes against `lost_soldiers` for debrief.
/// Matches by `lost_soldier_id` (`entry.id == id`, falling back to slice index or exact `name`).
/// Returns `(workers_stunned, workers_killed)`. Never produces any warehouse item.
pub fn apply_worker_resolutions_to_lost_soldiers(
    lost_soldiers: &mut [LostSoldier],
    resolutions: &[WorkerResolution],
) -> (u32, u32) {
    let mut stunned_count: u32 = 0;
    let mut killed_count: u32 = 0;
    for res in resolutions {
        if res.stunned {
            stunned_count += 1;
        } else {
            killed_count += 1;
        }
        let target = if let Some(id) = res.lost_soldier_id {
            if let Some(pos) = lost_soldiers.iter().position(|e| e.id == id) {
                Some(pos)
            } else if id < lost_soldiers.len() {
                Some(id)
            } else {
                None
            }
        } else {
            lost_soldiers
                .iter()
                .position(|e| e.worker_stunned_recovery.is_none() && e.name == res.worker_name)
        };
        if let Some(idx) = target {
            lost_soldiers[idx].worker_stunned_recovery = Some(res.stunned);
        }
    }
    (stunned_count, killed_count)
}

pub fn corpse_item_name(underwater: bool, kind: usize) -> Option<&'static str> {
    if underwater {
        match kind {
            0 => Some("FATHOM CORPSE"),
            1 => Some("WADER CORPSE"),
            2 => Some("MANTLE CORPSE"),
            3 => Some("DEACON CORPSE"),
            4 => Some("BELL CORPSE"),
            5 => Some("SILT CORPSE"),
            6 => Some("LAMP WRECK"),
            7 => Some("WREATH CORPSE"),
            8 => Some("HULK CORPSE"),
            _ => None,
        }
    } else {
        match kind {
            0 => Some("TENDER CORPSE"),
            1 => Some("KITE CORPSE"),
            2 => Some("LASH CORPSE"),
            3 => Some("MAUL CORPSE"),
            4 => Some("REGENT CORPSE"),
            5 => Some("BROODER CORPSE"),
            6 => Some("LATHE WRECK"),
            7 => Some("GORGER CORPSE"),
            8 => Some("TRESTLE WRECK"),
            9 => Some("BLOAT CORPSE"),
            10 => Some("CINDER CORPSE"),
            _ => None,
        }
    }
}

pub fn is_machine_wreck_kind(underwater: bool, kind: usize) -> bool {
    let _ = underwater;
    matches!(kind, 6 | 8)
}

/// Full post-battle roster resolution distinguishing returned survivors, soldiers lost alive, KIA, and loot (Packages 1a-2 & 2d).
#[derive(Clone, Debug, Default)]
pub struct PostBattleOutcome {
    pub victory: bool,
    pub withdrawn: bool,
    pub kills: u32,
    pub kia: u32,
    pub lost: u32,
    pub live_captured: Vec<CapturedAlienSpec>,
    pub deployed_survivors: Vec<usize>,
    pub lost_alive: Vec<(usize, LostKind)>,
    pub loot: BattleLoot,
    pub workers_stunned: u32,
    pub workers_killed: u32,
    pub worker_resolutions: Vec<WorkerResolution>,
}

#[derive(Clone)]
pub struct Tile {
    pub h: i32,
    pub kind: u8,
    pub obstacle: u8,
    pub obstacle_hp: i32,
    pub smoke: u8,
    pub fire: u8,
    pub pool: u8,
    pub scorched: bool,
    pub visible: bool,
    pub explored: bool,
}

impl Tile {
    /// Ordinary smoke density in `0..=15` (lower nibble of `Tile::smoke`).
    pub const fn smoke_density(&self) -> u8 {
        self.smoke & 0x0F
    }
    /// Bloat choking-cloud density in `0..=15` (upper nibble of `Tile::smoke`).
    /// Ordinary smoke grenades and fire smoke keep `choke() == 0`.
    pub const fn choke(&self) -> u8 {
        self.smoke >> 4
    }
    pub fn set_smoke_density(&mut self, smoke: u8) {
        self.smoke = (self.smoke & 0xF0) | smoke.min(15);
    }
    pub fn set_choke(&mut self, choke: u8) {
        self.smoke = (self.smoke & 0x0F) | (choke.min(15) << 4);
    }
    pub fn set_smoke_and_choke(&mut self, smoke: u8, choke: u8) {
        self.smoke = smoke.min(15) | (choke.min(15) << 4);
    }
    /// Total sight-blocking cloud density (`smoke_density + choke`, `0..=30`; `>= 18` blocks sight/LOF).
    pub const fn cloud_density(&self) -> i32 {
        (self.smoke & 0x0F) as i32 + (self.smoke >> 4) as i32
    }
}

#[derive(Clone)]
pub struct Unit {
    pub side: Side,
    pub orig_side: Side,
    pub x: f32,
    pub y: f32,
    pub facing: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub tu: f32,
    pub max_tu: f32,
    pub acc: i32,
    pub throwing: i32,
    pub reactions: i32,
    pub armor: u8,
    /// Armour class: the column this unit uses in the 14-column
    /// damage-modifier table for its campaign.
    pub armor_class: u8,
    /// Current front/left/right/rear/under armour values.
    /// They wear down as they absorb hits.
    pub armor_cur: [i32; 5],
    /// Morale, 0..=100, starting at 100.
    pub morale: i32,
    /// Bravery modifier (`11 - bravery / 10`).
    pub bravery_mod: i32,
    /// Psi strength and skill, used by the psi attack roll.
    pub psi_strength: i32,
    pub psi_skill: i32,
    pub stun: i32,
    pub weapon: usize,
    pub ammo: i32,
    pub spare: i32,
    pub kneeling: bool,
    pub alive: bool,
    pub path: Vec<(i32, i32)>,
    pub anim_phase: f32,
    pub muzzle: f32,
    pub hit_flash: f32,
    pub death_t: f32,
    pub name: String,
    pub rank: u8,
    pub look: Look,
    pub alien_kind: usize,
    pub grenades: u8,
    pub smoke_grenades: u8,
    pub medkits: u8,
    pub has_knife: bool,
    pub has_scanner: bool,
    pub wounds: i32,
    pub soldier_idx: usize,
    pub kills: u32,
    pub kills_by_kind: [u32; 12],
    pub times_panicked: u32,
    pub shot_flash: f32,
    pub moved_this_turn: f32,
    /// Flag retained for the HUD/save shape; there is no
    /// one-attempt-per-turn cap (reaction shots chain while TU lasts).
    pub reaction_used: bool,
    pub mind_controlled: bool,
    /// True when placed on OVERWATCH to answer enemy movement with snap reaction fire.
    pub overwatch: bool,
    /// Per-creature and status-condition block (Package 1c).
    pub status: CreatureStatus,
    /// Settled `Q70`: copied from `SoldierHistory::fear` for HEARTH soldiers; `None` otherwise.
    pub unit_fear: Option<Fear>,
    /// Settled `Q70`: true when this unit fears fire (`Fear::Fire` soldier or fire-fearing creature).
    pub fears_fire: bool,
    /// Settled `Q70`: set when a fear morale penalty triggers so post-battle sets `fear_seen = true`.
    pub fear_triggered: bool,
    /// Settled `Q72`: optional `LostSoldier.id` linked to a `kind = 11` human worker.
    pub worker_lost_id: Option<usize>,
    /// Package 6 (`Wave 26`): squad operative species (`Human` or freed `Tender`/`Lash`/`Regent`).
    pub unit_species: crate::refugees::Species,
    /// Package 6 (`Wave 26`): bitmask of hostile targets already pardoned (+12 TU) by a freed Lash this battle.
    pub lash_pardon_mask: u64,
    /// Wave 28: Batch `1..=3` Human Worker state (disguise, cling, revealed).
    pub worker_state: crate::signposts::WorkerUnitState,
    /// Wave 28 / 31: copied from `SoldierHistory::strength` for HEARTH soldiers (`Empath` reveal).
    pub unit_strength: Option<Strength>,
    /// Wave 31: active `CitationKind` perks (`Ranger`, `Breacher`, `Guardian`, `Ghost`).
    pub unit_citations: Vec<CitationKind>,
    /// Wave 31: squadmate indices healed by this unit (`Guardian` protective shot).
    pub healed_allies: Vec<usize>,
    pub ranger_free_ow_used: bool,
    pub breached_door_this_turn: bool,
    pub breacher_free_shot_used: bool,
    pub guardian_shot_used: bool,
    /// Drawing only: interpolated position while playing back a resolved move.
    pub(super) vis_pos: Option<(f32, f32)>,
    /// Drawing only: interpolated facing while playing back a resolved move.
    pub(super) vis_facing: Option<f32>,
    /// Drawing only: reaction shots queued to play as visual movement reaches each square.
    pub(super) vis_reactions: Vec<((i32, i32), usize, Vec<ShotEvent>)>,
}

impl Unit {
    pub(super) fn draw_xy(&self) -> (f32, f32) {
        self.vis_pos.unwrap_or((self.x, self.y))
    }
    pub(super) fn draw_facing(&self) -> f32 {
        self.vis_facing.unwrap_or(self.facing)
    }
    pub(super) fn draw_alive(&self) -> bool {
        self.alive || !self.path.is_empty()
    }
    /// True when non-lethal stun damage has knocked this unit unconscious (`hp > 0 && stun >= max_hp`).
    pub fn is_stun_knockout(&self) -> bool {
        self.hp > 0 && self.stun >= self.max_hp
    }
    /// True when this unit is a deployed Joint Task Force HEARTH soldier (`orig_side == Side::Player`).
    /// Only Hearth soldiers map back to `Game.soldiers[self.soldier_idx]`.
    pub fn is_hearth_soldier(&self) -> bool {
        self.orig_side == Side::Player
    }
    /// True when this unit is a civilian bystander (`orig_side == Side::Civilian`).
    pub fn is_civilian(&self) -> bool {
        self.orig_side == Side::Civilian
    }

    /// True for genuine civilians or unrevealed Batch-3 disguised Human Workers.
    pub fn is_effective_civilian(&self) -> bool {
        self.is_civilian() || (self.worker_state.disguised_as_civilian && !self.worker_state.revealed)
    }
    /// True when this unit is a non-human alien or wild species (`Side::Alien` or `Side::Wild` origin).
    pub fn is_alien_species(&self) -> bool {
        matches!(self.orig_side, Side::Alien | Side::Wild)
    }
    /// True when this unit belongs to a non-Hearth alien/wild creature roster (invariant under Reach `Take`).
    pub fn is_alien_roster(&self) -> bool {
        self.is_alien_species()
    }
    /// True when `Side::Player` targeting, melee, Reach, and HUD hover treat this unit as a hostile (`Side::Alien` or `Side::Wild`).
    pub fn is_player_hostile(&self) -> bool {
        matches!(self.side, Side::Alien | Side::Wild)
    }
}

#[derive(Clone)]
pub enum Effect {
    Tracer { a: Vec3, b: Vec3, color: Color, t: f32, life: f32 },
    Explosion { p: Vec3, t: f32, life: f32, radius: f32 },
    Flash { p: Vec3, t: f32, life: f32, color: Color, size: f32 },
    Text { p: Vec3, text: String, color: Color, t: f32, life: f32 },
    Debris { p: Vec3, v: Vec3, color: Color, t: f32, life: f32 },
}

pub struct SelfTest {
    pub output_path: String,
    pub t: f32,
    pub stage: u32,
    pub move_start: (f32, f32),
    pub move_dist: f32,
    pub shots_fired: u32,
    pub hits: u32,
    pub steps: Vec<(String, bool, String)>,
}
impl SelfTest {
    pub fn new(output_path: String) -> Self {
        Self { output_path, t: 0.0, stage: 0, move_start: (5.0, 12.0), move_dist: 0.0, shots_fired: 0, hits: 0, steps: Vec::new() }
    }
}


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShotMode { Auto, Snap, Aimed }
impl ShotMode {
    pub fn idx(self) -> usize { match self { ShotMode::Auto => 0, ShotMode::Snap => 1, ShotMode::Aimed => 2 } }
    pub fn label(self) -> &'static str { match self { ShotMode::Auto => "AUTO", ShotMode::Snap => "SNAP", ShotMode::Aimed => "AIMED" } }
}

pub struct Battle {
    /// This battle's rule dice (every draw logged). Built from the campaign seed and the battle's number.
    pub dice: Dice,
    /// Visual dice: tracer scatter, debris, animation phase. Never logged, never a rule.
    pub fx: Rng,
    pub tiles: Vec<Tile>,
    pub units: Vec<Unit>,
    pub selected: usize,
    pub mode: ShotMode,
    pub phase: Phase,
    pub turn: u32,
    pub hover: (i32, i32),
    pub cam_yaw: f32,
    pub cam_zoom: f32,
    pub cam_pan: Vec2,
    pub effects: Vec<Effect>,
    pub log: Vec<(String, Color, f32)>,
    pub mission: MissionSpec,
    pub underwater: bool,
    pub biome: u8,
    pub weather: u8,
    pub weather_desc: String,
    pub sun_dir: Vec3,
    pub sun_col: Color,
    pub ambient: f32,
    pub fog_col: Color,
    pub time: f32,
    pub alien_timer: f32,
    pub alien_step: usize,
    pub end_timer: f32,
    pub shots_fired: u32,
    pub hits: u32,
    pub reaction_shots: u32,
    pub pending_reaction: Option<usize>,
    pub lmb_press: f32,
    pub rmb_press: f32,
    pub input_armed: bool,
    pub hud_health: bool,
    pub hud_ammo: bool,
    pub hud_objective: bool,
    pub selftest: bool,
    pub target_alien: Option<usize>,
    pub show_help: bool,
    pub last_click: f32,
    pub move_tiles: Vec<(i32, i32)>,
    pub screen_flash: f32,
    pub victory_applied: bool,
    pub end_turn_clicked: bool,
    pub fire_clicked: bool,
    pub reload_clicked: bool,
    pub kneel_clicked: bool,
    pub grenade_clicked: bool,
    pub smoke_clicked: bool,
    pub medkit_clicked: bool,
    pub melee_clicked: bool,
    pub inventory_open: bool,
    pub inventory_selected_slot: usize,
    pub inventory_clicked: bool,
    pub view_level: i32,
    pub psi_open: bool,
    pub psi_target: Option<usize>,
    pub probed_alien: Option<usize>,
    pub lvl_up_clicked: bool,
    pub lvl_down_clicked: bool,
    pub psi_clicked: bool,
    pub uw_audio_timer: f32,
    /// Drawing only: the lighting pipeline has this battlefield's ground map.
    pub gfx_ready: bool,
    /// Debug camera preset (`--view`).
    pub dbg_view: u8,
    /// Drawing only: frames drawn since it got dark (0 while it is light).
    /// The flashlights switch on as this passes each soldier's own wait.
    pub lamp_dark: u32,
    /// Drawing only: frames in a row that were not dark (so one flash of
    /// lightning does not switch the flashlights off).
    pub lamp_bright: u32,
    /// Drawing only: bitmask of soldier flashlight indices active on the previous frame (1.5 m hysteresis).
    pub active_flash_mask: u64,
    /// Friendly-fire hits and stray kills this battle (R11). Handed to `Game.last_incidents` at the end.
    pub incidents: Vec<Incident>,
    /// True once the squad has evacuated via tactical `WITHDRAW` (Package 1a-2).
    pub withdrawn: bool,
    /// Two-press confirmation guard for HUD `WITHDRAW` / key `X` during `Phase::Player`.
    pub withdraw_armed: bool,
    /// Settled `Q70`: burning hand flares as `(tile_x, tile_y, turns_left)`.
    pub active_hand_flares: Vec<(i32, i32, u8)>,
    /// Settled `Q70`: remaining turns of an active surface sky flare (`0` = none).
    pub active_sky_flare_turns: u8,
    /// Wave 23: active Brooder Glow pools on the tactical floor.
    pub glow_pools: Vec<crate::machines_and_footprints::GlowPool>,
    /// Wave 25a: suppresses drawing the outdoor landing craft hull on indoor `BaseDefense` maps.
    pub suppress_landing_craft: bool,
    /// Wave 28: mission completion goal (`EliminateAll`, `Rescue`, `Scripted`).
    pub mission_goal: crate::signposts::MissionGoal,
    pub civilians_saved: u8,
    pub scripted_goal_done: bool,
    /// Wave 30: consecutive turns a freed Tender (or manual override) held the Seed core (`<= 1` pylon).
    pub lunar_turns_at_core: u8,
    /// Wave 31: persistent squadmate bond scores, shielding records, weather footprints, and breached doorways.
    pub bond_table: crate::stories_and_agent::BondTable,
    pub shieldings: Vec<crate::stories_and_agent::ShieldingRecord>,
    pub footprints: crate::stories_and_agent::FootprintTracker,
    pub breached_tiles: Vec<(i32, i32)>,
    pub split_vote_armed: bool,
    pub weather_sight_rules_enabled: bool,
    pub sky_flare_zones: Vec<crate::ordnance_and_cores::SkyFlareZone>,
    pub armed_trip_mines: Vec<crate::ordnance_and_cores::ArmedTripMine>,
    pub husk_nodes: Vec<crate::husks_and_civilians::HuskNode>,
}

pub(super) fn tile_idx(x: i32, y: i32) -> usize { (y * TW + x) as usize }
pub(super) fn in_bounds(x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < TW && y < TH }
pub(super) fn tile_at(b: &Battle, x: i32, y: i32) -> &Tile { &b.tiles[tile_idx(x.clamp(0, TW - 1), y.clamp(0, TH - 1))] }
pub(super) fn world_pos(x: f32, y: f32, h: i32) -> Vec3 { vec3(x * TILE, h as f32 * 0.62, y * TILE) }

/// Facing angle in radians for a 2D map vector `(dx, dy)` (`+x` East, `+y` South / `+Z`).
/// Matches 3D forward vector `(facing.sin(), 0.0, facing.cos())` (`0` = `+y/+Z`, `PI/2` = `+x/+X`).
pub fn facing_angle(dx: f32, dy: f32) -> f32 {
    dx.atan2(dy)
}

/// Unit 2D forward vector `(fx, fy)` corresponding to `Unit.facing`.
pub fn facing_forward(facing: f32) -> (f32, f32) {
    (facing.sin(), facing.cos())
}

pub(super) fn hash2(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ seed.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}
pub(super) fn vnoise(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32; let yi = y.floor() as i32;
    let xf = x - xi as f32; let yf = y - yi as f32;
    let u = xf * xf * (3.0 - 2.0 * xf); let v = yf * yf * (3.0 - 2.0 * yf);
    let a = hash2(xi, yi, seed) as f32 / 4294967295.0;
    let b = hash2(xi + 1, yi, seed) as f32 / 4294967295.0;
    let c = hash2(xi, yi + 1, seed) as f32 / 4294967295.0;
    let d = hash2(xi + 1, yi + 1, seed) as f32 / 4294967295.0;
    (a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v
}
pub(super) fn fbm(x: f32, y: f32, seed: u32) -> f32 {
    let mut v = 0.0; let mut a = 0.5; let mut f = 1.0;
    for i in 0..3 { v += vnoise(x * f, y * f, seed + i * 77) * a; a *= 0.5; f *= 2.03; }
    v
}

pub(super) fn biome_ground(kind: u8, x: i32, y: i32, seed: u32) -> Color {
    let n = vnoise(x as f32 * 0.55, y as f32 * 0.55, seed) * 0.18 + 0.91;
    let base = match kind {
        0 => Color::new(0.34, 0.43, 0.23, 1.0),
        1 => Color::new(0.42, 0.44, 0.24, 1.0),
        2 => Color::new(0.34, 0.36, 0.16, 1.0),
        3 => Color::new(0.36, 0.35, 0.17, 1.0),
        4 => Color::new(0.55, 0.46, 0.29, 1.0),
        5 => Color::new(0.31, 0.30, 0.27, 1.0),
        6 => Color::new(0.27, 0.38, 0.20, 1.0),
        7 => Color::new(0.56, 0.46, 0.28, 1.0),
        8 => Color::new(0.59, 0.48, 0.30, 1.0),
        9 => Color::new(0.82, 0.87, 0.90, 1.0),
        10 => Color::new(0.29, 0.39, 0.21, 1.0),
        11 => Color::new(0.42, 0.43, 0.41, 1.0),
        12 => Color::new(0.24, 0.34, 0.36, 1.0),
        13 => Color::new(0.14, 0.18, 0.16, 1.0),
        14 => Color::new(0.09, 0.13, 0.13, 1.0),
        15 => Color::new(0.12, 0.12, 0.15, 1.0),
        _ => Color::new(0.34, 0.43, 0.23, 1.0),
    };
    Color::new(base.r * n, base.g * n, base.b * n, 1.0)
}

/// 0 winter, 1 spring, 2 summer, 3 autumn at this latitude; the tropics
/// count as summer all year.
pub(super) fn season_at(month: Month, lat: f32) -> u8 {
    if lat.abs() < 23.5 { return 2; }
    let s = match month as usize { 11 | 0 | 1 => 0u8, 2..=4 => 1, 5..=7 => 2, _ => 3 };
    if lat >= 0.0 { s } else { (s + 2) % 4 }
}

/// The heavy form of the weather: downpour, blizzard, dust storm.
pub(super) fn weather_heavy(b: &Battle) -> bool {
    ["DOWNPOUR", "BLIZZARD", "STORM"].iter().any(|k| b.weather_desc.contains(k))
}

/// Share of the ground lying under snow, 0..1. Drawing only.
pub(super) fn snow_amount(b: &Battle) -> f32 {
    if b.underwater { return 0.0; }
    let season = season_at(b.mission.month, b.mission.lat);
    let mut s: f32 = match b.biome {
        9 => 0.96,
        5 => match season { 0 => 0.85, 1 | 3 => 0.45, _ => 0.20 },
        11 => match season { 0 => 0.90, 1 => 0.50, 3 => 0.30, _ => 0.0 },
        0 | 1 | 10 if season == 0 && b.mission.lat.abs() > 45.0 => { 0.55 },
        _ => 0.0,
    };
    if b.weather == 2 { s = s.max(if weather_heavy(b) { 0.92 } else { 0.80 }); }
    s
}

pub(super) fn compute_environment(spec: &MissionSpec, rng: &mut Rng) -> (u8, String, Vec3, Color, f32, Color) {
    let solar_min = (spec.minute_of_day + (spec.lon / 15.0 * 60.0) as i32).rem_euclid(1440);
    let hour = solar_min / 60;
    let minute = solar_min % 60;

    let is_north = spec.lat >= 0.0;
    let (is_spring, is_summer, _is_autumn, is_winter, season_name) = match spec.month {
        Month::Mar | Month::Apr | Month::May => if is_north { (true, false, false, false, "SPRING") } else { (false, false, true, false, "AUTUMN") },
        Month::Jun | Month::Jul | Month::Aug => if is_north { (false, true, false, false, "SUMMER") } else { (false, false, false, true, "WINTER") },
        Month::Sep | Month::Oct | Month::Nov => if is_north { (false, false, true, false, "AUTUMN") } else { (true, false, false, false, "SPRING") },
        Month::Dec | Month::Jan | Month::Feb => if is_north { (false, false, false, true, "WINTER") } else { (false, true, false, false, "SUMMER") },
    };

    let is_afternoon = (13..18).contains(&hour);
    let is_night = !(5..21).contains(&hour);
    let is_morning = (5..11).contains(&hour);
    let is_twilight = (18..21).contains(&hour);

    let is_west_coast = (spec.lat >= 30.0 && spec.lat <= 55.0 && spec.lon >= -130.0 && spec.lon <= -115.0)
        || (spec.lat >= 42.0 && spec.lat <= 60.0 && spec.lon >= -12.0 && spec.lon <= 15.0)
        || (spec.lat >= 30.0 && spec.lat <= 45.0 && spec.lon >= 128.0 && spec.lon <= 145.0);

    let region_name = if is_west_coast {
        if spec.lon > -30.0 && spec.lon < 30.0 { "ATLANTIC COAST" } else { "PACIFIC COAST" }
    } else if spec.lat.abs() > 60.0 {
        "POLAR REGION"
    } else if spec.biome == 7 || spec.biome == 8 {
        "ARID DESERT"
    } else if spec.biome == 2 {
        "TROPICAL BASIN"
    } else {
        "TEMPERATE SECTOR"
    };

    // The old picker still runs so the mission's random stream is unchanged
    // (the map and the fight draw from it after this); its answer is not used.
    let _legacy = if spec.underwater {
        (4u8, "ABYSSAL DRIFT")
    } else if is_west_coast && is_spring && is_afternoon {
        // "West coast spring afternoon landing? Rain."
        (1u8, "WIND-DRIVEN RAIN")
    } else if (is_winter && spec.lat.abs() > 36.0) || spec.lat.abs() > 62.0 || spec.biome == 9 {
        (2u8, if rng.chance(40) { "BLIZZARD SQUALLS" } else { "LIGHT SNOW" })
    } else if spec.biome == 7 || spec.biome == 8 {
        (3u8, if is_afternoon && rng.chance(60) { "DUST STORM" } else { "THERMAL DUST" })
    } else if spec.biome == 2 && is_summer && is_afternoon {
        (1u8, "MONSOON DOWNPOUR")
    } else if rng.chance(25) {
        (1u8, "OVERCAST RAIN")
    } else {
        (0u8, if is_night { "CLEAR MOONLIT" } else { "CLEAR SKIES" })
    };

    // Weather from the climate of the place and the season, on its own dice.
    let season = season_at(spec.month, spec.lat);
    let mut wr = Rng::new((rng.0 as u64) ^ ((spec.lat.to_bits() as u64) << 3) ^ (spec.lon.to_bits() as u64) ^ ((spec.month as u64) << 11));
    let roll = wr.rand(99);
    let clear = (0u8, if is_night { "CLEAR NIGHT" } else { "CLEAR SKIES" });
    let (weather, w_name) = if spec.underwater {
        (4u8, "ABYSSAL DRIFT")
    } else {
        match spec.biome {
            9 => if roll < 25 { (2, "BLIZZARD") } else if roll < 55 { (2, "LIGHT SNOW") } else { clear },
            4 | 7 | 8 => {
                let p = if is_afternoon { 50 } else { 25 };
                if roll < 12 && is_afternoon { (3, "DUST STORM") } else if roll < p { (3, "BLOWING DUST") } else if roll > 96 { (1, "RARE RAIN") } else { clear }
            }
            2 | 6 => {
                let p = if is_afternoon { 65 } else { 40 };
                if roll < p / 3 { (1, "TROPICAL DOWNPOUR") } else if roll < p { (1, "WARM RAIN") } else { clear }
            }
            5 | 11 => match season {
                0 => if roll < 20 { (2, "BLIZZARD") } else if roll < 55 { (2, "SNOWFALL") } else { clear },
                1 | 3 => if roll < 28 { (2, "WET SNOW") } else if roll < 45 { (1, "COLD RAIN") } else { clear },
                _ => if roll < 9 { (1, "MOUNTAIN STORM") } else if roll < 27 { (1, "PASSING RAIN") } else { clear },
            },
            _ => {
                if season == 0 && spec.lat.abs() > 40.0 {
                    if roll < 8 { (2, "BLIZZARD") } else if roll < 30 { (2, "LIGHT SNOW") } else if roll < 45 { (1, "COLD RAIN") } else { clear }
                } else {
                    let p = if is_west_coast { 45 } else if spec.biome == 1 && season == 2 { 15 } else { 30 };
                    if roll < p / 4 { (1, "RAIN STORM") } else if roll < p { (1, "OVERCAST RAIN") }
                    else if spec.biome == 1 && season == 2 && roll > 92 { (3, "BLOWING DUST") } else { clear }
                }
            }
        }
    };
    let region_name = if spec.underwater { region_name } else { match spec.biome {
        1 => "OPEN FARMLAND", 5 => "HIGH MOUNTAIN", 2 | 6 => "RAIN FOREST", 4 | 7 | 8 => "ARID DESERT", 9 => "ICE SHEET", 11 => "NORTHERN FOREST",
        _ => region_name,
    } };

    let tod_str = if is_night { "NIGHT" } else if is_morning { "MORNING" } else if is_afternoon { "AFTERNOON" } else if is_twilight { "EVENING" } else { "MIDDAY" };
    let season_name = if spec.lat.abs() < 23.5 && !spec.underwater { if w_name.contains("RAIN") || w_name.contains("DOWNPOUR") { "WET SEASON" } else { "DRY SEASON" } } else { season_name };
    let h12 = if hour % 12 == 0 { 12 } else { hour % 12 };
    let weather_desc = format!("{} // {} {} {}:{:02}{} // {}", region_name, season_name, tod_str, h12, minute, if hour < 12 { "AM" } else { "PM" }, w_name);

    let (sun, sun_col, ambient, fog) = if spec.underwater {
        (vec3(-0.16, 0.95, 0.10).normalize(), Color::new(0.20, 0.75, 0.85, 1.0), 0.48, Color::new(0.020, 0.135, 0.160, 1.0))
    } else if is_night {
        (vec3(-0.25, 0.85, 0.35).normalize(), Color::new(0.40, 0.58, 0.88, 1.0), 0.24, Color::new(0.02, 0.04, 0.08, 1.0))
    } else if is_morning {
        (vec3(0.68, 0.38, -0.22).normalize(), Color::new(1.0, 0.82, 0.62, 1.0), 0.52, Color::new(0.18, 0.16, 0.15, 1.0))
    } else if is_afternoon {
        (vec3(-0.62, 0.68, -0.32).normalize(), Color::new(1.0, 0.86, 0.58, 1.0), 0.58, Color::new(0.18, 0.18, 0.16, 1.0))
    } else if is_twilight {
        (vec3(-0.85, 0.22, -0.35).normalize(), Color::new(0.98, 0.56, 0.38, 1.0), 0.40, Color::new(0.12, 0.10, 0.16, 1.0))
    } else {
        (vec3(-0.15, 0.95, -0.15).normalize(), Color::new(1.0, 0.98, 0.94, 1.0), 0.65, Color::new(0.14, 0.18, 0.22, 1.0))
    };

    (weather, weather_desc, sun, sun_col, ambient, fog)
}

/// The odds of one round hitting, and why. `percent` is the one number shown and rolled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotOdds {
    /// Final odds, 0..=100. 100 always hits, 0 always misses.
    pub percent: i32,
    /// No line of fire: the shot may not be taken.
    pub blocked: bool,
    /// Shooter skill x weapon accuracy for this aim, with stance, health and wounds.
    pub base: i32,
    /// +10 shooting down, -10 shooting up, 0 level.
    pub height: i32,
    /// 0 or less: points lost past the weapon's comfortable range.
    pub range: i32,
    /// 0 or less: points lost to cover on the line.
    pub cover: i32,
}

/// The shot number as shown on screen. Auto fire shows the per-round odds: "N% x3".
pub(super) fn odds_text(percent: i32, mode: ShotMode) -> String {
    if mode == ShotMode::Auto { format!("{}% x3", percent) } else { format!("{}%", percent) }
}

/// Weapon-aware HUD odds string: `SHOTGUN` Snap/Aimed shows `"N% x5"`, Auto shows `"N% x3"`.
pub(super) fn odds_text_for_weapon(percent: i32, mode: ShotMode, wd: &WeaponDef) -> String {
    if is_shotgun(wd) && mode != ShotMode::Auto {
        format!("{}% x{}", percent, SHOTGUN_PELLETS)
    } else {
        odds_text(percent, mode)
    }
}

/// Adds the parts of a shot's odds together and clamps to 0..=100. No other limits.
pub(super) fn combine_odds(base: i32, height: i32, range: i32, cover: i32) -> i32 {
    (base + height + range + cover).clamp(0, 100)
}

// Starting numbers set by the owner on 2026-11-13. The test bench tunes them later.
/// Comfortable range in squares. Inside it, no penalty.
pub(super) const RANGE_PISTOL: i32 = 8;
pub(super) const RANGE_RIFLE: i32 = 16;
/// Cannon (heavy rifle, machine gun and their dive versions).
pub(super) const RANGE_CANNON: i32 = 14;
pub(super) const RANGE_HEAVY: i32 = 14;
pub(super) const RANGE_LAUNCHER: i32 = 18;
/// Points lost for every square past the comfortable range.
pub(super) const RANGE_PENALTY_PER_SQUARE: i32 = 2;
/// Points lost for each light cover on the line (thin smoke, crystal).
pub(super) const COVER_LIGHT: i32 = 10;
/// Points lost for each heavy cover on the line (rock, stone block, a friend).
pub(super) const COVER_HEAVY: i32 = 25;

/// Comfortable range in squares for a weapon kind. None for kinds with no range effect (to settle with the owner).
pub(super) fn comfortable_range(cat: Cat) -> Option<i32> {
    match cat {
        Cat::Pistol => Some(RANGE_PISTOL),
        Cat::Rifle => Some(RANGE_RIFLE),
        Cat::Cannon => Some(RANGE_CANNON),
        Cat::Heavy => Some(RANGE_HEAVY),
        Cat::Launcher => Some(RANGE_LAUNCHER),
        Cat::Grenade | Cat::Melee | Cat::Heal => None, // to settle with the owner
    }
}

/// 0 or negative. `squares` is the straight-line distance rounded to the nearest whole square.
pub(super) fn range_penalty(cat: Cat, squares: i32) -> i32 {
    match comfortable_range(cat) {
        Some(r) => -RANGE_PENALTY_PER_SQUARE * (squares - r).max(0),
        None => 0,
    }
}

pub(super) fn comfortable_range_for_weapon(wd: &WeaponDef) -> Option<i32> {
    if is_shotgun(wd) {
        Some(RANGE_SHOTGUN)
    } else {
        comfortable_range(wd.cat)
    }
}

pub(super) fn range_penalty_for_weapon(wd: &WeaponDef, squares: i32) -> i32 {
    if is_shotgun(wd) {
        -SHOTGUN_PENALTY_PER_SQUARE * (squares - RANGE_SHOTGUN).max(0)
    } else {
        range_penalty(wd.cat, squares)
    }
}

/// 0 or negative. Light and heavy cover add up.
pub(super) fn cover_penalty(light: i32, heavy: i32) -> i32 {
    -(COVER_LIGHT * light + COVER_HEAVY * heavy)
}

/// One thing on a line of fire that takes points off the shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverKind {
    /// A square with any smoke. Light cover. Smoke stops nothing: a roll in its points is an ordinary stray.
    Smoke,
    /// Obstacle 1. Heavy cover.
    Rock,
    /// Obstacle 3 (low stone wall, parapet). Heavy cover.
    Block,
    /// Any other obstacle that does not block. Light cover.
    Crystal,
    /// A living unit of the shooter's own side (the unit's index). Heavy cover.
    Friend(usize),
}

/// A cover thing and its square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverThing { pub kind: CoverKind, pub x: i32, pub y: i32 }

/// Points one cover thing takes off a shot (the same numbers as `cover_penalty`).
pub(super) fn cover_points(kind: CoverKind) -> i32 {
    match kind {
        CoverKind::Smoke | CoverKind::Crystal => COVER_LIGHT,
        CoverKind::Rock | CoverKind::Block | CoverKind::Friend(_) => COVER_HEAVY,
    }
}

/// What one square on a line of fire holds.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct LineCell {
    /// The square stops the shot by itself.
    blocks: bool,
    /// Smoke in the square. It adds up along the line; 18 or more blocks.
    smoke: i32,
    /// Number of light covers in the square.
    light: i32,
    /// Number of heavy covers in the square.
    heavy: i32,
    /// The cover things in the square, in the order they are shared a missed roll (see `round_outcome`).
    things: [Option<CoverKind>; 3],
}

/// The result of walking a line of fire.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub(super) struct LineOfFire {
    blocked: bool,
    light: i32,
    heavy: i32,
    /// Every cover thing that counted, in order from the shooter outward.
    cover: Vec<CoverThing>,
}

/// Steps square by square along a straight line from (x0,y0) to (x1,y1). Yields every square after
/// the start, up to and including the end. Shared by `walk_line` (sight and cover) and `stray_squares`.
pub(super) struct LineSteps { x: i32, y: i32, x1: i32, y1: i32, dx: i32, dy: i32, sx: i32, sy: i32, err: i32, done: bool }
impl LineSteps {
    pub(super) fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        let dx = (x1 - x0).abs(); let dy = (y1 - y0).abs();
        Self { x: x0, y: y0, x1, y1, dx, dy, sx: if x0 < x1 { 1 } else { -1 }, sy: if y0 < y1 { 1 } else { -1 }, err: dx - dy, done: x0 == x1 && y0 == y1 }
    }
}
impl Iterator for LineSteps {
    type Item = (i32, i32);
    fn next(&mut self) -> Option<(i32, i32)> {
        if self.done { return None; }
        let e2 = 2 * self.err;
        if e2 > -self.dy { self.err -= self.dy; self.x += self.sx; }
        if e2 < self.dx { self.err += self.dx; self.y += self.sy; }
        if self.x == self.x1 && self.y == self.y1 { self.done = true; }
        Some((self.x, self.y))
    }
}

/// Walks the line from (x0,y0) to (x1,y1) square by square. The first and last squares are never
/// looked at for blocking. The first square after the start still blocks but gives no cover (a
/// soldier can fight from behind a rock). `cell` describes one square.
pub(super) fn walk_line(x0: i32, y0: i32, x1: i32, y1: i32, cell: impl Fn(i32, i32) -> LineCell) -> LineOfFire {
    let mut out = LineOfFire::default();
    let mut accumulated_smoke = 0i32;
    let mut first_after_start = true;
    for (x, y) in LineSteps::new(x0, y0, x1, y1).take(79) {
        if x == x1 && y == y1 { return out; }
        let c = cell(x, y);
        if c.blocks { out.blocked = true; return out; }
        accumulated_smoke += c.smoke;
        if accumulated_smoke >= 18 { out.blocked = true; return out; }
        if !first_after_start {
            out.light += c.light; out.heavy += c.heavy;
            for kind in c.things.iter().flatten() { out.cover.push(CoverThing { kind: *kind, x, y }); }
        }
        first_after_start = false;
    }
    out
}

/// How one round came out, from its one roll (R5). `percent` is the final odds; `p0` the odds before
/// cover. `points` are the cover things' points in order from the shooter outward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RoundCause {
    /// roll < percent.
    Hit,
    /// percent <= roll < p0: the miss was caused by the cover thing at this index.
    Cover(usize),
    /// roll >= p0: an ordinary stray.
    Stray,
}

/// Shares the points between `percent` and `p0` out between the cover things, in order from the
/// shooter, each taking its own points, cut off at `p0`. The thing whose share holds the roll is struck.
pub(super) fn round_outcome(roll: i32, percent: i32, p0: i32, points: &[i32]) -> RoundCause {
    if roll < percent { return RoundCause::Hit; }
    if roll >= p0 { return RoundCause::Stray; }
    let mut lo = percent;
    for (i, p) in points.iter().enumerate() {
        let hi = (lo + p).min(p0);
        if roll < hi { return RoundCause::Cover(i); }
        lo = hi;
    }
    RoundCause::Stray
}

// Stray rules (owner, 2026-11-13, ninth session). Starting numbers; the test bench tunes them.
/// R4: chance a stray hits a living unit standing in a square it passes.
pub(super) const STRAY_HIT_STANDING: i32 = 50;
/// R4: the same for a kneeling unit.
pub(super) const STRAY_HIT_KNEELING: i32 = 25;
/// T1 (confirmed 2026-11-13): chance a stray strikes a rock or stone block it passes (the cover number reused).
pub(super) const STRAY_HIT_ROCK: i32 = COVER_HEAVY;
/// T1 (confirmed 2026-11-13): chance a stray strikes a crystal it passes.
pub(super) const STRAY_HIT_CRYSTAL: i32 = COVER_LIGHT;
/// R10: share of a death's morale loss when friendly fire is stopped by armour and does no harm.
pub(super) const FF_MORALE_UNHURT: i32 = 25;
/// R10: share of a death's morale loss when friendly fire hurts but does not kill.
pub(super) const FF_MORALE_HURT: i32 = 50;

/// R4: odds that a stray hits a unit in a square it passes.
pub(super) fn stray_unit_odds(kneeling: bool) -> i32 { if kneeling { STRAY_HIT_KNEELING } else { STRAY_HIT_STANDING } }

/// Obstacles that stop every shot and all sight: tree 2, wall 4, our hull 10, enemy hull 12, power plant 13.
pub(super) fn obstacle_blocks(obstacle: u8) -> bool { matches!(obstacle, 2 | 4 | 10 | 12 | 13) }

/// R7: small arms and infantry blasts cannot break our craft's hull (10), the enemy hull (12) or the power plant (13).
pub(super) fn obstacle_shot_breakable(obstacle: u8) -> bool { obstacle != 0 && !matches!(obstacle, 10 | 12 | 13) }

/// High sealed structures and cliffs (`4` building wall, `10` our hull, `12` enemy hull, `13` power core, or `h >= 2`)
/// block thrown grenades, while low cover (`1` rock, `2` tree, `3` parapet, crystals, smoke, units) can be lobbed over.
pub(super) fn obstacle_blocks_throw(obstacle: u8, h: i32) -> bool { matches!(obstacle, 4 | 10 | 12 | 13) || h >= 2 }

/// T1 (confirmed 2026-11-13): odds that a stray strikes scenery it passes that does not fully
/// block. None when the square has no such scenery.
pub(super) fn stray_scenery_odds(obstacle: u8) -> Option<i32> {
    match obstacle {
        0 => None,
        o if obstacle_blocks(o) => None,
        1 | 3 => Some(STRAY_HIT_ROCK),
        _ => Some(STRAY_HIT_CRYSTAL),
    }
}

/// How far a missed round lands from the target, in squares. Today's scatter formula in metres
/// (one rule square is `RULE_SQUARE_M` metres): it grows with how far the roll missed and with distance.
pub(super) fn stray_miss_squares(roll: i32, percent: i32, dist_squares: f32) -> f32 {
    let dist_m = (dist_squares * RULE_SQUARE_M).max(1.0);
    let dev = (roll - percent) + 50;
    ((dev as f32 * (dist_m * 0.5)) / 200.0).clamp(0.45, 2.8) / RULE_SQUARE_M
}

/// The point a stray was thrown towards: `miss` squares from the target at `angle_deg` (0..=359).
pub(super) fn stray_aim(target: (f32, f32), angle_deg: i32, miss: f32) -> (f32, f32) {
    let a = (angle_deg as f32).to_radians();
    (target.0 + a.cos() * miss, target.1 + a.sin() * miss)
}

/// R2, R3: the squares a stray crosses, in order. It flies from the shooter's square through `aim`
/// and on until it is `reach` squares from the shooter (rounded, as shot range is) or leaves the
/// map. The shooter's square and `skip` (the target's square, T2) are left out.
pub(super) fn stray_squares(from: (i32, i32), aim: (f32, f32), reach: i32, skip: (i32, i32)) -> Vec<(i32, i32)> {
    let (fx, fy) = (from.0 as f32, from.1 as f32);
    let (mut dx, mut dy) = (aim.0 - fx, aim.1 - fy);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-3 || reach <= 0 { return Vec::new(); }
    dx /= len; dy /= len;
    let end = ((fx + dx * reach as f32).round() as i32, (fy + dy * reach as f32).round() as i32);
    let mut out = Vec::new();
    for (x, y) in LineSteps::new(from.0, from.1, end.0, end.1) {
        if !in_bounds(x, y) { break; }
        let d = ((((x - from.0).pow(2) + (y - from.1).pow(2)) as f32).sqrt()).round() as i32;
        if d > reach { break; }
        if (x, y) == skip { continue; }
        out.push((x, y));
    }
    out
}

/// A death's morale loss to each living unit of the victim's side (unchanged arithmetic).
pub(super) fn death_morale_loss(victim_bravery: i32, victim_lead: i32) -> i32 {
    ((victim_bravery * 200 / victim_lead.max(1)) * victim_lead) / 100
}

/// How badly a unit was hurt by a hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harm {
    /// Armour stopped it: no damage.
    Unhurt,
    /// Damaged but alive.
    Hurt,
    /// Killed or knocked out.
    Killed,
}

/// R10: the morale loss friendly fire gives the victim's side, from the full death loss.
pub(super) fn friendly_fire_loss(full_death_loss: i32, harm: Harm) -> i32 {
    match harm {
        Harm::Unhurt => full_death_loss * FF_MORALE_UNHURT / 100,
        Harm::Hurt => full_death_loss * FF_MORALE_HURT / 100,
        Harm::Killed => full_death_loss,
    }
}

/// Why a shot was not taken. Nothing is spent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The weapon has no such fire mode.
    NoMode { weapon: usize, mode: ShotMode },
    NoLineOfFire,
    NotEnoughTime,
    Empty,
}

/// How one round ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoundOutcome {
    /// Hit the target.
    Hit,
    /// The miss was caused by this cover thing, and it was struck (R5).
    CoverHit { cover: CoverThing },
    /// An ordinary stray (R2, R3). `angle` is the logged stray angle (0..=359), `miss` how far from
    /// the target it was thrown (squares), `aim` that point, `reach` where it is spent (squares from
    /// the shooter). `from_smoke` is true when the roll fell in smoke's points.
    Stray { angle: i32, miss: f32, aim: (f32, f32), reach: i32, from_smoke: bool },
    /// A miss with a weapon that has no comfortable range: no stray (T5, confirmed 2026-11-13).
    NoStray,
}

/// What a round, or a stray, struck in the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struck {
    /// Nothing: the round was spent.
    Nothing,
    Unit(usize),
    /// An obstacle (its kind number before the hit).
    Scenery { kind: u8 },
    /// Ground two or more levels up.
    Ground,
}

/// What happened to an obstacle that took damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObstacleChange {
    /// Small arms cannot break it (R7): no damage.
    Unbreakable,
    Damaged,
    /// A high wall fell to low cover.
    Crumbled,
    /// Gone (`was` is the kind it had).
    Destroyed { was: u8 },
}

/// Which way a hit came, for the incident record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitVia { Aimed, Cover, Stray }

/// Everything a shot did, in order. The rules (`resolve_shot`) make these; the picture and sound
/// (`play_shot`) only read them. A replay or a text bench can describe a shot from these alone.
#[derive(Clone, Debug, PartialEq)]
pub enum ShotEvent {
    /// The shot was not taken.
    Refused { shooter: usize, reason: Refusal },
    /// The trigger was pulled: time units spent, `rounds` planned (Auto 3).
    Fired { shooter: usize, target: usize, mode: ShotMode, weapon: usize, from: (i32, i32), at: (i32, i32), tu_spent: i32, rounds: u32 },
    /// One round. `odds` is the final odds rolled against, `p0` the odds before cover, `roll` the
    /// logged roll (0..=99). The tracer runs from the shooter's square to `end`, where it `struck`.
    /// The details (rolls on the way, damage, deaths) follow as their own events.
    Round { shooter: usize, target: usize, weapon: usize, n: u32, odds: i32, p0: i32, roll: i32, outcome: RoundOutcome, end: (i32, i32), struck: Struck },
    /// A stray passed something and rolled to hit it (R4 for a unit, T1 for scenery). Logged.
    PassRoll { shooter: usize, x: i32, y: i32, unit: Option<usize>, odds: i32, roll: i32, hit: bool },
    /// A unit took a hit. `roll` is the damage roll, `damage` what got past armour, `location` the
    /// armour facing (0 front, 1 left, 2 right, 3 rear), `stun` true when it went to stun, `wound` new wounds.
    UnitHit { unit: usize, by: usize, via: HitVia, roll: i32, damage: i32, location: usize, stun: bool, wound: i32, friendly: bool },
    /// Scenery took a hit (R5, R7).
    SceneryHit { x: i32, y: i32, kind: u8, damage: i32, hp_left: i32, change: ObstacleChange },
    /// R10: a side lost morale because one of its own was hit by its own side.
    FriendlyMorale { victim: usize, harm: Harm, loss: i32 },
    /// A unit died or was knocked out. `credited`: the killer got the kill (only when on the other side).
    Died { unit: usize, killer: Option<usize>, stunned: bool, credited: bool },
    /// A land Bloat burst once into a choking smoke cloud covering `tiles_clouded` tiles.
    BloatBurst { unit: usize, at: (i32, i32), tiles_clouded: u32 },
    /// A land Maul's Registrar control spike shattered, flipping the Maul permanently to `Side::Wild`.
    SpikeBroken { unit: usize },
    /// A slain full Maul calved a living `Side::Wild` Cinder at `at`.
    CinderSpawned { parent: usize, cinder: usize, at: (i32, i32) },
}

/// Kind of friendly-fire or stray incident (R11). Nothing reads these yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentKind {
    /// A unit hit by its own side.
    FriendlyFire,
    /// An enemy killed by a stray.
    StrayKill,
}

/// One incident, kept so later rules (a bad trait for the shooter, lost trust) can be built (R11).
#[derive(Clone, Debug, PartialEq)]
pub struct Incident {
    pub kind: IncidentKind,
    pub turn: u32,
    pub shooter: usize,
    pub victim: usize,
    pub shooter_name: String,
    pub victim_name: String,
    /// Index in `Game.soldiers` when the unit is one of our soldiers.
    pub shooter_soldier: Option<usize>,
    pub victim_soldier: Option<usize>,
    pub harm: Harm,
}

/// Everything a movement order did, in order (`Battle::resolve_move`).
#[derive(Clone, Debug, PartialEq)]
pub enum MoveEvent {
    /// Unit entered `to`, leaving `tu_left` time units and facing `facing`.
    Step { unit: usize, to: (i32, i32), tu_left: f32, facing: f32 },
    /// An opposing unit on `OVERWATCH` took a snap reaction shot at `mover`.
    ReactionShot { reactor: usize, mover: usize, events: Vec<ShotEvent> },
    /// Movement stopped early (killed/stunned by reaction fire, blocked tile, or out of TU).
    Stopped { unit: usize, at: (i32, i32) },
}

/// How a unit panics when it fails its `"panic hold"` roll at `morale < 50`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanicKind {
    /// Roll 0: freezes in place (`tu = 0`).
    Freeze,
    /// Roll 1 or 2: panics / flees and loses the turn (`tu = 0`).
    Flee,
    /// Roll 3: goes berserk (`tu = 0`, `morale = (morale + 20).min(100)`).
    Berserk,
}

/// Everything a side's turn-start resolution did, in order (`Battle::resolve_turn_start`).
#[derive(Clone, Debug, PartialEq)]
pub enum TurnEvent {
    /// A unit under Reach mind control returned to the alien side (`-30` morale).
    MindControlEnded { unit: usize, morale_left: i32 },
    /// Open wounds bled `1` HP per wound.
    WoundBled { unit: usize, wounds: i32, damage: i32, hp_left: i32 },
    /// Standing on a burning square dealt `damage` (once per unit per turn) and `-8` morale.
    FireBurned { unit: usize, at: (i32, i32), damage: i32, hp_left: i32 },
    /// Turn-start `+15` morale recovery (clamped to `100`).
    MoraleRecovered { unit: usize, before: i32, after: i32 },
    /// A unit died from wound bleed or fire burn at turn start.
    Died { unit: usize },
    /// Standing in a Bloat choking cloud added non-lethal `stun_added` stun (knocking out if `stun_total >= max_hp`).
    Choked { unit: usize, at: (i32, i32), stun_added: i32, stun_total: i32, knocked_out: bool },
    /// Settled `Q70`: turn-start fear morale penalty after tiered light steadying.
    FearMoraleLoss { unit: usize, fear: Fear, loss: i32, before: i32, after: i32 },
    /// A unit with `morale < 50` failed its `"panic hold"` roll (`hold_odds = morale * 2`).
    Panicked { unit: usize, kind: PanicKind },
}

/// The three Reach actions (`0 = Read`, `1 = Rout`, `2 = Take`), 25 TU each against a seen foe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReachAction {
    Read,
    Rout,
    Take,
}

impl ReachAction {
    pub const fn tu_cost(self) -> i32 {
        25
    }
}

/// Why a Reach action was refused without spending TU or rolling dice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReachRefusal {
    InvalidTarget,
    NoSkill,
    NoLineOfSight,
    NotEnoughTime,
}

/// Everything a Reach action did (`Battle::resolve_reach` -> `Battle::play_reach`).
#[derive(Clone, Debug, PartialEq)]
pub enum ReachEvent {
    Refused {
        user: usize,
        target: usize,
        action: ReachAction,
        reason: ReachRefusal,
    },
    Read {
        user: usize,
        target: usize,
        tu_spent: i32,
        hp: i32,
        max_hp: i32,
        tu: i32,
        morale: i32,
        psi_strength: i32,
        weapon: usize,
    },
    Rout {
        user: usize,
        target: usize,
        tu_spent: i32,
        roll: i32,
        attack: i32,
        defence: i32,
        succeeded: bool,
        morale_drain: i32,
        morale_left: i32,
        panic: Option<PanicKind>,
    },
    Take {
        user: usize,
        target: usize,
        tu_spent: i32,
        roll: i32,
        attack: i32,
        defence: i32,
        succeeded: bool,
    },
}

/// Everything an explosion did, in order (`Battle::resolve_explosion` -> `Battle::play_explosion`).
#[derive(Clone, Debug, PartialEq)]
pub enum ExplosionEvent {
    Detonated {
        at: (i32, i32),
        power: i32,
        dtype: u8,
        radius: f32,
        attacker: Option<usize>,
    },
    SceneryHit {
        x: i32,
        y: i32,
        kind: u8,
        damage: i32,
        hp_left: i32,
        change: ObstacleChange,
    },
    TileCloud {
        x: i32,
        y: i32,
        smoke_added: u8,
        fire_added: u8,
    },
    UnitHit {
        unit: usize,
        attacker: Option<usize>,
        roll: i32,
        damage: i32,
        stun: bool,
        friendly: bool,
    },
    FriendlyMorale {
        victim: usize,
        harm: Harm,
        loss: i32,
    },
    UnitDied {
        unit: usize,
        killer: Option<usize>,
        stunned: bool,
        credited: bool,
    },
    BloatBurst {
        unit: usize,
        at: (i32, i32),
        tiles_clouded: u32,
    },
    SpikeBroken {
        unit: usize,
    },
    CinderSpawned {
        parent: usize,
        cinder: usize,
        at: (i32, i32),
    },
}

/// Why a grenade or smoke throw was refused without spending TU, inventory, or dice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThrowRefusal {
    InvalidTarget,
    NoGrenades,
    NotEnoughTime,
    OutOfRange,
    Blocked,
}

/// Everything a grenade or smoke throw did (`Battle::resolve_throw` -> `Battle::play_throw`).
#[derive(Clone, Debug, PartialEq)]
pub enum ThrowEvent {
    Refused {
        thrower: usize,
        smoke: bool,
        reason: ThrowRefusal,
    },
    Thrown {
        thrower: usize,
        smoke: bool,
        from: (i32, i32),
        aimed_at: (i32, i32),
        landed_at: (i32, i32),
        tu_spent: f32,
        odds: i32,
        roll: i32,
        hit: bool,
        scatter_angle: Option<i32>,
        explosion: Vec<ExplosionEvent>,
    },
}

/// Everything a ground-targeted heavy/explosive shot did (`Battle::resolve_ground_shot` -> `Battle::play_ground_shot`).
#[derive(Clone, Debug, PartialEq)]
pub enum GroundShotEvent {
    Refused {
        shooter: usize,
        reason: Refusal,
    },
    Fired {
        shooter: usize,
        mode: ShotMode,
        weapon: usize,
        from: (i32, i32),
        aimed_at: (i32, i32),
        impact: (i32, i32),
        tu_spent: i32,
        odds: i32,
        p0: i32,
        roll: i32,
        scatter_angle: Option<i32>,
        explosion: Vec<ExplosionEvent>,
    },
}

impl Battle {
    pub(super) fn log(&mut self, text: impl Into<String>, color: Color) {
        self.log.push((text.into(), color, 0.0));
        if self.log.len() > 10 { self.log.remove(0); }
    }

    #[allow(clippy::type_complexity)]
    pub(super) fn gen_map(spec: &MissionSpec, rng: &mut Rng) -> (Vec<Tile>, Vec<(i32, i32)>, Vec<(i32, i32)>) {
        let seed = rng.next_u32();
        let mut tiles = Vec::with_capacity((TW * TH) as usize);
        for y in 0..TH {
            for x in 0..TW {
                let edge = x < 3 || y < 3 || x >= TW - 3 || y >= TH - 3;
                let n = fbm(x as f32 * 0.14, y as f32 * 0.14, seed);
                let mut h = if edge { 0 } else if n > 0.68 { 2 } else if n > 0.56 { 1 } else { 0 };
                if spec.underwater { h = if n > 0.74 { 1 } else { 0 }; }
                let kind = if spec.underwater { if n > 0.62 { 14 } else { 13 } } else { spec.biome.min(12) };
                let mut obs = 0u8;
                let o = vnoise(x as f32 * 0.8, y as f32 * 0.8, seed ^ 0x9e37);
                let spawn_safe = !(9..=TW - 9).contains(&x);
                if !spawn_safe && h < 2 {
                    if o > 0.86 { obs = 1; }
                    else if o > 0.79 { obs = 2; }
                    else if o > 0.74 { obs = 3; }
                    else if o > 0.715 { obs = 4; }
                }
                if x < 9 { obs = 0; h = 0; }
                let obs_hp = match obs { 4 => 80, 3 => 60, 2 => 40, 1 => 50, _ => 0 };
                tiles.push(Tile { h, kind, obstacle: obs, obstacle_hp: obs_hp, smoke: 0, fire: 0, pool: 0, scorched: false, visible: false, explored: false });
            }
        }
        // guaranteed cover-cover and a few readable lanes
        for i in 0..14 {
            let x = 9 + (hash2(i, 3, seed) % (TW as u32 - 17)) as i32;
            let y = 5 + (hash2(i, 7, seed) % (TH as u32 - 10)) as i32;
            if in_bounds(x, y) && x > 8 && x < TW - 8 {
                let obs = if i % 3 == 0 { 2 } else { 3 };
                let idx = tile_idx(x, y);
                tiles[idx].obstacle = obs;
                tiles[idx].obstacle_hp = if obs == 2 { 40 } else { 60 };
            }
        }

        // 1. CONSTRUCT PLAYER LANDING SHIP (Heron / Gannet) AT WEST (x: 1..8, y: 10..15)
        for y in 10..=15 { for x in 1..=8 {
            let i = tile_idx(x, y);
            tiles[i].obstacle = 0; tiles[i].h = 0;
        }}
        // Hull perimeter walls (impassable ship armor walls)
        for x in 1..=6 {
            let top_i = tile_idx(x, 10);
            tiles[top_i].obstacle = 10; tiles[top_i].obstacle_hp = 300;
            let bot_i = tile_idx(x, 15);
            tiles[bot_i].obstacle = 10; tiles[bot_i].obstacle_hp = 300;
        }
        for y in 11..=14 {
            let nose_i = tile_idx(1, y);
            tiles[nose_i].obstacle = 10; tiles[nose_i].obstacle_hp = 300;
        }
        // Open deployment ramp at x: 7..=8, y: 12..=13 (remains obstacle = 0)
        let player_spawns = vec![
            (3, 12), (3, 13),
            (4, 12), (4, 13),
            (5, 12), (5, 13),
            (6, 12), (6, 13),
        ];

        // 2. CONSTRUCT ALIEN CRAFT (enemy craft) AT EAST (x: 18..25, y: 9..17)
        for y in 9..=17 { for x in 18..=25 {
            let i = tile_idx(x, y);
            tiles[i].obstacle = 0; tiles[i].h = 0;
        }}
        // Hull perimeter walls (impassable lattice walls)
        for x in 20..=24 {
            let top_i = tile_idx(x, 9);
            tiles[top_i].obstacle = 12; tiles[top_i].obstacle_hp = 400;
            let bot_i = tile_idx(x, 17);
            tiles[bot_i].obstacle = 12; tiles[bot_i].obstacle_hp = 400;
        }
        for y in 11..=15 {
            let rear_i = tile_idx(25, y);
            tiles[rear_i].obstacle = 12; tiles[rear_i].obstacle_hp = 400;
        }
        for &(cx, cy) in &[(19, 10), (19, 11), (19, 15), (19, 16)] {
            let i = tile_idx(cx, cy);
            tiles[i].obstacle = 12; tiles[i].obstacle_hp = 400;
        }
        // Alien Power Core at (23, 13)
        let core_i = tile_idx(23, 13);
        tiles[core_i].obstacle = 13; tiles[core_i].obstacle_hp = 500;
        // Open airlock portal at x: 18..=19, y: 12..=14 (remains obstacle = 0)
        let alien_spawns = vec![
            (22, 12), (22, 14),
            (24, 12), (24, 14),
            (21, 13), (20, 12),
            (20, 14), (19, 13),
        ];

        // 3. CONSTRUCT 2-STORY TACTICAL OBSERVATION STRUCTURE (x: 11..15, y: 5..9)
        for y in 5..=9 {
            for x in 11..=15 {
                let i = tile_idx(x, y);
                tiles[i].obstacle = 0;
                tiles[i].h = 0;
            }
        }
        // Ground floor perimeter walls (obstacle 4)
        for x in 11..=15 {
            let top_i = tile_idx(x, 5); tiles[top_i].obstacle = 4; tiles[top_i].obstacle_hp = 80;
            if x != 13 {
                let bot_i = tile_idx(x, 9); tiles[bot_i].obstacle = 4; tiles[bot_i].obstacle_hp = 80; // (13, 9) is entrance doorway
            }
        }
        for y in 6..=8 {
            let left_i = tile_idx(11, y); tiles[left_i].obstacle = 4; tiles[left_i].obstacle_hp = 80;
            let right_i = tile_idx(15, y); tiles[right_i].obstacle = 4; tiles[right_i].obstacle_hp = 80;
        }
        // Second-story sniper catwalk & stairwell transition at (14, 8)
        let stair_i = tile_idx(14, 8);
        tiles[stair_i].h = 1;
        for y in 6..=7 {
            for x in 12..=14 {
                let i = tile_idx(x, y);
                tiles[i].h = 1;
                if x == 12 || y == 6 {
                    tiles[i].obstacle = 3; tiles[i].obstacle_hp = 60; // Parapet cover
                }
            }
        }
        // Alien UFO elevated bridge deck at h=1
        for y in 12..=14 {
            for x in 22..=24 {
                let i = tile_idx(x, y);
                tiles[i].h = 1;
            }
        }
        tiles[tile_idx(21, 13)].h = 1;

        (tiles, player_spawns, alien_spawns)
    }

    /// Window-free constructor shared by `Battle::new` and `src/bench.rs` (Package 0 Step 6).
    /// Requires no `Game`, `Ui`, `Globe`, or `SoundEffects`.
    pub(crate) fn new_headless(
        data: &GameData,
        campaign_seed: u64,
        battle_number: u32,
        soldiers: &[Soldier],
        mut spec: MissionSpec,
        fx_seed: u64,
    ) -> Self {
        if spec.gravity <= 0.0 {
            spec.gravity = spec.kind.default_gravity();
        }
        let mut dice = Dice::for_battle(campaign_seed, battle_number);
        let mut map_rng = dice.generator("map");
        let mut weather_rng = dice.generator("weather");
        let mut look_rng = dice.generator("alien looks");
        let fx = Rng::new(fx_seed);
        let (tiles, ps, aspa) = Self::gen_map(&spec, &mut map_rng);
        let (weather, weather_desc, sun_dir, sun_col, ambient, fog_col) = compute_environment(&spec, &mut weather_rng);
        let weapon_idx = |name: &str| data.weapons.iter().position(|w| w.name == name).unwrap_or(0);
        let mut b = Self {
            dice, fx,
            tiles, units: Vec::new(), selected: 0, mode: ShotMode::Snap, phase: Phase::Player,
            turn: 1, hover: (0, 0), cam_yaw: 0.72, cam_zoom: 0.80, cam_pan: Vec2::ZERO,
            effects: Vec::new(), log: Vec::new(), mission: spec.clone(), underwater: spec.underwater,
            biome: spec.biome, weather, weather_desc, sun_dir, sun_col, ambient, fog_col, time: 0.0, alien_timer: 0.0, alien_step: 0, end_timer: 0.0,
            shots_fired: 0, hits: 0, reaction_shots: 0, pending_reaction: None, lmb_press: -10.0, rmb_press: -10.0, input_armed: false, hud_health: false, hud_ammo: false, hud_objective: false,
            selftest: false, target_alien: None, show_help: false, last_click: 0.0,
            move_tiles: Vec::new(), screen_flash: 0.0, victory_applied: false,
            end_turn_clicked: false, fire_clicked: false, reload_clicked: false,
            kneel_clicked: false, grenade_clicked: false, smoke_clicked: false, medkit_clicked: false, melee_clicked: false,
            inventory_open: false, inventory_selected_slot: 0, inventory_clicked: false,
            view_level: 2, psi_open: false, psi_target: None, probed_alien: None,
            lvl_up_clicked: false, lvl_down_clicked: false, psi_clicked: false,
            uw_audio_timer: 0.0, gfx_ready: false, dbg_view: 0, lamp_dark: 0, lamp_bright: 0, active_flash_mask: 0,
            incidents: Vec::new(),
            withdrawn: false,
            withdraw_armed: false,
            active_hand_flares: Vec::new(),
            active_sky_flare_turns: 0,
            glow_pools: Vec::new(),
            suppress_landing_craft: false,
            mission_goal: crate::signposts::MissionGoal::EliminateAll,
            civilians_saved: 0,
            scripted_goal_done: false,
            lunar_turns_at_core: 0,
            bond_table: crate::stories_and_agent::BondTable::default(),
            shieldings: Vec::new(),
            footprints: crate::stories_and_agent::FootprintTracker::default(),
            breached_tiles: Vec::new(),
            split_vote_armed: false,
            weather_sight_rules_enabled: false,
            sky_flare_zones: Vec::new(),
            armed_trip_mines: Vec::new(),
            husk_nodes: Vec::new(),
        };
        // soldiers
        let mut k = 0;
        for (ci, s) in soldiers.iter().enumerate() {
            if !s.assigned || s.dead || s.wounded_days > 0 { continue; }
            if k >= ps.len() { break; }
            let (x, y) = ps[k];
            let is_regent_refugee = s.history.species == crate::refugees::Species::Regent
                || s.weapon >= data.weapons.len();
            let mut weapon = if is_regent_refugee { 0 } else { s.weapon };
            let mut armor = s.armor;
            if spec.underwater {
                if !is_regent_refugee && data.weapons[weapon].env == Env::Surface {
                    weapon = weapon_idx("DIVE RIFLE");
                }
                if !ARMORS[armor as usize % ARMORS.len()].underwater { armor = 3; }
            } else {
                // Dive gear is not worn on land.
                if !is_regent_refugee && data.weapons[weapon].env == Env::Underwater {
                    weapon = weapon_idx("SERVICE RIFLE");
                }
                if ARMORS[armor as usize % ARMORS.len()].underwater { armor = 0; }
            }
            let mut u = Unit {
                side: Side::Player, orig_side: Side::Player, x: x as f32, y: y as f32, facing: 0.0,
                hp: s.hp.max(1), max_hp: s.stats.health, tu: s.stats.tu as f32, max_tu: s.stats.tu as f32,
                acc: s.stats.firing, throwing: s.stats.throwing, reactions: s.stats.reactions, armor,
                armor_class: ARMORS[armor as usize % ARMORS.len()].armor_class,
                armor_cur: soldier_armor_cur(armor),
                morale: if matches!(
                    s.history.species,
                    crate::refugees::Species::Tender
                        | crate::refugees::Species::Lash
                        | crate::refugees::Species::Regent
                ) {
                    (100 - crate::refugee_upkeep_and_stims::refugee_unfed_morale_penalty(s.unfed_days.into())).max(0)
                } else {
                    starting_battle_morale(s.unfed_days)
                },
                bravery_mod: (11 - s.stats.bravery / 10).clamp(1, 10),
                psi_strength: if is_regent_refugee { s.stats.psi_strength.max(60) } else { s.stats.psi_strength },
                psi_skill: if is_regent_refugee { s.stats.psi_skill.max(38) } else { s.stats.psi_skill },
                stun: 0,
                weapon, ammo: if is_regent_refugee { 0 } else if s.ammo <= 0 { data.clip_size(&data.weapons[weapon]) } else { s.ammo },
                spare: s.spare, kneeling: false, alive: true, path: Vec::new(), anim_phase: b.fx.unit() * 6.28,
                muzzle: 0.0, hit_flash: 0.0, death_t: 0.0, name: s.name.clone(), rank: s.rank, look: s.look,
                alien_kind: 0, grenades: s.grenades, smoke_grenades: s.smoke_grenades, medkits: s.medkits, has_knife: s.has_knife,
                has_scanner: data.item(if spec.underwater { 1 } else { 0 }, 25).name != "RESERVED",
                wounds: s.wounds,
                soldier_idx: ci, kills: 0, kills_by_kind: [0; 12], times_panicked: 0, shot_flash: 0.0, moved_this_turn: 0.0, reaction_used: false,
                mind_controlled: false, overwatch: false, status: CreatureStatus::default(),
                unit_fear: Some(s.history.fear),
                fears_fire: s.history.fear == Fear::Fire,
                fear_triggered: false,
                worker_lost_id: None,
                unit_species: s.history.species,
                lash_pardon_mask: 0,
                worker_state: crate::signposts::WorkerUnitState::default(),
                unit_strength: Some(s.history.strength),
                unit_citations: s.history.citations.clone(),
                healed_allies: Vec::new(),
                ranger_free_ow_used: false,
                breached_door_this_turn: false,
                breacher_free_shot_used: false,
                guardian_shot_used: false,
                vis_pos: None, vis_facing: None, vis_reactions: Vec::new(),
            };
            u.facing = facing_angle(1.0, 0.0);
            b.units.push(u);
            k += 1;
        }
        // aliens
        for (ai, kind) in spec.aliens.iter().enumerate() {
            if ai >= aspa.len() { break; }
            let (x, y) = aspa[ai];
            let ak = alien_def(data, b.underwater, *kind, spec.tier);
            let init_side = if !b.underwater && *kind == 10 { Side::Wild } else { Side::Alien };
            let mut u = Unit {
                side: init_side, orig_side: init_side, x: x as f32, y: y as f32, facing: facing_angle(-1.0, 0.0),
                hp: ak.hp, max_hp: ak.hp, tu: ak.tu as f32, max_tu: ak.tu as f32,
                acc: ak.acc, throwing: ak.acc, reactions: ak.reactions, armor: 0,
                armor_class: ak.armor_class, armor_cur: ak.armor_locs,
                morale: 100,
                bravery_mod: ak.bravery_mod,
                psi_strength: ak.psi_strength,
                psi_skill: ak.psi_skill,
                stun: 0,
                weapon: ak.weapon,
                ammo: 99, spare: 0, kneeling: false, alive: true, path: Vec::new(),
                anim_phase: b.fx.unit() * 6.28, muzzle: 0.0, hit_flash: 0.0, death_t: 0.0,
                name: ak.name.to_string(), rank: 0, look: Look::random(&mut look_rng), alien_kind: *kind as usize,
                grenades: 0, smoke_grenades: 0, medkits: 0, has_knife: false, has_scanner: false, wounds: 0, soldier_idx: 0, kills: 0, kills_by_kind: [0; 12], times_panicked: 0, shot_flash: 0.0, moved_this_turn: 0.0, reaction_used: false,
                mind_controlled: false, overwatch: false, status: initial_creature_status(b.underwater, *kind as usize),
                unit_fear: None,
                fears_fire: false,
                fear_triggered: false,
                worker_lost_id: None,
                unit_species: crate::refugees::Species::Human,
                lash_pardon_mask: 0,
                worker_state: if !b.underwater && *kind as usize == ALIEN_KIND_HUMAN_WORKER {
                    crate::signposts::initial_worker_state((spec.tier.clamp(1, 3)) as u8)
                } else {
                    crate::signposts::WorkerUnitState::default()
                },
                unit_strength: None,
                unit_citations: Vec::new(),
                healed_allies: Vec::new(),
                ranger_free_ow_used: false,
                breached_door_this_turn: false,
                breacher_free_shot_used: false,
                guardian_shot_used: false,
                vis_pos: None, vis_facing: None, vis_reactions: Vec::new(),
            };
            u.armor = ak.armor.min(255) as u8;
            b.units.push(u);
        }
        b.spawn_deterministic_husks(
            campaign_seed ^ (battle_number as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        );
        b.compute_visibility();
        b.log(format!("DEPLOYED: {}", spec.name), CYAN);
        b.log(if spec.underwater { "DIVE GEAR ON. SURFACE WEAPONS STAY IN THE RACK." } else { "SQUAD DEPLOYED. GOOD HUNTING." }, if spec.underwater { CYAN } else { AMBER });
        b
    }

    /// Wave 44: Deterministically places `1..=3` `HuskNode` hazards on far-side open ground
    /// tiles for surface raids, base defenses, and tier >= 2 missions (zero `Dice` draws).
    pub(crate) fn spawn_deterministic_husks(&mut self, seed: u64) {
        if self.underwater {
            return;
        }
        let is_base_def = self.mission.name.to_ascii_uppercase().contains("BASE DEFENSE");
        if !(self.mission.raid || is_base_def || self.mission.tier >= 2) {
            return;
        }
        let count = if self.mission.raid || is_base_def {
            3usize
        } else {
            ((self.mission.tier.saturating_sub(1)) as usize).clamp(1, 3)
        };
        let mut h = seed.wrapping_add(0x4855_534B_5F53_4544);
        let mut placed = 0usize;
        for attempt in 0..96u64 {
            if placed >= count {
                break;
            }
            h = h.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(1442695040888963407 ^ attempt);
            let x = 18 + (((h >> 16) % (TW - 20).max(1) as u64) as i32);
            let y = 2 + (((h >> 32) % (TH - 4).max(1) as u64) as i32);
            if !in_bounds(x, y) {
                continue;
            }
            if x <= 10 && (8..=17).contains(&y) {
                continue;
            }
            if self.tiles[tile_idx(x, y)].obstacle != 0 {
                continue;
            }
            if self.husk_nodes.iter().any(|n| n.x == x && n.y == y) {
                continue;
            }
            let near_unit = self.units.iter().any(|u| {
                let dx = u.x.round() as i32 - x;
                let dy = u.y.round() as i32 - y;
                dx * dx + dy * dy <= 4
            });
            if near_unit {
                continue;
            }
            self.husk_nodes.push(crate::husks_and_civilians::HuskNode::new(x, y));
            placed += 1;
        }
    }

    pub(super) fn new(g: &mut Game, mut spec: MissionSpec) -> Self {
        // debug overrides (`--biome`, `--clock`); never set in normal play
        if let Some((la, lo)) = g.dbg_site {
            spec.lat = la; spec.lon = lo;
            if !spec.underwater { spec.biome = g.data.terrain_at(la, lo); }
        }
        if let (Some(bi), false) = (g.dbg_biome, spec.underwater) { spec.biome = bi; }
        if let Some(c) = g.dbg_clock {
            spec.month = [Month::Jan, Month::Feb, Month::Mar, Month::Apr, Month::May, Month::Jun, Month::Jul, Month::Aug, Month::Sep, Month::Oct, Month::Nov, Month::Dec][(c.month - 1).clamp(0, 11) as usize];
            spec.minute_of_day = (c.minute - spec.lon * 4.0).rem_euclid(1440.0) as i32;
        }
        // This battle's own dice, from the campaign seed and the battle's number.
        g.battles_started += 1;
        let mut b = Self::new_headless(
            &g.data,
            g.campaign_seed,
            g.battles_started,
            &g.soldiers,
            spec,
            crate::clock_seed() ^ 0xF00D_5EED,
        );
        if let (Some(wo), false) = (g.dbg_weather, b.underwater) {
            b.weather = wo & 15;
            let name = match wo { 1 => "OVERCAST RAIN", 2 => "LIGHT SNOW", 3 => "BLOWING DUST", 17 => "RAIN STORM", 18 => "BLIZZARD", 19 => "DUST STORM", _ => "CLEAR SKIES" };
            let head = b.weather_desc.rsplit_once(" // ").map(|(h, _)| h.to_string()).unwrap_or_default();
            b.weather_desc = format!("{} // {}", head, name);
        }
        let scanner_item = if b.underwater { "HANDHELD SONAR" } else { "HANDHELD RADAR" };
        let owned_scanners = g
            .bases
            .iter()
            .map(|base| base.item_count(scanner_item).max(0))
            .sum::<i32>() as usize;
        b.assign_owned_scanners(owned_scanners);
        b.dbg_view = g.dbg_view;
        b.weather_sight_rules_enabled = true;
        b.compute_visibility();
        b
    }

    /// Issues handheld radar/sonar scanners to up to `owned_count` deployed Hearth soldiers
    /// matching actual `HANDHELD RADAR` / `HANDHELD SONAR` inventory in base stores.
    pub fn assign_owned_scanners(&mut self, owned_count: usize) {
        let mut issued = 0usize;
        for u in &mut self.units {
            if u.is_hearth_soldier() {
                u.has_scanner = issued < owned_count;
                issued += 1;
            }
        }
    }

    pub(super) fn player_units(&self) -> impl Iterator<Item = &Unit> { self.units.iter().filter(|u| u.side == Side::Player) }
    pub(super) fn alien_units(&self) -> impl Iterator<Item = &Unit> { self.units.iter().filter(|u| u.side == Side::Alien) }
    pub fn alive_players(&self) -> usize { self.player_units().filter(|u| u.alive).count() }
    /// Living Registrar-controlled hostiles (`Side::Alien`). Battle ends in `Phase::Victory` once zero
    /// `Side::Alien` units remain alive; living `Side::Wild` Cinders / broken-spike Mauls and
    /// `Side::Civilian` bystanders do not block victory (default rule, to settle with the owner).
    pub fn alive_aliens(&self) -> usize { self.alien_units().filter(|u| u.alive).count() }
    pub fn alive_wild(&self) -> usize { self.units.iter().filter(|u| u.alive && u.side == Side::Wild).count() }
    pub fn alive_hostiles(&self) -> usize { self.units.iter().filter(|u| u.alive && u.is_player_hostile()).count() }
    pub fn has_wild_turn_units(&self) -> bool {
        self.units.iter().any(|u| (u.alive && u.side == Side::Wild) || (u.mind_controlled && u.orig_side == Side::Wild))
    }
    /// True for creatures/workers that can never be captured as warehouse specimens (`Maul = 3`, `Cinder = 10`, `Human Worker = 11`).
    pub fn is_non_capturable_species(&self, u: &Unit) -> bool {
        !self.underwater
            && u.is_alien_species()
            && matches!(u.alien_kind, 3 | 10 | ALIEN_KIND_HUMAN_WORKER)
    }

    /// True iff `target` is a living, unburied unit marked by a Kite, standing in clear air
    /// (`smoke == 0 && choke == 0`), AND at least one living `Side::Alien` land Kite currently has
    /// unobstructed `los` to `target`. Killing the Kite or popping smoke/choke ends the spot immediately.
    pub fn is_spotted_by_kite(&self, target: usize) -> bool {
        if self.underwater || target >= self.units.len() {
            return false;
        }
        let t = &self.units[target];
        if !t.alive || t.status.buried || !t.status.marked_by_kite {
            return false;
        }
        let (tx, ty) = (t.x.round() as i32, t.y.round() as i32);
        if !in_bounds(tx, ty) {
            return false;
        }
        let tt = &self.tiles[tile_idx(tx, ty)];
        if tt.smoke_density() > 0 || tt.choke() > 0 {
            return false;
        }
        self.units.iter().any(|k| {
            k.alive
                && !k.status.buried
                && k.side == Side::Alien
                && k.is_alien_species()
                && k.alien_kind == 1
                && self.los(k.x.round() as i32, k.y.round() as i32, tx, ty)
        })
    }

    /// Computes the Wave 33 effective sight radius (in squares) for a watcher with `sight_bonus`
    /// observing target tile `(tx, ty)`.
    pub fn effective_sight_radius_to_tile(&self, tx: i32, ty: i32, sight_bonus: i32) -> i32 {
        let sun_elev_deg = if self.underwater {
            -90.0
        } else {
            sky::Moment::new(
                2027,
                self.mission.month as i32 + 1,
                15,
                self.mission.minute_of_day as f32,
            )
            .sun_at(self.mission.lat, self.mission.lon)
            .elevation
            .to_degrees()
        };
        let weather_code = if !self.underwater && self.weather > 0 && weather_heavy(self) {
            self.weather | 16
        } else {
            self.weather
        };
        let is_moon = self.mission.kind == MissionKind::Moon;
        let pylon_or_core_lit = is_moon && {
            let mut near_beacon = (tx - TW / 2).pow(2) + (ty - TH / 2).pow(2) <= 36;
            if !near_beacon {
                for py_y in (ty - 6).max(0)..=(ty + 6).min(TH - 1) {
                    for py_x in (tx - 6).max(0)..=(tx + 6).min(TW - 1) {
                        if self.tiles[tile_idx(py_x, py_y)].obstacle == 13
                            && (py_x - tx).pow(2) + (py_y - ty).pow(2) <= 36
                        {
                            near_beacon = true;
                            break;
                        }
                    }
                    if near_beacon {
                        break;
                    }
                }
            }
            near_beacon
        };
        let flashlights: Vec<(f32, f32, f32)> = self
            .units
            .iter()
            .filter(|u| u.alive && u.side == Side::Player && u.is_hearth_soldier())
            .map(|u| (u.x, u.y, u.facing))
            .collect();
        let target_lit = crate::sight_and_detection::is_square_illuminated_for_sight(
            tx,
            ty,
            &self.active_hand_flares,
            &self.sky_flare_zones,
            self.active_sky_flare_turns,
            |fx, fy| in_bounds(fx, fy) && self.tiles[tile_idx(fx, fy)].fire > 0,
            pylon_or_core_lit,
            &flashlights,
        );
        crate::sight_and_detection::effective_sight_radius_sq(
            sun_elev_deg,
            weather_code,
            self.underwater,
            is_moon,
            target_lit,
            sight_bonus,
        )
    }

    pub(crate) fn compute_visibility(&mut self) {
        for t in self.tiles.iter_mut() { t.visible = false; }
        let players: Vec<(f32, f32, crate::refugees::Species, Option<Strength>, i32)> = self
            .units
            .iter()
            .filter(|u| u.side == Side::Player && u.alive)
            .map(|u| {
                (
                    u.x,
                    u.y,
                    u.unit_species,
                    u.unit_strength,
                    crate::stories_and_agent::ranger_sight_bonus_sq(&u.unit_citations),
                )
            })
            .collect();
        for (px, py, sp, strength, sight_bonus) in players {
            let cx = px.round() as i32; let cy = py.round() as i32;
            let rad = 12 + sight_bonus;
            let max_d2 = if sight_bonus > 0 { rad * rad } else { 150 };
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let x = cx + dx; let y = cy + dy;
                    if !in_bounds(x, y) { continue; }
                    let d2 = dx * dx + dy * dy;
                    if self.weather_sight_rules_enabled {
                        let eff_r = self.effective_sight_radius_to_tile(x, y, sight_bonus);
                        if d2 > eff_r * eff_r { continue; }
                    } else if d2 > max_d2 {
                        continue;
                    }
                    if self.los(cx, cy, x, y) {
                        let i = tile_idx(x, y);
                        self.tiles[i].visible = true;
                        self.tiles[i].explored = true;
                    }
                }
            }
            if strength == Some(Strength::Empath) {
                for wi in 0..self.units.len() {
                    if !self.units[wi].alive
                        || !self.units[wi].worker_state.disguised_as_civilian
                        || self.units[wi].worker_state.revealed
                    {
                        continue;
                    }
                    let (wx, wy) = (self.units[wi].x.round() as i32, self.units[wi].y.round() as i32);
                    let d2 = (wx - cx).pow(2) + (wy - cy).pow(2);
                    let has_los = self.los(cx, cy, wx, wy);
                    if crate::signposts::empath_reveals_disguised_worker(
                        Strength::Empath,
                        d2,
                        has_los,
                        &self.units[wi].worker_state,
                    ) {
                        crate::signposts::reveal_disguised_worker(&mut self.units[wi].worker_state);
                    }
                }
            }
            if sp == crate::refugees::Species::Tender {
                for ei in 0..self.units.len() {
                    if !self.units[ei].alive || self.units[ei].side == Side::Player || self.units[ei].status.buried {
                        continue;
                    }
                    let (ex, ey) = (self.units[ei].x.round() as i32, self.units[ei].y.round() as i32);
                    let psi = self.units[ei].psi_skill;
                    let ak = self.units[ei].is_alien_species().then_some(self.units[ei].alien_kind);
                    if crate::refugees::tender_senses_unit((cx, cy), (ex, ey), psi, ak) && in_bounds(ex, ey) {
                        let tidx = tile_idx(ex, ey);
                        self.tiles[tidx].visible = true;
                        self.tiles[tidx].explored = true;
                    }
                }
            }
        }
    }

    /// Sight test. True when nothing stops the line. Same answer as `line_of_fire(..).blocked == false`.
    pub(crate) fn los(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        !self.line_of_fire(x0, y0, x1, y1, None).blocked
    }

    /// One walk of the line: does it block, and how much cover is on it. With a shooter side, living
    /// units of that side on the line count as heavy cover. Pure.
    pub(super) fn line_of_fire(&self, x0: i32, y0: i32, x1: i32, y1: i32, shooter_side: Option<Side>) -> LineOfFire {
        walk_line(x0, y0, x1, y1, |x, y| {
            let t = tile_at(self, x, y);
            let mut c = LineCell::default();
            if obstacle_blocks(t.obstacle) { c.blocks = true; }
            if t.h >= 2 { c.blocks = true; }
            c.smoke = t.cloud_density();
            // Settled 1.0 rule (Q73): single-square cover order is strictly obstacle -> friend -> smoke.
            match t.obstacle {
                0 | 2 | 4 | 10 | 12 | 13 => {}
                1 => { c.heavy += 1; c.things[0] = Some(CoverKind::Rock); }
                3 => { c.heavy += 1; c.things[0] = Some(CoverKind::Block); }
                _ => { c.light += 1; c.things[0] = Some(CoverKind::Crystal); }
            }
            if let Some(side) = shooter_side {
                if let Some(u) = self.unit_at(x, y) {
                    if self.units[u].side == side && !self.units[u].status.buried {
                        c.heavy += 1;
                        c.things[1] = Some(CoverKind::Friend(u));
                    }
                }
            }
            if c.smoke > 0 { c.light += 1; c.things[2] = Some(CoverKind::Smoke); }
            c
        })
    }

    /// Odds for this shooter firing at this target in this mode. The ONLY place shot odds are worked out.
    /// Pure: no dice, no sound, no change to the battle.
    pub fn shot_odds(&self, data: &GameData, shooter: usize, target: usize, mode: ShotMode) -> ShotOdds {
        self.shot_detail(data, shooter, target, mode).0
    }

    /// `shot_odds` and the cover things behind its `cover` part, in order from the shooter outward.
    pub(super) fn shot_detail(&self, data: &GameData, shooter: usize, target: usize, mode: ShotMode) -> (ShotOdds, Vec<CoverThing>) {
        let (s, t) = (&self.units[shooter], &self.units[target]);
        if t.status.buried || s.status.buried {
            return (ShotOdds { percent: 0, blocked: true, base: 0, height: 0, range: 0, cover: 0 }, Vec::new());
        }
        let (sx, sy) = (s.x.round() as i32, s.y.round() as i32);
        let (tx, ty) = (t.x.round() as i32, t.y.round() as i32);
        let line = self.line_of_fire(sx, sy, tx, ty, Some(s.side));
        let squares = (((tx - sx).pow(2) + (ty - sy).pow(2)) as f32).sqrt().round() as i32;
        let lash_spotted = line.blocked
            && !self.underwater
            && s.is_alien_species()
            && s.alien_kind == 2
            && squares <= LASH_SPOTTED_MAX_RANGE
            && self.is_spotted_by_kite(target);
        let blocked = line.blocked && !lash_spotted;
        let base = self.aim_odds(data, shooter, mode);
        if self.mode_accuracy(data, shooter, mode) <= 0 {
            // No such mode on this weapon. A weak shooter (base 0) still gets the other parts.
            return (ShotOdds { percent: 0, blocked, base: 0, height: 0, range: 0, cover: 0 }, Vec::new());
        }
        let (sh, th) = (tile_at(self, sx, sy).h, tile_at(self, tx, ty).h);
        let height = if sh > th { 10 } else if sh < th { -10 } else { 0 };
        let range = range_penalty_for_weapon(&data.weapons[s.weapon], squares);
        let (cover, cover_things) = if lash_spotted {
            (LASH_SPOTTED_PENALTY, Vec::new())
        } else {
            let mut seen_friends = 0u64;
            let mut dedup_heavy = line.heavy;
            let mut dedup_things = Vec::with_capacity(line.cover.len());
            for ct in line.cover {
                if let CoverKind::Friend(fi) = ct.kind {
                    if fi == shooter || fi == target {
                        dedup_heavy = (dedup_heavy - 1).max(0);
                        continue;
                    }
                    if fi < 64 {
                        let bit = 1u64 << fi;
                        if seen_friends & bit != 0 {
                            dedup_heavy = (dedup_heavy - 1).max(0);
                            continue;
                        }
                        seen_friends |= bit;
                    }
                }
                dedup_things.push(ct);
            }
            (cover_penalty(line.light, dedup_heavy), dedup_things)
        };
        (ShotOdds { percent: combine_odds(base, height, range, cover), blocked, base, height, range, cover }, cover_things)
    }

    /// The weapon's accuracy for this fire mode. 0 or less means the weapon has no such mode.
    pub(super) fn mode_accuracy(&self, data: &GameData, shooter: usize, mode: ShotMode) -> i32 {
        let wd = &data.weapons[self.units[shooter].weapon];
        data.item(wd.game, wd.item).acc[mode.idx()] as i32
    }

    /// Base odds (shooter, weapon and aim only). The helper behind `base`; never shown on its own.
    pub(super) fn aim_odds(&self, data: &GameData, shooter: usize, mode: ShotMode) -> i32 {
        let u = &self.units[shooter];
        let wa = self.mode_accuracy(data, shooter, mode);
        if wa <= 0 { return 0; }
        hit_chance(u.acc, wa, u.kneeling, u.hp, u.max_hp, u.wounds, false)
    }

    /// Step B (`Wave 23`): returns all grid squares occupied by `unit_idx` (`2x2` Maul / working Lathe, `1x2` Lash, `1x5` surfaced Gorger).
    pub fn occupied_squares_of(&self, unit_idx: usize) -> Vec<(i32, i32)> {
        let Some(u) = self.units.get(unit_idx) else { return Vec::new(); };
        let ax = u.x.round() as i32;
        let ay = u.y.round() as i32;
        if !u.is_alien_species() {
            return vec![(ax, ay)];
        }
        let surfaced = !u.status.buried;
        let lathe_working = u.alien_kind == 6 && u.status.work_turns > 0;
        let fp = crate::machines_and_footprints::unit_footprint_squares(
            self.underwater,
            u.alien_kind,
            surfaced,
            lathe_working,
        );
        crate::machines_and_footprints::footprint_tiles(ax, ay, fp, TW, TH)
    }

    pub(super) fn unit_at_excluding(&self, x: i32, y: i32, exclude: Option<usize>) -> Option<usize> {
        (0..self.units.len()).find(|&i| {
            Some(i) != exclude && self.units[i].alive && self.occupied_squares_of(i).contains(&(x, y))
        })
    }

    pub(super) fn unit_at(&self, x: i32, y: i32) -> Option<usize> {
        self.unit_at_excluding(x, y, None)
    }

    /// Wave 25a: stamps a `6x6` HEARTH base interior map over this battle and suppresses the outdoor landing craft.
    pub fn apply_base_interior_layout(&mut self, cells: &[crate::base_interior::FacilityCell]) {
        let imap = crate::base_interior::build_base_interior_map(cells);
        self.suppress_landing_craft = imap.suppress_landing_craft;
        for y in 0..TH {
            for x in 0..TW {
                if let Some(it) = imap.get(x, y) {
                    let t = &mut self.tiles[tile_idx(x, y)];
                    t.h = 0;
                    t.obstacle = it.obstacle;
                    t.obstacle_hp = it.obstacle_hp;
                    t.fire = 0;
                    t.set_smoke_and_choke(0, 0);
                    if it.is_doorway {
                        self.breached_tiles.push((x, y));
                    }
                }
            }
        }
        let mut p_idx = 0usize;
        let mut a_idx = 0usize;
        for u in &mut self.units {
            if u.side == Side::Player {
                if let Some(&(sx, sy)) = imap.player_spawns.get(p_idx) {
                    u.x = sx as f32;
                    u.y = sy as f32;
                    p_idx += 1;
                }
            } else if u.is_player_hostile() {
                if let Some(&(ax, ay)) = imap.alien_spawns.get(a_idx) {
                    u.x = ax as f32;
                    u.y = ay as f32;
                    a_idx += 1;
                }
            }
        }
        self.compute_visibility();
    }

    /// Stamps a `Wave 25` surface place recipe (`RoadsideFuelStation`, `Farmstead`, `ResearchOutpost`,
    /// or `TownCrossroads`) into the open south courtyard on campaign surface raid sites without
    /// blocking the landing bay, UFO hull, or any unit's starting footprint.
    pub fn apply_surface_raid_recipe(&mut self, seed: u64) {
        if self.underwater || self.suppress_landing_craft {
            return;
        }
        let rkind = crate::map_recipes::select_recipe_for_biome(self.biome, seed);
        for (rx, ry, obs, hp) in crate::map_recipes::stamp_recipe_placements(rkind, 5, 16, TW, TH) {
            if (rx >= 18 && ry <= 17) || self.unit_at(rx, ry).is_some() {
                continue;
            }
            let ti = tile_idx(rx, ry);
            self.tiles[ti].h = 0;
            self.tiles[ti].obstacle = obs;
            self.tiles[ti].obstacle_hp = hp;
        }
        self.compute_visibility();
    }

    /// Wave 30: stamps the Lunar Far-Side Seed crater/ridge heightmap and 4 destructible core pylons.
    pub fn apply_lunar_farside_layout(&mut self, seed: u64) {
        let lmap = crate::moon::generate_lunar_farside_map(seed);
        self.suppress_landing_craft = true;
        for y in 0..TH {
            for x in 0..TW {
                let ti = tile_idx(x, y);
                let h_lvl = (lmap.heights[y as usize][x as usize] / 0.62).round().clamp(0.0, 2.0) as i32;
                let obs = lmap.obstacles[y as usize][x as usize];
                self.tiles[ti].h = h_lvl;
                self.tiles[ti].obstacle = obs;
                self.tiles[ti].obstacle_hp = if obs == 13 { 180 } else if obs == 1 { 60 } else { 0 };
            }
        }
        for u in &mut self.units {
            let (ux, uy) = (u.x.round() as i32, u.y.round() as i32);
            if in_bounds(ux, uy) && self.tiles[tile_idx(ux, uy)].obstacle != 0 {
                self.tiles[tile_idx(ux, uy)].obstacle = 0;
                self.tiles[tile_idx(ux, uy)].obstacle_hp = 0;
            }
        }
        self.compute_visibility();
    }
    pub(super) fn selected_unit(&self) -> Option<&Unit> { self.units.get(self.selected) }

    /// Cycle to the next living soldier; used by Tab and the squad strip.
    pub(super) fn cycle_soldier(&mut self) {
        let players: Vec<usize> = self.units.iter().enumerate()
            .filter(|(_, u)| u.alive && u.side == Side::Player)
            .map(|(i, _)| i).collect();
        if players.is_empty() { return; }
        let at = players.iter().position(|i| *i == self.selected).unwrap_or(0);
        self.selected = players[(at + 1) % players.len()];
    }

    pub(super) fn walk_cost(&self, x: i32, y: i32, from: (i32, i32)) -> f32 {
        let t = tile_at(self, x, y);
        let from_t = tile_at(self, from.0, from.1);
        let mut c = 4.0;
        // Extra TU for climbing or descending a level
        if t.h > from_t.h {
            let climb_tu = if !self.underwater && self.mission.gravity < 0.5 {
                crate::moon::LUNAR_CLIMB_TU_COST as f32
            } else {
                4.0
            };
            c += (t.h - from_t.h) as f32 * climb_tu;
        } else if t.h < from_t.h {
            c += (from_t.h - t.h) as f32 * 2.0;
        }
        if t.kind == 9 { c += 3.0; }
        if (x - from.0).abs() + (y - from.1).abs() == 2 { c *= 1.5; }
        c
    }

    pub(super) fn mover_at_anchor(&self, sq: (i32, i32)) -> Option<usize> {
        self.units
            .iter()
            .position(|u| u.alive && (u.x.round() as i32, u.y.round() as i32) == sq)
    }

    pub(super) fn mover_footprint_at(&self, mover: Option<usize>) -> (u8, u8) {
        let Some(idx) = mover else { return (1, 1); };
        let Some(u) = self.units.get(idx) else { return (1, 1); };
        if !u.is_alien_species() {
            return (1, 1);
        }
        let surfaced = !u.status.buried;
        let lathe_working = u.alien_kind == 6 && u.status.work_turns > 0;
        crate::machines_and_footprints::unit_footprint_squares(
            self.underwater,
            u.alien_kind,
            surfaced,
            lathe_working,
        )
    }

    pub(super) fn footprint_clear_for(&self, nx: i32, ny: i32, fp: (u8, u8), mover: Option<usize>) -> bool {
        if fp == (1, 1) {
            if !in_bounds(nx, ny) { return false; }
            let t = tile_at(self, nx, ny);
            return t.obstacle == 0 && t.h < 3 && self.unit_at_excluding(nx, ny, mover).is_none();
        }
        crate::machines_and_footprints::footprint_fits(nx, ny, fp, TW, TH, |tx, ty| {
            let t = tile_at(self, tx, ty);
            t.obstacle != 0 || t.h >= 3 || self.unit_at_excluding(tx, ty, mover).is_some()
        })
    }

    pub(super) fn can_step_between_for(&self, cur: (i32, i32), nx: i32, ny: i32, mover: Option<usize>) -> bool {
        if !in_bounds(nx, ny) { return false; }
        let dx = nx - cur.0;
        let dy = ny - cur.1;
        if (dx == 0 && dy == 0) || dx.abs() > 1 || dy.abs() > 1 { return false; }
        let fp = self.mover_footprint_at(mover);
        if !self.footprint_clear_for(nx, ny, fp, mover) { return false; }
        if dx != 0 && dy != 0 {
            let a = tile_at(self, cur.0 + dx, cur.1);
            let b = tile_at(self, cur.0, cur.1 + dy);
            if a.obstacle != 0 || b.obstacle != 0 { return false; }
        }
        true
    }

    /// Shared 8-direction step legality used by `path_to`, `reachable`, and `resolve_move`.
    pub(super) fn can_step_between(&self, cur: (i32, i32), nx: i32, ny: i32) -> bool {
        self.can_step_between_for(cur, nx, ny, self.mover_at_anchor(cur))
    }

    pub fn path_to(&self, start: (i32, i32), goal: (i32, i32), max_tu: f32) -> Vec<(i32, i32)> {
        if !in_bounds(start.0, start.1) || !in_bounds(goal.0, goal.1) || start == goal || max_tu <= 0.0 {
            return Vec::new();
        }
        let mover = self.mover_at_anchor(start);
        let fp = self.mover_footprint_at(mover);
        if !self.footprint_clear_for(goal.0, goal.1, fp, mover) {
            return Vec::new();
        }
        const N: usize = (TW * TH) as usize;
        let mut dist = [f32::INFINITY; N];
        let mut settled = [false; N];
        let mut came = [(0i32, 0i32); N];
        let mut open = vec![start];
        dist[tile_idx(start.0, start.1)] = 0.0;
        while !open.is_empty() {
            let mut best = 0;
            let mut bestf = f32::INFINITY;
            for (i, p) in open.iter().enumerate() {
                let g = dist[tile_idx(p.0, p.1)];
                let h = ((p.0 - goal.0).abs() + (p.1 - goal.1).abs()) as f32;
                let f = g + h;
                if f < bestf || (f == bestf && (p.1, p.0) < (open[best].1, open[best].0)) {
                    bestf = f;
                    best = i;
                }
            }
            let cur = open.swap_remove(best);
            let cidx = tile_idx(cur.0, cur.1);
            if settled[cidx] { continue; }
            settled[cidx] = true;
            let base = dist[cidx];
            if base > max_tu { continue; }
            if cur == goal {
                let mut path = Vec::new();
                let mut c = cur;
                while c != start {
                    path.push(c);
                    c = came[tile_idx(c.0, c.1)];
                }
                path.reverse();
                return path;
            }
            for (dx, dy) in [(-1,0),(1,0),(0,-1),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)] {
                let (nx, ny) = (cur.0 + dx, cur.1 + dy);
                if !self.can_step_between_for(cur, nx, ny, mover) { continue; }
                let nidx = tile_idx(nx, ny);
                if settled[nidx] { continue; }
                let nc = base + self.walk_cost(nx, ny, cur);
                if nc <= max_tu && nc < dist[nidx] {
                    dist[nidx] = nc;
                    came[nidx] = cur;
                    open.push((nx, ny));
                }
            }
        }
        Vec::new()
    }

    /// Full-map 8-direction approach pathfinder for AI movement toward an occupied or distant
    /// square `target`. Runs Dijkstra over the full 26x26 grid without a single-turn cutoff,
    /// picks the reachable square closest in Euclidean distance to `target` (tie-broken by
    /// shortest TU cost, then `(y, x)`), and returns the prefix of steps affordable within `max_tu`.
    /// If `start` is already as close to `target` as any reachable unoccupied square, returns empty.
    pub fn path_toward(&self, start: (i32, i32), target: (i32, i32), max_tu: f32) -> Vec<(i32, i32)> {
        if !in_bounds(start.0, start.1) || !in_bounds(target.0, target.1) || start == target || max_tu <= 0.0 {
            return Vec::new();
        }
        let mover = self.mover_at_anchor(start);
        const N: usize = (TW * TH) as usize;
        let mut dist = [f32::INFINITY; N];
        let mut settled = [false; N];
        let mut came = [(0i32, 0i32); N];
        let mut open = vec![start];
        dist[tile_idx(start.0, start.1)] = 0.0;
        let mut best_sq = start;
        let mut best_d2 = (start.0 - target.0).pow(2) + (start.1 - target.1).pow(2);
        let mut best_cost = 0.0f32;

        while !open.is_empty() {
            let mut best = 0;
            let mut bestg = f32::INFINITY;
            for (i, p) in open.iter().enumerate() {
                let g = dist[tile_idx(p.0, p.1)];
                if g < bestg || (g == bestg && (p.1, p.0) < (open[best].1, open[best].0)) {
                    bestg = g;
                    best = i;
                }
            }
            let cur = open.swap_remove(best);
            let cidx = tile_idx(cur.0, cur.1);
            if settled[cidx] { continue; }
            settled[cidx] = true;
            let base = dist[cidx];

            let d2 = (cur.0 - target.0).pow(2) + (cur.1 - target.1).pow(2);
            if d2 < best_d2
                || (d2 == best_d2 && base < best_cost)
                || (d2 == best_d2 && base == best_cost && (cur.1, cur.0) < (best_sq.1, best_sq.0))
            {
                best_d2 = d2;
                best_cost = base;
                best_sq = cur;
            }

            for (dx, dy) in [(-1,0),(1,0),(0,-1),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)] {
                let (nx, ny) = (cur.0 + dx, cur.1 + dy);
                if !self.can_step_between_for(cur, nx, ny, mover) { continue; }
                let nidx = tile_idx(nx, ny);
                if settled[nidx] { continue; }
                let nc = base + self.walk_cost(nx, ny, cur);
                if nc < dist[nidx] {
                    dist[nidx] = nc;
                    came[nidx] = cur;
                    open.push((nx, ny));
                }
            }
        }

        if best_sq == start {
            return Vec::new();
        }
        let mut full = Vec::new();
        let mut c = best_sq;
        while c != start {
            full.push(c);
            c = came[tile_idx(c.0, c.1)];
        }
        full.reverse();

        let mut out = Vec::new();
        let mut spent = 0.0f32;
        let mut prev = start;
        for step in full {
            let step_cost = self.walk_cost(step.0, step.1, prev);
            if spent + step_cost > max_tu + 1e-5 {
                break;
            }
            spent += step_cost;
            out.push(step);
            prev = step;
        }
        out
    }

    /// Full 8-direction Dijkstra search matching `path_to` (`walk_cost`, diagonal corner rules,
    /// elevation, polar cost, obstacles, and occupied tiles) with no `.take(90)` truncation.
    pub fn reachable(&self, start: (i32, i32), tu: f32) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        if !in_bounds(start.0, start.1) || tu <= 0.0 {
            return out;
        }
        let mover = self.mover_at_anchor(start);
        const N: usize = (TW * TH) as usize;
        let mut dist = [f32::INFINITY; N];
        let mut settled = [false; N];
        let mut open = vec![start];
        dist[tile_idx(start.0, start.1)] = 0.0;
        while !open.is_empty() {
            let mut best = 0;
            let mut bestg = f32::INFINITY;
            for (i, p) in open.iter().enumerate() {
                let g = dist[tile_idx(p.0, p.1)];
                if g < bestg || (g == bestg && (p.1, p.0) < (open[best].1, open[best].0)) {
                    bestg = g;
                    best = i;
                }
            }
            let cur = open.swap_remove(best);
            let cidx = tile_idx(cur.0, cur.1);
            if settled[cidx] { continue; }
            settled[cidx] = true;
            let base = dist[cidx];
            if base > tu { continue; }
            if cur != start {
                out.push(cur);
            }
            for (dx, dy) in [(-1,0),(1,0),(0,-1),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)] {
                let (nx, ny) = (cur.0 + dx, cur.1 + dy);
                if !self.can_step_between_for(cur, nx, ny, mover) { continue; }
                let nidx = tile_idx(nx, ny);
                if settled[nidx] { continue; }
                let nc = base + self.walk_cost(nx, ny, cur);
                if nc <= tu && nc < dist[nidx] {
                    dist[nidx] = nc;
                    open.push((nx, ny));
                }
            }
        }
        out
    }

    pub(super) fn team_leadership(&self, side: Side) -> i32 {
        let mut best = 100;
        for u in &self.units {
            if u.side != side || !u.alive { continue; }
            let v = match u.rank { 2 => 110, 3 | 4 => 115, 5 => 125, 6 => 150, _ => 100 };
            best = best.max(v);
        }
        best
    }

    /// Pure window-free panic check (`MECHANICS.md` threshold `morale < 50`).
    /// Hold probability is `hold_odds = (morale * 2).clamp(0, 100)` (`100 - morale * 2` panic chance),
    /// logged via `self.dice.check(&name, "panic hold", hold_odds)`. On failure, rolls `"panic kind"`
    /// in `0..=3`: `0 => Freeze`, `1 | 2 => Flee`, `3 => Berserk (+20 morale, capped at 100)`,
    /// setting `tu = 0` and clearing `overwatch`.
    pub(super) fn resolve_unit_panic(&mut self, idx: usize) -> Option<TurnEvent> {
        if idx >= self.units.len() || !self.units[idx].alive {
            return None;
        }
        let morale = self.units[idx].morale;
        if morale >= 50 {
            return None;
        }
        let hold_odds = (morale * 2).clamp(0, 100);
        let name = self.units[idx].name.clone();
        if self.dice.check(&name, "panic hold", hold_odds) {
            return None;
        }
        let kind = match self.dice.range(&name, "panic kind", 0, 3) {
            0 => PanicKind::Freeze,
            1 | 2 => PanicKind::Flee,
            _ => PanicKind::Berserk,
        };
        self.units[idx].tu = 0.0;
        self.units[idx].overwatch = false;
        self.units[idx].times_panicked = self.units[idx].times_panicked.saturating_add(1);
        if kind == PanicKind::Berserk {
            self.units[idx].morale = (morale + 20).min(100);
        }
        Some(TurnEvent::Panicked { unit: idx, kind })
    }

    pub(super) fn check_unit_panic(&mut self, g: &mut Game, idx: usize) {
        if let Some(ev) = self.resolve_unit_panic(idx) {
            self.play_turn_events(g, &[ev]);
        }
    }

    /// A death with its sound and picture, for callers outside the shot rules (fire, wounds,
    /// explosions). The rule part is `kill_unit`.
    pub(super) fn on_unit_death(&mut self, g: &mut Game, victim_idx: usize, killer_idx: Option<usize>) {
        let mut ev = Vec::new();
        self.kill_unit(victim_idx, killer_idx, &mut ev);
        self.play_shot(g, &ev);
        self.check_end();
    }

    /// The leadership a victim's death is weighed by (used by the death morale loss).
    pub(super) fn victim_lead(&self, idx: usize) -> i32 {
        let u = &self.units[idx];
        if u.side == Side::Player {
            match u.rank { 2 => 120, 3 => 130, 5 => 150, 6 => 175, _ => 100 }
        } else { 100 }
    }

    /// The full morale loss the victim's side takes when this unit dies.
    pub(super) fn unit_death_loss(&self, idx: usize) -> i32 {
        death_morale_loss(self.units[idx].bravery_mod, self.victim_lead(idx))
    }

    /// Takes `loss` (at least 1) off every other living unit of `side`. The set a death's loss reaches.
    pub(super) fn side_morale_loss(&mut self, side: Side, except: usize, loss: i32) {
        for i in 0..self.units.len() {
            if i == except || !self.units[i].alive { continue; }
            if self.units[i].side == side {
                self.units[i].morale = (self.units[i].morale - loss.max(1)).clamp(0, 100);
            }
        }
    }

    /// Blankets tiles within `BLOAT_BURST_RADIUS` (`2.5`) of `unit_idx` with `+10..=15` smoke and
    /// `+10..=15` choking gas once (`status.burst_done = true` prevents recursive double-bursts).
    pub(super) fn resolve_bloat_burst(&mut self, unit_idx: usize, ev: &mut Vec<ShotEvent>) -> u32 {
        if self.underwater || unit_idx >= self.units.len() || self.units[unit_idx].status.burst_done {
            return 0;
        }
        self.units[unit_idx].status.burst_done = true;
        let (bx, by) = (self.units[unit_idx].x.round() as i32, self.units[unit_idx].y.round() as i32);
        let mut clouded = 0u32;
        for dy in -3..=3 {
            for dx in -3..=3 {
                let (x, y) = (bx + dx, by + dy);
                if !in_bounds(x, y) {
                    continue;
                }
                let dist = ((dx * dx + dy * dy) as f32).sqrt();
                if dist > BLOAT_BURST_RADIUS {
                    continue;
                }
                let idx = tile_idx(x, y);
                if (dx != 0 || dy != 0) && matches!(self.tiles[idx].obstacle, 4 | 10 | 12 | 13) {
                    continue;
                }
                let falloff = (1.0 - dist / (BLOAT_BURST_RADIUS + 0.5)).clamp(0.0, 1.0);
                let amt = (BLOAT_CLOUD_MIN as f32 + (BLOAT_CLOUD_PEAK - BLOAT_CLOUD_MIN) as f32 * falloff).round() as u8;
                let s = (self.tiles[idx].smoke_density() + amt).min(15);
                let c = (self.tiles[idx].choke() + amt).min(15);
                self.tiles[idx].set_smoke_and_choke(s, c);
                clouded += 1;
            }
        }
        ev.push(ShotEvent::BloatBurst { unit: unit_idx, at: (bx, by), tiles_clouded: clouded });
        clouded
    }

    /// Spawns `1` (`fullness >= 1`) or `2` (`fullness >= 3`) living `Side::Wild` Cinders (`alien_kind = 10`)
    /// on or adjacent to a lethally slain land Maul (`tu = CINDER_BIRTH_TU = 38.0`). Draws zero dice and zero `fx`.
    pub(super) fn spawn_cinders_from_maul(&mut self, maul_idx: usize, ev: &mut Vec<ShotEvent>) -> usize {
        if self.underwater || maul_idx >= self.units.len() {
            return 0;
        }
        let fullness = self.units[maul_idx].status.fullness;
        if fullness == 0 {
            return 0;
        }
        let want = if fullness >= 3 { 2usize } else { 1usize };
        let (mx, my) = (self.units[maul_idx].x.round() as i32, self.units[maul_idx].y.round() as i32);
        let look = self.units[maul_idx].look;
        let facing = self.units[maul_idx].facing;
        let hp = 34 + (self.mission.tier as i32) * 4;
        let offsets: [(i32, i32); 25] = [
            (0, 0), (-1, 0), (1, 0), (0, -1), (0, 1),
            (-1, -1), (1, -1), (-1, 1), (1, 1),
            (-2, 0), (2, 0), (0, -2), (0, 2),
            (-2, -1), (-2, 1), (2, -1), (2, 1),
            (-1, -2), (1, -2), (-1, 2), (1, 2),
            (-2, -2), (2, -2), (-2, 2), (2, 2),
        ];
        let mut spawned = 0usize;
        for (dx, dy) in offsets {
            if spawned >= want {
                break;
            }
            let (sx, sy) = (mx + dx, my + dy);
            if !in_bounds(sx, sy) {
                continue;
            }
            let tidx = tile_idx(sx, sy);
            if self.tiles[tidx].obstacle != 0 || self.tiles[tidx].h >= 3 || self.unit_at(sx, sy).is_some() {
                continue;
            }
            self.tiles[tidx].fire = self.tiles[tidx].fire.max(CINDER_TRAIL_FIRE);
            let cinder_idx = self.units.len();
            self.units.push(Unit {
                side: Side::Wild,
                orig_side: Side::Wild,
                x: sx as f32,
                y: sy as f32,
                facing,
                hp,
                max_hp: hp,
                tu: CINDER_BIRTH_TU,
                max_tu: 76.0,
                acc: 62,
                throwing: 62,
                reactions: 58,
                armor: 20,
                armor_class: 6,
                armor_cur: [22, 20, 20, 18, 12],
                morale: 100,
                bravery_mod: 3,
                psi_strength: 80,
                psi_skill: 0,
                stun: 0,
                weapon: 30, // fixed index of "NATURAL WEAPON"
                ammo: 99,
                spare: 0,
                kneeling: false,
                alive: true,
                path: Vec::new(),
                anim_phase: 0.0,
                muzzle: 0.0,
                hit_flash: 0.0,
                death_t: 0.0,
                name: "Cinder".to_string(),
                rank: 0,
                look,
                alien_kind: 10,
                grenades: 0,
                smoke_grenades: 0,
                medkits: 0,
                has_knife: false,
                has_scanner: false,
                wounds: 0,
                soldier_idx: 0,
                kills: 0,
                kills_by_kind: [0; 12],
                times_panicked: 0,
                shot_flash: 0.0,
                moved_this_turn: 0.0,
                reaction_used: false,
                mind_controlled: false,
                overwatch: false,
                status: initial_creature_status(false, 10),
                unit_fear: None,
                fears_fire: false,
                fear_triggered: false,
                worker_lost_id: None,
                unit_species: crate::refugees::Species::Human,
                lash_pardon_mask: 0,
                worker_state: crate::signposts::WorkerUnitState::default(),
                unit_strength: None,
                unit_citations: Vec::new(),
                healed_allies: Vec::new(),
                ranger_free_ow_used: false,
                breached_door_this_turn: false,
                breacher_free_shot_used: false,
                guardian_shot_used: false,
                vis_pos: None,
                vis_facing: None,
                vis_reactions: Vec::new(),
            });
            ev.push(ShotEvent::CinderSpawned { parent: maul_idx, cinder: cinder_idx, at: (sx, sy) });
            spawned += 1;
        }
        spawned
    }

    /// Rule part of a death: the unit is out, its side loses morale. The killer gets the kill and the
    /// morale gain only when it is on the other side (R9: a kill by a stray counts like any kill).
    /// No sound, no picture, no end check.
    pub(super) fn kill_unit(&mut self, victim_idx: usize, killer_idx: Option<usize>, ev: &mut Vec<ShotEvent>) {
        if victim_idx >= self.units.len() || !self.units[victim_idx].alive { return; }
        let victim_side = self.units[victim_idx].side;
        let stunned = self.units[victim_idx].is_stun_knockout();
        let loss = self.unit_death_loss(victim_idx);
        self.units[victim_idx].alive = false;
        self.units[victim_idx].overwatch = false;
        self.units[victim_idx].status.buried = false;
        self.units[victim_idx].path.clear();
        self.units[victim_idx].vis_pos = None;
        self.units[victim_idx].vis_facing = None;
        self.units[victim_idx].vis_reactions.clear();
        // morale: the victim's team loses, the killer's team gains
        self.side_morale_loss(victim_side, victim_idx, loss);
        let mut credited = false;
        if let Some(k) = killer_idx {
            if k < self.units.len() && self.units[k].alive && self.units[k].side != victim_side {
                let lead = self.team_leadership(self.units[k].side);
                self.units[k].morale = (self.units[k].morale + (20 * lead / 100)).min(100);
                self.units[k].kills = self.units[k].kills.saturating_add(1);
                if self.units[victim_idx].is_alien_species() {
                    let ak = self.units[victim_idx].alien_kind;
                    if ak < self.units[k].kills_by_kind.len() {
                        self.units[k].kills_by_kind[ak] = self.units[k].kills_by_kind[ak].saturating_add(1);
                    }
                }
                credited = true;
            }
        }
        ev.push(ShotEvent::Died { unit: victim_idx, killer: killer_idx, stunned, credited });
        if !self.underwater && !stunned && self.units[victim_idx].is_alien_species() {
            match self.units[victim_idx].alien_kind {
                9 if !self.units[victim_idx].status.burst_done => {
                    self.resolve_bloat_burst(victim_idx, ev);
                }
                3 if self.units[victim_idx].status.fullness >= 1 => {
                    self.spawn_cinders_from_maul(victim_idx, ev);
                }
                _ => {}
            }
        }
    }

    /// Settled `Q70` light-steadying tier evaluator:
    /// - `Full` (`0%` loss): surface daylight above `FLASH_SUN_DEG`, active sky flare, or
    ///   burning hand flare within `7` squares (`14.0 m`) with LOS.
    /// - `Half` (`50%` loss): living HEARTH teammate flashlight cone/`<= TILE` spill with LOS,
    ///   OR burning fire tile (`fire > 0`) within `6` squares (`12.0 m`) with LOS when the unit
    ///   does NOT fear fire (`unit_fear != Some(Fear::Fire) && !fears_fire`).
    /// - `None` (`100%` loss): otherwise.
    pub fn evaluate_light_steadying(&self, unit_idx: usize) -> LightSteadying {
        if unit_idx >= self.units.len() || !self.units[unit_idx].alive {
            return LightSteadying::None;
        }
        let u = &self.units[unit_idx];
        let (ux, uy) = (u.x.round() as i32, u.y.round() as i32);
        if !self.underwater {
            let m = sky::Moment::new(2027, self.mission.month as i32 + 1, 15, self.mission.minute_of_day as f32);
            if m.sun_at(self.mission.lat, self.mission.lon).elevation.to_degrees() >= FLASH_SUN_DEG {
                let heavy = weather_heavy(self);
                let (cover, storm) = match self.weather {
                    1 => (1.0, if heavy { 0.8 } else { 0.3 }),
                    2 => (if heavy { 1.0 } else { 0.9 }, if heavy { 0.35 } else { 0.0 }),
                    3 => (if heavy { 0.55 } else { 0.25 }, 0.0),
                    _ => (match self.biome { 2 | 6 => 0.2, _ => 0.0 }, 0.0),
                };
                let snow = snow_amount(self);
                let ga = ground_average(self);
                let gv = vec3(ga.r, ga.g, ga.b).lerp(vec3(0.80, 0.84, 0.88), snow);
                let l0 = gfx::light_at(m, self.mission.lat, self.mission.lon, cover, storm, gv * 0.5);
                let morning = m.solar_minute(self.mission.lon) < 720.0;
                if l0.level() > gfx::clear_level_at(FLASH_SUN_DEG, morning, l0.ground) {
                    return LightSteadying::Full;
                }
            }
            if self.active_sky_flare_turns > 0
                || crate::ordnance_and_cores::is_lit_by_sky_flares(&self.sky_flare_zones, ux, uy)
            {
                return LightSteadying::Full;
            }
            let flare_r2 = HAND_FLARE_STEADY_SQUARES * HAND_FLARE_STEADY_SQUARES;
            for &(fx, fy, turns) in &self.active_hand_flares {
                if turns == 0 || !in_bounds(fx, fy) {
                    continue;
                }
                let dx = fx - ux;
                let dy = fy - uy;
                if dx * dx + dy * dy <= flare_r2 && self.los(fx, fy, ux, uy) {
                    return LightSteadying::Full;
                }
            }
        }

        // Teammate weapon-mounted flashlight cone / close spill on surface missions
        // (excluding Reach mind-controlled aliens, which carry no Hearth rifle lamp).
        if !self.underwater {
            let cone_cos = FLASH_OUTER_DEG.to_radians().cos();
            for (j, other) in self.units.iter().enumerate() {
                if j == unit_idx || !other.alive || other.side != Side::Player || !other.is_hearth_soldier() {
                    continue;
                }
                let (dx, dy) = (u.x - other.x, u.y - other.y);
                let dist_sq = (dx * dx + dy * dy).sqrt();
                let dist_m = dist_sq * TILE;
                if dist_m > FLASH_REACH {
                    continue;
                }
                let (ox, oy) = (other.x.round() as i32, other.y.round() as i32);
                if dist_m <= TILE {
                    if self.los(ox, oy, ux, uy) {
                        return LightSteadying::Half;
                    }
                    continue;
                }
                let fwd = facing_forward(other.facing);
                let cos_ang = (dx * fwd.0 + dy * fwd.1) / dist_sq.max(1e-4);
                if cos_ang >= cone_cos && self.los(ox, oy, ux, uy) {
                    return LightSteadying::Half;
                }
            }
        }

        // Nearby fire light (<= 6 squares = 12 m) with clear sightline, ONLY if unit does not fear fire.
        let unit_fears_fire = u.unit_fear == Some(Fear::Fire) || u.fears_fire;
        if !unit_fears_fire {
            let fire_r2 = FIRE_STEADY_SQUARES * FIRE_STEADY_SQUARES;
            for fy in (uy - FIRE_STEADY_SQUARES).max(0)..=(uy + FIRE_STEADY_SQUARES).min(TH - 1) {
                for fx in (ux - FIRE_STEADY_SQUARES).max(0)..=(ux + FIRE_STEADY_SQUARES).min(TW - 1) {
                    if (fx - ux) * (fx - ux) + (fy - uy) * (fy - uy) <= fire_r2
                        && self.tiles[tile_idx(fx, fy)].fire > 0
                        && self.los(fx, fy, ux, uy)
                    {
                        return LightSteadying::Half;
                    }
                }
            }
        }

        LightSteadying::None
    }

    pub fn unit_in_steadying_light(&self, unit_idx: usize) -> bool {
        matches!(
            self.evaluate_light_steadying(unit_idx),
            LightSteadying::Half | LightSteadying::Full
        )
    }

    /// Advances active hand-flare and sky-flare timers by one player turn.
    pub fn tick_active_flares(&mut self) {
        self.active_sky_flare_turns = self.active_sky_flare_turns.saturating_sub(1);
        crate::ordnance_and_cores::step_sky_flares(&mut self.sky_flare_zones);
        for flare in &mut self.active_hand_flares {
            flare.2 = flare.2.saturating_sub(1);
        }
        self.active_hand_flares.retain(|f| f.2 > 0);
    }

    /// Applies one Wave 35 Combat Stim auto-injector dose to `unit_idx` (zero `Dice` draws).
    pub fn resolve_use_combat_stim(
        &mut self,
        unit_idx: usize,
        doses_used_this_battle: u8,
    ) -> Result<crate::refugee_upkeep_and_stims::CombatStimOutcome, &'static str> {
        let Some(u) = self.units.get_mut(unit_idx) else {
            return Err("invalid unit index");
        };
        if !u.alive {
            return Err("operative is not conscious");
        }
        let (new_tu, new_stun, new_morale, new_doses) =
            crate::refugee_upkeep_and_stims::apply_combat_stim(
                u.tu,
                u.max_tu,
                u.stun,
                u.morale,
                doses_used_this_battle,
            )?;
        u.tu = new_tu;
        u.stun = new_stun;
        u.morale = new_morale;
        u.status.stim_doses_used = new_doses;
        Ok(crate::refugee_upkeep_and_stims::CombatStimOutcome {
            new_tu,
            new_stun,
            new_morale,
            doses_used: new_doses,
            toxicity_applied: doses_used_this_battle >= 2,
        })
    }

    /// Settled `Q70` surface fear-of-the-dark turn-start morale loss (zero dice draws).
    pub(super) fn apply_fear_turn_hook(
        &mut self,
        unit_idx: usize,
        steadying: LightSteadying,
    ) -> Option<TurnEvent> {
        if self.underwater {
            return None;
        }
        if !self.units.get(unit_idx)?.alive {
            return None;
        }
        if self.units[unit_idx].unit_fear == Some(Fear::Glow) {
            let uxy = (
                self.units[unit_idx].x.round() as i32,
                self.units[unit_idx].y.round() as i32,
            );
            let melting: Vec<(i32, i32)> = self
                .units
                .iter()
                .filter(|m| m.alive && m.status.melt > 0)
                .map(|m| (m.x.round() as i32, m.y.round() as i32))
                .collect();
            let pools = self.glow_pools.clone();
            if crate::machines_and_footprints::fear_of_glow_triggered(
                uxy,
                &pools,
                &melting,
                |x0, y0, x1, y1| self.los(x0, y0, x1, y1),
            ) {
                let u = &mut self.units[unit_idx];
                let before = u.morale;
                let loss = crate::machines_and_footprints::FEAR_GLOW_MORALE_LOSS;
                let after = (before - loss).max(0);
                u.morale = after;
                u.fear_triggered = true;
                return Some(TurnEvent::FearMoraleLoss {
                    unit: unit_idx,
                    fear: Fear::Glow,
                    loss,
                    before,
                    after,
                });
            }
            return None;
        }
        let u = self.units.get_mut(unit_idx)?;
        if u.unit_fear != Some(Fear::Dark) {
            return None;
        }
        let loss = fear_of_dark_morale_loss(FEAR_DARK_MORALE_LOSS, steadying);
        if loss <= 0 {
            return None;
        }
        let before = u.morale;
        let after = (before - loss).max(0);
        u.morale = after;
        u.fear_triggered = true;
        Some(TurnEvent::FearMoraleLoss {
            unit: unit_idx,
            fear: Fear::Dark,
            loss,
            before,
            after,
        })
    }

    /// Package 3f (`Wave 31`): +6 morale steady bonus when within 3 Chebyshev squares of a bonded living squadmate.
    pub(super) fn apply_bond_turn_hook(&mut self, unit_idx: usize) {
        if self.bond_table.scores.is_empty() || unit_idx >= self.units.len() {
            return;
        }
        if !self.units[unit_idx].alive || self.units[unit_idx].side != Side::Player {
            return;
        }
        let my_id = self.units[unit_idx].soldier_idx;
        let (mx, my) = (
            self.units[unit_idx].x.round() as i32,
            self.units[unit_idx].y.round() as i32,
        );
        let mut bonus = 0i32;
        for (j, other) in self.units.iter().enumerate() {
            if j == unit_idx || !other.alive || other.side != Side::Player {
                continue;
            }
            let d = (other.x.round() as i32 - mx)
                .abs()
                .max((other.y.round() as i32 - my).abs());
            let b = self.bond_table.morale_steady_bonus(my_id, other.soldier_idx, d);
            if b > bonus {
                bonus = b;
            }
        }
        if bonus > 0 {
            self.units[unit_idx].morale = (self.units[unit_idx].morale + bonus).min(100);
        }
    }

    /// True for open playable squares inside the Heron/Gannet transport bay and rear deployment ramp (`x: 2..=8, y: 11..=14`).
    pub fn is_in_evac_zone(&self, x: i32, y: i32) -> bool {
        (2..=8).contains(&x)
            && (11..=14).contains(&y)
            && in_bounds(x, y)
            && self.tiles[tile_idx(x, y)].obstacle == 0
    }

    /// Maximum grenade / canister throw distance in squares (`12.0` on Earth/sea at `gravity == 1.0`,
    /// scaling up to `22.0` in lunar low gravity).
    pub fn max_throw_range(&self) -> f32 {
        let g = self.mission.gravity;
        if (g - 1.0).abs() < 1e-4 {
            12.0
        } else {
            (12.0 / g.max(0.1).sqrt()).min(22.0)
        }
    }

    /// Package 1c pure window-free turn-start status & species behaviour hook:
    /// - `melt > 0` wears `1` point per melt stack off `armor_cur[0..4]` and decrements `melt`.
    /// - `dazed > 0` halves `tu` and decrements `dazed`.
    /// - Dispatches `(self.underwater, alien_kind)` for `is_alien_roster()` units (draws zero dice).
    pub(super) fn apply_creature_turn_hook(&mut self, unit_idx: usize) {
        if unit_idx >= self.units.len() || !self.units[unit_idx].alive {
            return;
        }
        let melt = self.units[unit_idx].status.melt;
        if melt > 0 {
            let wear = melt as i32;
            for slot in &mut self.units[unit_idx].armor_cur[0..4] {
                *slot = (*slot - wear).max(0);
            }
            self.units[unit_idx].status.melt = melt.saturating_sub(1);
        }
        let dazed = self.units[unit_idx].status.dazed;
        if dazed > 0 {
            self.units[unit_idx].tu = (self.units[unit_idx].tu * 0.5).floor();
            self.units[unit_idx].overwatch = false;
            self.units[unit_idx].status.dazed = dazed.saturating_sub(1);
            self.units[unit_idx].status.dazed_turn = true;
        } else {
            self.units[unit_idx].status.dazed_turn = false;
        }
        if self.units[unit_idx].is_alien_roster() {
            match (self.underwater, self.units[unit_idx].alien_kind) {
                (false, 0) => {}  // Tender
                (false, 1) => {}  // Kite
                (false, 2) => {}  // Lash
                (false, 3) => {}  // Maul
                (false, 4) => {}  // Regent
                (false, 5) => {}  // Brooder
                (false, 6) => {}  // Lathe
                (false, 7) => {}  // Gorger
                (false, 8) => {}  // Reserved (former Trestle)
                (false, 9) => {}  // Bloat
                (false, 10) => {} // Cinder
                _ => {}
            }
        }
    }

    /// Pure tile-only fire-to-smoke decay and independent smoke + choking-cloud diffusion
    /// (once per round at Player turn start; ordinary fire/grenade smoke keeps `choke == 0`).
    pub(super) fn tick_fire_and_smoke_tiles(&mut self) {
        for y in 0..TH {
            for x in 0..TW {
                let idx = tile_idx(x, y);
                if self.tiles[idx].fire > 0 {
                    let s = (self.tiles[idx].smoke_density() + 3).min(15);
                    self.tiles[idx].set_smoke_density(s);
                    self.tiles[idx].fire = self.tiles[idx].fire.saturating_sub(1);
                }
            }
        }
        let mut next_smoke = [0u8; (TW * TH) as usize];
        let mut next_choke = [0u8; (TW * TH) as usize];
        for y in 0..TH {
            for x in 0..TW {
                let idx = tile_idx(x, y);
                let s = self.tiles[idx].smoke_density();
                if s > 0 {
                    let decayed = s.saturating_sub(1);
                    next_smoke[idx] = next_smoke[idx].max(decayed);
                    if s > 3 {
                        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let (nx, ny) = (x + dx, y + dy);
                            if in_bounds(nx, ny) {
                                let nidx = tile_idx(nx, ny);
                                if self.tiles[nidx].obstacle != 4 {
                                    next_smoke[nidx] = (next_smoke[nidx] + 1).min(15);
                                }
                            }
                        }
                    }
                }
                let c = self.tiles[idx].choke();
                if c > 0 {
                    let decayed = c.saturating_sub(1);
                    next_choke[idx] = next_choke[idx].max(decayed);
                    if c > 3 {
                        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let (nx, ny) = (x + dx, y + dy);
                            if in_bounds(nx, ny) {
                                let nidx = tile_idx(nx, ny);
                                if self.tiles[nidx].obstacle != 4 {
                                    next_choke[nidx] = (next_choke[nidx] + 1).min(15);
                                }
                            }
                        }
                    }
                }
            }
        }
        for i in 0..(TW * TH) as usize {
            self.tiles[i].set_smoke_and_choke(next_smoke[i], next_choke[i]);
        }
        crate::machines_and_footprints::tick_glow_pools(&mut self.glow_pools);
    }

    /// Pure window-free turn-start resolution for `side`:
    /// 1. Expired Reach mind control restores `u.side = u.orig_side` (`Player`, `Alien`, or `Wild`).
    /// 2. Wound bleed (`1` HP per wound; `hp <= 0` kills via `kill_unit`).
    /// 3. Deduplicated fire tile burn (skipping molten Maul/Cinder species) and Bloat choking stun.
    /// 4. `+15` morale recovery (clamped to `100`).
    /// 5. Package 1c/4 creature/status hook, Package 3b fear hook, & Package 3f bond hook.
    /// 6. Panic check (`morale < 50`, `"panic hold"` odds `morale * 2`).
    #[allow(clippy::needless_range_loop)]
    pub fn resolve_turn_start(&mut self, side: Side) -> Vec<TurnEvent> {
        let mut events = Vec::new();
        self.withdraw_armed = false;
        match side {
            Side::Player => {
                self.turn += 1;
                self.phase = Phase::Player;
            }
            Side::Alien => {
                self.phase = Phase::Alien;
                self.alien_timer = 0.0;
                self.alien_step = 0;
            }
            Side::Wild | Side::Civilian => {
                self.phase = Phase::Alien;
                self.alien_timer = 0.0;
            }
        }
        let initial_len = self.units.len();
        for i in 0..initial_len {
            if self.units[i].mind_controlled && self.units[i].orig_side == side {
                self.units[i].side = self.units[i].orig_side;
                self.units[i].mind_controlled = false;
                self.units[i].overwatch = false;
                if self.units[i].alive {
                    self.units[i].morale = (self.units[i].morale - 30).max(0);
                    events.push(TurnEvent::MindControlEnded { unit: i, morale_left: self.units[i].morale });
                }
            }
        }
        if side == Side::Alien {
            for u in &mut self.units {
                if u.side != Side::Alien || u.is_hearth_soldier() {
                    u.status.marked_by_kite = false;
                }
            }
        }

        // Refill TU and clear own-side overwatch for living units of `side` (opposing side keeps
        // its overwatch state and remaining TU for reaction fire).
        for i in 0..initial_len {
            if self.units[i].alive && self.units[i].side == side {
                self.units[i].tu = self.units[i].max_tu;
                self.units[i].moved_this_turn = 0.0;
                self.units[i].overwatch = false;
                self.units[i].reaction_used = false;
                self.units[i].ranger_free_ow_used = false;
                self.units[i].breached_door_this_turn = false;
                self.units[i].breacher_free_shot_used = false;
                self.units[i].guardian_shot_used = false;
                if self.units[i]
                    .worker_state
                    .clinging_to_unit
                    .is_some_and(|t| !self.units.get(t).is_some_and(|u| u.alive))
                {
                    self.units[i].worker_state.clinging_to_unit = None;
                }
            }
        }

        // 1. Wound bleed (deterministic unit index order).
        for i in 0..initial_len {
            if !self.units[i].alive || self.units[i].side != side {
                continue;
            }
            let wounds = self.units[i].wounds;
            if wounds > 0 {
                self.units[i].hp -= wounds;
                let hp_left = self.units[i].hp;
                events.push(TurnEvent::WoundBled { unit: i, wounds, damage: wounds, hp_left });
                if hp_left <= 0 {
                    let mut shot_ev = Vec::new();
                    self.kill_unit(i, None, &mut shot_ev);
                    events.push(TurnEvent::Died { unit: i });
                }
            }
        }

        // 2. Deduplicated fire tile burn (skipping buried units & molten Maul/Cinder species).
        for i in 0..initial_len {
            if !self.units[i].alive || self.units[i].side != side || self.units[i].status.buried {
                continue;
            }
            let molten_immune = !self.underwater
                && self.units[i].is_alien_species()
                && matches!(self.units[i].alien_kind, 3 | 10);
            if molten_immune {
                continue;
            }
            let (ux, uy) = (self.units[i].x.round() as i32, self.units[i].y.round() as i32);
            if in_bounds(ux, uy) {
                let occ = self.occupied_squares_of(i);
                let fire = crate::machines_and_footprints::hottest_fire_under_unit(&occ, |fx, fy| {
                    if in_bounds(fx, fy) {
                        self.tiles[tile_idx(fx, fy)].fire
                    } else {
                        0
                    }
                });
                if fire > 0 {
                    let burn = (fire as i32 / 2).max(2);
                    let dmg = (burn - self.units[i].armor_cur[4] / 3).max(1);
                    self.units[i].hp -= dmg;
                    self.units[i].morale = (self.units[i].morale - 8).max(0);
                    let hp_left = self.units[i].hp;
                    events.push(TurnEvent::FireBurned { unit: i, at: (ux, uy), damage: dmg, hp_left });
                    if hp_left <= 0 {
                        let mut shot_ev = Vec::new();
                        self.kill_unit(i, None, &mut shot_ev);
                        events.push(TurnEvent::Died { unit: i });
                    }
                }
            }
        }

        // 2b. Bloat choking-cloud non-lethal stun (`choke > 0`; ordinary smoke keeps `choke == 0`).
        for i in 0..initial_len {
            if !self.units[i].alive || self.units[i].side != side || self.units[i].status.buried {
                continue;
            }
            let (ux, uy) = (self.units[i].x.round() as i32, self.units[i].y.round() as i32);
            if in_bounds(ux, uy) {
                let choke = self.tiles[tile_idx(ux, uy)].choke();
                if choke > 0 {
                    let stun_added = CHOKE_STUN_PER_TURN + (choke as i32 / 5);
                    self.units[i].stun += stun_added;
                    let stun_total = self.units[i].stun;
                    let knocked_out = self.units[i].is_stun_knockout();
                    events.push(TurnEvent::Choked {
                        unit: i,
                        at: (ux, uy),
                        stun_added,
                        stun_total,
                        knocked_out,
                    });
                    if knocked_out {
                        let mut shot_ev = Vec::new();
                        self.kill_unit(i, None, &mut shot_ev);
                    }
                }
            }
        }

        if side == Side::Player {
            for h in &mut self.husk_nodes {
                if !h.neutralised && !h.burst && in_bounds(h.x, h.y) && self.tiles[tile_idx(h.x, h.y)].fire > 0 {
                    let _ = crate::husks_and_civilians::neutralise_husk_with_spray_or_fire(h);
                }
            }
            self.tick_fire_and_smoke_tiles();
        }

        // 3. +15 morale recovery (clamped to 100).
        for i in 0..initial_len {
            if !self.units[i].alive || self.units[i].side != side {
                continue;
            }
            let before = self.units[i].morale;
            let after = (before + 15).min(100);
            self.units[i].morale = after;
            events.push(TurnEvent::MoraleRecovered { unit: i, before, after });
        }

        // 4. Package 1c creature/status hook, Package 3b fear hook (Q70 tiered light steadying), & Package 3f bond hook.
        for i in 0..initial_len {
            if !self.units[i].alive || self.units[i].side != side {
                continue;
            }
            self.apply_creature_turn_hook(i);
            let steadying = self.evaluate_light_steadying(i);
            if let Some(fev) = self.apply_fear_turn_hook(i, steadying) {
                events.push(fev);
            }
            self.apply_bond_turn_hook(i);
        }
        if side == Side::Player {
            self.tick_active_flares();
            self.footprints.fade_tracks(4);
            if self.split_vote_armed {
                if let Some(ri) = (0..self.units.len()).find(|&idx| {
                    self.units[idx].alive
                        && self.units[idx].side == Side::Alien
                        && !self.underwater
                        && self.units[idx].alien_kind == 4
                }) {
                    self.split_vote_armed = false;
                    self.units[ri].hp = 0;
                    let mut sev = Vec::new();
                    self.kill_unit(ri, None, &mut sev);
                    self.log(
                        "THE SPLIT VOTE: A REGENT HESITATES AND IS RECYCLED BEFORE YOUR EYES.",
                        AMBER,
                    );
                }
            }
            if self.mission.final_mission && !self.underwater {
                let active_pylons = self.tiles.iter().filter(|t| t.obstacle == 13).count();
                let sq: Vec<(i32, i32, crate::refugees::Species, bool)> = self
                    .units
                    .iter()
                    .filter(|u| u.side == Side::Player)
                    .map(|u| (u.x.round() as i32, u.y.round() as i32, u.unit_species, u.alive))
                    .collect();
                let (next_turns, won) = crate::moon::check_lunar_vote_completion(
                    &sq,
                    active_pylons,
                    self.lunar_turns_at_core,
                );
                self.lunar_turns_at_core = next_turns;
                if won {
                    self.phase = Phase::Victory;
                    self.end_timer = 0.0;
                    self.log("THE TENDERS MERGE AT THE CORE. THE REGISTRAR IS OVERRULED.", AMBER);
                }
            }
        }

        // 5. Panic check (`morale < 50`).
        for i in 0..initial_len {
            if !self.units[i].alive || self.units[i].side != side {
                continue;
            }
            if let Some(pev) = self.resolve_unit_panic(i) {
                events.push(pev);
            }
        }

        self.compute_visibility();
        events
    }

    /// Plays UI logs, floating damage text, and death audio for `TurnEvent`s.
    pub(super) fn play_turn_events(&mut self, g: &mut Game, events: &[TurnEvent]) {
        let mut any_died = false;
        for e in events {
            match *e {
                TurnEvent::MindControlEnded { unit, .. } => {
                    let name = self.units[unit].name.clone();
                    self.log(format!("{} IS THEIR OWN AGAIN.", name), ui::RED);
                }
                TurnEvent::WoundBled { unit, damage, .. } => {
                    let (ux, uy) = self.units[unit].draw_xy();
                    let h = tile_at(self, ux.round() as i32, uy.round() as i32).h;
                    let p = world_pos(ux, uy, h) + vec3(0.0, 1.35, 0.0);
                    self.effects.push(Effect::Text { p, text: format!("BLEED -{}", damage), color: ui::RED, t: 0.0, life: 0.8 });
                }
                TurnEvent::FireBurned { unit, at, damage, .. } => {
                    let (ux, uy) = self.units[unit].draw_xy();
                    let p = world_pos(ux, uy, tile_at(self, at.0, at.1).h) + vec3(0.0, 1.2, 0.0);
                    self.effects.push(Effect::Text { p, text: format!("BURN -{}", damage), color: Color::new(1.0, 0.45, 0.1, 1.0), t: 0.0, life: 0.8 });
                }
                TurnEvent::Choked { unit, at, stun_added, knocked_out, .. } => {
                    let (ux, uy) = self.units[unit].draw_xy();
                    let p = world_pos(ux, uy, tile_at(self, at.0, at.1).h) + vec3(0.0, 1.28, 0.0);
                    self.effects.push(Effect::Text {
                        p,
                        text: format!("CHOKE +{}", stun_added),
                        color: Color::new(0.76, 0.86, 0.25, 1.0),
                        t: 0.0,
                        life: 0.85,
                    });
                    if knocked_out {
                        any_died = true;
                        self.play_shot(g, &[ShotEvent::Died { unit, killer: None, stunned: true, credited: false }]);
                    }
                }
                TurnEvent::MoraleRecovered { .. } => {}
                TurnEvent::Died { unit } => {
                    any_died = true;
                    self.play_shot(g, &[ShotEvent::Died { unit, killer: None, stunned: false, credited: false }]);
                }
                TurnEvent::FearMoraleLoss { unit, loss, .. } => {
                    let name = self.units[unit].name.clone();
                    self.log(format!("{name} SHUDDERS IN THE DARK (-{loss} MORALE)."), AMBER);
                }
                TurnEvent::Panicked { unit, kind } => {
                    let name = self.units[unit].name.clone();
                    match kind {
                        PanicKind::Freeze => self.log(format!("{} FREEZES.", name), ui::RED),
                        PanicKind::Flee => self.log(format!("{} PANICS AND LOSES THE TURN.", name), ui::RED),
                        PanicKind::Berserk => self.log(format!("{} GOES BERSERK!", name), ui::RED),
                    }
                }
            }
        }
        if any_died {
            self.check_end();
        }
    }

    pub(super) fn start_player_turn(&mut self, g: &mut Game) {
        self.flush_move_visuals(g);
        let events = self.resolve_turn_start(Side::Player);
        self.log(format!("TURN {} // HEARTH MOVES.", self.turn), CYAN);
        self.play_turn_events(g, &events);
        self.refresh_move_tiles();
    }

    pub(super) fn start_alien_turn(&mut self, g: &mut Game) {
        self.flush_move_visuals(g);
        let events = self.resolve_turn_start(Side::Alien);
        self.play_turn_events(g, &events);
        self.log("ALIEN TURN. HOLD THE LINE.", ui::RED);
    }

    pub(super) fn refresh_move_tiles(&mut self) {
        self.move_tiles.clear();
        if self.phase != Phase::Player { return; }
        if let Some(u) = self.units.get(self.selected) {
            if u.alive && u.side == Side::Player && u.path.is_empty() {
                let start = (u.x.round() as i32, u.y.round() as i32);
                self.move_tiles = self.reachable(start, u.tu);
            }
        }
    }

}

mod actions;
mod scene;
mod lighting;
mod hud;

pub use actions::{force_end_turn, start, start_selftest, update};
pub(crate) use actions::alien_def;
pub use hud::draw;
pub(crate) use lighting::{battle_season, battle_weather_heavy, battle_wind_dir, tile_ground_color};
use actions::*;
use scene::*;
use lighting::*;

#[cfg(test)]
mod odds_tests;
