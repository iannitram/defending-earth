use macroquad::prelude::*;
use crate::data::{Look, Gender, PortraitWear, RibbonKind};

pub const BG: Color = Color { r: 0.020, g: 0.030, b: 0.045, a: 1.0 };
pub const PANEL: Color = Color { r: 0.035, g: 0.060, b: 0.080, a: 0.97 };
pub const PANEL_2: Color = Color { r: 0.055, g: 0.095, b: 0.120, a: 0.96 };
pub const CYAN: Color = Color { r: 0.38, g: 0.86, b: 0.96, a: 1.0 };
pub const CYAN_DIM: Color = Color { r: 0.20, g: 0.46, b: 0.54, a: 1.0 };
pub const AMBER: Color = Color { r: 1.00, g: 0.68, b: 0.30, a: 1.0 };
pub const GREEN: Color = Color { r: 0.44, g: 0.95, b: 0.60, a: 1.0 };
pub const RED: Color = Color { r: 1.00, g: 0.36, b: 0.34, a: 1.0 };
pub const TEXT: Color = Color { r: 0.88, g: 0.94, b: 0.97, a: 1.0 };
pub const DIM: Color = Color { r: 0.56, g: 0.68, b: 0.73, a: 1.0 };
pub const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };

pub const MAX_NAME_LEN: usize = 22;
pub const MAX_NICKNAME_LEN: usize = 16;
pub const MAX_BIO_LEN: usize = 60;

/// Settled tenth-session dull-metal colour `#7d776c` (`source_assets/ribbons/ribbons.json`).
pub const RIBBON_METAL: Color = Color { r: 0.490, g: 0.467, b: 0.424, a: 1.0 };
/// Settled tenth-session ribbon board backing `#23272a`.
pub const RIBBON_BOARD_BG: Color = Color { r: 0.137, g: 0.153, b: 0.165, a: 1.0 };

pub struct Ui { pub font: Font, pub bold: Font }

impl Ui {
    pub fn load() -> Self {
        let font = load_ttf_font_from_bytes(include_bytes!("../assets/ui.ttf")).unwrap_or_default();
        let bold = load_ttf_font_from_bytes(include_bytes!("../assets/ui_bold.ttf")).unwrap_or_default();
        Self { font, bold }
    }
    pub fn text(&self, x: f32, y: f32, size: f32, color: Color, s: &str) {
        draw_text_ex(s, x, y, TextParams { font: Some(&self.font), font_size: 32, font_scale: size / 32.0, color, ..Default::default() });
    }
    pub fn bold(&self, x: f32, y: f32, size: f32, color: Color, s: &str) {
        draw_text_ex(s, x, y, TextParams { font: Some(&self.bold), font_size: 32, font_scale: size / 32.0, color, ..Default::default() });
    }
    pub fn width(&self, size: f32, s: &str) -> f32 {
        measure_text(s, Some(&self.font), 32, size / 32.0).width
    }
    pub fn bwidth(&self, size: f32, s: &str) -> f32 {
        measure_text(s, Some(&self.bold), 32, size / 32.0).width
    }
    pub fn center(&self, x: f32, y: f32, size: f32, color: Color, s: &str) {
        let w = self.width(size, s);
        self.text(x - w * 0.5, y, size, color, s);
    }
    pub fn bcenter(&self, x: f32, y: f32, size: f32, color: Color, s: &str) {
        let w = self.bwidth(size, s);
        self.bold(x - w * 0.5, y, size, color, s);
    }
    pub fn label(&self, x: f32, y: f32, size: f32, color: Color, s: &str) {
        let up = s.to_uppercase();
        self.bold(x, y, size, color, &up);
    }
    /// Shrink or clip a single line so it never spills into the next column.
    pub fn fit(&self, size: f32, s: &str, max_w: f32, bold: bool) -> String {
        let measure = |t: &str| if bold { self.bwidth(size, t) } else { self.width(size, t) };
        if measure(s) <= max_w { return s.to_string(); }
        let mut out = String::new();
        for ch in s.chars() {
            let test = format!("{}{}", out, ch);
            if measure(&test) > max_w - measure("...") { break; }
            out.push(ch);
        }
        out.push_str("...");
        out
    }
}

pub fn panel(r: Rect, fill: Color, edge: Color) {
    draw_rectangle(r.x, r.y, r.w, r.h, fill);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, edge);
    // cut corners: small dark triangles and neon ticks
    let c = 7.0;
    draw_triangle(vec2(r.x, r.y), vec2(r.x + c, r.y), vec2(r.x, r.y + c), BG);
    draw_triangle(vec2(r.x + r.w, r.y), vec2(r.x + r.w - c, r.y), vec2(r.x + r.w, r.y + c), BG);
    draw_triangle(vec2(r.x, r.y + r.h), vec2(r.x + c, r.y + r.h), vec2(r.x, r.y + r.h - c), BG);
    draw_triangle(vec2(r.x + r.w, r.y + r.h), vec2(r.x + r.w - c, r.y + r.h), vec2(r.x + r.w, r.y + r.h - c), BG);
    draw_line(r.x + c, r.y, r.x + c + 18.0, r.y, 2.0, CYAN);
    draw_line(r.x, r.y + c, r.x, r.y + c + 14.0, 2.0, CYAN);
}

pub fn hline(x: f32, y: f32, w: f32, color: Color) {
    draw_rectangle(x, y, w, 1.0, color);
}

pub fn bar(r: Rect, value: f32, max: f32, color: Color, bg: Color) {
    let p = if max > 0.0 { (value / max).clamp(0.0, 1.0) } else { 0.0 };
    draw_rectangle(r.x, r.y, r.w, r.h, bg);
    draw_rectangle(r.x, r.y, r.w * p, r.h, color);
    draw_rectangle(r.x, r.y, r.w, 1.0, Color { a: 0.25, ..WHITE });
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, Color { a: 0.35, ..color });
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn { Primary, Normal, Danger, Ghost, Amber }

pub fn button(ui: &Ui, r: Rect, label: &str, kind: Btn, enabled: bool) -> bool {
    let m = mouse_position();
    let hover = r.contains(vec2(m.0, m.1)) && enabled;
    let (fill, edge, txt) = match kind {
        Btn::Primary => (if hover { Color { r: 0.10, g: 0.32, b: 0.38, a: 1.0 } } else { Color { r: 0.05, g: 0.18, b: 0.22, a: 1.0 } }, CYAN, if enabled { CYAN } else { DIM }),
        Btn::Normal => (if hover { Color { r: 0.09, g: 0.15, b: 0.19, a: 1.0 } } else { Color { r: 0.04, g: 0.07, b: 0.09, a: 0.95 } }, if hover { CYAN } else { CYAN_DIM }, if enabled { TEXT } else { DIM }),
        Btn::Danger => (if hover { Color { r: 0.25, g: 0.07, b: 0.07, a: 1.0 } } else { Color { r: 0.12, g: 0.04, b: 0.04, a: 1.0 } }, RED, if enabled { RED } else { DIM }),
        Btn::Amber => (if hover { Color { r: 0.26, g: 0.19, b: 0.07, a: 1.0 } } else { Color { r: 0.12, g: 0.09, b: 0.04, a: 1.0 } }, AMBER, if enabled { AMBER } else { DIM }),
        Btn::Ghost => (Color { r: 0.02, g: 0.04, b: 0.05, a: 0.0 }, if hover { CYAN } else { Color { a: 0.0, ..CYAN_DIM } }, if enabled { if hover { CYAN } else { DIM } } else { Color { a: 0.4, ..DIM } }),
    };
    if hover {
        draw_rectangle(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0, Color { a: 0.10, ..edge });
    }
    draw_rectangle(r.x, r.y, r.w, r.h, fill);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, edge);
    let size = (r.h * 0.38).clamp(10.0, 18.0);
    ui.bcenter(r.x + r.w * 0.5, r.y + r.h * 0.5 + size * 0.36, size, txt, label);
    hover && is_mouse_button_released(MouseButton::Left)
}

pub fn icon_button(ui: &Ui, r: Rect, glyph: &str, kind: Btn, enabled: bool) -> bool {
    button(ui, r, glyph, kind, enabled)
}

// ---------------------------------------------------------------- PRINTABLE-ASCII TEXT INPUT
/// True when `c` is a printable ASCII character (`0x20..=0x7E`) supported by `assets/ui.ttf`.
pub fn is_allowed_pool_char(c: char) -> bool {
    (' '..='~').contains(&c)
}

/// Filters `s` to printable ASCII characters and caps length at `max_len`.
pub fn sanitize_pool_text(s: &str, max_len: usize) -> String {
    s.chars().filter(|&c| is_allowed_pool_char(c)).take(max_len).collect()
}

/// Appends `ch` to `buf` if printable ASCII and under `max_len`. Returns `true` if modified.
pub fn apply_char_to_field(buf: &mut String, ch: char, max_len: usize) -> bool {
    if is_allowed_pool_char(ch) && buf.chars().count() < max_len {
        buf.push(ch);
        true
    } else {
        false
    }
}

/// Polls macroquad character queue + Backspace for the currently focused text box.
/// Returns `true` when `buf` changed.
pub fn poll_focused_text_input(buf: &mut String, max_len: usize) -> bool {
    let mut changed = false;
    while let Some(ch) = get_char_pressed() {
        if apply_char_to_field(buf, ch, max_len) {
            changed = true;
        }
    }
    if is_key_pressed(KeyCode::Backspace) && buf.pop().is_some() {
        changed = true;
    }
    changed
}

/// Draws a clickable single-line keyboard text input box. Clicking inside sets `*active_field = Some(field_id)`.
pub fn text_input_box(
    ui: &Ui,
    r: Rect,
    value: &str,
    placeholder: &str,
    field_id: usize,
    active_field: &mut Option<usize>,
    time: f32,
) -> bool {
    let (mx, my) = mouse_position();
    let hover = r.contains(vec2(mx, my));
    let focused = *active_field == Some(field_id);
    let mut clicked_focus = false;
    if is_mouse_button_released(MouseButton::Left) && hover {
        *active_field = Some(field_id);
        clicked_focus = true;
    }
    let fill = if focused {
        Color { r: 0.08, g: 0.16, b: 0.21, a: 0.96 }
    } else if hover {
        Color { r: 0.06, g: 0.12, b: 0.16, a: 0.85 }
    } else {
        Color { a: 0.55, ..PANEL_2 }
    };
    let edge = if focused { AMBER } else if hover { CYAN } else { Color { a: 0.45, ..CYAN_DIM } };
    draw_rectangle(r.x, r.y, r.w, r.h, fill);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, if focused { 1.5 } else { 1.0 }, edge);

    let font_sz = (r.h * 0.42).clamp(10.0, 13.0);
    let ty = r.y + r.h * 0.5 + font_sz * 0.34;
    if value.is_empty() && !focused {
        ui.text(r.x + 8.0, ty, font_sz, Color { a: 0.55, ..DIM }, &ui.fit(font_sz, placeholder, r.w - 16.0, false));
    } else {
        let shown = ui.fit(font_sz, value, (r.w - 22.0).max(12.0), false);
        ui.text(r.x + 8.0, ty, font_sz, TEXT, &shown);
        if focused && ((time * 2.5) as i32 % 2 == 0) {
            let cx = (r.x + 9.0 + ui.width(font_sz, &shown)).min(r.right() - 6.0);
            draw_rectangle(cx, r.y + 5.0, 1.5, r.h - 10.0, AMBER);
        }
    }
    clicked_focus
}

pub fn glow(cx: f32, cy: f32, radius: f32, color: Color, intensity: f32) {
    for i in 0..6 {
        let f = i as f32 / 6.0;
        let rr = radius * (1.0 - f * 0.82);
        draw_circle(cx, cy, rr, Color { a: intensity * (0.055 + f * 0.05), ..color });
    }
}

pub fn scanlines(alpha: f32) {
    let h = screen_height();
    let w = screen_width();
    let mut y = 0.0;
    while y < h {
        draw_rectangle(0.0, y, w, 1.0, Color { a: alpha, ..BLACK });
        y += 3.0;
    }
}

pub fn vignette() {
    let w = screen_width(); let h = screen_height();
    let steps = 28;
    for i in 0..steps {
        let f = i as f32 / steps as f32;
        let a = 0.018 * (1.0 - f);
        let sw = w * 0.16 * (1.0 - f);
        draw_rectangle(0.0, 0.0, sw, h, Color { a, ..BLACK });
        draw_rectangle(w - sw, 0.0, sw, h, Color { a, ..BLACK });
        let sh = h * 0.16 * (1.0 - f);
        draw_rectangle(0.0, 0.0, w, sh, Color { a, ..BLACK });
        draw_rectangle(0.0, h - sh, w, sh, Color { a, ..BLACK });
    }
}

pub fn grad_v(r: Rect, top: Color, bottom: Color) {
    let n = 24;
    for i in 0..n {
        let f = i as f32 / n as f32;
        let c = Color { r: top.r + (bottom.r - top.r) * f, g: top.g + (bottom.g - top.g) * f, b: top.b + (bottom.b - top.b) * f, a: top.a + (bottom.a - top.a) * f };
        draw_rectangle(r.x, r.y + r.h * f, r.w, r.h / n as f32 + 1.0, c);
    }
}

pub fn wrap(ui: &Ui, text: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let test = if line.is_empty() { word.to_string() } else { format!("{} {}", line, word) };
        if ui.width(size, &test) > max_w && !line.is_empty() {
            out.push(line.clone());
            line = word.to_string();
        } else {
            line = test;
        }
    }
    if !line.is_empty() { out.push(line); }
    out
}

const SKIN: [Color; 6] = [
    Color { r: 0.96, g: 0.82, b: 0.72, a: 1.0 },
    Color { r: 0.88, g: 0.70, b: 0.56, a: 1.0 },
    Color { r: 0.77, g: 0.57, b: 0.42, a: 1.0 },
    Color { r: 0.64, g: 0.45, b: 0.32, a: 1.0 },
    Color { r: 0.46, g: 0.31, b: 0.22, a: 1.0 },
    Color { r: 0.31, g: 0.20, b: 0.15, a: 1.0 },
];
const HAIR: [Color; 8] = [
    Color { r: 0.07, g: 0.06, b: 0.06, a: 1.0 },
    Color { r: 0.16, g: 0.11, b: 0.07, a: 1.0 },
    Color { r: 0.29, g: 0.19, b: 0.10, a: 1.0 },
    Color { r: 0.44, g: 0.27, b: 0.12, a: 1.0 },
    Color { r: 0.62, g: 0.46, b: 0.24, a: 1.0 },
    Color { r: 0.30, g: 0.30, b: 0.30, a: 1.0 },
    Color { r: 0.78, g: 0.78, b: 0.76, a: 1.0 },
    Color { r: 0.55, g: 0.16, b: 0.09, a: 1.0 },
];
const EYES: [Color; 5] = [
    Color { r: 0.28, g: 0.17, b: 0.09, a: 1.0 },
    Color { r: 0.40, g: 0.31, b: 0.13, a: 1.0 },
    Color { r: 0.22, g: 0.38, b: 0.22, a: 1.0 },
    Color { r: 0.20, g: 0.38, b: 0.55, a: 1.0 },
    Color { r: 0.40, g: 0.45, b: 0.47, a: 1.0 },
];

fn shade(c: Color, f: f32) -> Color { Color { r: (c.r * f).clamp(0.0, 1.0), g: (c.g * f).clamp(0.0, 1.0), b: (c.b * f).clamp(0.0, 1.0), a: c.a } }
fn tint(c: Color, t: Color, f: f32) -> Color {
    Color { r: c.r + (t.r - c.r) * f, g: c.g + (t.g - c.g) * f, b: c.b + (t.b - c.b) * f, a: c.a + (t.a - c.a) * f }
}

/// Converts a colour to the desaturated slate-grey memorial palette when `desat` is true.
fn memorialize(c: Color, desat: bool) -> Color {
    if !desat {
        return c;
    }
    let lum = (0.299 * c.r + 0.587 * c.g + 0.114 * c.b).clamp(0.0, 1.0);
    let slate = Color {
        r: (lum * 0.84 + 0.03).clamp(0.0, 1.0),
        g: (lum * 0.89 + 0.04).clamp(0.0, 1.0),
        b: (lum * 0.96 + 0.06).clamp(0.0, 1.0),
        a: c.a,
    };
    tint(c, slate, 0.90)
}

/// Core 6-stage procedural portrait renderer with progressive grime, under-eye wear,
/// thousand-yard-stare pupils, scars, dress-collar veteran pip, and memorial desaturation.
fn draw_portrait_face(r: Rect, look: Look, wear: PortraitWear) {
    let desat = wear.memorial_desaturated;
    let stage = wear.stage.min(5);
    let wear_f = stage as f32 / 5.0;

    // Keep the shoulders inside the frame: the torso is drawn at +0.72s.
    let s = (r.h * 0.60).min(r.w * 0.92);
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.48;
    #[allow(non_snake_case)]
    let X = |v: f32| cx + v * s;
    #[allow(non_snake_case)]
    let Y = |v: f32| cy + v * s;

    let base_skin = SKIN[(look.skin as usize).min(5)];
    // Progressive service weathering slightly cools and weathers skin tone at higher stages.
    let weathered_skin = tint(
        base_skin,
        Color { r: base_skin.r * 0.82, g: base_skin.g * 0.80, b: base_skin.b * 0.78, a: 1.0 },
        wear_f * 0.34,
    );
    let skin = memorialize(weathered_skin, desat);
    let skin_d = memorialize(shade(weathered_skin, 0.72 - wear_f * 0.07), desat);
    let skin_l = memorialize(tint(weathered_skin, WHITE, 0.18 * (1.0 - wear_f * 0.35)), desat);
    let hair_c = memorialize(HAIR[(look.hair_color as usize).min(7)], desat);
    let fem = look.gender == Gender::Female;
    let face_w = 0.255 + look.face as f32 * 0.016;
    let jaw_w = 0.205 + look.jaw as f32 * 0.020 - if fem { 0.012 } else { 0.0 };
    let chin = 0.305 + look.jaw as f32 * 0.012;

    // torso / dress uniform jacket
    let collar = if fem { 0.34 } else { 0.37 };
    let coat_a = memorialize(Color { r: 0.09, g: 0.13, b: 0.12, a: 1.0 }, desat);
    let coat_b = memorialize(Color { r: 0.10, g: 0.14, b: 0.13, a: 1.0 }, desat);
    let lapel = memorialize(Color { r: 0.15, g: 0.20, b: 0.18, a: 1.0 }, desat);
    let trim = memorialize(Color { a: 0.5, ..CYAN }, desat);
    draw_triangle(vec2(X(-0.49), Y(0.72)), vec2(X(-0.30), Y(collar)), vec2(X(-0.12), Y(0.38)), coat_a);
    draw_triangle(vec2(X(0.49), Y(0.72)), vec2(X(0.30), Y(collar)), vec2(X(0.12), Y(0.38)), coat_a);
    draw_rectangle(X(-0.34), Y(collar), s * 0.68, s * 0.36, coat_b);
    draw_triangle(vec2(X(-0.31), Y(collar)), vec2(X(0.31), Y(collar)), vec2(X(0.0), Y(0.58)), lapel);
    draw_line(X(-0.12), Y(collar + 0.01), X(0.0), Y(0.57), 1.5, trim);
    draw_line(X(0.12), Y(collar + 0.01), X(0.0), Y(0.57), 1.5, trim);
    // rank patch / insignia (left chest)
    draw_rectangle(X(-0.31), Y(0.51), s * 0.055, s * 0.035, memorialize(Color { a: 0.7, ..AMBER }, desat));
    draw_rectangle(X(-0.31), Y(0.56), s * 0.055, s * 0.012, memorialize(Color { a: 0.35, ..AMBER }, desat));
    // Package 10a / 3e returning-veteran collar pip (`deployments > 1`)
    if wear.veteran_mark {
        let pip_col = memorialize(Color { r: 0.76, g: 0.67, b: 0.46, a: 0.95 }, desat);
        let pip_rim = memorialize(RIBBON_METAL, desat);
        draw_rectangle(X(0.225), Y(0.495), s * 0.070, s * 0.030, pip_rim);
        draw_circle(X(0.245), Y(0.510), (s * 0.011).max(1.2), pip_col);
        draw_circle(X(0.275), Y(0.510), (s * 0.011).max(1.2), pip_col);
    }

    // neck
    draw_rectangle(X(-0.105), Y(0.14), s * 0.21, s * 0.22, shade(skin, 0.82));
    draw_ellipse(X(0.0), Y(0.17), s * 0.11, s * 0.05, 0.0, Color { a: 0.18 + wear_f * 0.08, ..BLACK });

    // long hair behind head
    if look.hair == 2 || look.hair == 4 {
        draw_ellipse(X(0.0), Y(0.08), s * (face_w + 0.06), s * 0.42, 0.0, hair_c);
        draw_rectangle(X(-(face_w + 0.04)), Y(0.02), s * (face_w + 0.04) * 2.0, s * 0.42, hair_c);
    }

    // ears
    draw_ellipse(X(-face_w - 0.012), Y(0.02), s * 0.045, s * 0.075, -0.1, skin_d);
    draw_ellipse(X(face_w + 0.012), Y(0.02), s * 0.045, s * 0.075, 0.1, skin_d);

    // head base
    draw_ellipse(X(0.0), Y(-0.035), s * face_w, s * 0.34, 0.0, skin);
    // jaw / chin
    draw_ellipse(X(0.0), Y(0.155), s * jaw_w, s * (chin - 0.14), 0.0, skin);
    draw_ellipse(X(0.0), Y(0.225), s * (jaw_w * 0.65), s * 0.075, 0.0, skin);
    // cheek shading (deepens with mission stage)
    draw_ellipse(X(-face_w * 0.62), Y(0.075), s * 0.09, s * 0.17, -0.2, Color { a: 0.10 + wear_f * 0.14, ..skin_d });
    draw_ellipse(X(face_w * 0.66), Y(0.075), s * 0.10, s * 0.18, 0.2, Color { a: 0.16 + wear_f * 0.16, ..skin_d });
    // forehead highlight
    draw_ellipse(X(-face_w * 0.18), Y(-0.19), s * 0.16, s * 0.14, -0.2, Color { a: 0.18 * (1.0 - wear_f * 0.35), ..skin_l });

    // under-eye shadow (stages 0..=5 + shell_shocked orbital rings)
    let eye_bag_a = (0.12 + wear_f * 0.28 + if wear.shell_shocked { 0.14 } else { 0.0 }).clamp(0.12, 0.54);
    draw_ellipse(X(-0.11), Y(0.006), s * 0.078, s * (0.030 + wear_f * 0.012), 0.0, Color { a: eye_bag_a, ..skin_d });
    draw_ellipse(X(0.11), Y(0.006), s * 0.078, s * (0.030 + wear_f * 0.012), 0.0, Color { a: eye_bag_a, ..skin_d });
    if stage >= 2 || wear.shell_shocked {
        let hollow_c = memorialize(Color { r: 0.12, g: 0.10, b: 0.13, a: 0.08 + wear_f * 0.16 }, desat);
        draw_ellipse(X(-0.108), Y(0.018), s * 0.064, s * 0.020, 0.08, hollow_c);
        draw_ellipse(X(0.108), Y(0.018), s * 0.064, s * 0.020, -0.08, hollow_c);
    }

    // progressive field grime & soot smudges (stages 1..=5)
    if stage >= 1 {
        let grime_a = (stage as f32 * 0.032).min(0.17);
        let grime = memorialize(Color { r: 0.14, g: 0.12, b: 0.10, a: grime_a }, desat);
        draw_ellipse(X(-0.135), Y(0.085), s * 0.065, s * 0.030, -0.25, grime);
        draw_ellipse(X(0.125), Y(-0.125), s * 0.075, s * 0.028, 0.18, grime);
        if stage >= 3 {
            draw_ellipse(X(0.110), Y(0.145), s * 0.070, s * 0.034, -0.15, grime);
            draw_line(X(-0.075), Y(0.125), X(-0.095), Y(0.195), (s * 0.008).max(0.9), Color { a: 0.18 + wear_f * 0.14, ..skin_d });
            draw_line(X(0.075), Y(0.125), X(0.095), Y(0.195), (s * 0.008).max(0.9), Color { a: 0.18 + wear_f * 0.14, ..skin_d });
        }
    }

    // hair top
    let cap_y = -0.15;
    match look.hair {
        0 => {
            draw_ellipse(X(0.0), Y(cap_y - 0.10), s * (face_w + 0.012), s * 0.20, 0.0, shade(hair_c, 0.8));
            draw_rectangle(X(-face_w), Y(cap_y - 0.18), s * face_w * 2.0, s * 0.16, Color { a: 0.30, ..hair_c });
        }
        1 => {
            draw_ellipse(X(-0.02), Y(cap_y - 0.11), s * (face_w + 0.03), s * 0.23, -0.06, hair_c);
            draw_triangle(vec2(X(-face_w - 0.02), Y(cap_y - 0.02)), vec2(X(face_w + 0.02), Y(cap_y - 0.10)), vec2(X(face_w * 0.2), Y(cap_y + 0.05)), hair_c);
        }
        2 => {
            draw_ellipse(X(0.0), Y(cap_y - 0.08), s * (face_w + 0.045), s * 0.24, 0.0, hair_c);
            draw_rectangle(X(-face_w - 0.05), Y(-0.12), s * 0.10, s * 0.36, hair_c);
            draw_rectangle(X(face_w - 0.05), Y(-0.12), s * 0.10, s * 0.36, hair_c);
        }
        3 => {
            draw_ellipse(X(0.0), Y(cap_y - 0.10), s * (face_w + 0.02), s * 0.22, 0.0, hair_c);
            draw_circle(X(0.02), Y(cap_y - 0.28), s * 0.10, hair_c);
            draw_circle(X(0.02), Y(cap_y - 0.28), s * 0.065, shade(hair_c, 0.85));
        }
        4 => {
            draw_ellipse(X(0.0), Y(cap_y - 0.10), s * (face_w + 0.03), s * 0.23, 0.0, hair_c);
            for i in 0..5 {
                let yy = 0.02 + i as f32 * 0.075;
                draw_circle(X(-face_w - 0.05), Y(yy), s * 0.045, hair_c);
                draw_circle(X(face_w + 0.05), Y(yy), s * 0.045, hair_c);
            }
        }
        _ => {
            for i in 0..9 {
                let a = i as f32 * 0.7;
                let xx = (a.cos() * 0.16) + if i % 2 == 0 { -0.05 } else { 0.05 };
                let yy = cap_y - 0.10 + a.sin() * 0.06;
                draw_circle(X(xx), Y(yy), s * 0.095, hair_c);
            }
        }
    }
    // hairline shadow
    draw_ellipse(X(0.0), Y(cap_y - 0.02), s * face_w * 0.95, s * 0.05, 0.0, Color { a: 0.16, ..BLACK });

    // brows (furrow inward slightly at stages 3..=5)
    let brow_y = -0.085 + look.brow as f32 * 0.012;
    let brow_t = if fem { 0.012 } else { 0.018 };
    let furrow = wear_f * 0.008;
    draw_line(X(-0.185), Y(brow_y + 0.008 - furrow * 0.4), X(-0.055), Y(brow_y - 0.006 + furrow), s * brow_t, shade(hair_c, 0.65));
    draw_line(X(0.055), Y(brow_y - 0.006 + furrow), X(0.185), Y(brow_y + 0.008 - furrow * 0.4), s * brow_t, shade(hair_c, 0.65));
    if stage >= 3 {
        draw_line(X(-0.018), Y(brow_y - 0.016), X(-0.016), Y(brow_y + 0.014), 1.0, Color { a: 0.28, ..skin_d });
        draw_line(X(0.018), Y(brow_y - 0.016), X(0.016), Y(brow_y + 0.014), 1.0, Color { a: 0.28, ..skin_d });
    }

    // eyes (stage 4..=5 & shell_shocked widen the sclera slightly and contract the pupil into the thousand-yard stare)
    let ey = -0.025 + look.eyes as f32 * 0.006;
    let stare = stage >= 4 || wear.shell_shocked;
    let eye_h = if stage == 5 || wear.shell_shocked { 0.036 } else if stage == 4 { 0.033 } else { 0.031 };
    let pupil_r = if stage == 5 || wear.shell_shocked { 0.0075 } else if stage == 4 { 0.0095 } else { 0.012 };
    let sclera = memorialize(Color { r: 0.93 - wear_f * 0.05, g: 0.92 - wear_f * 0.06, b: 0.88 - wear_f * 0.05, a: 1.0 }, desat);
    for side in [-1.0f32, 1.0] {
        let ex = side * 0.108;
        draw_ellipse(X(ex), Y(ey), s * 0.060, s * eye_h, 0.0, sclera);
        let iris = memorialize(EYES[(look.eye_color as usize).min(4)], desat);
        draw_circle(X(ex), Y(ey), s * if stare { 0.023 } else { 0.026 }, iris);
        draw_circle(X(ex), Y(ey), s * pupil_r, Color { r: 0.03, g: 0.03, b: 0.03, a: 1.0 });
        let catch_a = if stage == 5 { 0.35 } else { 0.90 - wear_f * 0.25 };
        draw_circle(X(ex - 0.008), Y(ey - 0.009), s * 0.006, Color { a: catch_a, ..WHITE });
        draw_line(X(ex - 0.060), Y(ey - eye_h - 0.003), X(ex + 0.060), Y(ey - eye_h + 0.001), s * 0.011, skin_d);
        if fem {
            draw_line(X(ex + side * 0.058), Y(ey - 0.030), X(ex + side * 0.075), Y(ey - 0.046), 1.2, shade(hair_c, 0.7));
        }
    }

    // nose
    let nx = look.nose as f32 * 0.010;
    draw_triangle(vec2(X(-0.035 - nx * 0.3), Y(0.055)), vec2(X(0.035 + nx * 0.3), Y(0.055)), vec2(X(0.0), Y(0.115)), Color { a: 0.13, ..skin_d });
    draw_line(X(0.012), Y(0.02), X(0.030 + nx), Y(0.095), 1.2, Color { a: 0.30, ..skin_l });
    draw_ellipse(X(0.0), Y(0.105), s * (0.035 + nx), s * 0.016, 0.0, Color { a: 0.28, ..skin_d });
    draw_circle(X(-0.034 - nx), Y(0.105), s * 0.012, Color { a: 0.35, ..skin_d });
    draw_circle(X(0.034 + nx), Y(0.105), s * 0.012, Color { a: 0.35, ..skin_d });

    // mouth (tightens slightly at higher wear stages)
    let my = 0.195 + look.jaw as f32 * 0.006;
    let lip_base = tint(weathered_skin, Color { r: 0.55, g: 0.20, b: 0.18, a: 1.0 }, if fem { 0.35 } else { 0.18 });
    let lip = memorialize(lip_base, desat);
    let lip_h = (0.020 - wear_f * 0.004).max(0.013);
    draw_ellipse(X(0.0), Y(my), s * (0.070 + if fem { 0.008 } else { 0.0 }), s * lip_h, 0.0, lip);
    draw_ellipse(X(0.0), Y(my + 0.012), s * 0.060, s * (lip_h * 0.7), 0.0, shade(lip, 0.85));
    draw_line(X(-0.062), Y(my + 0.001), X(0.062), Y(my + 0.001), 1.1, Color { a: 0.55 + wear_f * 0.18, ..shade(lip, 0.55) });
    draw_ellipse(X(0.0), Y(my + 0.030), s * 0.045, s * 0.010, 0.0, Color { a: 0.16, ..skin_d });

    // facial hair
    if look.facial_hair > 0 && !fem {
        let beard = shade(hair_c, 0.9);
        if look.facial_hair == 2 {
            draw_ellipse(X(0.0), Y(0.18), s * (jaw_w + 0.02), s * 0.16, 0.0, Color { a: 0.55, ..beard });
            draw_rectangle(X(-jaw_w), Y(0.10), s * jaw_w * 2.0, s * 0.18, Color { a: 0.25, ..beard });
            draw_ellipse(X(0.0), Y(my), s * 0.095, s * 0.040, 0.0, Color { a: 0.80, ..beard });
        } else if look.facial_hair == 1 {
            draw_ellipse(X(0.0), Y(0.20), s * jaw_w, s * 0.13, 0.0, Color { a: 0.20, ..beard });
            draw_ellipse(X(0.0), Y(my), s * 0.085, s * 0.028, 0.0, Color { a: 0.35, ..beard });
        } else {
            draw_ellipse(X(0.0), Y(my - 0.018), s * 0.085, s * 0.022, 0.0, Color { a: 0.65, ..beard });
        }
    }

    // wound scars (`0..=4` deterministic diagonal brow/cheek/jaw/nose scars)
    let scar_ridge = memorialize(tint(weathered_skin, Color { r: 0.94, g: 0.82, b: 0.78, a: 0.82 }, 0.42), desat);
    let scar_seam = memorialize(Color { r: 0.42, g: 0.20, b: 0.20, a: 0.68 }, desat);
    let scar_coords: [(f32, f32, f32, f32); 4] = [
        (-0.165, 0.045, -0.095, 0.135),  // left cheekbone slash
        (0.115, brow_y - 0.032, 0.150, brow_y + 0.034), // right eyebrow cut
        (-0.045, 0.215, 0.020, 0.255),   // chin nick
        (-0.038, 0.038, 0.042, 0.062),   // bridge of nose scar
    ];
    let scar_w = (s * 0.012).max(1.1);
    for &(x0, y0, x1, y1) in scar_coords.iter().take(wear.scars.min(4) as usize) {
        draw_line(X(x0) + 0.7, Y(y0) + 0.7, X(x1) + 0.7, Y(y1) + 0.7, scar_w, scar_ridge);
        draw_line(X(x0), Y(y0), X(x1), Y(y1), (scar_w * 0.65).max(0.9), scar_seam);
    }

    // key light + cool rim (desaturated on memorial wall)
    let rim = memorialize(CYAN, desat);
    draw_ellipse(X(-face_w * 0.42), Y(-0.13), s * 0.13, s * 0.19, -0.25, Color { a: 0.055 * (1.0 - wear_f * 0.3), ..WHITE });
    draw_line(X(face_w * 0.90), Y(-0.22), X(face_w * 0.82), Y(0.20), 2.2, Color { a: 0.22, ..rim });
    draw_line(X(face_w * 0.86), Y(-0.20), X(face_w * 0.78), Y(0.17), 0.8, Color { a: 0.55, ..rim });

    // subtle grain
    let mut seed = (look.face as u32 * 9176 + look.skin as u32 * 313 + look.nose as u32 * 71) | 1;
    for _ in 0..70 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let gx = (seed >> 8 & 0xffff) as f32 / 65535.0;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let gy = (seed >> 8 & 0xffff) as f32 / 65535.0;
        let px = X(-face_w + gx * face_w * 2.0);
        let py = Y(-0.30 + gy * 0.52);
        draw_circle(px, py, 0.55, Color { a: 0.035 + wear_f * 0.015, ..WHITE });
    }
}

/// Square close-up portrait at `(x, y)` of size `size` with derived 6-stage `PortraitWear` (`Package 3e`).
pub fn portrait_worn(x: f32, y: f32, size: f32, look: &Look, wear: PortraitWear) {
    let r = Rect::new(x, y, size, size);
    draw_portrait_face(r, *look, wear);
}

/// Framed dossier portrait card with optional `ID FILE` / `MEMORIAL` background and derived `PortraitWear`.
pub fn portrait_card(ui: &Ui, r: Rect, look: Look, time: f32, bg: bool, wear: PortraitWear) {
    let desat = wear.memorial_desaturated;
    let s = (r.h * 0.60).min(r.w * 0.92);
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.48;
    if bg {
        let top = memorialize(Color { r: 0.020, g: 0.055, b: 0.070, a: 1.0 }, desat);
        let bot = memorialize(Color { r: 0.010, g: 0.018, b: 0.026, a: 1.0 }, desat);
        let accent = memorialize(CYAN, desat);
        grad_v(r, top, bot);
        for i in 0..3 {
            let rr = s * (0.34 + i as f32 * 0.08);
            draw_circle_lines(cx, cy - s * 0.02, rr, 1.0, Color { a: 0.10 - i as f32 * 0.02, ..accent });
        }
        draw_line(r.x + 12.0, r.y + r.h - 18.0, r.x + r.w - 12.0, r.y + r.h - 18.0, 1.0, Color { a: 0.2, ..accent });
        ui.label(r.x + 10.0, r.y + 18.0, 7.5, Color { a: 0.65, ..accent }, if desat { "MEMORIAL" } else { "ID FILE" });
        let code = format!("{:02X}{:02X}-{:02X}", look.face * 31 + look.skin, look.nose * 17 + look.jaw, look.hair * 13 + look.brow);
        ui.text(r.x + r.w - 58.0, r.y + 18.0, 7.5, Color { a: 0.45, ..accent }, &code);
        if !desat {
            let sy = r.y + ((time * 0.10) % 1.0) * r.h;
            draw_rectangle(r.x, sy, r.w, 2.0, Color { a: 0.035, ..accent });
        }
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, Color { a: 0.35, ..accent });
    }
    draw_portrait_face(r, look, wear);
}

/// A procedural, lit portrait painted from the soldier's own parameters (default stage 0 wear).
pub fn portrait(ui: &Ui, r: Rect, look: Look, time: f32, bg: bool) {
    if bg {
        portrait_card(ui, r, look, time, true, PortraitWear::default());
    } else if (r.w - r.h).abs() < 0.5 {
        portrait_worn(r.x, r.y, r.w, &look, PortraitWear::default());
    } else {
        portrait_card(ui, r, look, time, false, PortraitWear::default());
    }
}

// ---------------------------------------------------------------- PACKAGE 3f: CLOTH-AND-METAL RIBBON BARS
const fn hex_rgb(hex: u32) -> Color {
    Color {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

/// Exact settled tenth-session cloth base colour and vertical stripe specs (`(colour, start_mm, width_mm)` over `35.0 mm`)
/// from `source_assets/ribbons/ribbons.json`.
pub fn ribbon_cloth_spec(kind: RibbonKind) -> (Color, &'static [(Color, f32, f32)]) {
    const RIFLE_S: [(Color, f32, f32); 2] = [(hex_rgb(0xb5a27a), 3.0, 1.5), (hex_rgb(0xb5a27a), 30.5, 1.5)];
    const SHOTGUN_S: [(Color, f32, f32); 1] = [(hex_rgb(0x1c1c1c), 13.0, 9.0)];
    const KNIFE_S: [(Color, f32, f32); 1] = [(hex_rgb(0x7d1f1f), 16.75, 1.5)];
    const EXPLOSIVES_S: [(Color, f32, f32); 2] = [(hex_rgb(0xb8571c), 8.5, 4.0), (hex_rgb(0xb8571c), 22.5, 4.0)];
    const MEDIC_S: [(Color, f32, f32); 1] = [(hex_rgb(0x6e1b1b), 14.0, 7.0)];
    const SCOUT_S: [(Color, f32, f32); 3] = [
        (hex_rgb(0x3d4a36), 13.75, 1.5),
        (hex_rgb(0x3d4a36), 16.75, 1.5),
        (hex_rgb(0x3d4a36), 19.75, 1.5),
    ];
    const OVERWATCH_S: [(Color, f32, f32); 2] = [(hex_rgb(0xb9bcc0), 0.0, 2.0), (hex_rgb(0xb9bcc0), 33.0, 2.0)];
    const REACH_S: [(Color, f32, f32); 1] = [(hex_rgb(0x9a7b2e), 16.75, 1.5)];
    const SURVIVOR_S: [(Color, f32, f32); 2] = [(hex_rgb(0x8fa3b0), 0.0, 5.0), (hex_rgb(0x8fa3b0), 30.0, 5.0)];
    const CREATURES_S: [(Color, f32, f32); 2] = [(hex_rgb(0xb27a1e), 11.5, 2.0), (hex_rgb(0xb27a1e), 21.5, 2.0)];
    const CHARMED_S: [(Color, f32, f32); 1] = [(hex_rgb(0xc9c9c4), 9.0, 2.0)];

    match kind {
        RibbonKind::Rifle => (hex_rgb(0x3d4a36), &RIFLE_S),
        RibbonKind::Shotgun => (hex_rgb(0x7a3b22), &SHOTGUN_S),
        RibbonKind::Knife => (hex_rgb(0x6d7378), &KNIFE_S),
        RibbonKind::Explosives => (hex_rgb(0x1c1c1c), &EXPLOSIVES_S),
        RibbonKind::Medic => (hex_rgb(0xcfc8b6), &MEDIC_S),
        RibbonKind::Scout => (hex_rgb(0xa8946a), &SCOUT_S),
        RibbonKind::Overwatch => (hex_rgb(0x26324a), &OVERWATCH_S),
        RibbonKind::Reach => (hex_rgb(0x3b2a4f), &REACH_S),
        RibbonKind::Survivor => (hex_rgb(0x3a3a3a), &SURVIVOR_S),
        RibbonKind::Creatures => (hex_rgb(0x45303a), &CREATURES_S),
        RibbonKind::Charmed => (hex_rgb(0x1f4a3a), &CHARMED_S),
    }
}

/// Renders one settled tenth-session `35:10` woven cloth-and-metal ribbon bar:
/// - `level == 0`: recessed empty mount on `#23272a`
/// - `level == 1`: bare woven cloth bar
/// - `level == 2..=4`: `1`, `2`, or `3` dull-metal `#7d776c` studs
/// - `level >= 5`: `3` dull-metal `#7d776c` studs inside a thin `#7d776c` square frame
pub fn draw_ribbon_bar(x: f32, y: f32, w: f32, h: f32, kind: RibbonKind, level: u8) {
    if level == 0 {
        draw_rectangle(x, y, w, h, Color { r: 0.08, g: 0.09, b: 0.10, a: 0.75 });
        draw_rectangle_lines(x, y, w, h, 1.0, Color { r: 0.20, g: 0.23, b: 0.25, a: 0.75 });
        return;
    }

    let (base_col, stripes) = ribbon_cloth_spec(kind);
    draw_rectangle(x, y, w, h, base_col);
    for &(col, start_mm, width_mm) in stripes {
        let sx = x + (start_mm / 35.0) * w;
        let sw = ((width_mm / 35.0) * w).max(1.0);
        draw_rectangle(sx, y, sw, h, col);
    }

    // Subtle horizontal woven grosgrain cloth ribbing
    let mut ry = y + 2.0;
    while ry < y + h - 0.5 {
        draw_rectangle(x, ry, w, 1.0, Color { r: 0.0, g: 0.0, b: 0.0, a: 0.13 });
        ry += 2.0;
    }
    draw_rectangle(x, y, w, 1.0, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.08 });

    // Thin square dull-metal `#7d776c` frame at level 5 (or dark cloth seam at levels 1..=4)
    if level >= 5 {
        let ft = (h * (0.6 / 10.0)).clamp(1.2, 2.4);
        draw_rectangle_lines(x, y, w, h, ft, RIBBON_METAL);
        draw_rectangle_lines(x + ft, y + ft, (w - 2.0 * ft).max(1.0), (h - 2.0 * ft).max(1.0), 0.7, Color { a: 0.28, ..BLACK });
    } else {
        draw_rectangle_lines(x, y, w, h, 1.0, Color { r: 0.05, g: 0.05, b: 0.06, a: 0.70 });
    }

    // Dull-metal `#7d776c` circular studs (`2.2 mm` diameter on `10 mm` height, `6.0 mm` spacing)
    let studs_mm: &[f32] = match level {
        1 => &[],
        2 => &[17.5],
        3 => &[14.5, 20.5],
        _ => &[11.5, 17.5, 23.5],
    };
    let stud_r = ((h * (2.2 / 10.0)) * 0.5).clamp(1.5, 4.0);
    let cy = y + h * 0.5;
    for &mm in studs_mm {
        let cx = x + (mm / 35.0) * w;
        draw_circle(cx + 0.5, cy + 0.5, stud_r + 0.5, Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 });
        draw_circle(cx, cy, stud_r, RIBBON_METAL);
        draw_circle(cx - stud_r * 0.25, cy - stud_r * 0.25, (stud_r * 0.35).max(0.6), Color { r: 0.72, g: 0.70, b: 0.64, a: 0.55 });
    }
}


/// Canonical `35:10` ribbon bar height-over-width ratio (`10.0 / 35.0`).
pub const RIBBON_ASPECT_H_OVER_W: f32 = 10.0 / 35.0;

/// Returns the dull-metal stud horizontal positions in millimetres (`0.0..=35.0`) for `level`.
pub fn ribbon_stud_positions(level: u8) -> &'static [f32] {
    match level {
        0 | 1 => &[],
        2 => &[17.5],
        3 => &[14.5, 20.5],
        _ => &[11.5, 17.5, 23.5],
    }
}

/// Draws the Shared design system gold keyboard/controller focus ring (`FOCUS_RING`) around `r`.
pub fn draw_focus_ring(r: Rect) {
    let ring = crate::design_tokens::focus_ring_rect(r);
    draw_rectangle_lines(
        ring.x,
        ring.y,
        ring.w,
        ring.h,
        crate::design_tokens::FOCUS_RING_STROKE,
        crate::design_tokens::FOCUS_RING,
    );
}

/// Renders a standard UI button and overlays a Shared design system focus ring when `focused`.
pub fn button_focused(
    ui: &Ui,
    r: Rect,
    label: &str,
    kind: Btn,
    enabled: bool,
    focused: bool,
    activate_key: bool,
) -> bool {
    let clicked = button(ui, r, label, kind, enabled);
    if focused {
        draw_focus_ring(r);
    }
    (clicked || (focused && enabled && activate_key)) && enabled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{PortraitWear, portrait_stage_for_missions};

    #[test]
    fn all_eleven_ribbons_and_five_cloth_and_metal_levels_validate() {
        assert_eq!(RibbonKind::ALL.len(), 11);
        assert!((RIBBON_ASPECT_H_OVER_W - (10.0 / 35.0)).abs() < 1e-6);
        for &kind in &RibbonKind::ALL {
            let (base, stripes) = ribbon_cloth_spec(kind);
            assert!((base.a - 1.0).abs() < 1e-6);
            assert!(!stripes.is_empty());
            for &(_, start_mm, width_mm) in stripes {
                assert!(start_mm >= 0.0 && width_mm > 0.0 && start_mm + width_mm <= 35.001);
            }
        }
        assert_eq!(ribbon_stud_positions(0).len(), 0);
        assert_eq!(ribbon_stud_positions(1).len(), 0);
        assert_eq!(ribbon_stud_positions(2).len(), 1);
        assert_eq!(ribbon_stud_positions(3).len(), 2);
        assert_eq!(ribbon_stud_positions(4).len(), 3);
        assert_eq!(ribbon_stud_positions(5).len(), 3);
    }

    #[test]
    fn six_stage_portrait_wear_progression_and_labels() {
        let expected = [
            (0, 0, "NEW"),
            (1, 1, "BLOODED"),
            (4, 2, "SEASONED"),
            (7, 3, "WORN"),
            (12, 4, "HARD"),
            (18, 5, "THE STARE"),
        ];
        for (missions, stage, label) in expected {
            let st = portrait_stage_for_missions(missions);
            assert_eq!(st, stage);
            let pw = PortraitWear { stage: st, ..Default::default() };
            assert_eq!(pw.stage_label(), label);
        }
    }
}
