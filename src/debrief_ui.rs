//! Campaign seed input bar (`Screen::CampaignSelect`) and after-action `ROLL LOG`
//! modal viewer (`Screen::Debrief`), plus pure window-free parsing, filtering,
//! and formatting helpers.
use macroquad::prelude::*;
use crate::dice::Roll;
use crate::tactical::{Harm, Incident, IncidentKind};
use crate::ui::{
    AMBER, BG, Btn, CYAN, CYAN_DIM, DIM, GREEN, PANEL, PANEL_2, RED, TEXT, button, panel,
};
use crate::Game;

pub const FILTER_ALL: u8 = 0;
pub const FILTER_SHOTS_DAMAGE: u8 = 1;
pub const FILTER_MORALE_REACH: u8 = 2;
pub const FILTER_OTHER: u8 = 3;

pub const FILTER_LABELS: [&str; 4] = [
    "ALL",
    "SHOTS & DAMAGE",
    "MORALE & REACH",
    "OTHER",
];

const MAX_SEED_INPUT_CHARS: usize = 22;

/// Persistent UI state for the campaign seed input bar and debrief `ROLL LOG` modal.
#[derive(Clone, Debug, Default)]
pub struct DebriefUiState {
    pub pending_seed: Option<u64>,
    pub seed_input: String,
    pub seed_editing: bool,
    pub roll_log_open: bool,
    pub roll_log_scroll: usize,
    pub roll_log_filter: u8,
}

impl DebriefUiState {
    /// Prepares a fresh or CLI-pinned seed for `Screen::CampaignSelect` without mutating `Game.dbg_seed`.
    pub fn prepare_campaign_select(&mut self, cli_seed: Option<u64>, salt: u64) -> u64 {
        let seed = cli_seed.unwrap_or_else(|| fresh_clock_seed(salt));
        self.pending_seed = Some(seed);
        self.seed_input = seed.to_string();
        self.seed_editing = false;
        seed
    }

    /// Consumes any seed staged on `Screen::CampaignSelect` (including un-committed valid text in `seed_input`),
    /// otherwise falling back to `cli_seed` (`--seed`) or `fallback_clock()`.
    pub fn take_campaign_seed(&mut self, cli_seed: Option<u64>, fallback_clock: impl FnOnce() -> u64) -> u64 {
        if self.pending_seed.is_some() {
            if let Some(typed) = parse_seed_input(&self.seed_input) {
                self.pending_seed = None;
                return typed;
            }
        }
        if let Some(seed) = self.pending_seed.take() {
            return seed;
        }
        cli_seed.unwrap_or_else(fallback_clock)
    }

    pub fn on_new_campaign(&mut self, seed: u64) {
        self.pending_seed = None;
        self.seed_input = seed.to_string();
        self.seed_editing = false;
        self.roll_log_open = false;
        self.roll_log_scroll = 0;
        self.roll_log_filter = FILTER_ALL;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollOutcomeBadge {
    Pass,
    Fail,
    Value,
}

impl RollOutcomeBadge {
    pub const fn label(self) -> &'static str {
        match self {
            RollOutcomeBadge::Pass => "PASS",
            RollOutcomeBadge::Fail => "FAIL",
            RollOutcomeBadge::Value => "ROLL",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedRollRow {
    pub num_col: String,
    pub who_col: String,
    pub what_col: String,
    pub odds_col: String,
    pub value_col: String,
    pub badge: RollOutcomeBadge,
    pub summary: String,
}

/// Parses a decimal (`"42"`, `"1_000"`) or hexadecimal (`"0x5EED_2027"`, `"0Xff"`)
/// campaign seed string into a `u64`. Returns `None` on empty, non-numeric, or overflowing text.
pub fn parse_seed_input(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(hex_part) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        if hex_part.is_empty() {
            return None;
        }
        let mut cleaned = String::with_capacity(hex_part.len());
        for ch in hex_part.chars() {
            if ch == '_' {
                continue;
            }
            if !ch.is_ascii_hexdigit() {
                return None;
            }
            cleaned.push(ch);
        }
        if cleaned.is_empty() {
            return None;
        }
        u64::from_str_radix(&cleaned, 16).ok()
    } else {
        let mut cleaned = String::with_capacity(trimmed.len());
        for ch in trimmed.chars() {
            if ch == '_' {
                continue;
            }
            if !ch.is_ascii_digit() {
                return None;
            }
            cleaned.push(ch);
        }
        if cleaned.is_empty() {
            return None;
        }
        cleaned.parse::<u64>().ok()
    }
}

/// Classifies a `Roll.what` label into one of the three specific filter buckets:
/// `FILTER_SHOTS_DAMAGE` (`1`), `FILTER_MORALE_REACH` (`2`), or `FILTER_OTHER` (`3`).
pub fn roll_category(what: &str) -> u8 {
    let w = what.trim();
    // AI tactical choice checks ("alien fires", "alien moves closer", "alien throws grenade")
    // decide behaviour rather than resolving a shot or grenade roll, so keep them in OTHER.
    if w.starts_with("alien ") {
        return FILTER_OTHER;
    }
    if matches!(
        w,
        "shot"
            | "ground shot"
            | "melee"
            | "throw"
            | "throw scatter angle"
            | "stray angle"
            | "stray hits unit"
            | "stray hits scenery"
            | "damage"
            | "blast damage"
            | "blast stun"
            | "wound"
            | "wound size"
            | "craft shot"
            | "craft damage"
            | "contact shot"
            | "contact damage"
    ) || w.contains("shot")
        || w.contains("damage")
        || w.contains("stray")
        || w.contains("wound")
        || w.contains("melee")
        || w.contains("blast")
        || w.contains("throw")
    {
        return FILTER_SHOTS_DAMAGE;
    }
    if matches!(w, "panic hold" | "panic kind" | "reach attack")
        || w.contains("panic")
        || w.contains("morale")
        || w.contains("reach")
        || w.contains("fear")
        || w.contains("bond")
    {
        return FILTER_MORALE_REACH;
    }
    FILTER_OTHER
}

/// Filters `rolls` by tab index (`0 = ALL`, `1 = SHOTS & DAMAGE`, `2 = MORALE & REACH`, `3 = OTHER`),
/// preserving each roll's original 1-based `#` sequence number from the battle.
pub fn filter_rolls(rolls: &[Roll], filter: u8) -> Vec<(usize, &Roll)> {
    rolls
        .iter()
        .enumerate()
        .filter(|(_, r)| match filter {
            FILTER_SHOTS_DAMAGE | FILTER_MORALE_REACH | FILTER_OTHER => {
                roll_category(r.what) == filter
            }
            _ => true,
        })
        .map(|(i, r)| (i + 1, r))
        .collect()
}

/// Formats one logged `Roll` into fixed display columns and a plain-English single-line summary.
pub fn format_roll_row(index_1_based: usize, roll: &Roll) -> FormattedRollRow {
    let num_col = format!("#{}", index_1_based);
    let who_col = roll.who.clone();
    let what_col = roll.what.to_uppercase();
    let odds_col = match roll.odds {
        Some(o) => format!("{}%", o),
        None => "—".to_string(),
    };
    let value_col = if roll.who == "generator" {
        format!("0x{:08X}", roll.roll as u32)
    } else {
        format!("{}", roll.roll)
    };
    let badge = match roll.passed {
        Some(true) => RollOutcomeBadge::Pass,
        Some(false) => RollOutcomeBadge::Fail,
        None => RollOutcomeBadge::Value,
    };
    let summary = match (roll.odds, roll.passed) {
        (Some(o), Some(_)) => format!(
            "{} {} — {} ({}%, rolled {}) [{}]",
            num_col,
            who_col,
            what_col,
            o,
            value_col,
            badge.label()
        ),
        _ => format!("{} {} — {} = {} [{}]", num_col, who_col, what_col, value_col, badge.label()),
    };
    FormattedRollRow {
        num_col,
        who_col,
        what_col,
        odds_col,
        value_col,
        badge,
        summary,
    }
}

/// Formats one friendly-fire or stray-kill `Incident` in plain English for the debrief viewer.
pub fn format_incident_line(inc: &Incident) -> String {
    let harm = match inc.harm {
        Harm::Unhurt => "ARMOUR HELD",
        Harm::Hurt => "WOUNDED",
        Harm::Killed => "DOWN",
    };
    match inc.kind {
        IncidentKind::FriendlyFire => format!(
            "T{} FRIENDLY FIRE: {} hit {} ({})",
            inc.turn, inc.shooter_name, inc.victim_name, harm
        ),
        IncidentKind::StrayKill => format!(
            "T{} STRAY KILL: {} downed {}",
            inc.turn, inc.shooter_name, inc.victim_name
        ),
    }
}

fn fresh_clock_seed(salt: u64) -> u64 {
    let mut z = crate::clock_seed()
        .wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0xD1B5_4A32_D192_ED03);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Draws the `CAMPAIGN SEED` bar and `NEW SEED` button on `Screen::CampaignSelect`.
pub fn draw_seed_bar(g: &mut Game) {
    if g.debrief_ui.pending_seed.is_none() {
        let salt = g.frame ^ g.campaign_seed.rotate_left(13);
        let active = g.debrief_ui.prepare_campaign_select(g.dbg_seed, salt);
        g.campaign_seed = active;
    }

    let w = screen_width();
    let h = screen_height();
    let card_w = (w * 0.42).clamp(340.0, 500.0);
    let card_h = (h * 0.68).clamp(420.0, 560.0);
    let gap = 36.0;
    let card_y = 50.0 + 66.0;

    let bar_w = (card_w * 2.0 + gap).clamp(520.0, 780.0);
    let bar_h = 46.0;
    let bar_x = (w - bar_w) * 0.5;
    let bar_y = (card_y + card_h + 18.0).min(h - 100.0);
    let bar_r = Rect::new(bar_x, bar_y, bar_w, bar_h);

    let parsed = parse_seed_input(&g.debrief_ui.seed_input);
    let border_col = if g.debrief_ui.seed_editing {
        if parsed.is_some() { AMBER } else { RED }
    } else {
        CYAN_DIM
    };
    panel(bar_r, PANEL, border_col);

    g.ui.label(bar_r.x + 16.0, bar_r.y + 28.0, 11.5, AMBER, "CAMPAIGN SEED");

    let new_btn_w = 132.0;
    let new_btn_r = Rect::new(bar_r.x + bar_r.w - new_btn_w - 12.0, bar_r.y + 7.0, new_btn_w, 32.0);
    let input_x = bar_r.x + 150.0;
    let input_w = (new_btn_r.x - input_x - 14.0).max(180.0);
    let input_r = Rect::new(input_x, bar_r.y + 7.0, input_w, 32.0);

    let (mx, my) = mouse_position();
    let mp = vec2(mx, my);
    let hover_input = input_r.contains(mp);

    if button(&g.ui, new_btn_r, "NEW SEED", Btn::Normal, true) {
        let fresh = fresh_clock_seed(g.frame ^ g.campaign_seed.rotate_left(13));
        g.debrief_ui.pending_seed = Some(fresh);
        g.campaign_seed = fresh;
        g.debrief_ui.seed_input = fresh.to_string();
        g.debrief_ui.seed_editing = false;
    } else if is_mouse_button_released(MouseButton::Left) {
        if hover_input {
            if !g.debrief_ui.seed_editing {
                g.debrief_ui.seed_editing = true;
                // Drain any pending typed char from before focus.
                while get_char_pressed().is_some() {}
            }
        } else if g.debrief_ui.seed_editing {
            if let Some(valid) = parse_seed_input(&g.debrief_ui.seed_input) {
                g.debrief_ui.pending_seed = Some(valid);
                g.campaign_seed = valid;
            } else {
                let fallback = g.debrief_ui.pending_seed.or(g.dbg_seed).unwrap_or(g.campaign_seed);
                g.debrief_ui.pending_seed = Some(fallback);
                g.debrief_ui.seed_input = fallback.to_string();
            }
            g.debrief_ui.seed_editing = false;
        }
    }

    if g.debrief_ui.seed_editing {
        while let Some(ch) = get_char_pressed() {
            let ok = ch.is_ascii_hexdigit() || ch == 'x' || ch == 'X' || ch == '_';
            if ok && g.debrief_ui.seed_input.len() < MAX_SEED_INPUT_CHARS {
                g.debrief_ui.seed_input.push(ch);
            }
        }
        if is_key_pressed(KeyCode::Backspace) {
            g.debrief_ui.seed_input.pop();
        }
        if let Some(valid) = parse_seed_input(&g.debrief_ui.seed_input) {
            g.debrief_ui.pending_seed = Some(valid);
            g.campaign_seed = valid;
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            if let Some(valid) = parse_seed_input(&g.debrief_ui.seed_input) {
                g.debrief_ui.pending_seed = Some(valid);
                g.campaign_seed = valid;
            } else {
                let fallback = g.debrief_ui.pending_seed.or(g.dbg_seed).unwrap_or(g.campaign_seed);
                g.debrief_ui.pending_seed = Some(fallback);
                g.debrief_ui.seed_input = fallback.to_string();
            }
            g.debrief_ui.seed_editing = false;
        } else if is_key_pressed(KeyCode::Escape) {
            let fallback = g.debrief_ui.pending_seed.or(g.dbg_seed).unwrap_or(g.campaign_seed);
            g.debrief_ui.pending_seed = Some(fallback);
            g.debrief_ui.seed_input = fallback.to_string();
            g.debrief_ui.seed_editing = false;
        }
    }

    let parsed_now = parse_seed_input(&g.debrief_ui.seed_input);
    let box_fill = if g.debrief_ui.seed_editing {
        Color { r: 0.03, g: 0.08, b: 0.11, a: 0.98 }
    } else if hover_input {
        Color { r: 0.03, g: 0.06, b: 0.09, a: 0.95 }
    } else {
        BG
    };
    let box_edge = if g.debrief_ui.seed_editing {
        if parsed_now.is_some() { AMBER } else { RED }
    } else if hover_input {
        CYAN
    } else {
        CYAN_DIM
    };
    draw_rectangle(input_r.x, input_r.y, input_r.w, input_r.h, box_fill);
    draw_rectangle_lines(input_r.x, input_r.y, input_r.w, input_r.h, 1.0, box_edge);

    let cursor = if g.debrief_ui.seed_editing && ((g.elapsed * 2.5) as i32 % 2 == 0) {
        "|"
    } else {
        ""
    };
    let shown = format!("{}{}", g.debrief_ui.seed_input, cursor);
    let txt_col = if parsed_now.is_some() { TEXT } else { RED };
    g.ui.bold(
        input_r.x + 10.0,
        input_r.y + 21.0,
        13.0,
        txt_col,
        &g.ui.fit(13.0, &shown, input_r.w - 130.0, true),
    );

    let hint = if g.debrief_ui.seed_editing {
        if parsed_now.is_some() {
            "ENTER TO SET"
        } else {
            "INVALID SEED"
        }
    } else {
        "CLICK TO EDIT (DEC / 0xHEX)"
    };
    let hint_col = if g.debrief_ui.seed_editing && parsed_now.is_none() {
        RED
    } else {
        DIM
    };
    let hw = g.ui.width(9.0, hint);
    if input_r.w > hw + 140.0 {
        g.ui.text(input_r.x + input_r.w - hw - 10.0, input_r.y + 20.0, 9.0, hint_col, hint);
    }
}

/// Draws `CAMPAIGN SEED: <u64>`, the `ROLL LOG (<N>)` button on `Screen::Debrief`,
/// and the interactive scrollable `ROLL LOG` modal overlay when open.
pub fn draw_debrief_roll_log(g: &mut Game) {
    let w = screen_width();
    let h = screen_height();
    let debrief_r = Rect::new(w * 0.16, h * 0.13, w * 0.68, h * 0.72);

    let seed_str = format!("CAMPAIGN SEED: {}", g.campaign_seed);
    let sw = g.ui.bwidth(10.0, &seed_str);
    g.ui.bold(
        debrief_r.x + debrief_r.w - sw - 24.0,
        debrief_r.y + 28.0,
        10.0,
        CYAN,
        &seed_str,
    );

    let roll_count = g.last_roll_log.len();
    let btn_label = format!("ROLL LOG ({})", roll_count);
    let btn_r = Rect::new(debrief_r.x + debrief_r.w - 214.0, debrief_r.y + 40.0, 190.0, 34.0);
    if button(&g.ui, btn_r, &btn_label, Btn::Amber, !g.debrief_ui.roll_log_open) {
        g.debrief_ui.roll_log_open = true;
        g.debrief_ui.roll_log_scroll = 0;
    }

    if !g.last_incidents.is_empty() {
        let inc_tag = format!("INCIDENTS: {}", g.last_incidents.len());
        let iw = g.ui.bwidth(9.5, &inc_tag);
        g.ui.bold(btn_r.x - iw - 14.0, debrief_r.y + 61.0, 9.5, AMBER, &inc_tag);
    }

    if !g.debrief_ui.roll_log_open {
        return;
    }

    // Modal backdrop and frame
    draw_rectangle(0.0, 0.0, w, h, Color { a: 0.80, ..BLACK });
    let mr = Rect::new(w * 0.09, h * 0.07, w * 0.82, h * 0.86);
    panel(mr, PANEL, CYAN);

    g.ui.label(mr.x + 24.0, mr.y + 24.0, 9.5, DIM, "AFTER-ACTION DICE VERIFICATION");
    g.ui.bold(mr.x + 24.0, mr.y + 48.0, 22.0, CYAN, "ROLL LOG");
    g.ui.bold(
        mr.x + 164.0,
        mr.y + 47.0,
        12.0,
        AMBER,
        &format!("CAMPAIGN SEED: {}  (0x{:X})", g.campaign_seed, g.campaign_seed),
    );

    let close_r = Rect::new(mr.x + mr.w - 152.0, mr.y + 18.0, 128.0, 32.0);
    if button(&g.ui, close_r, "CLOSE [ESC]", Btn::Normal, true) || is_key_pressed(KeyCode::Escape) {
        g.debrief_ui.roll_log_open = false;
        return;
    }

    // Filter tabs: ALL, SHOTS & DAMAGE, MORALE & REACH, OTHER
    let counts = [
        g.last_roll_log.len(),
        filter_rolls(&g.last_roll_log, FILTER_SHOTS_DAMAGE).len(),
        filter_rolls(&g.last_roll_log, FILTER_MORALE_REACH).len(),
        filter_rolls(&g.last_roll_log, FILTER_OTHER).len(),
    ];
    let tab_y = mr.y + 62.0;
    let tab_gap = 10.0;
    let tab_w = ((mr.w - 48.0 - tab_gap * 3.0) / 4.0).max(110.0);
    for idx in 0..4u8 {
        let tx = mr.x + 24.0 + idx as f32 * (tab_w + tab_gap);
        let tr = Rect::new(tx, tab_y, tab_w, 30.0);
        let active = g.debrief_ui.roll_log_filter == idx;
        let label = format!("{} ({})", FILTER_LABELS[idx as usize], counts[idx as usize]);
        let kind = if active { Btn::Primary } else { Btn::Normal };
        if button(&g.ui, tr, &label, kind, true) && !active {
            g.debrief_ui.roll_log_filter = idx;
            g.debrief_ui.roll_log_scroll = 0;
        }
    }

    // INCIDENTS (<M>) summary strip
    let inc_y = tab_y + 38.0;
    let inc_h = if g.last_incidents.is_empty() { 30.0 } else { 52.0 };
    let inc_r = Rect::new(mr.x + 24.0, inc_y, mr.w - 48.0, inc_h);
    let inc_edge = if g.last_incidents.is_empty() { CYAN_DIM } else { AMBER };
    draw_rectangle(inc_r.x, inc_r.y, inc_r.w, inc_r.h, Color { a: 0.55, ..PANEL_2 });
    draw_rectangle_lines(inc_r.x, inc_r.y, inc_r.w, inc_r.h, 1.0, inc_edge);

    let inc_header = format!("INCIDENTS ({})", g.last_incidents.len());
    g.ui.bold(
        inc_r.x + 12.0,
        inc_r.y + 19.0,
        10.5,
        if g.last_incidents.is_empty() { DIM } else { AMBER },
        &inc_header,
    );
    if g.last_incidents.is_empty() {
        g.ui.text(
            inc_r.x + 130.0,
            inc_r.y + 19.0,
            10.0,
            DIM,
            "No friendly-fire hits or stray kills recorded in this battle.",
        );
    } else {
        let ff_count = g
            .last_incidents
            .iter()
            .filter(|i| i.kind == IncidentKind::FriendlyFire)
            .count();
        let sk_count = g
            .last_incidents
            .iter()
            .filter(|i| i.kind == IncidentKind::StrayKill)
            .count();
        g.ui.text(
            inc_r.x + 130.0,
            inc_r.y + 19.0,
            10.0,
            TEXT,
            &format!("Friendly fire: {}   Stray kills: {}", ff_count, sk_count),
        );
        let detail = g
            .last_incidents
            .iter()
            .take(3)
            .map(format_incident_line)
            .collect::<Vec<_>>()
            .join("   //   ");
        let extra = if g.last_incidents.len() > 3 {
            format!("{}   (+{} more)", detail, g.last_incidents.len() - 3)
        } else {
            detail
        };
        g.ui.text(
            inc_r.x + 12.0,
            inc_r.y + 39.0,
            9.5,
            AMBER,
            &g.ui.fit(9.5, &extra, inc_r.w - 24.0, false),
        );
    }

    // Roll table layout
    let table_top = inc_y + inc_h + 10.0;
    let footer_h = 32.0;
    let table_h = (mr.y + mr.h - footer_h - table_top - 6.0).max(120.0);
    let table_r = Rect::new(mr.x + 24.0, table_top, mr.w - 48.0, table_h);
    draw_rectangle(table_r.x, table_r.y, table_r.w, table_r.h, BG);
    draw_rectangle_lines(table_r.x, table_r.y, table_r.w, table_r.h, 1.0, CYAN_DIM);

    let header_h = 26.0;
    draw_rectangle(
        table_r.x,
        table_r.y,
        table_r.w,
        header_h,
        Color { a: 0.85, ..PANEL_2 },
    );
    draw_rectangle(
        table_r.x,
        table_r.y + header_h,
        table_r.w,
        1.0,
        Color { a: 0.5, ..CYAN_DIM },
    );

    let c_num = table_r.x + 12.0;
    let c_who = table_r.x + 84.0;
    let c_what = table_r.x + table_r.w * 0.34;
    let c_odds = table_r.x + table_r.w * 0.64;
    let c_val = table_r.x + table_r.w * 0.76;
    let c_out = table_r.x + table_r.w - 110.0;

    let hy = table_r.y + 17.0;
    g.ui.label(c_num, hy, 9.5, CYAN, "#");
    g.ui.label(c_who, hy, 9.5, CYAN, "WHO");
    g.ui.label(c_what, hy, 9.5, CYAN, "CHECK");
    g.ui.label(c_odds, hy, 9.5, CYAN, "ODDS");
    g.ui.label(c_val, hy, 9.5, CYAN, "VALUE");
    g.ui.label(c_out, hy, 9.5, CYAN, "OUTCOME");

    let row_h = 22.0;
    let visible_rows = ((table_r.h - header_h - 6.0) / row_h).floor().max(1.0) as usize;
    let filtered_rows: Vec<FormattedRollRow> = filter_rolls(&g.last_roll_log, g.debrief_ui.roll_log_filter)
        .into_iter()
        .map(|(idx1, r)| format_roll_row(idx1, r))
        .collect();
    let total_filtered = filtered_rows.len();
    let max_scroll = total_filtered.saturating_sub(visible_rows);

    // Scrolling: mouse wheel + keyboard Up/Down/PageUp/PageDown/Home/End
    let wheel_y = mouse_wheel().1;
    if wheel_y > 0.05 {
        let step = ((wheel_y.ceil() as usize).max(1)) * 3;
        g.debrief_ui.roll_log_scroll = g.debrief_ui.roll_log_scroll.saturating_sub(step);
    } else if wheel_y < -0.05 {
        let step = (((-wheel_y).ceil() as usize).max(1)) * 3;
        g.debrief_ui.roll_log_scroll = (g.debrief_ui.roll_log_scroll + step).min(max_scroll);
    }
    if is_key_pressed(KeyCode::Up) {
        g.debrief_ui.roll_log_scroll = g.debrief_ui.roll_log_scroll.saturating_sub(1);
    }
    if is_key_pressed(KeyCode::Down) {
        g.debrief_ui.roll_log_scroll = (g.debrief_ui.roll_log_scroll + 1).min(max_scroll);
    }
    if is_key_pressed(KeyCode::PageUp) {
        g.debrief_ui.roll_log_scroll = g.debrief_ui.roll_log_scroll.saturating_sub(visible_rows);
    }
    if is_key_pressed(KeyCode::PageDown) {
        g.debrief_ui.roll_log_scroll = (g.debrief_ui.roll_log_scroll + visible_rows).min(max_scroll);
    }
    if is_key_pressed(KeyCode::Home) {
        g.debrief_ui.roll_log_scroll = 0;
    }
    if is_key_pressed(KeyCode::End) {
        g.debrief_ui.roll_log_scroll = max_scroll;
    }
    if g.debrief_ui.roll_log_scroll > max_scroll {
        g.debrief_ui.roll_log_scroll = max_scroll;
    }

    if filtered_rows.is_empty() {
        g.ui.center(
            table_r.x + table_r.w * 0.5,
            table_r.y + table_r.h * 0.5,
            12.0,
            DIM,
            "NO LOGGED ROLLS IN THIS VIEW.",
        );
    } else {
        let who_max = (c_what - c_who - 12.0).max(60.0);
        let what_max = (c_odds - c_what - 12.0).max(60.0);
        for (vis_i, row) in filtered_rows
            .iter()
            .skip(g.debrief_ui.roll_log_scroll)
            .take(visible_rows)
            .enumerate()
        {
            let ry = table_r.y + header_h + 2.0 + vis_i as f32 * row_h;
            if vis_i % 2 == 1 {
                draw_rectangle(
                    table_r.x + 1.0,
                    ry,
                    table_r.w - 14.0,
                    row_h,
                    Color { a: 0.22, ..PANEL_2 },
                );
            }
            let ty = ry + 15.0;
            g.ui.text(c_num, ty, 10.0, DIM, &row.num_col);
            g.ui.text(c_who, ty, 10.5, TEXT, &g.ui.fit(10.5, &row.who_col, who_max, false));
            g.ui.bold(c_what, ty, 10.0, CYAN, &g.ui.fit(10.0, &row.what_col, what_max, true));
            g.ui.text(c_odds, ty, 10.5, AMBER, &row.odds_col);
            g.ui.bold(c_val, ty, 10.5, TEXT, &row.value_col);

            let (badge_col, badge_fill) = match row.badge {
                RollOutcomeBadge::Pass => (GREEN, Color { r: 0.05, g: 0.22, b: 0.12, a: 0.95 }),
                RollOutcomeBadge::Fail => (RED, Color { r: 0.24, g: 0.06, b: 0.06, a: 0.95 }),
                RollOutcomeBadge::Value => (DIM, Color { r: 0.06, g: 0.10, b: 0.13, a: 0.90 }),
            };
            let br = Rect::new(c_out, ry + 3.0, 74.0, row_h - 6.0);
            draw_rectangle(br.x, br.y, br.w, br.h, badge_fill);
            draw_rectangle_lines(br.x, br.y, br.w, br.h, 1.0, badge_col);
            g.ui.bcenter(br.x + br.w * 0.5, br.y + 12.0, 9.0, badge_col, row.badge.label());
        }

        // Scrollbar track and thumb
        if total_filtered > visible_rows {
            let track_x = table_r.x + table_r.w - 10.0;
            let track_y = table_r.y + header_h + 2.0;
            let track_h = table_r.h - header_h - 4.0;
            draw_rectangle(track_x, track_y, 6.0, track_h, Color { a: 0.4, ..PANEL_2 });
            let thumb_h = (track_h * (visible_rows as f32 / total_filtered as f32)).clamp(18.0, track_h);
            let frac = g.debrief_ui.roll_log_scroll as f32 / max_scroll.max(1) as f32;
            let thumb_y = track_y + (track_h - thumb_h) * frac;
            draw_rectangle(track_x, thumb_y, 6.0, thumb_h, CYAN);
        }
    }

    // Footer status line
    let fy = mr.y + mr.h - 12.0;
    let status = if total_filtered == 0 {
        format!("0 ROLLS SHOWN ({} TOTAL IN BATTLE)", roll_count)
    } else {
        let start = g.debrief_ui.roll_log_scroll + 1;
        let end = (g.debrief_ui.roll_log_scroll + visible_rows).min(total_filtered);
        format!(
            "SHOWING {}–{} OF {} ROLLS ({} TOTAL IN BATTLE)",
            start, end, total_filtered, roll_count
        )
    };
    g.ui.text(mr.x + 24.0, fy, 9.5, DIM, &status);
    let keys_help = "WHEEL / UP / DOWN / PGUP / PGDN TO SCROLL   •   ESC TO CLOSE";
    let kw = g.ui.width(9.5, keys_help);
    g.ui.text(mr.x + mr.w - kw - 24.0, fy, 9.5, DIM, keys_help);
}

/// Formats the settled `Q72` post-mission debrief worker summary line (`None` when zero workers were involved).
pub fn format_worker_debrief_banner(workers_stunned: u32, workers_killed: u32) -> Option<String> {
    if workers_stunned == 0 && workers_killed == 0 {
        return None;
    }
    Some(format!(
        "HUMAN WORKERS ENCOUNTERED: {workers_stunned} STUNNED / RECOVERED   •   {workers_killed} FALLEN   (NO SPECIMEN SALVAGE)"
    ))
}

/// Draws the `Q72` human worker tally banner inside `Game::draw_debrief` when workers were encountered.
pub fn draw_worker_debrief_banner(ui: &crate::ui::Ui, x: f32, y: f32, max_w: f32, workers_stunned: u32, workers_killed: u32) -> f32 {
    let Some(banner) = format_worker_debrief_banner(workers_stunned, workers_killed) else {
        return 0.0;
    };
    let r = Rect::new(x, y, max_w, 24.0);
    draw_rectangle(r.x, r.y, r.w, r.h, crate::design_tokens::INFO_SURFACE);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, crate::design_tokens::INFO_BORDER);
    ui.bold(r.x + 10.0, r.y + 16.0, 9.5, crate::design_tokens::INFO_INK, &ui.fit(9.5, &banner, r.w - 20.0, true));
    28.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_seed_input_accepts_decimal_hex_and_underscores() {
        assert_eq!(parse_seed_input("0"), Some(0));
        assert_eq!(parse_seed_input("42"), Some(42));
        assert_eq!(parse_seed_input("  1_000_000 "), Some(1_000_000));
        assert_eq!(parse_seed_input("18446744073709551615"), Some(u64::MAX));
        assert_eq!(parse_seed_input("0x0"), Some(0));
        assert_eq!(parse_seed_input("0x2a"), Some(42));
        assert_eq!(parse_seed_input("0X5EED_2027"), Some(0x5EED_2027));
        assert_eq!(parse_seed_input("  0xFFFF_FFFF_FFFF_FFFF  "), Some(u64::MAX));
    }

    #[test]
    fn parse_seed_input_rejects_empty_malformed_and_overflow() {
        assert_eq!(parse_seed_input(""), None);
        assert_eq!(parse_seed_input("   "), None);
        assert_eq!(parse_seed_input("_"), None);
        assert_eq!(parse_seed_input("0x"), None);
        assert_eq!(parse_seed_input("0X___"), None);
        assert_eq!(parse_seed_input("-7"), None);
        assert_eq!(parse_seed_input("42abc"), None);
        assert_eq!(parse_seed_input("0x5EED_G00D"), None);
        // u64::MAX + 1 in decimal and hex
        assert_eq!(parse_seed_input("18446744073709551616"), None);
        assert_eq!(parse_seed_input("0x1_0000_0000_0000_0000"), None);
    }

    #[test]
    fn filter_rolls_partitions_all_categories_and_preserves_original_numbers() {
        let rolls = vec![
            Roll { who: "generator".into(), what: "map", odds: None, roll: 0x1234_5678, passed: None },
            Roll { who: "Elena Rivera".into(), what: "shot", odds: Some(68), roll: 24, passed: Some(true) },
            Roll { who: "Elena Rivera".into(), what: "damage", odds: None, roll: 19, passed: None },
            Roll { who: "Elena Rivera".into(), what: "stray hits unit", odds: Some(50), roll: 73, passed: Some(false) },
            Roll { who: "Regent".into(), what: "reach attack", odds: None, roll: 44, passed: None },
            Roll { who: "Marcus Reed".into(), what: "panic hold", odds: Some(40), roll: 88, passed: Some(false) },
            Roll { who: "Marcus Reed".into(), what: "panic kind", odds: None, roll: 2, passed: None },
            Roll { who: "Lash".into(), what: "alien fires", odds: Some(78), roll: 31, passed: Some(true) },
            Roll { who: "Marcus Reed".into(), what: "throw", odds: Some(61), roll: 15, passed: Some(true) },
            Roll { who: "Marcus Reed".into(), what: "blast damage", odds: None, roll: 33, passed: None },
        ];

        let all = filter_rolls(&rolls, FILTER_ALL);
        let shots = filter_rolls(&rolls, FILTER_SHOTS_DAMAGE);
        let morale = filter_rolls(&rolls, FILTER_MORALE_REACH);
        let other = filter_rolls(&rolls, FILTER_OTHER);

        assert_eq!(all.len(), rolls.len());
        assert_eq!(shots.len() + morale.len() + other.len(), all.len());

        let shot_nums: Vec<usize> = shots.iter().map(|(n, _)| *n).collect();
        assert_eq!(shot_nums, vec![2, 3, 4, 9, 10]);

        let morale_nums: Vec<usize> = morale.iter().map(|(n, _)| *n).collect();
        assert_eq!(morale_nums, vec![5, 6, 7]);

        let other_nums: Vec<usize> = other.iter().map(|(n, _)| *n).collect();
        assert_eq!(other_nums, vec![1, 8]);
    }

    #[test]
    fn format_roll_row_and_incident_line_render_badges_and_values() {
        let pass_roll = Roll {
            who: "Claire Harper".into(),
            what: "shot",
            odds: Some(72),
            roll: 18,
            passed: Some(true),
        };
        let r1 = format_roll_row(4, &pass_roll);
        assert_eq!(r1.num_col, "#4");
        assert_eq!(r1.who_col, "Claire Harper");
        assert_eq!(r1.what_col, "SHOT");
        assert_eq!(r1.odds_col, "72%");
        assert_eq!(r1.value_col, "18");
        assert_eq!(r1.badge, RollOutcomeBadge::Pass);
        assert!(r1.summary.contains("#4 Claire Harper"));
        assert!(r1.summary.contains("[PASS]"));

        let fail_roll = Roll {
            who: "Nikolai Volkov".into(),
            what: "panic hold",
            odds: Some(36),
            roll: 81,
            passed: Some(false),
        };
        let r2 = format_roll_row(9, &fail_roll);
        assert_eq!(r2.badge, RollOutcomeBadge::Fail);
        assert_eq!(r2.odds_col, "36%");
        assert!(r2.summary.contains("[FAIL]"));

        let gen_roll = Roll {
            who: "generator".into(),
            what: "weather",
            odds: None,
            roll: 0x0ABC_DEF0,
            passed: None,
        };
        let r3 = format_roll_row(2, &gen_roll);
        assert_eq!(r3.odds_col, "—");
        assert_eq!(r3.value_col, "0x0ABCDEF0");
        assert_eq!(r3.badge, RollOutcomeBadge::Value);

        let inc = Incident {
            kind: IncidentKind::FriendlyFire,
            turn: 3,
            shooter: 0,
            victim: 1,
            shooter_name: "Claire Harper".into(),
            victim_name: "Nikolai Volkov".into(),
            shooter_soldier: Some(0),
            victim_soldier: Some(1),
            harm: Harm::Hurt,
        };
        let line = format_incident_line(&inc);
        assert_eq!(line, "T3 FRIENDLY FIRE: Claire Harper hit Nikolai Volkov (WOUNDED)");
    }

    #[test]
    fn seed_lifecycle_keeps_cli_seed_clean_and_rolls_fresh_seeds_across_campaigns() {
        let mut ui = DebriefUiState::default();
        let cli_seed: Option<u64> = None;

        // Campaign 1: enter CampaignSelect without `--seed`, type a custom hex seed, and launch.
        let s1 = ui.prepare_campaign_select(cli_seed, 101);
        assert_eq!(ui.pending_seed, Some(s1));
        ui.seed_editing = true;
        ui.seed_input = "0x5EED_CAFE".to_string();
        let chosen1 = ui.take_campaign_seed(cli_seed, || 999_999);
        assert_eq!(chosen1, 0x5EED_CAFE);
        ui.on_new_campaign(chosen1);
        assert!(ui.pending_seed.is_none());
        assert!(!ui.seed_editing);

        // Campaign 2: direct `new_campaign` without `--seed` must NOT reuse `0x5EED_CAFE`.
        let direct2 = ui.take_campaign_seed(cli_seed, || 777_777);
        assert_eq!(direct2, 777_777);
        ui.on_new_campaign(direct2);

        // Campaign 3: re-entering CampaignSelect without `--seed` rolls a fresh clock seed, not `0x5EED_CAFE`.
        let s3 = ui.prepare_campaign_select(cli_seed, 202);
        assert_ne!(s3, 0x5EED_CAFE);
        let chosen3 = ui.take_campaign_seed(cli_seed, || 0);
        assert_eq!(chosen3, s3);

        // When `--seed 4242` IS passed on CLI, prepare_campaign_select defaults to `4242`.
        let s_cli = ui.prepare_campaign_select(Some(4242), 303);
        assert_eq!(s_cli, 4242);
        assert_eq!(ui.take_campaign_seed(Some(4242), || 0), 4242);
    }

    #[test]
    fn worker_debrief_banner_formats_only_when_workers_present() {
        assert_eq!(format_worker_debrief_banner(0, 0), None);
        let b = format_worker_debrief_banner(2, 1).expect("banner");
        assert!(b.contains("2 STUNNED"));
        assert!(b.contains("1 FALLEN"));
        assert!(b.contains("NO SPECIMEN SALVAGE"));
    }
}
