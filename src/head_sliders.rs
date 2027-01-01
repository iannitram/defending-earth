//! Wave 27 — Package 10b 26-slider MPFB2 character designer, favoured-role head start,
//! and 6-stage wear + R2 service dress uniform portrait renderer.

use macroquad::prelude::{
    draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_rectangle_lines, Color, Rect,
};
use serde_json::{Map, Value};

use crate::data::{Look, PortraitWear, RibbonKind};

pub const SLIDER_COUNT: usize = 26;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderDef {
    pub index: usize,
    pub group: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub limit: f32,
}

const fn sd(
    index: usize,
    group: &'static str,
    key: &'static str,
    label: &'static str,
    limit: f32,
) -> SliderDef {
    SliderDef {
        index,
        group,
        key,
        label,
        limit,
    }
}

pub const SLIDER_DEFS: [SliderDef; SLIDER_COUNT] = [
    sd(0, "Head shape", "head_width", "Head width", 0.65),
    sd(1, "Head shape", "head_height", "Head height", 0.65),
    sd(2, "Head shape", "head_depth", "Head depth", 0.65),
    sd(3, "Head shape", "head_taper", "Head taper", 0.65),
    sd(4, "Brow and eyes", "brow_height", "Brow height", 0.70),
    sd(5, "Brow and eyes", "brow_ridge", "Brow ridge", 0.70),
    sd(6, "Brow and eyes", "eye_size", "Eye size", 0.65),
    sd(7, "Brow and eyes", "eye_spacing", "Eye spacing", 0.65),
    sd(8, "Nose", "nose_length", "Nose length", 0.70),
    sd(9, "Nose", "nose_width", "Nose width", 0.70),
    sd(10, "Nose", "nose_bridge", "Nose bridge", 0.70),
    sd(11, "Nose", "nose_tip", "Nose tip", 0.70),
    sd(12, "Mouth and lips", "mouth_width", "Mouth width", 0.70),
    sd(13, "Mouth and lips", "mouth_height", "Mouth height", 0.70),
    sd(14, "Mouth and lips", "upper_lip", "Upper lip", 0.70),
    sd(15, "Mouth and lips", "lower_lip", "Lower lip", 0.70),
    sd(16, "Jaw and chin", "jaw_width", "Jaw width", 0.65),
    sd(17, "Jaw and chin", "jaw_angle", "Jaw angle", 0.65),
    sd(18, "Jaw and chin", "chin_length", "Chin length", 0.65),
    sd(19, "Jaw and chin", "chin_forward", "Chin forward", 0.65),
    sd(20, "Cheeks and ears", "cheekbones", "Cheekbones", 0.65),
    sd(21, "Cheeks and ears", "cheek_fullness", "Cheek fullness", 0.65),
    sd(22, "Cheeks and ears", "ear_size", "Ear size", 0.65),
    sd(23, "Cheeks and ears", "ear_angle", "Ear angle", 0.65),
    sd(24, "Whole head", "age", "Age", 0.70),
    sd(25, "Whole head", "weight", "Weight", 0.65),
];

#[derive(Clone, Copy, Debug)]
pub struct FaceSliders {
    pub values: [f32; SLIDER_COUNT],
}

impl PartialEq for FaceSliders {
    fn eq(&self, other: &Self) -> bool {
        self.values
            .iter()
            .zip(other.values.iter())
            .all(|(a, b)| (a - b).abs() <= 1e-6 || a.to_bits() == b.to_bits())
    }
}

impl Eq for FaceSliders {}

impl Default for FaceSliders {
    fn default() -> Self {
        Self {
            values: [0.0; SLIDER_COUNT],
        }
    }
}

impl FaceSliders {
    pub fn clamp_all(&mut self) {
        for (i, d) in SLIDER_DEFS.iter().enumerate() {
            let v = if self.values[i].is_finite() {
                self.values[i]
            } else {
                0.0
            };
            self.values[i] = v.clamp(-d.limit, d.limit);
        }
    }

    pub fn set(&mut self, idx: usize, v: f32) {
        if let Some(d) = SLIDER_DEFS.get(idx) {
            self.values[idx] = (if v.is_finite() { v } else { 0.0 }).clamp(-d.limit, d.limit);
        }
    }

    pub fn get(&self, idx: usize) -> f32 {
        self.values.get(idx).copied().unwrap_or(0.0)
    }

    pub fn is_neutral(&self) -> bool {
        self.values.iter().all(|v| v.abs() < 1e-5)
    }

    pub fn from_seed(seed: u64) -> Self {
        let mut s = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut out = Self::default();
        for (i, d) in SLIDER_DEFS.iter().enumerate() {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            out.values[i] = ((((z & 0xFFFF) as f32) / 32767.5) - 1.0) * d.limit * 0.72;
        }
        out.clamp_all();
        out
    }

    pub fn from_look(l: &Look) -> Self {
        let seed = u64::from(l.skin)
            | (u64::from(l.face) << 8)
            | (u64::from(l.jaw) << 16)
            | (u64::from(l.nose) << 24)
            | (u64::from(l.brow) << 32)
            | (u64::from(l.eyes) << 40)
            | (u64::from(l.hair) << 48)
            | (u64::from(l.facial_hair) << 56);
        Self::from_seed(seed)
    }

    pub fn to_json_value(&self) -> Value {
        let mut m = Map::new();
        for (i, d) in SLIDER_DEFS.iter().enumerate() {
            let n = serde_json::Number::from_f64(f64::from(self.values[i]))
                .unwrap_or_else(|| serde_json::Number::from(0));
            m.insert(d.key.to_string(), Value::Number(n));
        }
        Value::Object(m)
    }

    pub fn from_json_value(v: &Value) -> Option<Self> {
        let obj = v.as_object()?;
        let mut out = Self::default();
        for (i, d) in SLIDER_DEFS.iter().enumerate() {
            if let Some(x) = obj.get(d.key).and_then(Value::as_f64) {
                out.set(i, x as f32);
            }
        }
        out.clamp_all();
        Some(out)
    }
}

pub fn favoured_ribbon_head_start(favoured: Option<RibbonKind>) -> [u16; 11] {
    let mut out = [0_u16; 11];
    if let Some(k) = favoured {
        out[k.index()] = 2;
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadProportions {
    pub head_rx: f32,
    pub head_ry: f32,
    pub jaw_width: f32,
    pub chin_drop: f32,
    pub eye_line_frac: f32,
    pub eye_spacing: f32,
    pub eye_radius: f32,
    pub brow_height: f32,
    pub brow_angle: f32,
    pub nose_length: f32,
    pub nose_width: f32,
    pub nose_bridge: f32,
    pub nose_tip: f32,
    pub mouth_width: f32,
    pub lip_fullness: f32,
    pub ear_size: f32,
    pub ear_flare: f32,
    pub cheekbone_shadow: f32,
    pub age_line_weight: f32,
    pub weight_fullness: f32,
}

pub fn compute_head_proportions(s: &FaceSliders) -> HeadProportions {
    let v = &s.values;
    HeadProportions {
        head_rx: 0.255 + v[0] * 0.040 + v[25] * 0.025,
        head_ry: 0.340 + v[1] * 0.045,
        jaw_width: 0.72 + v[16] * 0.16 - v[3] * 0.10 + v[17] * 0.06,
        chin_drop: 0.04 + v[18] * 0.04 + v[19] * 0.01,
        eye_line_frac: 1.0 / 3.0,
        eye_spacing: 0.115 + v[7] * 0.025,
        eye_radius: 0.026 + v[6] * 0.008,
        brow_height: 0.046 + v[4] * 0.018,
        brow_angle: v[5] * 0.22,
        nose_length: 0.165 + v[8] * 0.030,
        nose_width: 0.056 + v[9] * 0.018,
        nose_bridge: 0.020 + v[10] * 0.010,
        nose_tip: v[11] * 0.016,
        mouth_width: 0.120 + v[12] * 0.028,
        lip_fullness: 0.018 + (v[14] + v[15]) * 0.007,
        ear_size: 0.068 + v[22] * 0.018,
        ear_flare: 0.016 + v[23] * 0.014,
        cheekbone_shadow: (0.18 + v[20] * 0.14 - v[21] * 0.08).clamp(0.05, 0.45),
        age_line_weight: (v[24] + 0.70) / 1.40,
        weight_fullness: (v[25] + v[21]) * 0.030,
    }
}

fn hex(h: u32) -> Color {
    Color::from_rgba(
        ((h >> 16) & 255) as u8,
        ((h >> 8) & 255) as u8,
        (h & 255) as u8,
        255,
    )
}

fn desat(c: Color, t: f32) -> Color {
    let l = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b;
    let k = t.clamp(0.0, 1.0);
    Color::new(
        c.r + (l - c.r) * k,
        c.g + (l - c.g) * k,
        c.b + (l - c.b) * k,
        c.a,
    )
}

pub fn draw_slider_portrait_card(
    rect: Rect,
    look: &Look,
    sliders: &FaceSliders,
    wear: PortraitWear,
    dress_uniform: bool,
    ribbons: &[u8; 11],
) {
    const TONES: [u32; 8] = [
        0xE4C3AE, 0xD8B096, 0xC99878, 0xB68160, 0x9C694A, 0x82543A, 0x67402B, 0x4E3021,
    ];
    let stage = wear.stage.min(5);
    let p = compute_head_proportions(sliders);
    let bg = if wear.memorial_desaturated {
        hex(0x17191A)
    } else if stage >= 5 {
        hex(0x45484B)
    } else if stage >= 3 {
        hex(0x747779)
    } else {
        hex(0x9A9D9E)
    };
    let sat = if wear.memorial_desaturated {
        0.60
    } else if stage >= 5 {
        0.45
    } else {
        0.0
    };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, bg);

    let mut skin = hex(TONES[(look.skin as usize) % TONES.len()]);
    if stage >= 2 {
        skin = Color::new((skin.r + 0.04).min(1.0), skin.g * 0.96, skin.b * 0.94, 1.0);
    }
    skin = desat(skin, sat);
    let sh = Color::new(skin.r * 0.68, skin.g * 0.64, skin.b * 0.62, 1.0);
    let cx = rect.x + rect.w * 0.5;
    let ey = rect.y + rect.h * p.eye_line_frac;
    let (rx, ry) = (rect.w * p.head_rx, rect.h * p.head_ry);
    let hcy = ey + ry * 0.14;
    let sy = rect.y + rect.h * 0.72;

    if dress_uniform {
        draw_rectangle(
            rect.x + rect.w * 0.10,
            sy,
            rect.w * 0.80,
            rect.h - (sy - rect.y),
            desat(hex(0x39413A), sat),
        );
        draw_ellipse(
            cx,
            sy + 2.0,
            rect.w * 0.11,
            rect.h * 0.08,
            0.0,
            desat(hex(0xB9BFB2), sat),
        );
        draw_rectangle(
            cx - rect.w * 0.025,
            sy + rect.h * 0.04,
            rect.w * 0.05,
            rect.h - (sy - rect.y),
            desat(hex(0x2A2F2B), sat),
        );
        for r in 0..2 {
            draw_circle(
                cx - rect.w * 0.08,
                sy + rect.h * (0.14 + r as f32 * 0.09),
                2.0,
                desat(hex(0x7D776C), sat),
            );
        }
        let (bx, by, cw, ch) = (
            cx + rect.w * 0.08,
            sy + rect.h * 0.10,
            (rect.w * 0.075).max(5.0),
            (rect.h * 0.032).max(2.5),
        );
        for (n, k) in RibbonKind::ALL
            .iter()
            .copied()
            .filter(|k| ribbons[k.index()] > 0)
            .enumerate()
        {
            let rx_b = bx + (n % 3) as f32 * (cw + 1.5);
            let ry_b = by + (n / 3) as f32 * (ch + 1.5);
            // Proud 1.8 mm backing plate contact shadow
            draw_rectangle(rx_b + 1.0, ry_b + 1.2, cw, ch, Color::new(0.05, 0.06, 0.06, 0.65));
            crate::ui::draw_ribbon_bar(rx_b, ry_b, cw, ch, k, ribbons[k.index()]);
        }
    } else {
        draw_rectangle(
            rect.x + rect.w * 0.12,
            sy,
            rect.w * 0.76,
            rect.h - (sy - rect.y),
            desat(hex(0x5C6455), sat),
        );
    }

    draw_rectangle(
        cx - rx * 0.34,
        hcy + ry * 0.55,
        rx * 0.68,
        rect.h * 0.16,
        sh,
    );
    draw_ellipse(
        cx - rx - rect.w * p.ear_flare,
        ey + ry * 0.18,
        rect.w * p.ear_size * 0.38,
        rect.h * p.ear_size,
        0.0,
        sh,
    );
    draw_ellipse(
        cx + rx + rect.w * p.ear_flare,
        ey + ry * 0.18,
        rect.w * p.ear_size * 0.38,
        rect.h * p.ear_size,
        0.0,
        skin,
    );
    draw_ellipse(cx, hcy, rx, ry, 0.0, skin);
    draw_ellipse(
        cx,
        hcy + ry * 0.36,
        rx * p.jaw_width,
        ry * (0.48 + p.chin_drop),
        0.0,
        skin,
    );
    // Plain close-fitting dark grey cap (#343739) from H2/H3
    draw_ellipse(
        cx,
        ey - ry * 0.48,
        rx * 1.02,
        ry * 0.46,
        0.0,
        desat(hex(0x343739), sat),
    );
    if stage >= 4 {
        draw_ellipse(
            cx - rx * 0.38,
            hcy,
            rx * 0.52,
            ry * 0.88,
            0.0,
            Color::new(0.0, 0.0, 0.0, 0.24),
        );
    }
    if stage >= 1 {
        draw_ellipse(
            cx - rx * 0.36,
            ey + ry * 0.42,
            rx * 0.26,
            ry * 0.09,
            0.0,
            Color::new(0.20, 0.16, 0.12, 0.20),
        );
    }
    let (edx, er) = (rect.w * p.eye_spacing, (rect.w * p.eye_radius).max(2.0));
    let gaze = if stage == 0 { -er * 0.22 } else { 0.0 };
    for side in [-1.0_f32, 1.0_f32] {
        let ex = cx + side * edx;
        if stage >= 3 {
            draw_ellipse(
                ex,
                ey + er * 1.15,
                er * 1.25,
                er * 0.55,
                0.0,
                Color::new(0.14, 0.11, 0.12, 0.28),
            );
        }
        draw_ellipse(
            ex,
            ey,
            er * 1.25,
            er * 0.72,
            0.0,
            desat(Color::new(0.90, 0.89, 0.86, 1.0), sat),
        );
        draw_circle(ex + gaze, ey, er * 0.52, desat(hex(0x2D3338), sat));
        let by = ey - rect.h * p.brow_height;
        draw_line(
            cx + side * (edx - er * 1.2),
            by + p.brow_angle * 4.0,
            cx + side * (edx + er * 1.4),
            by - p.brow_angle * 2.0,
            1.6,
            desat(hex(0x2B241E), sat),
        );
    }
    let nb = ey + rect.h * p.nose_length;
    draw_line(cx, ey + er * 0.35, cx, nb, (rect.w * p.nose_bridge).max(1.4), sh);
    draw_ellipse(
        cx,
        nb + rect.h * p.nose_tip * 0.5,
        rect.w * p.nose_width * 0.55,
        2.0,
        0.0,
        sh,
    );
    let my = nb + rect.h * (0.065 + sliders.values[13] * 0.018);
    draw_line(
        cx - rect.w * p.mouth_width * 0.5,
        my,
        cx + rect.w * p.mouth_width * 0.5,
        my,
        (rect.h * p.lip_fullness).max(1.5),
        desat(Color::new(skin.r * 0.78, skin.g * 0.54, skin.b * 0.52, 1.0), sat),
    );
    if stage >= 3 && look.facial_hair > 0 {
        draw_ellipse(
            cx,
            hcy + ry * 0.54,
            rx * p.jaw_width * 0.8,
            ry * 0.22,
            0.0,
            Color::new(0.14, 0.13, 0.12, 0.22),
        );
    }
    for i in 0..wear.scars.min(4) {
        let sx = cx + rect.w * (0.06 + i as f32 * 0.045);
        let sy0 = ey - rect.h * p.brow_height + i as f32 * 2.0;
        draw_line(
            sx,
            sy0,
            sx + rect.w * 0.05,
            sy0 + rect.h * 0.08,
            1.6,
            desat(hex(0xDFC7B6), sat * 0.5),
        );
    }
    if wear.veteran_mark {
        draw_circle(
            rect.x + rect.w * 0.10,
            rect.y + rect.h * 0.10,
            3.0,
            desat(hex(0xC9A860), sat),
        );
    }
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.0, hex(0x2E3235));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_26_sliders() {
        assert_eq!(SLIDER_DEFS.len(), 26);
        for (i, d) in SLIDER_DEFS.iter().enumerate() {
            assert_eq!(d.index, i);
            assert!(d.limit == 0.65 || d.limit == 0.70);
        }
    }

    #[test]
    fn clamp_enforces_limits() {
        let mut s = FaceSliders {
            values: [5.0; SLIDER_COUNT],
        };
        s.clamp_all();
        for (i, d) in SLIDER_DEFS.iter().enumerate() {
            assert!((s.values[i] - d.limit).abs() < 1e-6);
        }
    }

    #[test]
    fn json_round_trip() {
        let a = FaceSliders::from_seed(42);
        let b = FaceSliders::from_json_value(&a.to_json_value()).unwrap();
        for i in 0..SLIDER_COUNT {
            assert!((a.values[i] - b.values[i]).abs() < 1e-5);
        }
    }

    #[test]
    fn nan_and_head_start() {
        let mut s = FaceSliders::default();
        s.set(2, f32::NAN);
        assert_eq!(s.get(2), 0.0);
        let hs = favoured_ribbon_head_start(Some(RibbonKind::Rifle));
        assert_eq!(hs[RibbonKind::Rifle.index()], 2);
        assert_eq!(hs.iter().sum::<u16>(), 2);
    }

    #[test]
    fn eyes_at_one_third() {
        let p = compute_head_proportions(&FaceSliders::from_seed(7));
        assert!((p.eye_line_frac - (1.0 / 3.0)).abs() < 1e-6);
    }

    #[test]
    fn seed_deterministic() {
        assert_eq!(FaceSliders::from_seed(11), FaceSliders::from_seed(11));
    }

    #[test]
    fn groups_exact() {
        assert_eq!(SLIDER_DEFS[0].group, "Head shape");
        assert_eq!(SLIDER_DEFS[4].group, "Brow and eyes");
        assert_eq!(SLIDER_DEFS[8].group, "Nose");
        assert_eq!(SLIDER_DEFS[12].group, "Mouth and lips");
        assert_eq!(SLIDER_DEFS[16].group, "Jaw and chin");
        assert_eq!(SLIDER_DEFS[20].group, "Cheeks and ears");
        assert_eq!(SLIDER_DEFS[24].group, "Whole head");
    }

    #[test]
    fn keys_match_repo_if_present() {
        let Ok(raw) = std::fs::read_to_string("source_assets/blender/soldier/head/sliders.json")
        else {
            return;
        };
        let doc: Value = serde_json::from_str(&raw).unwrap();
        let arr = doc.get("sliders").and_then(Value::as_array).unwrap();
        assert_eq!(arr.len(), SLIDER_COUNT);
        for (i, item) in arr.iter().enumerate() {
            assert_eq!(
                item.get("key").and_then(Value::as_str).unwrap_or(""),
                SLIDER_DEFS[i].key
            );
            let lim = item.get("limit_pos").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            assert!((lim - SLIDER_DEFS[i].limit).abs() < 1e-5);
        }
    }
}
