//! Shared design system — dark theme tokens, WCAG 2.1 contrast helpers,
//! viewport scaling, keyboard/controller focus rings, and save-relay modals.
//! Target viewports: SteamOS Game Mode `1280x800` (16:10), `1920x1080` (16:9), `3840x2160` (4K).

use macroquad::prelude::{
    Color, KeyCode, Rect, draw_rectangle, draw_rectangle_lines, is_key_down, is_key_pressed,
    screen_height, screen_width,
};

pub const SURFACE: Color = Color::from_rgba(0x11, 0x15, 0x1b, 0xff);
pub const SURFACE_RAISED: Color = Color::from_rgba(0x1b, 0x21, 0x2a, 0xff);
pub const SURFACE_SUNKEN: Color = Color::from_rgba(0x0b, 0x0e, 0x12, 0xff);
pub const SURFACE_FOCUS: Color = Color::from_rgba(0x2a, 0x35, 0x44, 0xff);

pub const BORDER: Color = Color::from_rgba(0x81, 0x8e, 0xa3, 0xff);
pub const BORDER_SUBTLE: Color = Color::from_rgba(0x2c, 0x36, 0x44, 0xff);

pub const INK: Color = Color::from_rgba(0xf4, 0xf6, 0xf9, 0xff);
pub const INK_MUTED: Color = Color::from_rgba(0xb6, 0xc0, 0xce, 0xff);

pub const ACCENT: Color = Color::from_rgba(0x7c, 0xc0, 0xff, 0xff);
pub const ON_ACCENT: Color = Color::from_rgba(0x08, 0x13, 0x1f, 0xff);

pub const FOCUS_RING: Color = Color::from_rgba(0xff, 0xd8, 0x4d, 0xff);

pub const DANGER: Color = Color::from_rgba(0xff, 0x8f, 0x86, 0xff);
pub const ON_DANGER: Color = Color::from_rgba(0x2b, 0x08, 0x05, 0xff);
pub const DANGER_SURFACE: Color = Color::from_rgba(0x3b, 0x15, 0x14, 0xff);
pub const DANGER_INK: Color = Color::from_rgba(0xff, 0xd6, 0xd2, 0xff);
pub const DANGER_BORDER: Color = Color::from_rgba(0xff, 0x8f, 0x86, 0xff);

pub const WARNING_SURFACE: Color = Color::from_rgba(0x3a, 0x2b, 0x06, 0xff);
pub const WARNING_INK: Color = Color::from_rgba(0xff, 0xe2, 0x9a, 0xff);
pub const WARNING_BORDER: Color = Color::from_rgba(0xe0, 0xa8, 0x2e, 0xff);

pub const SUCCESS_SURFACE: Color = Color::from_rgba(0x0f, 0x33, 0x22, 0xff);
pub const SUCCESS_INK: Color = Color::from_rgba(0xa6, 0xef, 0xc9, 0xff);
pub const SUCCESS_BORDER: Color = Color::from_rgba(0x4f, 0xc5, 0x8a, 0xff);

pub const INFO_SURFACE: Color = Color::from_rgba(0x12, 0x30, 0x4d, 0xff);
pub const INFO_INK: Color = Color::from_rgba(0xbf, 0xe1, 0xff, 0xff);
pub const INFO_BORDER: Color = Color::from_rgba(0x7c, 0xc0, 0xff, 0xff);

pub const SCRIM: Color = Color::from_rgba(0x00, 0x00, 0x00, 0xb3);

pub const FONT_TITLE: f32 = 40.0;
pub const FONT_HEADING: f32 = 30.0;
pub const FONT_BODY_LG: f32 = 24.0;
pub const FONT_BODY: f32 = 22.0;
pub const FONT_LABEL: f32 = 22.0;
pub const FONT_META: f32 = 20.0;

pub const SPACE_4: f32 = 4.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_32: f32 = 32.0;
pub const SPACE_48: f32 = 48.0;

pub const MIN_CONTROL_GAP: f32 = SPACE_12;
pub const FOCUS_RING_OFFSET: f32 = 3.0;
pub const FOCUS_RING_STROKE: f32 = 2.5;

fn linearize_channel(c: f32) -> f64 {
    let v = (c as f64).clamp(0.0, 1.0);
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(c: Color) -> f64 {
    0.2126 * linearize_channel(c.r)
        + 0.7152 * linearize_channel(c.g)
        + 0.0722 * linearize_channel(c.b)
}

pub fn contrast_ratio(a: Color, b: Color) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn ui_scale_for_viewport(screen_w: f32, screen_h: f32) -> f32 {
    if screen_w <= 0.0 || screen_h <= 0.0 {
        return 1.0;
    }
    (screen_w / 1280.0).min(screen_h / 800.0).clamp(0.85, 2.5)
}

pub fn format_time_12h(hour_24: u8, minute: u8) -> String {
    let h = hour_24 % 24;
    let m = minute.min(59);
    let (h12, suffix) = match h {
        0 => (12, "am"),
        1..=11 => (h, "am"),
        12 => (12, "pm"),
        _ => (h - 12, "pm"),
    };
    format!("{h12}:{m:02}{suffix}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusKeyAction {
    None,
    Activate,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusGroup {
    pub count: usize,
    pub index: usize,
}

impl FocusGroup {
    pub fn new_safe_default(count: usize) -> Self {
        Self { count, index: 0 }
    }

    pub fn move_prev(&mut self) {
        if self.count == 0 {
            self.index = 0;
            return;
        }
        self.index = if self.index == 0 {
            self.count - 1
        } else {
            self.index - 1
        };
    }

    pub fn move_next(&mut self) {
        if self.count == 0 {
            self.index = 0;
            return;
        }
        self.index = (self.index + 1) % self.count;
    }

    pub fn poll_macroquad_keys(&mut self) -> FocusKeyAction {
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if is_key_pressed(KeyCode::Escape) {
            return FocusKeyAction::Cancel;
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
            return FocusKeyAction::Activate;
        }
        if (is_key_pressed(KeyCode::Tab) && shift)
            || is_key_pressed(KeyCode::Left)
            || is_key_pressed(KeyCode::Up)
        {
            self.move_prev();
        } else if is_key_pressed(KeyCode::Tab)
            || is_key_pressed(KeyCode::Right)
            || is_key_pressed(KeyCode::Down)
        {
            self.move_next();
        }
        FocusKeyAction::None
    }
}

pub fn focus_ring_rect(control: Rect) -> Rect {
    Rect::new(
        control.x - FOCUS_RING_OFFSET,
        control.y - FOCUS_RING_OFFSET,
        control.w + FOCUS_RING_OFFSET * 2.0,
        control.h + FOCUS_RING_OFFSET * 2.0,
    )
}

pub fn rings_never_touch(controls: &[Rect]) -> bool {
    let pad = FOCUS_RING_OFFSET + FOCUS_RING_STROKE;
    for i in 0..controls.len() {
        let a = Rect::new(
            controls[i].x - pad,
            controls[i].y - pad,
            controls[i].w + pad * 2.0,
            controls[i].h + pad * 2.0,
        );
        for b_ctrl in &controls[(i + 1)..] {
            let b = Rect::new(
                b_ctrl.x - pad,
                b_ctrl.y - pad,
                b_ctrl.w + pad * 2.0,
                b_ctrl.h + pad * 2.0,
            );
            let overlaps_or_touches = a.x <= b.x + b.w
                && a.x + a.w >= b.x
                && a.y <= b.y + b.h
                && a.y + a.h >= b.y;
            if overlaps_or_touches {
                return false;
            }
        }
    }
    true
}

#[derive(Debug, Clone)]
pub struct OpenElsewhereModalSpec {
    pub device_name: String,
    pub since_12h: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenElsewhereChoice {
    Wait,
    PlayAnyway,
}

#[derive(Debug, Clone)]
pub struct ModalLayout {
    pub panel: Rect,
    pub title_pos: (f32, f32),
    pub body_pos: (f32, f32),
    pub buttons: [Rect; 2],
    pub labels: [&'static str; 2],
    pub scale: f32,
}

pub fn layout_open_elsewhere_modal(screen_w: f32, screen_h: f32) -> ModalLayout {
    let s = ui_scale_for_viewport(screen_w, screen_h);
    let margin = SPACE_24 * s;
    let panel_w = (760.0 * s).min((screen_w - margin * 2.0).max(320.0));
    let panel_h = (320.0 * s).min((screen_h - margin * 2.0).max(200.0));
    let px = (screen_w - panel_w) * 0.5;
    let py = (screen_h - panel_h) * 0.5;
    let pad = SPACE_32 * s;
    let gap = SPACE_16 * s;
    let btn_h = SPACE_48 * s;
    let btn_w = (panel_w - pad * 2.0 - gap) * 0.5;
    let by = py + panel_h - pad - btn_h;

    ModalLayout {
        panel: Rect::new(px, py, panel_w, panel_h),
        title_pos: (px + pad, py + pad + FONT_HEADING * s),
        body_pos: (px + pad, py + pad + (FONT_HEADING + SPACE_24 + FONT_BODY) * s),
        buttons: [
            Rect::new(px + pad, by, btn_w, btn_h),
            Rect::new(px + pad + btn_w + gap, by, btn_w, btn_h),
        ],
        labels: ["Wait", "Play anyway"],
        scale: s,
    }
}

pub fn draw_open_elsewhere_modal(
    ui: &crate::ui::Ui,
    spec: &OpenElsewhereModalSpec,
    focus: &mut FocusGroup,
) -> Option<OpenElsewhereChoice> {
    let sw = screen_width();
    let sh = screen_height();
    let layout = layout_open_elsewhere_modal(sw, sh);
    let s = layout.scale;

    draw_rectangle(0.0, 0.0, sw, sh, SCRIM);
    draw_rectangle(layout.panel.x, layout.panel.y, layout.panel.w, layout.panel.h, SURFACE_RAISED);
    draw_rectangle_lines(layout.panel.x, layout.panel.y, layout.panel.w, layout.panel.h, 2.0, BORDER);

    ui.bold(layout.title_pos.0, layout.title_pos.1, FONT_HEADING * s, INK, "Save open elsewhere");
    let body = format!(
        "This save is currently open on {} since {}.",
        spec.device_name, spec.since_12h
    );
    ui.text(layout.body_pos.0, layout.body_pos.1, FONT_BODY * s, INK_MUTED, &body);

    let key_action = focus.poll_macroquad_keys();
    if key_action == FocusKeyAction::Cancel {
        return Some(OpenElsewhereChoice::Wait);
    }

    let activate_0 = key_action == FocusKeyAction::Activate && focus.index == 0;
    let activate_1 = key_action == FocusKeyAction::Activate && focus.index == 1;

    if crate::ui::button_focused(
        ui,
        layout.buttons[0],
        layout.labels[0],
        crate::ui::Btn::Primary,
        true,
        focus.index == 0,
        activate_0,
    ) {
        return Some(OpenElsewhereChoice::Wait);
    }
    if crate::ui::button_focused(
        ui,
        layout.buttons[1],
        layout.labels[1],
        crate::ui::Btn::Danger,
        true,
        focus.index == 1,
        activate_1,
    ) {
        return Some(OpenElsewhereChoice::PlayAnyway);
    }

    None
}

#[derive(Debug, Clone)]
pub struct SaveCardSummary {
    pub heading: &'static str,
    pub device_name: String,
    pub updated_12h: String,
    pub detail_line: String,
}

#[derive(Debug, Clone)]
pub struct ConflictTwoCardModalSpec {
    pub server: SaveCardSummary,
    pub local: SaveCardSummary,
    pub backup_notice: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictModalChoice {
    Cancel,
    KeepServer,
    KeepLocal,
}

#[derive(Debug, Clone)]
pub struct ConflictModalLayout {
    pub panel: Rect,
    pub title_pos: (f32, f32),
    pub server_card: Rect,
    pub local_card: Rect,
    pub notice_rect: Rect,
    pub buttons: [Rect; 3],
    pub labels: [&'static str; 3],
    pub scale: f32,
}

pub fn layout_conflict_two_card_modal(screen_w: f32, screen_h: f32) -> ConflictModalLayout {
    let s = ui_scale_for_viewport(screen_w, screen_h);
    let margin = SPACE_24 * s;
    let panel_w = (1080.0 * s).min((screen_w - margin * 2.0).max(640.0));
    let panel_h = (560.0 * s).min((screen_h - margin * 2.0).max(400.0));
    let px = (screen_w - panel_w) * 0.5;
    let py = (screen_h - panel_h) * 0.5;
    let pad = SPACE_32 * s;
    let card_gap = SPACE_24 * s;
    let card_y = py + pad + 56.0 * s;
    let card_h = 260.0 * s;
    let card_w = (panel_w - pad * 2.0 - card_gap) * 0.5;

    let notice_y = card_y + card_h + SPACE_16 * s;
    let notice_h = 64.0 * s;

    let btn_gap = SPACE_16 * s;
    let btn_h = SPACE_48 * s;
    let btn_w = (panel_w - pad * 2.0 - btn_gap * 2.0) / 3.0;
    let by = py + panel_h - pad - btn_h;

    ConflictModalLayout {
        panel: Rect::new(px, py, panel_w, panel_h),
        title_pos: (px + pad, py + pad + FONT_HEADING * s),
        server_card: Rect::new(px + pad, card_y, card_w, card_h),
        local_card: Rect::new(px + pad + card_w + card_gap, card_y, card_w, card_h),
        notice_rect: Rect::new(px + pad, notice_y, panel_w - pad * 2.0, notice_h),
        buttons: [
            Rect::new(px + pad, by, btn_w, btn_h),
            Rect::new(px + pad + btn_w + btn_gap, by, btn_w, btn_h),
            Rect::new(px + pad + (btn_w + btn_gap) * 2.0, by, btn_w, btn_h),
        ],
        labels: ["Cancel", "Keep server", "Keep local"],
        scale: s,
    }
}

fn draw_save_card(ui: &crate::ui::Ui, r: Rect, card: &SaveCardSummary, s: f32) {
    draw_rectangle(r.x, r.y, r.w, r.h, SURFACE);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, BORDER);

    let pad = SPACE_16 * s;
    let x = r.x + pad;
    let mut y = r.y + pad + FONT_BODY_LG * s;
    ui.bold(x, y, FONT_BODY_LG * s, INK, card.heading);

    y += (SPACE_16 + FONT_BODY) * s;
    ui.text(x, y, FONT_BODY * s, INK_MUTED, &format!("Device: {}", card.device_name));

    y += (SPACE_12 + FONT_BODY) * s;
    ui.text(x, y, FONT_BODY * s, INK_MUTED, &format!("Updated: {}", card.updated_12h));

    y += (SPACE_16 + FONT_META) * s;
    ui.text(x, y, FONT_META * s, INK, &card.detail_line);
}

pub fn draw_conflict_two_card_modal(
    ui: &crate::ui::Ui,
    spec: &ConflictTwoCardModalSpec,
    focus: &mut FocusGroup,
) -> Option<ConflictModalChoice> {
    let sw = screen_width();
    let sh = screen_height();
    let layout = layout_conflict_two_card_modal(sw, sh);
    let s = layout.scale;

    draw_rectangle(0.0, 0.0, sw, sh, SCRIM);
    draw_rectangle(layout.panel.x, layout.panel.y, layout.panel.w, layout.panel.h, SURFACE_RAISED);
    draw_rectangle_lines(layout.panel.x, layout.panel.y, layout.panel.w, layout.panel.h, 2.0, BORDER);

    ui.bold(layout.title_pos.0, layout.title_pos.1, FONT_HEADING * s, INK, "Choose which save to keep");

    draw_save_card(ui, layout.server_card, &spec.server, s);
    draw_save_card(ui, layout.local_card, &spec.local, s);

    let nr = layout.notice_rect;
    draw_rectangle(nr.x, nr.y, nr.w, nr.h, INFO_SURFACE);
    draw_rectangle_lines(nr.x, nr.y, nr.w, nr.h, 1.5, INFO_BORDER);
    let notice_text = if spec.backup_notice.is_empty() {
        "A local backup copy is saved automatically before replacing anything."
    } else {
        spec.backup_notice.as_str()
    };
    ui.text(
        nr.x + SPACE_16 * s,
        nr.y + nr.h * 0.5 + (FONT_META * s) * 0.3,
        FONT_META * s,
        INFO_INK,
        notice_text,
    );

    let key_action = focus.poll_macroquad_keys();
    if key_action == FocusKeyAction::Cancel {
        return Some(ConflictModalChoice::Cancel);
    }

    let activate_0 = key_action == FocusKeyAction::Activate && focus.index == 0;
    let activate_1 = key_action == FocusKeyAction::Activate && focus.index == 1;
    let activate_2 = key_action == FocusKeyAction::Activate && focus.index == 2;

    if crate::ui::button_focused(
        ui,
        layout.buttons[0],
        layout.labels[0],
        crate::ui::Btn::Normal,
        true,
        focus.index == 0,
        activate_0,
    ) {
        return Some(ConflictModalChoice::Cancel);
    }
    if crate::ui::button_focused(
        ui,
        layout.buttons[1],
        layout.labels[1],
        crate::ui::Btn::Primary,
        true,
        focus.index == 1,
        activate_1,
    ) {
        return Some(ConflictModalChoice::KeepServer);
    }
    if crate::ui::button_focused(
        ui,
        layout.buttons[2],
        layout.labels[2],
        crate::ui::Btn::Normal,
        true,
        focus.index == 2,
        activate_2,
    ) {
        return Some(ConflictModalChoice::KeepLocal);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_inside(inner: Rect, outer: Rect, ctx: &str) {
        assert!(
            inner.x >= outer.x
                && inner.y >= outer.y
                && inner.x + inner.w <= outer.x + outer.w
                && inner.y + inner.h <= outer.y + outer.h,
            "{ctx}: inner {inner:?} exceeds outer {outer:?}"
        );
    }

    #[test]
    fn wcag_contrast_ratios_meet_design_system_floors() {
        assert!(contrast_ratio(INK, SURFACE) >= 16.0);
        assert!(contrast_ratio(INK_MUTED, SURFACE) >= 9.5);
        assert!(contrast_ratio(BORDER, SURFACE) >= 3.0);
        assert!(contrast_ratio(BORDER, SURFACE_RAISED) >= 3.0);
        assert!(contrast_ratio(FOCUS_RING, SURFACE) >= 10.0);
        assert!(contrast_ratio(ACCENT, ON_ACCENT) >= 9.0);
        assert!(contrast_ratio(DANGER, ON_DANGER) >= 7.0);
        assert!(contrast_ratio(DANGER_INK, DANGER_SURFACE) >= 7.0);
        assert!(contrast_ratio(WARNING_INK, WARNING_SURFACE) >= 7.0);
        assert!(contrast_ratio(SUCCESS_INK, SUCCESS_SURFACE) >= 7.0);
        assert!(contrast_ratio(INFO_INK, INFO_SURFACE) >= 7.0);
    }

    #[test]
    fn format_time_12h_produces_plain_human_times() {
        assert_eq!(format_time_12h(19, 12), "7:12pm");
        assert_eq!(format_time_12h(0, 5), "12:05am");
        assert_eq!(format_time_12h(12, 30), "12:30pm");
        assert_eq!(format_time_12h(9, 0), "9:00am");
    }

    #[test]
    fn focus_group_defaults_to_safe_zero_and_wraps_cleanly() {
        let mut fg = FocusGroup::new_safe_default(3);
        assert_eq!(fg.index, 0);
        fg.move_prev();
        assert_eq!(fg.index, 2);
        fg.move_next();
        assert_eq!(fg.index, 0);
    }

    #[test]
    fn modals_fit_steam_deck_1080p_and_4k_without_touching_focus_rings() {
        for (w, h) in [
            (1280.0_f32, 800.0_f32),
            (1920.0_f32, 1080.0_f32),
            (3840.0_f32, 2160.0_f32),
        ] {
            let screen = Rect::new(0.0, 0.0, w, h);
            let oe = layout_open_elsewhere_modal(w, h);
            assert_inside(oe.panel, screen, "open_elsewhere.panel");
            assert!(rings_never_touch(&oe.buttons));
            assert_eq!(oe.labels[0], "Wait");

            let cm = layout_conflict_two_card_modal(w, h);
            assert_inside(cm.panel, screen, "conflict.panel");
            assert!(rings_never_touch(&cm.buttons));
            assert_eq!(cm.labels[0], "Cancel");
        }
    }
}
