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

// ---- Strengths and earned traits (owner's tables, `LORE.md`, eleventh session) ----
/// STEADY has no number: wounds and lost health never lower aim (`hit_chance`).
/// RECKLESS: aim while under fire (`Unit::under_fire`).
pub const RECKLESS_UNDER_FIRE_AIM: i32 = -15; // to settle (bench)
/// SUPERSTITIOUS: aim for each mission with the same weapon, and the most it can reach.
pub const SUPERSTITIOUS_AIM_PER_MISSION: i32 = 1; // to settle (bench)
pub const SUPERSTITIOUS_AIM_MAX: i32 = 10; // to settle (bench)
/// LONER: aim with no squadmate within `LONER_ALONE_RADIUS` squares.
pub const LONER_ALONE_AIM: i32 = 10; // to settle (bench)
pub const LONER_ALONE_RADIUS: f32 = 4.0; // to settle (bench)
/// LONER: aim with `LONER_CROWD_SIZE` or more squadmates within `LONER_CROWD_RADIUS` squares.
pub const LONER_CROWD_AIM: i32 = -5; // to settle (bench)
pub const LONER_CROWD_RADIUS: f32 = 2.0; // to settle (bench)
pub const LONER_CROWD_SIZE: usize = 2; // to settle (bench)
/// LONE SURVIVOR: aim, always.
pub const LONE_SURVIVOR_AIM: i32 = 5; // to settle (bench)
/// DEADEYE: aim on aimed shots.
pub const DEADEYE_AIM: i32 = 5; // to settle (bench)
/// BREACH VETERAN: aim at targets within `BREACH_VETERAN_RADIUS` squares.
pub const BREACH_VETERAN_AIM: i32 = 10; // to settle (bench)
pub const BREACH_VETERAN_RADIUS: f32 = 3.0; // to settle (bench)
/// Panic is tested below this morale: everyone, BRAVE, and SHELL-SHOCKED (`Unit::panic_below`).
pub const PANIC_BELOW: i32 = 50; // to settle (bench)
pub const BRAVE_PANIC_BELOW: i32 = 35; // to settle (bench)
pub const SHELL_SHOCKED_PANIC_BELOW: i32 = 65; // to settle (bench)
/// SHELL-SHOCKED wears off after this many missions in a row without a panic.
pub const SHELL_SHOCKED_CALM_MISSIONS: u32 = 5; // to settle (bench)
/// IRON NERVE: added to the odds to hold when panic is tested.
pub const IRON_NERVE_HOLD: i32 = 15; // to settle (bench)
/// Morale everyone gets back at the start of their turn, and what is left of it with a COLD
/// squadmate within `COLD_RADIUS` squares.
pub const MORALE_RECOVERY: i32 = 15; // to settle (bench)
pub const COLD_SQUAD_RECOVERY: i32 = 10; // to settle (bench)
pub const COLD_RADIUS: f32 = 3.0; // to settle (bench)
/// COLD and EMPATH: defence against Reach.
pub const COLD_REACH_DEFENCE: i32 = 20; // to settle (bench)
pub const EMPATH_REACH_DEFENCE: i32 = -20; // to settle (bench)
/// EMPATH: morale lost for each civilian death in sight.
pub const EMPATH_CIVILIAN_LOSS: i32 = 15; // to settle (bench)
/// SUPERSTITIOUS: the morale loss is multiplied when a squadmate dies within this many squares.
pub const SUPERSTITIOUS_DEATH_FACTOR: i32 = 2; // to settle (bench)
pub const SUPERSTITIOUS_DEATH_RADIUS: f32 = 4.0; // to settle (bench)
/// RECKLESS: extra time units, in percent of the full amount, with an enemy in sight at turn start.
pub const RECKLESS_TU_PERCENT: f32 = 15.0; // to settle (bench)
/// PROTECTIVE: aim of the return snap shot.
pub const PROTECTIVE_RETURN_AIM: i32 = 15; // to settle (bench)
/// FIELD SURGEON: hit points a trauma kit gives back in these hands (others: `KIT_HEAL`).
pub const FIELD_SURGEON_HEAL: i32 = 18; // to settle (bench)
/// APEX HUNTER: damage in percent against these land creature kinds (Maul, taker, builder, Gorger).
pub const APEX_HUNTER_DAMAGE_PERCENT: i32 = 115; // to settle (bench)
pub const APEX_HUNTER_KINDS: [usize; 4] = [3, 5, 6, 7];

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
}

/// Maps `(underwater, alien_kind)` to the fixed-order species corpse/wreck item name (`50..=60` land, `50..=58` sea).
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
    /// This soldier's place in `Game.soldiers`. `None` for every unit that is not a Hearth soldier.
    pub soldier_idx: Option<usize>,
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
    /// The soldier's hidden strength and fear, copied from their file when the battle is built.
    /// `None` for every unit that is not a Hearth soldier.
    pub strength: Option<Strength>,
    pub fear: Option<Fear>,
    /// Whether the player knows them yet. Set by `Battle::reveal_strength` / `reveal_fear` and
    /// written back to the soldier's file by `resolve_post_battle_outcome`.
    pub strength_seen: bool,
    pub fear_seen: bool,
    /// Earned career traits. Never hidden; empty for every unit that is not a Hearth soldier.
    pub earned: Vec<EarnedTrait>,
    /// Unit index of the last other soldier who treated this one with a trauma kit, this battle.
    pub healed_by: Option<usize>,
    /// An enemy shot was aimed at this unit since its own latest turn began, hit or miss.
    pub shot_at: bool,
    /// The same, for the time between its turn before that and its latest one. See `under_fire`.
    pub shot_at_before: bool,
    /// The soldier's weapon on their last mission, and how many missions in a row they carried it.
    pub trusted_weapon: usize,
    pub trusted_missions: u32,
    /// PROTECTIVE: the return snap shot of this half of the turn is used up.
    pub returned_fire: bool,
    /// PROTECTIVE: true only while that shot is being resolved (`PROTECTIVE_RETURN_AIM`).
    pub returning_fire: bool,
    /// PROTECTIVE: squadmates who went down in sight since this unit's last turn began.
    pub fallen_in_sight: Vec<usize>,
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
    /// True when an enemy shot was aimed at this unit since its own last turn began, hit or miss.
    /// During its own turn that reaches back to the start of its turn before.
    pub fn under_fire(&self) -> bool {
        self.shot_at || self.shot_at_before
    }
    pub fn has_strength(&self, s: Strength) -> bool {
        self.strength == Some(s)
    }
    pub fn has_earned(&self, t: EarnedTrait) -> bool {
        self.earned.contains(&t)
    }
    /// Panic is tested while morale is below this. A BRAVE soldier who is also SHELL-SHOCKED is tested
    /// like anyone else: which of the two rules wins is to settle with the owner.
    pub fn panic_below(&self) -> i32 {
        match (self.has_strength(Strength::Brave), self.has_earned(EarnedTrait::ShellShocked)) {
            (true, false) => BRAVE_PANIC_BELOW,
            (false, true) => SHELL_SHOCKED_PANIC_BELOW,
            _ => PANIC_BELOW,
        }
    }
    /// True when non-lethal stun damage has knocked this unit unconscious (`hp > 0 && stun >= max_hp`).
    pub fn is_stun_knockout(&self) -> bool {
        self.hp > 0 && self.stun >= self.max_hp
    }
    /// True when this unit is a deployed Joint Task Force HEARTH soldier (`orig_side == Side::Player`).
    /// Only Hearth soldiers map back to `Game.soldiers`, at `self.soldier_idx`.
    pub fn is_hearth_soldier(&self) -> bool {
        self.orig_side == Side::Player && self.soldier_idx.is_some()
    }
    /// True when this unit is a civilian bystander (`orig_side == Side::Civilian`).
    pub fn is_civilian(&self) -> bool {
        self.orig_side == Side::Civilian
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
    /// Copied from the mission when the battle is made. `check_end` reads it.
    pub goal: MissionGoal,
    pub underwater: bool,
    pub biome: u8,
    pub weather: u8,
    pub weather_desc: String,
    pub sun_dir: Vec3,
    pub sun_col: Color,
    pub ambient: f32,
    pub fog_col: Color,
    pub time: f32,
    /// Playback only: seconds since the last enemy step was shown. No rule reads it.
    pub alien_timer: f32,
    pub alien_step: usize,
    pub end_timer: f32,
    pub shots_fired: u32,
    pub hits: u32,
    pub reaction_shots: u32,
    /// Traits revealed by the rules and not yet reported (`note_strength` adds, `take_notices` empties).
    /// Turn starts and enemy steps hand theirs over with their own events; the rest wait here until no
    /// one is shown walking (`play_notices`).
    pub notices: Vec<TurnEvent>,
    /// The resolved enemy turn still being shown, or `None`. While it is `Some`, `units` and `tiles`
    /// hold what the player has seen so far, not the final result (see `AiPlayback`).
    pub pending_ai: Option<Box<actions::AiPlayback>>,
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
    /// Two-press guard for the trauma kit (`H`): armed, a click on a soldier beside the selected one treats them.
    pub kit_armed: bool,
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
        0 | 1 | 10 => if season == 0 && b.mission.lat.abs() > 45.0 { 0.55 } else { 0.0 },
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

    let is_afternoon = hour >= 13 && hour < 18;
    let is_night = hour >= 21 || hour < 5;
    let is_morning = hour >= 5 && hour < 11;
    let is_twilight = hour >= 18 && hour < 21;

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
    /// Trauma kit: the patient is not a living, conscious friend on or beside the medic's square.
    NoPatient,
    /// Ordered outside the player's turn.
    NotYourTurn,
}

/// What one trauma kit did (`Battle::resolve_heal`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HealEvent {
    pub medic: usize,
    pub patient: usize,
    pub hp_gained: i32,
    pub wound_closed: bool,
}

/// Trauma kit: time units to use it, hit points it gives back, wounds it closes.
pub const KIT_TU: f32 = 10.0;
pub const KIT_HEAL: i32 = 12;
pub const KIT_WOUNDS: i32 = 1;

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
    /// A unit with `morale < 50` failed its `"panic hold"` roll (`hold_odds = morale * 2`).
    Panicked { unit: usize, kind: PanicKind },
    /// A PROTECTIVE soldier failed their `"protective hold"` roll and ran to a fallen squadmate.
    RanToFallen { unit: usize, fallen: usize, start_xy: (f32, f32), moves: Vec<MoveEvent> },
    /// A soldier's hidden strength showed itself for the first time (`Battle::reveal_strength`).
    StrengthRevealed { unit: usize, strength: Strength },
    /// A soldier's hidden fear showed itself for the first time (`Battle::reveal_fear`).
    FearRevealed { unit: usize, fear: Fear },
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
                let spawn_safe = x < 9 || x > TW - 9;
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
            if in_bounds(x, y) && (x as i32) > 8 && (x as i32) < TW - 8 {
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
            effects: Vec::new(), log: Vec::new(), mission: spec.clone(), goal: spec.goal, underwater: spec.underwater,
            biome: spec.biome, weather, weather_desc, sun_dir, sun_col, ambient, fog_col, time: 0.0, alien_timer: 0.0, alien_step: 0, end_timer: 0.0,
            shots_fired: 0, hits: 0, reaction_shots: 0, notices: Vec::new(), pending_ai: None, lmb_press: -10.0, rmb_press: -10.0, input_armed: false, hud_health: false, hud_ammo: false, hud_objective: false,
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
            kit_armed: false,
        };
        // soldiers
        let mut k = 0;
        for (ci, s) in soldiers.iter().enumerate() {
            if !s.assigned || s.dead || s.wounded_days > 0 { continue; }
            if k >= ps.len() { break; }
            let (x, y) = ps[k];
            let mut weapon = s.weapon;
            let mut armor = s.armor;
            if spec.underwater {
                if data.weapons[weapon].env == Env::Surface {
                    weapon = weapon_idx("DIVE RIFLE");
                }
                if !ARMORS[armor as usize].underwater { armor = 3; }
            } else {
                // Dive gear is not worn on land.
                if data.weapons[weapon].env == Env::Underwater {
                    weapon = weapon_idx("SERVICE RIFLE");
                }
                if ARMORS[armor as usize].underwater { armor = 0; }
            }
            let mut u = Unit {
                side: Side::Player, orig_side: Side::Player, x: x as f32, y: y as f32, facing: 0.0,
                hp: s.hp.max(1), max_hp: s.stats.health, tu: s.stats.tu as f32, max_tu: s.stats.tu as f32,
                acc: s.stats.firing, throwing: s.stats.throwing, reactions: s.stats.reactions, armor,
                armor_class: ARMORS[armor as usize % ARMORS.len()].armor_class,
                armor_cur: soldier_armor_cur(armor),
                morale: starting_battle_morale(s.unfed_days),
                bravery_mod: (11 - s.stats.bravery / 10).clamp(1, 10),
                psi_strength: s.stats.psi_strength,
                psi_skill: s.stats.psi_skill,
                stun: 0,
                weapon, ammo: if s.ammo <= 0 { data.clip_size(&data.weapons[weapon]) } else { s.ammo },
                spare: s.spare, kneeling: false, alive: true, path: Vec::new(), anim_phase: b.fx.unit() * 6.28,
                muzzle: 0.0, hit_flash: 0.0, death_t: 0.0, name: s.name.clone(), rank: s.rank, look: s.look,
                alien_kind: 0, grenades: s.grenades, smoke_grenades: s.smoke_grenades, medkits: s.medkits, has_knife: s.has_knife,
                has_scanner: data.item(if spec.underwater { 1 } else { 0 }, 25).name != "RESERVED",
                wounds: s.wounds,
                soldier_idx: Some(ci), kills: 0, kills_by_kind: [0; 12], times_panicked: 0, shot_flash: 0.0, moved_this_turn: 0.0, reaction_used: false,
                mind_controlled: false, overwatch: false, status: CreatureStatus::default(),
                strength: Some(s.history.strength), fear: Some(s.history.fear),
                strength_seen: s.history.strength_seen, fear_seen: s.history.fear_seen, earned: s.history.earned_traits.clone(),
                healed_by: None, shot_at: false, shot_at_before: false, returned_fire: false, returning_fire: false, fallen_in_sight: Vec::new(),
                trusted_weapon: s.history.weapon_carried, trusted_missions: s.history.missions_with_weapon,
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
                grenades: 0, smoke_grenades: 0, medkits: 0, has_knife: false, has_scanner: false, wounds: 0, soldier_idx: None, kills: 0, kills_by_kind: [0; 12], times_panicked: 0, shot_flash: 0.0, moved_this_turn: 0.0, reaction_used: false,
                mind_controlled: false, overwatch: false, status: initial_creature_status(b.underwater, *kind as usize),
                strength: None, fear: None, strength_seen: false, fear_seen: false, earned: Vec::new(),
                healed_by: None, shot_at: false, shot_at_before: false, returned_fire: false, returning_fire: false, fallen_in_sight: Vec::new(), trusted_weapon: 0, trusted_missions: 0,
                vis_pos: None, vis_facing: None, vis_reactions: Vec::new(),
            };
            u.armor = ak.armor.min(255) as u8;
            b.units.push(u);
        }
        b.compute_visibility();
        b.log(format!("DEPLOYED: {}", spec.name), CYAN);
        b.log(if spec.underwater { "DIVE GEAR ON. SURFACE WEAPONS STAY IN THE RACK." } else { "SQUAD DEPLOYED. GOOD HUNTING." }, if spec.underwater { CYAN } else { AMBER });
        b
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
    /// True for creatures that can never be captured alive for freeing (land Maul `3` and Cinder `10`).
    pub fn is_non_capturable_species(&self, u: &Unit) -> bool {
        !self.underwater && u.is_alien_species() && matches!(u.alien_kind, 3 | 10)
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

    /// May the player see this unit on screen and aim at it? Always for the player's own side (a unit
    /// taken by Reach counts as the side it is on now); anyone else only on a square the squad sees.
    /// Judged on the square the unit is drawn on, which is its rule square except during a walk.
    pub fn unit_seen_by_player(&self, unit_idx: usize) -> bool {
        let u = &self.units[unit_idx];
        let (ux, uy) = u.draw_xy();
        let (x, y) = (ux.round() as i32, uy.round() as i32);
        u.side == Side::Player || (in_bounds(x, y) && self.tiles[tile_idx(x, y)].visible)
    }

    /// The living unit on this square, if the player may know about it. For the mouse and the HUD.
    pub(super) fn seen_unit_at(&self, x: i32, y: i32) -> Option<usize> {
        self.unit_at(x, y).filter(|&i| self.unit_seen_by_player(i))
    }

    /// Runs a route search as the player knows the field: squares holding unseen units look empty.
    /// The walk itself (`resolve_move`) still stops short of whoever is really there.
    pub(super) fn plan_as_player<T>(&mut self, plan: impl FnOnce(&Battle) -> T) -> T {
        let unseen: Vec<usize> = (0..self.units.len()).filter(|&i| self.units[i].alive && !self.unit_seen_by_player(i)).collect();
        for &i in &unseen { self.units[i].alive = false; }
        let out = plan(self);
        for &i in &unseen { self.units[i].alive = true; }
        out
    }

    /// Marks the squares the squad sees. A soldier sees from the square they are drawn on, so while a
    /// walk is being shown the view opens up step by step. No rule reads `Tile.visible`.
    pub(crate) fn compute_visibility(&mut self) {
        for t in self.tiles.iter_mut() { t.visible = false; }
        let players: Vec<(f32, f32)> = self.units.iter().filter(|u| u.side == Side::Player && u.draw_alive()).map(|u| u.draw_xy()).collect();
        for (px, py) in players {
            let cx = px.round() as i32; let cy = py.round() as i32;
            for dy in -12..=12 {
                for dx in -12..=12 {
                    let x = cx + dx; let y = cy + dy;
                    if !in_bounds(x, y) { continue; }
                    if dx * dx + dy * dy > 150 { continue; }
                    if self.los(cx, cy, x, y) {
                        let i = tile_idx(x, y);
                        self.tiles[i].visible = true;
                        self.tiles[i].explored = true;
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
            // Order within one square (obstacle, friend, smoke) is the lead's choice: to settle with the owner.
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
        let mut base = self.aim_odds(data, shooter, mode);
        if self.mode_accuracy(data, shooter, mode) <= 0 {
            // No such mode on this weapon. A weak shooter (base 0) still gets the other parts.
            return (ShotOdds { percent: 0, blocked, base: 0, height: 0, range: 0, cover: 0 }, Vec::new());
        }
        if s.has_earned(EarnedTrait::BreachVeteran) && self.within(shooter, target, BREACH_VETERAN_RADIUS) {
            base += BREACH_VETERAN_AIM;
        }
        let (sh, th) = (tile_at(self, sx, sy).h, tile_at(self, tx, ty).h);
        let height = if sh > th { 10 } else if sh < th { -10 } else { 0 };
        let range = range_penalty_for_weapon(&data.weapons[s.weapon], squares);
        let (cover, cover_things) = if lash_spotted {
            (LASH_SPOTTED_PENALTY, Vec::new())
        } else {
            (cover_penalty(line.light, line.heavy), line.cover)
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
        hit_chance(u.acc, wa, u.kneeling, u.hp, u.max_hp, u.wounds, false, u.has_strength(Strength::Steady))
            + self.trait_aim(shooter, mode)
    }

    /// Aim points a unit's strength and earned traits add or take away, whoever the target is.
    fn trait_aim(&self, shooter: usize, mode: ShotMode) -> i32 {
        let u = &self.units[shooter];
        let mut aim = match u.strength {
            Some(Strength::Reckless) if u.under_fire() => RECKLESS_UNDER_FIRE_AIM,
            Some(Strength::Protective) if u.returning_fire => PROTECTIVE_RETURN_AIM,
            Some(Strength::Superstitious) if u.weapon == u.trusted_weapon => {
                (u.trusted_missions.min(100) as i32 * SUPERSTITIOUS_AIM_PER_MISSION).min(SUPERSTITIOUS_AIM_MAX)
            }
            Some(Strength::Loner) => {
                if self.squadmates_within(shooter, LONER_ALONE_RADIUS).next().is_none() {
                    LONER_ALONE_AIM
                } else if self.squadmates_within(shooter, LONER_CROWD_RADIUS).count() >= LONER_CROWD_SIZE {
                    LONER_CROWD_AIM
                } else {
                    0
                }
            }
            _ => 0,
        };
        if u.has_earned(EarnedTrait::LoneSurvivor) { aim += LONE_SURVIVOR_AIM; }
        if mode == ShotMode::Aimed && u.has_earned(EarnedTrait::Deadeye) { aim += DEADEYE_AIM; }
        aim
    }

    /// Straight-line distance test between two units, in squares.
    pub(super) fn within(&self, a: usize, b: usize, squares: f32) -> bool {
        let (a, b) = (&self.units[a], &self.units[b]);
        (a.x - b.x).powi(2) + (a.y - b.y).powi(2) <= squares * squares
    }

    /// The living soldiers of our squad, other than `idx`, on the side `idx` is on now, within `squares`.
    pub(super) fn squadmates_within(&self, idx: usize, squares: f32) -> impl Iterator<Item = usize> + '_ {
        (0..self.units.len()).filter(move |&j| {
            let u = &self.units[j];
            j != idx && u.alive && u.is_hearth_soldier() && u.side == self.units[idx].side && self.within(idx, j, squares)
        })
    }

    /// Reveals a strength the rules have just seen change a result, and keeps the event to be reported.
    pub(super) fn note_strength(&mut self, unit_idx: usize) {
        if let Some(e) = self.reveal_strength(unit_idx) { self.notices.push(e); }
    }

    /// Reveals the shooter's strength if it moves the final odds that `odds` works out.
    pub(super) fn note_aim_strength(&mut self, shooter: usize, odds: impl Fn(&Battle) -> i32) {
        if self.units[shooter].strength.is_none() || self.units[shooter].strength_seen { return; }
        let with = odds(self);
        let strength = self.units[shooter].strength.take();
        let without = odds(self);
        self.units[shooter].strength = strength;
        if with != without { self.note_strength(shooter); }
    }

    /// Hands over the reveals not yet reported.
    pub(crate) fn take_notices(&mut self) -> Vec<TurnEvent> { std::mem::take(&mut self.notices) }

    /// Logs waiting reveals, once nobody is shown walking, so a line never comes before its picture.
    pub(super) fn play_notices(&mut self, g: &mut Game) {
        if self.notices.is_empty() || self.units.iter().any(|u| !u.path.is_empty()) { return; }
        let events = self.take_notices();
        self.play_turn_events(g, &events);
    }

    pub(super) fn unit_at(&self, x: i32, y: i32) -> Option<usize> {
        self.units.iter().position(|u| u.alive && u.x.round() as i32 == x && u.y.round() as i32 == y)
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
            c += (t.h - from_t.h) as f32 * 4.0;
        } else if t.h < from_t.h {
            c += (from_t.h - t.h) as f32 * 2.0;
        }
        if t.kind == 9 { c += 3.0; }
        if (x - from.0).abs() + (y - from.1).abs() == 2 { c *= 1.5; }
        c
    }

    /// Shared 8-direction step legality used by `path_to`, `reachable`, and `resolve_move`.
    pub(super) fn can_step_between(&self, cur: (i32, i32), nx: i32, ny: i32) -> bool {
        if !in_bounds(nx, ny) { return false; }
        let dx = nx - cur.0;
        let dy = ny - cur.1;
        if (dx == 0 && dy == 0) || dx.abs() > 1 || dy.abs() > 1 { return false; }
        let t = tile_at(self, nx, ny);
        if t.obstacle != 0 || t.h >= 3 { return false; }
        if dx != 0 && dy != 0 {
            let a = tile_at(self, cur.0 + dx, cur.1);
            let b = tile_at(self, cur.0, cur.1 + dy);
            if a.obstacle != 0 || b.obstacle != 0 { return false; }
        }
        if self.unit_at(nx, ny).is_some() { return false; }
        true
    }

    pub fn path_to(&self, start: (i32, i32), goal: (i32, i32), max_tu: f32) -> Vec<(i32, i32)> {
        if !in_bounds(start.0, start.1) || !in_bounds(goal.0, goal.1) || start == goal || max_tu <= 0.0 {
            return Vec::new();
        }
        let gt = tile_at(self, goal.0, goal.1);
        if gt.obstacle != 0 || gt.h >= 3 || self.unit_at(goal.0, goal.1).is_some() {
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
                if !self.can_step_between(cur, nx, ny) { continue; }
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
                if !self.can_step_between(cur, nx, ny) { continue; }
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
                if !self.can_step_between(cur, nx, ny) { continue; }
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

    /// Pure window-free panic check, made while `morale < Unit::panic_below()` (`PANIC_BELOW` for most).
    /// Hold probability is `hold_odds = (morale * 2).clamp(0, 100)`, `IRON_NERVE_HOLD` higher with IRON NERVE,
    /// logged via `self.dice.check(&name, "panic hold", hold_odds)`. On failure, rolls `"panic kind"`
    /// in `0..=3`: `0 => Freeze`, `1 | 2 => Flee`, `3 => Berserk (+20 morale, capped at 100)`,
    /// setting `tu = 0` and clearing `overwatch`.
    pub(super) fn resolve_unit_panic(&mut self, idx: usize) -> Option<TurnEvent> {
        if idx >= self.units.len() || !self.units[idx].alive {
            return None;
        }
        let morale = self.units[idx].morale;
        let below = self.units[idx].panic_below();
        if morale >= below {
            if below == BRAVE_PANIC_BELOW && morale < PANIC_BELOW { self.note_strength(idx); }
            return None;
        }
        let nerve = if self.units[idx].has_earned(EarnedTrait::IronNerve) { IRON_NERVE_HOLD } else { 0 };
        let hold_odds = (morale * 2 + nerve).clamp(0, 100);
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
    /// `fallen` is the square of the unit that died, or `None` when `except` was only hit by its own
    /// side: COLD and SUPERSTITIOUS answer to deaths alone.
    pub(super) fn side_morale_loss(&mut self, side: Side, except: usize, loss: i32, fallen: Option<(f32, f32)>) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if i == except || !u.alive || u.side != side { continue; }
            let plain = (u.morale - loss.max(1)).clamp(0, 100);
            let after = match (fallen, u.strength) {
                (Some(_), Some(Strength::Cold)) => u.morale,
                (Some((x, y)), Some(Strength::Superstitious))
                    if (u.x - x).powi(2) + (u.y - y).powi(2) <= SUPERSTITIOUS_DEATH_RADIUS.powi(2) =>
                {
                    (u.morale - loss.max(1) * SUPERSTITIOUS_DEATH_FACTOR).clamp(0, 100)
                }
                _ => plain,
            };
            self.units[i].morale = after;
            if after != plain { self.note_strength(i); }
        }
    }

    /// PROTECTIVE: every such soldier who sees this squadmate go down remembers it for their next turn.
    fn remember_fallen(&mut self, victim: usize) {
        let (vx, vy) = self.square_of(victim);
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if !u.alive || u.side != self.units[victim].side || !u.has_strength(Strength::Protective) { continue; }
            let (x, y) = self.square_of(i);
            if self.los(x, y, vx, vy) { self.units[i].fallen_in_sight.push(victim); }
        }
    }

    /// PROTECTIVE, before the player gets control: a soldier who saw a squadmate go down since their last
    /// turn rolls their own morale to hold. On a fail they run to the free square beside the fallen that
    /// is the shortest walk away, as far as their time units take them.
    fn resolve_protective_run(&mut self, data: &GameData, idx: usize) -> Option<TurnEvent> {
        let seen = std::mem::take(&mut self.units[idx].fallen_in_sight);
        let d2 = |j: usize| (self.units[j].x - self.units[idx].x).powi(2) + (self.units[j].y - self.units[idx].y).powi(2);
        let fallen = seen.into_iter().min_by(|&a, &b| d2(a).total_cmp(&d2(b)))?;
        let name = self.units[idx].name.clone();
        let odds = self.units[idx].morale.clamp(0, 100);
        if self.dice.check(&name, "protective hold", odds) { return None; }
        let from = self.square_of(idx);
        let (fx, fy) = self.square_of(fallen);
        if (fx - from.0).abs().max((fy - from.1).abs()) <= 1 { return None; }
        let mut best: Option<(f32, (i32, i32))> = None;
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let goal = (fx + dx, fy + dy);
            let whole = self.path_to(from, goal, f32::MAX);
            if whole.is_empty() { continue; }
            let mut prev = from;
            let cost: f32 = whole.iter().map(|&s| { let c = self.walk_cost(s.0, s.1, prev); prev = s; c }).sum();
            if best.is_none_or(|(b, _)| cost < b) { best = Some((cost, goal)); }
        }
        let path = self.path_toward(from, best?.1, self.units[idx].tu);
        let start_xy = (self.units[idx].x, self.units[idx].y);
        let moves = self.resolve_move(data, idx, &path);
        if !moves.iter().any(|m| matches!(m, MoveEvent::Step { .. })) { return None; }
        self.note_strength(idx);
        Some(TurnEvent::RanToFallen { unit: idx, fallen, start_xy, moves })
    }

    /// EMPATH: every such soldier who sees this civilian die loses morale.
    fn empath_civilian_loss(&mut self, victim: usize) {
        let (vx, vy) = self.square_of(victim);
        for i in 0..self.units.len() {
            if !self.units[i].alive || !self.units[i].has_strength(Strength::Empath) { continue; }
            let (x, y) = self.square_of(i);
            if !self.los(x, y, vx, vy) { continue; }
            let before = self.units[i].morale;
            self.units[i].morale = (before - EMPATH_CIVILIAN_LOSS).max(0);
            if self.units[i].morale != before { self.note_strength(i); }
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
                soldier_idx: None,
                kills: 0,
                kills_by_kind: [0; 12],
                times_panicked: 0,
                shot_flash: 0.0,
                moved_this_turn: 0.0,
                reaction_used: false,
                mind_controlled: false,
                overwatch: false,
                status: initial_creature_status(false, 10),
                strength: None,
                fear: None,
                strength_seen: false,
                fear_seen: false,
                earned: Vec::new(),
                healed_by: None,
                shot_at: false,
                shot_at_before: false,
                returned_fire: false,
                returning_fire: false,
                fallen_in_sight: Vec::new(),
                trusted_weapon: 0,
                trusted_missions: 0,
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
        let fallen = (self.units[victim_idx].x, self.units[victim_idx].y);
        self.side_morale_loss(victim_side, victim_idx, loss, Some(fallen));
        if self.units[victim_idx].is_hearth_soldier() { self.remember_fallen(victim_idx); }
        if !stunned && self.units[victim_idx].is_civilian() { self.empath_civilian_loss(victim_idx); }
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

    /// True when `unit_idx` stands in daylight or in steadying artificial/fire light (Q70 hook for
    /// Package 3b fear-of-the-dark traits): surface sun above `FLASH_SUN_DEG`, within a living
    /// teammate's active flashlight beam/spill with line of sight, or within 6 squares (12 m) of a
    /// burning tile with line of sight. Pure and window-free.
    pub fn unit_in_steadying_light(&self, unit_idx: usize) -> bool {
        if unit_idx >= self.units.len() || !self.units[unit_idx].alive {
            return false;
        }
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
                    return true;
                }
            }
        }
        let u = &self.units[unit_idx];
        let (ux, uy) = (u.x.round() as i32, u.y.round() as i32);
        // Nearby fire light (<= 6 squares = 12 m) with clear sightline.
        for fy in (uy - 6).max(0)..=(uy + 6).min(TH - 1) {
            for fx in (ux - 6).max(0)..=(ux + 6).min(TW - 1) {
                if (fx - ux) * (fx - ux) + (fy - uy) * (fy - uy) <= 36
                    && self.tiles[tile_idx(fx, fy)].fire > 0
                    && self.los(fx, fy, ux, uy)
                {
                    return true;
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
                        return true;
                    }
                    continue;
                }
                let fwd = facing_forward(other.facing);
                let cos_ang = (dx * fwd.0 + dy * fwd.1) / dist_sq.max(1e-4);
                if cos_ang >= cone_cos && self.los(ox, oy, ux, uy) {
                    return true;
                }
            }
        }
        false
    }

    /// Package 3b extension hook: fear morale modifiers (with Q70 light-steadying). No-op until Package 3b traits land.
    pub(super) fn apply_fear_turn_hook(&mut self, _unit_idx: usize, _steadied_by_light: bool) {}

    /// Package 3f extension hook: bond proximity morale modifiers (Q41). No-op until Package 3f bonds land.
    pub(super) fn apply_bond_turn_hook(&mut self, _unit_idx: usize) {}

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
    }

    /// Pure window-free turn-start resolution for `side`:
    /// 1. Expired Reach mind control restores `u.side = u.orig_side` (`Player`, `Alien`, or `Wild`).
    /// 2. Wound bleed (`1` HP per wound; `hp <= 0` kills via `kill_unit`).
    /// 3. Deduplicated fire tile burn (skipping molten Maul/Cinder species) and Bloat choking stun.
    /// 4. `+15` morale recovery (clamped to `100`).
    /// 5. Package 1c/4 creature/status hook, Package 3b fear hook, & Package 3f bond hook.
    /// 6. Panic check (`morale < Unit::panic_below()`, `"panic hold"` odds `morale * 2`).
    /// 7. PROTECTIVE soldiers may run to the fallen (`"protective hold"`, player's side only).
    pub fn resolve_turn_start(&mut self, data: &GameData, side: Side) -> Vec<TurnEvent> {
        let mut events = Vec::new();
        self.disarm();
        match side {
            Side::Player => {
                self.turn += 1;
                self.phase = Phase::Player;
            }
            Side::Alien => {
                self.phase = Phase::Alien;
                self.alien_step = 0;
            }
            Side::Wild | Side::Civilian => {
                self.phase = Phase::Alien;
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

        // One PROTECTIVE return shot in each half of the turn (the wild turn is part of the enemy's half).
        if matches!(side, Side::Player | Side::Alien) {
            for u in &mut self.units { u.returned_fire = false; }
        }

        // Refill TU and clear own-side overwatch for living units of `side` (opposing side keeps
        // its overwatch state and remaining TU for reaction fire).
        for i in 0..initial_len {
            if self.units[i].alive && self.units[i].side == side {
                self.units[i].tu = self.units[i].max_tu;
                if self.units[i].has_strength(Strength::Reckless) && self.sees_a_foe(i) {
                    self.units[i].tu += (self.units[i].max_tu * RECKLESS_TU_PERCENT / 100.0).floor();
                    self.note_strength(i);
                }
                self.units[i].moved_this_turn = 0.0;
                self.units[i].overwatch = false;
                self.units[i].reaction_used = false;
                self.units[i].shot_at_before = std::mem::take(&mut self.units[i].shot_at);
            } else if self.units[i].side != side {
                // Its own turn is over: "since its last turn began" now means that turn.
                self.units[i].shot_at_before = false;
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
                let tidx = tile_idx(ux, uy);
                let fire = self.tiles[tidx].fire;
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
            self.tick_fire_and_smoke_tiles();
        }

        // 3. +15 morale recovery (+10 near a COLD squadmate; clamped to 100).
        for i in 0..initial_len {
            if !self.units[i].alive || self.units[i].side != side {
                continue;
            }
            let before = self.units[i].morale;
            let plain = (before + MORALE_RECOVERY).min(100);
            // A COLD squadmate close by unsettles this unit. A COLD unit does not unsettle itself.
            let cold: Vec<usize> = self.squadmates_within(i, COLD_RADIUS).filter(|&j| self.units[j].has_strength(Strength::Cold)).collect();
            let unsettled = self.units[i].is_hearth_soldier() && !cold.is_empty();
            let after = if unsettled { (before + COLD_SQUAD_RECOVERY).min(100) } else { plain };
            self.units[i].morale = after;
            if after != plain {
                for j in cold { self.note_strength(j); }
            }
            events.push(TurnEvent::MoraleRecovered { unit: i, before, after });
        }

        // 4. Package 1c creature/status hook, Package 3b fear hook (with steadying-light check), & Package 3f bond hook.
        for i in 0..initial_len {
            if !self.units[i].alive || self.units[i].side != side {
                continue;
            }
            self.apply_creature_turn_hook(i);
            let steadied = self.unit_in_steadying_light(i);
            self.apply_fear_turn_hook(i, steadied);
            self.apply_bond_turn_hook(i);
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

        // 6. PROTECTIVE soldiers may run to a squadmate who fell in sight.
        for i in 0..initial_len {
            if !self.units[i].alive || self.units[i].side != side {
                continue;
            }
            if side != Side::Player {
                self.units[i].fallen_in_sight.clear();
            } else if let Some(run) = self.resolve_protective_run(data, i) {
                events.push(run);
            }
        }

        self.compute_visibility();
        events.extend(self.take_notices());
        events
    }

    /// Window-free: marks a unit's strength as seen. Returns the event to report the first time, and
    /// `None` after that or when the unit has no strength.
    ///
    /// Call it from the rules only. During enemy-turn playback (`pending_ai`) `units` is replaced by
    /// the next frame, so a mark set there would be lost.
    pub fn reveal_strength(&mut self, unit_idx: usize) -> Option<TurnEvent> {
        let u = self.units.get_mut(unit_idx)?;
        let strength = u.strength?;
        if u.strength_seen { return None; }
        u.strength_seen = true;
        Some(TurnEvent::StrengthRevealed { unit: unit_idx, strength })
    }

    /// The same as `reveal_strength`, for the unit's fear.
    pub fn reveal_fear(&mut self, unit_idx: usize) -> Option<TurnEvent> {
        let u = self.units.get_mut(unit_idx)?;
        let fear = u.fear?;
        if u.fear_seen { return None; }
        u.fear_seen = true;
        Some(TurnEvent::FearRevealed { unit: unit_idx, fear })
    }

    /// The battle-log line for a revealed trait. `None` for every other event.
    pub(super) fn reveal_line(&self, event: &TurnEvent) -> Option<String> {
        let (unit, trait_name) = match *event {
            TurnEvent::StrengthRevealed { unit, strength } => (unit, strength.name()),
            TurnEvent::FearRevealed { unit, fear } => (unit, fear.name()),
            _ => return None,
        };
        Some(format!("{}: {}", self.units[unit].name, trait_name))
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
                    self.push_unit_effect(unit, Effect::Text { p, text: format!("BLEED -{}", damage), color: ui::RED, t: 0.0, life: 0.8 });
                }
                TurnEvent::FireBurned { unit, at, damage, .. } => {
                    let (ux, uy) = self.units[unit].draw_xy();
                    let p = world_pos(ux, uy, tile_at(self, at.0, at.1).h) + vec3(0.0, 1.2, 0.0);
                    self.push_unit_effect(unit, Effect::Text { p, text: format!("BURN -{}", damage), color: Color::new(1.0, 0.45, 0.1, 1.0), t: 0.0, life: 0.8 });
                }
                TurnEvent::Choked { unit, at, stun_added, knocked_out, .. } => {
                    let (ux, uy) = self.units[unit].draw_xy();
                    let p = world_pos(ux, uy, tile_at(self, at.0, at.1).h) + vec3(0.0, 1.28, 0.0);
                    self.push_unit_effect(unit, Effect::Text {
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
                TurnEvent::Panicked { unit, kind } => {
                    let name = self.units[unit].name.clone();
                    match kind {
                        PanicKind::Freeze => self.log(format!("{} FREEZES.", name), ui::RED),
                        PanicKind::Flee => self.log(format!("{} PANICS AND LOSES THE TURN.", name), ui::RED),
                        PanicKind::Berserk => self.log(format!("{} GOES BERSERK!", name), ui::RED),
                    }
                }
                TurnEvent::RanToFallen { unit, start_xy, ref moves, .. } => self.queue_move_visuals(unit, start_xy, moves),
                TurnEvent::StrengthRevealed { .. } | TurnEvent::FearRevealed { .. } => {
                    if let Some(line) = self.reveal_line(e) { self.log(line, AMBER); }
                }
            }
        }
        if any_died {
            self.check_end();
        }
    }

    pub(super) fn start_player_turn(&mut self, g: &mut Game) {
        self.flush_move_visuals(g);
        let events = self.resolve_turn_start(&g.data, Side::Player);
        self.log(format!("TURN {} // HEARTH MOVES.", self.turn), CYAN);
        self.play_turn_events(g, &events);
        self.refresh_move_tiles();
    }

    pub(super) fn start_alien_turn(&mut self, g: &mut Game) {
        self.flush_move_visuals(g);
        let events = self.resolve_turn_start(&g.data, Side::Alien);
        self.play_turn_events(g, &events);
        self.log("ALIEN TURN. HOLD THE LINE.", ui::RED);
    }

    pub(super) fn refresh_move_tiles(&mut self) {
        self.move_tiles.clear();
        if self.phase != Phase::Player { return; }
        if let Some(u) = self.units.get(self.selected) {
            if u.alive && u.side == Side::Player && u.path.is_empty() {
                let start = (u.x.round() as i32, u.y.round() as i32);
                let tu = u.tu;
                self.move_tiles = self.plan_as_player(|b| b.reachable(start, tu));
            }
        }
    }

}

mod actions;
mod scene;
mod lighting;
mod hud;

pub use actions::{AiStep, force_end_turn, start, start_selftest, update};
pub(crate) use actions::alien_def;
pub use hud::draw;
pub(crate) use lighting::{battle_season, battle_weather_heavy, battle_wind_dir, tile_ground_color};
use actions::*;
use scene::*;
use lighting::*;

#[cfg(test)]
mod trait_tests;
#[cfg(test)]
mod odds_tests {
    use super::*;
    #[test]
    pub(super) fn combine_clamps_only_to_0_and_100() {
        assert_eq!(combine_odds(50, 10, 0, 0), 60);
        assert_eq!(combine_odds(50, -10, 0, 0), 40);
        assert_eq!(combine_odds(98, 10, 0, 0), 100);
        assert_eq!(combine_odds(3, -10, 0, 0), 0);
        assert_eq!(combine_odds(100, 0, 0, 0), 100);
        assert_eq!(combine_odds(0, 0, 0, 0), 0);
    }
    #[test]
    pub(super) fn range_and_cover_slots_add_in() {
        assert_eq!(combine_odds(60, 0, -15, -10), 35);
    }
    #[test]
    pub(super) fn range_penalty_each_kind() {
        for (cat, r) in [(Cat::Pistol, 8), (Cat::Rifle, 16), (Cat::Cannon, 14), (Cat::Heavy, 14), (Cat::Launcher, 18)] {
            assert_eq!(comfortable_range(cat), Some(r));
            assert_eq!(range_penalty(cat, 0), 0);
            assert_eq!(range_penalty(cat, r), 0);
            assert_eq!(range_penalty(cat, r + 1), -2);
            assert_eq!(range_penalty(cat, r + 10), -20);
        }
        for cat in [Cat::Grenade, Cat::Melee, Cat::Heal] {
            assert_eq!(comfortable_range(cat), None);
            assert_eq!(range_penalty(cat, 30), 0);
        }
    }
    #[test]
    pub(super) fn cover_adds_up() {
        assert_eq!(cover_penalty(0, 0), 0);
        assert_eq!(cover_penalty(1, 0), -10);
        assert_eq!(cover_penalty(0, 1), -25);
        assert_eq!(cover_penalty(2, 1), -45);
        assert_eq!(combine_odds(60, 0, -4, cover_penalty(2, 1)), 11);
        assert_eq!(combine_odds(40, 0, -10, cover_penalty(0, 2)), 0);
    }
    pub(super) fn open_cell(_x: i32, _y: i32) -> LineCell { LineCell::default() }
    #[test]
    pub(super) fn walk_open_line_is_clear() {
        assert_eq!(walk_line(0, 0, 10, 0, open_cell), LineOfFire::default());
        assert_eq!(walk_line(3, 3, 3, 3, open_cell), LineOfFire::default());
    }
    #[test]
    pub(super) fn walk_counts_cover_and_skips_first_square() {
        let rock = |x: i32, y: i32| if y == 0 && (x == 1 || x == 4) { LineCell { heavy: 1, ..Default::default() } }
            else if y == 0 && x == 6 { LineCell { light: 1, smoke: 3, ..Default::default() } } else { LineCell::default() };
        let r = walk_line(0, 0, 10, 0, rock);
        assert_eq!((r.blocked, r.light, r.heavy), (false, 1, 1)); // rock at x=1 ignored
        // End squares never count.
        let ends = |x: i32, _y: i32| if x == 0 || x == 10 { LineCell { heavy: 1, ..Default::default() } } else { LineCell::default() };
        assert_eq!(walk_line(0, 0, 10, 0, ends), LineOfFire::default());
    }
    #[test]
    pub(super) fn walk_blocks_and_smoke_adds_up() {
        let wall = |x: i32, _y: i32| LineCell { blocks: x == 1, ..Default::default() };
        assert!(walk_line(0, 0, 5, 0, wall).blocked); // first square still blocks
        let smoke = |_x: i32, _y: i32| LineCell { smoke: 6, ..Default::default() };
        assert!(!walk_line(0, 0, 3, 0, smoke).blocked); // 12 < 18
        assert!(walk_line(0, 0, 5, 0, smoke).blocked); // 24 >= 18
    }
    #[test]
    pub(super) fn auto_shows_per_round_odds() {
        assert_eq!(odds_text(42, ShotMode::Auto), "42% x3");
        assert_eq!(odds_text(42, ShotMode::Snap), "42%");
        assert_eq!(odds_text(42, ShotMode::Aimed), "42%");
    }

    // ---- Battle rules slice 1: shooting and damage (owner, 2026-11-13, ninth session) ----

    #[test]
    pub(super) fn walk_reports_cover_in_order() {
        let cell = |x: i32, y: i32| match (x, y) {
            (3, 0) => LineCell { heavy: 1, things: [Some(CoverKind::Rock), None, None], ..Default::default() },
            (5, 0) => LineCell { heavy: 1, light: 1, smoke: 2, things: [None, Some(CoverKind::Friend(7)), Some(CoverKind::Smoke)], ..Default::default() },
            (1, 0) => LineCell { heavy: 1, things: [Some(CoverKind::Block), None, None], ..Default::default() },
            _ => LineCell::default(),
        };
        let r = walk_line(0, 0, 9, 0, cell);
        assert_eq!(r.cover, vec![
            CoverThing { kind: CoverKind::Rock, x: 3, y: 0 },
            CoverThing { kind: CoverKind::Friend(7), x: 5, y: 0 },
            CoverThing { kind: CoverKind::Smoke, x: 5, y: 0 },
        ]); // the block in the first square gives no cover
        assert_eq!((r.light, r.heavy), (1, 2));
    }

    #[test]
    pub(super) fn outcome_split_edges() {
        // percent 40, p0 75, a rock (25) then smoke (10).
        let pts = [25, 10];
        assert_eq!(round_outcome(39, 40, 75, &pts), RoundCause::Hit);
        assert_eq!(round_outcome(40, 40, 75, &pts), RoundCause::Cover(0)); // roll == percent
        assert_eq!(round_outcome(64, 40, 75, &pts), RoundCause::Cover(0));
        assert_eq!(round_outcome(65, 40, 75, &pts), RoundCause::Cover(1));
        assert_eq!(round_outcome(74, 40, 75, &pts), RoundCause::Cover(1)); // roll == p0 - 1
        assert_eq!(round_outcome(75, 40, 75, &pts), RoundCause::Stray); // roll == p0
        assert_eq!(round_outcome(99, 40, 75, &pts), RoundCause::Stray);
        // Cover larger than p0: odds 0, p0 20, two friends (25 each). The first takes all of it.
        assert_eq!(round_outcome(0, 0, 20, &[25, 25]), RoundCause::Cover(0));
        assert_eq!(round_outcome(19, 0, 20, &[25, 25]), RoundCause::Cover(0));
        assert_eq!(round_outcome(20, 0, 20, &[25, 25]), RoundCause::Stray);
        // Cut off at p0 between things: percent 10, p0 40, three rocks: shares 10..35, 35..40, none.
        assert_eq!(round_outcome(34, 10, 40, &[25, 25, 25]), RoundCause::Cover(0));
        assert_eq!(round_outcome(35, 10, 40, &[25, 25, 25]), RoundCause::Cover(1));
        assert_eq!(round_outcome(39, 10, 40, &[25, 25, 25]), RoundCause::Cover(1));
        // No cover: every miss is a stray.
        assert_eq!(round_outcome(59, 60, 60, &[]), RoundCause::Hit);
        assert_eq!(round_outcome(60, 60, 60, &[]), RoundCause::Stray);
        // Odds 100 always hit, odds 0 with no cover always stray.
        assert_eq!(round_outcome(99, 100, 100, &[]), RoundCause::Hit);
        assert_eq!(round_outcome(0, 0, 0, &[]), RoundCause::Stray);
    }

    #[test]
    pub(super) fn stray_walk_stops_at_reach_and_skips_ends() {
        // Straight east from (2,12), aimed through the target at (6,12), pistol reach 8.
        let sq = stray_squares((2, 12), (6.0, 12.0), 8, (6, 12));
        assert_eq!(sq, vec![(3, 12), (4, 12), (5, 12), (7, 12), (8, 12), (9, 12), (10, 12)]);
        assert!(!sq.contains(&(2, 12)) && !sq.contains(&(6, 12)));
        // Every square is within reach (rounded straight-line distance), on a slant too.
        for (aim, reach) in [((9.3, 15.1), 16), ((4.0, 3.0), 8), ((20.0, 20.0), 14)] {
            let sq = stray_squares((5, 5), aim, reach, (99, 99));
            assert!(!sq.is_empty());
            for &(x, y) in &sq {
                assert!(((((x - 5).pow(2) + (y - 5).pow(2)) as f32).sqrt().round() as i32) <= reach);
                assert!(in_bounds(x, y));
            }
        }
        // Clipped at the map edge.
        let sq = stray_squares((2, 12), (0.0, 12.0), 16, (99, 99));
        assert_eq!(sq, vec![(1, 12), (0, 12)]);
        // No direction, no reach: nothing.
        assert!(stray_squares((2, 12), (2.0, 12.0), 16, (99, 99)).is_empty());
        assert!(stray_squares((2, 12), (6.0, 12.0), 0, (99, 99)).is_empty());
    }

    #[test]
    pub(super) fn stray_numbers() {
        assert_eq!(stray_unit_odds(false), 50);
        assert_eq!(stray_unit_odds(true), 25);
        assert_eq!(stray_scenery_odds(1), Some(25));
        assert_eq!(stray_scenery_odds(3), Some(25));
        assert_eq!(stray_scenery_odds(5), Some(10));
        for o in [0, 2, 4, 10, 12, 13] { assert_eq!(stray_scenery_odds(o), None); }
        for o in [1, 2, 3, 4, 5] { assert!(obstacle_shot_breakable(o)); }
        for o in [0, 10, 12, 13] { assert!(!obstacle_shot_breakable(o)); }
        // A near miss lands closer than a bad miss.
        assert!(stray_miss_squares(41, 40, 10.0) < stray_miss_squares(99, 40, 10.0));
        let a = stray_aim((10.0, 10.0), 0, 1.0);
        assert!((a.0 - 11.0).abs() < 1e-4 && (a.1 - 10.0).abs() < 1e-4);
        let a = stray_aim((10.0, 10.0), 90, 2.0);
        assert!((a.0 - 10.0).abs() < 1e-4 && (a.1 - 12.0).abs() < 1e-4);
    }

    #[test]
    pub(super) fn damage_roll_is_50_to_150_percent() {
        let mut d = Dice::from_seed(11);
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for _ in 0..5000 {
            let r = roll_damage(&mut d, "t", "damage", 40);
            lo = lo.min(r); hi = hi.max(r);
        }
        assert_eq!((lo, hi), (20, 60));
        let n = d.log().len();
        roll_damage(&mut d, "t", "damage", 40);
        assert_eq!(d.log().len(), n + 1); // one logged roll
        assert_eq!(roll_damage(&mut d, "t", "damage", 0), 0);
    }

    #[test]
    pub(super) fn friendly_fire_morale_fractions() {
        assert_eq!(death_morale_loss(5, 100), 10);
        assert_eq!(friendly_fire_loss(40, Harm::Unhurt), 10);
        assert_eq!(friendly_fire_loss(40, Harm::Hurt), 20);
        assert_eq!(friendly_fire_loss(40, Harm::Killed), 40);
    }

    // ---- A small battle with no window ----

    pub(super) fn unit(side: Side, x: i32, y: i32, weapon: usize) -> Unit {
        Unit {
            side, orig_side: side, x: x as f32, y: y as f32, facing: 0.0, hp: 1000, max_hp: 1000, tu: 100.0, max_tu: 100.0,
            acc: 60, throwing: 65, reactions: 50, armor: 0, armor_class: 1, armor_cur: [0; 5], morale: 100, bravery_mod: 5,
            psi_strength: 0, psi_skill: 0, stun: 0, weapon, ammo: 30, spare: 0, kneeling: false, alive: true,
            path: Vec::new(), anim_phase: 0.0, muzzle: 0.0, hit_flash: 0.0, death_t: 0.0, name: format!("U{}{}", x, y),
            rank: 0, look: Look::random(&mut Rng::new(1)), alien_kind: 0, grenades: 0, smoke_grenades: 0, medkits: 0,
            has_knife: false, has_scanner: false, wounds: 0, soldier_idx: None, kills: 0, kills_by_kind: [0; 12], times_panicked: 0, shot_flash: 0.0, moved_this_turn: 0.0, reaction_used: false, mind_controlled: false,
            overwatch: false, status: CreatureStatus::default(),
            strength: None, fear: None, strength_seen: false, fear_seen: false, earned: Vec::new(),
            healed_by: None, shot_at: false, shot_at_before: false, returned_fire: false, returning_fire: false, fallen_in_sight: Vec::new(), trusted_weapon: 0, trusted_missions: 0,
            vis_pos: None, vis_facing: None, vis_reactions: Vec::new(),
        }
    }

    #[test]
    pub(super) fn mission_goal_defaults_to_eliminate_all_and_ends_as_before() {
        assert_eq!(MissionGoal::default(), MissionGoal::EliminateAll);
        let two = || vec![unit(Side::Player, 2, 2, 0), unit(Side::Alien, 8, 2, 0)];
        let mut b = open_battle(1, two());
        assert_eq!(b.goal, MissionGoal::EliminateAll);
        b.check_end();
        assert!(b.phase == Phase::Player);
        b.units[1].alive = false;
        b.check_end();
        assert!(b.phase == Phase::Victory);
        let mut b = open_battle(2, two());
        b.units[0].alive = false;
        b.check_end();
        assert!(b.phase == Phase::Defeat);
    }

    #[test]
    pub(super) fn alien_units_carry_no_soldier_index() {
        let data = GameData::load();
        // A real deployment: soldiers are numbered, the alien side is not.
        let b = alien_side_battle(&data, 1);
        assert!(b.units.iter().any(|u| u.side == Side::Alien));
        for u in &b.units {
            assert_eq!(u.soldier_idx.is_some(), u.orig_side == Side::Player);
        }
        assert_eq!(unit(Side::Player, 2, 2, 0).soldier_idx, None);
        let mut stray = unit(Side::Player, 2, 2, 0);
        assert!(!stray.is_hearth_soldier());
        stray.soldier_idx = Some(0);
        assert!(stray.is_hearth_soldier());
    }

    pub(super) fn open_battle(seed: u64, mut units: Vec<Unit>) -> Battle {
        // A Player unit here stands for a deployed soldier, so it gets a soldier number (its place in the list).
        for (i, u) in units.iter_mut().enumerate() {
            if u.orig_side == Side::Player && u.soldier_idx.is_none() { u.soldier_idx = Some(i); }
        }
        let tiles = (0..TW * TH).map(|_| Tile { h: 0, kind: 0, obstacle: 0, obstacle_hp: 0, smoke: 0, fire: 0, pool: 0, scorched: false, visible: false, explored: false }).collect();
        let mission = MissionSpec {
            name: "TEST".into(), lat: 0.0, lon: 0.0, underwater: false, raid: false, biome: 0, aliens: vec![], tier: 1,
            site: None, reward: 0, final_mission: false, month: Month::May, minute_of_day: 600,
            kind: MissionKind::Normal, gravity: EARTH_GRAVITY, goal: MissionGoal::EliminateAll,
        };
        Battle {
            dice: Dice::from_seed(seed), fx: Rng::new(1), tiles, units, selected: 0, mode: ShotMode::Snap, phase: Phase::Player,
            turn: 1, hover: (0, 0), cam_yaw: 0.0, cam_zoom: 1.0, cam_pan: Vec2::ZERO, effects: Vec::new(), log: Vec::new(),
            goal: mission.goal, mission, underwater: false, biome: 0, weather: 0, weather_desc: String::new(), sun_dir: Vec3::Y, sun_col: Color::new(1.0, 1.0, 1.0, 1.0),
            ambient: 0.3, fog_col: Color::new(1.0, 1.0, 1.0, 1.0), time: 0.0, alien_timer: 0.0, alien_step: 0, end_timer: 0.0, shots_fired: 0, hits: 0,
            reaction_shots: 0, notices: Vec::new(), pending_ai: None, lmb_press: 0.0, rmb_press: 0.0, input_armed: false, hud_health: false,
            hud_ammo: false, hud_objective: false, selftest: false, target_alien: None, show_help: false, last_click: 0.0,
            move_tiles: Vec::new(), screen_flash: 0.0, victory_applied: false, end_turn_clicked: false, fire_clicked: false,
            reload_clicked: false, kneel_clicked: false, grenade_clicked: false, smoke_clicked: false, medkit_clicked: false, melee_clicked: false,
            inventory_open: false, inventory_selected_slot: 0, inventory_clicked: false, view_level: 2, psi_open: false,
            psi_target: None, probed_alien: None, lvl_up_clicked: false, lvl_down_clicked: false, psi_clicked: false,
            uw_audio_timer: 0.0, gfx_ready: false, dbg_view: 0, lamp_dark: 0, lamp_bright: 0, active_flash_mask: 0, incidents: Vec::new(),
            withdrawn: false, withdraw_armed: false, kit_armed: false,
        }
    }

    pub(super) fn rifle(data: &GameData) -> usize { data.weapons.iter().position(|w| w.name == "SERVICE RIFLE").unwrap() }

    #[test]
    pub(super) fn friendly_fire_morale_and_no_credit() {
        let data = GameData::load();
        let w = rifle(&data);
        let wd = data.weapons[w].clone();
        // 0 shooter, 1 victim, 2 bystander, 3 an alien so the battle is not over.
        let mk = |data_armour: i32, hp: i32| {
            let mut v = unit(Side::Player, 6, 5, w); v.armor_cur = [data_armour; 5]; v.hp = hp; v.max_hp = hp.max(1);
            open_battle(3, vec![unit(Side::Player, 2, 5, w), v, unit(Side::Player, 2, 9, w), unit(Side::Alien, 20, 5, w)])
        };
        // Armour stops it: 25 percent of the death loss (10) = 2.
        let mut b = mk(9999, 1000);
        let mut ev = Vec::new();
        b.hit_unit(&data, 1, 0, &wd, HitVia::Stray, &mut ev);
        assert!(ev.contains(&ShotEvent::FriendlyMorale { victim: 1, harm: Harm::Unhurt, loss: 2 }));
        assert_eq!((b.units[0].morale, b.units[2].morale), (98, 98));
        assert_eq!(b.units[3].morale, 100);
        assert_eq!(b.incidents.len(), 1);
        assert_eq!((b.incidents[0].kind, b.incidents[0].harm), (IncidentKind::FriendlyFire, Harm::Unhurt));
        // Hurt but alive: 50 percent = 5.
        let mut b = mk(0, 1000);
        let mut ev = Vec::new();
        b.hit_unit(&data, 1, 0, &wd, HitVia::Cover, &mut ev);
        assert!(ev.contains(&ShotEvent::FriendlyMorale { victim: 1, harm: Harm::Hurt, loss: 5 }));
        assert_eq!(b.units[2].morale, 95);
        // Killed: the full death loss, no kill, no killer's morale gain.
        let mut b = mk(0, 1);
        let mut ev = Vec::new();
        b.hit_unit(&data, 1, 0, &wd, HitVia::Stray, &mut ev);
        assert!(!b.units[1].alive);
        assert!(ev.contains(&ShotEvent::Died { unit: 1, killer: Some(0), stunned: false, credited: false }));
        assert_eq!(b.units[0].kills, 0);
        assert_eq!((b.units[0].morale, b.units[2].morale), (90, 90));
        assert_eq!(b.incidents[0].harm, Harm::Killed);
    }

    #[test]
    pub(super) fn stray_kill_gives_full_credit() {
        let data = GameData::load();
        let w = rifle(&data);
        let wd = data.weapons[w].clone();
        let mut a = unit(Side::Alien, 8, 5, w); a.hp = 1; a.max_hp = 1;
        let mut b = open_battle(4, vec![unit(Side::Player, 2, 5, w), a, unit(Side::Alien, 20, 20, w)]);
        let mut ev = Vec::new();
        b.hit_unit(&data, 1, 0, &wd, HitVia::Stray, &mut ev);
        assert!(ev.contains(&ShotEvent::Died { unit: 1, killer: Some(0), stunned: false, credited: true }));
        assert_eq!(b.units[0].kills, 1);
        assert_eq!(b.incidents.len(), 1);
        assert_eq!(b.incidents[0].kind, IncidentKind::StrayKill);
    }

    #[test]
    pub(super) fn shots_follow_the_one_roll_and_the_tracer_line() {
        let data = GameData::load();
        let w = rifle(&data);
        // Shooter (2,12); a friend at (5,12) in the line; a rock at (7,12); the target at (10,12);
        // a bystander alien beyond the target at (13,12).
        let mut friend = unit(Side::Player, 5, 12, w); friend.armor_cur = [9999; 5];
        let mut target = unit(Side::Alien, 10, 12, w); target.armor_cur = [9999; 5];
        let mut beyond = unit(Side::Alien, 13, 12, w); beyond.armor_cur = [9999; 5];
        let mut shooter = unit(Side::Player, 2, 12, w); shooter.acc = 140;
        let mut b = open_battle(77, vec![shooter, friend, target, beyond]);
        let rock = tile_idx(7, 12);
        let (mut hits, mut covers, mut strays) = (0, 0, 0);
        for _ in 0..600 {
            b.tiles[rock].obstacle = 1; b.tiles[rock].obstacle_hp = 1_000_000;
            b.units[0].tu = 100.0; b.units[0].ammo = 30;
            let ev = b.resolve_shot(&data, 0, 2, ShotMode::Snap);
            assert!(matches!(ev[0], ShotEvent::Fired { .. }));
            for e in &ev {
                if let ShotEvent::Round { odds, p0, roll, outcome, end, struck, .. } = *e {
                    assert!(in_bounds(end.0, end.1));
                    assert_ne!(struck, Struck::Unit(0)); // never the shooter
                    if roll < odds {
                        hits += 1;
                        assert_eq!((outcome, struck), (RoundOutcome::Hit, Struck::Unit(2)));
                    } else if roll < p0 {
                        covers += 1;
                        // Friend first (25 points), then the rock (25 points).
                        if roll < odds + 25 { assert_eq!((end, struck), ((5, 12), Struck::Unit(1))); }
                        else { assert_eq!((end, struck), ((7, 12), Struck::Scenery { kind: 1 })); }
                    } else {
                        strays += 1;
                        let RoundOutcome::Stray { aim, reach, .. } = outcome else { panic!("expected a stray") };
                        assert_ne!(struck, Struck::Unit(2)); // a stray never hits its own target
                        assert_eq!(reach, 16);
                        // The picture and the rule are the same line.
                        assert!(stray_squares((2, 12), aim, reach, (10, 12)).contains(&end));
                    }
                }
            }
        }
        assert!(hits > 0 && covers > 0 && strays > 0, "hits {} covers {} strays {}", hits, covers, strays);
        assert!(b.incidents.iter().any(|i| i.kind == IncidentKind::FriendlyFire && i.victim == 1));
    }

    #[test]
    pub(super) fn refusals_spend_nothing() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut b = open_battle(5, vec![unit(Side::Player, 2, 12, w), unit(Side::Alien, 10, 12, w)]);
        b.units[0].tu = 0.0;
        let n = b.dice.log().len();
        assert_eq!(b.resolve_shot(&data, 0, 1, ShotMode::Snap), vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NotEnoughTime }]);
        b.units[0].tu = 100.0; b.units[0].ammo = 0;
        assert_eq!(b.resolve_shot(&data, 0, 1, ShotMode::Snap), vec![ShotEvent::Refused { shooter: 0, reason: Refusal::Empty }]);
        b.units[0].ammo = 5;
        b.tiles[tile_idx(6, 12)].obstacle = 4;
        assert_eq!(b.resolve_shot(&data, 0, 1, ShotMode::Snap), vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NoLineOfFire }]);
        assert_eq!((b.units[0].tu, b.units[0].ammo, b.dice.log().len()), (100.0, 5, n));
    }

    #[test]
    pub(super) fn stray_breaks_a_tree() {
        let data = GameData::load();
        let w = rifle(&data);
        let wd = data.weapons[w].clone();
        let mut b = open_battle(6, vec![unit(Side::Player, 2, 12, w), unit(Side::Alien, 10, 12, w)]);
        let t = tile_idx(4, 12);
        b.tiles[t].obstacle = 2; b.tiles[t].obstacle_hp = 1;
        let mut ev = Vec::new();
        assert_eq!(b.strike_scenery(&data, 0, 4, 12, &wd, &mut ev), Struck::Scenery { kind: 2 });
        assert_eq!(b.tiles[t].obstacle, 0);
        assert!(matches!(ev[0], ShotEvent::SceneryHit { change: ObstacleChange::Destroyed { was: 2 }, .. }));
        // The hull cannot be broken by small arms.
        b.tiles[t].obstacle = 10; b.tiles[t].obstacle_hp = 1;
        let mut ev = Vec::new();
        b.strike_scenery(&data, 0, 4, 12, &wd, &mut ev);
        assert_eq!((b.tiles[t].obstacle, b.tiles[t].obstacle_hp), (10, 1));
    }

    #[test]
    pub(super) fn scale_sheet_matches_tile_and_soldier_height() {
        let raw = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/source_assets/scale/scale_sheet.json"
        ))
        .expect("read scale_sheet.json");
        let v: serde_json::Value = serde_json::from_str(&raw).expect("parse scale_sheet.json");
        let square_m = v["anchor"]["square_m"].as_f64().expect("anchor.square_m") as f32;
        let soldier_h = v["anchor"]["soldier_height_m"].as_f64().expect("anchor.soldier_height_m") as f32;
        assert!((TILE - square_m).abs() < 1e-6, "TILE {TILE} != square_m {square_m}");
        let mut mb = MB::new();
        mb.bx(
            vec3(0.0, SOLDIER_HELMET_CENTER_Y * SOLDIER_SCALE, 0.0),
            vec3(0.40, SOLDIER_HELMET_SIZE_Y, 0.36) * SOLDIER_SCALE,
            0.0,
            Color::new(1.0, 1.0, 1.0, 1.0),
            1.0,
        );
        let top_y = mb.lit.v.iter().map(|vx| vx.position.y).fold(f32::NEG_INFINITY, f32::max);
        assert!((top_y - soldier_h).abs() < 1e-5, "helmet top {top_y} != soldier_height_m {soldier_h}");
    }

    #[test]
    pub(super) fn rule_square_m_keeps_stray_spread_unchanged() {
        assert!((RULE_SQUARE_M - 1.65).abs() < 1e-6);
        assert!((TILE - 2.0).abs() < 1e-6);
        assert!((stray_miss_squares(40, 40, 0.2) - (0.45 / 1.65)).abs() < 1e-6);
        assert!((stray_miss_squares(50, 40, 6.0) - 0.9).abs() < 1e-6);
        assert!((stray_miss_squares(55, 40, 9.0) - 1.4625).abs() < 1e-6);
        assert!((stray_miss_squares(60, 40, 10.0) - (2.8 / 1.65)).abs() < 1e-6);
    }

    // ---- Battle rules slice 2 & 3: 8-dir reachable, facing, symmetric OVERWATCH, pure turn start ----

    #[test]
    pub(super) fn reachable_matches_8_dir_path_to() {
        let data = GameData::load();
        let w = rifle(&data);
        // Place mover at (10, 10), an ally at (12, 10), and an alien at (8, 11).
        let mut b = open_battle(
            21,
            vec![
                unit(Side::Player, 10, 10, w),
                unit(Side::Player, 12, 10, w),
                unit(Side::Alien, 8, 11, w),
            ],
        );
        // Add diagonal-pinching walls, elevation steps (h=1, h=2, impassable h=3), and polar snow (kind=9).
        b.tiles[tile_idx(11, 10)].obstacle = 4;
        b.tiles[tile_idx(10, 11)].obstacle = 4; // pinches (11, 11), (11, 9), and (9, 11) diagonals from (10, 10)
        b.tiles[tile_idx(8, 9)].h = 1;
        b.tiles[tile_idx(8, 8)].h = 2;
        b.tiles[tile_idx(7, 8)].h = 3; // impassable height
        b.tiles[tile_idx(10, 8)].kind = 9; // polar snow (+3 TU)
        b.tiles[tile_idx(13, 12)].obstacle = 1;

        let start = (10, 10);
        // Open diagonal (9, 9) costs 4.0 * 1.5 = 6.0 TU: reachable at 6.0, not at 5.9.
        assert!(b.reachable(start, 6.0).contains(&(9, 9)));
        assert!(!b.reachable(start, 5.9).contains(&(9, 9)));
        // Corner-clipped diagonal (11, 9) (blocked by wall at (11, 10)) is NOT reachable in 6.0 TU.
        assert!(!b.reachable(start, 6.0).contains(&(11, 9)));
        // Pinched diagonal (11, 11) cannot be stepped into directly from (10, 10) in 1 diagonal step.
        assert!(!b.reachable(start, 6.0).contains(&(11, 11)));

        for tu in [6.0f32, 14.0, 26.0, 90.0] {
            let reach = b.reachable(start, tu);
            let set: std::collections::HashSet<(i32, i32)> = reach.iter().copied().collect();
            assert_eq!(set.len(), reach.len(), "reachable returned duplicate squares");
            assert!(!set.contains(&start), "start square itself must not appear in reachable");
            if tu >= 90.0 {
                // Verify `.take(90)` truncation is gone both in `reachable` and `refresh_move_tiles`.
                assert!(reach.len() > 200, "expected >200 squares at 90 TU, got {}", reach.len());
                b.units[0].tu = tu;
                b.selected = 0;
                b.phase = Phase::Player;
                b.compute_visibility(); // an unseen alien would not block a square on screen
                b.refresh_move_tiles();
                assert_eq!(b.move_tiles.len(), reach.len());
            }
            for y in 0..TH {
                for x in 0..TW {
                    let goal = (x, y);
                    let path = b.path_to(start, goal, tu);
                    let in_reach = set.contains(&goal);
                    assert_eq!(
                        in_reach,
                        !path.is_empty(),
                        "reachable vs path_to mismatch at {:?} with tu={}",
                        goal,
                        tu
                    );
                    if !path.is_empty() {
                        assert_eq!(*path.last().unwrap(), goal);
                        let mut total = 0.0;
                        let mut prev = start;
                        for &step in &path {
                            assert!(b.can_step_between(prev, step.0, step.1));
                            total += b.walk_cost(step.0, step.1, prev);
                            prev = step;
                        }
                        assert!(total <= tu + 1e-5, "path cost {} exceeded tu {}", total, tu);
                    }
                }
            }
        }
    }

    #[test]
    pub(super) fn facing_angle_matches_forward_vector_and_armor_arc() {
        // 1. Verify `facing_angle(dx, dy)` and `facing_forward` match 3D `(yaw.sin(), 0, yaw.cos())`
        // across all 8 compass directions.
        for (dx, dy) in [
            (0.0f32, 1.0f32),
            (1.0, 0.0),
            (0.0, -1.0),
            (-1.0, 0.0),
            (1.0, 1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
            (-1.0, -1.0),
        ] {
            let yaw = facing_angle(dx, dy);
            let (fx, fy) = facing_forward(yaw);
            let len = (dx * dx + dy * dy).sqrt();
            assert!((fx - dx / len).abs() < 1e-6 && (fy - dy / len).abs() < 1e-6);
        }
        // Moving East (+x) must be +PI/2 (NOT 0.0 from the old `dy.atan2(dx)` bug).
        assert!((facing_angle(1.0, 0.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!(facing_angle(0.0, 1.0).abs() < 1e-6);

        // 2. Verify `resolve_move` writes `facing_angle(dx, dy)` and `hit_unit` armour arcs
        // (0 front, 1 left, 2 right, 3 rear) align with `(facing.sin(), facing.cos())`.
        let data = GameData::load();
        let w = rifle(&data);
        let wd = data.weapons[w].clone();

        // Check front, rear, and both side arcs around target at (10, 10) when target faces East (+x).
        let target_facing = facing_angle(1.0, 0.0);
        let cases = [
            ((14, 10), 0usize), // Shooter to the East (in front of East-facing target) -> front (0)
            ((6, 10), 3usize),  // Shooter to the West (behind East-facing target)      -> rear (3)
            ((10, 6), 1usize),  // Shooter to the North (-y)                             -> side (1)
            ((10, 14), 2usize), // Shooter to the South (+y)                             -> side (2)
        ];
        for ((sx, sy), expected_loc) in cases {
            let shooter = unit(Side::Alien, sx, sy, w);
            let mut target = unit(Side::Player, 10, 10, w);
            target.facing = target_facing;
            target.armor_cur = [80, 50, 30, 10, 5];
            let before_armour = target.armor_cur;
            let mut b = open_battle(31, vec![target, shooter]);
            let mut ev = Vec::new();
            b.hit_unit(&data, 0, 1, &wd, HitVia::Aimed, &mut ev);
            let loc = ev.iter().find_map(|e| match *e {
                ShotEvent::UnitHit { location, .. } => Some(location),
                _ => None,
            }).expect("expected UnitHit");
            assert_eq!(loc, expected_loc, "shooter at ({}, {}) hit wrong armour arc", sx, sy);
            assert!(b.units[0].armor_cur[expected_loc] < before_armour[expected_loc]);
        }

        // Also confirm walking East via `resolve_move` faces East so an enemy ahead hits FRONT armour.
        let mover = unit(Side::Player, 5, 10, w);
        let enemy = unit(Side::Alien, 12, 10, w);
        let mut b = open_battle(32, vec![mover, enemy]);
        let mev = b.resolve_move(&data, 0, &[(6, 10), (7, 10)]);
        assert_eq!(mev.len(), 2);
        assert!((b.units[0].facing - facing_angle(1.0, 0.0)).abs() < 1e-6);
        let mut sev = Vec::new();
        b.hit_unit(&data, 0, 1, &wd, HitVia::Aimed, &mut sev);
        assert!(sev.iter().any(|e| matches!(*e, ShotEvent::UnitHit { location: 0, .. })));
    }

    #[test]
    pub(super) fn resolve_move_triggers_only_overwatch_reaction_fire_and_stops_on_kill() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Non-overwatch enemies must NEVER reaction-fire or draw from `Dice`.
        let mut mover = unit(Side::Player, 4, 12, w);
        mover.reactions = 10;
        let mut watcher = unit(Side::Alien, 10, 12, w);
        watcher.reactions = 95;
        watcher.overwatch = false;
        let mut b = open_battle(41, vec![mover, watcher]);
        let rolls_before = b.dice.log().len();
        let ev = b.resolve_move(&data, 0, &[(5, 12), (6, 12), (7, 12)]);
        assert_eq!(ev.len(), 3);
        assert!(!ev.iter().any(|e| matches!(e, MoveEvent::ReactionShot { .. })));
        assert_eq!(b.dice.log().len(), rolls_before, "non-overwatch move must draw 0 dice rolls");
        assert_eq!((b.units[0].x, b.units[0].y), (7.0, 12.0));

        // 2. With 3 eligible overwatch reactors (scores 90 > 80 > 70 > mover), even when reactor 1
        // misses (`acc = 1`), reactor 2 still fires (no early-break bug), reactor 1 does not fire
        // twice on the same step (no duplicate-shot bug), and at most 2 reaction shots fire per step.
        let mut mover = unit(Side::Player, 4, 12, w);
        mover.reactions = 10;
        mover.armor_cur = [9999; 5];
        let mut r_low = unit(Side::Alien, 10, 10, w);
        r_low.reactions = 70; r_low.acc = 1; r_low.overwatch = true;
        let mut r_top = unit(Side::Alien, 10, 12, w);
        r_top.reactions = 90; r_top.acc = 1; r_top.overwatch = true;
        let mut r_mid = unit(Side::Alien, 10, 14, w);
        r_mid.reactions = 80; r_mid.acc = 1; r_mid.overwatch = true;
        let mut b = open_battle(42, vec![mover, r_low, r_top, r_mid]);
        let ev = b.resolve_move(&data, 0, &[(5, 12)]);
        let reactors: Vec<usize> = ev.iter().filter_map(|e| match e {
            MoveEvent::ReactionShot { reactor, events, .. } => {
                assert!(events.iter().any(|se| matches!(se, ShotEvent::Fired { mode: ShotMode::Snap, .. })));
                Some(*reactor)
            }
            _ => None,
        }).collect();
        // Unit 2 (reactions 90) fires first, then unit 3 (reactions 80); unit 1 (70) is capped out.
        assert_eq!(reactors, vec![2, 3]);
        assert_eq!(b.reaction_shots, 2);
        assert!(!b.dice.log().is_empty());

        // 3. Killing the mover mid-path stops movement immediately on that square.
        let mut fragile = unit(Side::Player, 4, 12, w);
        fragile.hp = 1;
        fragile.max_hp = 1;
        fragile.reactions = 5;
        let mut sniper = unit(Side::Alien, 9, 12, w);
        sniper.reactions = 95;
        sniper.acc = 200; // guaranteed 100% Snap hit
        sniper.overwatch = true;
        let mut b = open_battle(43, vec![fragile, sniper]);
        let ev = b.resolve_move(&data, 0, &[(5, 12), (6, 12), (7, 12), (8, 12)]);
        assert!(!b.units[0].alive, "mover should have been killed by overwatch sniper");
        assert_eq!((b.units[0].x, b.units[0].y), (5.0, 12.0), "mover must stop on the kill square");
        assert_eq!(ev.last(), Some(&MoveEvent::Stopped { unit: 0, at: (5, 12) }));
        let steps_taken = ev.iter().filter(|e| matches!(e, MoveEvent::Step { .. })).count();
        assert_eq!(steps_taken, 1);

        // 4. Symmetric check: a Player soldier on OVERWATCH shoots a moving Alien too.
        let mut guard = unit(Side::Player, 4, 12, w);
        guard.reactions = 95;
        guard.acc = 200;
        guard.overwatch = true;
        let mut runner = unit(Side::Alien, 9, 12, w);
        runner.hp = 1;
        runner.max_hp = 1;
        runner.reactions = 10;
        let mut b = open_battle(44, vec![guard, runner]);
        let ev = b.resolve_move(&data, 1, &[(8, 12), (7, 12)]);
        assert!(!b.units[1].alive);
        assert_eq!((b.units[1].x, b.units[1].y), (8.0, 12.0));
        assert!(ev.iter().any(|e| matches!(e, MoveEvent::ReactionShot { reactor: 0, mover: 1, .. })));
    }

    #[test]
    pub(super) fn resolve_turn_start_bleed_morale_and_panic_is_window_free() {
        let data = GameData::load();
        let w = rifle(&data);

        // Unit 0: bleeds 2 HP (survives), stands in fire=6, morale 80 -> -8 burn + 15 recovery = 87 (capped <=100, no panic).
        let mut u0 = unit(Side::Player, 5, 5, w);
        u0.hp = 30; u0.max_hp = 40; u0.wounds = 2; u0.morale = 80; u0.tu = 12.0; u0.overwatch = true;
        // Unit 1: morale 95 -> +15 caps at 100 (no panic roll).
        let mut u1 = unit(Side::Player, 8, 5, w);
        u1.morale = 95;
        // Unit 2: fatal bleed (`hp = 2, wounds = 3`) -> dies window-free!
        let mut u2 = unit(Side::Player, 11, 5, w);
        u2.hp = 2; u2.max_hp = 30; u2.wounds = 3; u2.bravery_mod = 5; u2.overwatch = true;
        // Unit 3: Alien on overwatch with 24 TU remaining -> must keep its overwatch & TU during Player turn start!
        let mut alien = unit(Side::Alien, 20, 20, w);
        alien.tu = 24.0; alien.overwatch = true;

        let mut b = open_battle(51, vec![u0, u1, u2, alien]);
        b.tiles[tile_idx(5, 5)].fire = 6;
        let rolls_before = b.dice.log().len();
        let ev = b.resolve_turn_start(&data, Side::Player);

        // Turn advanced, own-side overwatch cleared, opposing alien overwatch & reserved TU untouched.
        assert_eq!(b.turn, 2);
        assert!(!b.units[0].overwatch);
        assert!(b.units[3].overwatch);
        assert_eq!(b.units[3].tu, 24.0);

        // Unit 2 bled out and died; Units 0 and 1 took death morale loss (-10), fire burn (-8 on u0), and +15 recovery.
        assert!(!b.units[2].alive && !b.units[2].overwatch);
        assert!(ev.contains(&TurnEvent::Died { unit: 2 }));
        // u0 HP: 30 - 2 (bleed) - 3 (fire=6 -> burn 3) = 25; morale: 80 - 10 (u2 death) - 8 (fire) + 15 = 77.
        assert_eq!(b.units[0].hp, 25);
        assert_eq!(b.units[0].morale, 77);
        assert!(ev.iter().filter(|e| matches!(e, TurnEvent::FireBurned { unit: 0, .. })).count() == 1);
        // u1 morale: 95 - 10 (u2 death) + 15 = 100 (clamped to 100).
        assert_eq!(b.units[1].morale, 100);
        // Both surviving soldiers have morale >= 50, so zero panic dice were drawn.
        assert_eq!(b.dice.log().len(), rolls_before);

        // Steadying-light check: daytime (`minute_of_day = 600`) -> true; midnight (`0`) alone -> false;
        // midnight inside teammate's flashlight cone -> true.
        assert!(b.unit_in_steadying_light(0));
        b.mission.minute_of_day = 0;
        b.tiles[tile_idx(5, 5)].fire = 0;
        b.units[1].facing = facing_angle(1.0, 0.0); // facing East, away from u0 at (5,5)
        assert!(!b.unit_in_steadying_light(0));
        b.units[1].facing = facing_angle(-1.0, 0.0); // facing West toward u0 at (5,5)
        assert!(b.unit_in_steadying_light(0));

        // Low-morale panic check (`morale < 50` after +15 recovery): start at morale 0 -> recovers to 15
        // (`hold_odds = 30`), guaranteed to trigger `TurnEvent::Panicked` across a handful of turns.
        let mut panicked_any = false;
        for seed in 60..80 {
            let mut shaken = unit(Side::Player, 5, 5, w);
            shaken.morale = 0; // after +15 recovery -> 15 (< 50, hold_odds = 30)
            let foe = unit(Side::Alien, 20, 20, w);
            let mut bp = open_battle(seed, vec![shaken, foe]);
            let tev = bp.resolve_turn_start(&data, Side::Player);
            assert_eq!(bp.dice.log()[0].what, "panic hold");
            assert_eq!(bp.dice.log()[0].odds, Some(30));
            if let Some(TurnEvent::Panicked { unit: 0, kind }) = tev.iter().find(|e| matches!(e, TurnEvent::Panicked { .. })) {
                panicked_any = true;
                assert_eq!(bp.units[0].tu, 0.0);
                assert!(!bp.units[0].overwatch);
                if *kind == PanicKind::Berserk {
                    assert_eq!(bp.units[0].morale, 35); // 15 + 20
                } else {
                    assert_eq!(bp.units[0].morale, 15);
                }
            }
        }
        assert!(panicked_any, "expected panic check to fire when morale < 50");
    }

    #[test]
    pub(super) fn selftest_move_draws_zero_dice_and_preserves_snap_roll_stream() {
        let data = GameData::load();
        let w = rifle(&data);
        let soldier = unit(Side::Player, 5, 12, w);
        let mut alien = unit(Side::Alien, 14, 12, w);
        alien.tu = 0.0;
        alien.overwatch = false;

        let mut b = open_battle(99, vec![soldier.clone(), alien.clone()]);
        let mut b_ref = open_battle(99, vec![Unit { x: 7.0, ..soldier }, alien]);

        let path = b.path_to((5, 12), (7, 12), b.units[0].tu);
        assert_eq!(path, vec![(6, 12), (7, 12)]);
        let mev = b.resolve_move(&data, 0, &path);
        assert_eq!(mev.len(), 2);
        assert!(b.dice.log().is_empty(), "turn-1 self-test move must draw 0 dice rolls");
        assert_eq!((b.units[0].x, b.units[0].y), (7.0, 12.0));

        for _ in 0..4 {
            b.units[0].tu = b.units[0].max_tu;
            b.units[0].ammo = 20;
            b_ref.units[0].tu = b_ref.units[0].max_tu;
            b_ref.units[0].ammo = 20;
            let ev_a = b.resolve_shot(&data, 0, 1, ShotMode::Snap);
            let ev_b = b_ref.resolve_shot(&data, 0, 1, ShotMode::Snap);
            assert_eq!(ev_a, ev_b);
        }
        assert_eq!(b.dice.log().len(), b_ref.dice.log().len());
    }

    #[test]
    pub(super) fn ai_path_toward_approaches_occupied_and_distant_targets() {
        let data = GameData::load();
        let w = rifle(&data);
        // Soldier at (3, 12) (occupied), alien far away at (22, 12) inside an enclosure with a south gap.
        let soldier = unit(Side::Player, 3, 12, w);
        let alien = unit(Side::Alien, 22, 12, w);
        let mut b = open_battle(105, vec![soldier, alien]);
        // Block direct West exit at x=20, y=10..=14 except doorway at (20, 15).
        for y in 10..=14 {
            b.tiles[tile_idx(20, y)].obstacle = 12;
        }
        // `path_to` returns empty because (3, 12) is occupied AND > 24 TU away.
        assert!(b.path_to((22, 12), (3, 12), 24.0).is_empty());
        // `path_toward` routes around the wall via the doorway and returns the prefix affordable in 24 TU.
        let steps = b.path_toward((22, 12), (3, 12), 24.0);
        assert!(!steps.is_empty(), "expected non-empty approach path");
        let mut total = 0.0;
        let mut prev = (22, 12);
        for &st in &steps {
            assert!(b.can_step_between(prev, st.0, st.1));
            total += b.walk_cost(st.0, st.1, prev);
            prev = st;
        }
        assert!(total <= 24.0 + 1e-5);
        // Already adjacent to occupied target: must return empty rather than oscillating sideways.
        assert!(b.path_toward((4, 12), (3, 12), 24.0).is_empty());
    }

    #[test]
    pub(super) fn steadying_light_respects_storm_darkness_and_excludes_mind_controlled_aliens() {
        let data = GameData::load();
        let w = rifle(&data);
        let u0 = unit(Side::Player, 5, 5, w);
        let mut mc_alien = unit(Side::Player, 8, 5, w);
        mc_alien.orig_side = Side::Alien;
        mc_alien.mind_controlled = true;
        mc_alien.facing = facing_angle(-1.0, 0.0); // facing directly toward u0
        let mut b = open_battle(106, vec![u0, mc_alien]);
        b.mission.minute_of_day = 0; // midnight
        // Mind-controlled alien has no Hearth flashlight, so u0 is NOT steadied.
        assert!(!b.unit_in_steadying_light(0));
        assert!(!flashlight_on(&b, 1, 1));
        // Real Hearth soldier facing u0 DOES steady u0.
        b.units[1].orig_side = Side::Player;
        b.units[1].soldier_idx = Some(1);
        b.units[1].mind_controlled = false;
        assert!(b.unit_in_steadying_light(0));

        // Low-sun heavy rain storm (`weather = 1`, `"RAIN STORM"`) drops scene illumination below
        // the `FLASH_SUN_DEG = -2.0` clear-sky threshold even when the sun is slightly above -2 deg.
        b.units[1].facing = facing_angle(1.0, 0.0); // aim flashlight away from u0
        b.mission.lat = 0.0;
        b.mission.lon = 0.0;
        b.mission.month = Month::Mar;
        b.mission.minute_of_day = 362; // ~6:02am solar, sun just above horizon (~0 deg > -2 deg)
        b.weather = 0;
        b.weather_desc = "CLEAR SKIES".into();
        assert!(b.unit_in_steadying_light(0), "clear dawn above -2 deg should count as light");
        b.weather = 1;
        b.weather_desc = "RAIN STORM".into();
        assert!(!b.unit_in_steadying_light(0), "heavy rain storm at low sun should count as dark");
    }

    // ---- Battle rules slice 4 & 5: Reach, creature natural melee, explosions, throws, ground LOF, stun & mind-control finalize ----

    #[test]
    pub(super) fn resolve_reach_refusals_read_rout_panic_and_take_are_window_free() {
        let data = GameData::load();
        let w = rifle(&data);

        let mut user = unit(Side::Player, 4, 10, w);
        user.psi_strength = 80;
        user.psi_skill = 0;
        user.tu = 60.0;
        let mut foe = unit(Side::Alien, 10, 10, w);
        foe.psi_strength = 30;
        let ally = unit(Side::Player, 5, 10, w);
        let mut b = open_battle(201, vec![user, foe, ally]);
        let fx_before = b.fx.0;

        assert_eq!(
            b.resolve_reach(&data, 0, 1, ReachAction::Read),
            vec![ReachEvent::Refused { user: 0, target: 1, action: ReachAction::Read, reason: ReachRefusal::NoSkill }]
        );
        b.units[0].psi_skill = 60;
        assert_eq!(
            b.resolve_reach(&data, 0, 2, ReachAction::Rout),
            vec![ReachEvent::Refused { user: 0, target: 2, action: ReachAction::Rout, reason: ReachRefusal::InvalidTarget }]
        );
        b.tiles[tile_idx(7, 10)].obstacle = 4;
        assert_eq!(
            b.resolve_reach(&data, 0, 1, ReachAction::Take),
            vec![ReachEvent::Refused { user: 0, target: 1, action: ReachAction::Take, reason: ReachRefusal::NoLineOfSight }]
        );
        b.tiles[tile_idx(7, 10)].obstacle = 0;
        b.units[0].tu = 24.0;
        assert_eq!(
            b.resolve_reach(&data, 0, 1, ReachAction::Rout),
            vec![ReachEvent::Refused { user: 0, target: 1, action: ReachAction::Rout, reason: ReachRefusal::NotEnoughTime }]
        );
        assert_eq!(b.units[0].tu, 24.0);
        assert!(b.dice.log().is_empty(), "refused Reach actions must draw 0 dice");
        assert_eq!(b.fx.0, fx_before);

        b.units[0].tu = 60.0;
        b.units[1].hp = 42;
        b.units[1].max_hp = 52;
        b.units[1].tu = 48.0;
        b.units[1].morale = 85;
        let read_ev = b.resolve_reach(&data, 0, 1, ReachAction::Read);
        assert_eq!(b.units[0].tu, 35.0);
        assert_eq!(b.probed_alien, Some(1));
        assert!(b.dice.log().is_empty());
        assert_eq!(
            read_ev,
            vec![ReachEvent::Read {
                user: 0, target: 1, tu_spent: 25, hp: 42, max_hp: 52, tu: 48, morale: 85, psi_strength: 30, weapon: w,
            }]
        );

        let mut saw_rout_panic = false;
        for seed in 210..240 {
            let mut psi_user = unit(Side::Player, 4, 10, w);
            psi_user.psi_strength = 95;
            psi_user.psi_skill = 80;
            let mut target = unit(Side::Alien, 8, 10, w);
            target.psi_strength = 20;
            target.morale = 55;
            let mut br = open_battle(seed, vec![psi_user, target]);
            let fx0 = br.fx.0;
            let rev = br.resolve_reach(&data, 0, 1, ReachAction::Rout);
            assert_eq!(br.fx.0, fx0);
            assert_eq!(br.units[0].tu, 75.0);
            assert_eq!(br.dice.log()[0].what, "reach attack");
            assert_eq!(br.dice.log()[1].what, "panic hold");
            if let ReachEvent::Rout { succeeded: true, morale_drain, morale_left, panic: Some(pkind), .. } = rev[0] {
                saw_rout_panic = true;
                assert!((40..=75).contains(&morale_drain));
                assert_eq!(br.units[1].tu, 0.0);
                if pkind == PanicKind::Berserk {
                    assert_eq!(morale_left, 20);
                } else {
                    assert_eq!(morale_left, 0);
                }
            }
        }
        assert!(saw_rout_panic, "expected Rout below 50 morale to trigger logged panic");

        let mut controller = unit(Side::Player, 4, 10, w);
        controller.psi_strength = 95;
        controller.psi_skill = 80;
        let mut captive = unit(Side::Alien, 7, 10, w);
        captive.psi_strength = 25;
        captive.overwatch = true;
        let mut bt = open_battle(250, vec![controller, captive]);
        let tev = bt.resolve_reach(&data, 0, 1, ReachAction::Take);
        assert!(matches!(tev[0], ReachEvent::Take { succeeded: true, tu_spent: 25, .. }));
        assert_eq!(bt.dice.log().len(), 1);
        assert_eq!(bt.dice.log()[0].what, "reach attack");
        assert_eq!(bt.units[1].side, Side::Player);
        assert!(bt.units[1].mind_controlled);
        assert!(!bt.units[1].overwatch);

        let turn_ev = bt.resolve_turn_start(&data, Side::Alien);
        assert_eq!(bt.units[1].side, Side::Alien);
        assert!(!bt.units[1].mind_controlled);
        assert!(turn_ev.iter().any(|e| matches!(e, TurnEvent::MindControlEnded { unit: 1, morale_left: 70 })));
    }

    #[test]
    pub(super) fn creature_natural_melee_scales_with_ak_melee_and_skips_tender() {
        let data = GameData::load();
        let w = rifle(&data);

        let soldier = unit(Side::Player, 5, 5, w);
        let mut tender = unit(Side::Alien, 6, 5, data.weapons.iter().position(|wd| wd.name == "ARC STYLUS").unwrap());
        tender.alien_kind = 0;
        let mut b_tender = open_battle(301, vec![soldier.clone(), tender]);
        assert!(b_tender.alien_melee_weapon(&data, 1).is_none());
        assert!(b_tender.alien_melee_weapon(&data, 0).is_none());
        let refused = b_tender.resolve_melee(&data, 1, 0);
        assert!(matches!(refused[0], ShotEvent::Refused { shooter: 1, reason: Refusal::NoMode { .. } }));
        assert!(b_tender.dice.log().is_empty());
        assert_eq!(b_tender.units[1].tu, 100.0);

        let nat_idx = data.weapons.iter().position(|wd| wd.name == "NATURAL WEAPON").unwrap();
        let mut gorger = unit(Side::Alien, 8, 5, nat_idx);
        gorger.alien_kind = 7;
        gorger.acc = 130;
        gorger.tu = 70.0;
        gorger.max_tu = 70.0;
        let mut victim = unit(Side::Player, 5, 5, w);
        victim.armor_class = 1;
        victim.armor_cur = [0; 5];

        let mut b = open_battle(302, vec![victim, gorger]);
        let mw = b.alien_melee_weapon(&data, 1).expect("Gorger must have natural melee weapon");
        assert_eq!(mw.cat, Cat::Melee);
        assert_eq!(mw.name, "NATURAL WEAPON");
        assert_eq!(
            b.resolve_melee(&data, 1, 0),
            vec![ShotEvent::Refused { shooter: 1, reason: Refusal::NoLineOfFire }]
        );
        assert!(b.dice.log().is_empty());
        assert_eq!(b.units[1].tu, 70.0);

        b.units[1].x = 6.0;
        b.units[1].y = 6.0;
        let ev = b.resolve_melee(&data, 1, 0);
        assert_eq!(b.units[1].tu, 55.0);
        assert_eq!(b.dice.log()[0].what, "melee");
        assert_eq!(b.dice.log()[1].what, "damage");
        let (raw_roll, dealt) = ev.iter().find_map(|e| match *e {
            ShotEvent::UnitHit { unit: 0, by: 1, roll, damage, stun: false, .. } => Some((roll, damage)),
            _ => None,
        }).expect("expected melee UnitHit");
        assert!((42..=127).contains(&raw_roll));
        assert_eq!(dealt, (raw_roll * 110) / 100);
        assert!(dealt > 33);
    }

    #[test]
    pub(super) fn resolve_explosion_and_throw_handle_scenery_clouds_damage_and_scatter() {
        let data = GameData::load();
        let w = rifle(&data);

        let thrower = unit(Side::Player, 3, 10, w);
        let mut ally = unit(Side::Player, 10, 11, w);
        ally.hp = 200; ally.max_hp = 200; ally.armor_cur = [10, 10, 10, 10, 10];
        let mut enemy = unit(Side::Alien, 10, 10, w);
        enemy.hp = 200; enemy.max_hp = 200; enemy.armor_cur = [0; 5];
        let mut b = open_battle(401, vec![thrower, ally, enemy]);
        b.tiles[tile_idx(10, 10)].obstacle = 4;
        b.tiles[tile_idx(10, 10)].obstacle_hp = 80;
        b.tiles[tile_idx(11, 10)].obstacle = 2;
        b.tiles[tile_idx(11, 10)].obstacle_hp = 40;
        let fx0 = b.fx.0;

        let ex_ev = b.resolve_explosion(&data, 10, 10, 64, 2, Some(0));
        assert_eq!(b.fx.0, fx0);
        assert_eq!(b.tiles[tile_idx(10, 10)].obstacle, 3);
        assert_eq!(b.tiles[tile_idx(11, 10)].obstacle, 0);
        assert!(b.tiles[tile_idx(10, 10)].scorched);
        assert!(b.tiles[tile_idx(10, 10)].smoke > 0);
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::SceneryHit { x: 10, y: 10, change: ObstacleChange::Crumbled, .. })));
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::SceneryHit { x: 11, y: 10, change: ObstacleChange::Destroyed { was: 2 }, .. })));
        assert!(b.units[1].hp < 200 && b.units[2].hp < 200);
        assert!(b.incidents.iter().any(|inc| inc.kind == IncidentKind::FriendlyFire && inc.victim == 1));

        let fire_ev = b.resolve_explosion(&data, 15, 15, 90, 1, None);
        assert!(b.tiles[tile_idx(15, 15)].fire > 0);
        assert!(fire_ev.iter().any(|e| matches!(e, ExplosionEvent::TileCloud { fire_added, .. } if *fire_added > 0)));

        let mut grenadier = unit(Side::Player, 5, 10, w);
        grenadier.grenades = 0;
        grenadier.smoke_grenades = 1;
        grenadier.tu = 80.0;
        grenadier.max_tu = 80.0;
        let foe = unit(Side::Alien, 20, 20, w);
        let mut bt = open_battle(402, vec![grenadier, foe]);

        assert_eq!(
            bt.resolve_throw(&data, 0, 9, 10, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::NoGrenades }]
        );
        bt.units[0].grenades = 2;
        assert_eq!(
            bt.resolve_throw(&data, 0, 18, 10, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::OutOfRange }]
        );
        assert!(bt.dice.log().is_empty());

        bt.units[0].throwing = 0;
        let tev = bt.resolve_throw(&data, 0, 10, 10, false);
        assert_eq!(bt.units[0].grenades, 1);
        assert_eq!(bt.units[0].tu, 60.0);
        assert_eq!(bt.dice.log()[0].what, "throw");
        assert_eq!(bt.dice.log()[1].what, "throw scatter angle");
        match &tev[0] {
            ThrowEvent::Thrown { aimed_at, landed_at, hit, scatter_angle, explosion, .. } => {
                assert!(!*hit);
                assert!(scatter_angle.is_some());
                assert_eq!(*aimed_at, (10, 10));
                assert_ne!(*landed_at, (10, 10));
                assert!(in_bounds(landed_at.0, landed_at.1));
                assert!(matches!(explosion.first(), Some(ExplosionEvent::Detonated { at, .. }) if *at == *landed_at));
            }
            other => panic!("expected ThrowEvent::Thrown, got {:?}", other),
        }

        bt.units[0].throwing = 120;
        let sev = bt.resolve_throw(&data, 0, 9, 10, true);
        assert_eq!(bt.units[0].smoke_grenades, 0);
        assert!(bt.tiles[tile_idx(9, 10)].smoke > 0);
        assert!(matches!(sev[0], ThrowEvent::Thrown { smoke: true, landed_at: (9, 10), hit: true, scatter_angle: None, .. }));
    }

    #[test]
    pub(super) fn resolve_ground_shot_enforces_lof_and_stops_scatter_at_walls() {
        let data = GameData::load();
        let launcher = data.weapons.iter().position(|w| w.name == "AT LAUNCHER").unwrap();

        let mut shooter = unit(Side::Player, 3, 12, launcher);
        shooter.ammo = 1;
        shooter.tu = 100.0;
        shooter.max_tu = 100.0;
        let foe = unit(Side::Alien, 22, 22, launcher);
        let mut b = open_battle(501, vec![shooter, foe]);

        for wall_kind in [4u8, 12u8] {
            b.tiles[tile_idx(6, 12)].obstacle = wall_kind;
            b.tiles[tile_idx(6, 12)].obstacle_hp = 400;
            let ev = b.resolve_ground_shot(&data, 0, 10, 12, ShotMode::Snap);
            assert_eq!(ev, vec![GroundShotEvent::Refused { shooter: 0, reason: Refusal::NoLineOfFire }]);
            assert_eq!(b.units[0].tu, 100.0);
            assert_eq!(b.units[0].ammo, 1);
            assert!(b.dice.log().is_empty());
        }
        b.tiles[tile_idx(6, 12)].obstacle = 0;
        assert_eq!(
            b.resolve_ground_shot(&data, 0, 10, 12, ShotMode::Auto),
            vec![GroundShotEvent::Refused { shooter: 0, reason: Refusal::NoMode { weapon: launcher, mode: ShotMode::Auto } }]
        );

        b.units[0].acc = 220;
        let hit_ev = b.resolve_ground_shot(&data, 0, 10, 12, ShotMode::Aimed);
        assert_eq!(b.units[0].ammo, 0);
        assert_eq!(b.units[0].tu, 26.0);
        assert_eq!(b.dice.log()[0].what, "ground shot");
        assert!(matches!(hit_ev[0], GroundShotEvent::Fired { aimed_at: (10, 12), impact: (10, 12), scatter_angle: None, .. }));
        assert!(b.tiles[tile_idx(10, 12)].scorched);

        let mut rookie = unit(Side::Player, 3, 12, launcher);
        rookie.acc = 0;
        rookie.ammo = 1;
        let mut b_wall = open_battle(502, vec![rookie, unit(Side::Alien, 22, 22, launcher)]);
        let mut stopped_by_hull = false;
        for seed in 510..560 {
            b_wall.dice = Dice::from_seed(seed);
            b_wall.units[0].tu = 100.0;
            b_wall.units[0].ammo = 1;
            for t in &mut b_wall.tiles { t.smoke = 0; }
            for y in 9..=15 {
                b_wall.tiles[tile_idx(9, y)].obstacle = 12;
                b_wall.tiles[tile_idx(9, y)].obstacle_hp = 400;
            }
            let gev = b_wall.resolve_ground_shot(&data, 0, 8, 12, ShotMode::Snap);
            let GroundShotEvent::Fired { impact, scatter_angle, .. } = &gev[0] else {
                panic!("expected GroundShotEvent::Fired");
            };
            assert!(scatter_angle.is_some());
            assert!(impact.0 <= 9, "scattered rocket teleported past hull wall to {:?}", impact);
            if impact.0 == 9 {
                stopped_by_hull = true;
            }
        }
        assert!(stopped_by_hull);

        let mut shooter_cov = unit(Side::Player, 3, 12, launcher);
        shooter_cov.acc = 110;
        let mut b_cov = open_battle(570, vec![shooter_cov, unit(Side::Alien, 22, 22, launcher)]);
        let mut hit_cover = false;
        for _ in 0..40 {
            for t in &mut b_cov.tiles { t.smoke = 0; }
            b_cov.tiles[tile_idx(6, 12)].obstacle = 1;
            b_cov.tiles[tile_idx(6, 12)].obstacle_hp = 500;
            b_cov.units[0].tu = 100.0;
            b_cov.units[0].ammo = 1;
            let cev = b_cov.resolve_ground_shot(&data, 0, 10, 12, ShotMode::Snap);
            let GroundShotEvent::Fired { odds, p0, roll, impact, scatter_angle, .. } = &cev[0] else {
                panic!("expected GroundShotEvent::Fired");
            };
            if *roll >= *odds && *roll < *p0 {
                assert_eq!(*impact, (6, 12));
                assert!(scatter_angle.is_none());
                hit_cover = true;
            }
        }
        assert!(hit_cover);
    }

    #[test]
    pub(super) fn unified_stun_knockout_and_mind_controlled_finalize_protect_soldiers_zero() {
        let data = GameData::load();
        let w = rifle(&data);
        let baton = data.weapons.iter().position(|wd| wd.name == "STUN BATON").unwrap();
        let baton_def = data.weapons[baton].clone();
        let rifle_def = data.weapons[w].clone();

        let mut u_partial = unit(Side::Alien, 6, 5, w);
        u_partial.max_hp = 40;
        u_partial.hp = 10;
        u_partial.stun = 15;
        assert!(!u_partial.is_stun_knockout());

        let killer = unit(Side::Player, 5, 5, w);
        let mut b_lethal = open_battle(601, vec![killer, u_partial]);
        let mut sev = Vec::new();
        b_lethal.hit_unit(&data, 1, 0, &rifle_def, HitVia::Aimed, &mut sev);
        assert!(!b_lethal.units[1].alive);
        assert!(b_lethal.units[1].hp <= 0);
        assert!(sev.contains(&ShotEvent::Died { unit: 1, killer: Some(0), stunned: false, credited: true }));
        b_lethal.phase = Phase::Victory;
        let (_, kills, lost, caps, _) = b_lethal.resolve_post_battle(&mut []);
        assert_eq!((kills, lost, caps.len()), (1, 0, 0));

        let mut u_stunned = unit(Side::Alien, 6, 5, w);
        u_stunned.alien_kind = 2;
        u_stunned.name = "Lash".into();
        u_stunned.max_hp = 40;
        u_stunned.hp = 10;
        u_stunned.stun = 15;
        let mut b_stun = open_battle(602, vec![unit(Side::Player, 5, 5, baton), u_stunned]);
        let mut sev = Vec::new();
        b_stun.hit_unit(&data, 1, 0, &baton_def, HitVia::Aimed, &mut sev);
        assert!(!b_stun.units[1].alive);
        assert!(b_stun.units[1].is_stun_knockout());
        assert!(sev.contains(&ShotEvent::Died { unit: 1, killer: Some(0), stunned: true, credited: true }));

        let mut u_smoke_ko = unit(Side::Alien, 10, 10, w);
        u_smoke_ko.alien_kind = 0;
        u_smoke_ko.name = "Tender".into();
        u_smoke_ko.max_hp = 24;
        u_smoke_ko.hp = 24;
        u_smoke_ko.stun = 20;
        b_stun.units.push(u_smoke_ko);
        let ex = b_stun.resolve_explosion(&data, 10, 10, 48, 5, Some(0));
        assert!(!b_stun.units[2].alive);
        assert!(b_stun.units[2].is_stun_knockout());
        assert!(ex.contains(&ExplosionEvent::UnitDied { unit: 2, killer: Some(0), stunned: true, credited: true }));

        let mut rng = Rng::new(77);
        let mk_soldier = |id: usize, name: &str, hp: i32, rng: &mut Rng| Soldier {
            id,
            name: name.into(),
            look: Look::random(rng),
            stats: Stats::recruit(rng),
            rank: 1,
            missions: 2,
            kills: 3,
            history: SoldierHistory::default(),
            weapon: w,
            ammo: 30,
            spare: 2,
            armor: 0,
            hp,
            stun: 0,
            wounds: 0,
            dead: false,
            wounded_days: 0,
            assigned: true,
            grenades: 2,
            smoke_grenades: 1,
            medkits: 1,
            tu: 55,
            has_knife: true,
            unfed_days: 0,
        };
        let mut soldiers = vec![
            mk_soldier(1, "SGT HARPER", 40, &mut rng),
            mk_soldier(2, "CPL CHEN", 38, &mut rng),
        ];

        let mut bu0 = unit(Side::Player, 4, 5, w);
        bu0.soldier_idx = Some(0); bu0.hp = 32; bu0.max_hp = 40; bu0.ammo = 18; bu0.spare = 1;
        bu0.grenades = 1; bu0.smoke_grenades = 1; bu0.medkits = 1; bu0.kills = 1;

        let mut bu1 = unit(Side::Player, 5, 5, w);
        bu1.soldier_idx = Some(1); bu1.hp = 15; bu1.max_hp = 38; bu1.stun = 42; bu1.alive = false;
        assert!(bu1.is_stun_knockout());

        let mut mc_dead = unit(Side::Player, 12, 5, w);
        mc_dead.orig_side = Side::Alien;
        mc_dead.mind_controlled = true; mc_dead.soldier_idx = Some(0); mc_dead.alien_kind = 4; mc_dead.name = "Regent".into();
        mc_dead.hp = -5; mc_dead.max_hp = 48; mc_dead.alive = false; mc_dead.ammo = 99; mc_dead.kills = 9;

        let mut mc_live = unit(Side::Player, 14, 5, w);
        mc_live.orig_side = Side::Alien;
        mc_live.mind_controlled = true; mc_live.soldier_idx = Some(0); mc_live.alien_kind = 2; mc_live.name = "Lash".into();
        mc_live.hp = 52; mc_live.max_hp = 52; mc_live.alive = true; mc_live.ammo = 99; mc_live.grenades = 0;

        let mut bf = open_battle(603, vec![bu0, bu1, mc_dead, mc_live]);
        bf.phase = Phase::Victory;
        let (victory, kills, lost, live_captured, deployed_survivors) = bf.resolve_post_battle(&mut soldiers);
        assert_eq!(deployed_survivors, vec![0, 1]);
        assert!(victory);
        assert_eq!(kills, 1);
        assert_eq!(lost, 0);
        assert_eq!(live_captured.len(), 1);
        assert_eq!(live_captured[0].kind, 2);
        assert!(!soldiers[0].dead);
        assert_eq!(soldiers[0].hp, 32);
        assert_eq!(soldiers[0].ammo, 18);
        assert_eq!(soldiers[0].grenades, 1);
        assert_eq!(soldiers[0].kills, 4);
        assert!(!soldiers[1].dead);
        assert_eq!(soldiers[1].hp, 15);
        assert_eq!(soldiers[1].stun, 0);
    }

    #[test]
    pub(super) fn carbon_symmetric_reach_take_returns_soldier_to_player_and_preserves_roster() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut soldier = unit(Side::Player, 5, 10, w);
        soldier.soldier_idx = Some(0);
        soldier.psi_strength = 20;
        let mut regent = unit(Side::Alien, 8, 10, w);
        regent.psi_strength = 95;
        regent.psi_skill = 80;

        let mut b = open_battle(701, vec![soldier, regent]);
        let tev = b.resolve_reach(&data, 1, 0, ReachAction::Take);
        assert!(matches!(tev[0], ReachEvent::Take { succeeded: true, .. }));
        assert_eq!(b.units[0].side, Side::Alien);
        assert_eq!(b.units[0].orig_side, Side::Player);
        assert!(b.units[0].mind_controlled);
        assert!(!b.units[0].is_alien_roster());

        let turn_ev = b.resolve_turn_start(&data, Side::Player);
        assert_eq!(b.units[0].side, Side::Player);
        assert!(!b.units[0].mind_controlled);
        assert!(turn_ev.iter().any(|e| matches!(e, TurnEvent::MindControlEnded { unit: 0, morale_left: 70 })));
    }

    #[test]
    pub(super) fn carbon_explosion_protects_craft_hulls_and_applies_underwater_damage_table() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut b = open_battle(702, vec![unit(Side::Player, 2, 2, w), unit(Side::Alien, 20, 20, w)]);
        b.tiles[tile_idx(10, 10)].obstacle = 10; b.tiles[tile_idx(10, 10)].obstacle_hp = 300;
        b.tiles[tile_idx(11, 10)].obstacle = 12; b.tiles[tile_idx(11, 10)].obstacle_hp = 400;
        b.tiles[tile_idx(10, 11)].obstacle = 13; b.tiles[tile_idx(10, 11)].obstacle_hp = 500;
        let ev = b.resolve_explosion(&data, 10, 10, 120, 2, Some(0));
        assert_eq!((b.tiles[tile_idx(10, 10)].obstacle, b.tiles[tile_idx(10, 10)].obstacle_hp), (10, 300));
        assert_eq!((b.tiles[tile_idx(11, 10)].obstacle, b.tiles[tile_idx(11, 10)].obstacle_hp), (12, 400));
        assert_eq!((b.tiles[tile_idx(10, 11)].obstacle, b.tiles[tile_idx(10, 11)].obstacle_hp), (13, 500));
        assert!(ev.iter().any(|e| matches!(e, ExplosionEvent::SceneryHit { kind: 10, change: ObstacleChange::Unbreakable, .. })));

        // Armour class 3 (`Seal`), `dtype = 2` (`Blast`): surface `80%`, underwater `100%` (or test across classes for a guaranteed table diff).
        let diff_class = (0..14u8).find(|&c| damage_modifier(0, 2, c) != damage_modifier(1, 2, c)).expect("expected surface vs water blast diff");
        let mut target_surf = unit(Side::Alien, 10, 10, w);
        target_surf.armor_class = diff_class; target_surf.armor_cur = [0; 5];
        let target_sea = target_surf.clone();
        let mut b_surf = open_battle(703, vec![target_surf]);
        let mut b_sea = open_battle(703, vec![target_sea]);
        b_sea.underwater = true;
        b_surf.resolve_explosion(&data, 10, 10, 80, 2, None);
        b_sea.resolve_explosion(&data, 10, 10, 80, 2, None);
        assert_ne!(b_surf.units[0].hp, b_sea.units[0].hp, "underwater blast must use sea damage_modifier(1, ..)");
    }

    #[test]
    pub(super) fn carbon_throw_blocks_through_sealed_hulls_while_arcing_over_low_cover() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut grenadier = unit(Side::Player, 4, 12, w);
        grenadier.grenades = 2;
        grenadier.throwing = 120;
        let foe = unit(Side::Alien, 20, 20, w);
        let mut b = open_battle(704, vec![grenadier, foe]);

        b.tiles[tile_idx(6, 12)].obstacle = 10;
        assert_eq!(
            b.resolve_throw(&data, 0, 8, 12, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::Blocked }]
        );
        assert_eq!(b.units[0].grenades, 2);
        assert_eq!(b.units[0].tu, 100.0);
        assert!(b.dice.log().is_empty());

        b.tiles[tile_idx(6, 12)].obstacle = 2;
        let ok = b.resolve_throw(&data, 0, 8, 12, false);
        assert!(matches!(ok[0], ThrowEvent::Thrown { landed_at: (8, 12), hit: true, .. }));
        assert_eq!(b.units[0].grenades, 1);
    }

    #[test]
    pub(super) fn carbon_kia_in_nine_soldier_roster_does_not_bleed_into_standby_ninth_soldier_and_records_history() {
        let data = GameData::load();
        let w = rifle(&data);
        let rifle_def = data.weapons[w].clone();
        let mut dice = Dice::from_seed(909);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..9)
            .map(|_| crate::make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        let standby_stats_before = soldiers[8].stats.clone();

        // Deploy indices 0..8 (`soldiers[8]` stays at base on standby).
        let mut units = Vec::new();
        for idx in 0..8 {
            let mut u = unit(Side::Player, 3 + idx as i32, 12, w);
            u.soldier_idx = Some(idx);
            u.hp = soldiers[idx].hp;
            u.max_hp = soldiers[idx].stats.health;
            units.push(u);
        }
        // Add a Lash (`alien_kind = 2`, 1 HP) and kill it with Soldier 0; make Soldier 0 panic once; kill Soldier 2 KIA.
        let mut lash = unit(Side::Alien, 14, 12, w);
        lash.alien_kind = 2;
        lash.hp = 1;
        lash.max_hp = 52;
        units.push(lash);

        let mut b = open_battle(910, units);
        let mut sev = Vec::new();
        b.hit_unit(&data, 8, 0, &rifle_def, HitVia::Aimed, &mut sev);
        assert_eq!(b.units[0].kills, 1);
        assert_eq!(b.units[0].kills_by_kind[2], 1);

        // Force Soldier 0 panic roll (`morale = 0` -> `hold_odds = 0`, guaranteed panic)
        b.units[0].morale = 0;
        assert!(b.resolve_unit_panic(0).is_some());
        assert_eq!(b.units[0].times_panicked, 1);

        // Soldier 2 falls KIA (`hp = 0, alive = false`)
        b.units[2].hp = 0;
        b.units[2].alive = false;
        b.phase = Phase::Victory;

        let (victory, kills, lost, _, deployed_survivors) = b.resolve_post_battle(&mut soldiers);
        assert_eq!((victory, kills, lost), (true, 1, 1));
        assert_eq!(deployed_survivors, vec![0, 1, 3, 4, 5, 6, 7]);

        crate::update_specific_survivors_after_battle(&mut soldiers, &deployed_survivors, true, lost, false);

        // Deployed KIA Soldier 2 recorded `missions == 1` and `dead == true`:
        assert!(soldiers[2].dead);
        assert_eq!(soldiers[2].missions, 1);
        assert_eq!(soldiers[2].history.missions, 1);

        // Deployed Survivor Soldier 0 recorded `missions == 1`, `kills_by_kind[2] == 1`, `times_panicked == 1`, `friends_lost == 1`:
        assert_eq!(soldiers[0].missions, 1);
        assert_eq!(soldiers[0].history.kills_by_kind[2], 1);
        assert_eq!(soldiers[0].history.times_panicked, 1);
        assert_eq!(soldiers[0].history.friends_lost, 1);

        // Standby 9th Soldier (`soldiers[8]`) who never deployed MUST stay at 0 missions, 0 friends_lost, and unchanged stats!
        assert_eq!(soldiers[8].missions, 0);
        assert_eq!(soldiers[8].history.missions, 0);
        assert_eq!(soldiers[8].history.friends_lost, 0);
        assert_eq!(soldiers[8].stats.firing, standby_stats_before.firing);
        assert_eq!(soldiers[8].stats.bravery, standby_stats_before.bravery);
    }

    #[test]
    pub(super) fn withdraw_evacuates_craft_bay_and_moves_outside_and_taken_to_lost_soldiers_without_index_shift() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut dice = Dice::from_seed(1101);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..7)
            .map(|_| crate::make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        for (i, s) in soldiers.iter_mut().enumerate() {
            s.name = format!("SOLDIER_{}", i);
        }
        let s1_id = soldiers[1].id;
        let s3_id = soldiers[3].id;
        let s5_id = soldiers[5].id;
        let s6_id = soldiers[6].id;
        let s0_id = soldiers[0].id;
        let s2_id = soldiers[2].id;
        let s4_id = soldiers[4].id;

        // Deploy indices 0..6 (`soldiers[6]` stays on standby at base):
        // 0: living outside Heron bay at (10, 12) -> LeftBehind
        // 1: living inside Heron bay at (4, 12), wounded (-9 HP, 1 open wound) -> evacuates & gets sickbay rest 5 days
        // 2: living inside Heron bay at (5, 12) BUT mind_controlled by Regent -> Taken
        // 3: KIA (`hp = 0, alive = false`) at (6, 12) -> stays in `soldiers` as `dead = true`
        // 4: stun-unconscious (`hp = 12, stun = 60, alive = false`) inside (3, 12) -> LeftBehind (unconscious, not carried)
        // 5: living on deployment ramp at (8, 13), unhurt -> evacuates with `wounded_days == 0`
        let mut u0 = unit(Side::Player, 10, 12, w);
        u0.soldier_idx = Some(0); u0.hp = soldiers[0].stats.health; u0.max_hp = soldiers[0].stats.health; u0.kills = 2;
        u0.kills_by_kind[1] = 2;

        let mut u1 = unit(Side::Player, 4, 12, w);
        u1.soldier_idx = Some(1); u1.max_hp = soldiers[1].stats.health; u1.hp = (u1.max_hp - 9).max(1); u1.wounds = 1;

        let mut u2 = unit(Side::Alien, 5, 12, w);
        u2.orig_side = Side::Player; u2.mind_controlled = true;
        u2.soldier_idx = Some(2); u2.hp = soldiers[2].stats.health; u2.max_hp = soldiers[2].stats.health;

        let mut u3 = unit(Side::Player, 6, 12, w);
        u3.soldier_idx = Some(3); u3.hp = 0; u3.max_hp = soldiers[3].stats.health; u3.alive = false;

        let mut u4 = unit(Side::Player, 3, 12, w);
        u4.soldier_idx = Some(4); u4.hp = 12; u4.max_hp = soldiers[4].stats.health; u4.stun = u4.max_hp + 10; u4.alive = false;
        assert!(u4.is_stun_knockout());

        let mut u5 = unit(Side::Player, 8, 13, w);
        u5.soldier_idx = Some(5); u5.hp = soldiers[5].stats.health; u5.max_hp = soldiers[5].stats.health;

        let mut regent = unit(Side::Alien, 20, 12, w);
        regent.alien_kind = 4;

        let mut b = open_battle(1102, vec![u0, u1, u2, u3, u4, u5, regent]);
        // Construct Heron hull walls around (1..=6, 10 & 15) and nose (1, 11..=14) to verify evac zone geometry.
        for x in 1..=6 {
            b.tiles[tile_idx(x, 10)].obstacle = 10;
            b.tiles[tile_idx(x, 15)].obstacle = 10;
        }
        for y in 11..=14 {
            b.tiles[tile_idx(1, y)].obstacle = 10;
        }
        assert!(b.is_in_evac_zone(2, 11));
        assert!(b.is_in_evac_zone(8, 14));
        assert!(!b.is_in_evac_zone(1, 12), "nose hull wall is not playable evac zone");
        assert!(!b.is_in_evac_zone(4, 10), "side hull wall is not playable evac zone");
        assert!(!b.is_in_evac_zone(9, 12), "outside ramp is not evac zone");

        let summary = b.resolve_withdraw();
        assert!(b.withdrawn);
        assert_eq!(b.phase, Phase::Defeat);
        assert_eq!(summary.boarded, vec![1, 5]);
        assert_eq!(summary.taken, vec![2]);
        assert_eq!(summary.left_behind, vec![0, 4]);

        let outcome = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(!outcome.victory);
        assert!(outcome.withdrawn);
        assert_eq!(outcome.kia, 1);
        assert_eq!(outcome.lost, 4, "1 KIA + 3 lost alive must count toward 4 total squad losses");
        assert_eq!(outcome.deployed_survivors, vec![1, 5]);
        assert_eq!(
            outcome.lost_alive,
            vec![(0, LostKind::LeftBehind), (2, LostKind::Taken), (4, LostKind::LeftBehind)]
        );

        let mut lost_soldiers = Vec::new();
        crate::apply_post_battle_outcome_to_roster(&mut soldiers, &mut lost_soldiers, &outcome, "CRASH SITE // BURR");

        // 3 lost-alive soldiers moved to `lost_soldiers` in squad order with +1 mission & battle kills preserved:
        assert_eq!(lost_soldiers.len(), 3);
        assert_eq!((lost_soldiers[0].id, lost_soldiers[0].kind, lost_soldiers[0].missions, lost_soldiers[0].kills), (s0_id, LostKind::LeftBehind, 1, 2));
        assert_eq!(lost_soldiers[0].history.kills_by_kind[1], 2);
        assert_eq!(lost_soldiers[0].mission_name, "CRASH SITE // BURR");
        assert_eq!((lost_soldiers[1].id, lost_soldiers[1].kind, lost_soldiers[1].missions), (s2_id, LostKind::Taken, 1));
        assert_eq!((lost_soldiers[2].id, lost_soldiers[2].kind, lost_soldiers[2].missions), (s4_id, LostKind::LeftBehind, 1));

        // Remaining `soldiers` holds [Soldier 1, Soldier 3 (KIA), Soldier 5, Standby Soldier 6] with ZERO index-shift corruption:
        assert_eq!(soldiers.len(), 4);
        assert_eq!(soldiers[0].id, s1_id);
        assert!(!soldiers[0].dead);
        assert_eq!(soldiers[0].missions, 1);
        assert_eq!(soldiers[0].history.friends_lost, 4);
        assert_eq!(soldiers[0].wounded_days, 5, "ceil(9/5) + 1*3 = 2 + 3 = 5 days sickbay rest");

        assert_eq!(soldiers[1].id, s3_id);
        assert!(soldiers[1].dead);
        assert_eq!(soldiers[1].hp, 0);
        assert_eq!(soldiers[1].missions, 1);

        assert_eq!(soldiers[2].id, s5_id);
        assert!(!soldiers[2].dead);
        assert_eq!(soldiers[2].missions, 1);
        assert_eq!(soldiers[2].history.friends_lost, 4);
        assert_eq!(soldiers[2].wounded_days, 0);

        assert_eq!(soldiers[3].id, s6_id);
        assert!(!soldiers[3].dead);
        assert_eq!(soldiers[3].missions, 0, "standby soldier at base must remain untouched");
        assert_eq!(soldiers[3].history.friends_lost, 0);
    }

    #[test]
    pub(super) fn defeat_moves_stun_knockout_soldiers_to_abducted_instead_of_kia() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut dice = Dice::from_seed(1201);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..3)
            .map(|_| crate::make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        let s0_id = soldiers[0].id;
        let s1_id = soldiers[1].id;
        let s2_id = soldiers[2].id;

        // Soldier 0: KIA (`hp = 0, alive = false`)
        let mut u0 = unit(Side::Player, 6, 12, w);
        u0.soldier_idx = Some(0); u0.hp = 0; u0.max_hp = 40; u0.alive = false;
        // Soldier 1: stun-unconscious (`hp = 16 > 0 && stun >= max_hp`) -> Abducted!
        let mut u1 = unit(Side::Player, 7, 12, w);
        u1.soldier_idx = Some(1); u1.hp = 16; u1.max_hp = 38; u1.stun = 40; u1.alive = false;
        assert!(u1.is_stun_knockout());
        // Soldier 2: Reach-taken by enemy Regent (`hp = 30 > 0, mind_controlled = true`) -> Taken!
        let mut u2 = unit(Side::Alien, 9, 12, w);
        u2.orig_side = Side::Player; u2.mind_controlled = true;
        u2.soldier_idx = Some(2); u2.hp = 30; u2.max_hp = 36;

        let foe = unit(Side::Alien, 18, 12, w);
        let mut b = open_battle(1202, vec![u0, u1, u2, foe]);
        b.check_end();
        assert_eq!(b.phase, Phase::Defeat);
        assert!(!b.withdrawn);

        let outcome = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(!outcome.victory);
        assert_eq!(outcome.kia, 1);
        assert_eq!(outcome.lost, 3);
        assert!(outcome.deployed_survivors.is_empty());
        assert_eq!(
            outcome.lost_alive,
            vec![(1, LostKind::Abducted), (2, LostKind::Taken)]
        );

        let mut lost_soldiers = Vec::new();
        crate::apply_post_battle_outcome_to_roster(&mut soldiers, &mut lost_soldiers, &outcome, "LANDED CRAFT // BURR");

        assert_eq!(soldiers.len(), 1, "only KIA soldier stays on main roster for memorial record");
        assert_eq!(soldiers[0].id, s0_id);
        assert!(soldiers[0].dead);
        assert_eq!(soldiers[0].hp, 0);

        assert_eq!(lost_soldiers.len(), 2);
        assert_eq!((lost_soldiers[0].id, lost_soldiers[0].kind, lost_soldiers[0].missions), (s1_id, LostKind::Abducted, 1));
        assert_eq!((lost_soldiers[1].id, lost_soldiers[1].kind, lost_soldiers[1].missions), (s2_id, LostKind::Taken, 1));
    }

    #[test]
    pub(super) fn moon_low_gravity_extends_throw_range_and_slows_debris_while_earth_stays_12() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut thrower = unit(Side::Player, 2, 12, w);
        thrower.grenades = 3;
        thrower.throwing = 90;
        let foe = unit(Side::Alien, 24, 24, w);

        let mut b = open_battle(1301, vec![thrower, foe]);
        assert_eq!(b.mission.kind, MissionKind::Normal);
        assert!((b.mission.gravity - EARTH_GRAVITY).abs() < 1e-6);
        assert!((b.max_throw_range() - 12.0).abs() < 1e-6);

        // On Earth (`gravity = 1.0`), an 18-tile throw `(2, 12) -> (20, 12)` is refused with 0 dice drawn.
        assert_eq!(
            b.resolve_throw(&data, 0, 20, 12, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::OutOfRange }]
        );
        assert_eq!(b.units[0].grenades, 3);
        assert!(b.dice.log().is_empty());

        // Switch to lunar low gravity (`MissionKind::Moon`, `gravity = 0.166`): range extends to `22.0`.
        b.mission.kind = MissionKind::Moon;
        b.mission.gravity = MOON_GRAVITY;
        assert!((b.max_throw_range() - 22.0).abs() < 1e-6);

        let ok = b.resolve_throw(&data, 0, 20, 12, false);
        assert!(matches!(ok[0], ThrowEvent::Thrown { aimed_at: (20, 12), .. }));
        assert_eq!(b.units[0].grenades, 2);

        // Beyond 22.0 tiles (`(2, 12) -> (25, 12)` = 23 tiles) is still refused on the Moon.
        b.units[0].tu = 100.0;
        assert_eq!(
            b.resolve_throw(&data, 0, 25, 12, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::OutOfRange }]
        );

        // Debris downward acceleration scales with `mission.gravity`.
        let mut b_earth = open_battle(1302, Vec::new());
        b_earth.effects.push(Effect::Debris { p: vec3(0.0, 5.0, 0.0), v: vec3(0.0, 0.0, 0.0), color: ui::WHITE, t: 0.0, life: 2.0 });
        let mut b_moon = open_battle(1302, Vec::new());
        b_moon.mission.kind = MissionKind::Moon;
        b_moon.mission.gravity = MOON_GRAVITY;
        b_moon.effects.push(Effect::Debris { p: vec3(0.0, 5.0, 0.0), v: vec3(0.0, 0.0, 0.0), color: ui::WHITE, t: 0.0, life: 2.0 });

        b_earth.update_effects(0.5);
        b_moon.update_effects(0.5);
        let Effect::Debris { v: ve, .. } = b_earth.effects[0] else { panic!("expected debris") };
        let Effect::Debris { v: vm, .. } = b_moon.effects[0] else { panic!("expected debris") };
        assert!((ve.y - (-4.9)).abs() < 1e-4);
        assert!((vm.y - (-9.8 * MOON_GRAVITY * 0.5)).abs() < 1e-4);
        assert!(vm.y > ve.y, "lunar debris must accelerate downward slower than Earth debris");
    }

    #[test]
    pub(super) fn creature_status_maul_spike_dazed_melt_kite_mark_and_zero_dice_hooks() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Maul `spike_intact` initializes `true` only for land kind 3 (`Maul`), never sea kind 3 (`Deacon`) or other kinds.
        assert!(initial_creature_status(false, 3).spike_intact);
        assert!(!initial_creature_status(true, 3).spike_intact);
        for k in 0..=10 {
            if k != 3 {
                assert!(!initial_creature_status(false, k).spike_intact, "land kind {} should not start with Maul spike", k);
            }
        }

        // 2. Build a battle with a player soldier (dazed=2, melt=2, marked_by_kite=true) and all land creatures 0..=10.
        let mut p = unit(Side::Player, 4, 12, w);
        p.max_tu = 60.0;
        p.tu = 60.0;
        p.armor_cur = [10, 8, 1, 5, 12];
        p.status.dazed = 2;
        p.status.melt = 2;
        p.status.marked_by_kite = true;

        let mut units = vec![p];
        for k in 0..=10usize {
            let mut a = unit(Side::Alien, 15 + (k as i32 % 8), 10 + (k as i32 / 8), w);
            a.alien_kind = k;
            a.status = initial_creature_status(false, k);
            units.push(a);
        }
        let mut b = open_battle(1401, units);

        // While `dazed > 0`, `can_overwatch` is suppressed.
        assert!(!b.can_overwatch(&data, 0));

        // Player turn 1 start:
        // - `melt = 2` wears 2 points off `armor_cur[0..4]` -> `[8, 6, 0, 3, 12]` (under-armour `12` untouched) and decays to `1`.
        // - `dazed = 2` halves refilled `60.0` TU -> `30.0` and decays to `1`.
        // - `marked_by_kite` remains `true` until the next Alien turn start.
        b.resolve_turn_start(&data, Side::Player);
        assert_eq!(b.units[0].armor_cur, [8, 6, 0, 3, 12]);
        assert_eq!(b.units[0].status.melt, 1);
        assert!((b.units[0].tu - 30.0).abs() < 1e-5);
        assert_eq!(b.units[0].status.dazed, 1);
        assert!(b.units[0].status.marked_by_kite);
        assert!(!b.can_overwatch(&data, 0));

        // Alien turn start: clears `marked_by_kite = false` on player units and runs all species turn hooks with ZERO dice draws!
        let dice_before = b.dice.log().len();
        b.resolve_turn_start(&data, Side::Alien);
        assert!(!b.units[0].status.marked_by_kite, "Side::Alien turn start must clear marked_by_kite");
        assert_eq!(b.dice.log().len(), dice_before, "Package 1c creature turn hooks must draw zero dice");
        // Tender (`alien_kind == 0`) AI hook stays a zero-dice fall-through, and Kite (`1`) marks visible soldier with zero dice.
        assert!(!b.apply_creature_ai_hook(&data, 1));
        assert_eq!(b.dice.log().len(), dice_before, "Tender AI hook must draw zero dice");
        assert!(!b.apply_creature_ai_hook(&data, 2));
        assert!(b.units[0].status.marked_by_kite, "Kite AI hook must mark visible player target");
        assert_eq!(b.dice.log().len(), dice_before, "Kite mark hook must draw zero dice");
        assert!(b.units[1 + 3].status.spike_intact, "Maul spike_intact must persist across turns");

        // Player turn 2 start:
        // - `melt = 1` wears 1 point off `armor_cur[0..4]` -> `[7, 5, 0, 2, 12]` and decays to `0`.
        // - `dazed = 1` halves refilled `60.0` TU -> `30.0`, decays to `0`, and keeps `dazed_turn = true`
        //   so overwatch remains blocked across the second dazed turn.
        b.resolve_turn_start(&data, Side::Player);
        assert_eq!(b.units[0].armor_cur, [7, 5, 0, 2, 12]);
        assert_eq!(b.units[0].status.melt, 0);
        assert!((b.units[0].tu - 30.0).abs() < 1e-5);
        assert_eq!(b.units[0].status.dazed, 0);
        assert!(b.units[0].status.dazed_turn);
        assert!(!b.can_overwatch(&data, 0), "overwatch must stay suppressed during a turn that began dazed");

        // Player turn 3 start: `melt == 0` and `dazed == 0` clear `dazed_turn`, leave armour at `[7, 5, 0, 2, 12]`,
        // restore full `60.0` TU, and re-enable overwatch.
        b.resolve_turn_start(&data, Side::Player);
        assert_eq!(b.units[0].armor_cur, [7, 5, 0, 2, 12]);
        assert!(!b.units[0].status.dazed_turn);
        assert!((b.units[0].tu - 60.0).abs() < 1e-5);
        assert!(b.can_overwatch(&data, 0), "overwatch must re-enable on the clean turn after daze expires");
    }

    #[test]
    pub(super) fn dazed_one_turn_floors_odd_tu_and_suppresses_reaction_fire_through_dazed_turn() {
        let data = GameData::load();
        let w = rifle(&data);

        let mut guard = unit(Side::Player, 5, 12, w);
        guard.max_tu = 55.0;
        guard.tu = 55.0;
        guard.reactions = 99;
        guard.acc = 200;
        guard.overwatch = true;
        guard.status.dazed = 1;

        let mut runner = unit(Side::Alien, 9, 12, w);
        runner.hp = 40;
        runner.max_hp = 40;
        runner.reactions = 5;

        let mut b = open_battle(1409, vec![guard, runner]);
        assert!(!b.can_overwatch(&data, 0));
        assert_eq!(actions::reaction_score(&b.units[0]), 0);

        // Dazed turn start: odd 55.0 TU halves and floors to 27.0, dazed decrements 1 -> 0,
        // and dazed_turn stays true so OVERWATCH and reaction fire remain suppressed through the ensuing alien turn.
        b.resolve_turn_start(&data, Side::Player);
        assert!((b.units[0].tu - 27.0).abs() < 1e-6);
        assert_eq!(b.units[0].status.dazed, 0);
        assert!(b.units[0].status.dazed_turn);
        assert!(!b.units[0].overwatch);
        assert!(!b.can_overwatch(&data, 0));
        b.toggle_overwatch(&data, 0);
        assert!(!b.units[0].overwatch);
        assert_eq!(actions::reaction_score(&b.units[0]), 0);

        // Even if overwatch flag were set, blocks_overwatch() gives 0 reaction_score during the ensuing Alien turn.
        b.units[0].overwatch = true;
        b.resolve_turn_start(&data, Side::Alien);
        let ev_dazed = b.resolve_move(&data, 1, &[(8, 12), (7, 12)]);
        assert!(
            !ev_dazed.iter().any(|e| matches!(e, MoveEvent::ReactionShot { .. })),
            "1-turn dazed soldier must not fire reaction shots during the opponent turn immediately following the dazed turn"
        );

        // Next Player turn start with dazed == 0 clears dazed_turn, restores 55.0 TU, and re-enables overwatch + reaction fire.
        b.resolve_turn_start(&data, Side::Player);
        assert!(!b.units[0].status.dazed_turn);
        assert!((b.units[0].tu - 55.0).abs() < 1e-6);
        assert!(b.can_overwatch(&data, 0));
        b.toggle_overwatch(&data, 0);
        assert!(b.units[0].overwatch);
        assert!(actions::reaction_score(&b.units[0]) > 0);

        b.resolve_turn_start(&data, Side::Alien);
        let ev_clean = b.resolve_move(&data, 1, &[(6, 12)]);
        assert!(
            ev_clean.iter().any(|e| matches!(e, MoveEvent::ReactionShot { reactor: 0, mover: 1, .. })),
            "soldier must fire reaction shots again once the dazed turn has passed"
        );
    }

    #[test]
    pub(super) fn non_withdrawn_defeat_marks_conscious_stranded_soldiers_left_behind() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut dice = Dice::from_seed(7701);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..4)
            .map(|_| crate::make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        let ids: Vec<usize> = soldiers.iter().map(|s| s.id).collect();

        // s0: KIA
        let mut u0 = unit(Side::Player, 4, 12, w);
        u0.soldier_idx = Some(0);
        u0.hp = 0;
        u0.alive = false;

        // s1: Stun-unconscious -> Abducted
        let mut u1 = unit(Side::Player, 5, 12, w);
        u1.soldier_idx = Some(1);
        u1.hp = 20;
        u1.max_hp = 35;
        u1.stun = 40;
        u1.alive = false;

        // s2: Reach mind-controlled -> Taken
        let mut u2 = unit(Side::Player, 6, 12, w);
        u2.soldier_idx = Some(2);
        u2.hp = 28;
        u2.side = Side::Alien;
        u2.orig_side = Side::Player;
        u2.mind_controlled = true;

        // s3: Conscious & non-taken on a lost field (non-withdrawn Phase::Defeat) -> LeftBehind
        let mut u3 = unit(Side::Player, 3, 12, w);
        u3.soldier_idx = Some(3);
        u3.hp = 31;
        u3.alive = true;

        let foe = unit(Side::Alien, 18, 18, w);
        let mut b = open_battle(1410, vec![u0, u1, u2, u3, foe]);
        b.phase = Phase::Defeat;
        b.withdrawn = false;

        let outcome = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(!outcome.victory);
        assert!(!outcome.withdrawn);
        assert_eq!(outcome.kia, 1);
        assert_eq!(outcome.lost, 4);
        assert!(outcome.deployed_survivors.is_empty(), "non-withdrawn defeat must not return stranded soldiers as deployed_survivors");
        assert_eq!(
            outcome.lost_alive,
            vec![
                (1, LostKind::Abducted),
                (2, LostKind::Taken),
                (3, LostKind::LeftBehind),
            ]
        );

        let mut lost_soldiers = Vec::new();
        crate::apply_post_battle_outcome_to_roster(&mut soldiers, &mut lost_soldiers, &outcome, "TERROR SITE // ASH");
        assert_eq!(soldiers.len(), 1);
        assert_eq!(soldiers[0].id, ids[0]);
        assert!(soldiers[0].dead);
        assert_eq!(lost_soldiers.len(), 3);
        assert_eq!((lost_soldiers[0].id, lost_soldiers[0].kind, lost_soldiers[0].missions), (ids[1], LostKind::Abducted, 1));
        assert_eq!((lost_soldiers[1].id, lost_soldiers[1].kind, lost_soldiers[1].missions), (ids[2], LostKind::Taken, 1));
        assert_eq!((lost_soldiers[2].id, lost_soldiers[2].kind, lost_soldiers[2].missions), (ids[3], LostKind::LeftBehind, 1));
    }

    #[test]
    pub(super) fn fixed_order_tables_preserve_all_existing_indices_and_append_shotgun_and_knife() {
        let data = GameData::load();
        assert_eq!(data.item(0, 0).name, "SERVICE PISTOL");
        assert_eq!(data.item(0, 2).name, "SERVICE RIFLE");
        assert_eq!(data.item(0, 4).name, "HEAVY RIFLE");
        assert_eq!(data.item(0, 5).name, ".50 MAGAZINE");
        assert_eq!(data.item(0, 6).name, "SHOTGUN");
        assert_eq!((data.item(0, 6).acc, data.item(0, 6).tu, data.item(0, 6).weight), ([0, 74, 92], [0, 26, 48], 5));
        assert_eq!(data.item(0, 7).name, "SHOTGUN SHELLS");
        assert_eq!((data.item(0, 7).damage, data.item(0, 7).damage_type, data.item(0, 7).clip_size, data.item(0, 7).weight), (18, 0, 8, 1));
        assert_eq!(data.item(0, 8).name, "MACHINE GUN");
        assert_eq!(data.item(0, 9).name, "7.62 BELT");
        assert_eq!(data.item(0, 10).name, "KNIFE");
        assert_eq!((data.item(0, 10).damage, data.item(0, 10).damage_type, data.item(0, 10).acc, data.item(0, 10).tu, data.item(0, 10).weight), (24, 6, [0, 110, 0], [0, 14, 0], 1));
        assert_eq!(data.item(0, 11).name, "RESERVED");
        assert_eq!(data.item(0, 12).name, "AT LAUNCHER");
        assert_eq!(data.item(0, 58).name, "TRESTLE WRECK");
        assert_eq!(data.item(0, 69).name, "DISABLED TRESTLE");
        assert_eq!(data.item(0, 72).name, "SPINE");
        assert_eq!(data.item(0, 73).name, "GLOW");
        assert_eq!(data.item(0, 74).name, "SLAG");
        assert_eq!(data.item(0, 74).weight, 4);

        assert_eq!(data.weapons.len(), 34);
        for (idx, name) in [
            (0, "SERVICE PISTOL"),
            (1, "SERVICE RIFLE"),
            (2, "HEAVY RIFLE"),
            (13, "STUN BATON"),
            (14, "DIVE PISTOL"),
            (21, "DIVE KNIFE"),
            (29, "IMPLOSION POD"),
            (30, "NATURAL WEAPON"),
            (31, "NATURAL WEAPON (DEEP)"),
            (32, "SHOTGUN"),
            (33, "KNIFE"),
        ] {
            assert_eq!(data.weapons[idx].name, name, "weapon index {} drifted", idx);
        }
        for (idx, wd) in data.weapons.iter().enumerate() {
            assert_eq!(is_shotgun(wd), idx == 32);
        }
    }

    #[test]
    pub(super) fn shotgun_close_quarters_range_dropoff_stray_cap_and_five_pellet_single_shell_resolution() {
        let data = GameData::load();
        let shg_idx = data.weapons.iter().position(|w| w.name == "SHOTGUN").expect("SHOTGUN");
        let shg_def = &data.weapons[shg_idx];
        let rif_idx = rifle(&data);
        let rif_def = &data.weapons[rif_idx];

        assert_eq!(comfortable_range_for_weapon(shg_def), Some(RANGE_SHOTGUN));
        assert_eq!(comfortable_range_for_weapon(rif_def), Some(RANGE_RIFLE));
        for d in 0..=5 {
            assert_eq!(range_penalty_for_weapon(shg_def, d), 0);
        }
        assert_eq!(range_penalty_for_weapon(shg_def, 6), -6);
        assert_eq!(range_penalty_for_weapon(shg_def, 10), -30);
        assert_eq!(range_penalty_for_weapon(shg_def, 15), -60);
        assert_eq!(range_penalty_for_weapon(rif_def, 15), 0);
        assert_eq!(odds_text_for_weapon(74, ShotMode::Snap, shg_def), "74% x5");
        assert_eq!(odds_text_for_weapon(92, ShotMode::Aimed, shg_def), "92% x5");

        let mut shooter = unit(Side::Player, 5, 10, shg_idx);
        shooter.ammo = 8;
        shooter.max_tu = 100.0;
        shooter.tu = 100.0;
        shooter.acc = 80;
        let close_target = unit(Side::Alien, 8, 10, rif_idx);
        let far_target = unit(Side::Alien, 17, 10, rif_idx);
        let mut b = open_battle(2026_1218, vec![shooter, close_target, far_target]);

        let close_odds = b.shot_odds(&data, 0, 1, ShotMode::Snap);
        let far_odds = b.shot_odds(&data, 0, 2, ShotMode::Snap);
        assert_eq!(close_odds.range, 0);
        assert_eq!(far_odds.range, -42);
        assert!(close_odds.percent > far_odds.percent + 30);

        let auto_ev = b.resolve_shot(&data, 0, 1, ShotMode::Auto);
        assert_eq!(auto_ev, vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NoMode { weapon: shg_idx, mode: ShotMode::Auto } }]);
        assert_eq!(b.units[0].ammo, 8);
        assert_eq!(b.dice.log().len(), 0);

        let snap_ev = b.resolve_shot(&data, 0, 1, ShotMode::Snap);
        assert_eq!(b.units[0].ammo, 7, "5-pellet blast must spend 1 shell, not 5");
        assert!((b.units[0].tu - 74.0).abs() < 1e-5);
        assert_eq!(b.shots_fired, 1);
        assert!(b.hits <= b.shots_fired);
        assert!(snap_ev.iter().any(|e| matches!(e, ShotEvent::Fired { rounds: 5, tu_spent: 26, .. })));
        assert_eq!(snap_ev.iter().filter(|e| matches!(e, ShotEvent::Round { .. })).count(), SHOTGUN_PELLETS as usize);

        // Carbon regression: frail 1 HP target killed on pellet 0 still resolves all 5 simultaneously-fired pellets downrange.
        let mut frail = unit(Side::Alien, 7, 10, rif_idx);
        frail.hp = 1;
        frail.max_hp = 1;
        frail.armor_cur = [0; 5];
        let mut b_frail = open_battle(77, vec![b.units[0].clone(), frail]);
        b_frail.units[0].tu = 100.0;
        b_frail.units[0].acc = 120;
        b_frail.tiles[tile_idx(9, 10)].obstacle = 4;
        b_frail.tiles[tile_idx(9, 10)].obstacle_hp = 80;
        let frail_ev = b_frail.resolve_shot(&data, 0, 1, ShotMode::Aimed);
        assert!(!b_frail.units[1].alive);
        assert_eq!(frail_ev.iter().filter(|e| matches!(e, ShotEvent::Round { .. })).count(), SHOTGUN_PELLETS as usize);
        assert_eq!(frail_ev.iter().filter(|e| matches!(e, ShotEvent::UnitHit { unit: 1, .. })).count(), 1);
        assert_eq!(b_frail.shots_fired, 1);
        assert_eq!(b_frail.hits, 1);

        let aimed_far_ev = b.resolve_shot(&data, 0, 2, ShotMode::Aimed);
        assert_eq!(b.units[0].ammo, 6);
        assert_eq!(b.shots_fired, 2);
        for e in &aimed_far_ev {
            if let ShotEvent::Round { outcome: RoundOutcome::Stray { reach, .. }, end, .. } = *e {
                assert_eq!(reach, RANGE_SHOTGUN);
                let dist = (((end.0 - 5).pow(2) + (end.1 - 10).pow(2)) as f32).sqrt().round() as i32;
                assert!(dist <= RANGE_SHOTGUN);
            }
        }
    }

    #[test]
    pub(super) fn knife_sidearm_strikes_adjacent_hostile_for_14pct_tu_zero_ammo_and_refuses_distant_or_unarmed() {
        let data = GameData::load();
        let rif_idx = rifle(&data);
        let knf_idx = data.weapons.iter().position(|w| w.name == "KNIFE").expect("KNIFE");
        let dive_knf_idx = data.weapons.iter().position(|w| w.name == "DIVE KNIFE").expect("DIVE KNIFE");

        let mut s = unit(Side::Player, 10, 10, rif_idx);
        s.has_knife = true;
        s.ammo = 17;
        s.max_tu = 60.0;
        s.tu = 60.0;
        s.acc = 100;

        let mut adj_foe = unit(Side::Alien, 11, 11, rif_idx);
        adj_foe.hp = 120;
        adj_foe.max_hp = 120;
        let dist_foe = unit(Side::Alien, 12, 10, rif_idx);
        let mut b = open_battle(9911, vec![s, adj_foe, dist_foe]);

        assert!(b.can_melee_sidearm(&data, 0));
        assert_eq!(b.melee_tu_cost(&data, 0), Some(tu_cost(60, 14)));

        let far_ev = b.resolve_melee(&data, 0, 2);
        assert_eq!(far_ev, vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NoLineOfFire }]);
        assert_eq!(b.units[0].ammo, 17);
        assert_eq!(b.dice.log().len(), 0);

        let adj_ev = b.resolve_melee(&data, 0, 1);
        assert!(adj_ev.iter().any(|e| matches!(e, ShotEvent::Fired { weapon, tu_spent: 8, rounds: 1, .. } if *weapon == knf_idx)));
        assert_eq!(b.units[0].ammo, 17);
        assert!((b.units[0].tu - 52.0).abs() < 1e-5);
        assert!(b.units[1].hp < 120);
        assert_eq!(b.units[1].stun, 0);

        // Unarmed without sidearm knife -> Refusal::NoMode
        b.units[0].has_knife = false;
        assert!(!b.can_melee_sidearm(&data, 0));
        let no_knf_ev = b.resolve_melee(&data, 0, 1);
        assert_eq!(no_knf_ev, vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NoMode { weapon: rif_idx, mode: ShotMode::Snap } }]);

        // Underwater sidearm uses DIVE KNIFE
        b.underwater = true;
        b.units[0].has_knife = true;
        let sea_ev = b.resolve_melee(&data, 0, 1);
        assert!(sea_ev.iter().any(|e| matches!(e, ShotEvent::Fired { weapon, .. } if *weapon == dive_knf_idx)));
    }

    #[test]
    pub(super) fn battlefield_loot_counts_glow_pools_corpses_wrecks_maul_cinder_slag_and_gorger_meat() {
        let data = GameData::load();
        let rif_idx = rifle(&data);

        let mut p = unit(Side::Player, 4, 12, rif_idx);
        p.has_knife = true;

        let mk_dead_alien = |kind: usize, fullness: u8| {
            let mut a = unit(Side::Alien, 18, 12, rif_idx);
            a.alien_kind = kind;
            a.alive = false;
            a.hp = 0;
            a.status.fullness = fullness;
            a
        };

        // Slain: Maul fullness=0 (1 Slag), Maul fullness=2 (3 Slag), Maul fullness=9 (capped 4 Slag),
        // Cinder fullness=2 (2 Slag), Lathe machine wreck (3 Spine), Gorger (1 Spine + 4 meat),
        // plus 1 stun-captured Tender (excluded from dead corpse/Slag/Spine loot).
        let mut stunned_tender = unit(Side::Alien, 19, 13, rif_idx);
        stunned_tender.alien_kind = 0;
        stunned_tender.alive = false;
        stunned_tender.hp = 20;
        stunned_tender.max_hp = 20;
        stunned_tender.stun = 25;

        let mut b = open_battle(
            4242,
            vec![
                p,
                mk_dead_alien(3, 0),
                mk_dead_alien(3, 2),
                mk_dead_alien(3, 9),
                mk_dead_alien(10, 2),
                mk_dead_alien(6, 0),
                mk_dead_alien(7, 0),
                stunned_tender,
            ],
        );
        b.phase = Phase::Victory;
        b.tiles[tile_idx(12, 12)].pool = 1;
        b.tiles[tile_idx(13, 12)].pool = 2;
        b.tiles[tile_idx(14, 12)].pool = 1;

        let mut rng = Rng::new(55);
        let mut soldiers = vec![Soldier {
            id: 1,
            name: "Operative".into(),
            look: Look::random(&mut rng),
            stats: Stats::recruit(&mut rng),
            rank: 0,
            missions: 0,
            kills: 0,
            history: SoldierHistory::default(),
            weapon: rif_idx,
            ammo: 30,
            spare: 2,
            armor: 0,
            hp: 40,
            stun: 0,
            wounds: 0,
            dead: false,
            wounded_days: 0,
            assigned: true,
            grenades: 2,
            smoke_grenades: 1,
            medkits: 1,
            tu: 60,
            has_knife: false,
            unfed_days: 0,
        }];

        let out = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(out.victory);
        assert!(soldiers[0].has_knife, "returning survivor persists has_knife");
        assert_eq!(out.live_captured.len(), 1);
        assert_eq!(out.loot.pool_tiles_collected, 3);
        assert_eq!(out.loot.glow_or_brine, BASE_CORE_GLOW + 3 * GLOW_PER_POOL_TILE); // 3 + 6 = 9
        // Spine: 4 base wreck + 5 organic corpses (3 Mauls + 1 Cinder + 1 Gorger) * 1 + 1 Lathe wreck * 3 = 12
        assert_eq!(out.loot.spine_or_nacre, 12);
        // Slag: Maul(1 + 3 + 4) + Cinder(2) = 10
        assert_eq!(out.loot.slag, 10);
        assert_eq!(out.loot.gorger_meat, GORGER_MEAT_PER_CORPSE);
        assert_eq!(out.loot.corpses_by_kind[0], 0, "stunned captive must not double-count as dead corpse");
        assert_eq!(out.loot.corpses_by_kind[3], 3);
        assert_eq!(out.loot.corpses_by_kind[6], 1);
        assert_eq!(out.loot.corpses_by_kind[7], 1);
        assert_eq!(out.loot.corpses_by_kind[10], 1);

        // Defeat or WITHDRAW yields zero battlefield loot.
        b.withdrawn = true;
        let withdrawn_out = b.resolve_post_battle_outcome(&mut soldiers);
        assert_eq!(withdrawn_out.loot, BattleLoot::default());
    }

    #[test]
    pub(super) fn non_shotgun_combat_and_bench_preserve_exact_zero_dice_drift() {
        let cfg = crate::bench::BenchConfig {
            battles: 6,
            seed: 2027,
            tier: None,
            underwater: false,
            max_turns: 40,
            out_path: None,
            skill: crate::bench::BenchSkill::Legacy,
            // These numbers are the plain rules; traits move them (see `trait_tests`).
            plain_soldiers: true,
        };
        let rep = crate::bench::run_bench(&cfg);
        assert_eq!(rep.hearth_wins, 6);
        assert_eq!(rep.total_turns, 33);
        assert_eq!(rep.shots_fired, 347);
        assert_eq!(rep.aimed_hits, 89);
        assert_eq!(rep.stray_rounds, 221);
        assert_eq!(rep.overwatch_reaction_shots, 33);
        assert_eq!(rep.cinders_spawned, 2);
        assert_eq!(rep.wild_remaining, 1);
        assert_eq!(rep.maul_spikes_broken, 6);
        assert_eq!(rep.corpses_eaten, 6);
        assert_eq!(rep.radar_reveals, 2);
        assert_eq!(rep.total_logged_rolls, 1121);
        assert!(rep.spine_or_nacre_recovered > 0);
        assert!(rep.glow_or_brine_recovered > 0);

        let sea_cfg = crate::bench::BenchConfig { underwater: true, ..cfg };
        let sea_rep = crate::bench::run_bench(&sea_cfg);
        assert_eq!(sea_rep.hearth_wins, 6);
        assert_eq!(sea_rep.total_turns, 39);
        assert_eq!(sea_rep.shots_fired, 499);
        assert_eq!(sea_rep.aimed_hits, 120);
        assert_eq!(sea_rep.stray_rounds, 357);
        assert_eq!(sea_rep.overwatch_reaction_shots, 83);
        assert_eq!(sea_rep.total_logged_rolls, 1678);
    }

    #[test]
    pub(super) fn package_4a_wild_and_civilian_roster_safety_victory_overwatch_and_reach_expiry() {
        let data = GameData::load();
        let w = rifle(&data);

        // Build a 1-soldier Hearth squad (`soldiers[0]`) plus:
        // - unit 1: dead `Side::Wild` Cinder with `soldier_idx = 0`
        // - unit 2: dead `Side::Civilian` bystander with `soldier_idx = 0`
        // - unit 3: living `Side::Civilian` bystander with `soldier_idx = 0`
        // - unit 4: living `Side::Wild` Cinder (temporarily Reach-taken onto `Side::Player`, `orig_side = Side::Wild`)
        // - unit 5: living `Side::Alien` Tender (`orig_side = Side::Alien`)
        let mut setup_dice = Dice::from_seed(7001);
        let mut next_id = 1usize;
        let mut s0 = crate::make_soldier_with_dice(&mut setup_dice, &mut next_id, &data);
        s0.hp = 40;
        s0.stats.health = 40;
        let mut soldiers = vec![s0];

        let mut p0 = unit(Side::Player, 4, 12, w);
        p0.soldier_idx = Some(0);
        p0.hp = 37;
        p0.max_hp = 40;
        p0.psi_skill = 60;
        p0.psi_strength = 80;

        let mut wild_dead = unit(Side::Wild, 8, 12, 30);
        wild_dead.alien_kind = 10;
        wild_dead.soldier_idx = Some(0);
        wild_dead.hp = 0;
        wild_dead.alive = false;

        let mut civ_dead = unit(Side::Civilian, 9, 12, w);
        civ_dead.soldier_idx = Some(0);
        civ_dead.hp = 0;
        civ_dead.alive = false;

        let mut civ_live = unit(Side::Civilian, 10, 12, w);
        civ_live.soldier_idx = Some(0);
        civ_live.hp = 25;

        let mut wild_taken = unit(Side::Wild, 12, 12, 30);
        wild_taken.alien_kind = 10;
        wild_taken.side = Side::Player;
        wild_taken.orig_side = Side::Wild;
        wild_taken.mind_controlled = true;
        wild_taken.soldier_idx = Some(0);

        let mut alien = unit(Side::Alien, 16, 12, w);
        alien.alien_kind = 0;
        alien.hp = 1;

        let mut b = open_battle(7002, vec![p0, wild_dead, civ_dead, civ_live, wild_taken, alien]);
        assert!(b.units[0].is_hearth_soldier());
        assert!(!b.units[1].is_hearth_soldier() && b.units[1].is_alien_species());
        assert!(!b.units[2].is_hearth_soldier() && b.units[2].is_civilian() && !b.units[2].is_alien_species());
        assert!(!b.units[4].is_hearth_soldier() && b.units[4].is_alien_species());

        // Reach targeting refuses Side::Civilian (`InvalidTarget`) while allowing Side::Wild once back on Wild side.
        let civ_reach = b.resolve_reach(&data, 0, 3, ReachAction::Read);
        assert!(matches!(civ_reach.as_slice(), [ReachEvent::Refused { reason: ReachRefusal::InvalidTarget, .. }]));

        // Reach mind_controlled expiry in `resolve_turn_start(Side::Wild)` restores `Wild -> Wild`.
        let wev = b.resolve_turn_start(&data, Side::Wild);
        assert!(wev.iter().any(|e| matches!(e, TurnEvent::MindControlEnded { unit: 4, .. })));
        assert_eq!(b.units[4].side, Side::Wild);
        assert!(!b.units[4].mind_controlled);

        // Overwatch matrix: Player & Alien react to Wild, neither reacts to Civilian, and Wild/Civilian cannot overwatch.
        assert!(opposes_for_overwatch(Side::Player, Side::Alien));
        assert!(opposes_for_overwatch(Side::Player, Side::Wild));
        assert!(!opposes_for_overwatch(Side::Player, Side::Civilian));
        assert!(opposes_for_overwatch(Side::Alien, Side::Player));
        assert!(opposes_for_overwatch(Side::Alien, Side::Wild));
        assert!(!opposes_for_overwatch(Side::Alien, Side::Civilian));
        assert!(!b.can_overwatch(&data, 3));
        assert!(!b.can_overwatch(&data, 4));

        // Wild AI hunts the nearest living non-Wild unit (unit 3 Civilian is 2 tiles away at (10,12)).
        b.units[4].tu = 76.0;
        let wout = b.resolve_wild_unit_step(&data, 4);
        assert!(wout.handled);
        assert!(!wout.moves.is_empty() || !wout.shots.is_empty());
        assert!(b.units[4].x < 12.0, "Wild Cinder must stalk toward nearest non-Wild unit at (10,12)");

        // Killing the last `Side::Alien` unit triggers `Phase::Victory` even while `Side::Wild` and `Side::Civilian` live.
        let mut kev = Vec::new();
        b.units[5].hp = 0;
        b.kill_unit(5, Some(0), &mut kev);
        b.check_end();
        assert_eq!(b.phase, Phase::Victory);
        assert!(b.units[4].alive && b.units[4].side == Side::Wild);

        // Post-battle resolution touches ONLY `soldiers[0]` for unit 0 (never corrupting `soldiers[0]` from dead civ/wild).
        let post = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(post.victory);
        assert_eq!(post.kia, 0);
        assert_eq!(post.lost, 0);
        assert_eq!(post.deployed_survivors, vec![0]);
        assert!(!soldiers[0].dead);
        assert_eq!(soldiers[0].hp, 37);
        assert_eq!(soldiers[0].missions, 1);

        // Withdraw also ignores non-Hearth civilians and wild units.
        b.phase = Phase::Player;
        b.withdrawn = false;
        let wsum = b.resolve_withdraw();
        assert_eq!(wsum.boarded, vec![0]);
        assert!(wsum.left_behind.is_empty());
        assert!(wsum.taken.is_empty());
    }

    #[test]
    pub(super) fn package_4b1_bloat_death_and_ai_burst_choking_cloud_sight_stun_knockout_and_no_reburst() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Stun-KO on a Bloat does NOT burst; lethal death bursts ONCE with smoke + choke (`10..=15`) in radius 2.5.
        let p = unit(Side::Player, 4, 12, w);
        let mut bloat_stun = unit(Side::Alien, 8, 6, w);
        bloat_stun.alien_kind = 9;
        bloat_stun.hp = 10;
        bloat_stun.max_hp = 60;
        bloat_stun.stun = 60;

        let mut bloat_kill = unit(Side::Alien, 12, 12, w);
        bloat_kill.alien_kind = 9;
        bloat_kill.hp = 1;

        let mut victim = unit(Side::Player, 13, 12, w);
        victim.max_hp = 14;
        victim.hp = 14;

        let mut bloat_ai = unit(Side::Alien, 13, 15, w);
        bloat_ai.alien_kind = 9;
        bloat_ai.tu = 64.0;

        let mut b = open_battle(7101, vec![p, bloat_stun, bloat_kill, victim, bloat_ai]);

        let mut sev_stun = Vec::new();
        b.kill_unit(1, Some(0), &mut sev_stun);
        assert!(!sev_stun.iter().any(|e| matches!(e, ShotEvent::BloatBurst { .. })), "stun-KO Bloat must not burst");
        assert_eq!(b.tiles[tile_idx(8, 6)].choke(), 0);

        let mut sev_kill = Vec::new();
        b.units[2].hp = 0;
        b.kill_unit(2, Some(0), &mut sev_kill);
        assert_eq!(sev_kill.iter().filter(|e| matches!(e, ShotEvent::BloatBurst { .. })).count(), 1);
        assert!(b.units[2].status.burst_done);
        let center = &b.tiles[tile_idx(12, 12)];
        assert_eq!(center.smoke_density(), BLOAT_CLOUD_PEAK);
        assert_eq!(center.choke(), BLOAT_CLOUD_PEAK);
        let adj = &b.tiles[tile_idx(13, 12)];
        assert!((BLOAT_CLOUD_MIN..=BLOAT_CLOUD_PEAK).contains(&adj.smoke_density()));
        assert!((BLOAT_CLOUD_MIN..=BLOAT_CLOUD_PEAK).contains(&adj.choke()));

        // Calling resolve_bloat_burst again is an idempotent no-op (`burst_done == true`).
        assert_eq!(b.resolve_bloat_burst(2, &mut sev_kill), 0);

        // 2. Sight & LOF: `smoke + choke >= 18` blocks LOF between `(4, 12)` and `(16, 12)` through `(12, 12)`.
        assert!(!b.los(4, 12, 16, 12), "dense Bloat cloud (smoke+choke >= 18) must block LOS");

        // Ordinary smoke grenade explosion keeps `choke == 0` on clean tiles.
        let _ = b.resolve_explosion(&data, 5, 5, 48, 5, Some(0));
        assert!(b.tiles[tile_idx(5, 5)].smoke_density() > 0);
        assert_eq!(b.tiles[tile_idx(5, 5)].choke(), 0);

        // 3. Bloat AI approaches victim at `(13, 12)` and triggers adjacent suicide burst!
        let ai_out = b.resolve_creature_ai_step(&data, 4);
        assert!(ai_out.handled);
        assert!(!b.units[4].alive);
        assert!(b.units[4].status.burst_done);
        assert!(ai_out.shots.iter().any(|e| matches!(e, ShotEvent::BloatBurst { .. })));

        // 4. Turn-start choking stun (`TurnEvent::Choked`) accumulates non-lethally and knocks out at `stun >= max_hp`.
        let tev1 = b.resolve_turn_start(&data, Side::Player);
        assert!(tev1.iter().any(|e| matches!(e, TurnEvent::Choked { unit: 3, knocked_out: false, .. })));
        assert!(b.units[3].alive && b.units[3].stun >= CHOKE_STUN_PER_TURN);
        let tev2 = b.resolve_turn_start(&data, Side::Player);
        assert!(tev2.iter().any(|e| matches!(e, TurnEvent::Choked { unit: 3, knocked_out: true, .. })));
        assert!(!b.units[3].alive && b.units[3].is_stun_knockout(), "choked soldier must be knocked unconscious, not killed");
        assert_eq!(b.units[3].hp, 14);
    }

    #[test]
    pub(super) fn package_4b2_kite_zero_dice_mark_non_lethal_daze_and_lash_indirect_spotted_shot() {
        let data = GameData::load();
        let arc_cutter = data.weapons.iter().position(|w| w.name == "ARC CUTTER").expect("ARC CUTTER");

        // Soldier at `(6, 12)`, blocking wall at `(10, 12)` between soldier and Lash at `(14, 12)`,
        // Kite at `(6, 7)` with clear north-south LOS to soldier `(6, 12)`.
        let mut p = unit(Side::Player, 6, 12, rifle(&data));
        p.hp = 200;
        p.max_hp = 200;
        p.max_tu = 60.0;
        p.tu = 60.0;
        p.overwatch = true;

        let mut kite = unit(Side::Alien, 6, 7, arc_cutter);
        kite.alien_kind = 1;
        kite.acc = 100;

        let mut lash = unit(Side::Alien, 14, 12, arc_cutter);
        lash.alien_kind = 2;
        lash.acc = 95;
        lash.tu = 60.0;
        lash.max_tu = 60.0;

        let mut b = open_battle(7201, vec![p, kite, lash]);
        b.tiles[tile_idx(10, 12)].obstacle = 4;
        b.tiles[tile_idx(10, 12)].obstacle_hp = 80;

        // Before Kite marks soldier, Lash is blocked by the solid wall at `(10, 12)`.
        assert!(!b.los(14, 12, 6, 12));
        assert!(b.shot_odds(&data, 2, 0, ShotMode::Aimed).blocked);

        // Kite AI hook marks the soldier with ZERO dice rolls!
        let rolls_before = b.dice.log().len();
        assert!(!b.apply_creature_ai_hook(&data, 1));
        assert_eq!(b.dice.log().len(), rolls_before);
        assert!(b.units[0].status.marked_by_kite);
        assert!(b.is_spotted_by_kite(0));

        // Now Lash has an unblocked spotted shot with `cover == LASH_SPOTTED_PENALTY (-15)`.
        let lash_odds = b.shot_odds(&data, 2, 0, ShotMode::Aimed);
        assert!(!lash_odds.blocked);
        assert_eq!(lash_odds.cover, LASH_SPOTTED_PENALTY);
        assert!(lash_odds.percent > 0);

        // Lash AI fires the indirect spotted shot through the wall!
        let lash_out = b.resolve_creature_ai_step(&data, 2);
        assert!(lash_out.handled);
        assert!(lash_out.shots.iter().any(|e| matches!(e, ShotEvent::Fired { shooter: 2, target: 0, .. })));

        // Kite hit inflicts 0 HP damage and sets `status.dazed >= 1` + clears `overwatch`.
        let mut kev = Vec::new();
        let wdef = data.weapons[arc_cutter].clone();
        let hp_before = b.units[0].hp;
        b.hit_unit(&data, 0, 1, &wdef, HitVia::Aimed, &mut kev);
        assert_eq!(b.units[0].hp, hp_before, "Kite daze pulse must deal 0 lethal HP damage");
        assert_eq!(b.units[0].status.dazed, 1);
        assert!(!b.units[0].overwatch);

        // Popping smoke on the soldier's tile immediately breaks `is_spotted_by_kite` and blocks Lash!
        b.tiles[tile_idx(6, 12)].set_smoke_density(4);
        assert!(!b.is_spotted_by_kite(0));
        assert!(b.shot_odds(&data, 2, 0, ShotMode::Snap).blocked);

        // Clearing smoke restores spot; killing the Kite immediately breaks `is_spotted_by_kite` again!
        b.tiles[tile_idx(6, 12)].set_smoke_density(0);
        assert!(b.is_spotted_by_kite(0));
        let mut die_ev = Vec::new();
        b.units[1].hp = 0;
        b.kill_unit(1, Some(0), &mut die_ev);
        assert!(!b.is_spotted_by_kite(0));
        b.units[2].tu = 60.0;
        let refused = b.resolve_shot(&data, 2, 0, ShotMode::Snap);
        assert!(matches!(refused.as_slice(), [ShotEvent::Refused { reason: Refusal::NoLineOfFire, .. }]));
    }

    #[test]
    pub(super) fn package_4b3_gorger_buried_immunity_zero_dice_footstep_blast_and_radar_scan() {
        let data = GameData::load();
        let w = rifle(&data);

        // Only land Gorger (`(false, 7)`) starts buried; Tender (`0`) and sea Wreath (`(true, 7)`) do NOT.
        assert!(initial_creature_status(false, 7).buried);
        assert!(!initial_creature_status(false, 0).buried);
        assert!(!initial_creature_status(true, 7).buried);

        let mut p = unit(Side::Player, 4, 12, w);
        p.has_scanner = true;
        p.psi_skill = 50;
        p.psi_strength = 70;
        p.has_knife = true;

        let mut g_near = unit(Side::Alien, 11, 12, 30);
        g_near.alien_kind = 7;
        g_near.status = initial_creature_status(false, 7);

        let mut g_far = unit(Side::Alien, 20, 12, 30);
        g_far.alien_kind = 7;
        g_far.status = initial_creature_status(false, 7);

        let mut b = open_battle(7301, vec![p, g_near, g_far]);
        b.compute_visibility();

        // 1. While buried, ranged shot, melee, and Reach all refuse targeting the Gorger.
        assert!(b.shot_odds(&data, 0, 1, ShotMode::Snap).blocked);
        assert!(matches!(b.resolve_shot(&data, 0, 1, ShotMode::Snap).as_slice(), [ShotEvent::Refused { reason: Refusal::NoLineOfFire, .. }]));
        assert!(matches!(b.resolve_reach(&data, 0, 1, ReachAction::Read).as_slice(), [ReachEvent::Refused { reason: ReachRefusal::NoLineOfSight, .. }]));

        // 2. `resolve_radar_scan` costs 15 TU, draws ZERO dice, unburies `g_near` (dist 7 <= 9), and leaves `g_far` (dist 16 > 9) buried.
        let rolls_before = b.dice.log().len();
        let tu_before = b.units[0].tu;
        let revealed = b.resolve_radar_scan(0).expect("scanner must succeed");
        assert_eq!(b.dice.log().len(), rolls_before, "resolve_radar_scan must draw zero dice");
        assert!((b.units[0].tu - (tu_before - RADAR_SCAN_TU as f32)).abs() < 1e-5);
        assert_eq!(revealed, vec![1]);
        assert!(!b.units[1].status.buried);
        assert!(b.tiles[tile_idx(11, 12)].visible && b.tiles[tile_idx(11, 12)].explored);
        assert!(b.units[2].status.buried);

        // 3. Re-bury `g_near` at `(8, 12)` and step soldier from `(4, 12)` to `(6, 12)` (dist 2 <= GORGER_SENSE_RADIUS): unburies with ZERO dice!
        b.units[1].x = 8.0;
        b.units[1].y = 12.0;
        b.units[1].status.buried = true;
        let rolls_move = b.dice.log().len();
        let _ = b.resolve_move(&data, 0, &[(5, 12), (6, 12)]);
        assert_eq!(b.dice.log().len(), rolls_move, "footstep proximity unbury must draw zero dice");
        assert!(!b.units[1].status.buried, "stepping within 2 squares must unbury Gorger");

        // 4. Blast within 1 square of buried `g_far` at `(20, 12)` unburies it!
        let _ = b.resolve_explosion(&data, 19, 12, 50, 2, Some(0));
        assert!(!b.units[2].status.buried, "explosion within 1 square must unbury Gorger");

        // 5. Gorger killing a Hearth soldier in melee increments `status.fullness`.
        b.units[0].x = 7.0;
        b.units[0].y = 12.0;
        b.units[0].hp = 1;
        b.units[0].armor_cur = [0; 5];
        b.units[1].acc = 120;
        b.units[1].tu = 70.0;
        let mev = b.resolve_melee(&data, 1, 0);
        assert!(mev.iter().any(|e| matches!(e, ShotEvent::Died { unit: 0, .. })));
        assert_eq!(b.units[1].status.fullness, 1);
    }

    #[test]
    pub(super) fn package_4b4_maul_rear_and_blast_spike_break_corpse_eating_magma_blast_and_non_capturable() {
        let data = GameData::load();
        let pistol = rifle(&data);

        // Soldier at `(6, 12)` stands directly behind Maul at `(10, 12)` facing East (`+x`, away from soldier -> rear arc `loc == 3`).
        let mut p = unit(Side::Player, 6, 12, pistol);
        p.acc = 120;
        p.tu = 80.0;

        let mut maul = unit(Side::Alien, 10, 12, 30);
        maul.alien_kind = 3;
        maul.hp = 200;
        maul.max_hp = 200;
        maul.armor_cur = [120, 120, 120, 120, 120]; // stops rifle HP damage, testing min-6 rear-arc spike chip!
        maul.facing = facing_angle(1.0, 0.0);
        maul.status = initial_creature_status(false, 3);
        assert!(maul.status.spike_intact);
        assert_eq!(maul.status.spike_hp, MAUL_SPIKE_HP);

        // Stun-unconscious Hearth soldier at `(11, 12)` (`soldier_idx = 1`) to test Maul feeding turning KO into KIA.
        let mut ko_soldier = unit(Side::Player, 11, 12, pistol);
        ko_soldier.soldier_idx = Some(1);
        ko_soldier.hp = 15;
        ko_soldier.max_hp = 30;
        ko_soldier.stun = 30;
        ko_soldier.alive = false;

        let mut b = open_battle(7401, vec![p, maul, ko_soldier]);
        let wdef = data.weapons[pistol].clone();

        // Front hit leaves spike_hp untouched (`18`).
        b.units[1].facing = facing_angle(-1.0, 0.0);
        let mut fev = Vec::new();
        b.hit_unit(&data, 1, 0, &wdef, HitVia::Aimed, &mut fev);
        assert_eq!(b.units[1].status.spike_hp, MAUL_SPIKE_HP);
        assert!(b.units[1].status.spike_intact);

        // Turn Maul away (`facing +x` -> rear arc `loc == 3`): 3 rear-arc hits deal min `6` spike damage each (`18 -> 12 -> 6 -> 0`)!
        b.units[1].facing = facing_angle(1.0, 0.0);
        let mut rev = Vec::new();
        for expected in [12u8, 6u8, 0u8] {
            b.hit_unit(&data, 1, 0, &wdef, HitVia::Aimed, &mut rev);
            assert_eq!(b.units[1].status.spike_hp, expected);
        }
        assert!(rev.iter().any(|e| matches!(e, ShotEvent::SpikeBroken { unit: 1 })));
        assert!(!b.units[1].status.spike_intact);
        assert_eq!(b.units[1].side, Side::Wild);
        assert_eq!(b.units[1].orig_side, Side::Wild);

        // Maul feeds on adjacent stun-KO soldier (`unit 2`): `fullness == 1`, `consumed == true`, `hp == 0` (KIA).
        b.units[1].tu = 52.0;
        assert!(b.resolve_eat_corpse(1, 2));
        assert_eq!(b.units[1].status.fullness, 1);
        assert!(b.units[2].status.consumed);
        assert_eq!(b.units[2].hp, 0);

        // Maul magma blast at `(6, 12)` (`dist = 4 <= MAUL_MAGMA_RANGE = 7`) spends 28 TU and ignites fire (`dtype = 1`).
        let blast_ev = b.resolve_maul_magma_blast(&data, 1, 6, 12);
        assert!(!blast_ev.is_empty());
        assert!(b.tiles[tile_idx(6, 12)].fire > 0);

        // Even if stun-KO'd on Victory, Maul is excluded from `live_captured` and yields corpse + Slag salvage instead;
        // meanwhile the devoured KO soldier (`unit 2`) is recorded as KIA (`dead = true`), NOT a survivor.
        b.units[1].hp = 20;
        b.units[1].stun = 250;
        b.units[1].alive = false;
        b.phase = Phase::Victory;

        let mut s_dice = Dice::from_seed(7402);
        let mut nid = 1usize;
        let s0 = crate::make_soldier_with_dice(&mut s_dice, &mut nid, &data);
        let s1 = crate::make_soldier_with_dice(&mut s_dice, &mut nid, &data);
        let mut roster = vec![s0, s1];
        let post = b.resolve_post_battle_outcome(&mut roster);
        assert!(post.live_captured.is_empty(), "Maul can never be captured alive");
        assert_eq!(post.kills, 1);
        assert_eq!(post.loot.corpses_by_kind[3], 1);
        assert_eq!(post.loot.slag, 2); // empty 1 + fullness 1 = 2 Slag
        assert_eq!(post.kia, 1);
        assert!(roster[1].dead);
        assert_eq!(post.deployed_survivors, vec![0]);
    }

    #[test]
    pub(super) fn package_4b5_cinder_birth_from_full_maul_fire_trail_corpse_growth_and_molten_fire_immunity() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Verify rewritten Cinder `alien_def(false, 10, tier)` stats and `Side::Wild` spawn in `Battle::new_headless`.
        let ak2 = alien_def(&data, false, 10, 2);
        assert_eq!(ak2.name, "Cinder");
        assert_eq!(ak2.hp, 34 + 2 * 4);
        assert_eq!(ak2.tu, 76);
        assert_eq!(ak2.acc, 62);
        assert_eq!(ak2.reactions, 58);
        assert_eq!(ak2.armor, 20);
        assert_eq!(ak2.armor_class, 6);
        assert_eq!(ak2.armor_locs, [22, 20, 20, 18, 12]);
        assert_eq!(ak2.melee, 46);
        assert!((ak2.scale - 0.55).abs() < 1e-5);

        let mut s_dice = Dice::from_seed(7501);
        let mut nid = 1usize;
        let s0 = crate::make_soldier_with_dice(&mut s_dice, &mut nid, &data);
        let spec = MissionSpec {
            name: "CINDER SPAWN CHECK".into(),
            lat: 0.0,
            lon: 0.0,
            underwater: false,
            raid: false,
            biome: 0,
            aliens: vec![0, 10],
            tier: 2,
            site: None,
            reward: 0,
            final_mission: false,
            month: Month::May,
            minute_of_day: 720,
            kind: MissionKind::Normal,
            gravity: EARTH_GRAVITY,
            goal: MissionGoal::EliminateAll,
        };
        let hb = Battle::new_headless(&data, 7501, 1, &[s0], spec, 1);
        let spawned_cinder = hb.units.iter().find(|u| u.is_alien_species() && u.alien_kind == 10).expect("Cinder");
        assert_eq!(spawned_cinder.side, Side::Wild);
        assert_eq!(spawned_cinder.orig_side, Side::Wild);

        // 2. Mid-battle Cinder birth: empty Maul -> 0, fullness 1 -> 1 Cinder, fullness 3 -> 2 Cinders (zero dice).
        let p = unit(Side::Player, 4, 12, w);
        let mut m0 = unit(Side::Alien, 10, 10, 30);
        m0.alien_kind = 3;
        m0.status.fullness = 0;

        let mut m1 = unit(Side::Alien, 12, 12, 30);
        m1.alien_kind = 3;
        m1.status.fullness = 1;

        let mut m3 = unit(Side::Alien, 16, 12, 30);
        m3.alien_kind = 3;
        m3.status.fullness = 3;

        let mut dead_tender = unit(Side::Alien, 14, 12, w);
        dead_tender.alien_kind = 0;
        dead_tender.hp = 0;
        dead_tender.alive = false;

        let mut b = open_battle(7502, vec![p, m0, m1, m3, dead_tender]);
        let rolls_before = b.dice.log().len();
        let mut ev = Vec::new();
        b.units[1].hp = 0;
        b.kill_unit(1, Some(0), &mut ev);
        assert_eq!(b.units.len(), 5, "empty Maul must spawn 0 Cinders");

        b.units[2].hp = 0;
        b.kill_unit(2, Some(0), &mut ev);
        assert_eq!(b.units.len(), 6, "fullness=1 Maul must spawn 1 Cinder");

        b.units[3].hp = 0;
        b.kill_unit(3, Some(0), &mut ev);
        assert_eq!(b.units.len(), 8, "fullness=3 Maul must spawn 2 Cinders");
        assert_eq!(b.dice.log().len(), rolls_before, "Cinder birth must draw zero dice");

        let c_idx = 5usize;
        assert_eq!(b.units[c_idx].side, Side::Wild);
        assert_eq!(b.units[c_idx].orig_side, Side::Wild);
        assert_eq!(b.units[c_idx].alien_kind, 10);
        assert!((b.units[c_idx].tu - CINDER_BIRTH_TU).abs() < 1e-5);

        // 3. Cinder refuses to eat Maul corpses (`unit 2`), leaves `Tile.fire >= 3` as it rolls,
        // devours non-Maul corpse (`unit 4` Tender), grows (`fullness=1, growth=1, +8 HP`), and stays immune to self-burn!
        assert!(!b.can_creature_eat_corpse(c_idx, 2), "Cinder must never eat a Maul corpse");
        assert!(b.can_creature_eat_corpse(c_idx, 4));
        let hp_before = b.units[c_idx].max_hp;
        let _ = b.resolve_move(&data, c_idx, &[(13, 12)]);
        assert!(b.tiles[tile_idx(13, 12)].fire >= CINDER_TRAIL_FIRE);
        assert!(b.resolve_eat_corpse(c_idx, 4));
        assert_eq!(b.units[c_idx].status.fullness, 1);
        assert_eq!(b.units[c_idx].status.growth, 1);
        assert_eq!(b.units[c_idx].max_hp, hp_before + CINDER_GROWTH_HP);
        assert_eq!(b.units[c_idx].alien_kind, 10, "grown Cinder stays a Cinder and never becomes a Maul");

        let wild_tev = b.resolve_turn_start(&data, Side::Wild);
        assert!(!wild_tev.iter().any(|e| matches!(e, TurnEvent::FireBurned { unit, .. } if *unit == c_idx)), "molten Cinder must not burn in its own fire trail");
    }


    #[test]
    pub(super) fn carbon_wave7_owned_scanners_explosion_creature_events_and_wild_bleed_birth_isolation() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Owned scanner allocation limits `has_scanner` to actual base stock (0 -> none, 2 -> first two soldiers).
        let s0 = unit(Side::Player, 3, 12, w);
        let s1 = unit(Side::Player, 4, 12, w);
        let s2 = unit(Side::Player, 5, 12, w);
        let mut gorger = unit(Side::Alien, 8, 12, w);
        gorger.alien_kind = 7;
        gorger.status = initial_creature_status(false, 7);
        let mut b_scan = open_battle(7701, vec![s0, s1, s2, gorger]);
        b_scan.assign_owned_scanners(0);
        assert!(!b_scan.units[0].has_scanner && !b_scan.units[1].has_scanner && !b_scan.units[2].has_scanner);
        assert_eq!(b_scan.resolve_radar_scan(0), Err(Refusal::Empty));
        b_scan.assign_owned_scanners(2);
        assert!(b_scan.units[0].has_scanner && b_scan.units[1].has_scanner && !b_scan.units[2].has_scanner);
        assert_eq!(b_scan.resolve_radar_scan(2), Err(Refusal::Empty));
        assert_eq!(b_scan.resolve_radar_scan(1), Ok(vec![3]));

        // 2. Explosion forwards BloatBurst, SpikeBroken, and CinderSpawned into ExplosionEvent.
        let mut bloat = unit(Side::Alien, 10, 10, w);
        bloat.alien_kind = 9;
        bloat.hp = 5;
        bloat.max_hp = 24;
        let mut maul_spike = unit(Side::Alien, 11, 10, w);
        maul_spike.alien_kind = 3;
        maul_spike.hp = 180;
        maul_spike.max_hp = 180;
        maul_spike.status = initial_creature_status(false, 3);
        maul_spike.status.spike_hp = 4;
        let mut maul_full = unit(Side::Alien, 10, 11, w);
        maul_full.alien_kind = 3;
        maul_full.hp = 4;
        maul_full.max_hp = 90;
        maul_full.status = initial_creature_status(false, 3);
        maul_full.status.fullness = 2;
        let mut b_exp = open_battle(7702, vec![unit(Side::Player, 2, 2, w), bloat, maul_spike, maul_full]);
        let ex_ev = b_exp.resolve_explosion(&data, 10, 10, 90, 2, Some(0));
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::BloatBurst { unit: 1, .. })));
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::SpikeBroken { unit: 2 })));
        assert_eq!(b_exp.units[2].side, Side::Wild);
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::CinderSpawned { parent: 3, .. })));

        // 3. Wild Maul bleeding out at Side::Wild turn start spawns Cinder cleanly without subjecting the newborn Cinder to same-tick choke stun.
        let mut wild_maul = unit(Side::Wild, 12, 12, w);
        wild_maul.orig_side = Side::Wild;
        wild_maul.alien_kind = 3;
        wild_maul.hp = 2;
        wild_maul.wounds = 3;
        wild_maul.status.fullness = 1;
        let mut b_wild = open_battle(7703, vec![unit(Side::Player, 3, 12, w), wild_maul]);
        b_wild.tiles[tile_idx(12, 12)].set_choke(12);
        let tev = b_wild.resolve_turn_start(&data, Side::Wild);
        assert!(tev.contains(&TurnEvent::Died { unit: 1 }));
        assert_eq!(b_wild.units.len(), 3, "bleeding full Maul must calve 1 wild Cinder");
        assert_eq!(b_wild.units[2].alien_kind, 10);
        assert_eq!(b_wild.units[2].stun, 0, "newborn Cinder must not suffer same-tick turn-start choke stun");
        assert!((b_wild.units[2].tu - CINDER_BIRTH_TU).abs() < 1e-5);
    }

    /// A flat land battle for the alien side: two soldiers, then one Brooder beside them, a Regent, a Kite,
    /// a Tender with a grenade, a Tender shut behind a cliff, and one wild Cinder.
    pub(super) fn alien_side_battle(data: &GameData, seed: u64) -> Battle {
        let mut s_dice = Dice::from_seed(seed);
        let mut nid = 1usize;
        let soldiers: Vec<Soldier> = (0..2).map(|_| crate::make_soldier_with_dice(&mut s_dice, &mut nid, data)).collect();
        let spec = MissionSpec {
            name: "ALIEN SIDE".into(), lat: 0.0, lon: 0.0, underwater: false, raid: false, biome: 0,
            aliens: vec![5, 4, 1, 0, 0, 10], tier: 1, site: None, reward: 0, final_mission: false,
            month: Month::May, minute_of_day: 720, kind: MissionKind::Normal, gravity: EARTH_GRAVITY, goal: MissionGoal::EliminateAll,
        };
        let mut b = Battle::new_headless(data, seed, 1, &soldiers, spec, 1);
        for t in b.tiles.iter_mut() {
            t.h = 0;
            t.obstacle = 0;
            t.obstacle_hp = 0;
            t.smoke = 0;
            t.fire = 0;
        }
        let places = [(4, 12), (4, 15), (5, 12), (13, 13), (14, 10), (11, 15), (24, 24), (20, 4)];
        assert_eq!(b.units.len(), places.len());
        for (u, &(x, y)) in b.units.iter_mut().zip(places.iter()) {
            u.x = x as f32;
            u.y = y as f32;
            u.hp = 500;
            u.max_hp = 500;
        }
        b.units[5].grenades = 1;
        // A cliff with one gap hides the last Tender, so it sees nobody and walks.
        for x in 21..TW - 1 { b.tiles[tile_idx(x, 22)].h = 3; }
        for y in 22..TH { b.tiles[tile_idx(21, y)].h = 3; }
        b.compute_visibility();
        b
    }

    pub(super) fn who_and_what(b: &Battle) -> Vec<String> {
        b.dice.log().iter().map(|r| {
            let alien = b.units.iter().any(|u| u.is_alien_species() && u.name == r.who);
            format!("{}: {}", if alien { r.who.as_str() } else { "soldier" }, r.what)
        }).collect()
    }

    #[test]
    pub(super) fn alien_side_step_runs_every_living_alien_once_then_returns_none() {
        let data = GameData::load();
        let mut b = alien_side_battle(&data, 17);
        b.units[3].alive = false; // a dead alien is passed over
        let _ = b.resolve_turn_start(&data, Side::Alien);
        let mut acted = Vec::new();
        let mut wild_starts = 0;
        while let Some(step) = b.resolve_alien_side_step(&data) {
            assert!(acted.len() < 20, "the side must finish");
            match step.unit {
                Some(i) => {
                    assert!(step.done);
                    acted.push(i);
                }
                None => {
                    assert!(step.wild_turn_started);
                    assert_eq!(acted, vec![2, 4, 5, 6], "every alien acts before the wild turn starts");
                    wild_starts += 1;
                }
            }
        }
        assert_eq!(acted, vec![2, 4, 5, 6, 7], "aliens in index order, then the wild Cinder");
        assert_eq!(wild_starts, 1);
        assert_eq!(b.phase, Phase::Alien, "the caller starts the player's turn");
        let rolls = b.dice.log().len();
        assert!(b.resolve_alien_side_step(&data).is_none());
        assert_eq!(b.dice.log().len(), rolls);
    }

    #[test]
    pub(super) fn alien_side_step_draws_the_same_rolls_as_before() {
        let data = GameData::load();
        let mut b = alien_side_battle(&data, 17);
        let _ = b.resolve_turn_start(&data, Side::Alien);
        let _ = b.dice.take_log();
        while b.resolve_alien_side_step(&data).is_some() {}
        // Written from a run of the bench's old copy, made before the two copies became one (W11).
        assert_eq!(who_and_what(&b), [
            "Brooder: melee", "Brooder: damage", "Brooder: wound", "Brooder: wound size",
            "Regent: reach attack", "Regent: alien moves closer", "Regent: alien fires", "Regent: shot", "Regent: stray angle",
            "Kite: alien moves closer",
            "Tender: alien throws grenade", "Tender: throw", "Tender: throw scatter angle", "Tender: blast damage",
            // The Cinder's walk draws reaction shots from the aliens on overwatch.
            "Kite: shot", "Kite: damage", "Tender: shot", "Tender: damage", "Tender: shot", "Tender: stray angle",
            "Cinder: melee",
        ]);
    }

    fn state_of(b: &Battle) -> Vec<(i32, i32, i32, bool, Side, f32, bool)> {
        b.units.iter().map(|u| (u.x as i32, u.y as i32, u.hp, u.alive, u.side, u.tu, u.overwatch)).collect()
    }

    #[test]
    pub(super) fn alien_turn_resolves_without_any_dt() {
        let data = GameData::load();
        let mut b = alien_side_battle(&data, 17);
        let mut plain = alien_side_battle(&data, 17);
        for x in [&mut b, &mut plain] { let _ = x.resolve_turn_start(&data, Side::Alien); }
        let turn = b.turn;
        let mut steps = 0;
        while plain.resolve_alien_side_step(&data).is_some() { steps += 1; }

        b.resolve_alien_side(&data);
        let rolls = b.dice.log().len();
        assert_eq!(rolls, plain.dice.log().len(), "every roll is made before anything is shown");
        let mut shown = 0;
        while b.show_next_ai_frame().is_some() { shown += 1; }
        assert_eq!(shown, steps);
        assert!(b.pending_ai.is_none());
        assert_eq!(b.dice.log().len(), rolls, "showing the turn rolls nothing");
        assert_eq!(state_of(&b), state_of(&plain), "the last frame is the true result");
        assert_eq!(b.reaction_shots, plain.reaction_shots);
        let _ = b.resolve_turn_start(&data, Side::Player);
        assert_eq!((b.phase, b.turn), (Phase::Player, turn + 1));
    }

    #[test]
    pub(super) fn a_later_death_or_walk_is_not_shown_early() {
        let data = GameData::load();
        // The wild Cinder acts last and walks into fire from aliens on overwatch; one hit now kills it.
        let mut b = alien_side_battle(&data, 17);
        let cinder = 7;
        b.units[cinder].hp = 1;
        b.units[cinder].armor_cur = [0; 5];
        let _ = b.resolve_turn_start(&data, Side::Alien);
        let before = state_of(&b);
        b.resolve_alien_side(&data);
        assert_eq!(state_of(&b), before, "nothing has been shown yet");
        // A picture timer that ran during playback is kept when the next step comes in.
        b.units[cinder].anim_phase = 5.0;
        // An order that slips in during playback is replaced by the next step.
        b.units[0].hp = 3;
        let mut last = before.clone();
        while let Some(step) = b.show_next_ai_frame() {
            let now = state_of(&b);
            if step.unit == Some(cinder) {
                assert!(last[cinder].3, "alive until its own step");
                assert!(!b.units[cinder].alive, "dead once its step is shown");
                assert_ne!((now[cinder].0, now[cinder].1), (last[cinder].0, last[cinder].1));
            } else {
                assert!(b.units[cinder].draw_alive());
                assert_eq!(b.units[cinder].draw_xy(), (before[cinder].0 as f32, before[cinder].1 as f32));
                assert_eq!(b.units[cinder].hp, 1);
                assert_ne!(b.units[0].hp, 3);
            }
            assert_eq!(b.units[cinder].anim_phase, 5.0);
            last = now;
        }
        assert!(!last[cinder].3);
    }

    #[test]
    pub(super) fn a_battle_decided_in_the_alien_turn_ends_only_when_shown() {
        let data = GameData::load();
        let mut b = alien_side_battle(&data, 17);
        // Only the Brooder's victim is left, on their last legs, so the squad falls in its step.
        for i in [0, 1] { b.units[i].hp = 1; b.units[i].armor_cur = [0; 5]; }
        b.units[1].alive = false;
        let _ = b.resolve_turn_start(&data, Side::Alien);
        let lines = b.log.len();
        b.resolve_alien_side(&data);
        assert_eq!(b.phase, Phase::Alien);
        assert_eq!(b.log.len(), lines, "the result is not told early");
        assert_eq!(b.alive_players(), 1);
        while b.show_next_ai_frame().is_some() {}
        assert_eq!(b.alive_players(), 0);
        b.check_end();
        assert_eq!(b.phase, Phase::Defeat);
    }

    // ---- Unseen enemies (W13) ----

    /// A soldier at (4, 12), an alien in the open at (8, 12), and one behind a cliff at (12, 16).
    fn half_hidden_battle(data: &GameData) -> Battle {
        let mut b = open_battle(31, vec![
            unit(Side::Player, 4, 12, rifle(data)),
            unit(Side::Alien, 8, 12, 30),
            unit(Side::Alien, 12, 16, 30),
        ]);
        for y in 14..TH { b.tiles[tile_idx(10, y)].h = 3; }
        for x in 10..TW { b.tiles[tile_idx(x, 14)].h = 3; }
        b.compute_visibility();
        b
    }

    #[test]
    pub(super) fn unseen_alien_is_not_seen_by_player_and_seen_one_is() {
        let data = GameData::load();
        let mut b = half_hidden_battle(&data);
        assert!(b.unit_seen_by_player(0) && b.unit_seen_by_player(1) && !b.unit_seen_by_player(2));
        assert_eq!(b.unit_at(12, 16), Some(2));
        assert_eq!(b.seen_unit_at(12, 16), None, "the mouse finds empty ground");
        assert_eq!(b.seen_unit_at(8, 12), Some(1));
        // The same rule for civilians; a unit on our side is always seen, whatever it was born as.
        b.units[2].side = Side::Civilian;
        assert!(!b.unit_seen_by_player(2));
        b.units[2].side = Side::Player;
        assert!(b.unit_seen_by_player(2));
        b.units[2].side = Side::Alien;
        // A walking alien is judged on the square it is drawn on, not the one it ends on.
        b.units[1].x = 12.0;
        b.units[1].y = 17.0;
        b.units[1].vis_pos = Some((8.4, 12.0));
        assert!(b.unit_seen_by_player(1));
        b.units[1].vis_pos = None;
        assert!(!b.unit_seen_by_player(1));
    }

    #[test]
    pub(super) fn an_unseen_unit_does_not_change_the_offered_moves() {
        let data = GameData::load();
        let mut b = half_hidden_battle(&data);
        // Smoke hides an alien on a square the soldier could walk to.
        b.units[2].x = 4.0;
        b.units[2].y = 15.0;
        b.tiles[tile_idx(4, 13)].smoke = 15;
        b.tiles[tile_idx(4, 14)].smoke = 15;
        b.compute_visibility();
        assert!(!b.unit_seen_by_player(2));
        b.refresh_move_tiles();
        assert!(b.move_tiles.contains(&(4, 15)), "a gap in the blue squares would give it away");
        assert!(!b.move_tiles.contains(&(8, 12)), "a seen unit still blocks its square");
        assert!(b.units[2].alive, "planning leaves the units as they were");
        // The rules still know: nobody walks onto it.
        let tu = b.units[0].tu;
        let path = b.plan_as_player(|b| b.path_to((4, 12), (4, 15), tu));
        assert_eq!(path.last(), Some(&(4, 15)));
        let _ = b.resolve_move(&data, 0, &path);
        assert_ne!(b.square_of(0), (4, 15));
    }

    #[test]
    pub(super) fn a_tracer_does_not_point_at_an_unseen_unit() {
        let data = GameData::load();
        let b = half_hidden_battle(&data);
        let on_seen = |p: Vec3| b.tiles[tile_idx((p.x / TILE).round() as i32, (p.z / TILE).round() as i32)].visible;
        let (soldier, open, hidden) = (b.chest_pos(0), b.chest_pos(1), b.chest_pos(2));
        assert_eq!(b.seen_tracer(open, soldier, 1, Some(0)), Some((open, soldier)));
        let (a, z) = b.seen_tracer(hidden, soldier, 2, Some(0)).expect("the last stretch shows");
        assert!(on_seen(a) && z == soldier);
        let (a, z) = b.seen_tracer(open, hidden, 1, Some(2)).expect("the first stretch shows");
        assert!(a == open && on_seen(z));
        assert_eq!(b.seen_tracer(hidden, hidden + vec3(TILE, 0.0, 0.0), 2, None), None);
    }

    #[test]
    pub(super) fn sight_opens_up_as_the_walk_is_shown() {
        let data = GameData::load();
        let mut b = half_hidden_battle(&data);
        // Walking east past the end of a wall brings the alien behind it into view.
        b.units[1].x = 8.0;
        b.units[1].y = 16.0;
        for x in 0..7 { b.tiles[tile_idx(x, 14)].h = 3; }
        b.compute_visibility();
        assert!(!b.unit_seen_by_player(1));
        let _ = b.start_move(&data, 0, &[(5, 12), (6, 12), (7, 12), (8, 12)]);
        assert_eq!(b.square_of(0), (8, 12));
        assert!(!b.unit_seen_by_player(1), "not before the soldier is shown getting there");
        b.units[0].path.clear();
        b.units[0].vis_pos = None;
        b.compute_visibility();
        assert!(b.unit_seen_by_player(1));
    }

    // ---- Traits in battle (W27) ----

    /// Two soldiers with traits on file, deployed against the six creatures of `alien_side_battle`.
    fn trait_battle(data: &GameData) -> (Vec<Soldier>, Battle) {
        let mut dice = Dice::from_seed(27);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..2).map(|_| crate::make_soldier_with_dice(&mut dice, &mut next_id, data)).collect();
        soldiers[0].history.strength = Strength::Loner;
        soldiers[0].history.fear = Fear::Glow;
        soldiers[1].history.strength = Strength::Steady;
        soldiers[1].history.fear = Fear::Fire;
        soldiers[1].history.fear_seen = true;
        soldiers[1].history.earned_traits = vec![EarnedTrait::Deadeye, EarnedTrait::ShellShocked];
        let spec = alien_side_battle(data, 27).mission;
        let b = Battle::new_headless(data, 27, 1, &soldiers, spec, 1);
        (soldiers, b)
    }

    #[test]
    pub(super) fn soldier_units_carry_their_dealt_strength_and_fear() {
        let data = GameData::load();
        let (_, b) = trait_battle(&data);
        let (a, c) = (&b.units[0], &b.units[1]);
        assert_eq!((a.strength, a.fear), (Some(Strength::Loner), Some(Fear::Glow)));
        assert_eq!((a.strength_seen, a.fear_seen), (false, false));
        assert!(a.earned.is_empty());
        assert_eq!((c.strength, c.fear), (Some(Strength::Steady), Some(Fear::Fire)));
        assert_eq!((c.strength_seen, c.fear_seen), (false, true), "what is known already stays known");
        assert_eq!(c.earned, vec![EarnedTrait::Deadeye, EarnedTrait::ShellShocked]);
    }

    #[test]
    pub(super) fn reveal_returns_an_event_once_and_marks_the_unit() {
        let data = GameData::load();
        let (_, mut b) = trait_battle(&data);
        b.units[0].name = "HARPER".into();
        let rolls = b.dice.log().len();
        let ev = b.reveal_strength(0).expect("the first time");
        assert_eq!(ev, TurnEvent::StrengthRevealed { unit: 0, strength: Strength::Loner });
        assert_eq!(b.reveal_line(&ev).as_deref(), Some("HARPER: LONER"));
        assert_eq!((b.units[0].strength_seen, b.units[0].fear_seen), (true, false), "one reveal is not both");
        assert_eq!(b.reveal_strength(0), None);
        let ev = b.reveal_fear(0).expect("the first time");
        assert_eq!(ev, TurnEvent::FearRevealed { unit: 0, fear: Fear::Glow });
        assert_eq!(b.reveal_line(&ev).as_deref(), Some("HARPER: THE GLOW"));
        assert!(b.units[0].fear_seen);
        assert_eq!(b.reveal_fear(0), None);
        // Seen in an earlier battle: nothing new to report.
        assert_eq!(b.reveal_fear(1), None);
        assert_eq!(b.reveal_strength(999), None);
        assert_eq!(b.dice.log().len(), rolls, "a reveal rolls nothing");
    }

    #[test]
    pub(super) fn seen_marks_are_written_back_after_the_battle() {
        let data = GameData::load();
        let (mut soldiers, mut b) = trait_battle(&data);
        assert!(b.reveal_strength(0).is_some());
        // A soldier who dies still takes what was learned to their file.
        assert!(b.reveal_strength(1).is_some());
        b.units[1].hp = 0;
        b.units[1].alive = false;
        // A mark on file is never turned off, whatever the unit says.
        b.units[1].fear_seen = false;
        let _ = b.resolve_post_battle_outcome(&mut soldiers);
        assert_eq!((soldiers[0].display_strength(), soldiers[0].display_fear()), ("LONER", "UNKNOWN"));
        assert!(soldiers[1].dead);
        assert_eq!((soldiers[1].display_strength(), soldiers[1].display_fear()), ("STEADY", "FIRE"));
    }

    #[test]
    pub(super) fn aliens_and_civilians_carry_no_traits() {
        let data = GameData::load();
        let (_, mut b) = trait_battle(&data);
        b.units.push(unit(Side::Civilian, 2, 2, 0));
        // A Cinder born in battle.
        let mut maul = unit(Side::Alien, 12, 12, 30);
        maul.alien_kind = 3;
        b.units.push(maul);
        let born_from = b.units.len() - 1;
        b.units[born_from].alive = false;
        b.units[born_from].status.fullness = 1;
        for t in b.tiles.iter_mut() { t.h = 0; t.obstacle = 0; }
        b.spawn_cinders_from_maul(born_from, &mut Vec::new());
        assert!(b.units.len() > born_from + 1, "a Cinder was born");
        for i in 2..b.units.len() {
            let u = &b.units[i];
            assert!((u.strength, u.fear) == (None, None) && u.earned.is_empty(), "{}", u.name);
            assert_eq!((b.reveal_strength(i), b.reveal_fear(i)), (None, None));
            assert!(!b.units[i].strength_seen && !b.units[i].fear_seen);
        }
    }
}
