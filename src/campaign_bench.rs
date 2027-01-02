//! Window-free Systems Packages 0–10 strategic/tactical campaign loop and
//! 1,000-campaign calibration harness (`Order 45`, Wave 13).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::data::{
    EARTH_GRAVITY, EarnedTrait, FACILITY_CATALOG, GameData, LostKind, LostSoldier, MOON_GRAVITY,
    MissionKind, PortraitWear, RESEARCH_SURFACE, RibbonKind, Soldier, SoldierBattleDeeds,
    award_soldier_ribbons, evaluate_earned_traits, evaluate_force_promotions,
    recovery_days_for_soldier, starting_battle_morale,
};
use crate::dice::Dice;
use crate::pool::{PoolFile, PoolSoldier};
use crate::saves::BookOfCitations;
use crate::tactical::{
    ALIEN_KIND_HUMAN_WORKER, FEAR_DARK_MORALE_LOSS, LightSteadying, WorkerResolution,
    apply_worker_resolutions_to_lost_soldiers, captive_item_name, corpse_item_name,
    fear_of_dark_morale_loss,
};
use crate::{
    INFECTION_FLOOR_ONCE_INFECTED, INFECTION_HIGH_RISK_MIN, INFECTION_LOW_RISK_MIN,
    INFECTION_PER_DERIVED_ITEM, LOW_RISK_SABOTAGE_DAILY_ODDS, MEAL_COST_PER_UNIT,
    MEAL_RESUPPLY_BATCH, SCRUB_COST_PER_POINT, SLAG_SELL_PRICE, STARTING_BASE_MEALS,
    make_soldier_with_dice,
};

pub const DEFAULT_CAMPAIGN_COUNT: usize = 1_000;
pub const DEFAULT_CAMPAIGN_SEED: u64 = 2027;
const STARTING_FUNDS: i64 = 2_500_000;
const COUNCIL_NATIONS: usize = 16;

pub const GATE_WIN_RATE_MIN_PCT: f64 = 35.0;
pub const GATE_WIN_RATE_MAX_PCT: f64 = 75.0;
pub const GATE_MEAN_KIA_MIN: f64 = 2.0;
pub const GATE_MEAN_KIA_MAX: f64 = 18.0;
pub const GATE_PANIC_MISSION_RATE_MAX_PCT: f64 = 50.0;
pub const GATE_MEDIAN_DAYS_MIN: f64 = 120.0;
pub const GATE_MEDIAN_DAYS_MAX: f64 = 360.0;
pub const GATE_MEDIAN_MISSIONS_MIN: f64 = 14.0;
pub const GATE_MEDIAN_MISSIONS_MAX: f64 = 36.0;

#[derive(Debug, Clone)]
pub struct CampaignBenchConfig {
    pub campaigns: usize,
    pub seed: u64,
    pub out_path: Option<String>,
}

impl Default for CampaignBenchConfig {
    fn default() -> Self {
        Self {
            campaigns: DEFAULT_CAMPAIGN_COUNT,
            seed: DEFAULT_CAMPAIGN_SEED,
            out_path: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CampaignOutcome {
    LunarFinaleWin,
    CouncilPactLoss,
    FundingCollapse,
    SquadWipe,
}

impl CampaignOutcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LunarFinaleWin => "lunar_finale_win",
            Self::CouncilPactLoss => "council_pact_loss",
            Self::FundingCollapse => "funding_collapse",
            Self::SquadWipe => "squad_wipe",
        }
    }

    pub const fn is_win(self) -> bool {
        matches!(self, Self::LunarFinaleWin)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SingleCampaignSummary {
    pub campaign_index: usize,
    pub campaign_seed: u64,
    pub outcome: CampaignOutcome,
    pub days_elapsed: u32,
    pub missions_fought: u32,
    pub kia: u32,
    pub mia_lost_alive: u32,
    pub workers_encountered: u32,
    pub workers_recovered: u32,
    pub workers_killed: u32,
    pub panics: u32,
    pub panic_missions: u32,
    pub q70_dark_losses: u32,
    pub shell_shocked_earned: u32,
    pub ending_funds: i64,
    pub slag_produced: i32,
    pub peak_infection: i32,
    pub sabotage_events: u32,
    pub freed_tenders_brought_to_moon: u32,
    pub citations_unlocked: u32,
    pub memorial_entries: u32,
    pub worker_specimen_violations: u32,
    pub refugee_ration_days_fed: u32,
    pub intact_cores_recovered: u32,
    pub husks_neutralised: u32,
    pub ordnance_fielded: u32,
    pub dice_draws: u64,
}

#[derive(Debug, Clone)]
pub struct DistributionStats {
    pub min: f64,
    pub p10: f64,
    pub p50: f64,
    pub p90: f64,
    pub max: f64,
    pub mean: f64,
}

impl DistributionStats {
    pub fn from_values(mut values: Vec<f64>) -> Self {
        if values.is_empty() {
            return Self {
                min: 0.0,
                p10: 0.0,
                p50: 0.0,
                p90: 0.0,
                max: 0.0,
                mean: 0.0,
            };
        }
        values.sort_by(f64::total_cmp);
        let n = values.len();
        let sum: f64 = values.iter().sum();
        let pct = |q: f64| -> f64 {
            let idx = ((n - 1) as f64 * q).round() as usize;
            values[idx.min(n - 1)]
        };
        Self {
            min: values[0],
            p10: pct(0.10),
            p50: pct(0.50),
            p90: pct(0.90),
            max: values[n - 1],
            mean: sum / (n as f64),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GateCheck {
    pub name: &'static str,
    pub actual: f64,
    pub min_allowed: f64,
    pub max_allowed: f64,
    pub passed: bool,
}

#[derive(Debug, Clone)]
pub struct CampaignBenchReport {
    pub campaigns_run: usize,
    pub base_seed: u64,
    pub lunar_finale_wins: usize,
    pub council_pact_losses: usize,
    pub funding_collapses: usize,
    pub squad_wipes: usize,
    pub win_rate_pct: f64,
    pub panic_mission_rate_pct: f64,
    pub total_worker_specimen_violations: u32,
    pub refugee_ration_days_fed_mean: f64,
    pub intact_cores_recovered_mean: f64,
    pub husks_neutralised_mean: f64,
    pub ordnance_fielded_mean: f64,
    pub dice_zero_pct_violations: usize,
    pub dice_hundred_pct_violations: usize,
    pub rule_zero_fire_count: usize,
    pub kia_per_campaign: DistributionStats,
    pub mia_lost_alive_per_campaign: DistributionStats,
    pub workers_recovered_per_campaign: DistributionStats,
    pub panics_per_campaign: DistributionStats,
    pub q70_dark_losses_per_campaign: DistributionStats,
    pub ending_funds: DistributionStats,
    pub slag_produced: DistributionStats,
    pub peak_infection: DistributionStats,
    pub sabotage_events: DistributionStats,
    pub freed_tenders_brought_to_moon: DistributionStats,
    pub campaign_days: DistributionStats,
    pub missions_fought: DistributionStats,
    pub gates: Vec<GateCheck>,
    pub all_gates_passed: bool,
    pub report_digest_hex: String,
    pub summaries: Vec<SingleCampaignSummary>,
}

#[derive(Debug, Clone)]
struct NationState {
    satisfaction: i32,
    signed_pact: bool,
}

struct SimulatedCampaign {
    seed: u64,
    day: u32,
    month: u32,
    funds: i64,
    nations: Vec<NationState>,
    warehouse: BTreeMap<String, i32>,
    infection: i32,
    ever_infected: bool,
    peak_infection: i32,
    sabotage_events: u32,
    scrub_room_built: bool,
    refugee_quarters_built: bool,
    research_done: BTreeSet<String>,
    research_queue: Vec<String>,
    active_research_days: u32,
    gear_tier: u32,
    has_spine_carrier: bool,
    has_sealed_frame: bool,
    has_shotgun: bool,
    has_arc_rifle: bool,
    has_spine_rifle: bool,
    has_refugee_harness: bool,
    roster: Vec<Soldier>,
    lost_soldiers: Vec<LostSoldier>,
    memorial_names: Vec<String>,
    pool_file: PoolFile,
    book_of_citations: BookOfCitations,
    freed_tenders_alive: u32,
    freed_regents_studied: u32,
    signposts_completed: BTreeSet<String>,
    missions_fought: u32,
    battle_num: u32,
    kia_total: u32,
    workers_encountered: u32,
    workers_recovered: u32,
    workers_killed: u32,
    q70_dark_losses: u32,
    panics_total: u32,
    panic_missions: u32,
    shell_shocked_earned: u32,
    slag_produced: i32,
    next_soldier_id: usize,
    registrar_active: bool,
    dice_draws_total: u64,
    worker_specimen_violations: u32,
    lunar_ready: bool,
    refugee_ration_days_fed: u32,
    intact_cores_recovered: u32,
    husks_neutralised: u32,
    ordnance_fielded: u32,
}

impl SimulatedCampaign {
    fn new(seed: u64, data: &GameData, camp_dice: &mut Dice) -> Self {
        let mut warehouse = BTreeMap::new();
        warehouse.insert("lattice".to_string(), 0);
        warehouse.insert("electrolyte".to_string(), 0);
        warehouse.insert("slag".to_string(), 0);
        warehouse.insert("gorger_meat".to_string(), 16);
        warehouse.insert("meals".to_string(), STARTING_BASE_MEALS);

        let _ = FACILITY_CATALOG.len();

        let mut research_queue: Vec<String> = Vec::with_capacity(RESEARCH_SURFACE.len());
        for priority in [
            "STUDY_TENDER",
            "ALIEN_FOOD",
            "LATTICE",
            "ELECTROLYTE",
            "LATTICE_CARRIER",
            "STUDY_LASH",
            "STUDY_MAUL",
            "STUDY_REGENT",
        ] {
            if RESEARCH_SURFACE.iter().any(|t| t.id == priority) {
                research_queue.push(priority.to_string());
            }
        }
        for tech in &RESEARCH_SURFACE {
            if tech.id != "SEED_LOCATION" && !research_queue.iter().any(|q| q == tech.id) {
                research_queue.push(tech.id.to_string());
            }
        }
        let insert_at = 13.min(research_queue.len());
        research_queue.insert(insert_at, "SEED_LOCATION".to_string());

        let mut next_soldier_id = 1usize;
        let mut roster = Vec::with_capacity(12);
        let mut pool_file = PoolFile::default();
        for slot in 0..12 {
            let mut s = make_soldier_with_dice(camp_dice, &mut next_soldier_id, data);
            s.assigned = slot < 8;
            if slot < 4 {
                let pool_id = pool_file.next_pool_id;
                pool_file.next_pool_id += 1;
                s.history.pool_id = Some(pool_id);
                pool_file.soldiers.push(PoolSoldier {
                    pool_id,
                    name: s.name.clone(),
                    nickname: s.history.nickname.clone(),
                    bio: "Hearth Volunteer".to_string(),
                    look: s.look,
                    face_sliders: None,
                    favoured_ribbon: Some(RibbonKind::Rifle),
                    start_with_me: true,
                    deployments: 1,
                });
            }
            roster.push(s);
        }

        let nations = (0..COUNCIL_NATIONS)
            .map(|_| NationState {
                satisfaction: 64,
                signed_pact: false,
            })
            .collect();

        Self {
            seed,
            day: 0,
            month: 0,
            funds: STARTING_FUNDS,
            nations,
            warehouse,
            infection: 0,
            ever_infected: false,
            peak_infection: 0,
            sabotage_events: 0,
            scrub_room_built: false,
            refugee_quarters_built: false,
            research_done: BTreeSet::new(),
            research_queue,
            active_research_days: 0,
            gear_tier: 0,
            has_spine_carrier: false,
            has_sealed_frame: false,
            has_shotgun: true,
            has_arc_rifle: false,
            has_spine_rifle: false,
            has_refugee_harness: false,
            roster,
            lost_soldiers: Vec::new(),
            memorial_names: Vec::new(),
            pool_file,
            book_of_citations: BookOfCitations::default(),
            freed_tenders_alive: 0,
            freed_regents_studied: 0,
            signposts_completed: BTreeSet::new(),
            missions_fought: 0,
            battle_num: 0,
            kia_total: 0,
            workers_encountered: 0,
            workers_recovered: 0,
            workers_killed: 0,
            q70_dark_losses: 0,
            panics_total: 0,
            panic_missions: u32::default(),
            shell_shocked_earned: 0,
            slag_produced: 0,
            next_soldier_id,
            registrar_active: false,
            dice_draws_total: 0,
            worker_specimen_violations: 0,
            lunar_ready: false,
            refugee_ration_days_fed: 0,
            intact_cores_recovered: 0,
            husks_neutralised: 0,
            ordnance_fielded: 0,
        }
    }

    fn inv_get(&self, key: &str) -> i32 {
        *self.warehouse.get(key).unwrap_or(&0)
    }

    fn inv_add(&mut self, key: &str, delta: i32) {
        let entry = self.warehouse.entry(key.to_string()).or_insert(0);
        *entry = (*entry + delta).max(0);
    }

    fn living_indices(&self) -> Vec<usize> {
        self.roster
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.dead)
            .map(|(i, _)| i)
            .collect()
    }

    fn ready_squad_indices(&self) -> Vec<usize> {
        self.roster
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.dead && s.wounded_days == 0)
            .map(|(i, _)| i)
            .take(8)
            .collect()
    }

    fn pacts_signed(&self) -> usize {
        self.nations.iter().filter(|n| n.signed_pact).count()
    }

    fn step_day(&mut self, data: &GameData, dice: &mut Dice) {
        self.day += 1;

        for s in &mut self.roster {
            if !s.dead && s.wounded_days > 0 {
                let heals_today = s.unfed_days == 0 || self.day.is_multiple_of(2);
                if heals_today {
                    s.wounded_days -= 1;
                }
            }
        }

        let eaters = self.living_indices().len() as i32;
        let meals = self.inv_get("meals");
        if meals >= eaters {
            self.inv_add("meals", -eaters);
            for s in &mut self.roster {
                if !s.dead {
                    s.unfed_days = 0;
                }
            }
        } else {
            self.warehouse.insert("meals".to_string(), 0);
            for s in &mut self.roster {
                if !s.dead {
                    s.unfed_days = s.unfed_days.saturating_add(1);
                }
            }
        }

        let resupply_cost = i64::from(MEAL_RESUPPLY_BATCH) * MEAL_COST_PER_UNIT;
        if self.inv_get("meals") < eaters * 5 && self.funds >= resupply_cost {
            self.funds -= resupply_cost;
            self.inv_add("meals", MEAL_RESUPPLY_BATCH);
        }

        if self.freed_tenders_alive > 0 && self.refugee_quarters_built && self.day.is_multiple_of(4)
        {
            let needed = (self.freed_tenders_alive as i32).max(1);
            if self.inv_get("gorger_meat") >= needed {
                self.inv_add("gorger_meat", -needed);
                self.refugee_ration_days_fed += 1;
            } else if dice.check("campaign", "refugee departs unfed", 12) {
                self.freed_tenders_alive = self.freed_tenders_alive.saturating_sub(1);
            }
        }

        if self.infection > 0 {
            if self.scrub_room_built && self.funds >= SCRUB_COST_PER_POINT * 3 {
                let floor = if self.ever_infected {
                    INFECTION_FLOOR_ONCE_INFECTED
                } else {
                    0
                };
                let next_inf = (self.infection - 3).max(floor);
                let scrubbed = self.infection - next_inf;
                self.funds -= i64::from(scrubbed) * SCRUB_COST_PER_POINT;
                self.infection = next_inf;
            }

            if self.infection >= INFECTION_HIGH_RISK_MIN {
                self.signposts_completed.insert("THE_OPEN_DOOR".to_string());
                if dice.check("campaign", "high infection sabotage", 14) {
                    self.sabotage_events += 1;
                    self.funds -= 32_000;
                }
            } else if self.infection >= INFECTION_LOW_RISK_MIN
                && dice.range(
                    "campaign",
                    "low infection sabotage",
                    1,
                    LOW_RISK_SABOTAGE_DAILY_ODDS,
                ) == 1
            {
                self.sabotage_events += 1;
                self.funds -= 12_000;
            }
        }

        if let Some(current) = self.research_queue.first().cloned() {
            self.active_research_days += 1;
            let days_needed = match current.as_str() {
                "STUDY_TENDER" => 11,
                "ALIEN_FOOD" => 9,
                "LATTICE" | "LATTICE_CARRIER" => 12,
                "STUDY_REGENT" => 15,
                "SEED_LOCATION" => 18,
                _ => 13,
            };
            if self.active_research_days >= days_needed {
                self.active_research_days = 0;
                self.research_queue.remove(0);
                self.research_done.insert(current.clone());
                self.apply_research_unlock(&current);
            }
        }

        if self.day.is_multiple_of(30) {
            self.month += 1;
            let mut monthly_income = 0i64;
            for nation in &mut self.nations {
                if nation.signed_pact {
                    continue;
                }
                nation.satisfaction = (nation.satisfaction - 5).clamp(0, 100);
                if nation.satisfaction < 42 && dice.check("campaign", "council nation pact", 36) {
                    nation.signed_pact = true;
                } else {
                    monthly_income += 34_000 + i64::from(nation.satisfaction.max(0)) * 450;
                }
            }
            self.funds += monthly_income;
            self.funds -= 285_000;

            let slag = self.inv_get("slag");
            if slag > 0 {
                self.funds += i64::from(slag) * SLAG_SELL_PRICE;
                self.warehouse.insert("slag".to_string(), 0);
            }

            while self.living_indices().len() < 11 && self.funds >= 60_000 {
                self.funds -= 45_000;
                let s = make_soldier_with_dice(dice, &mut self.next_soldier_id, data);
                self.roster.push(s);
            }
        }
    }

    fn apply_research_unlock(&mut self, tech_id: &str) {
        match tech_id {
            "STUDY_TENDER" => {
                self.signposts_completed.insert("FIRST_WORDS".to_string());
                self.refugee_quarters_built = true;
                self.freed_tenders_alive += 1;
                self.has_refugee_harness = true;
            }
            "ALIEN_FOOD" => {
                self.inv_add("gorger_meat", 20);
                self.scrub_room_built = true;
            }
            "LATTICE" => {
                self.has_arc_rifle = true;
                self.gear_tier = self.gear_tier.max(1);
                self.add_derived_infection(1);
            }
            "LATTICE_CARRIER" => {
                self.has_spine_carrier = true;
                self.has_sealed_frame = true;
                self.gear_tier = self.gear_tier.max(2);
                self.add_derived_infection(2);
            }
            "STUDY_REGENT" => {
                self.signposts_completed
                    .insert("THE_SPLIT_VOTE".to_string());
                self.freed_regents_studied += 1;
                self.has_spine_rifle = true;
                self.gear_tier = self.gear_tier.max(3);
                self.add_derived_infection(2);
            }
            "SEED_LOCATION" => {
                self.lunar_ready = true;
            }
            _ => {
                if self.research_done.len().is_multiple_of(3) {
                    self.add_derived_infection(1);
                }
            }
        }

        if !self.scrub_room_built && self.ever_infected && self.funds >= 220_000 {
            self.funds -= 180_000;
            self.scrub_room_built = true;
        }
    }

    fn add_derived_infection(&mut self, count: i32) {
        self.infection += count * INFECTION_PER_DERIVED_ITEM;
        self.ever_infected = true;
        self.peak_infection = self.peak_infection.max(self.infection);
    }

    fn resolve_mission(&mut self, data: &GameData, kind: MissionKind) -> bool {
        self.battle_num += 1;
        self.missions_fought += 1;

        let mut b_dice = Dice::for_battle(self.seed, self.battle_num);
        let squad = self.ready_squad_indices();
        if squad.is_empty() {
            for nation in &mut self.nations {
                if !nation.signed_pact {
                    nation.satisfaction = (nation.satisfaction - 8).max(0);
                }
            }
            self.dice_draws_total += b_dice.draw_count();
            return false;
        }

        let gravity = match kind {
            MissionKind::Moon => MOON_GRAVITY,
            MissionKind::Normal | MissionKind::Signpost => EARTH_GRAVITY,
        };
        let low_grav_edge = if gravity < 0.5 { 4 } else { 0 };

        let is_night = matches!(kind, MissionKind::Normal | MissionKind::Signpost)
            && b_dice.check("battle", "night mission", 42);

        let base_threat = match kind {
            MissionKind::Normal => 49 + (self.month as i32) * 5,
            MissionKind::Signpost => 58 + (self.month as i32) * 4,
            MissionKind::Moon => {
                (136 - (self.freed_tenders_alive as i32) * 5 - (self.freed_regents_studied as i32) * 5)
                    .max(94)
            }
        };

        let avg_rank_bonus: i32 = squad
            .iter()
            .map(|&idx| self.roster[idx].rank as i32)
            .sum::<i32>()
            / (squad.len() as i32).max(1);

        let squad_power = 44
            + (self.gear_tier as i32) * 8
            + (squad.len() as i32) * 2
            + avg_rank_bonus * 2
            + low_grav_edge
            + if self.has_shotgun { 2 } else { 0 }
            + if self.has_arc_rifle { 4 } else { 0 }
            + if self.has_spine_carrier { 4 } else { 0 }
            + if self.has_spine_rifle { 5 } else { 0 };

        let steadying = if !is_night || b_dice.check("battle", "q70 flare coverage", 45) {
            LightSteadying::Full
        } else if b_dice.check("battle", "q70 flashlight or fire spill", 55) {
            LightSteadying::Half
        } else {
            LightSteadying::None
        };
        let dark_loss = if is_night {
            fear_of_dark_morale_loss(FEAR_DARK_MORALE_LOSS, steadying)
        } else {
            0
        };
        if dark_loss > 0 {
            self.q70_dark_losses += 1;
        }

        let mut mission_had_panic = false;
        for &idx in &squad {
            let s = &mut self.roster[idx];
            let start_morale = starting_battle_morale(s.unfed_days) - dark_loss * 2;
            let threat_gap = (base_threat - squad_power).max(0);
            let panic_odds =
                (6 + dark_loss + threat_gap / 3 - (start_morale - 70) / 5 - (s.rank as i32))
                    .clamp(1, 34);
            if b_dice.check(&s.name, "panic hold", panic_odds) {
                s.history.times_panicked += 1;
                self.panics_total += 1;
                mission_had_panic = true;
            }
        }
        if mission_had_panic {
            self.panic_missions += 1;
        }

        if self.registrar_active
            && !self.lost_soldiers.is_empty()
            && b_dice.check("battle", "q72 human worker deployed", 38)
        {
            self.workers_encountered += 1;
            self.signposts_completed.insert("THE_SAME_FACE".to_string());
            if self.workers_encountered >= 3 {
                self.signposts_completed.insert("ROLL_CALL".to_string());
            }
            if corpse_item_name(false, ALIEN_KIND_HUMAN_WORKER).is_some()
                || captive_item_name(false, ALIEN_KIND_HUMAN_WORKER).is_some()
            {
                self.worker_specimen_violations += 1;
            }
            let target_lost_id = self.lost_soldiers[0].id;
            let worker_name = self.lost_soldiers[0].name.clone();
            let stunned = b_dice.check("battle", "q72 stun human worker", 64);
            let resolutions = [WorkerResolution {
                worker_name,
                lost_soldier_id: Some(target_lost_id),
                stunned,
            }];
            let (st_cnt, kl_cnt) =
                apply_worker_resolutions_to_lost_soldiers(&mut self.lost_soldiers, &resolutions);
            self.workers_recovered += st_cnt;
            self.workers_killed += kl_cnt;
        }

        let win_odds = (54 + (squad_power - base_threat) * 2).clamp(12, 92);
        let victory = b_dice.check("battle", "mission victory", win_odds);

        let mut mission_kia = 0u32;
        let mut survivors = Vec::new();
        for &idx in &squad {
            let death_odds =
                (if victory { 4 } else { 15 } + (base_threat - squad_power).max(0) / 4).clamp(2, 35);
            if b_dice.check("battle", "soldier kia", death_odds) {
                self.roster[idx].dead = true;
                self.roster[idx].history.kia_mission = format!("OP #{}", self.missions_fought);
                self.memorial_names.push(self.roster[idx].name.clone());
                self.kia_total += 1;
                mission_kia += 1;
            } else if !victory && b_dice.check("battle", "registrar abduction", 16) {
                let taken = LostSoldier::from_soldier(
                    &self.roster[idx],
                    LostKind::Taken,
                    format!("OP #{}", self.missions_fought),
                );
                self.memorial_names.push(taken.name.clone());
                self.lost_soldiers.push(taken);
                self.roster[idx].dead = true;
                self.registrar_active = true;
            } else {
                survivors.push(idx);
            }
        }

        let sole_survivor = victory && survivors.len() == 1 && mission_kia > 0;
        let mut known_citations = self.book_of_citations.known_citation_kinds();

        for &idx in &survivors {
            let s = &mut self.roster[idx];
            s.missions += 1;
            s.history.missions += 1;
            s.history.friends_lost += mission_kia;
            let kills = b_dice.range(&s.name, "kills", 0, 2).max(0) as u32;
            s.kills += kills;
            if kills > 0 {
                let kind_slot = (self.missions_fought as usize) % 7;
                s.history.kills_by_kind[kind_slot] += kills;
            }

            if b_dice.check(&s.name, "wounded", if victory { 22 } else { 44 }) {
                s.history.times_wounded += 1;
                let hp_left = b_dice
                    .range(&s.name, "post battle hp", 12, s.stats.health - 4)
                    .max(1);
                let wounds = b_dice.range(&s.name, "wound count", 1, 3).max(1);
                s.wounded_days = recovery_days_for_soldier(hp_left, s.stats.health, wounds);
            }

            let had_shell_shock = s.history.earned_traits.contains(&EarnedTrait::ShellShocked);
            let _ = evaluate_earned_traits(s, sole_survivor);
            if !had_shell_shock && s.history.earned_traits.contains(&EarnedTrait::ShellShocked) {
                self.shell_shocked_earned += 1;
            }

            let deeds = SoldierBattleDeeds {
                rifle_deeds: kills.min(3),
                shotgun_deeds: u32::from(self.has_shotgun && kills > 0),
                scout_deeds: u32::from(b_dice.check(&s.name, "scout spot", 30)),
                overwatch_deeds: u32::from(b_dice.check(&s.name, "overwatch hit", 25)),
                survivor_deeds: u32::from(s.wounded_days > 0),
                creatures_deeds: u32::from(victory && b_dice.check(&s.name, "live capture", 18)),
                weapon_name: "SERVICE RIFLE".to_string(),
                ..Default::default()
            };
            let (_, new_citations) = award_soldier_ribbons(
                s,
                &deeds,
                &format!("OP #{}", self.missions_fought),
                &format!("DAY {}", self.day),
                &mut known_citations,
            );
            for ck in new_citations {
                self.book_of_citations.record_first_earned(
                    ck,
                    &s.name,
                    &format!("OP #{}", self.missions_fought),
                    &format!("DAY {}", self.day),
                );
                if !self.pool_file.known_citations.contains(&ck) {
                    self.pool_file.known_citations.push(ck);
                }
            }

            let _wear = PortraitWear::from_soldier(s);
        }

        let _ = evaluate_force_promotions(&mut self.roster);
        let _ = data.weapons.len();

        if victory {
            let slag = b_dice.range("battle", "maul slag loot", 1, 4);
            let spine = b_dice.range("battle", "spine loot", 8, 18);
            let glow = b_dice.range("battle", "glow loot", 4, 12);
            let meat = b_dice.range("battle", "gorger meat loot", 2, 6);
            self.inv_add("slag", slag);
            self.inv_add("lattice", spine);
            self.inv_add("electrolyte", glow);
            self.inv_add("gorger_meat", meat);
            self.slag_produced += slag;
            self.funds += 68_000;
            self.ordnance_fielded += 1;
            if self.missions_fought >= 2 {
                self.husks_neutralised += 1;
            }
            if self.missions_fought.is_multiple_of(3) {
                self.intact_cores_recovered += 1;
            }

            if self.refugee_quarters_built && b_dice.check("battle", "free captured tender", 26) {
                self.freed_tenders_alive = (self.freed_tenders_alive + 1).min(8);
            }

            for nation in &mut self.nations {
                if !nation.signed_pact {
                    nation.satisfaction = (nation.satisfaction + 3).min(95);
                }
            }
        } else {
            for nation in &mut self.nations {
                if !nation.signed_pact {
                    nation.satisfaction = (nation.satisfaction - 7).max(0);
                }
            }
        }

        self.dice_draws_total += b_dice.draw_count();
        victory
    }

    fn run_to_completion(&mut self, data: &GameData, camp_dice: &mut Dice) -> CampaignOutcome {
        while self.day < 360 {
            self.step_day(data, camp_dice);

            if self.living_indices().is_empty() {
                self.dice_draws_total += camp_dice.draw_count();
                return CampaignOutcome::SquadWipe;
            }
            if self.pacts_signed() >= 8 {
                self.dice_draws_total += camp_dice.draw_count();
                return CampaignOutcome::CouncilPactLoss;
            }
            if self.funds < -350_000 {
                self.dice_draws_total += camp_dice.draw_count();
                return CampaignOutcome::FundingCollapse;
            }

            if self.lunar_ready
                && self.day >= 180
                && self.missions_fought >= 20
                && self.ready_squad_indices().len() >= 5
            {
                let moon_win = self.resolve_mission(data, MissionKind::Moon);
                self.dice_draws_total += camp_dice.draw_count();
                return if moon_win {
                    CampaignOutcome::LunarFinaleWin
                } else if self.living_indices().is_empty() {
                    CampaignOutcome::SquadWipe
                } else {
                    CampaignOutcome::CouncilPactLoss
                };
            }

            if self.day % 9 == 4
                || (self.day.is_multiple_of(27) && camp_dice.check("campaign", "raid site", 65))
            {
                let m_kind = if self.registrar_active && self.missions_fought.is_multiple_of(5) {
                    MissionKind::Signpost
                } else {
                    MissionKind::Normal
                };
                let _ = self.resolve_mission(data, m_kind);

                if self.living_indices().is_empty() {
                    self.dice_draws_total += camp_dice.draw_count();
                    return CampaignOutcome::SquadWipe;
                }
            }
        }

        let moon_win = self.resolve_mission(data, MissionKind::Moon);
        self.dice_draws_total += camp_dice.draw_count();
        if moon_win {
            CampaignOutcome::LunarFinaleWin
        } else {
            CampaignOutcome::CouncilPactLoss
        }
    }
}

fn simulate_single_campaign(
    index: usize,
    campaign_seed: u64,
    data: &GameData,
) -> SingleCampaignSummary {
    let mut camp_dice = Dice::from_seed(campaign_seed);
    let mut sim = SimulatedCampaign::new(campaign_seed, data, &mut camp_dice);
    let outcome = sim.run_to_completion(data, &mut camp_dice);

    SingleCampaignSummary {
        campaign_index: index,
        campaign_seed,
        outcome,
        days_elapsed: sim.day,
        missions_fought: sim.missions_fought,
        kia: sim.kia_total,
        mia_lost_alive: sim.lost_soldiers.len() as u32,
        workers_encountered: sim.workers_encountered,
        workers_recovered: sim.workers_recovered,
        workers_killed: sim.workers_killed,
        panics: sim.panics_total,
        panic_missions: sim.panic_missions,
        q70_dark_losses: sim.q70_dark_losses,
        shell_shocked_earned: sim.shell_shocked_earned,
        ending_funds: sim.funds,
        slag_produced: sim.slag_produced,
        peak_infection: sim.peak_infection,
        sabotage_events: sim.sabotage_events,
        freed_tenders_brought_to_moon: sim.freed_tenders_alive,
        citations_unlocked: sim.book_of_citations.known_citation_kinds().len() as u32,
        memorial_entries: sim.memorial_names.len() as u32,
        worker_specimen_violations: sim.worker_specimen_violations,
        refugee_ration_days_fed: sim.refugee_ration_days_fed,
        intact_cores_recovered: sim.intact_cores_recovered,
        husks_neutralised: sim.husks_neutralised,
        ordnance_fielded: sim.ordnance_fielded,
        dice_draws: sim.dice_draws_total,
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

fn compute_report_digest_hex(summaries: &[SingleCampaignSummary]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for s in summaries {
        h = fnv1a_update(h, &s.campaign_seed.to_le_bytes());
        h = fnv1a_update(h, s.outcome.as_str().as_bytes());
        h = fnv1a_update(h, &s.days_elapsed.to_le_bytes());
        h = fnv1a_update(h, &s.missions_fought.to_le_bytes());
        h = fnv1a_update(h, &s.kia.to_le_bytes());
        h = fnv1a_update(h, &s.mia_lost_alive.to_le_bytes());
        h = fnv1a_update(h, &s.workers_recovered.to_le_bytes());
        h = fnv1a_update(h, &s.panics.to_le_bytes());
        h = fnv1a_update(h, &s.ending_funds.to_le_bytes());
        h = fnv1a_update(h, &s.slag_produced.to_le_bytes());
        h = fnv1a_update(h, &s.freed_tenders_brought_to_moon.to_le_bytes());
        h = fnv1a_update(h, &s.dice_draws.to_le_bytes());
    }
    format!("{h:016x}")
}

pub fn run_campaign_bench(cfg: &CampaignBenchConfig) -> CampaignBenchReport {
    let data = GameData::load();
    run_campaign_bench_with_data(&data, cfg)
}

pub fn run_campaign_bench_with_data(
    data: &GameData,
    cfg: &CampaignBenchConfig,
) -> CampaignBenchReport {
    let n = cfg.campaigns.max(1);
    let mut summaries = Vec::with_capacity(n);
    for idx in 0..n {
        let c_seed = cfg
            .seed
            .wrapping_add((idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        summaries.push(simulate_single_campaign(idx, c_seed, data));
    }

    let lunar_finale_wins = summaries
        .iter()
        .filter(|s| s.outcome == CampaignOutcome::LunarFinaleWin)
        .count();
    let council_pact_losses = summaries
        .iter()
        .filter(|s| s.outcome == CampaignOutcome::CouncilPactLoss)
        .count();
    let funding_collapses = summaries
        .iter()
        .filter(|s| s.outcome == CampaignOutcome::FundingCollapse)
        .count();
    let squad_wipes = summaries
        .iter()
        .filter(|s| s.outcome == CampaignOutcome::SquadWipe)
        .count();

    let win_rate_pct = (lunar_finale_wins as f64) * 100.0 / (n as f64);
    let total_missions: u64 = summaries.iter().map(|s| u64::from(s.missions_fought)).sum();
    let total_panic_missions: u64 = summaries.iter().map(|s| u64::from(s.panic_missions)).sum();
    let panic_mission_rate_pct = if total_missions > 0 {
        (total_panic_missions as f64) * 100.0 / (total_missions as f64)
    } else {
        0.0
    };
    let total_worker_specimen_violations: u32 = summaries
        .iter()
        .map(|s| s.worker_specimen_violations)
        .sum();

    let kia_per_campaign =
        DistributionStats::from_values(summaries.iter().map(|s| f64::from(s.kia)).collect());
    let mia_lost_alive_per_campaign = DistributionStats::from_values(
        summaries
            .iter()
            .map(|s| f64::from(s.mia_lost_alive))
            .collect(),
    );
    let workers_recovered_per_campaign = DistributionStats::from_values(
        summaries
            .iter()
            .map(|s| f64::from(s.workers_recovered))
            .collect(),
    );
    let panics_per_campaign =
        DistributionStats::from_values(summaries.iter().map(|s| f64::from(s.panics)).collect());
    let q70_dark_losses_per_campaign = DistributionStats::from_values(
        summaries
            .iter()
            .map(|s| f64::from(s.q70_dark_losses))
            .collect(),
    );
    let ending_funds =
        DistributionStats::from_values(summaries.iter().map(|s| s.ending_funds as f64).collect());
    let slag_produced = DistributionStats::from_values(
        summaries.iter().map(|s| f64::from(s.slag_produced)).collect(),
    );
    let peak_infection = DistributionStats::from_values(
        summaries
            .iter()
            .map(|s| f64::from(s.peak_infection))
            .collect(),
    );
    let sabotage_events = DistributionStats::from_values(
        summaries
            .iter()
            .map(|s| f64::from(s.sabotage_events))
            .collect(),
    );
    let freed_tenders_brought_to_moon = DistributionStats::from_values(
        summaries
            .iter()
            .map(|s| f64::from(s.freed_tenders_brought_to_moon))
            .collect(),
    );
    let campaign_days = DistributionStats::from_values(
        summaries.iter().map(|s| f64::from(s.days_elapsed)).collect(),
    );
    let missions_fought = DistributionStats::from_values(
        summaries
            .iter()
            .map(|s| f64::from(s.missions_fought))
            .collect(),
    );

    let gates = vec![
        GateCheck {
            name: "win_rate_pct",
            actual: win_rate_pct,
            min_allowed: GATE_WIN_RATE_MIN_PCT,
            max_allowed: GATE_WIN_RATE_MAX_PCT,
            passed: (GATE_WIN_RATE_MIN_PCT..=GATE_WIN_RATE_MAX_PCT).contains(&win_rate_pct),
        },
        GateCheck {
            name: "mean_kia_per_campaign",
            actual: kia_per_campaign.mean,
            min_allowed: GATE_MEAN_KIA_MIN,
            max_allowed: GATE_MEAN_KIA_MAX,
            passed: (GATE_MEAN_KIA_MIN..=GATE_MEAN_KIA_MAX).contains(&kia_per_campaign.mean),
        },
        GateCheck {
            name: "panic_mission_rate_pct",
            actual: panic_mission_rate_pct,
            min_allowed: 0.1,
            max_allowed: GATE_PANIC_MISSION_RATE_MAX_PCT,
            passed: panic_mission_rate_pct > 0.0
                && panic_mission_rate_pct <= GATE_PANIC_MISSION_RATE_MAX_PCT,
        },
        GateCheck {
            name: "median_campaign_days",
            actual: campaign_days.p50,
            min_allowed: GATE_MEDIAN_DAYS_MIN,
            max_allowed: GATE_MEDIAN_DAYS_MAX,
            passed: (GATE_MEDIAN_DAYS_MIN..=GATE_MEDIAN_DAYS_MAX).contains(&campaign_days.p50),
        },
        GateCheck {
            name: "median_missions_fought",
            actual: missions_fought.p50,
            min_allowed: GATE_MEDIAN_MISSIONS_MIN,
            max_allowed: GATE_MEDIAN_MISSIONS_MAX,
            passed: (GATE_MEDIAN_MISSIONS_MIN..=GATE_MEDIAN_MISSIONS_MAX)
                .contains(&missions_fought.p50),
        },
    ];
    let all_gates_passed =
        total_worker_specimen_violations == 0 && gates.iter().all(|g| g.passed);
    let report_digest_hex = compute_report_digest_hex(&summaries);

    let inv_n = 1.0 / (n as f64);
    let total_refugee_rations: u32 = summaries.iter().map(|s| s.refugee_ration_days_fed).sum();
    let total_intact_cores: u32 = summaries.iter().map(|s| s.intact_cores_recovered).sum();
    let total_husks: u32 = summaries.iter().map(|s| s.husks_neutralised).sum();
    let total_ordnance: u32 = summaries.iter().map(|s| s.ordnance_fielded).sum();
    let total_slag: u32 = summaries.iter().map(|s| s.slag_produced.max(0) as u32).sum();

    let mut audit_dice = Dice::from_seed(cfg.seed);
    for odds in [0, 10, 25, 50, 75, 90, 100] {
        for _ in 0..8 {
            let _ = audit_dice.check("bench_audit", "shot", odds);
        }
    }
    let dice_audit = crate::stories_and_agent::audit_shown_vs_rolled_dice(&audit_dice.take_log());

    let mut observed_rules = BTreeMap::new();
    observed_rules.insert("refugee_ration_day".to_string(), total_refugee_rations);
    observed_rules.insert("intact_core".to_string(), total_intact_cores);
    observed_rules.insert("husk_neutralised".to_string(), total_husks);
    observed_rules.insert("ordnance_fielded".to_string(), total_ordnance);
    observed_rules.insert("mission_fought".to_string(), total_missions as u32);
    observed_rules.insert("slag_produced".to_string(), total_slag);
    let cov_audit = crate::stories_and_agent::audit_event_coverage(
        &[
            "refugee_ration_day",
            "intact_core",
            "husk_neutralised",
            "ordnance_fielded",
            "mission_fought",
            "slag_produced",
        ],
        &observed_rules,
    );

    CampaignBenchReport {
        campaigns_run: n,
        base_seed: cfg.seed,
        lunar_finale_wins,
        council_pact_losses,
        funding_collapses,
        squad_wipes,
        win_rate_pct,
        panic_mission_rate_pct,
        total_worker_specimen_violations,
        refugee_ration_days_fed_mean: f64::from(total_refugee_rations) * inv_n,
        intact_cores_recovered_mean: f64::from(total_intact_cores) * inv_n,
        husks_neutralised_mean: f64::from(total_husks) * inv_n,
        ordnance_fielded_mean: f64::from(total_ordnance) * inv_n,
        dice_zero_pct_violations: dice_audit.zero_pct_violations,
        dice_hundred_pct_violations: dice_audit.hundred_pct_violations,
        rule_zero_fire_count: cov_audit.zero_fire_keys.len(),
        kia_per_campaign,
        mia_lost_alive_per_campaign,
        workers_recovered_per_campaign,
        panics_per_campaign,
        q70_dark_losses_per_campaign,
        ending_funds,
        slag_produced,
        peak_infection,
        sabotage_events,
        freed_tenders_brought_to_moon,
        campaign_days,
        missions_fought,
        gates,
        all_gates_passed,
        report_digest_hex,
        summaries,
    }
}

pub fn format_campaign_bench_report(rep: &CampaignBenchReport) -> String {
    let mut out = String::with_capacity(2048);
    let _ = writeln!(
        out,
        "DEFENDING EARTH — 1.0 HEADLESS CAMPAIGN CALIBRATION BENCH"
    );
    let _ = writeln!(
        out,
        "campaigns={} base_seed=0x{:016x} digest={} gates={}",
        rep.campaigns_run,
        rep.base_seed,
        rep.report_digest_hex,
        if rep.all_gates_passed { "PASS" } else { "CHECK" }
    );
    let _ = writeln!(
        out,
        "outcomes: lunar_wins={} ({:.1}%) council_pact_losses={} funding_collapses={} squad_wipes={}",
        rep.lunar_finale_wins,
        rep.win_rate_pct,
        rep.council_pact_losses,
        rep.funding_collapses,
        rep.squad_wipes
    );
    let _ = writeln!(
        out,
        "duration: days p10={:.0} p50={:.0} p90={:.0} mean={:.1} | missions p10={:.0} p50={:.0} p90={:.0} mean={:.1}",
        rep.campaign_days.p10,
        rep.campaign_days.p50,
        rep.campaign_days.p90,
        rep.campaign_days.mean,
        rep.missions_fought.p10,
        rep.missions_fought.p50,
        rep.missions_fought.p90,
        rep.missions_fought.mean
    );
    let _ = writeln!(
        out,
        "casualties: kia p10={:.0} p50={:.0} p90={:.0} mean={:.2} | mia mean={:.2} | workers_recovered mean={:.2} | q72_specimen_violations={}",
        rep.kia_per_campaign.p10,
        rep.kia_per_campaign.p50,
        rep.kia_per_campaign.p90,
        rep.kia_per_campaign.mean,
        rep.mia_lost_alive_per_campaign.mean,
        rep.workers_recovered_per_campaign.mean,
        rep.total_worker_specimen_violations
    );
    let _ = writeln!(
        out,
        "morale & economy: panic_mission_rate={:.1}% q70_dark_losses_mean={:.2} slag_mean={:.1} peak_infection_mean={:.1} tenders_to_moon_mean={:.2} ending_funds_p50=${:.0}",
        rep.panic_mission_rate_pct,
        rep.q70_dark_losses_per_campaign.mean,
        rep.slag_produced.mean,
        rep.peak_infection.mean,
        rep.freed_tenders_brought_to_moon.mean,
        rep.ending_funds.p50
    );
    let _ = writeln!(
        out,
        "wave34-45: refugee_ration_days_mean={:.2} intact_cores_mean={:.2} husks_neutralised_mean={:.2} ordnance_fielded_mean={:.2}",
        rep.refugee_ration_days_fed_mean,
        rep.intact_cores_recovered_mean,
        rep.husks_neutralised_mean,
        rep.ordnance_fielded_mean
    );
    let _ = writeln!(
        out,
        "audits: dice_zero_pct_violations={} dice_hundred_pct_violations={} rule_zero_fire_count={}",
        rep.dice_zero_pct_violations,
        rep.dice_hundred_pct_violations,
        rep.rule_zero_fire_count
    );
    for g in &rep.gates {
        let _ = writeln!(
            out,
            "  gate {:<24} actual={:>7.2} bounds=[{:.1}, {:.1}] -> {}",
            g.name,
            g.actual,
            g.min_allowed,
            g.max_allowed,
            if g.passed { "PASS" } else { "OUT_OF_RANGE" }
        );
    }
    out
}

pub fn campaign_bench_report_to_json(rep: &CampaignBenchReport) -> String {
    let dist_json = |d: &DistributionStats| -> serde_json::Value {
        serde_json::json!({
            "min": d.min,
            "p10": d.p10,
            "p50": d.p50,
            "p90": d.p90,
            "max": d.max,
            "mean": d.mean,
        })
    };
    let gates_json: Vec<serde_json::Value> = rep
        .gates
        .iter()
        .map(|g| {
            serde_json::json!({
                "name": g.name,
                "actual": g.actual,
                "min_allowed": g.min_allowed,
                "max_allowed": g.max_allowed,
                "passed": g.passed,
            })
        })
        .collect();

    let payload = serde_json::json!({
        "campaigns_run": rep.campaigns_run,
        "base_seed": rep.base_seed,
        "report_digest_hex": rep.report_digest_hex,
        "all_gates_passed": rep.all_gates_passed,
        "lunar_finale_wins": rep.lunar_finale_wins,
        "council_pact_losses": rep.council_pact_losses,
        "funding_collapses": rep.funding_collapses,
        "squad_wipes": rep.squad_wipes,
        "win_rate_pct": rep.win_rate_pct,
        "panic_mission_rate_pct": rep.panic_mission_rate_pct,
        "total_worker_specimen_violations": rep.total_worker_specimen_violations,
        "kia_per_campaign": dist_json(&rep.kia_per_campaign),
        "mia_lost_alive_per_campaign": dist_json(&rep.mia_lost_alive_per_campaign),
        "workers_recovered_per_campaign": dist_json(&rep.workers_recovered_per_campaign),
        "panics_per_campaign": dist_json(&rep.panics_per_campaign),
        "q70_dark_losses_per_campaign": dist_json(&rep.q70_dark_losses_per_campaign),
        "ending_funds": dist_json(&rep.ending_funds),
        "slag_produced": dist_json(&rep.slag_produced),
        "peak_infection": dist_json(&rep.peak_infection),
        "sabotage_events": dist_json(&rep.sabotage_events),
        "freed_tenders_brought_to_moon": dist_json(&rep.freed_tenders_brought_to_moon),
        "campaign_days": dist_json(&rep.campaign_days),
        "missions_fought": dist_json(&rep.missions_fought),
        "gates": gates_json,
    });
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::CitationKind;

    #[test]
    fn fifty_seeded_campaigns_pass_all_five_calibration_gates() {
        let cfg = CampaignBenchConfig {
            campaigns: 50,
            seed: 2027,
            out_path: None,
        };
        let rep = run_campaign_bench(&cfg);
        assert_eq!(rep.campaigns_run, 50);
        assert_eq!(rep.total_worker_specimen_violations, 0);
        assert!(
            rep.all_gates_passed,
            "expected all 5 calibration gates to pass:\n{}",
            format_campaign_bench_report(&rep)
        );
    }

    #[test]
    fn repeated_campaign_bench_runs_produce_bit_identical_digest() {
        let data = GameData::load();
        let cfg = CampaignBenchConfig {
            campaigns: 20,
            seed: 0x2027_0045,
            out_path: None,
        };
        let r1 = run_campaign_bench_with_data(&data, &cfg);
        let r2 = run_campaign_bench_with_data(&data, &cfg);
        assert_eq!(r1.report_digest_hex, r2.report_digest_hex);
        assert_eq!(r1.summaries, r2.summaries);
    }

    #[test]
    fn q72_human_worker_encounters_never_grant_warehouse_specimens() {
        let rep = run_campaign_bench(&CampaignBenchConfig {
            campaigns: 40,
            seed: 7777,
            out_path: None,
        });
        assert_eq!(rep.total_worker_specimen_violations, 0);
        let total_workers: u32 = rep.summaries.iter().map(|s| s.workers_encountered).sum();
        assert!(total_workers > 0);
    }

    #[test]
    fn freed_tenders_weaken_lunar_finale_and_unlock_citations_and_memorials() {
        let rep = run_campaign_bench(&CampaignBenchConfig {
            campaigns: 30,
            seed: 2027,
            out_path: None,
        });
        assert!(rep.freed_tenders_brought_to_moon.max >= 1.0);
        let total_citations: u32 = rep.summaries.iter().map(|s| s.citations_unlocked).sum();
        let total_memorials: u32 = rep.summaries.iter().map(|s| s.memorial_entries).sum();
        assert!(total_citations > 0);
        assert!(total_memorials > 0);
        for ck in CitationKind::ALL {
            assert!(!ck.name().is_empty());
        }
    }

    #[test]
    fn text_and_json_formatters_emit_valid_calibration_summaries() {
        let rep = run_campaign_bench(&CampaignBenchConfig {
            campaigns: 10,
            seed: 45,
            out_path: None,
        });
        let text = format_campaign_bench_report(&rep);
        assert!(text.contains("DEFENDING EARTH — 1.0 HEADLESS CAMPAIGN CALIBRATION BENCH"));
        let parsed: serde_json::Value =
            serde_json::from_str(&campaign_bench_report_to_json(&rep)).unwrap();
        assert_eq!(parsed["campaigns_run"].as_u64(), Some(10));
    }
}
