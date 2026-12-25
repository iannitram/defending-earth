#![allow(dead_code)]
use macroquad::prelude::*;
use std::env;

mod data;
mod dice;
mod globe;
mod ui;
mod base;
mod tactical;
mod dogfight;
mod audio;
mod sky;
mod gfx;
mod fx_lights;
mod bench;
mod debrief_ui;
mod pool;
pub mod model;
pub use fx_lights::{FX_FIRE, FX_GLOW};

// Package 2c/2d & Package 5a named economy, hunger, scrubbing, and infection constants (tuned via `--bench`).
pub const SLAG_SELL_PRICE: i64 = 22_000;
pub const STARTING_BASE_MEALS: i32 = 240;
pub const MEAL_RESUPPLY_BATCH: i32 = 120;
pub const MEAL_COST_PER_UNIT: i64 = 50;
pub const SCRUB_COST_PER_POINT: i64 = 400;
pub const INFECTION_PER_DERIVED_ITEM: i32 = 8;
pub const INFECTION_FLOOR_ONCE_INFECTED: i32 = 1;
pub const INFECTION_LOW_RISK_MIN: i32 = 20;
pub const INFECTION_HIGH_RISK_MIN: i32 = 70;
pub const LOW_RISK_SABOTAGE_DAILY_ODDS: i32 = 25;

use data::*;
use dice::{Dice, Roll};
use globe::{Globe, ZoomDir};
use ui::{Ui, BG, PANEL, PANEL_2, CYAN, CYAN_DIM, AMBER, TEXT, DIM, Btn, button, panel, glow, wrap, bar, vignette, scanlines};
use dogfight::DogfightState;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen { Title, Pool, CampaignSelect, SituationMap, Base, Editor, Tactical, Debrief, Event, End, AssemblyReport, Dogfight }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SiteKind { Crash, Landed, Raid, Underwater, AlienBase, Final, BaseDefense }

#[derive(Clone)]
pub struct Site {
    pub id: usize,
    pub name: String,
    pub lat: f32,
    pub lon: f32,
    pub kind: SiteKind,
    pub underwater: bool,
    pub raid: bool,
    pub expires: i32,
    pub aliens: Vec<u8>,
    pub tier: u32,
    pub reward: i64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UfoKind { Spore, Burr, Thorn, Rhizome, Taproot }

#[derive(Clone)]
pub struct Ufo {
    pub id: usize,
    pub lat: f32,
    pub lon: f32,
    pub target_lat: f32,
    pub target_lon: f32,
    pub kind: UfoKind,
    pub underwater: bool,
    pub hp: i32,
    pub timer: i32,
    pub detected: bool,
    pub raid: bool,
    pub speed: f32,
}

#[derive(Clone, Debug)]
pub struct BaseFacility {
    pub ftype: FacilityType,
    pub x: usize,
    pub y: usize,
    pub days_left: i32,
    pub disabled_days: i32,
}

#[derive(Clone, Debug)]
pub struct CraftInstance {
    pub name: String,
    pub ctype: CraftType,
    pub ready: bool,
    pub grounded_days: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub fuel: i32,
    pub max_fuel: i32,
    pub weapons: [Option<CraftWeaponType>; 2],
    pub ammo: [i32; 2],
}

#[derive(Clone, Debug)]
pub struct ActiveResearch {
    pub tech_id: String,
    pub scientists: i32,
    pub progress: i32,
    pub total_points: i32,
}

#[derive(Clone, Debug)]
pub struct ActiveProduction {
    pub blueprint_id: String,
    pub engineers: i32,
    pub progress: i32,
    pub total_hours: i32,
}

#[derive(Clone)]
pub struct Base {
    pub name: String,
    pub lat: f32,
    pub lon: f32,
    pub water: bool,
    pub radar: f32,
    pub facilities: Vec<BaseFacility>,
    pub grid: [[Option<usize>; 6]; 6],
    pub craft: Vec<CraftInstance>,
    pub scientists: i32,
    pub engineers: i32,
    pub active_research: Option<ActiveResearch>,
    pub active_production: Option<ActiveProduction>,
    pub lattice: i32,
    pub electrolyte: i32,
    pub slag: i32,
    pub nacre: i32,
    pub brine: i32,
    pub meals: i32,
    pub gorger_meat: i32,
    pub infection: i32,
    pub captured_aliens: Vec<CapturedAlienSpec>,
    pub items: Vec<(String, i32)>,
}

impl Base {
    pub fn add_item(&mut self, id: &str, count: i32) {
        if let Some(entry) = self.items.iter_mut().find(|(name, _)| name == id) {
            entry.1 += count;
        } else {
            self.items.push((id.to_string(), count));
        }
    }

    pub fn remove_item(&mut self, id: &str, count: i32) -> bool {
        if let Some(entry) = self.items.iter_mut().find(|(name, _)| name == id) {
            if entry.1 >= count {
                entry.1 -= count;
                return true;
            }
        }
        false
    }

    pub fn item_count(&self, id: &str) -> i32 {
        self.items.iter().find(|(name, _)| name == id).map(|(_, c)| *c).unwrap_or(0)
    }

    pub fn new(name: String, lat: f32, lon: f32, water: bool) -> Self {
        let mut b = Self {
            name, lat, lon, water, radar: 1.0,
            facilities: Vec::new(),
            grid: [[None; 6]; 6],
            craft: Vec::new(),
            scientists: 10,
            engineers: 10,
            active_research: None,
            active_production: None,
            lattice: if water { 0 } else { 30 },
            electrolyte: if water { 0 } else { 15 },
            slag: 0,
            nacre: if water { 30 } else { 0 },
            brine: if water { 15 } else { 0 },
            meals: STARTING_BASE_MEALS,
            gorger_meat: 0,
            infection: 0,
            captured_aliens: Vec::new(),
            items: if water {
                vec![
                    ("DIVE RIFLE".into(), 10),
                    ("RIFLE BOLTS".into(), 24),
                    ("HEAVY DIVE RIFLE".into(), 4),
                    ("HEAVY BOLTS".into(), 12),
                    ("DIVE CHARGE".into(), 12),
                    ("TRAUMA KIT".into(), 6),
                ]
            } else {
                vec![
                    ("SERVICE RIFLE".into(), 12),
                    ("5.56 MAGAZINE".into(), 30),
                    ("SERVICE PISTOL".into(), 6),
                    ("9MM MAGAZINE".into(), 18),
                    ("SHOTGUN".into(), 4),
                    ("SHOTGUN SHELLS".into(), 16),
                    ("KNIFE".into(), 8),
                    ("HEAVY RIFLE".into(), 3),
                    (".50 MAGAZINE".into(), 10),
                    ("FRAG GRENADE".into(), 16),
                    ("SMOKE GRENADE".into(), 10),
                    ("TRAUMA KIT".into(), 8),
                ]
            },
        };
        // Standard starting base facilities
        b.add_facility_direct(FacilityType::Entry, 2, 2, 0);
        b.add_facility_direct(FacilityType::Hangar, 0, 0, 0);
        b.add_facility_direct(FacilityType::Hangar, 4, 0, 0);
        b.add_facility_direct(FacilityType::Barracks, 2, 3, 0);
        b.add_facility_direct(FacilityType::SupplyBay, 2, 1, 0);
        b.add_facility_direct(FacilityType::Laboratory, 1, 2, 0);
        b.add_facility_direct(FacilityType::Workshop, 3, 2, 0);
        b.add_facility_direct(FacilityType::SearchSensor, 3, 3, 0);
        b.add_facility_direct(FacilityType::MessHall, 1, 3, 0);

        if water {
            b.craft.push(CraftInstance {
                name: "SKUA-1".into(),
                ctype: CraftType::Skua,
                ready: true,
                grounded_days: 0,
                hp: 125, max_hp: 125,
                fuel: 850, max_fuel: 850,
                weapons: [Some(CraftWeaponType::LightTorpedo), Some(CraftWeaponType::HeavyTorpedo)],
                ammo: [8, 4],
            });
            b.craft.push(CraftInstance {
                name: "GANNET-1".into(),
                ctype: CraftType::Gannet,
                ready: true,
                grounded_days: 0,
                hp: 150, max_hp: 150,
                fuel: 1500, max_fuel: 1500,
                weapons: [None, None],
                ammo: [0, 0],
            });
        } else {
            b.craft.push(CraftInstance {
                name: "SWIFT-1".into(),
                ctype: CraftType::Swift,
                ready: true,
                grounded_days: 0,
                hp: 110, max_hp: 110,
                fuel: 900, max_fuel: 900,
                weapons: [Some(CraftWeaponType::ShortRangeMissile), Some(CraftWeaponType::LongRangeMissile)],
                ammo: [6, 4],
            });
            b.craft.push(CraftInstance {
                name: "HERON-1".into(),
                ctype: CraftType::Heron,
                ready: true,
                grounded_days: 0,
                hp: 140, max_hp: 140,
                fuel: 1600, max_fuel: 1600,
                weapons: [None, None],
                ammo: [0, 0],
            });
        }
        b
    }

    pub fn add_facility_direct(&mut self, ftype: FacilityType, x: usize, y: usize, days: i32) {
        let def = facility_def(ftype);
        let idx = self.facilities.len();
        self.facilities.push(BaseFacility { ftype, x, y, days_left: days, disabled_days: 0 });
        for dy in 0..def.size {
            for dx in 0..def.size {
                if x + dx < 6 && y + dy < 6 {
                    self.grid[y + dy][x + dx] = Some(idx);
                }
            }
        }
    }

    pub fn holding_cap(&self) -> usize {
        self.facilities.iter().filter(|f| f.ftype == FacilityType::Holding && f.days_left == 0 && f.disabled_days == 0).count() * 8
    }

    /// Number of unstudied live captives currently occupying holding cells.
    pub fn live_captive_count(&self) -> usize {
        self.captured_aliens.iter().filter(|a| !a.studied).count()
    }

    /// True when at least one unstudied live captive matches `species_upper`.
    pub fn has_live_captive_matching(&self, species_upper: &str) -> bool {
        self.captured_aliens
            .iter()
            .any(|a| !a.studied && a.name.to_uppercase().contains(species_upper))
    }

    /// Admits new live captives up to remaining holding capacity, returning `(admitted, lost)`.
    pub fn admit_live_captives(&mut self, incoming: Vec<CapturedAlienSpec>) -> (usize, usize) {
        let cap = self.holding_cap();
        let current = self.live_captive_count();
        let free_slots = cap.saturating_sub(current);
        let mut admitted = 0;
        let mut lost = 0;
        for mut alien in incoming {
            alien.studied = false;
            if admitted < free_slots {
                self.captured_aliens.push(alien);
                admitted += 1;
            } else {
                lost += 1;
            }
        }
        (admitted, lost)
    }

    /// Consumes and removes one unstudied captive matching `species_upper` when a `STUDY_*` topic finishes.
    pub fn consume_studied_captive(&mut self, species_upper: &str) -> bool {
        if let Some(pos) = self
            .captured_aliens
            .iter()
            .position(|a| !a.studied && a.name.to_uppercase().contains(species_upper))
        {
            self.captured_aliens.remove(pos);
            true
        } else {
            false
        }
    }

    /// Removes one unstudied live captive when liquidated on the salvage market.
    pub fn sell_one_live_captive(&mut self) -> bool {
        if let Some(pos) = self.captured_aliens.iter().position(|a| !a.studied) {
            self.captured_aliens.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn can_build(&self, ftype: FacilityType, x: usize, y: usize) -> Result<(), &'static str> {
        let def = facility_def(ftype);
        if x + def.size > 6 || y + def.size > 6 { return Err("OUT OF BOUNDS"); }
        for dy in 0..def.size {
            for dx in 0..def.size {
                if self.grid[y + dy][x + dx].is_some() { return Err("CELL OCCUPIED"); }
            }
        }
        let mut adjacent = false;
        for dy in 0..def.size {
            for dx in 0..def.size {
                let cx = x + dx;
                let cy = y + dy;
                let neighbors = [
                    if cx > 0 { Some((cx - 1, cy)) } else { None },
                    if cx + 1 < 6 { Some((cx + 1, cy)) } else { None },
                    if cy > 0 { Some((cx, cy - 1)) } else { None },
                    if cy + 1 < 6 { Some((cx, cy + 1)) } else { None },
                ];
                for n in neighbors.into_iter().flatten() {
                    if self.grid[n.1][n.0].is_some() {
                        adjacent = true;
                        break;
                    }
                }
                if adjacent { break; }
            }
            if adjacent { break; }
        }
        if !adjacent && !self.facilities.is_empty() { return Err("MUST TOUCH EXISTING FACILITY"); }
        Ok(())
    }

    pub fn start_build(&mut self, ftype: FacilityType, x: usize, y: usize) {
        let def = facility_def(ftype);
        self.add_facility_direct(ftype, x, y, def.build_days);
    }

    pub fn dismantle(&mut self, fac_idx: usize) -> Result<(), &'static str> {
        if fac_idx >= self.facilities.len() { return Err("INVALID FACILITY"); }
        if self.facilities[fac_idx].ftype == FacilityType::Entry {
            return Err("THE ENTRY CANNOT BE DISMANTLED");
        }
        for row in &mut self.grid {
            for cell in row {
                if *cell == Some(fac_idx) { *cell = None; }
                else if let Some(idx) = cell {
                    if *idx > fac_idx { *idx -= 1; }
                }
            }
        }
        self.facilities.remove(fac_idx);
        Ok(())
    }

    pub fn living_cap(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).living_cap).sum()
    }
    pub fn lab_cap(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).lab_cap).sum()
    }
    pub fn workshop_cap(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).workshop_cap).sum()
    }
    pub fn stores_cap(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).store_cap).sum()
    }
    pub fn craft_cap(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).craft_cap).sum()
    }
    pub fn mess_capacity(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).mess_cap).sum()
    }
    pub fn scrub_capacity(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).scrub_cap).sum()
    }
    pub fn refugee_capacity(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).refugee_cap).sum()
    }
    pub fn radar_range(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).radar_range).max().unwrap_or(0)
    }
    pub fn defense_rating(&self) -> i32 {
        self.facilities.iter().filter(|f| f.days_left == 0 && f.disabled_days == 0).map(|f| facility_def(f.ftype).defense_val).sum()
    }
    pub fn has_sigint(&self) -> bool {
        self.facilities.iter().any(|f| f.days_left == 0 && f.disabled_days == 0 && f.ftype == FacilityType::SigintStation)
    }
    pub fn monthly_upkeep(&self) -> i64 {
        self.facilities.iter().map(|f| facility_def(f.ftype).upkeep).sum()
    }
}

#[derive(Clone)]
pub struct LogLine {
    pub text: String,
    pub color: Color,
    pub age: f32,
}

#[derive(Clone)]
pub struct MissionSpec {
    pub name: String,
    pub lat: f32,
    pub lon: f32,
    pub underwater: bool,
    pub raid: bool,
    pub biome: u8,
    pub aliens: Vec<u8>,
    pub tier: u32,
    pub site: Option<usize>,
    pub reward: i64,
    pub final_mission: bool,
    pub month: Month,
    pub minute_of_day: i32,
    pub kind: MissionKind,
    pub gravity: f32,
    pub goal: MissionGoal,
}

impl MissionSpec {
    pub fn kind_and_gravity_for(final_mission: bool, underwater: bool) -> (MissionKind, f32) {
        let kind = if final_mission && !underwater {
            MissionKind::Moon
        } else {
            MissionKind::Normal
        };
        (kind, kind.default_gravity())
    }
}

pub struct Game {
    pub data: GameData,
    /// The campaign seed. Every battle's dice come from it and the battle's number.
    pub campaign_seed: u64,
    /// Rule dice for the campaign (UFO spawns, funding, interceptions, dogfights). Every draw is logged.
    pub dice: Dice,
    /// Visual dice. Never logged, never a rule.
    pub fx: Rng,
    /// How many battles have started this campaign (the next battle's number is this plus one).
    pub battles_started: u32,
    /// The roll log of the last finished battle, kept for a debrief screen (not built yet).
    pub last_roll_log: Vec<Roll>,
    /// Friendly-fire hits and stray kills of the last finished battle (R11). Nothing reads it yet.
    pub last_incidents: Vec<tactical::Incident>,
    pub ui: Ui,
    pub audio: audio::SoundEffects,
    pub globe: Globe,
    pub screen: Screen,
    pub date: Date,
    pub speed: usize,
    pub paused: bool,
    /// The part of a campaign minute not yet added to the clock.
    pub clock_carry: f32,
    pub funds: i64,
    pub score: i32,
    pub missions_won: u32,
    pub water_missions: u32,
    pub water_unlocked: bool,
    pub campaign_type: u8, // 0 = Landfall (surface), 1 = Undertow (underwater)
    pub soldiers: Vec<Soldier>,
    pub lost_soldiers: Vec<LostSoldier>,
    pub story_flags: Vec<String>,
    pub bases: Vec<Base>,
    pub ufos: Vec<Ufo>,
    pub sites: Vec<Site>,
    pub nations: Vec<NationState>,
    pub researched_techs: Vec<String>,
    pub last_report: Option<MonthlyReport>,
    pub selected_facility_cell: Option<(usize, usize)>,
    pub building_catalog_open: bool,
    pub base_architecture_mode: bool,
    pub inspector_gear_tab: usize,
    pub selected_blueprint: Option<usize>,
    pub selected_tech_topic: Option<usize>,
    pub selected_craft_idx: Option<usize>,
    pub craft_weapon_modal: Option<(usize, usize)>,
    pub finance_scroll: usize,
    pub research_scroll: usize,
    pub workshop_scroll: usize,
    pub minutes_accumulator: i32,
    pub days_elapsed: u32,
    pub month_food_spent: i64,
    pub month_scrub_spent: i64,
    pub selected_base: usize,
    pub selected_soldier: usize,
    pub selected_site: Option<usize>,
    pub selected_ufo: Option<usize>,
    pub battle: Option<tactical::Battle>,
    pub dogfight: Option<DogfightState>,
    pub log: Vec<LogLine>,
    pub next_id: usize,
    pub spawn_timer: i32,
    pub elapsed: f32,
    pub toast: Option<(String, f32)>,
    pub flash: f32,
    pub base_tab: usize,
    pub editor_return: Screen,
    pub base_return_zoom: f32,
    pub placing_base: bool,
    pub show_help: bool,
    pub self_test: Option<tactical::SelfTest>,
    pub screenshot: Option<String>,
    pub frame: u64,
    pub last_month: Month,
    pub last_funding: i64,
    pub event_title: String,
    pub event_body: String,
    pub event_next: Screen,
    pub title_pulse: f32,
    pub campaign_started: bool,
    pub game_over: bool,
    pub won: bool,
    pub pending_final: bool,
    pub first_campaign_done: bool,
    pub roster_scroll: usize,
    pub equip_scroll: usize,
    pub demo: bool,
    pub last_kills: u32,
    pub last_lost: u32,
    pub last_shots: u32,
    pub last_hits: u32,
    pub last_mission: String,
    pub last_reward: i64,
    /// Lighting pipeline for the battle view; made the first time it is needed.
    pub gfx: Option<gfx::Gfx>,
    /// Debug: fixed clock for battle lighting and the globe (`--clock`).
    pub dbg_clock: Option<sky::Moment>,
    /// Debug: weather override, 0 clear, 1 rain, 2 snow, 3 dust (`--weather`).
    pub dbg_weather: Option<u8>,
    /// Debug: draw the frame-time readout (`--frametime`).
    pub dbg_frametime: bool,
    /// Debug: force the battlefield biome (`--biome`).
    pub dbg_biome: Option<u8>,
    /// Debug: put the battle at this latitude and longitude (`--site`).
    pub dbg_site: Option<(f32, f32)>,
    /// Debug: the campaign seed to use instead of the clock (`--seed`).
    pub dbg_seed: Option<u64>,
    /// Debug: battle camera preset, 0 default, 1 wide, 2 tele, 3 low (`--view`).
    pub dbg_view: u8,
    /// Debug: seconds to run before `--screenshot` saves (`--t`).
    pub dbg_t: f32,
    /// Debug: soldiers' flashlights, 0 auto (on in the dark), 1 always on, 2 always off (`--lights`).
    pub dbg_lights: u8,
    /// Debug: effects to show in a battle, one bit each (`--fx`): 1 hand flare, 2 sky flare, 4 fire, 8 Glow.
    pub dbg_fx: u8,
    /// Debug: grant starting Slag on surface bases (`--give-slag <N>`).
    pub dbg_give_slag: i32,
    /// UI state for the campaign seed bar and debrief `ROLL LOG` viewer.
    pub debrief_ui: debrief_ui::DebriefUiState,
    /// Persistent player Soldier Pool and cross-campaign Book of Citations (`Package 10a`).
    pub pool: pool::PoolFile,
    pub pool_loaded: bool,
    pub pool_warning: Option<String>,
    pub pool_ui: pool::PoolUiState,
    /// True only when the current campaign was launched interactively from Title -> Campaign Select.
    pub interactive_pool_active: bool,
    /// Base Soldiers tab Memorial Wall toggle & selection (`Package 5a / 3e / 3f`).
    pub memorial_mode: bool,
    pub memorial_selected: usize,
    pub memorial_scroll: usize,
    /// Active focused text field (`0 = name, 1 = nickname`) on `Screen::Editor`.
    pub editor_active_field: Option<usize>,
}

/// A seed from the system clock (nanoseconds since 1970).
fn clock_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x5EED_1234)
}

const SPEEDS: [i32; 5] = [1, 4, 12, 60, 240];
const SPEED_LABEL: [&str; 5] = ["1", "2", "3", "4", "5"];
/// Slack for float rounding, so sixty frames of 1/60 second make a whole minute, not 0.999998.
const CLOCK_ROUNDING: f32 = 0.001; // float slack only; not a tuning number

/// Whole campaign minutes to add this frame. The fraction left over stays in `carry`.
fn clock_minutes(carry: &mut f32, dt: f32, speed: i32) -> i32 {
    *carry += dt * speed as f32;
    let mins = (*carry + CLOCK_ROUNDING).floor() as i32;
    *carry -= mins as f32;
    mins
}

impl Game {
    pub fn new(data: GameData, ui: Ui, audio: audio::SoundEffects) -> Self {
        let mut globe = Globe::new(&data);
        globe.yaw = 1.35;
        globe.pitch = 0.18;
        globe.zoom = 1.0;
        let mut g = Self {
            data, campaign_seed: 0, dice: Dice::from_seed(0), fx: Rng::new(0), battles_started: 0, last_roll_log: Vec::new(), last_incidents: Vec::new(), ui, audio, globe,
            screen: Screen::Title,
            date: Date::new(),
            speed: 1, paused: true, clock_carry: 0.0,
            funds: 6_000_000, score: 0,
            missions_won: 0, water_missions: 0, water_unlocked: false,
            campaign_type: 0,
            soldiers: Vec::new(), lost_soldiers: Vec::new(), story_flags: Vec::new(), bases: Vec::new(), ufos: Vec::new(), sites: Vec::new(),
            nations: Vec::new(), researched_techs: Vec::new(), last_report: None,
            selected_facility_cell: None, building_catalog_open: false,
            base_architecture_mode: true, inspector_gear_tab: 0,
            selected_blueprint: None, selected_tech_topic: None, selected_craft_idx: None,
            craft_weapon_modal: None, finance_scroll: 0, research_scroll: 0, workshop_scroll: 0,
            minutes_accumulator: 0, days_elapsed: 0, month_food_spent: 0, month_scrub_spent: 0,
            selected_base: 0, selected_soldier: 0, selected_site: None, selected_ufo: None,
            battle: None, dogfight: None, log: Vec::new(), next_id: 1,
            spawn_timer: 40, elapsed: 0.0, toast: None, flash: 0.0,
            base_tab: 0, editor_return: Screen::Base, base_return_zoom: 1.0,
            placing_base: false, show_help: false,
            self_test: None, screenshot: None, frame: 0,
            last_month: Month::Jan, last_funding: 6_000_000,
            event_title: String::new(), event_body: String::new(), event_next: Screen::SituationMap,
            title_pulse: 0.0, campaign_started: false, game_over: false, won: false,
            pending_final: false,
            first_campaign_done: false,
            roster_scroll: 0,
            equip_scroll: 0,
            demo: false,
            last_kills: 0, last_lost: 0, last_shots: 0, last_hits: 0, last_mission: String::new(), last_reward: 0,
            gfx: None, dbg_clock: None, dbg_weather: None, dbg_frametime: false, dbg_biome: None, dbg_site: None, dbg_seed: None, dbg_view: 0, dbg_t: 0.0, dbg_lights: 0, dbg_fx: 0, dbg_give_slag: 0,
            debrief_ui: debrief_ui::DebriefUiState::default(),
            pool: pool::PoolFile::default(),
            pool_loaded: false,
            pool_warning: None,
            pool_ui: pool::PoolUiState::default(),
            interactive_pool_active: false,
            memorial_mode: false,
            memorial_selected: 0,
            memorial_scroll: 0,
            editor_active_field: None,
        };
        // Title and demo paths run without a new campaign, so seed from the clock here too.
        g.campaign_seed = clock_seed();
        g.dice = Dice::from_seed(g.campaign_seed);
        g.fx = Rng::new(clock_seed() ^ 0xA5A5_5A5A);
        g
    }

    pub fn log(&mut self, text: impl Into<String>, color: Color) {
        self.log.push(LogLine { text: text.into(), color, age: 0.0 });
        if self.log.len() > 60 { self.log.remove(0); }
    }
    pub fn toast(&mut self, text: impl Into<String>) { self.toast = Some((text.into(), 3.5)); }

    pub fn has_story_flag(&self, flag: &str) -> bool {
        story_flag_contains(&self.story_flags, flag)
    }

    pub fn set_story_flag(&mut self, flag: &str) -> bool {
        story_flag_insert(&mut self.story_flags, flag)
    }

    pub fn new_campaign(&mut self, campaign_type: u8) {
        self.campaign_type = campaign_type;
        self.soldiers.clear();
        self.lost_soldiers.clear();
        self.story_flags.clear();
        self.bases.clear();
        self.ufos.clear();
        self.sites.clear();
        self.log.clear();
        self.speed = 1;
        self.paused = false;
        self.clock_carry = 0.0;
        self.funds = 6_000_000;
        self.score = 0;
        self.missions_won = 0;
        self.water_missions = 0;
        self.selected_base = 0;
        self.selected_soldier = 0;
        self.selected_site = None;
        self.selected_ufo = None;
        self.battle = None;
        self.dogfight = None;
        self.game_over = false;
        self.won = false;
        self.campaign_started = true;
        // A new campaign gets its staged CampaignSelect seed, `--seed N`, or a fresh clock seed.
        self.campaign_seed = self.debrief_ui.take_campaign_seed(self.dbg_seed, clock_seed);
        self.dice = Dice::from_seed(self.campaign_seed);
        self.battles_started = 0;
        self.last_roll_log.clear();
        self.last_incidents.clear();
        self.debrief_ui.on_new_campaign(self.campaign_seed);
        self.pending_final = false;
        self.first_campaign_done = false;
        self.last_month = Month::Jan;
        self.spawn_timer = 60;
        self.last_kills = 0; self.last_lost = 0; self.last_shots = 0; self.last_hits = 0; self.last_mission.clear(); self.last_reward = 0;
        self.minutes_accumulator = 0;
        self.days_elapsed = 0;
        self.month_food_spent = 0;
        self.month_scrub_spent = 0;
        self.researched_techs.clear();
        self.last_report = None;
        self.selected_facility_cell = None;
        self.building_catalog_open = false;
        self.selected_blueprint = None;
        self.selected_tech_topic = None;
        self.selected_craft_idx = None;
        self.craft_weapon_modal = None;
        self.interactive_pool_active = false;
        self.memorial_mode = false;
        self.memorial_selected = 0;
        self.memorial_scroll = 0;
        self.editor_active_field = None;

        // Initialize Funding Nations
        self.nations.clear();
        if campaign_type == 0 {
            self.date = Date { year: 2027, month: Month::Jan, day: 1, minute: 0 };
            self.water_unlocked = false;
            for n in &NATIONS_SURFACE {
                self.nations.push(NationState {
                    name: n.name.to_string(),
                    game: 0,
                    lat: n.lat,
                    lon: n.lon,
                    funding: n.base_funding,
                    satisfaction: 85,
                    pact_signed: false,
                    last_delta: 0,
                    defence_activity: 0,
                    alien_activity: 0,
                    panic: 15,
                });
            }

            // Home base: land base in North America / Europe
            let (lat, lon) = self.find_land(42.0, -96.0);
            self.bases.push(Base::new("HEARTH ALPHA".to_string(), lat, lon, false));
            apply_give_slag_to_bases(&mut self.bases, self.dbg_give_slag);
            for i in 0..8 {
                let mut s = self.make_soldier();
                s.assigned = i < 8;
                s.weapon = if i < 5 { self.weapon_index("SERVICE RIFLE") } else if i < 7 { self.weapon_index("HEAVY RIFLE") } else { self.weapon_index("SERVICE PISTOL") };
                s.ammo = self.data.clip_size(&self.data.weapons[s.weapon]);
                s.spare = 2;
                self.soldiers.push(s);
            }
            // First gentle crash site
            let (slat, slon) = self.find_land(lat + 8.0, lon + 12.0);
            let sid = self.next_id();
            self.sites.push(Site {
                id: sid, name: "CRASH SITE // SPORE-CLASS".to_string(),
                lat: slat, lon: slon, kind: SiteKind::Crash, underwater: false, raid: false,
                expires: 2880, aliens: vec![0, 0, 0, 0], tier: 1, reward: 180_000,
            });
            self.next_id += 1;
            self.log("COMMANDER, THE FIRST ALIEN CRAFT IS DOWN.", CYAN);
            self.log("SELECT THE CRASH SITE ON THE GLOBE AND LAUNCH A SQUAD.", TEXT);
            self.log("HEARTH ALPHA IS ONLINE. THE CHARTER STATES ARE WATCHING.", AMBER);
            self.log("SEARCH RADAR UP. SWIFT AND HERON READY.", DIM);
            self.log("ASSEMBLY FUNDING: $6,000,000. FIRST MONTHLY REVIEW PENDING.", TEXT);
            self.log("DEFENSE ROSTER: 8 SOLDIERS EQUIPPED AND ON STANDBY.", DIM);
            self.globe.yaw = 1.35;
            self.globe.pitch = 0.18;
            self.toast("LANDFALL CAMPAIGN STARTED — 2027");
        } else {
            self.date = Date { year: 2027, month: Month::Jan, day: 1, minute: 0 };
            self.water_unlocked = true;
            for b in &BLOCS_WATER {
                self.nations.push(NationState {
                    name: b.name.to_string(),
                    game: 1,
                    lat: b.lat,
                    lon: b.lon,
                    funding: b.base_funding,
                    satisfaction: 85,
                    pact_signed: false,
                    last_delta: 0,
                    defence_activity: 0,
                    alien_activity: 0,
                    panic: 15,
                });
            }

            // Home base: water base in the Atlantic / Pacific
            let (lat, lon) = self.find_water(28.0, -42.0);
            self.bases.push(Base::new("HEARTH DEEP 1".to_string(), lat, lon, true));
            for i in 0..8 {
                let mut s = self.make_soldier();
                s.assigned = i < 8;
                s.weapon = if i < 5 { self.weapon_index("DIVE RIFLE") } else if i < 7 { self.weapon_index("HEAVY DIVE RIFLE") } else { self.weapon_index("DIVE PISTOL") };
                s.ammo = self.data.clip_size(&self.data.weapons[s.weapon]);
                s.spare = 2;
                self.soldiers.push(s);
            }
            // Submerged USO crash site
            let (slat, slon) = self.find_water(lat + 6.0, lon + 10.0);
            let sid = self.next_id();
            self.sites.push(Site {
                id: sid, name: "USO DOWN // SPORE-CLASS".to_string(),
                lat: slat, lon: slon, kind: SiteKind::Underwater, underwater: true, raid: false,
                expires: 2880, aliens: vec![0, 0, 0, 0], tier: 1, reward: 220_000,
            });
            self.next_id += 1;
            self.log("COMMANDER, SUBMERSIBLE CONTACT CRIPPLED IN OCEAN TRENCH.", CYAN);
            self.log("SEND THE GANNET DIVE TEAM TO SECURE THE USO.", TEXT);
            self.log("HEARTH DEEP 1 IS OPERATIONAL ON THE SEA FLOOR.", CYAN);
            self.log("SEARCH SONAR UP. SKUA AND GANNET READY.", DIM);
            self.log("SEA-LANE GROUP FUNDING: $6,000,000. FIRST MONTHLY REVIEW PENDING.", TEXT);
            self.log("DIVE TEAM: 8 DIVERS ARMED AND READY.", DIM);
            self.globe.yaw = 0.85;
            self.globe.pitch = 0.32;
            self.toast("UNDERTOW CAMPAIGN STARTED — 2027");
        }

        self.screen = Screen::SituationMap;
        self.globe.zoom = 1.0;
    }

    pub fn find_land(&self, lat: f32, lon: f32) -> (f32, f32) {
        if !self.data.is_water(lat, lon) { return (lat, lon); }
        for r in 1..40 {
            for i in 0..16 {
                let a = i as f32 / 16.0 * std::f32::consts::TAU;
                let la = (lat + a.cos() * r as f32 * 2.0).clamp(-80.0, 84.0);
                let lo = lon + a.sin() * r as f32 * 2.0;
                if !self.data.is_water(la, lo) { return (la, lo); }
            }
        }
        (lat, lon)
    }
    pub fn find_water(&self, lat: f32, lon: f32) -> (f32, f32) {
        if self.data.is_water(lat, lon) { return (lat, lon); }
        for r in 1..50 {
            for i in 0..16 {
                let a = i as f32 / 16.0 * std::f32::consts::TAU;
                let la = (lat + a.cos() * r as f32 * 2.0).clamp(-80.0, 84.0);
                let lo = lon + a.sin() * r as f32 * 2.0;
                if self.data.is_water(la, lo) { return (la, lo); }
            }
        }
        (lat, lon)
    }

    fn next_id(&mut self) -> usize { let v = self.next_id; self.next_id += 1; v }

    pub fn weapon_index(&self, name: &str) -> usize {
        self.data.weapons.iter().position(|w| w.name == name).unwrap_or(0)
    }
    pub fn make_soldier(&mut self) -> Soldier {
        let mut next_id = self.next_id;
        let mut s = make_soldier_with_dice(&mut self.dice, &mut next_id, &self.data);
        self.next_id = next_id;
        let (strength, fear) = deal_soldier_traits(self.campaign_seed, s.id, self.campaign_type == 1);
        s.history.strength = strength;
        s.history.fear = fear;
        s
    }

    /// Enlists a new recruit and, in interactive campaigns only, checks `maybe_apply_pool_on_hire`.
    pub fn hire_recruit(&mut self) -> Soldier {
        let mut s = self.make_soldier();
        if self.interactive_pool_active
            && pool::maybe_apply_pool_on_hire(
                &mut s,
                &self.soldiers,
                &self.lost_soldiers,
                &mut self.pool,
                self.campaign_seed,
            )
        {
            let _ = pool::save_default_pool(&self.pool);
        }
        s
    }

    pub fn ensure_pool_loaded(&mut self) {
        if !self.pool_loaded {
            let (loaded, warn) = pool::load_default_pool();
            self.pool = loaded;
            self.pool_warning = warn;
            self.pool_loaded = true;
        }
    }

    /// Starts an interactive campaign from `Screen::CampaignSelect`, applying ticked `PoolSoldier`s
    /// when not running under CLI debug/test flags.
    pub fn start_interactive_campaign(&mut self, campaign_type: u8) {
        self.new_campaign(campaign_type);
        if !self.demo && self.screenshot.is_none() && self.self_test.is_none() {
            let (loaded, warn) = pool::load_default_pool();
            self.pool = loaded;
            self.pool_warning = warn;
            self.pool_loaded = true;
            self.interactive_pool_active = true;
            let applied = pool::apply_pool_to_starting_roster(&mut self.soldiers, &mut self.pool);
            if applied > 0 {
                let _ = pool::save_default_pool(&self.pool);
            }
        }
    }

    pub fn campaign_progress(&self) -> f32 { (self.missions_won as f32 / 12.0).min(1.0) }

    pub fn available_weapons(&self) -> Vec<usize> {
        let prog = self.missions_won;
        self.data.weapons.iter().enumerate().filter(|(_, w)| {
            if w.game == 1 && !self.water_unlocked { return false; }
            w.unlock <= prog
        }).map(|(i, _)| i).collect()
    }

    pub fn best_weapon(&self, underwater: bool) -> usize {
        let avail = self.available_weapons();
        let mut best = avail[0];
        let mut best_score = -1;
        for i in avail {
            let w = &self.data.weapons[i];
            if w.cat == Cat::Grenade || w.cat == Cat::Melee || w.cat == Cat::Heal { continue; }
            if underwater && w.env == Env::Surface { continue; }
            let dmg = self.data.weapon_damage(w);
            let acc = w.item;
            let _ = acc;
            let score = dmg * 10 + self.data.item(w.game, w.item).acc[2] as i32;
            if score > best_score { best_score = score; best = i; }
        }
        best
    }

    pub fn equip_default(&mut self, idx: usize, underwater: bool) {
        let w = self.best_weapon(underwater);
        let s = &mut self.soldiers[idx];
        s.weapon = w;
        s.ammo = self.data.clip_size(&self.data.weapons[w]);
        s.spare = 2;
        let armor = if underwater {
            if self.water_missions >= 2 { 5 } else { 3 }
        } else if self.missions_won >= 5 { 2 } else if self.missions_won >= 2 { 1 } else { 0 };
        s.armor = armor;
        s.has_knife = true;
    }

    pub fn ready_soldiers(&self) -> usize {
        self.soldiers.iter().filter(|s| s.assigned && !s.dead && s.wounded_days == 0).count()
    }

    pub fn select_soldier_for_edit(&mut self, idx: usize) {
        if idx < self.soldiers.len() { self.selected_soldier = idx; }
    }

    pub fn selected_site_ref(&self) -> Option<&Site> {
        self.selected_site.and_then(|i| self.sites.get(i))
    }

    pub fn select_site(&mut self, i: usize) {
        self.selected_site = Some(i);
        self.selected_ufo = None;
        if let Some(s) = self.sites.get(i) {
            self.globe.auto_rotate = 8.0;
            self.globe.yaw = -s.lon.to_radians();
            self.globe.pitch = s.lat.to_radians();
        }
    }

    pub fn has_ready_transport(&self, underwater: bool) -> bool {
        bases_have_ready_transport(&self.bases, underwater)
    }

    pub fn launch_selected_site(&mut self) {
        let Some(i) = self.selected_site else { self.toast("NO TARGET SELECTED"); return; };
        if self.ready_soldiers() == 0 { self.toast("NO READY SOLDIERS — VISIT THE BASE"); return; }
        let site = self.sites[i].clone();
        let biome = self.data.terrain_at(site.lat, site.lon);
        let underwater = site.underwater || (self.data.is_water(site.lat, site.lon) && self.water_unlocked);
        if !self.has_ready_transport(underwater) {
            self.toast("NO READY TRANSPORT — CRAFT GROUNDED");
            self.log("CANNOT DEPLOY SQUAD — NO OPERATIONAL TRANSPORT CRAFT.", ui::RED);
            return;
        }
        let final_mission = site.kind == SiteKind::Final;
        let (kind, gravity) = MissionSpec::kind_and_gravity_for(final_mission, underwater);
        let spec = MissionSpec {
            name: site.name.clone(), lat: site.lat, lon: site.lon,
            underwater, raid: site.raid, biome: if self.data.is_water(site.lat, site.lon) { 13 } else { biome },
            aliens: site.aliens.clone(), tier: site.tier, site: Some(i), reward: site.reward,
            final_mission,
            month: self.date.month,
            minute_of_day: self.date.minute,
            kind,
            gravity,
            goal: MissionGoal::default(),
        };
        for s in &mut self.soldiers {
            s.history.pre_battle_medkits = s.medkits;
            s.history.pre_battle_grenades = s.grenades;
            s.history.pre_battle_smoke = s.smoke_grenades;
        }
        tactical::start(self, spec);
    }

    pub fn spawn_ufo(&mut self) {
        let underwater = self.campaign_type == 1;
        let lat = self.dice.range("campaign", "ufo latitude", -55, 60) as f32;
        let lon = self.dice.range("campaign", "ufo longitude", 0, 359) as f32;
        let (lat, lon) = if underwater { self.find_water(lat, lon) } else {
            let (la, lo) = self.find_land(lat, lon);
            if self.dice.check("campaign", "ufo lands off land", 15) { (lat, lon) } else { (la, lo) }
        };
        let kind = if underwater {
            match self.dice.range("campaign", "ufo kind", 0, 3) { 0 => UfoKind::Rhizome, 1 => UfoKind::Rhizome, 2 => UfoKind::Taproot, _ => UfoKind::Rhizome }
        } else {
            match self.dice.range("campaign", "ufo kind", 0, 9) {
                0..=4 => UfoKind::Spore, 5..=7 => UfoKind::Burr, _ => UfoKind::Thorn,
            }
        };
        let raid = kind == UfoKind::Thorn;
        let (tlat, tlon) = if raid {
            let bi = self.dice.range("campaign", "raid target base", 0, self.bases.len() as i32 - 1) as usize;
            let b = &self.bases[bi];
            (b.lat, b.lon)
        } else {
            {
                let dla = self.dice.range("campaign", "ufo target latitude", -12, 12) as f32;
                let dlo = self.dice.range("campaign", "ufo target longitude", -20, 20) as f32;
                (lat + dla, lon + dlo)
            }
        };
        let hp = match kind { UfoKind::Spore => 60, UfoKind::Burr => 110, UfoKind::Thorn => 150, UfoKind::Rhizome => 120, UfoKind::Taproot => 220 };
        let u = Ufo { id: self.next_id(), lat, lon, target_lat: tlat, target_lon: tlon, kind, underwater, hp, timer: 720, detected: true, raid, speed: 0.4 };
        self.ufos.push(u);
        self.log(if underwater { "SONAR CONTACT — UNIDENTIFIED SUBMERSIBLE." } else { "RADAR CONTACT — UNIDENTIFIED CRAFT." }, AMBER);
        self.toast("NEW CONTACT DETECTED");
    }

    pub fn scramble_interceptor(&mut self, i: usize) {
        if i >= self.ufos.len() { return; }
        let u = &self.ufos[i];
        let is_sub = u.underwater;

        let mut best_craft: Option<(usize, usize)> = None;
        for (b_idx, base) in self.bases.iter().enumerate() {
            if is_sub != base.water { continue; }
            for (c_idx, c) in base.craft.iter().enumerate() {
                let def = craft_def(c.ctype);
                if def.weapon_mounts > 0 && c.ready && c.grounded_days == 0 && c.hp > 20 && c.fuel > 100 {
                    best_craft = Some((b_idx, c_idx));
                    break;
                }
            }
            if best_craft.is_some() { break; }
        }

        if best_craft.is_none() {
            for (b_idx, base) in self.bases.iter().enumerate() {
                for (c_idx, c) in base.craft.iter().enumerate() {
                    let def = craft_def(c.ctype);
                    if def.weapon_mounts > 0 && c.ready && c.grounded_days == 0 && c.hp > 20 && c.fuel > 100 {
                        best_craft = Some((b_idx, c_idx));
                        break;
                    }
                }
                if best_craft.is_some() { break; }
            }
        }

        if let Some((b_idx, c_idx)) = best_craft {
            self.dogfight = Some(DogfightState::new(self, i, b_idx, c_idx));
            self.screen = Screen::Dogfight;
            self.selected_ufo = None;
            self.toast("INTERCEPT VECTOR ENGAGED");
        } else {
            self.toast("NO OPERATIONAL COMBAT CRAFT");
            self.log("CANNOT INTERCEPT — NO READY COMBAT CRAFT IN HANGARS.", ui::RED);
        }
    }

    pub fn find_nearest_nation(&self, lat: f32, lon: f32, underwater: bool) -> Option<usize> {
        let target_game = if underwater { 1 } else { 0 };
        self.nations.iter().enumerate()
            .filter(|(_, n)| n.game == target_game)
            .min_by(|(_, a), (_, b)| {
                let da = (a.lat - lat).powi(2) + (a.lon - lon).powi(2);
                let db = (b.lat - lat).powi(2) + (b.lon - lon).powi(2);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i)
    }

    pub fn intercept_ufo(&mut self, i: usize) {
        if i >= self.ufos.len() { return; }
        let u = self.ufos[i].clone();
        let chance = match u.kind { UfoKind::Spore => 82, UfoKind::Burr => 68, UfoKind::Thorn => 58, UfoKind::Rhizome => 64, UfoKind::Taproot => 44 };
        if self.dice.check("campaign", "interception", chance) {
            let (lat, lon) = if u.underwater { self.find_water(u.lat, u.lon) } else { self.find_land(u.lat, u.lon) };
            let tier = self.missions_won / 3 + 1;
            let n = self.dice.range("campaign", "crash site aliens", 4, 6) as usize;
            let mut aliens = Vec::new();
            for _ in 0..n {
                aliens.push(self.roll_alien(u.underwater, tier));
            }
            let site = Site {
                id: self.next_id(),
                name: if u.underwater { "SUNKEN CRAFT".to_string() } else { "CRASH SITE".to_string() },
                lat, lon, kind: SiteKind::Crash, underwater: u.underwater, raid: false,
                expires: 2400, aliens, tier, reward: 160_000 + tier as i64 * 20_000,
            };
            self.sites.push(site);
            self.log(format!("{} DESTROYED. CRASH SITE MARKED.", if u.underwater { "SUBMERSIBLE" } else { "CRAFT" }), ui::GREEN);
            self.ufos.remove(i);
            self.selected_ufo = None;
            self.flash = 0.7;
        } else {
            self.ufos.remove(i);
            self.selected_ufo = None;
            self.log("INTERCEPTION FAILED — CONTACT ESCAPED.", ui::RED);
        }
    }

    pub fn roll_alien(&mut self, underwater: bool, tier: u32) -> u8 {
        roll_alien_with_dice(&mut self.dice, underwater, tier)
    }

    pub fn make_final_mission(&mut self, underwater: bool) {
        // Only one final site of each kind may be on the globe at a time.
        if self.sites.iter().any(|s| s.kind == SiteKind::Final && s.underwater == underwater) { return; }
        let (lat, lon) = if underwater { self.find_water(-47.0, -126.0) } else { self.find_land(10.0, 160.0) };
        let name = if underwater { "VERITY DEEP // FINAL ASSAULT".to_string() } else { "LUNAR FAR SIDE // FINAL ASSAULT".to_string() };
        let n = 8usize;
        let mut aliens = Vec::new();
        for _ in 0..n { aliens.push(self.roll_alien(underwater, 6)); }
        let sid = self.next_id();
        self.sites.push(Site {
            id: sid, name, lat, lon, kind: SiteKind::Final, underwater,
            raid: false, expires: 100000, aliens, tier: 6, reward: 1_500_000,
        });
        self.selected_site = Some(self.sites.len() - 1);
        self.log("FINAL ASSAULT SITE LOCATED. THIS IS THE END.", AMBER);
    }

    pub fn finish_battle(&mut self, victory: bool, kills: u32, lost: u32, site: Option<usize>, reward: i64, final_mission: bool, live_captured: Vec<CapturedAlienSpec>) {
        self.finish_battle_for_deployed(victory, kills, lost, site, reward, final_mission, live_captured, None);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finish_battle_for_deployed(
        &mut self,
        victory: bool,
        kills: u32,
        lost: u32,
        site: Option<usize>,
        reward: i64,
        final_mission: bool,
        live_captured: Vec<CapturedAlienSpec>,
        deployed_survivors: Option<&[usize]>,
    ) {
        let mission_name = site
            .and_then(|i| self.sites.get(i))
            .map(|s| s.name.clone())
            .unwrap_or_else(|| self.last_mission.clone());
        let outcome = tactical::PostBattleOutcome {
            victory,
            withdrawn: false,
            kills,
            kia: lost,
            lost,
            live_captured,
            deployed_survivors: deployed_survivors.map(|s| s.to_vec()).unwrap_or_default(),
            lost_alive: Vec::new(),
            loot: tactical::BattleLoot::default(),
        };
        self.finish_battle_with_outcome(outcome, site, reward, final_mission, &mission_name, deployed_survivors.is_some());
    }

    pub fn finish_battle_with_outcome(
        &mut self,
        outcome: tactical::PostBattleOutcome,
        site: Option<usize>,
        reward: i64,
        final_mission: bool,
        mission_name: &str,
        explicit_deployed: bool,
    ) {
        let victory = outcome.victory;
        let kills = outcome.kills;
        let lost = outcome.lost;
        self.last_kills = kills;
        self.last_lost = lost;
        self.last_reward = if victory { reward } else { 0 };
        let final_underwater = site.and_then(|i| self.sites.get(i)).map(|s| s.underwater).unwrap_or(false);
        let event_shown = false;
        if victory {
            self.missions_won += 1;
            if self.water_unlocked { self.water_missions += 1; }
            self.funds += reward;
            self.score += 100 + kills as i32 * 20 - lost as i32 * 15;
            self.log(format!("MISSION COMPLETE. {} HOSTILES NEUTRALISED. +${}", kills, fmt_money(reward)), ui::GREEN);

            // Handle live captured alien specimens
            if !outcome.live_captured.is_empty() {
                let cap_len = outcome.live_captured.len();
                let (admitted, died) = if let Some(b) = self.bases.get_mut(self.selected_base) {
                    b.admit_live_captives(outcome.live_captured.clone())
                } else {
                    (0, cap_len)
                };
                if admitted > 0 {
                    self.log(format!("LIVE CAPTIVES RECOVERED: {} MOVED TO HOLDING.", admitted), ui::GREEN);
                }
                if died > 0 {
                    self.log("LIVE CAPTIVE LOST: NO ROOM IN HOLDING.", ui::RED);
                }
            }
            let date_label = self.date.pretty();
            let survivor_list: Vec<usize> = if explicit_deployed {
                outcome.deployed_survivors.clone()
            } else {
                let list = deployed_survivor_indices(&self.soldiers);
                for &idx in &list {
                    if let Some(s) = self.soldiers.get_mut(idx) {
                        if !s.dead {
                            s.missions = s.missions.saturating_add(1);
                            s.history.missions = s.missions;
                        }
                    }
                }
                list
            };
            let prev_known = self.pool.known_citations.len();
            let (rib_logs, cit_logs) = award_post_battle_ribbons(
                &mut self.soldiers,
                &survivor_list,
                &self.data,
                final_underwater,
                &outcome,
                &self.last_roll_log,
                &self.last_incidents,
                mission_name,
                &date_label,
                &mut self.pool.known_citations,
            );
            if self.interactive_pool_active && self.pool.known_citations.len() > prev_known {
                let _ = pool::save_default_pool(&self.pool);
            }
            // Package 1a & 1a-2: update survivors first, then transfer any lost-alive soldiers in descending index order.
            let lost_logs = if explicit_deployed {
                apply_post_battle_outcome_to_roster(&mut self.soldiers, &mut self.lost_soldiers, &outcome, mission_name)
            } else {
                update_specific_survivors_after_battle(&mut self.soldiers, &survivor_list, true, lost, false);
                Vec::new()
            };
            for (sname, aw) in rib_logs {
                self.log(format!("RIBBON: {} -> {} L{}", sname, aw.ribbon.name(), aw.level), CYAN);
            }
            for (sname, ck) in cit_logs {
                self.log(format!("CITATION UNLOCKED: {} -> {}", sname, ck.name()), AMBER);
            }
            if self.selected_soldier >= self.soldiers.len() {
                self.selected_soldier = self.soldiers.len().saturating_sub(1);
            }
            for (name, kind) in lost_logs {
                self.log_lost_soldier(&name, kind);
            }
            // Package 2d: real battlefield salvage (Spine/Nacre, Glow/Brine + Glow pools, Maul/Cinder Slag, Gorger meat, species corpses/wrecks)
            if let Some(b) = self.bases.get_mut(self.selected_base) {
                credit_battle_loot_to_base(b, final_underwater, &outcome.loot, kills);
            }

            // Award country activity and reassure funding nation
            if let Some(s_idx) = site {
                if let Some(s) = self.sites.get(s_idx) {
                    if let Some(n_idx) = self.find_nearest_nation(s.lat, s.lon, s.underwater) {
                        let boost = if s.raid { 280 } else { 130 };
                        self.nations[n_idx].defence_activity += boost;
                        self.nations[n_idx].panic = (self.nations[n_idx].panic - 25).max(0);
                        self.nations[n_idx].satisfaction = (self.nations[n_idx].satisfaction + 15).min(100);
                        self.log(format!("{} DEFENDED: +{} HEARTH ACTIVITY, PANIC REDUCED.", self.nations[n_idx].name, boost), ui::GREEN);
                    }
                }
            }
            // Monthly promotion check
            let awards = evaluate_force_promotions(&mut self.soldiers);
            for a in awards {
                self.log(format!("PROMOTION: {} -> {}", a.name, RANKS[a.new_rank as usize]), CYAN);
            }
            if final_mission && final_underwater {
                // Verity Deep: UNDERTOW is won.
                self.won = true;
                self.game_over = true;
                self.screen = Screen::End;
                return;
            }
            if final_mission && !final_underwater {
                // Lunar far side: LANDFALL is won.
                self.won = true;
                self.game_over = true;
                self.screen = Screen::End;
                return;
            }
            if self.campaign_type == 1 && self.water_missions >= 6 && !self.won {
                self.make_final_mission(true);
            }
            if self.campaign_type == 0 && self.missions_won >= 8 && !self.won {
                self.make_final_mission(false);
            }
        } else {
            let boarded_count = outcome.deployed_survivors.len();
            let date_label = self.date.pretty();
            let survivor_list: Vec<usize> = if explicit_deployed {
                outcome.deployed_survivors.clone()
            } else {
                let list = deployed_survivor_indices(&self.soldiers);
                for &idx in &list {
                    if let Some(s) = self.soldiers.get_mut(idx) {
                        if !s.dead {
                            s.missions = s.missions.saturating_add(1);
                            s.history.missions = s.missions;
                        }
                    }
                }
                list
            };
            let prev_known = self.pool.known_citations.len();
            let (rib_logs, cit_logs) = award_post_battle_ribbons(
                &mut self.soldiers,
                &survivor_list,
                &self.data,
                final_underwater,
                &outcome,
                &self.last_roll_log,
                &self.last_incidents,
                mission_name,
                &date_label,
                &mut self.pool.known_citations,
            );
            if self.interactive_pool_active && self.pool.known_citations.len() > prev_known {
                let _ = pool::save_default_pool(&self.pool);
            }
            let lost_logs = if explicit_deployed {
                apply_post_battle_outcome_to_roster(&mut self.soldiers, &mut self.lost_soldiers, &outcome, mission_name)
            } else {
                update_specific_survivors_after_battle(&mut self.soldiers, &survivor_list, false, lost, false);
                Vec::new()
            };
            for (sname, aw) in rib_logs {
                self.log(format!("RIBBON: {} -> {} L{}", sname, aw.ribbon.name(), aw.level), CYAN);
            }
            for (sname, ck) in cit_logs {
                self.log(format!("CITATION UNLOCKED: {} -> {}", sname, ck.name()), AMBER);
            }
            if self.selected_soldier >= self.soldiers.len() {
                self.selected_soldier = self.soldiers.len().saturating_sub(1);
            }
            for (name, kind) in lost_logs {
                self.log_lost_soldier(&name, kind);
            }
            self.score -= 60;
            if let Some(s_idx) = site {
                if let Some(s) = self.sites.get(s_idx) {
                    if let Some(n_idx) = self.find_nearest_nation(s.lat, s.lon, s.underwater) {
                        self.nations[n_idx].alien_activity += 180;
                        self.nations[n_idx].panic = (self.nations[n_idx].panic + 25).min(100);
                        self.nations[n_idx].satisfaction = (self.nations[n_idx].satisfaction - 20).max(0);
                        self.log(format!("MISSION FAILED IN {}: PANIC IS SPREADING.", self.nations[n_idx].name), ui::RED);
                    }
                }
            }
            if outcome.withdrawn {
                self.log(format!("SQUAD WITHDREW. {} EVACUATED, {} LOST.", boarded_count, lost), AMBER);
                self.toast("SQUAD WITHDREW");
            } else {
                self.log("MISSION FAILED. THE SQUAD IS LOST.", ui::RED);
                self.toast("MISSION FAILED");
            }
        }
        if let Some(i) = site {
            if i < self.sites.len() { self.sites.remove(i); }
            self.selected_site = None;
        }
        if !event_shown { self.screen = Screen::Debrief; }
        self.paused = true;
    }

    fn log_lost_soldier(&mut self, name: &str, kind: LostKind) {
        let msg = match kind {
            LostKind::LeftBehind => format!("{} WAS LEFT BEHIND ON THE FIELD.", name),
            LostKind::Taken => format!("{} WAS TAKEN BY THE ENEMY.", name),
            LostKind::Abducted => format!("{} WAS ABDUCTED UNCONSCIOUS.", name),
        };
        self.log(msg, AMBER);
    }

    pub fn monthly_tick(&mut self) {
        if self.date.month != self.last_month {
            let (report, logs) = run_monthly_review(
                self.last_month,
                self.date.year,
                self.score,
                &mut self.funds,
                &mut self.last_funding,
                &mut self.month_food_spent,
                &mut self.month_scrub_spent,
                &mut self.nations,
                &self.bases,
                &mut self.soldiers,
                &mut self.dice,
            );
            for (msg, col) in logs {
                self.log(msg, col);
            }
            self.last_month = self.date.month;
            self.last_report = Some(report);
            self.screen = Screen::AssemblyReport;
            self.paused = true;
            self.log("ASSEMBLY REVIEW RECEIVED. OPENING THE ACCOUNTS.", ui::GREEN);
        }
    }

    pub fn daily_tick(&mut self) {
        self.days_elapsed = self.days_elapsed.wrapping_add(1);
        for b_idx in 0..self.bases.len() {
            // 1. Facilities construction & sabotage recovery
            let mut completed_facs = Vec::new();
            let mut restored_facs = Vec::new();
            {
                let b = &mut self.bases[b_idx];
                for f in &mut b.facilities {
                    if f.days_left > 0 {
                        f.days_left -= 1;
                        if f.days_left == 0 {
                            completed_facs.push((f.ftype, b.water));
                        }
                    } else if f.disabled_days > 0 {
                        f.disabled_days -= 1;
                        if f.disabled_days == 0 {
                            restored_facs.push((f.ftype, b.water));
                        }
                    }
                }
            }
            for (ftype, water) in completed_facs {
                let name = if water { facility_def(ftype).name_water } else { facility_def(ftype).name_surface };
                self.log(format!("FACILITY ONLINE: {}", name), ui::GREEN);
            }
            for (ftype, water) in restored_facs {
                let name = if water { facility_def(ftype).name_water } else { facility_def(ftype).name_surface };
                self.log(format!("SABOTAGE CLEARED: {} BACK ONLINE.", name), CYAN);
            }

            // 2. Active Research (capped by active non-sabotaged lab capacity)
            let mut tech_finished = None;
            {
                let b = &mut self.bases[b_idx];
                let active_lab = b.lab_cap();
                if let Some(res) = &mut b.active_research {
                    let eff_sci = res.scientists.min(active_lab).max(0);
                    res.progress += eff_sci * 24;
                    if res.progress >= res.total_points {
                        tech_finished = Some(res.tech_id.clone());
                    }
                }
                if tech_finished.is_some() {
                    b.active_research = None;
                }
            }
            if let Some(tid) = tech_finished {
                if !self.researched_techs.contains(&tid) {
                    self.researched_techs.push(tid.clone());
                }
                if tid.starts_with("STUDY_") {
                    self.score += 150;
                    self.log(format!("LIVE STUDY COMPLETE: {}. The subject did not survive it.", tid), ui::GREEN);
                    if let Some(b) = self.bases.get_mut(b_idx) {
                        let key = tid.trim_start_matches("STUDY_").replace('_', " ");
                        b.consume_studied_captive(&key);
                    }
                } else {
                    self.log(format!("RESEARCH COMPLETE: {}", tid), CYAN);
                }

                if tid == "SEED_LOCATION" {
                    self.make_final_mission(false);
                    self.log("THE SEED IS FOUND: LUNAR FAR SIDE ASSAULT AVAILABLE ON THE SITUATION MAP.", AMBER);
                    self.toast("FAR SIDE ASSAULT UNLOCKED");
                } else if tid == "VERITY_DEEP" {
                    self.make_final_mission(true);
                    self.log("THE ROOT IS FOUND: VERITY DEEP ASSAULT AVAILABLE ON THE SITUATION MAP.", CYAN);
                    self.toast("VERITY DEEP ASSAULT UNLOCKED");
                } else {
                    self.toast("TECHNOLOGY RESEARCHED");
                }
            }

            // 3. Active Production (capped by active non-sabotaged workshop capacity)
            let mut prod_finished = None;
            {
                let b = &mut self.bases[b_idx];
                let active_work = b.workshop_cap();
                if let Some(prod) = &mut b.active_production {
                    let eff_eng = prod.engineers.min(active_work).max(0);
                    prod.progress += eff_eng * 24;
                    if prod.progress >= prod.total_hours {
                        prod_finished = Some(prod.blueprint_id.clone());
                    }
                }
                if prod_finished.is_some() {
                    b.active_production = None;
                }
            }
            if let Some(bpid) = prod_finished {
                let bp_def = WORKSHOP_BLUEPRINTS.iter().find(|bp| bp.id == bpid);
                let bp_name = bp_def.map(|bp| bp.name).unwrap_or(&bpid);
                self.log(format!("MANUFACTURING COMPLETE: {}", bp_name), ui::GREEN);
                self.toast("PRODUCTION FINISHED");

                if is_derived_blueprint(bp_def) {
                    self.bases[b_idx].infection = (self.bases[b_idx].infection + INFECTION_PER_DERIVED_ITEM).min(100);
                }

                let b = &mut self.bases[b_idx];
                match bpid.as_str() {
                    "PEREGRINE" => {
                        let cname = format!("PEREGRINE-{}", b.craft.len() + 1);
                        b.craft.push(CraftInstance {
                            name: cname,
                            ctype: CraftType::Peregrine,
                            ready: true,
                            grounded_days: 0,
                            hp: 240,
                            max_hp: 240,
                            fuel: 24,
                            max_fuel: 24,
                            weapons: [Some(CraftWeaponType::ArcProjector), None],
                            ammo: [80, 0],
                        });
                        self.log("PEREGRINE INTERCEPTOR DELIVERED TO HANGAR.", CYAN);
                    }
                    "ALBATROSS" => {
                        let cname = format!("ALBATROSS-{}", b.craft.len() + 1);
                        b.craft.push(CraftInstance {
                            name: cname,
                            ctype: CraftType::Albatross,
                            ready: true,
                            grounded_days: 0,
                            hp: 480,
                            max_hp: 480,
                            fuel: 64,
                            max_fuel: 64,
                            weapons: [Some(CraftWeaponType::ArcProjector), Some(CraftWeaponType::BreacherMissile)],
                            ammo: [80, 2],
                        });
                        self.log("ALBATROSS TRANSPORT DELIVERED TO HANGAR.", AMBER);
                    }
                    "CORMORANT" => {
                        let cname = format!("CORMORANT-{}", b.craft.len() + 1);
                        b.craft.push(CraftInstance {
                            name: cname,
                            ctype: CraftType::Cormorant,
                            ready: true,
                            grounded_days: 0,
                            hp: 260,
                            max_hp: 260,
                            fuel: 28,
                            max_fuel: 28,
                            weapons: [Some(CraftWeaponType::CavCannon), None],
                            ammo: [60, 0],
                        });
                        self.log("CORMORANT ATTACK SUB DELIVERED TO WET DOCK.", CYAN);
                    }
                    "EMPEROR" => {
                        let cname = format!("EMPEROR-{}", b.craft.len() + 1);
                        b.craft.push(CraftInstance {
                            name: cname,
                            ctype: CraftType::Emperor,
                            ready: true,
                            grounded_days: 0,
                            hp: 520,
                            max_hp: 520,
                            fuel: 64,
                            max_fuel: 64,
                            weapons: [Some(CraftWeaponType::CavCannon), Some(CraftWeaponType::CavCannon)],
                            ammo: [60, 60],
                        });
                        self.log("EMPEROR TRANSPORT SUB DELIVERED TO WET DOCK.", AMBER);
                    }
                    other => {
                        let item_name = bp_def.map(|bp| bp.name).unwrap_or(other);
                        b.add_item(item_name, 1);
                        self.log(format!("{} TRANSFERRED TO ARMORY STORES.", item_name), ui::GREEN);
                    }
                }
            }

            // 4. Craft maintenance, repair & grounded sabotage countdown
            {
                let b = &mut self.bases[b_idx];
                for c in &mut b.craft {
                    if c.hp < c.max_hp { c.hp = (c.hp + 20).min(c.max_hp); }
                    if c.fuel < c.max_fuel { c.fuel = (c.fuel + 150).min(c.max_fuel); }
                    if c.grounded_days > 0 {
                        c.grounded_days -= 1;
                    }
                    c.ready = c.grounded_days == 0 && c.hp >= c.max_hp * 8 / 10 && c.fuel >= c.max_fuel / 2;
                }
            }

            // 5. Daily Scrubbing, Infection Risk & Low-Risk Sabotage
            let sab_msg = run_daily_scrub_and_infection(
                &mut self.bases[b_idx],
                &mut self.funds,
                &mut self.month_scrub_spent,
                &mut self.story_flags,
                &mut self.dice,
            );
            if let Some(msg) = sab_msg {
                self.log(msg, ui::RED);
                self.toast("BASE SABOTAGE DETECTED");
            }
        }

        // 6. Soldier Mess Hall rations & wound recovery (2x slower healing when unfed; nobody starves to death)
        let (unfed_cnt, recovered_names) = run_daily_hunger_and_wounds(
            &mut self.bases,
            &mut self.soldiers,
            &mut self.funds,
            &mut self.month_food_spent,
            self.days_elapsed,
        );
        if unfed_cnt > 0 {
            self.log(
                format!("MESS SHORTAGE: {} SOLDIERS WENT UNFED TODAY (MORALE & SICKBAY PENALTY).", unfed_cnt),
                AMBER,
            );
        }
        for name in recovered_names {
            self.log(format!("SOLDIER RECOVERED: {} IS COMBAT READY.", name), ui::GREEN);
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.frame += 1;
        self.elapsed += dt;
        self.title_pulse += dt;
        if let Some((_, t)) = &mut self.toast { *t -= dt; if *t <= 0.0 { self.toast = None; } }
        self.flash = (self.flash - dt * 1.8).max(0.0);
        for l in &mut self.log { l.age += dt; }
        if self.screen == Screen::Tactical {
            tactical::update(self, dt);
            return;
        }
        if self.screen == Screen::Pool {
            self.globe.time += dt;
            pool::update_pool(self);
            return;
        }
        if matches!(self.screen, Screen::Title | Screen::Event | Screen::Debrief | Screen::End | Screen::AssemblyReport) {
            // still animate the globe
            self.globe.time += dt;
            return;
        }
        // ---- situation map time
        if !self.paused && self.screen == Screen::SituationMap {
            let mins = clock_minutes(&mut self.clock_carry, dt, SPEEDS[self.speed]);
            if mins > 0 {
                self.date.add_minutes(mins);
                self.spawn_timer -= mins;
                if self.spawn_timer <= 0 {
                    self.spawn_ufo();
                    self.spawn_timer = self.dice.range("campaign", "next UFO timer", 600, 1600);
                }
                for s in self.sites.iter_mut() { s.expires -= mins; }
                let expired: Vec<usize> = self.sites.iter().enumerate().filter(|(_, s)| s.expires <= 0 && s.kind != SiteKind::Final).map(|(i, _)| i).collect();
                for i in expired.into_iter().rev() {
                    let s = self.sites.remove(i);
                    self.score -= 30;
                    self.log(format!("{} WENT COLD. THE ALIENS ESCAPED.", s.name), ui::RED);
                }
                self.update_ufos(mins as f32);

                self.minutes_accumulator += mins;
                while self.minutes_accumulator >= 1440 {
                    self.minutes_accumulator -= 1440;
                    self.daily_tick();
                }

                self.monthly_tick();
            }
        }
        if self.screen == Screen::SituationMap {
            self.update_situation_map_input(dt);
        }
        if self.screen == Screen::Base { base::update(self, dt); }
        if self.screen == Screen::Editor { base::update_editor(self, dt); }
        if self.screen == Screen::Dogfight { dogfight::update(self, dt); }
    }

    fn update_ufos(&mut self, mins: f32) {
        let mut remove = Vec::new();
        for (i, u) in self.ufos.iter_mut().enumerate() {
            u.timer -= mins as i32;
            let dlat = u.target_lat - u.lat;
            let mut dlon = u.target_lon - u.lon;
            if dlon > 180.0 { dlon -= 360.0; }
            if dlon < -180.0 { dlon += 360.0; }
            let dist = (dlat * dlat + dlon * dlon).sqrt();
            if dist < 2.0 || u.timer <= 0 {
                remove.push((i, u.clone()));
            } else {
                let step = (u.speed * mins / 120.0).min(dist);
                u.lat += dlat / dist * step;
                u.lon += dlon / dist * step;
            }
        }
        for (i, u) in remove.into_iter().rev() {
            if u.raid {
                let (lat, lon) = self.find_land(u.lat, u.lon);
                let tier = self.missions_won / 3 + 1;
                let mut aliens = Vec::new();
                for _ in 0..self.dice.range("campaign", "raid aliens", 5, 7) { aliens.push(self.roll_alien(u.underwater, tier)); }
                let sid = self.next_id();
                self.sites.push(Site {
                    id: sid, name: "CITY RAID".into(), lat, lon,
                    kind: SiteKind::Raid, underwater: u.underwater, raid: true,
                    expires: 3600, aliens, tier, reward: 240_000,
                });
                self.log("CITY RAID — CIVILIANS ARE DYING.", ui::RED);
                self.toast("CITY RAID REPORTED");
            } else {
                let (lat, lon) = if u.underwater { self.find_water(u.lat, u.lon) } else { self.find_land(u.lat, u.lon) };
                let tier = self.missions_won / 3 + 1;
                let mut aliens = Vec::new();
                for _ in 0..self.dice.range("campaign", "landing aliens", 4, 6) { aliens.push(self.roll_alien(u.underwater, tier)); }
                let sid = self.next_id();
                self.sites.push(Site {
                    id: sid, name: if u.underwater { "ALIEN ACTIVITY // DEEP".into() } else { "LANDING SITE".into() },
                    lat, lon, kind: SiteKind::Crash, underwater: u.underwater, raid: false,
                    expires: 3000, aliens, tier, reward: 150_000,
                });
                self.log("CONTACT HAS LANDED. ASSAULT TEAM READY.", AMBER);
            }
            self.ufos.remove(i);
            self.selected_ufo = None;
        }
    }

    fn update_situation_map_input(&mut self, dt: f32) {
        let w = screen_width(); let h = screen_height();
        let panel_w = (w * 0.34).clamp(250.0, 360.0);
        let blocked = {
            let (mx, my) = mouse_position();
            mx > w - panel_w || my < 46.0 || my > h - 58.0
        };
        // placing a base takes over the click
        if self.placing_base {
            let (mx, my) = mouse_position();
            if is_mouse_button_released(MouseButton::Left) && my > 46.0 && my < h - 58.0 {
                if let Some((lat, lon)) = self.globe.screen_to_latlon(vec2(mx, my)) {
                    let water = self.data.is_water(lat, lon);
                    if self.campaign_type == 1 {
                        if water {
                            if self.funds >= 1_500_000 {
                                self.funds -= 1_500_000;
                                self.add_base(lat, lon, true);
                            } else {
                                self.toast("INSUFFICIENT FUNDS ($1.5M REQUIRED)");
                            }
                        } else {
                            self.toast("UNDERTOW: STATIONS MUST BE PLACED ON THE SEA FLOOR");
                        }
                    } else {
                        if !water {
                            if self.funds >= 1_000_000 {
                                self.funds -= 1_000_000;
                                self.add_base(lat, lon, false);
                            } else {
                                self.toast("INSUFFICIENT FUNDS ($1.0M REQUIRED)");
                            }
                        } else {
                            self.toast("LANDFALL: BASES MUST BE PLACED ON LAND");
                        }
                    }
                }
                self.placing_base = false;
            }
            if is_key_pressed(KeyCode::Escape) { self.placing_base = false; }
            return;
        }
        let clicked = self.globe.handle_input(dt, blocked, true);
        let anim_done = self.globe.update_anim(dt);
        // top bar time buttons are handled in draw_situation_map (immediate mode)
        if let Some(mp) = clicked {
            // marker hit tests, nearest first
            let mut hit: Option<(u8, usize, f32)> = None;
            for (i, b) in self.bases.iter().enumerate() {
                if let Some((p, _)) = self.globe.project(b.lat, b.lon) {
                    let d = p.distance(mp);
                    if d < 20.0 { hit = Some((0, i, d)); }
                }
            }
            for (i, u) in self.ufos.iter().enumerate() {
                if let Some((p, _)) = self.globe.project(u.lat, u.lon) {
                    let d = p.distance(mp);
                    if d < 20.0 && hit.map(|x| d < x.2).unwrap_or(true) { hit = Some((1, i, d)); }
                }
            }
            for (i, s) in self.sites.iter().enumerate() {
                if let Some((p, _)) = self.globe.project(s.lat, s.lon) {
                    let d = p.distance(mp);
                    if d < 22.0 && hit.map(|x| d < x.2).unwrap_or(true) { hit = Some((2, i, d)); }
                }
            }
            match hit {
                Some((0, i, _)) => {
                    self.selected_base = i;
                    self.base_return_zoom = self.globe.zoom;
                    let b = self.bases[i].clone();
                    self.globe.start_zoom(ZoomDir::In, b.lat, b.lon, 1.0);
                    self.flash = 0.4;
                }
                Some((1, i, _)) => { self.selected_ufo = Some(i); self.selected_site = None; }
                Some((2, i, _)) => { self.select_site(i); }
                _ => {}
            }
        }
        // finish the Google-Maps-style dive into the base
        if let Some(ZoomDir::In) = anim_done {
            self.screen = Screen::Base;
            self.paused = true;
            self.base_tab = 0;
            self.selected_soldier = self.selected_soldier.min(self.soldiers.len().saturating_sub(1));
        }
    }

    pub fn add_base(&mut self, lat: f32, lon: f32, water: bool) {
        let cost = if water { 1_500_000 } else { 1_000_000 };
        if self.funds < cost { self.toast("INSUFFICIENT FUNDS"); return; }
        self.funds -= cost;
        let idx = self.bases.len();
        let name = if water { format!("HEARTH DEEP {}", idx + 1) } else { format!("HEARTH {}", ["ALPHA","BRAVO","CHARLIE","DELTA","ECHO","FOXTROT","GOLF","HOTEL"][idx.min(7)]) };
        self.bases.push(Base::new(name.clone(), lat, lon, water));
        self.selected_base = idx;
        self.log(format!("{} COMMISSIONED.", name), ui::GREEN);
        self.toast("BASE ONLINE");
        self.flash = 0.5;
        self.base_return_zoom = 1.0;
        let b = self.bases[idx].clone();
        self.globe.start_zoom(ZoomDir::In, b.lat, b.lon, 1.0);
    }

    pub fn return_to_globe(&mut self) {
        if let Some(b) = self.bases.get(self.selected_base) {
            let back = self.base_return_zoom.max(0.85);
            self.globe.start_zoom(ZoomDir::Out, b.lat, b.lon, back);
        }
        self.screen = Screen::SituationMap;
        self.paused = false;
        self.flash = 0.35;
    }

    // ================================================================ draw
    pub fn draw(&mut self) {
        clear_background(BG);
        // The globe's sun follows the campaign clock (or `--clock`).
        let now = self.dbg_clock.unwrap_or_else(|| sky::Moment::new(self.date.year, self.date.month as i32 + 1, self.date.day, self.date.minute as f32));
        self.globe.sun = Vec3::from(sky::globe_sun_dir(now));
        match self.screen {
            Screen::Title => self.draw_title(),
            Screen::Pool => pool::draw_pool(self),
            Screen::CampaignSelect => self.draw_campaign_select(),
            Screen::SituationMap => self.draw_situation_map(),
            Screen::Base => base::draw(self),
            Screen::Editor => base::draw_editor(self),
            Screen::Tactical => tactical::draw(self),
            Screen::Debrief => { self.draw_situation_map(); self.draw_debrief(); }
            Screen::Event => { self.draw_situation_map(); self.draw_event(); }
            Screen::End => { self.draw_situation_map(); self.draw_end(); }
            Screen::AssemblyReport => { self.draw_situation_map(); self.draw_assembly_report(); }
            Screen::Dogfight => dogfight::draw(self),
        }
        vignette();
        scanlines(0.035);
        if let Some((text, t)) = &self.toast {
            let a = (t / 0.5).clamp(0.0, 1.0);
            let w = self.ui.width(14.0, text) + 44.0;
            let ty = if self.screen == Screen::Tactical { screen_height() - 150.0 } else { screen_height() - 92.0 };
            let r = Rect::new((screen_width() - w) * 0.5, ty, w, 30.0);
            panel(r, Color { a: 0.9 * a, ..PANEL_2 }, Color { a, ..AMBER });
            self.ui.center(r.x + r.w * 0.5, r.y + 20.0, 14.0, Color { a, ..AMBER }, text);
        }
        if self.flash > 0.01 {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color { r: 0.7, g: 0.9, b: 1.0, a: self.flash * 0.25 });
        }
    }

    fn draw_title(&mut self) {
        let t = self.elapsed;
        self.globe.time = t;
        self.globe.yaw += 0.0006;
        self.globe.draw(t);
        let w = screen_width(); let h = screen_height();
        // dark title scrim
        for i in 0..24 {
            let f = i as f32 / 24.0;
            draw_rectangle(0.0, 0.0, w * (0.58 - f * 0.30), h, Color { r: 0.01, g: 0.02, b: 0.03, a: 0.035 });
        }
        let x = w * 0.07;
        let y = h * 0.30;
        self.ui.label(x, y - 34.0, 12.0, AMBER, "JOINT TASK FORCE HEARTH // 2027");
        self.ui.bold(x, y + 18.0, 46.0, TEXT, "DEFENDING");
        self.ui.bold(x, y + 62.0, 46.0, CYAN, "EARTH");
        draw_rectangle(x, y + 78.0, 260.0, 2.0, CYAN);
        self.ui.text(x, y + 106.0, 15.0, TEXT, "Squad tactics for a war that starts tomorrow.");
        self.ui.text(x, y + 128.0, 12.0, DIM, "Every shot, every roll, every consequence.");
        let r = Rect::new(x, y + 160.0, 230.0, 44.0);
        if button(&self.ui, r, "NEW CAMPAIGN", Btn::Primary, true) {
            let salt = self.frame ^ self.campaign_seed.rotate_left(13);
            self.campaign_seed = self.debrief_ui.prepare_campaign_select(self.dbg_seed, salt);
            self.screen = Screen::CampaignSelect;
        }
        let r_pool = Rect::new(x, y + 212.0, 230.0, 34.0);
        if button(&self.ui, r_pool, "SOLDIER POOL", Btn::Normal, true) {
            self.ensure_pool_loaded();
            self.pool_ui.active_field = None;
            self.screen = Screen::Pool;
        }
        let r2 = Rect::new(x, y + 254.0, 230.0, 32.0);
        if button(&self.ui, r2, "QUIT", Btn::Normal, true) { std::process::exit(0); }
        let r3 = Rect::new(x, y + 294.0, 230.0, 28.0);
        if button(&self.ui, r3, "CONTROLS & HELP", Btn::Ghost, true) { self.show_help = !self.show_help; }
        if self.show_help {
            let hr = Rect::new(w * 0.05, (y + 330.0).max(h * 0.64), w * 0.40, (h - (y + 362.0).max(h * 0.64)).max(168.0));
            panel(hr, PANEL, CYAN_DIM);
            self.ui.bold(hr.x + 14.0, hr.y + 24.0, 13.0, CYAN, "SITUATION MAP");
            self.ui.text(hr.x + 14.0, hr.y + 44.0, 11.0, TEXT, "Drag globe to rotate. Wheel to zoom.");
            self.ui.text(hr.x + 14.0, hr.y + 60.0, 11.0, TEXT, "Click a base to dive in; wheel back out.");
            self.ui.text(hr.x + 14.0, hr.y + 76.0, 11.0, TEXT, "Click sites and contacts to act on them.");
            self.ui.bold(hr.x + 14.0, hr.y + 100.0, 13.0, CYAN, "FIELD VIEW");
            self.ui.text(hr.x + 14.0, hr.y + 120.0, 11.0, TEXT, "LMB select / move. RMB fire. 1-2-3 shot mode.");
            self.ui.text(hr.x + 14.0, hr.y + 136.0, 11.0, TEXT, "K kneel. R reload. G grenade. H trauma kit. SPACE end turn.");
            self.ui.text(hr.x + 14.0, hr.y + 152.0, 11.0, TEXT, "Q/E rotate view, wheel zoom, RMB drag pan.");
        }
        self.ui.text(x, h - 24.0, 10.0, DIM, "DEFENDING EARTH 0.9 // DEVELOPMENT BUILD");
    }

    fn draw_campaign_select(&mut self) {
        let t = self.elapsed;
        self.globe.time = t;
        self.globe.yaw += 0.0006;
        self.globe.draw(t);
        let w = screen_width(); let h = screen_height();

        // Dark background scrim
        draw_rectangle(0.0, 0.0, w, h, Color { r: 0.01, g: 0.02, b: 0.035, a: 0.88 });

        // Header
        let cy = 50.0;
        self.ui.label(w * 0.5 - self.ui.width(13.0, "STRATEGIC DEFENSE PROTOCOL // CHOOSE YOUR CAMPAIGN") * 0.5, cy, 13.0, AMBER, "STRATEGIC DEFENSE PROTOCOL // CHOOSE YOUR CAMPAIGN");
        self.ui.bcenter(w * 0.5, cy + 32.0, 32.0, TEXT, "SELECT OPERATIONAL THEATER");
        draw_rectangle(w * 0.5 - 180.0, cy + 46.0, 360.0, 2.0, CYAN);

        let card_w = (w * 0.42).clamp(340.0, 500.0);
        let card_h = (h * 0.68).clamp(420.0, 560.0);
        let gap = 36.0;
        let left_x = w * 0.5 - card_w - gap * 0.5;
        let right_x = w * 0.5 + gap * 0.5;
        let card_y = cy + 66.0;

        // Process the campaign seed bar before BEGIN buttons so clicking BEGIN commits any in-progress edit cleanly.
        debrief_ui::draw_seed_bar(self);

        // ---------- CARD 1: LANDFALL (2027) ----------
        let r1 = Rect::new(left_x, card_y, card_w, card_h);
        let hover1 = r1.contains(vec2(mouse_position().0, mouse_position().1));
        panel(r1, if hover1 { Color { r: 0.02, g: 0.08, b: 0.07, a: 0.94 } } else { Color { r: 0.015, g: 0.045, b: 0.04, a: 0.90 } }, if hover1 { ui::GREEN } else { Color { r: 0.2, g: 0.6, b: 0.35, a: 0.6 } });

        let mut y = r1.y + 26.0;
        self.ui.label(r1.x + 22.0, y, 11.0, AMBER, "OPERATION LANDFALL // 2027");
        y += 24.0;
        self.ui.bold(r1.x + 22.0, y, 24.0, ui::GREEN, "LANDFALL");
        y += 10.0;
        draw_rectangle(r1.x + 22.0, y, r1.w - 44.0, 1.0, Color { a: 0.4, ..ui::GREEN });
        y += 18.0;

        self.ui.bold(r1.x + 22.0, y, 12.0, TEXT, "THEATRE: Land and Air");
        y += 18.0;
        self.ui.text(r1.x + 22.0, y, 10.5, DIM, "Unidentified craft are coming down over land, and they are not here to talk.");
        y += 15.0;
        self.ui.text(r1.x + 22.0, y, 10.5, DIM, "They take people and livestock, raid cities, and lean on governments to stand aside.");
        y += 15.0;
        self.ui.text(r1.x + 22.0, y, 10.5, DIM, "Run Joint Task Force HEARTH from bases on land.");
        y += 26.0;

        self.ui.bold(r1.x + 22.0, y, 11.5, CYAN, "COMMAND SPECIFICATIONS:");
        y += 18.0;
        self.ui.text(r1.x + 22.0, y, 10.5, TEXT, "• AIRCRAFT: Heron twin-rotor transport, Swift interceptor");
        y += 16.0;
        self.ui.text(r1.x + 22.0, y, 10.5, TEXT, "• ARSENAL: Service rifles and machine guns now; cored and arc weapons later");
        y += 16.0;
        self.ui.text(r1.x + 22.0, y, 10.5, TEXT, "• FACILITIES: Search radar, barracks, labs, holding block");
        y += 16.0;
        self.ui.text(r1.x + 22.0, y, 10.5, TEXT, "• FUNDING: 16 Charter states ($6,000,000/mo to start)");
        y += 16.0;
        self.ui.text(r1.x + 22.0, y, 10.5, TEXT, "• FINAL OBJECTIVE: The Seed, far side of the Moon");

        let btn_rect1 = Rect::new(r1.x + 22.0, r1.y + r1.h - 52.0, r1.w - 44.0, 38.0);
        if button(&self.ui, btn_rect1, "BEGIN LANDFALL [2027]", Btn::Normal, true) {
            self.start_interactive_campaign(0);
            return;
        }

        // ---------- CARD 2: UNDERTOW (2027) ----------
        let r2 = Rect::new(right_x, card_y, card_w, card_h);
        let hover2 = r2.contains(vec2(mouse_position().0, mouse_position().1));
        panel(r2, if hover2 { Color { r: 0.02, g: 0.06, b: 0.10, a: 0.94 } } else { Color { r: 0.015, g: 0.035, b: 0.06, a: 0.90 } }, if hover2 { CYAN } else { Color { r: 0.15, g: 0.45, b: 0.65, a: 0.6 } });

        let mut y2 = r2.y + 26.0;
        self.ui.label(r2.x + 22.0, y2, 11.0, AMBER, "OPERATION UNDERTOW // 2027");
        y2 += 24.0;
        self.ui.bold(r2.x + 22.0, y2, 24.0, CYAN, "UNDERTOW");
        y2 += 10.0;
        draw_rectangle(r2.x + 22.0, y2, r2.w - 44.0, 1.0, Color { a: 0.4, ..CYAN });
        y2 += 18.0;

        self.ui.bold(r2.x + 22.0, y2, 12.0, TEXT, "THEATRE: Sea Floor and Trenches");
        y2 += 18.0;
        self.ui.text(r2.x + 22.0, y2, 10.5, DIM, "The same landings, seen from below: craft that enter the sea and do not come back up.");
        y2 += 15.0;
        self.ui.text(r2.x + 22.0, y2, 10.5, DIM, "Contacts are working the deep trenches, cutting cables and shipping lanes above.");
        y2 += 15.0;
        self.ui.text(r2.x + 22.0, y2, 10.5, DIM, "Command sea-floor stations with pressure-rated kit and dive weapons.");
        y2 += 26.0;

        self.ui.bold(r2.x + 22.0, y2, 11.5, CYAN, "COMMAND SPECIFICATIONS:");
        y2 += 18.0;
        self.ui.text(r2.x + 22.0, y2, 10.5, TEXT, "• CRAFT: Gannet transport sub, Skua attack sub");
        y2 += 16.0;
        self.ui.text(r2.x + 22.0, y2, 10.5, TEXT, "• ARSENAL: Dive rifles and bolt guns now; cav and pressure weapons later");
        y2 += 16.0;
        self.ui.text(r2.x + 22.0, y2, 10.5, TEXT, "• FACILITIES: Wet docks, search sonar, wet labs, holding tank");
        y2 += 16.0;
        self.ui.text(r2.x + 22.0, y2, 10.5, TEXT, "• FUNDING: 13 sea-lane groups ($6,000,000/mo to start)");
        y2 += 16.0;
        self.ui.text(r2.x + 22.0, y2, 10.5, TEXT, "• FINAL OBJECTIVE: The Root, Verity Deep, South Pacific");

        let btn_rect2 = Rect::new(r2.x + 22.0, r2.y + r2.h - 52.0, r2.w - 44.0, 38.0);
        if button(&self.ui, btn_rect2, "BEGIN UNDERTOW [2027]", Btn::Primary, true) {
            self.start_interactive_campaign(1);
            return;
        }

        // Return button
        let back_w = 180.0;
        let back_r = Rect::new(w * 0.5 - back_w * 0.5, h - 48.0, back_w, 32.0);
        if button(&self.ui, back_r, "RETURN TO TITLE", Btn::Ghost, true) {
            self.debrief_ui.pending_seed = None;
            self.debrief_ui.seed_editing = false;
            self.screen = Screen::Title;
        }
    }

    fn draw_situation_map(&mut self) {
        let t = self.elapsed;
        self.globe.time = t;
        self.globe.draw(t);
        let w = screen_width(); let h = screen_height();
        let panel_w = (w * 0.34).clamp(250.0, 360.0);

        let (mx, my) = mouse_position();
        let mouse_on_globe = mx < w - panel_w && my > 44.0 && my < h - 44.0 && !self.placing_base;
        let hovered_nation_idx = if mouse_on_globe {
            if let Some((mlat, mlon)) = self.globe.screen_to_latlon(vec2(mx, my)) {
                let is_sea = self.data.is_water(mlat, mlon);
                self.find_nearest_nation(mlat, mlon, is_sea && self.water_unlocked)
            } else {
                None
            }
        } else {
            None
        };
        let hovered_nation_name = hovered_nation_idx.map(|idx| self.nations[idx].name.clone());

        // -------- country & sea-lane group borders
        for border in COUNTRY_BORDERS {
            let is_hovered = hovered_nation_name.as_deref() == Some(border.name);
            let nation_match = self.nations.iter().find(|n| n.name == border.name);
            let is_pact = nation_match.map(|n| n.pact_signed).unwrap_or(false);

            let (col, thickness) = if is_hovered {
                (AMBER, 2.0)
            } else if is_pact {
                (Color { r: 0.9, g: 0.2, b: 0.2, a: 0.75 }, 1.5)
            } else if border.game == 1 {
                (Color { r: 0.15, g: 0.55, b: 0.75, a: 0.40 }, 1.0)
            } else {
                (Color { r: 0.15, g: 0.65, b: 0.35, a: 0.45 }, 1.0)
            };

            for i in 0..border.points.len() {
                let next_i = (i + 1) % border.points.len();
                let (la1, lo1) = border.points[i];
                let (la2, lo2) = border.points[next_i];
                let steps = 3;
                let mut prev_proj: Option<Vec2> = None;
                for s in 0..=steps {
                    let f = s as f32 / steps as f32;
                    let la = la1 + (la2 - la1) * f;
                    let lo = lo1 + (lo2 - lo1) * f;
                    if let Some((p, z)) = self.globe.project(la, lo) {
                        if z > 0.05 {
                            if let Some(pp) = prev_proj {
                                draw_line(pp.x, pp.y, p.x, p.y, thickness, col);
                            }
                            prev_proj = Some(p);
                        } else {
                            prev_proj = None;
                        }
                    } else {
                        prev_proj = None;
                    }
                }
            }
        }

        // -------- markers
        let mut hover_text: Option<(Vec2, String, Color)> = None;
        for (i, b) in self.bases.iter().enumerate() {
            if let Some((p, _)) = self.globe.project(b.lat, b.lon) {
                let selected = i == self.selected_base;
                glow(p.x, p.y, if selected { 22.0 } else { 15.0 }, if b.water { CYAN } else { ui::GREEN }, 0.9);
                draw_poly(p.x, p.y, 6, if selected { 8.0 } else { 6.0 }, 0.0, if b.water { Color { a: 0.9, ..CYAN } } else { Color { a: 0.9, ..ui::GREEN } });
                draw_circle(p.x, p.y, 2.5, ui::WHITE);
                if p.distance(vec2(mouse_position().0, mouse_position().1)) < 18.0 {
                    hover_text = Some((p + vec2(12.0, -10.0), b.name.clone(), CYAN));
                }
                self.ui.text(p.x - self.ui.width(9.0, &b.name) * 0.5, p.y + 20.0, 9.0, Color { a: 0.8, ..TEXT }, &b.name);
            }
        }
        for (i, s) in self.sites.iter().enumerate() {
            if let Some((p, _)) = self.globe.project(s.lat, s.lon) {
                let col = match s.kind { SiteKind::Raid => ui::RED, SiteKind::Final => AMBER, SiteKind::Underwater => CYAN, _ => AMBER };
                let pulse = 1.0 + (t * 3.0 + i as f32).sin() * 0.15;
                glow(p.x, p.y, 18.0 * pulse, col, 1.0);
                draw_circle_lines(p.x, p.y, 8.0 * pulse, 1.5, col);
                draw_line(p.x - 11.0, p.y, p.x - 4.0, p.y, 1.5, col);
                draw_line(p.x + 4.0, p.y, p.x + 11.0, p.y, 1.5, col);
                draw_line(p.x, p.y - 11.0, p.x, p.y - 4.0, 1.5, col);
                draw_line(p.x, p.y + 4.0, p.x, p.y + 11.0, 1.5, col);
                if self.selected_site == Some(i) {
                    draw_circle_lines(p.x, p.y, 14.0, 1.0, AMBER);
                }
                if p.distance(vec2(mouse_position().0, mouse_position().1)) < 20.0 {
                    hover_text = Some((p + vec2(12.0, -10.0), s.name.clone(), col));
                }
            }
        }
        for (i, u) in self.ufos.iter().enumerate() {
            if let Some((p, _)) = self.globe.project(u.lat, u.lon) {
                let col = if u.underwater { CYAN } else { ui::RED };
                let pulse = 1.0 + (t * 4.0 + i as f32).sin() * 0.2;
                glow(p.x, p.y, 14.0 * pulse, col, 0.8);
                draw_poly(p.x, p.y, 3, 6.0, -std::f32::consts::FRAC_PI_2, col);
                draw_circle_lines(p.x, p.y, 12.0 * pulse, 1.0, Color { a: 0.6, ..col });
                if p.distance(vec2(mouse_position().0, mouse_position().1)) < 18.0 {
                    hover_text = Some((p + vec2(12.0, -10.0), if u.underwater { "SUBMERSIBLE CONTACT".into() } else { "UNIDENTIFIED CRAFT".into() }, col));
                }
            }
        }
        if self.placing_base {
            let (mx, my) = mouse_position();
            if let Some((lat, lon)) = self.globe.screen_to_latlon(vec2(mx, my)) {
                let water = self.data.is_water(lat, lon);
                let ok = !water || self.water_unlocked;
                let col = if ok { ui::GREEN } else { ui::RED };
                draw_circle_lines(mx, my, 26.0, 1.5, col);
                draw_line(mx - 34.0, my, mx + 34.0, my, 1.0, col);
                draw_line(mx, my - 34.0, mx, my + 34.0, 1.0, col);
                self.ui.text(mx + 34.0, my, 11.0, col, if water { "WATER BASE — $1.5M" } else { "LAND BASE — $1.0M" });
            }
        }

        // -------- top bar
        draw_rectangle(0.0, 0.0, w, 44.0, Color { r: 0.015, g: 0.035, b: 0.050, a: 0.96 });
        draw_rectangle(0.0, 44.0, w, 1.0, Color { a: 0.5, ..CYAN });
        self.ui.label(14.0, 28.0, 13.0, CYAN, "SITUATION MAP");
        self.ui.text(140.0, 27.0, 12.0, TEXT, &self.date.pretty());
        self.ui.text(276.0, 27.0, 12.0, DIM, &self.date.hhmm());
        self.ui.text(330.0, 27.0, 12.0, ui::GREEN, &format!("${}", fmt_money(self.funds)));
        self.ui.text(440.0, 27.0, 11.0, DIM, "SCORE");
        self.ui.text(482.0, 27.0, 12.0, if self.score >= 0 { ui::GREEN } else { ui::RED }, &format!("{}", self.score));
        // speed buttons
        let mut bx = w - panel_w - 152.0;
        if button(&self.ui, Rect::new(bx, 8.0, 28.0, 26.0), if self.paused { ">" } else { "||" }, Btn::Normal, true) {
            self.paused = !self.paused;
        }
        bx += 32.0;
        for i in 0..5 {
            let sel = self.speed == i && !self.paused;
            let r = Rect::new(bx, 8.0, 22.0, 26.0);
            let col = if sel { AMBER } else { DIM };
            draw_rectangle(r.x, r.y, r.w, r.h, if sel { Color { r: 0.16, g: 0.12, b: 0.05, a: 1.0 } } else { Color { a: 0.6, ..PANEL } });
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, col);
            self.ui.bcenter(r.x + r.w * 0.5, r.y + 18.0, 11.0, col, SPEED_LABEL[i]);
            if r.contains(vec2(mouse_position().0, mouse_position().1)) && is_mouse_button_released(MouseButton::Left) {
                self.speed = i; self.paused = false;
            }
            bx += 24.0;
        }

        // -------- campaign progress (left)
        let px = 12.0;
        let py = 56.0;
        let pr = Rect::new(px, py, 268.0, 64.0);
        panel(pr, Color { a: 0.94, ..PANEL }, Color { a: 0.65, ..CYAN });
        self.ui.label(pr.x + 10.0, pr.y + 16.0, 9.5, CYAN, "CAMPAIGN 1 // LANDFALL");
        bar(Rect::new(pr.x + 10.0, pr.y + 24.0, pr.w - 20.0, 5.0), self.missions_won as f32, 12.0, CYAN, Color { a: 0.25, ..BLACK });
        self.ui.text(pr.x + 10.0, pr.y + 47.0, 9.5, TEXT, &format!("{} / 12 OPS", self.missions_won.min(12)));
        let front = if self.water_unlocked { "UNDERTOW OPEN" } else { "UNDERTOW LOCKED" };
        let fcol = if self.water_unlocked { AMBER } else { DIM };
        self.ui.label(pr.right() - self.ui.bwidth(9.5, front) - 10.0, pr.y + 47.0, 9.5, fcol, front);

        // -------- event log (left, below progress). Newest first so the
        // bottom of the panel can never cut a line in half.
        let log_r = Rect::new(12.0, 126.0, 268.0, h - 196.0);
        panel(log_r, Color { a: 0.82, ..PANEL }, Color { a: 0.45, ..CYAN_DIM });
        self.ui.label(log_r.x + 10.0, log_r.y + 18.0, 10.0, CYAN, "OPERATIONS LOG");
        let max_lines = ((log_r.h - 44.0) / 13.0).max(1.0) as usize;
        let mut lines: Vec<(String, Color, f32)> = Vec::new();
        'outer: for l in self.log.iter().rev() {
            for line in wrap(&self.ui, &l.text, 10.0, log_r.w - 20.0) {
                lines.push((line, l.color, l.age));
                if lines.len() >= max_lines { break 'outer; }
            }
        }
        let mut yy = log_r.y + 38.0;
        for (line, col, age) in &lines {
            let a = (1.1 - age / 60.0).clamp(0.3, 1.0);
            self.ui.text(log_r.x + 10.0, yy, 10.0, Color { a, ..*col }, line);
            yy += 13.0;
        }

        // -------- right panel
        let rx = w - panel_w;
        draw_rectangle(rx, 44.0, panel_w, h - 44.0, Color { r: 0.012, g: 0.028, b: 0.040, a: 0.94 });
        draw_rectangle(rx, 44.0, 1.0, h - 44.0, Color { a: 0.5, ..CYAN });
        let mut y = 56.0;
        // selected contact
        if let Some(ui) = self.selected_ufo {
            if let Some(u) = self.ufos.get(ui).cloned() {
                self.ui.label(rx + 14.0, y, 11.0, ui::RED, "HOSTILE CONTACT");
                y += 20.0;
                self.ui.bold(rx + 14.0, y, 16.0, TEXT, if u.underwater { "SUBMERSIBLE" } else { "UNIDENTIFIED CRAFT" });
                y += 18.0;
                self.ui.text(rx + 14.0, y, 11.0, DIM, &format!("CLASS {}", match u.kind { UfoKind::Spore => "SPORE", UfoKind::Burr => "BURR", UfoKind::Thorn => "THORN", UfoKind::Rhizome => "RHIZOME", UfoKind::Taproot => "TAPROOT" }));
                y += 22.0;
                if button(&self.ui, Rect::new(rx + 14.0, y, panel_w - 28.0, 34.0), "SCRAMBLE INTERCEPTOR", Btn::Danger, true) {
                    self.scramble_interceptor(ui);
                }
                y += 42.0;
                if button(&self.ui, Rect::new(rx + 14.0, y, panel_w - 28.0, 28.0), "CANCEL TRACK", Btn::Ghost, true) {
                    self.selected_ufo = None;
                }
            }
        } else if let Some(si) = self.selected_site {
            if let Some(s) = self.sites.get(si).cloned() {
                let col = if s.raid { ui::RED } else { AMBER };
                self.ui.label(rx + 14.0, y, 11.0, col, if s.raid { "CITY RAID" } else { "MISSION TARGET" });
                y += 22.0;
                self.ui.bold(rx + 14.0, y, 16.0, TEXT, &s.name);
                y += 20.0;
                self.ui.text(rx + 14.0, y, 11.0, DIM, if s.underwater { "UNDERWATER // DIVE GEAR REQUIRED" } else { "SURFACE // STANDARD GEAR" });
                y += 16.0;
                self.ui.text(rx + 14.0, y, 11.0, DIM, &format!("HOSTILES: APPROX {}", s.aliens.len()));
                y += 16.0;
                self.ui.text(rx + 14.0, y, 11.0, DIM, &format!("RECOVERY VALUE: ${}", fmt_money(s.reward)));
                y += 22.0;
                let ready = self.ready_soldiers();
                self.ui.text(rx + 14.0, y, 11.0, if ready > 0 { ui::GREEN } else { ui::RED }, &format!("SQUAD READY: {}/8", ready));
                y += 16.0;
                if button(&self.ui, Rect::new(rx + 14.0, y, panel_w - 28.0, 38.0), "LAUNCH MISSION", Btn::Primary, ready > 0) {
                    self.launch_selected_site();
                }
                y += 46.0;
                if button(&self.ui, Rect::new(rx + 14.0, y, panel_w - 28.0, 26.0), "ENTER BASE", Btn::Normal, true) {
                    self.selected_base = 0;
                    self.base_return_zoom = self.globe.zoom;
                    let b = self.bases[0].clone();
                    self.globe.start_zoom(ZoomDir::In, b.lat, b.lon, 1.0);
                }
            }
        } else {
            // base overview
            let b = self.bases.get(self.selected_base).cloned();
            if let Some(b) = b {
                self.ui.label(rx + 14.0, y, 11.0, CYAN, "COMMAND BASE");
                y += 22.0;
                self.ui.bold(rx + 14.0, y, 17.0, TEXT, &b.name);
                y += 18.0;
                self.ui.text(rx + 14.0, y, 11.0, DIM, &format!("{:.1}°{}  {:.1}°{}", b.lat.abs(), if b.lat >= 0.0 { "N" } else { "S" }, b.lon.rem_euclid(360.0), "E"));
                y += 22.0;
                self.ui.text(rx + 14.0, y, 11.0, TEXT, &format!("PERSONNEL {}   READY {}", self.soldiers.len(), self.ready_soldiers()));
                y += 16.0;
                self.ui.text(rx + 14.0, y, 11.0, TEXT, &format!("CONTACTS {}   SITES {}", self.ufos.len(), self.sites.len()));
                y += 24.0;
                if button(&self.ui, Rect::new(rx + 14.0, y, panel_w - 28.0, 38.0), "ENTER BASE", Btn::Primary, true) {
                    self.base_return_zoom = self.globe.zoom;
                    self.globe.start_zoom(ZoomDir::In, b.lat, b.lon, 1.0);
                }
                y += 46.0;
                if button(&self.ui, Rect::new(rx + 14.0, y, panel_w - 28.0, 28.0), "BUILD NEW BASE", Btn::Normal, true) {
                    self.placing_base = true;
                    self.toast("CLICK THE GLOBE TO PLACE A BASE");
                }
            }
        }
        // contacts / sites list
        let mut ly = (h * 0.40).max(y + 20.0);
        self.ui.label(rx + 14.0, ly, 10.0, DIM, "ACTIVE SITES");
        ly += 14.0;
        let site_rows: Vec<(usize, String, bool, bool)> = self.sites.iter().enumerate().take(4).map(|(i, s)| (i, s.name.clone(), s.raid, s.underwater)).collect();
        for (i, name, raid, underwater) in site_rows {
            let r = Rect::new(rx + 10.0, ly, panel_w - 20.0, 30.0);
            let hover = r.contains(vec2(mouse_position().0, mouse_position().1));
            draw_rectangle(r.x, r.y, r.w, r.h, if hover { Color { a: 0.18, ..PANEL_2 } } else { Color { a: 0.08, ..PANEL } });
            let col = if raid { ui::RED } else { AMBER };
            draw_rectangle(r.x, r.y, 2.0, r.h, col);
            self.ui.text(r.x + 8.0, r.y + 13.0, 10.0, TEXT, &name);
            self.ui.text(r.x + 8.0, r.y + 25.0, 9.0, DIM, if underwater { "UNDERWATER" } else { "SURFACE" });
            if hover && is_mouse_button_released(MouseButton::Left) { self.select_site(i); }
            ly += 34.0;
        }
        // hostile contacts
        ly += 12.0;
        self.ui.label(rx + 14.0, ly, 10.0, DIM, "HOSTILE CONTACTS");
        ly += 14.0;
        let contact_rows: Vec<(usize, bool, bool)> = self.ufos.iter().enumerate().take(3).map(|(i, u)| (i, u.underwater, u.raid)).collect();
        if contact_rows.is_empty() {
            self.ui.text(rx + 14.0, ly + 10.0, 9.0, Color { a: 0.5, ..DIM }, "NO ACTIVE CONTACTS");
            ly += 22.0;
        }
        for (i, underwater, raid) in contact_rows {
            let r = Rect::new(rx + 10.0, ly, panel_w - 20.0, 26.0);
            let hover = r.contains(vec2(mouse_position().0, mouse_position().1));
            draw_rectangle(r.x, r.y, r.w, r.h, if self.selected_ufo == Some(i) { Color { r: 0.16, g: 0.05, b: 0.05, a: 1.0 } } else if hover { Color { a: 0.15, ..PANEL_2 } } else { Color { a: 0.05, ..PANEL } });
            draw_rectangle(r.x, r.y, 2.0, r.h, if raid { ui::RED } else if underwater { CYAN } else { ui::RED });
            self.ui.text(r.x + 8.0, r.y + 17.0, 9.5, TEXT, if underwater { "SUBMERSIBLE CONTACT" } else if raid { "RAID CRAFT" } else { "UNIDENTIFIED CRAFT" });
            if hover && is_mouse_button_released(MouseButton::Left) { self.selected_ufo = Some(i); self.selected_site = None; }
            ly += 29.0;
        }
        // bases
        ly += 10.0;
        self.ui.label(rx + 14.0, ly, 10.0, DIM, "BASES");
        ly += 14.0;
        let base_rows: Vec<(usize, String, bool, f32, f32)> = self.bases.iter().enumerate().map(|(i, b)| (i, b.name.clone(), b.water, b.lat, b.lon)).collect();
        for (i, name, water, lat, lon) in base_rows {
            let r = Rect::new(rx + 10.0, ly, panel_w - 20.0, 26.0);
            let hover = r.contains(vec2(mouse_position().0, mouse_position().1));
            draw_rectangle(r.x, r.y, r.w, r.h, if hover { Color { a: 0.15, ..PANEL_2 } } else { Color { a: 0.05, ..PANEL } });
            self.ui.text(r.x + 8.0, r.y + 17.0, 10.0, if water { CYAN } else { TEXT }, &name);
            if hover && is_mouse_button_released(MouseButton::Left) {
                self.selected_base = i;
                self.base_return_zoom = self.globe.zoom;
                self.globe.start_zoom(ZoomDir::In, lat, lon, 1.0);
            }
            ly += 29.0;
        }

        // -------- bottom bar
        draw_rectangle(0.0, h - 44.0, w, 44.0, Color { r: 0.012, g: 0.028, b: 0.040, a: 0.94 });
        draw_rectangle(0.0, h - 44.0, w, 1.0, Color { a: 0.4, ..CYAN_DIM });
        self.ui.text(14.0, h - 18.0, 10.0, DIM, "DRAG ROTATE   WHEEL ZOOM   CLICK BASE TO ENTER   CLICK SITE/CONTACT TO ACT");
        let mp = mouse_position();
        if let Some((lat, lon)) = self.globe.screen_to_latlon(vec2(mp.0, mp.1)) {
            let lon = (lon + 540.0) % 360.0 - 180.0;
            self.ui.text(w * 0.44, h - 18.0, 9.0, Color { a: 0.6, ..DIM },
                &format!("{:.1}°{}  {:.1}°{}", lat.abs(), if lat >= 0.0 { "N" } else { "S" }, lon.abs(), if lon >= 0.0 { "E" } else { "W" }));
        }
        self.ui.text(w - panel_w + 14.0, h - 18.0, 10.0, DIM, if self.water_unlocked { "UNDERTOW ACTIVE" } else { "LANDFALL ACTIVE" });

        // -------- hovered territory dossier HUD
        if let Some(hn_idx) = hovered_nation_idx {
            let n = &self.nations[hn_idx];
            let box_w = 360.0;
            let box_h = 76.0;
            let box_x = 18.0;
            let box_y = h - 44.0 - box_h - 12.0;
            panel(Rect::new(box_x, box_y, box_w, box_h), Color { a: 0.92, ..PANEL_2 }, if n.pact_signed { ui::RED } else { CYAN });
            self.ui.bold(box_x + 12.0, box_y + 18.0, 13.0, if n.pact_signed { ui::RED } else { AMBER }, &format!("TERRITORY: {}", n.name));
            self.ui.text(box_x + 12.0, box_y + 34.0, 10.5, TEXT, &format!("FUNDING: ${}/MO  //  PANIC: {}%  //  SAT: {}%", fmt_money(n.funding), n.panic, n.satisfaction));
            let status_str = if n.pact_signed {
                "STATUS: COMPROMISED // INFILTRATED BY ALIEN FORCES"
            } else {
                &format!("ACTIVITY: +{} HEARTH / +{} ALIEN", n.defence_activity, n.alien_activity)
            };
            self.ui.text(box_x + 12.0, box_y + 50.0, 9.5, if n.pact_signed { ui::RED } else { ui::GREEN }, status_str);
            let zone_type = if n.game == 1 { "SEA-LANE GROUP WATERS" } else { "CHARTER STATE AIRSPACE" };
            self.ui.text(box_x + 12.0, box_y + 64.0, 8.5, DIM, zone_type);
        }

        // help overlay
        if self.show_help {
            let hr = Rect::new(w * 0.16, h * 0.20, w * 0.55, h * 0.58);
            panel(hr, PANEL, CYAN);
            self.ui.bold(hr.x + 20.0, hr.y + 30.0, 18.0, CYAN, "SITUATION MAP CONTROLS");
            let lines = [
                "Drag the globe to rotate it. Use the wheel to zoom in and out.",
                "Click a base marker to dive all the way into the base.",
                "Mouse wheel back out from a base to return to orbit.",
                "Click a crash site or city raid, then LAUNCH MISSION.",
                "Click a hostile contact, then SCRAMBLE INTERCEPTOR.",
                "Speeds 1-5 advance time. Pause stops the world.",
                "Each campaign is chosen from the campaign screen.",
            ];
            let mut yy = hr.y + 58.0;
            for l in lines { self.ui.text(hr.x + 20.0, yy, 12.0, TEXT, l); yy += 22.0; }
            if button(&self.ui, Rect::new(hr.x + hr.w - 130.0, hr.y + hr.h - 46.0, 110.0, 30.0), "CLOSE", Btn::Normal, true) { self.show_help = false; }
        }
        if let Some((p, text, col)) = hover_text {
            let tw = self.ui.width(10.0, &text) + 16.0;
            let rr = Rect::new((p.x).min(w - panel_w - tw - 6.0).max(6.0), p.y - 26.0, tw, 20.0);
            draw_rectangle(rr.x, rr.y, rr.w, rr.h, Color { a: 0.9, ..BG });
            draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, 1.0, Color { a: 0.6, ..col });
            self.ui.text(rr.x + 8.0, rr.y + 14.0, 10.0, col, &text);
        }
    }

    fn draw_debrief(&mut self) {
        let w = screen_width(); let h = screen_height();
        draw_rectangle(0.0, 0.0, w, h, Color { a: 0.58, ..BLACK });
        let r = Rect::new(w * 0.16, h * 0.13, w * 0.68, h * 0.72);
        panel(r, PANEL, CYAN);
        self.ui.label(r.x + 24.0, r.y + 28.0, 10.0, DIM, "AFTER-ACTION REPORT");
        self.ui.bold(r.x + 24.0, r.y + 52.0, 24.0, CYAN, "MISSION DEBRIEF");
        self.ui.bold(r.x + 24.0, r.y + 78.0, 13.0, TEXT, &self.ui.fit(13.0, &self.last_mission, (r.w - 260.0).max(180.0), true));
        draw_rectangle(r.x + 24.0, r.y + 90.0, r.w - 48.0, 1.0, Color { a: 0.45, ..CYAN_DIM });
        let stats = [
            ("HOSTILES DOWN", format!("{}", self.last_kills), ui::GREEN),
            ("SOLDIERS LOST", format!("{}", self.last_lost), if self.last_lost > 0 { ui::RED } else { TEXT }),
            ("SHOTS FIRED", format!("{}", self.last_shots), TEXT),
            ("ACCURACY", if self.last_shots > 0 { format!("{}%", self.last_hits * 100 / self.last_shots) } else { "—".into() }, CYAN),
            ("RECOVERY", format!("${}", fmt_money(self.last_reward)), AMBER),
            ("SCORE", format!("{}", self.score), if self.score >= 0 { ui::GREEN } else { ui::RED }),
        ];
        for (i, (label, value, col)) in stats.iter().enumerate() {
            let col_i = i % 3;
            let row_i = i / 3;
            let sx = r.x + 28.0 + col_i as f32 * ((r.w - 56.0) / 3.0);
            let sy = r.y + 126.0 + row_i as f32 * 58.0;
            self.ui.label(sx, sy, 8.0, DIM, label);
            self.ui.bold(sx, sy + 22.0, 20.0, *col, value);
        }
        let last = self.log.iter().rev().take(3).map(|l| l.text.clone()).collect::<Vec<_>>();
        let mut y = r.y + 252.0;
        for l in last.iter().rev() {
            for line in wrap(&self.ui, l, 11.0, r.w - 56.0) { self.ui.text(r.x + 28.0, y, 11.0, TEXT, &line); y += 17.0; }
        }
        self.ui.text(r.x + 28.0, r.y + r.h - 62.0, 9.0, DIM, &format!("FUNDS ${}   OPERATIONS {}   DATE {}", fmt_money(self.funds), self.missions_won, self.date.pretty()));
        if button(&self.ui, Rect::new(r.x + r.w - 264.0, r.y + r.h - 54.0, 240.0, 36.0), "RETURN TO SITUATION MAP", Btn::Primary, !self.debrief_ui.roll_log_open) {
            self.screen = Screen::SituationMap;
            self.paused = false;
            if !self.won && self.missions_won >= 12 && self.water_unlocked && self.sites.iter().any(|s| s.kind == SiteKind::Final) {
                self.selected_site = self.sites.iter().position(|s| s.kind == SiteKind::Final);
            }
        }
        debrief_ui::draw_debrief_roll_log(self);
    }

    fn draw_event(&mut self) {
        let w = screen_width(); let h = screen_height();
        draw_rectangle(0.0, 0.0, w, h, Color { a: 0.65, ..BLACK });
        let r = Rect::new(w * 0.16, h * 0.12, w * 0.68, h * 0.74);
        panel(r, PANEL, AMBER);
        self.ui.label(r.x + 24.0, r.y + 30.0, 11.0, AMBER, "PRIORITY TRANSMISSION");
        self.ui.bold(r.x + 24.0, r.y + 62.0, 26.0, TEXT, &self.event_title);
        draw_rectangle(r.x + 24.0, r.y + 74.0, 260.0, 2.0, AMBER);
        let mut y = r.y + 104.0;
        for line in self.event_body.lines() {
            for wl in wrap(&self.ui, line, 12.0, r.w - 48.0) { self.ui.text(r.x + 24.0, y, 12.0, TEXT, &wl); y += 18.0; }
            y += 4.0;
        }
        if button(&self.ui, Rect::new(r.x + r.w - 174.0, r.y + r.h - 54.0, 152.0, 36.0), "ACKNOWLEDGE", Btn::Amber, true) {
            let next = self.event_next;
            self.screen = next;
            self.paused = false;
        }
    }

    fn draw_end(&mut self) {
        let w = screen_width(); let h = screen_height();
        draw_rectangle(0.0, 0.0, w, h, Color { a: 0.88, ..BLACK });
        let title_text = if self.won {
            if self.campaign_type == 1 { "THE DEEP IS SILENT" } else { "THE MOON IS SILENT" }
        } else {
            "EARTH HAS FALLEN"
        };
        let body_text = if self.won {
            if self.campaign_type == 1 {
                "The Root at Verity Deep is dead. The sea lanes are open again."
            } else {
                "The Seed on the far side is dead. Nothing more is coming from the Moon."
            }
        } else {
            "The Charter Assembly has dissolved. There is no one left to pay for the defence."
        };
        self.ui.bcenter(w * 0.5, h * 0.32, 40.0, if self.won { AMBER } else { ui::RED }, title_text);
        self.ui.center(w * 0.5, h * 0.42, 15.0, TEXT, body_text);
        self.ui.center(w * 0.5, h * 0.50, 12.0, DIM, &format!("FINAL SCORE {}   OPERATIONS {}", self.score, if self.campaign_type == 1 { self.water_missions } else { self.missions_won }));
        if button(&self.ui, Rect::new(w * 0.5 - 110.0, h * 0.62, 220.0, 42.0), "NEW CAMPAIGN", Btn::Primary, true) {
            let salt = self.frame ^ self.campaign_seed.rotate_left(13);
            self.campaign_seed = self.debrief_ui.prepare_campaign_select(self.dbg_seed, salt);
            self.screen = Screen::CampaignSelect;
        }
    }

    fn draw_assembly_report(&mut self) {
        let w = screen_width(); let h = screen_height();
        draw_rectangle(0.0, 0.0, w, h, Color { a: 0.94, ..BG });

        let Some(rep) = self.last_report.clone() else {
            self.screen = Screen::SituationMap;
            return;
        };

        let card_w = (w * 0.76).clamp(600.0, 1100.0);
        let card_h = (h * 0.84).clamp(500.0, 800.0);
        let cx = (w - card_w) * 0.5;
        let cy = (h - card_h) * 0.5;
        let r = Rect::new(cx, cy, card_w, card_h);
        panel(r, PANEL, CYAN);

        // Header
        self.ui.label(r.x + 24.0, r.y + 24.0, 11.0, CYAN, "JTF HEARTH // MONTHLY REVIEW // RESTRICTED");
        self.ui.bold(r.x + 24.0, r.y + 50.0, 22.0, TEXT, "CHARTER ASSEMBLY // FUNDING STATES");
        self.ui.text(r.x + r.w - 240.0, r.y + 50.0, 12.0, DIM, &format!("{} {}", rep.month.name(), rep.year));
        draw_rectangle(r.x + 24.0, r.y + 64.0, r.w - 48.0, 1.0, Color { a: 0.5, ..CYAN_DIM });

        // Rating Banner
        let (rating_col, rating_text) = match rep.rating {
            "EXCELLENT" => (ui::GREEN, "EXCELLENT: The Assembly is satisfied on every count. Several states are raising their contributions."),
            "GOOD" => (CYAN, "GOOD: Delegates are content with the month's work. Interceptions are keeping pace with the contacts."),
            "SATISFACTORY" => (TEXT, "SATISFACTORY: The Assembly notes activity that went unanswered. Hold the line and confidence will hold with it."),
            "POOR" => (AMBER, "POOR: Too many contacts went unchallenged and too many people were hurt. Contributions are being cut."),
            _ => (ui::RED, "TERRIBLE: The month was a failure. Panic is spreading faster than the task force can answer it. Fix this now."),
        };
        let b_r = Rect::new(r.x + 24.0, r.y + 74.0, r.w - 48.0, 48.0);
        draw_rectangle(b_r.x, b_r.y, b_r.w, b_r.h, Color { a: 0.15, ..rating_col });
        draw_rectangle_lines(b_r.x, b_r.y, b_r.w, b_r.h, 1.0, rating_col);
        self.ui.bold(b_r.x + 16.0, b_r.y + 20.0, 13.0, rating_col, &format!("OVERALL RATING: {}", rep.rating));
        self.ui.text(b_r.x + 16.0, b_r.y + 36.0, 10.0, TEXT, rating_text);

        // Two columns: Left = Financial Ledger, Right = Personnel & Promotions / Directives
        let col_w = (r.w - 64.0) * 0.5;

        // Left: Financial Statement
        let fx = r.x + 24.0;
        let mut fy = r.y + 140.0;
        self.ui.label(fx, fy, 11.0, CYAN, "MONTHLY FINANCIAL STATEMENT");
        fy += 16.0;
        draw_rectangle(fx, fy, col_w, 1.0, Color { a: 0.35, ..CYAN_DIM });
        fy += 12.0;

        let statement = [
            ("TOTAL ASSEMBLY FUNDING", format!("+${}", fmt_money(rep.total_funding)), ui::GREEN),
            ("BASE FACILITIES UPKEEP", format!("-${}", fmt_money(rep.facility_maint)), AMBER),
            ("CRAFT FLEET MAINTENANCE", format!("-${}", fmt_money(rep.craft_maint)), AMBER),
            ("MESS & RATIONS", format!("-${}", fmt_money(rep.food_maint)), AMBER),
            ("SCRUBBING", format!("-${}", fmt_money(rep.scrub_maint)), AMBER),
            ("SOLDIER SALARIES", format!("-${}", fmt_money(rep.soldier_salaries)), DIM),
            ("SCIENTIST SALARIES", format!("-${}", fmt_money(rep.scientist_salaries)), DIM),
            ("ENGINEER SALARIES", format!("-${}", fmt_money(rep.engineer_salaries)), DIM),
            ("TOTAL EXPENDITURES", format!("-${}", fmt_money(rep.total_expenses)), ui::RED),
            ("NET MONTHLY BALANCE", format!("{}${}", if rep.net_balance >= 0 { "+" } else { "-" }, fmt_money(rep.net_balance.abs())), if rep.net_balance >= 0 { ui::GREEN } else { ui::RED }),
        ];

        for (item, val, col) in statement {
            self.ui.text(fx + 6.0, fy + 12.0, 10.0, TEXT, item);
            self.ui.bold(fx + col_w - self.ui.bwidth(11.0, &val) - 6.0, fy + 12.0, 11.0, col, &val);
            fy += 24.0;
        }

        // Right Column: Field Promotions & Directives
        let rx = r.x + 24.0 + col_w + 16.0;
        let mut ry = r.y + 140.0;
        self.ui.label(rx, ry, 11.0, CYAN, "PERSONNEL CITATIONS & FIELD PROMOTIONS");
        ry += 16.0;
        draw_rectangle(rx, ry, col_w, 1.0, Color { a: 0.35, ..CYAN_DIM });
        ry += 12.0;

        if rep.promotions.is_empty() {
            self.ui.text(rx + 6.0, ry + 12.0, 10.0, DIM, "NO OFFICER PROMOTIONS THIS CYCLE.");
            ry += 24.0;
        } else {
            for p in &rep.promotions {
                draw_circle(rx + 12.0, ry + 8.0, 3.5, ui::GREEN);
                self.ui.bold(rx + 24.0, ry + 12.0, 10.5, TEXT, p);
                ry += 22.0;
            }
        }

        ry += 16.0;
        self.ui.label(rx, ry, 11.0, AMBER, "INTELLIGENCE BRIEFING // GEOPOLITICAL ADVISORY");
        ry += 16.0;
        draw_rectangle(rx, ry, col_w, 1.0, Color { a: 0.35, ..CYAN_DIM });
        ry += 12.0;
        let geopolitical = if self.score < -200 {
            "Some Charter states are being offered separate terms, and the unhappy ones are listening. Protect their cities or expect them to sign."
        } else {
            "No Charter state is known to be in talks with the enemy. Keep intercepting Spore and Burr craft before they can land."
        };
        for line in wrap(&self.ui, geopolitical, 10.0, col_w - 12.0) {
            self.ui.text(rx + 6.0, ry + 12.0, 10.0, DIM, &line);
            ry += 16.0;
        }

        // Button to proceed
        let btn_w = 220.0;
        let btn_h = 36.0;
        if button(&self.ui, Rect::new(r.x + r.w - btn_w - 24.0, r.y + r.h - btn_h - 18.0, btn_w, btn_h), "BACK TO SITUATION MAP", Btn::Primary, true) || is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Space) {
            self.screen = Screen::SituationMap;
            self.paused = false;
        }
    }
}

pub fn fmt_money(v: i64) -> String {
    let neg = v < 0;
    let s = v.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); }
        out.push(c);
    }
    if neg { format!("-{}", out) } else { out }
}

fn main() {
    if let Some(code) = bench::try_run_cli_from_env() {
        std::process::exit(code);
    }
    macroquad::Window::from_config(window_conf(), amain());
}

async fn amain() {
    macroquad::window::gl_set_drawcall_buffer_capacity(65_535, 400_000);
    let data = GameData::load();
    let ui = Ui::load();
    let audio = audio::SoundEffects::load().await;
    let mut game = Game::new(data, ui, audio);
    let args: Vec<String> = env::args().collect();
    let mut i = 1;
    let mut self_test_path: Option<String> = None;
    let mut demo_mode = false;
    // Debug flags are read first so they apply to whatever `--demo` starts.
    for k in 1..args.len() {
        let val = args.get(k + 1).cloned().unwrap_or_default();
        match args[k].as_str() {
            // local solar time at the site, e.g. --clock "2027-06-21 8am"
            "--clock" => { game.dbg_clock = sky::parse_clock(&val); if game.dbg_clock.is_none() { eprintln!("--clock: cannot read '{}'", val); } }
            // the last three are the heavy forms (bit 16)
            "--weather" => { game.dbg_weather = match val.as_str() { "clear" => Some(0), "rain" => Some(1), "snow" => Some(2), "dust" => Some(3), "storm" => Some(17), "blizzard" => Some(18), "duststorm" => Some(19), _ => None }; }
            // latitude,longitude in degrees, e.g. --site 64,-150; the biome follows the Earth map
            "--site" => { let mut it = val.split(',').map(|v| v.trim().parse::<f32>()); if let (Some(Ok(la)), Some(Ok(lo))) = (it.next(), it.next()) { game.dbg_site = Some((la.clamp(-89.0, 89.0), lo)); } else { eprintln!("--site: cannot read '{}'", val); } }
            "--biome" => { game.dbg_biome = val.parse().ok(); }
            "--seed" => {
                game.dbg_seed = val.parse().ok();
                // A given seed also seeds the dice of any battle started without a new campaign (demo paths).
                if let Some(n) = game.dbg_seed { game.campaign_seed = n; game.dice = Dice::from_seed(n); }
            }
            "--view" => { game.dbg_view = match val.as_str() { "wide" => 1, "tele" => 2, "low" => 3, _ => 0 }; }
            "--t" => { game.dbg_t = val.parse().unwrap_or(0.0); }
            "--frametime" => { game.dbg_frametime = true; }
            "--lights" => { game.dbg_lights = match val.as_str() { "on" => 1, "off" => 2, _ => 0 }; }
            "--give-slag" => {
                if let Some(n) = parse_give_slag_arg(&val) {
                    game.dbg_give_slag = n;
                    apply_give_slag_to_bases(&mut game.bases, n);
                } else {
                    eprintln!("--give-slag: cannot read '{}'", val);
                }
            }
            // effects to show, separated by commas, e.g. --fx flare,skyflare
            "--fx" => {
                for name in val.split(',').map(|n| n.trim()).filter(|n| !n.is_empty()) {
                    match name {
                        "flare" => game.dbg_fx |= 1,
                        "skyflare" => game.dbg_fx |= 2,
                        "fire" => game.dbg_fx |= fx_lights::FX_FIRE,
                        "glow" => game.dbg_fx |= fx_lights::FX_GLOW,
                        _ => eprintln!("--fx: unknown effect '{}'", name),
                    }
                }
            }
            _ => {}
        }
    }
    while i < args.len() {
        if args[i] == "--screenshot" && i + 1 < args.len() { game.screenshot = Some(args[i + 1].clone()); }
        else if args[i] == "--self-test" && i + 1 < args.len() { self_test_path = Some(args[i + 1].clone()); }
        else if args[i] == "--demo" && i + 1 < args.len() {
            demo_mode = true;
            game.demo = true;
            // A "sea-" prefix shows the same screen in the underwater campaign.
            let (demo_name, sea) = match args[i + 1].strip_prefix("sea-") {
                Some(rest) => (rest, true),
                None => (args[i + 1].as_str(), false),
            };
            game.new_campaign(if sea { 1 } else { 0 });
            match demo_name {
                "title" => { game.screen = Screen::Title; }
                "map" => { game.screen = Screen::SituationMap; }
                "campaign" => { game.screen = Screen::CampaignSelect; }
                "base" | "equip" => { game.screen = Screen::Base; game.base_tab = 0; }
                "facilities" => { game.screen = Screen::Base; game.base_tab = 1; }
                "research" => { game.screen = Screen::Base; game.base_tab = 2; }
                "workshop" => { game.screen = Screen::Base; game.base_tab = 3; }
                "market" => { game.screen = Screen::Base; game.base_tab = 4; }
                "fleet" => { game.screen = Screen::Base; game.base_tab = 5; }
                "finances" => { game.screen = Screen::Base; game.base_tab = 6; }
                "launch" => { game.screen = Screen::Base; game.base_tab = 7; }
                "assembly" => {
                    game.last_month = Month::Dec;
                    game.monthly_tick();
                }
                "editor" => { game.screen = Screen::Editor; game.selected_soldier = 0; }
                "dogfight" | "interception" => {
                    if game.ufos.is_empty() {
                        game.ufos.push(Ufo {
                            id: 99, lat: 28.0, lon: -40.0, target_lat: 30.0, target_lon: -35.0,
                            kind: UfoKind::Burr, underwater: sea, hp: 500, timer: 720, detected: true, raid: false, speed: 2800.0,
                        });
                    }
                    game.dogfight = Some(DogfightState::new(&game, 0, 0, 0));
                    game.screen = Screen::Dogfight;
                }
                "debrief" => {
                    game.last_kills = 4; game.last_lost = 1; game.last_shots = 17; game.last_hits = 9;
                    game.last_mission = "CRASH SITE // SPORE-CLASS".to_string(); game.last_reward = 180_000;
                    game.score = 225; game.log("MISSION COMPLETE. 4 HOSTILES NEUTRALISED. +$180", ui::GREEN);
                    game.log("SPECIALIST RIVERA WAS KILLED IN ACTION.", ui::RED);
                    game.log("RECOVERED 2 ALIEN WEAPON COMPONENTS.", CYAN);
                    game.screen = Screen::Debrief;
                }
                "tactical" => {
                    game.selected_site = Some(0);
                    game.launch_selected_site();
                    if let Some(b) = &mut game.battle {
                        b.cam_zoom = 0.62;
                        if let Some(a) = b.units.iter().find(|u| u.side == tactical::Side::Alien) {
                            b.hover = (a.x.round() as i32, a.y.round() as i32);
                        }
                    }
                }
                "water" => {
                    game.new_campaign(1);
                    for i in 0..game.soldiers.len() { game.equip_default(i, true); }
                    let spec = MissionSpec {
                        name: "SUNKEN LINER // DEEP CONTACT".into(), lat: 20.0, lon: -160.0,
                        underwater: true, raid: false, biome: 13, aliens: vec![2,2,3,1,0], tier: 4,
                        site: None, reward: 300_000, final_mission: false,
                        month: Month::May, minute_of_day: 860, kind: MissionKind::Normal, gravity: EARTH_GRAVITY, goal: MissionGoal::EliminateAll,
                    };
                    tactical::start(&mut game, spec);
                }
                _ => {}
            }
            game.paused = true;
        }
        else if args[i] == "--ai-test" {
            game.new_campaign(0);
            game.paused = false;
            game.selected_site = Some(0);
            game.launch_selected_site();
            for tick in 0..2400 {
                if tick % 200 == 0 { tactical::force_end_turn(&mut game); }
                game.update(0.05);
            }
            if let Some(b) = &game.battle {
                println!("AI TEST phase={:?} turn={} players={} aliens={} shots={} hits={} reactions={}",
                    b.phase, b.turn, b.alive_players(), b.alive_aliens(), b.shots_fired, b.hits, b.reaction_shots);
            } else {
                println!("AI TEST finished screen={:?} score={}", game.screen, game.score);
            }
            std::process::exit(0);
        }
        else if args[i] == "--dump-map" {
            let mut img = Image::gen_image_color(game.data.world_w as u16, game.data.world_h as u16, BLACK);
            for y in 0..game.data.world_h { for x in 0..game.data.world_w {
                let t = game.data.biome[y * game.data.world_w + x];
                let land = game.data.world[y * game.data.world_w + x] != 0;
                let c = if !land { Color::new(0.02, 0.05, 0.1, 1.0) } else { Color::new(0.1 + t as f32 / 14.0, 0.7, 0.3, 1.0) };
                img.set_pixel(x as u32, y as u32, c);
            }}
            img.export_png("shots/worldmap.png");
            std::process::exit(0);
        }
        i += 1;
    }
    if let Some(output_path) = self_test_path {
        game.new_campaign(0);
        game.paused = true;
        game.screen = Screen::Tactical;
        tactical::start_selftest(&mut game);
        game.self_test = Some(tactical::SelfTest::new(output_path));
    } else if game.screenshot.is_some() && !demo_mode {
        game.new_campaign(0);
        game.screen = Screen::SituationMap;
        game.paused = true;
        game.selected_site = Some(0);
        game.globe.zoom = 1.0;
    }
    game.globe.time = 0.0;
    let (mut ft_sum, mut ft_n, mut ft_show, mut elapsed) = (0.0f32, 0u32, 0.0f32, 0.0f32);
    loop {
        let raw_dt = get_frame_time();
        let dt = raw_dt.min(0.05);
        elapsed += raw_dt;
        game.update(dt);
        game.draw();
        if game.frame > 30 { ft_sum += raw_dt; ft_n += 1; }
        if game.dbg_frametime {
            if ft_n % 30 == 1 { ft_show = ft_sum / ft_n.max(1) as f32; }
            let txt = format!("{:.2} ms  ({:.0} fps)", ft_show * 1000.0, 1.0 / ft_show.max(1e-5));
            draw_rectangle(8.0, 126.0, 220.0, 28.0, Color::new(0.0, 0.0, 0.0, 0.6));
            draw_text(&txt, 16.0, 146.0, 24.0, WHITE);
        }
        if let Some(path) = game.screenshot.clone() {
            if game.frame >= 15 && elapsed >= game.dbg_t {
                if game.dbg_frametime && ft_n > 0 { println!("FRAMETIME avg {:.2} ms over {} frames", ft_sum / ft_n as f32 * 1000.0, ft_n); }
                let img = get_screen_data();
                if let Some(parent) = std::path::Path::new(&path).parent() { let _ = std::fs::create_dir_all(parent); }
                img.export_png(&path);
                std::process::exit(0);
            }
        }
        next_frame().await;
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Defending Earth".to_owned(),
        window_width: 1920,
        window_height: 1080,
        high_dpi: false,
        sample_count: 4,
        window_resizable: false,
        platform: macroquad::miniquad::conf::Platform {
            swap_interval: None,
            linux_wm_class: "defending-earth",
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(crate) const DEPLOYED_SQUAD_CAP: usize = 8;

pub(crate) fn make_soldier_with_dice(dice: &mut Dice, next_id: &mut usize, data: &GameData) -> Soldier {
    let mut gen = dice.generator("recruit");
    let look = Look::random(&mut gen);
    let name = look.name(&mut gen);
    let stats = Stats::recruit(&mut gen);
    let hp = stats.health;
    let id = *next_id;
    *next_id += 1;
    let weapon = data.weapons.iter().position(|w| w.name == "SERVICE RIFLE").unwrap_or(0);
    let (strength, fear) = deal_soldier_traits(0xDE_2027_5EED, id, false);
    let mut history = SoldierHistory::default();
    history.strength = strength;
    history.fear = fear;
    Soldier {
        id, name, look, stats, rank: 0, missions: 0, kills: 0,
        history,
        weapon, ammo: 20, spare: 2, armor: 0,
        hp, stun: 0, wounds: 0, dead: false, wounded_days: 0, assigned: true,
        grenades: 2, smoke_grenades: 1, medkits: 1, tu: 0,
        has_knife: true, unfed_days: 0,
    }
}

pub(crate) fn roll_alien_with_dice(dice: &mut Dice, underwater: bool, tier: u32) -> u8 {
    if underwater {
        let pool: &[u8] = match tier { 0..=1 => &[0, 0, 1, 1, 5], 2..=3 => &[1, 2, 2, 5, 6], _ => &[2, 2, 3, 4, 7, 8] };
        pool[dice.index("campaign", "alien kind", pool.len())]
    } else {
        // Package 1b: land kind 8 (Trestle) removed from tier 6+ land spawns; sea kind 8 (Hulk) stays above.
        let pool: &[u8] = match tier { 0..=1 => &[0, 0, 1, 5], 2..=3 => &[1, 2, 2, 6], 4..=5 => &[2, 3, 3, 7], _ => &[3, 4, 4, 9] };
        pool[dice.index("campaign", "alien kind", pool.len())]
    }
}

/// Updates mission count, service history, post-battle sickbay rest, and victory stat gains for
/// the deployed survivors (`assigned && !dead && wounded_days == 0`, capped at `DEPLOYED_SQUAD_CAP`).
pub(crate) fn deployed_survivor_indices(soldiers: &[Soldier]) -> Vec<usize> {
    soldiers
        .iter()
        .enumerate()
        .filter(|(_, s)| s.assigned && !s.dead && s.wounded_days == 0)
        .take(DEPLOYED_SQUAD_CAP)
        .map(|(i, _)| i)
        .collect()
}

pub(crate) fn update_specific_survivors_after_battle(
    soldiers: &mut [Soldier],
    survivor_indices: &[usize],
    victory: bool,
    lost: u32,
    increment_missions: bool,
) {
    let active_survivors = survivor_indices
        .iter()
        .filter(|&&idx| soldiers.get(idx).map(|s| !s.dead).unwrap_or(false))
        .count();
    let alone_survivor = active_survivors == 1 && lost > 0;
    for &idx in survivor_indices {
        let Some(s) = soldiers.get_mut(idx) else { continue };
        if s.dead {
            continue;
        }
        let rest = recovery_days_for_soldier(s.hp, s.stats.health, s.wounds);
        if increment_missions {
            s.missions = s.missions.saturating_add(1);
            s.history.missions = s.missions;
        }
        if lost > 0 {
            s.history.friends_lost = s.history.friends_lost.saturating_add(lost);
        }
        if victory {
            s.stats.health = (s.stats.health + 1).min(80);
            s.stats.tu = (s.stats.tu + 1).min(80);
            s.stats.stamina = (s.stats.stamina + 2).min(100);
            s.stats.reactions = (s.stats.reactions + 1).min(100);
            s.stats.firing = (s.stats.firing + 2).min(120);
            s.stats.throwing = (s.stats.throwing + 1).min(120);
            s.stats.strength = (s.stats.strength + 1).min(70);
            s.stats.bravery = (s.stats.bravery + 5).min(100);
            if rest == 0 {
                // Unhurt survivor: raise current HP along with the +1 max health increase.
                s.hp = s.stats.health;
            }
        }
        if rest > 0 {
            s.wounded_days = rest;
            s.history.times_wounded = s.history.times_wounded.saturating_add(1);
        }
        evaluate_earned_traits(s, alone_survivor);
    }
}

/// Pure window-free post-battle ribbon & citation progression across returning survivors (zero `Dice` draws).
#[allow(clippy::too_many_arguments)]
pub(crate) fn award_post_battle_ribbons(
    soldiers: &mut [Soldier],
    survivor_indices: &[usize],
    data: &GameData,
    underwater: bool,
    outcome: &tactical::PostBattleOutcome,
    roll_log: &[Roll],
    incidents: &[tactical::Incident],
    mission_name: &str,
    date_label: &str,
    known_citations: &mut Vec<CitationKind>,
) -> (Vec<(String, RibbonAward)>, Vec<(String, CitationKind)>) {
    for s in soldiers.iter_mut() {
        if s.dead && s.history.kia_mission.is_empty() && !mission_name.trim().is_empty() {
            s.history.kia_mission = mission_name.to_string();
        }
    }

    let person_captures: Vec<&CapturedAlienSpec> = outcome
        .live_captured
        .iter()
        .filter(|c| is_capturable_person_species(c.underwater, c.kind))
        .collect();
    let alone_survivor = survivor_indices
        .iter()
        .filter(|&&idx| soldiers.get(idx).map(|s| !s.dead).unwrap_or(false))
        .count()
        == 1
        && outcome.lost > 0;

    let mut all_ribbons = Vec::new();
    let mut all_citations = Vec::new();

    for (pos, &idx) in survivor_indices.iter().enumerate() {
        let Some(s) = soldiers.get_mut(idx) else { continue };
        if s.dead {
            continue;
        }
        let delta_kills = s.kills.saturating_sub(s.history.accounted_kills);
        let mut delta_by_kind = [0u32; 12];
        for (k, slot) in delta_by_kind.iter_mut().enumerate() {
            *slot = s.history.kills_by_kind[k].saturating_sub(s.history.accounted_kills_by_kind[k]);
        }
        s.history.accounted_kills = s.kills;
        s.history.accounted_kills_by_kind = s.history.kills_by_kind;

        let wdef = &data.weapons[s.weapon.min(data.weapons.len().saturating_sub(1))];
        let shot_hits = roll_log
            .iter()
            .filter(|r| r.who == s.name && r.what == "shot" && r.passed == Some(true))
            .count() as u32;
        let low_odds_hits = roll_log
            .iter()
            .filter(|r| {
                r.who == s.name
                    && (r.what == "shot" || r.what == "stray hits unit")
                    && r.odds.map(|o| o <= 25).unwrap_or(false)
                    && r.passed == Some(true)
            })
            .count() as u32;
        let melee_hits = roll_log
            .iter()
            .filter(|r| r.who == s.name && r.what == "melee" && r.passed == Some(true))
            .count() as u32;
        let throw_or_ground = roll_log
            .iter()
            .filter(|r| r.who == s.name && (r.what == "throw" || r.what == "ground shot") && r.passed != Some(false))
            .count() as u32;
        let reach_rolls = roll_log
            .iter()
            .filter(|r| r.who == s.name && r.what == "reach attack")
            .count() as u32;

        let stray_kills = incidents
            .iter()
            .filter(|inc| inc.kind == tactical::IncidentKind::StrayKill && inc.shooter_soldier == Some(idx))
            .count() as u32;
        let survived_ff = incidents
            .iter()
            .filter(|inc| inc.kind == tactical::IncidentKind::FriendlyFire && inc.victim_soldier == Some(idx))
            .count() as u32;

        let mut deeds = SoldierBattleDeeds {
            weapon_name: wdef.name.to_string(),
            ..Default::default()
        };

        if is_shotgun(wdef) {
            deeds.shotgun_deeds = delta_kills.max(shot_hits);
        } else if matches!(wdef.cat, Cat::Rifle | Cat::Heavy | Cat::Cannon | Cat::Pistol) {
            deeds.rifle_deeds = delta_kills.max(shot_hits);
        } else if matches!(wdef.cat, Cat::Melee) {
            deeds.knife_deeds = melee_hits.max(delta_kills);
        } else if matches!(wdef.cat, Cat::Launcher | Cat::Grenade) {
            deeds.explosives_deeds = delta_kills.max(throw_or_ground);
        }

        deeds.knife_deeds = deeds.knife_deeds.max(melee_hits);
        let grenades_spent = s.history.pre_battle_grenades.saturating_sub(s.grenades) as u32;
        if throw_or_ground > 0 || (grenades_spent > 0 && outcome.kills > 0) {
            deeds.explosives_deeds = deeds.explosives_deeds.max(throw_or_ground.max(grenades_spent.min(2)));
        }
        let medkits_spent = s.history.pre_battle_medkits.saturating_sub(s.medkits) as u32;
        deeds.medic_deeds = medkits_spent;

        let smoke_spent = s.history.pre_battle_smoke.saturating_sub(s.smoke_grenades) as u32;
        if outcome.victory && (smoke_spent > 0 || (pos == 0 && outcome.kills > 0)) {
            deeds.scout_deeds = 1 + smoke_spent.min(1);
        }
        if shot_hits >= 2 && s.stats.reactions >= 55 {
            deeds.overwatch_deeds = 1;
        }
        deeds.reach_deeds = reach_rolls;

        s.history.pre_battle_medkits = 0;
        s.history.pre_battle_grenades = 0;
        s.history.pre_battle_smoke = 0;

        let hurt_now = s.wounds > 0 || s.hp < s.stats.health || s.wounded_days > 0;
        deeds.survivor_deeds = u32::from(hurt_now) + u32::from(outcome.lost > 0);
        deeds.survivor_note = if alone_survivor {
            Some("Returned alone after squad casualties".to_string())
        } else if hurt_now {
            Some("Survived combat carrying field wounds".to_string())
        } else if outcome.lost > 0 {
            Some(format!("Held the field after {} squad loss(es)", outcome.lost))
        } else {
            None
        };

        let beast_kills: u32 = (0..12)
            .filter(|&k| !is_capturable_person_species(underwater, k))
            .map(|k| delta_by_kind[k])
            .sum();
        let cap_credit = if outcome.victory { person_captures.len() as u32 } else { 0 };
        deeds.creatures_deeds = beast_kills + cap_credit;
        deeds.creatures_note = if let Some(cap) = person_captures.first() {
            Some(format!("Captured live {} specimen", cap.name.to_uppercase()))
        } else if beast_kills > 0 {
            Some(format!("Neutralised {} enemy beast/machine target(s)", beast_kills))
        } else {
            None
        };

        deeds.charmed_deeds = stray_kills + low_odds_hits + survived_ff;
        deeds.charmed_note = if stray_kills > 0 {
            Some("Felled an enemy with a stray round".to_string())
        } else if low_odds_hits > 0 {
            Some("Connected a low-odds shot (<=25%)".to_string())
        } else if survived_ff > 0 {
            Some("Walked away from friendly fire in the line of fire".to_string())
        } else {
            None
        };

        let (r_awards, c_awards) = award_soldier_ribbons(s, &deeds, mission_name, date_label, known_citations);
        evaluate_earned_traits(s, alone_survivor);
        for aw in r_awards {
            all_ribbons.push((s.name.clone(), aw));
        }
        for ck in c_awards {
            all_citations.push((s.name.clone(), ck));
        }
    }

    (all_ribbons, all_citations)
}

pub(crate) fn story_flag_contains(flags: &[String], flag: &str) -> bool {
    flags.iter().any(|f| f == flag)
}

pub(crate) fn story_flag_insert(flags: &mut Vec<String>, flag: &str) -> bool {
    if story_flag_contains(flags, flag) {
        false
    } else {
        flags.push(flag.to_string());
        true
    }
}

/// Updates returning survivors first (so `deployed_survivors` indices remain exact), stamps
/// `kia_mission` on newly KIA operatives, then snapshots and removes `lost_alive` soldiers
/// from `soldiers` into `lost_soldiers` in descending index order.
pub(crate) fn apply_post_battle_outcome_to_roster(
    soldiers: &mut Vec<Soldier>,
    lost_soldiers: &mut Vec<LostSoldier>,
    outcome: &tactical::PostBattleOutcome,
    mission_name: &str,
) -> Vec<(String, LostKind)> {
    for s in soldiers.iter_mut() {
        if s.dead && s.history.kia_mission.is_empty() && !mission_name.trim().is_empty() {
            s.history.kia_mission = mission_name.to_string();
        }
    }
    update_specific_survivors_after_battle(
        soldiers,
        &outcome.deployed_survivors,
        outcome.victory,
        outcome.lost,
        false,
    );
    for &idx in &outcome.deployed_survivors {
        let Some(s) = soldiers.get_mut(idx) else { continue };
        if s.history.weapon_carried == s.weapon {
            s.history.missions_with_weapon = s.history.missions_with_weapon.saturating_add(1);
        } else {
            s.history.weapon_carried = s.weapon;
            s.history.missions_with_weapon = 1;
        }
    }
    let mut logged = Vec::new();
    let mut to_remove = Vec::new();
    for &(idx, kind) in &outcome.lost_alive {
        if idx < soldiers.len() && !to_remove.contains(&idx) {
            let s = &soldiers[idx];
            lost_soldiers.push(LostSoldier::from_soldier(s, kind, mission_name));
            logged.push((s.name.clone(), kind));
            to_remove.push(idx);
        }
    }
    to_remove.sort_unstable_by(|a, b| b.cmp(a));
    for idx in to_remove {
        soldiers.remove(idx);
    }
    logged
}

pub(crate) fn update_deployed_survivors_after_battle(soldiers: &mut [Soldier], victory: bool, lost: u32) {
    let indices = deployed_survivor_indices(soldiers);
    update_specific_survivors_after_battle(soldiers, &indices, victory, lost, true);
}

pub(crate) fn parse_give_slag_arg(val: &str) -> Option<i32> {
    val.trim().parse::<i32>().ok().filter(|&n| n >= 0)
}

pub(crate) fn apply_give_slag_to_bases(bases: &mut [Base], amount: i32) {
    if amount <= 0 {
        return;
    }
    for b in bases.iter_mut() {
        if !b.water {
            b.slag = b.slag.max(amount);
        }
    }
}

pub(crate) fn salvage_item_sell_price(name: &str) -> Option<i64> {
    match name {
        "ARC TORCH" => Some(160_000),
        "ARC CUTTER" => Some(115_000),
        "ARC STYLUS" => Some(72_000),
        "TORCH CELL" => Some(12_000),
        "CUTTER CELL" => Some(8_000),
        "STYLUS CELL" => Some(5_000),
        "PRESSURE RAM" => Some(175_000),
        "PRESSURE BORE" => Some(130_000),
        "PRESSURE AWL" => Some(78_000),
        "ALIEN CORPSE" => Some(18_000),
        // Surface species corpses & machine wrecks (SURFACE_ITEMS 50..=60)
        "TENDER CORPSE" => Some(12_000),
        "KITE CORPSE" => Some(15_000),
        "LASH CORPSE" => Some(22_000),
        "MAUL CORPSE" => Some(34_000),
        "REGENT CORPSE" => Some(42_000),
        "BROODER CORPSE" => Some(32_000),
        "LATHE WRECK" => Some(38_000),
        "GORGER CORPSE" => Some(28_000),
        "TRESTLE WRECK" => Some(40_000),
        "BLOAT CORPSE" => Some(16_000),
        "CINDER CORPSE" => Some(14_000),
        // Underwater species corpses & machine wrecks (WATER_ITEMS 50..=58)
        "FATHOM CORPSE" => Some(14_000),
        "WADER CORPSE" => Some(18_000),
        "MANTLE CORPSE" => Some(28_000),
        "DEACON CORPSE" => Some(45_000),
        "BELL CORPSE" => Some(30_000),
        "SILT CORPSE" => Some(12_000),
        "LAMP WRECK" => Some(36_000),
        "WREATH CORPSE" => Some(24_000),
        "HULK CORPSE" => Some(42_000),
        "SERVICE RIFLE" => Some(1_300),
        "DIVE RIFLE" => Some(1_450),
        _ => None,
    }
}

pub(crate) fn credit_battle_loot_to_base(b: &mut Base, underwater: bool, loot: &tactical::BattleLoot, kills: u32) {
    if underwater {
        b.nacre += loot.spine_or_nacre;
        b.brine += loot.glow_or_brine;
        if kills > 0 {
            b.add_item("PRESSURE RAM", (kills / 3).max(1) as i32);
            b.add_item("PRESSURE BORE", (kills / 2).max(1) as i32);
        }
    } else {
        b.lattice += loot.spine_or_nacre;
        b.electrolyte += loot.glow_or_brine;
        b.slag += loot.slag;
        b.gorger_meat += loot.gorger_meat;
        if kills > 0 {
            b.add_item("ARC TORCH", (kills / 3).max(1) as i32);
            b.add_item("ARC CUTTER", (kills / 2).max(1) as i32);
            b.add_item("CUTTER CELL", kills as i32);
        }
    }
    for (kind, &cnt) in loot.corpses_by_kind.iter().enumerate() {
        if cnt > 0 {
            if let Some(cname) = tactical::corpse_item_name(underwater, kind) {
                b.add_item(cname, cnt as i32);
            }
        }
    }
}

pub(crate) fn bases_have_ready_transport(bases: &[Base], underwater: bool) -> bool {
    let has_theatre_base = bases.iter().any(|b| b.water == underwater);
    bases.iter().any(|b| {
        (!has_theatre_base || b.water == underwater)
            && b.craft.iter().any(|c| {
                craft_def(c.ctype).soldier_cap > 0 && c.ready && c.grounded_days == 0
            })
    })
}

pub(crate) fn is_derived_blueprint(bp_def: Option<&ProductionBlueprint>) -> bool {
    bp_def
        .map(|bp| bp.structure > 0 || bp.power > 0 || bp.slag > 0)
        .unwrap_or(false)
}

/// Deterministic low-risk Registrar infection sabotage (Package 5a):
/// - `0`: an active non-Entry module goes dark (`disabled_days = 5`)
/// - `1`: active research loses `25` progress points (clamped `>= 0`)
/// - `2`: an ungrounded craft in base is grounded (`grounded_days = 4, ready = false`)
/// Falls back across `(choice + 1) % 3` and `(choice + 2) % 3` if the primary target is absent.
pub fn apply_low_risk_sabotage(base: &mut Base, choice: u8) -> Option<String> {
    for offset in 0..3u8 {
        match (choice.wrapping_add(offset)) % 3 {
            0 => {
                if let Some(f) = base
                    .facilities
                    .iter_mut()
                    .find(|f| f.ftype != FacilityType::Entry && f.days_left == 0 && f.disabled_days == 0)
                {
                    f.disabled_days = 5;
                    let fname = if base.water {
                        facility_def(f.ftype).name_water
                    } else {
                        facility_def(f.ftype).name_surface
                    };
                    return Some(format!(
                        "SABOTAGE AT {}: {} WENT DARK FOR 5 DAYS.",
                        base.name, fname
                    ));
                }
            }
            1 => {
                if let Some(res) = &mut base.active_research {
                    res.progress = (res.progress - 25).max(0);
                    return Some(format!(
                        "SABOTAGE AT {}: CORRUPTED {} RESEARCH NOTES (-25 PTS).",
                        base.name, res.tech_id
                    ));
                }
            }
            _ => {
                if let Some(c) = base.craft.iter_mut().find(|c| c.grounded_days == 0) {
                    c.grounded_days = 4;
                    c.ready = false;
                    return Some(format!(
                        "SABOTAGE AT {}: {} GROUNDED FOR 4 DAYS.",
                        base.name, c.name
                    ));
                }
            }
        }
    }
    None
}

pub(crate) fn run_daily_scrub_and_infection(
    base: &mut Base,
    funds: &mut i64,
    month_scrub_spent: &mut i64,
    story_flags: &mut Vec<String>,
    dice: &mut Dice,
) -> Option<String> {
    let scrub_cap = base.scrub_capacity();
    if base.infection > INFECTION_FLOOR_ONCE_INFECTED && scrub_cap > 0 {
        let scrub_pts = (scrub_cap / 5)
            .max(1)
            .min(base.infection - INFECTION_FLOOR_ONCE_INFECTED);
        let cost = scrub_pts as i64 * SCRUB_COST_PER_POINT;
        if *funds >= cost {
            *funds -= cost;
            *month_scrub_spent += cost;
            base.infection = (base.infection - scrub_pts).max(INFECTION_FLOOR_ONCE_INFECTED);
        }
    }

    if base.infection >= INFECTION_HIGH_RISK_MIN {
        story_flag_insert(story_flags, "HIGH_INFECTION_RISK");
        None
    } else if base.infection >= INFECTION_LOW_RISK_MIN {
        if dice.check(&base.name, "infection sabotage", LOW_RISK_SABOTAGE_DAILY_ODDS) {
            let pick = dice.range(&base.name, "sabotage kind", 0, 2) as u8;
            apply_low_risk_sabotage(base, pick)
        } else {
            None
        }
    } else {
        None
    }
}

pub(crate) fn run_daily_hunger_and_wounds(
    bases: &mut [Base],
    soldiers: &mut [Soldier],
    funds: &mut i64,
    month_food_spent: &mut i64,
    days_elapsed: u32,
) -> (usize, Vec<String>) {
    let mut total_mess_cap = 0i32;
    for b in bases.iter_mut() {
        let cap = b.mess_capacity();
        if cap > 0 {
            total_mess_cap += cap;
            let batch_cost = MEAL_RESUPPLY_BATCH as i64 * MEAL_COST_PER_UNIT;
            if b.meals < cap && *funds >= batch_cost {
                *funds -= batch_cost;
                *month_food_spent += batch_cost;
                b.meals += MEAL_RESUPPLY_BATCH;
            }
        }
    }

    let mut seats_left = total_mess_cap.max(0);
    let mut unfed_count = 0usize;
    let mut recovered_names = Vec::new();

    for s in soldiers.iter_mut() {
        if s.dead {
            continue;
        }
        let mut fed = false;
        if seats_left > 0 {
            if let Some(b) = bases.iter_mut().find(|b| b.mess_capacity() > 0 && b.meals > 0) {
                b.meals -= 1;
                seats_left -= 1;
                fed = true;
            }
        }
        if fed {
            s.unfed_days = 0;
        } else {
            s.unfed_days = s.unfed_days.saturating_add(1);
            unfed_count += 1;
        }

        if s.wounded_days > 0 {
            let heals_today = s.unfed_days == 0 || days_elapsed % 2 == 0;
            if heals_today {
                s.wounded_days -= 1;
                if s.wounded_days == 0 {
                    s.hp = s.stats.health;
                    s.wounds = 0;
                    recovered_names.push(s.name.clone());
                }
            }
        }
    }

    (unfed_count, recovered_names)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_monthly_review(
    last_month: Month,
    year: i32,
    score: i32,
    funds: &mut i64,
    last_funding: &mut i64,
    month_food_spent: &mut i64,
    month_scrub_spent: &mut i64,
    nations: &mut [NationState],
    bases: &[Base],
    soldiers: &mut [Soldier],
    dice: &mut Dice,
) -> (MonthlyReport, Vec<(String, Color)>) {
    let mut report = MonthlyReport::default();
    let mut logs = Vec::new();
    report.month = last_month;
    report.year = year;
    report.score = score;

    // 1. National Funding
    let mut total_inc = 0i64;
    for n in nations.iter_mut() {
        if n.pact_signed {
            n.funding = 0;
            n.last_delta = 0;
            n.defence_activity = 0;
            n.alien_activity = 0;
            report.nation_changes.push((n.name.clone(), 0, 0));
            continue;
        }
        let net_act = n.defence_activity - n.alien_activity;
        // Funding change per state: a random 0–16 percent plus 5 percent
        let pct = (5 + dice.range(&n.name, "funding change", 0, 16)) as f64 / 100.0;
        let delta = if net_act > 30 || n.satisfaction >= 80 {
            n.satisfaction = (n.satisfaction + 8).min(100);
            n.panic = (n.panic - 15).max(0);
            (n.funding as f64 * pct) as i64
        } else if net_act < -30 || n.panic > 50 {
            n.satisfaction = (n.satisfaction - 15).max(0);
            n.panic = (n.panic + 18).min(100);
            -((n.funding as f64 * pct) as i64)
        } else {
            0
        };
        if n.satisfaction < 15 && n.panic >= 70 {
            let lost = -n.funding;
            n.pact_signed = true;
            n.funding = 0;
            n.last_delta = lost;
            n.defence_activity = 0;
            n.alien_activity = 0;
            report.nation_changes.push((n.name.clone(), 0, lost));
            continue;
        }
        n.funding = (n.funding + delta).max(40_000);
        n.last_delta = delta;
        n.defence_activity = 0;
        n.alien_activity = 0;
        total_inc += n.funding;
        report.nation_changes.push((n.name.clone(), n.funding, delta));
    }
    report.total_funding = total_inc;

    // 2. Expenses
    let mut fac_maint = 0i64;
    let mut craft_maint = 0i64;
    let mut total_sci = 0i32;
    let mut total_eng = 0i32;
    for b in bases {
        fac_maint += b.monthly_upkeep();
        for c in &b.craft {
            craft_maint += craft_def(c.ctype).upkeep;
        }
        total_sci += b.scientists;
        total_eng += b.engineers;
    }
    let sold_sal = soldiers.iter().filter(|s| !s.dead).count() as i64 * 20_000;
    let sci_sal = total_sci as i64 * 30_000;
    let eng_sal = total_eng as i64 * 25_000;

    let food_spent = *month_food_spent;
    let scrub_spent = *month_scrub_spent;
    *month_food_spent = 0;
    *month_scrub_spent = 0;

    let eom_bills = fac_maint + craft_maint + sold_sal + sci_sal + eng_sal;
    report.facility_maint = fac_maint;
    report.craft_maint = craft_maint;
    report.soldier_salaries = sold_sal;
    report.scientist_salaries = sci_sal;
    report.engineer_salaries = eng_sal;
    report.food_maint = food_spent;
    report.scrub_maint = scrub_spent;
    report.total_expenses = eom_bills + food_spent + scrub_spent;
    report.net_balance = report.total_funding - report.total_expenses;

    // `food_spent` and `scrub_spent` were already deducted from `funds` on the days incurred.
    *funds += report.total_funding - eom_bills;
    *last_funding = report.total_funding;

    // 3. Assembly rating
    report.rating = if score > 500 {
        "EXCELLENT"
    } else if score > 0 {
        "GOOD"
    } else if score > -300 {
        "SATISFACTORY"
    } else if score > -600 {
        "POOR"
    } else {
        "TERRIBLE"
    };

    if *funds < -1_000_000 {
        logs.push(("WARNING: THE ASSEMBLY HAS SERVED A DEFICIT NOTICE. DEBT EXCEEDS $1,000,000.".into(), AMBER));
    }

    // 4. Force-wide promotions
    let awards = evaluate_force_promotions(soldiers);
    for a in awards {
        report.promotions.push(format!("{} PROMOTED TO {}", a.name, RANKS[a.new_rank as usize]));
        logs.push((format!("PROMOTION: {} -> {}", a.name, RANKS[a.new_rank as usize]), CYAN));
    }

    (report, logs)
}

#[cfg(test)]
mod campaign_tests {
    use super::*;

    #[test]
    fn clock_minutes_keeps_fractions() {
        let mut carry = 0.0;
        let total: i32 = (0..600).map(|_| clock_minutes(&mut carry, 1.0 / 60.0, 1)).sum();
        assert_eq!(total, 10);
    }

    #[test]
    fn clock_minutes_is_frame_rate_independent() {
        for speed in SPEEDS {
            let totals = [30, 60, 180].map(|fps| {
                let mut carry = 0.0;
                (0..fps * 10).map(|_| clock_minutes(&mut carry, 1.0 / fps as f32, speed)).sum::<i32>()
            });
            let (low, high) = (totals.iter().min().unwrap(), totals.iter().max().unwrap());
            assert!(high - low <= 1, "speed {speed}: {totals:?}");
            assert!((low - speed * 10).abs() <= 1, "speed {speed}: {totals:?}");
        }
    }

    #[test]
    fn monthly_tick_pact_signing_records_negative_delta_then_zero_thereafter() {
        let mut dice = Dice::from_seed(71);
        let mut funds = 500_000i64;
        let mut last_funding = 0i64;
        let bases = vec![Base::new("HEARTH-1".into(), 40.0, -105.0, false)];
        let mut soldiers = Vec::new();
        let mut nations = vec![
            NationState {
                name: "NORTHERN UNION".into(),
                game: 0,
                funding: 240_000,
                satisfaction: 18,
                panic: 65,
                defence_activity: 0,
                alien_activity: 100, // net_act = -100 -> satisfaction 3 (< 15), panic 83 (>= 70) -> signs separate terms!
                pact_signed: false,
                last_delta: 0,
                lat: 45.0,
                lon: -90.0,
            },
            NationState {
                name: "PACIFIC COMMONWEALTH".into(),
                game: 0,
                funding: 180_000,
                satisfaction: 60,
                panic: 20,
                defence_activity: 0,
                alien_activity: 0,
                pact_signed: false,
                last_delta: 0,
                lat: 35.0,
                lon: 139.0,
            },
        ];

        let mut food0 = 0i64;
        let mut scrub0 = 0i64;
        let (rep1, _) = run_monthly_review(
            Month::Jan, 2027, 100, &mut funds, &mut last_funding, &mut food0, &mut scrub0, &mut nations, &bases, &mut soldiers, &mut dice,
        );
        assert!(nations[0].pact_signed);
        assert_eq!(nations[0].funding, 0);
        assert_eq!(nations[0].last_delta, -240_000, "pact signing month must record -old_funding");
        assert_eq!(rep1.nation_changes[0], ("NORTHERN UNION".into(), 0, -240_000));
        assert_eq!(rep1.total_funding, 180_000);

        // Following month: already-signed nation stays at 0 funding and records 0 delta.
        nations[0].alien_activity = 50;
        let (rep2, _) = run_monthly_review(
            Month::Feb, 2027, 100, &mut funds, &mut last_funding, &mut food0, &mut scrub0, &mut nations, &bases, &mut soldiers, &mut dice,
        );
        assert_eq!(nations[0].funding, 0);
        assert_eq!(nations[0].last_delta, 0);
        assert_eq!(nations[0].alien_activity, 0);
        assert_eq!(rep2.nation_changes[0], ("NORTHERN UNION".into(), 0, 0));
    }

    #[test]
    fn daily_tick_live_study_removes_captive_frees_holding_and_filters_studied_entries() {
        let mut base = Base::new("HEARTH-1".into(), 40.0, -105.0, false);
        base.add_facility_direct(FacilityType::Holding, 2, 0, 0);
        assert_eq!(base.holding_cap(), 8);

        let captives: Vec<CapturedAlienSpec> = (0..8)
            .map(|i| CapturedAlienSpec {
                kind: if i == 0 { 4 } else { 0 },
                name: if i == 0 { "Regent".into() } else { "Tender".into() },
                underwater: false,
                studied: false,
            })
            .collect();
        let (admitted, lost) = base.admit_live_captives(captives);
        assert_eq!((admitted, lost), (8, 0));
        assert_eq!(base.live_captive_count(), 8);
        assert!(base.has_live_captive_matching("REGENT"));

        // Completing `STUDY_REGENT` consumes and removes the Regent, freeing 1 holding slot!
        assert!(base.consume_studied_captive("REGENT"));
        assert!(!base.has_live_captive_matching("REGENT"));
        assert_eq!(base.live_captive_count(), 7);
        assert_eq!(base.captured_aliens.len(), 7);

        // New live captive can now be admitted into the freed 8th slot.
        let (adm2, lost2) = base.admit_live_captives(vec![CapturedAlienSpec {
            kind: 2,
            name: "Lash".into(),
            underwater: false,
            studied: false,
        }]);
        assert_eq!((adm2, lost2), (1, 0));
        assert_eq!(base.live_captive_count(), 8);

        // Defensive hygiene: a legacy `studied: true` entry is ignored by live count, matching, and sale.
        base.captured_aliens[0].studied = true;
        assert_eq!(base.live_captive_count(), 7);
        assert!(base.sell_one_live_captive());
        assert_eq!(base.live_captive_count(), 6);
    }

    #[test]
    fn finish_battle_updates_missions_history_unhurt_health_gain_sickbay_rest_and_recovery() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(88);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..3)
            .map(|_| make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();

        // Soldier 0: unhurt survivor (`hp == stats.health, wounds == 0`).
        let s0_hp0 = soldiers[0].stats.health;
        // Soldier 1: damaged & wounded survivor (`-8` HP, `2` open wounds).
        let s1_hp0 = soldiers[1].stats.health;
        soldiers[1].hp = s1_hp0 - 8;
        soldiers[1].wounds = 2;
        // Soldier 2: already resting in sickbay (`wounded_days = 4`) -> did NOT deploy!
        soldiers[2].wounded_days = 4;

        update_deployed_survivors_after_battle(&mut soldiers, true, 1);

        // Soldier 0 gained +1 mission, +1 friend_lost, +1 stats.health AND current hp bumped so rest == 0!
        assert_eq!(soldiers[0].missions, 1);
        assert_eq!(soldiers[0].history.missions, 1);
        assert_eq!(soldiers[0].history.friends_lost, 1);
        assert_eq!(soldiers[0].stats.health, (s0_hp0 + 1).min(80));
        assert_eq!(soldiers[0].hp, soldiers[0].stats.health);
        assert_eq!(soldiers[0].wounded_days, 0);
        assert_eq!(soldiers[0].history.times_wounded, 0);

        // Soldier 1 gained +1 mission, +1 times_wounded, and `wounded_days = ceil(8/5) + 2*3 = 2 + 6 = 8`.
        assert_eq!(soldiers[1].missions, 1);
        assert_eq!(soldiers[1].history.missions, 1);
        assert_eq!(soldiers[1].history.times_wounded, 1);
        assert_eq!(soldiers[1].wounded_days, 8);

        // Soldier 2 was already in sickbay and did not deploy -> untouched (`missions == 0`).
        assert_eq!(soldiers[2].missions, 0);
        assert_eq!(soldiers[2].wounded_days, 4);

        // Simulate daily_tick wound countdown on Soldier 1 until recovered.
        for _ in 0..8 {
            if soldiers[1].wounded_days > 0 {
                soldiers[1].wounded_days -= 1;
                if soldiers[1].wounded_days == 0 {
                    soldiers[1].hp = soldiers[1].stats.health;
                    soldiers[1].wounds = 0;
                }
            }
        }
        assert_eq!(soldiers[1].wounded_days, 0);
        assert_eq!(soldiers[1].hp, soldiers[1].stats.health);
        assert_eq!(soldiers[1].wounds, 0);
    }

    #[test]
    fn roll_alien_never_spawns_land_trestle_preserves_sea_hulk_and_has_no_tech_gate() {
        let mut dice = Dice::from_seed(1234);
        for tier in 0..=10 {
            for _ in 0..200 {
                let kind = roll_alien_with_dice(&mut dice, false, tier);
                assert_ne!(kind, 8, "land roll_alien spawned reserved Trestle kind 8 at tier {}", tier);
            }
        }
        let mut saw_sea_hulk = false;
        for _ in 0..200 {
            if roll_alien_with_dice(&mut dice, true, 6) == 8 {
                saw_sea_hulk = true;
                break;
            }
        }
        assert!(saw_sea_hulk, "underwater tier 6+ must still spawn kind 8 (sea Hulk)");

        // Confirm no research topic or blueprint gates on Trestle.
        for t in RESEARCH_SURFACE.iter().chain(RESEARCH_WATER.iter()) {
            assert!(!t.id.contains("TRESTLE"));
            assert!(!t.prereqs.iter().any(|p| p.contains("TRESTLE")));
        }
        for bp in WORKSHOP_BLUEPRINTS.iter() {
            assert!(!bp.tech_req.contains("TRESTLE"));
        }
    }

    #[test]
    fn recovery_days_for_soldier_formula_and_bounds() {
        assert_eq!(recovery_days_for_soldier(40, 40, 0), 0);
        assert_eq!(recovery_days_for_soldier(42, 40, 0), 0);
        assert_eq!(recovery_days_for_soldier(39, 40, 0), 1);
        assert_eq!(recovery_days_for_soldier(35, 40, 0), 1);
        assert_eq!(recovery_days_for_soldier(34, 40, 0), 2);
        assert_eq!(recovery_days_for_soldier(40, 40, 1), 3);
        assert_eq!(recovery_days_for_soldier(1, 80, 6), RECOVERY_MAX_DAYS);
    }

    #[test]
    fn mission_kind_gravity_mapping_and_story_flags_idempotency() {
        assert_eq!(MissionKind::default(), MissionKind::Normal);
        assert_eq!(MissionSpec::kind_and_gravity_for(false, false), (MissionKind::Normal, EARTH_GRAVITY));
        assert_eq!(MissionSpec::kind_and_gravity_for(false, true), (MissionKind::Normal, EARTH_GRAVITY));
        assert_eq!(MissionSpec::kind_and_gravity_for(true, true), (MissionKind::Normal, EARTH_GRAVITY));
        assert_eq!(MissionSpec::kind_and_gravity_for(true, false), (MissionKind::Moon, MOON_GRAVITY));
        assert!((MissionKind::Signpost.default_gravity() - EARTH_GRAVITY).abs() < 1e-6);
        assert!((MissionKind::Moon.default_gravity() - MOON_GRAVITY).abs() < 1e-6);

        let mut flags = Vec::new();
        assert!(!story_flag_contains(&flags, "FIRST_SOLDIER_READ"));
        assert!(story_flag_insert(&mut flags, "FIRST_SOLDIER_READ"));
        assert!(story_flag_contains(&flags, "FIRST_SOLDIER_READ"));
        assert!(!story_flag_insert(&mut flags, "FIRST_SOLDIER_READ"), "duplicate story flag insert must return false");
        assert_eq!(flags.len(), 1);
        assert!(story_flag_insert(&mut flags, "FIRST_WORDS"));
        assert_eq!(flags, vec!["FIRST_SOLDIER_READ".to_string(), "FIRST_WORDS".to_string()]);
    }

    #[test]
    fn lost_soldier_from_soldier_preserves_identity_look_stats_rank_and_history() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(555);
        let mut next_id = 42;
        let mut s = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        s.rank = 3;
        s.missions = 5;
        s.kills = 7;
        s.history.missions = 5;
        s.history.times_wounded = 2;
        s.history.times_panicked = 1;
        s.history.friends_lost = 3;
        s.history.kills_by_kind[4] = 2;

        let lost = LostSoldier::from_soldier(&s, LostKind::Taken, "CITY RAID // THORN");
        assert_eq!(lost.id, 42);
        assert_eq!(lost.name, s.name);
        assert_eq!(lost.look, s.look);
        assert_eq!(lost.stats, s.stats);
        assert_eq!(lost.rank, 3);
        assert_eq!(lost.missions, 5);
        assert_eq!(lost.kills, 7);
        assert_eq!(lost.history, s.history);
        assert_eq!(lost.kind, LostKind::Taken);
        assert_eq!(lost.mission_name, "CITY RAID // THORN");
    }

    #[test]
    fn workshop_slag_gating_deduction_starting_kit_and_give_slag_cli_flag() {
        let surf = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        assert_eq!(surf.item_count("SHOTGUN"), 4);
        assert_eq!(surf.item_count("SHOTGUN SHELLS"), 16);
        assert_eq!(surf.item_count("KNIFE"), 8);
        assert_eq!(surf.slag, 0);

        assert_eq!(parse_give_slag_arg("25"), Some(25));
        assert_eq!(parse_give_slag_arg("-4"), None);
        assert_eq!(parse_give_slag_arg("abc"), None);

        let mut sea = Base::new("HEARTH DEEP".into(), 20.0, -40.0, true);
        let mut bases = vec![surf, sea.clone()];
        apply_give_slag_to_bases(&mut bases, 25);
        assert_eq!(bases[0].slag, 25);
        assert_eq!(bases[1].slag, 0, "--give-slag only grants Slag to surface bases");
        let _ = &mut sea;

        let mut slag_bp = WORKSHOP_BLUEPRINTS[0].clone();
        slag_bp.id = "TEST_HARNESS";
        slag_bp.name = "LASH HARNESS";
        slag_bp.game = 0;
        slag_bp.engineer_hours = 400;
        slag_bp.cost = 25_000;
        slag_bp.structure = 6;
        slag_bp.power = 3;
        slag_bp.slag = 5;
        slag_bp.tech_req = "";
        let cost_txt = base::format_blueprint_cost(&slag_bp);
        assert!(cost_txt.contains("+ 5 SLAG"));

        let mut b = Base::new("WORKSHOP TEST".into(), 40.0, -105.0, false);
        b.lattice = 10;
        b.electrolyte = 10;
        b.slag = 4;
        let mut funds = 100_000i64;
        assert!(!base::can_afford_blueprint(funds, &b, &slag_bp));
        assert!(!base::start_blueprint_production(&mut funds, &mut b, &slag_bp));

        b.slag = 5;
        assert!(base::can_afford_blueprint(funds, &b, &slag_bp));
        assert!(base::start_blueprint_production(&mut funds, &mut b, &slag_bp));
        assert_eq!(funds, 75_000);
        assert_eq!(b.lattice, 4);
        assert_eq!(b.electrolyte, 7);
        assert_eq!(b.slag, 0);
        assert_eq!(b.active_production.as_ref().map(|p| p.blueprint_id.as_str()), Some("TEST_HARNESS"));
    }

    #[test]
    fn credit_battle_loot_to_base_and_market_species_corpse_and_slag_prices() {
        let mut surf = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        let spine0 = surf.lattice;
        let glow0 = surf.electrolyte;

        let mut corpses = [0u32; 12];
        corpses[0] = 2;
        corpses[3] = 1;
        corpses[6] = 1;
        corpses[7] = 2;
        let loot = tactical::BattleLoot {
            spine_or_nacre: 12,
            glow_or_brine: 9,
            slag: 4,
            gorger_meat: 8,
            pool_tiles_collected: 3,
            corpses_by_kind: corpses,
        };
        credit_battle_loot_to_base(&mut surf, false, &loot, 6);
        assert_eq!(surf.lattice, spine0 + 12);
        assert_eq!(surf.electrolyte, glow0 + 9);
        assert_eq!(surf.slag, 4);
        assert_eq!(surf.gorger_meat, 8);
        assert_eq!(surf.item_count("ALIEN CORPSE"), 0);
        assert_eq!(surf.item_count("TENDER CORPSE"), 2);
        assert_eq!(surf.item_count("MAUL CORPSE"), 1);
        assert_eq!(surf.item_count("LATHE WRECK"), 1);
        assert_eq!(surf.item_count("GORGER CORPSE"), 2);

        assert_eq!(SLAG_SELL_PRICE, 22_000);
        for kind in 0..=10 {
            let cname = tactical::corpse_item_name(false, kind).expect("surface corpse");
            let p = salvage_item_sell_price(cname).expect("surface corpse price");
            assert!((12_000..=45_000).contains(&p));
        }
        for kind in 0..=8 {
            let cname = tactical::corpse_item_name(true, kind).expect("sea corpse");
            let p = salvage_item_sell_price(cname).expect("sea corpse price");
            assert!((12_000..=45_000).contains(&p));
        }
    }

    #[test]
    fn package_5a_catalog_lengths_barracks_desc_capacities_and_alien_food_topic() {
        assert_eq!(FACILITY_CATALOG.len(), 20);
        let barracks = facility_def(FacilityType::Barracks);
        assert!(!barracks.desc.to_lowercase().contains("mess"));
        assert_eq!(barracks.living_cap, 48);

        let mess = facility_def(FacilityType::MessHall);
        assert_eq!((mess.name_surface, mess.name_water, mess.cost, mess.build_days, mess.upkeep, mess.mess_cap), ("MESS HALL", "GALLEY", 300_000, 12, 10_000, 48));

        let scrub = facility_def(FacilityType::ScrubRoom);
        assert_eq!((scrub.name_surface, scrub.name_water, scrub.cost, scrub.build_days, scrub.upkeep, scrub.scrub_cap), ("SCRUB ROOM", "SCRUB BAY", 600_000, 18, 18_000, 15));

        let ref_q = facility_def(FacilityType::RefugeeQuarters);
        assert_eq!((ref_q.name_surface, ref_q.name_water, ref_q.cost, ref_q.build_days, ref_q.upkeep, ref_q.refugee_cap), ("REFUGEE QUARTERS", "REFUGEE BERTHS", 400_000, 16, 11_000, 12));

        assert_eq!(RESEARCH_SURFACE.len(), 21);
        let af = RESEARCH_SURFACE.iter().find(|t| t.id == "ALIEN_FOOD").expect("ALIEN_FOOD");
        assert_eq!((af.name, af.points, af.prereqs, af.category), ("REFUGEE RATIONS", 150, &["STUDY_TENDER"][..], "Biology"));
    }

    #[test]
    fn package_5a_daily_hunger_morale_slow_wound_healing_and_non_lethal_starvation() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(909);
        let mut next_id = 1;
        let mut bases = vec![Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false)];
        assert_eq!(bases[0].mess_capacity(), 48);
        assert_eq!(bases[0].meals, STARTING_BASE_MEALS);

        let mut soldiers: Vec<Soldier> = (0..4)
            .map(|_| make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        soldiers[0].wounded_days = 4;
        soldiers[0].hp = 10;
        let mut funds = 500_000i64;
        let mut food_spent = 0i64;

        // Fed day: all 4 eat (240 -> 236 meals), unfed_days == 0, starting morale == 100, wounded_days heals 1 full day (4 -> 3).
        let (unfed0, _) = run_daily_hunger_and_wounds(&mut bases, &mut soldiers, &mut funds, &mut food_spent, 1);
        assert_eq!(unfed0, 0);
        assert_eq!(bases[0].meals, STARTING_BASE_MEALS - 4);
        assert_eq!(soldiers[0].unfed_days, 0);
        assert_eq!(starting_battle_morale(soldiers[0].unfed_days), 100);
        assert_eq!(soldiers[0].wounded_days, 3);

        // Sabotage MessHall dark (`disabled_days = 5`): mess_capacity drops to 0, soldiers go unfed, heal at half speed, and never die.
        for f in &mut bases[0].facilities {
            if f.ftype == FacilityType::MessHall {
                f.disabled_days = 5;
            }
        }
        assert_eq!(bases[0].mess_capacity(), 0);

        // 6 consecutive unfed days (`days_elapsed = 1..=6`): 3 even days -> 3 wound-days healed (3 -> 0), nobody dies!
        for day in 1..=6u32 {
            let (unfed, _) = run_daily_hunger_and_wounds(&mut bases, &mut soldiers, &mut funds, &mut food_spent, day);
            assert_eq!(unfed, 4);
            if day == 1 {
                assert_eq!(soldiers[0].wounded_days, 3, "odd unfed day must skip wound healing");
            }
        }
        assert_eq!(soldiers[0].wounded_days, 0);
        assert!(soldiers.iter().all(|s| !s.dead && s.unfed_days == 6));
        assert_eq!(starting_battle_morale(soldiers[1].unfed_days), 80);
    }

    #[test]
    fn package_5a_derived_production_infection_daily_scrubbing_floor_and_monthly_report() {
        let mut base = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        base.add_facility_direct(FacilityType::ScrubRoom, 0, 3, 0);
        assert_eq!(base.scrub_capacity(), 15);

        let bp = WORKSHOP_BLUEPRINTS.iter().find(|b| b.id == "SEALED_FRAME").expect("SEALED_FRAME");
        assert!(is_derived_blueprint(Some(bp)));
        base.infection = (base.infection + 2 * INFECTION_PER_DERIVED_ITEM).min(100);
        assert_eq!(base.infection, 16);

        let mut funds = 500_000i64;
        let mut month_food_spent = MEAL_RESUPPLY_BATCH as i64 * MEAL_COST_PER_UNIT; // $6,000
        funds -= month_food_spent;
        let mut month_scrub_spent = 0i64;
        let mut story_flags = Vec::new();
        let mut scrub_dice = Dice::from_seed(111);

        for _ in 0..10 {
            run_daily_scrub_and_infection(&mut base, &mut funds, &mut month_scrub_spent, &mut story_flags, &mut scrub_dice);
        }
        assert_eq!(base.infection, INFECTION_FLOOR_ONCE_INFECTED);
        assert_eq!(month_scrub_spent, 15 * SCRUB_COST_PER_POINT);

        let funds_before_eom = funds;
        let mut dice = Dice::from_seed(303);
        let mut last_funding = 0i64;
        let mut nations = vec![NationState {
            name: "CANADA".into(),
            game: 0,
            lat: 45.4,
            lon: -75.7,
            funding: 300_000,
            satisfaction: 60,
            pact_signed: false,
            last_delta: 0,
            defence_activity: 0,
            alien_activity: 0,
            panic: 15,
        }];
        let mut soldiers = Vec::new();
        let bases = vec![base];
        let expected_eom_bills = bases[0].monthly_upkeep()
            + bases[0].craft.iter().map(|c| craft_def(c.ctype).upkeep).sum::<i64>()
            + (bases[0].scientists as i64 * 30_000)
            + (bases[0].engineers as i64 * 25_000);

        let (rep, _) = run_monthly_review(
            Month::Jan,
            2027,
            100,
            &mut funds,
            &mut last_funding,
            &mut month_food_spent,
            &mut month_scrub_spent,
            &mut nations,
            &bases,
            &mut soldiers,
            &mut dice,
        );
        assert_eq!(month_food_spent, 0);
        assert_eq!(month_scrub_spent, 0);
        assert_eq!(rep.food_maint, 6_000);
        assert_eq!(rep.scrub_maint, 6_000);
        assert_eq!(rep.total_expenses, expected_eom_bills + 12_000);
        assert_eq!(rep.net_balance, rep.total_funding - rep.total_expenses);
        assert_eq!(funds, funds_before_eom + rep.total_funding - expected_eom_bills);
    }

    #[test]
    fn package_5a_low_risk_sabotage_outcomes_fallbacks_recovery_and_high_risk_flag() {
        let mut base = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        assert_eq!(base.craft_cap(), 2);
        let msg0 = apply_low_risk_sabotage(&mut base, 0).expect("module sabotage");
        assert!(msg0.contains("DARK FOR 5 DAYS"));
        assert_eq!(base.facilities[1].disabled_days, 5);
        assert_eq!(base.craft_cap(), 1);

        base.active_research = Some(ActiveResearch {
            tech_id: "LATTICE".into(),
            scientists: 10,
            progress: 15,
            total_points: 220 * 24,
        });
        let msg1 = apply_low_risk_sabotage(&mut base, 1).expect("research sabotage");
        assert!(msg1.contains("-25 PTS"));
        assert_eq!(base.active_research.as_ref().unwrap().progress, 0);

        base.active_research = None;
        let msg_fallback = apply_low_risk_sabotage(&mut base, 1).expect("fallback to craft grounding");
        assert!(msg_fallback.contains("GROUNDED FOR 4 DAYS"));
        assert_eq!(base.craft[0].grounded_days, 4);
        assert!(!base.craft[0].ready);

        let mut flags = Vec::new();
        let mut funds = 0i64;
        let mut scrub_spent = 0i64;
        let mut dice = Dice::from_seed(505);
        base.infection = INFECTION_HIGH_RISK_MIN;
        run_daily_scrub_and_infection(&mut base, &mut funds, &mut scrub_spent, &mut flags, &mut dice);
        assert!(story_flag_contains(&flags, "HIGH_INFECTION_RISK"));
    }

    #[test]
    fn carbon_grounded_transport_blocks_deployment_offline_workshop_blocks_orders_and_slag_counts_derived() {
        let mut surf = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        assert!(bases_have_ready_transport(std::slice::from_ref(&surf), false));

        let msg_swift = apply_low_risk_sabotage(&mut surf, 2).expect("ground interceptor");
        assert!(msg_swift.contains("SWIFT-1 GROUNDED"));
        assert!(bases_have_ready_transport(std::slice::from_ref(&surf), false));

        let msg_heron = apply_low_risk_sabotage(&mut surf, 2).expect("ground transport");
        assert!(msg_heron.contains("HERON-1 GROUNDED"));
        assert!(!bases_have_ready_transport(std::slice::from_ref(&surf), false));

        surf.craft[1].grounded_days = 0;
        surf.craft[1].ready = true;
        assert!(bases_have_ready_transport(std::slice::from_ref(&surf), false));

        surf.engineers = 18;
        surf.lattice = 20;
        let mut funds = 200_000i64;
        let carrier_bp = WORKSHOP_BLUEPRINTS.iter().find(|bp| bp.id == "LATTICE_CARRIER").expect("LATTICE_CARRIER");

        for f in &mut surf.facilities {
            if f.ftype == FacilityType::Workshop {
                f.disabled_days = 5;
            }
        }
        assert_eq!(surf.workshop_cap(), 0);
        assert!(!base::can_afford_blueprint(funds, &surf, carrier_bp));
        assert!(!base::start_blueprint_production(&mut funds, &mut surf, carrier_bp));

        for f in &mut surf.facilities {
            if f.ftype == FacilityType::Workshop {
                f.disabled_days = 0;
            }
        }
        assert!(surf.workshop_cap() >= 18);
        assert!(base::start_blueprint_production(&mut funds, &mut surf, carrier_bp));
        assert_eq!(surf.active_production.as_ref().map(|p| p.engineers), Some(18));

        let mut slag_only = carrier_bp.clone();
        slag_only.structure = 0;
        slag_only.power = 0;
        slag_only.slag = 3;
        assert!(is_derived_blueprint(Some(&slag_only)));
    }

    #[test]
    fn package_3a_isolated_trait_dealing_land_excludes_sea_fears_hidden_until_seen_and_zero_dice_drift() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(2027);
        let mut next_id = 1usize;
        let mut s = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        assert_eq!(dice.log().len(), 1, "make_soldier_with_dice must draw only the 1 recruit generator roll");
        assert!(!s.history.strength_seen);
        assert!(!s.history.fear_seen);
        assert_eq!(s.display_strength(), "UNKNOWN");
        assert_eq!(s.display_fear(), "UNKNOWN");
        assert!(!s.history.fear.is_sea_only());

        s.history.strength_seen = true;
        s.history.fear_seen = true;
        assert_eq!(s.display_strength(), s.history.strength.name());
        assert_eq!(s.display_fear(), s.history.fear.name());
        assert!(!s.history.strength.trigger_desc().is_empty());
        assert!(!s.history.strength.effect_desc().is_empty());
        assert!(!s.history.fear.trigger_desc().is_empty());
        assert!(!s.history.fear.effect_desc().is_empty());

        let mut seen_strengths = [false; 8];
        let mut seen_land_fears = [false; 6];
        for sid in 1..=500 {
            let (st, fr) = deal_soldier_traits(2027, sid, false);
            assert!(!fr.is_sea_only(), "land trait dealing must exclude Water and Sharks");
            let si = Strength::ALL.iter().position(|&x| x == st).unwrap();
            let fi = Fear::ALL.iter().position(|&x| x == fr).unwrap();
            seen_strengths[si] = true;
            seen_land_fears[fi] = true;
            assert_eq!(deal_soldier_traits(2027, sid, false), (st, fr), "deterministic per (campaign_seed, soldier_id)");
        }
        assert!(seen_strengths.iter().all(|&b| b), "all 8 strengths must be dealable");
        assert_eq!(seen_land_fears, [true, true, true, true, false, false]);

        let mut seen_sea_fears = [false; 6];
        for sid in 1..=500 {
            let (_, fr) = deal_soldier_traits(2027, sid, true);
            let fi = Fear::ALL.iter().position(|&x| x == fr).unwrap();
            seen_sea_fears[fi] = true;
        }
        assert_eq!(seen_sea_fears, [true, true, true, true, true, true], "sea campaigns include Water and Sharks");
    }

    #[test]
    fn package_3d_and_3e_earned_traits_and_six_stage_portrait_wear_derivation() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(91);
        let mut next_id = 1usize;
        let mut soldiers: Vec<Soldier> = (0..2)
            .map(|_| make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();

        // Check all 6 portrait stages (`0..=5`)
        for &(m, expected_stage) in &[(0, 0), (1, 1), (2, 1), (3, 2), (5, 2), (6, 3), (9, 3), (10, 4), (14, 4), (15, 5), (32, 5)] {
            soldiers[0].missions = m;
            assert_eq!(PortraitWear::from_soldier(&soldiers[0]).stage, expected_stage);
        }

        soldiers[0].missions = 0;
        soldiers[0].hp -= 6;
        soldiers[0].wounds = 1;
        soldiers[1].dead = true;
        // Soldier 0 is the sole returning survivor while 1 comrade was lost -> LoneSurvivor!
        update_specific_survivors_after_battle(&mut soldiers, &[0], true, 1, true);
        assert!(soldiers[0].history.earned_traits.contains(&EarnedTrait::LoneSurvivor));
        assert_eq!(soldiers[0].history.times_wounded, 1);

        // Milestone checks without duplicates
        soldiers[0].missions = 5;
        soldiers[0].kills = 8;
        soldiers[0].history.kills_by_kind[3] = 3; // 3 Maul kills -> ApexHunter
        soldiers[0].history.ribbons[RibbonKind::Medic.index()] = 2; // FieldSurgeon
        soldiers[0].history.ribbons[RibbonKind::Shotgun.index()] = 2; // BreachVeteran
        let newly = evaluate_earned_traits(&mut soldiers[0], false);
        assert!(newly.contains(&EarnedTrait::IronNerve));
        assert!(newly.contains(&EarnedTrait::Deadeye));
        assert!(newly.contains(&EarnedTrait::FieldSurgeon));
        assert!(newly.contains(&EarnedTrait::BreachVeteran));
        assert!(newly.contains(&EarnedTrait::ApexHunter));
        assert!(evaluate_earned_traits(&mut soldiers[0], true).is_empty(), "never grant duplicate earned traits");

        // ShellShocked at times_panicked >= 3 + PortraitWear event marks
        soldiers[0].history.times_panicked = 3;
        soldiers[0].history.times_wounded = 7;
        soldiers[0].history.deployments = 2;
        soldiers[0].missions = 16;
        let newly2 = evaluate_earned_traits(&mut soldiers[0], false);
        assert_eq!(newly2, vec![EarnedTrait::ShellShocked]);
        let wear = PortraitWear::from_soldier(&soldiers[0]);
        assert_eq!(wear.stage, 5);
        assert_eq!(wear.scars, 4, "scars clamp at 4");
        assert!(wear.shell_shocked);
        assert!(wear.veteran_mark);
        assert!(!wear.memorial_desaturated);

        // KIA and LostSoldier both derive memorial_desaturated = true
        assert!(PortraitWear::from_soldier(&soldiers[1]).memorial_desaturated);
        let mia = LostSoldier::from_soldier(&soldiers[0], LostKind::Taken, "CITY RAID");
        let mia_wear = PortraitWear::from_lost_soldier(&mia);
        assert!(mia_wear.memorial_desaturated);
        assert_eq!(mia_wear.stage, 5);
        assert_eq!(mia_wear.scars, 4);
    }

    #[test]
    fn package_3f_eleven_ribbons_five_levels_deed_history_and_four_citations_with_zero_dice() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(404);
        let mut next_id = 1usize;
        let mut s = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        let mut known_citations = Vec::new();

        // Advance all 11 ribbons to Level 2 (`5` pts across 2 missions: `+3` then `+2`) and verify all 4 Citations unlock!
        let full_deeds = SoldierBattleDeeds {
            rifle_deeds: 2,
            shotgun_deeds: 2,
            knife_deeds: 2,
            explosives_deeds: 2,
            medic_deeds: 2,
            scout_deeds: 2,
            overwatch_deeds: 2,
            reach_deeds: 2,
            survivor_deeds: 2,
            creatures_deeds: 2,
            charmed_deeds: 2,
            weapon_name: "SERVICE RIFLE".to_string(),
            creatures_note: Some("Captured live TENDER specimen".to_string()),
            charmed_note: Some("Stray round felled LASH".to_string()),
            survivor_note: Some("Survived combat carrying field wounds".to_string()),
        };

        let (aw1, cit1) = award_soldier_ribbons(&mut s, &full_deeds, "CRASH SITE // SPORE", "JANUARY 03 2027", &mut known_citations);
        assert_eq!(aw1.len(), 11, "all 11 ribbons reach L1 at 3 pts");
        assert!(cit1.is_empty(), "citations require L2+");
        assert!(RibbonKind::ALL.iter().all(|&rk| s.ribbon_level(rk) == 1));

        let (aw2, cit2) = award_soldier_ribbons(&mut s, &full_deeds, "CITY RAID // THORN", "JANUARY 09 2027", &mut known_citations);
        assert_eq!(aw2.len(), 11, "all 11 ribbons reach L2 at 6 pts");
        assert_eq!(cit2.len(), 4, "all 4 starting citations unlock at L2 pairs");
        for ck in CitationKind::ALL {
            assert!(s.history.citations.contains(&ck));
            assert!(known_citations.contains(&ck));
        }

        // Advance RIFLE all the way to Level 5 (cap at 5, recording every level 1..=5 in ribbon_history)
        let rifle_heavy = SoldierBattleDeeds {
            rifle_deeds: 3, // +4 pts per battle
            weapon_name: "SERVICE RIFLE".to_string(),
            ..Default::default()
        };
        for m in 3..=7 {
            award_soldier_ribbons(
                &mut s,
                &rifle_heavy,
                &format!("OP #{}", m),
                "FEBRUARY 2027",
                &mut known_citations,
            );
        }
        assert_eq!(s.ribbon_level(RibbonKind::Rifle), 5);
        let rifle_levels: Vec<u8> = s
            .history
            .ribbon_history
            .iter()
            .filter(|a| a.ribbon == RibbonKind::Rifle)
            .map(|a| a.level)
            .collect();
        assert_eq!(rifle_levels, vec![1, 2, 3, 4, 5]);

        // Also test `award_post_battle_ribbons` reading real `PostBattleOutcome`, `Roll` log, `Incident`s, and KIA mission stamping:
        let mut s_live = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        let mut s_kia = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        s_kia.dead = true;
        s_live.weapon = data.weapons.iter().position(|w| w.name == "SHOTGUN").expect("SHOTGUN");
        s_live.kills = 2;
        // Killing a Tender (`kind 0`, person) does NOT count as beast kill, while live Tender capture DOES count toward CREATURES!
        s_live.history.kills_by_kind[0] = 2;
        s_live.history.pre_battle_medkits = 2;
        s_live.medkits = 1;
        s_live.history.pre_battle_grenades = 2;
        s_live.grenades = 1;
        let shooter_name = s_live.name.clone();
        let mut squad = vec![s_live, s_kia];

        let outcome = tactical::PostBattleOutcome {
            victory: true,
            withdrawn: false,
            kills: 2,
            kia: 1,
            lost: 1,
            live_captured: vec![CapturedAlienSpec {
                kind: 0,
                name: "Tender".to_string(),
                underwater: false,
                studied: false,
            }],
            deployed_survivors: vec![0],
            lost_alive: Vec::new(),
            loot: tactical::BattleLoot::default(),
        };
        let rolls = vec![Roll {
            who: shooter_name.clone(),
            what: "shot",
            odds: Some(18),
            roll: 11,
            passed: Some(true),
        }];
        let incidents = vec![tactical::Incident {
            kind: tactical::IncidentKind::StrayKill,
            turn: 2,
            shooter: 0,
            victim: 9,
            shooter_name,
            victim_name: "Lash".to_string(),
            shooter_soldier: Some(0),
            victim_soldier: None,
            harm: tactical::Harm::Killed,
        }];
        let mut book = Vec::new();
        let (awarded, _) = award_post_battle_ribbons(
            &mut squad,
            &[0],
            &data,
            false,
            &outcome,
            &rolls,
            &incidents,
            "LANDING SITE // BURR",
            "JANUARY 14 2027",
            &mut book,
        );
        assert!(!awarded.is_empty());
        assert_eq!(squad[0].ribbon_level(RibbonKind::Shotgun), 1);
        assert_eq!(squad[0].ribbon_level(RibbonKind::Medic), 1);
        assert_eq!(squad[0].ribbon_level(RibbonKind::Explosives), 1);
        assert_eq!(squad[0].ribbon_level(RibbonKind::Survivor), 1);
        assert_eq!(squad[0].ribbon_level(RibbonKind::Creatures), 1, "live Tender capture awards CREATURES L1");
        assert_eq!(squad[0].ribbon_level(RibbonKind::Charmed), 1, "stray kill + 18% hit awards CHARMED L1");
        assert_eq!(squad[1].history.kia_mission, "LANDING SITE // BURR");
    }

}
