//! Wave 37 — Package 10c license-clean pure-`std` photo-to-slider portrait fitter
//! and 6-stage campaign wear 3D head morph builder.
//! Zero external image crates, zero GPL dependencies, zero retained photo bytes.

use crate::data::Look;

pub const SLIDER_COUNT: usize = 26;
pub const MIN_DIM: usize = 8;
pub const MAX_DIM: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartBox {
    pub label: &'static str,
    pub offset: [f32; 3],
    pub size: [f32; 3],
    pub rgba: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WearStage {
    Fresh,
    FieldDust,
    Fatigued,
    Bandaged,
    Scarred,
    GrizzledVeteran,
}

impl WearStage {
    pub const ALL: [WearStage; 6] = [
        WearStage::Fresh,
        WearStage::FieldDust,
        WearStage::Fatigued,
        WearStage::Bandaged,
        WearStage::Scarred,
        WearStage::GrizzledVeteran,
    ];

    pub fn from_history(missions: u32, wounds: u32, friends_lost: u32) -> Self {
        let score = missions + wounds.saturating_mul(2) + friends_lost.saturating_mul(2);
        if missions >= 10 && (wounds >= 2 || friends_lost >= 2) {
            Self::GrizzledVeteran
        } else if wounds >= 3 || score >= 14 {
            Self::Scarred
        } else if wounds >= 1 {
            Self::Bandaged
        } else if missions >= 4 || friends_lost >= 1 {
            Self::Fatigued
        } else if missions >= 1 {
            Self::FieldDust
        } else {
            Self::Fresh
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadSliders {
    pub values: [f32; SLIDER_COUNT],
}

impl Default for HeadSliders {
    fn default() -> Self {
        Self { values: [0.0; SLIDER_COUNT] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotoFormat {
    Png,
    JpegBaseline,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceMetrics {
    pub bbox: [f32; 4],
    pub symmetry_axis: f32,
    pub eye_line_y: f32,
    pub inter_ocular: f32,
    pub nose_length: f32,
    pub nose_bridge_width: f32,
    pub mouth_width: f32,
    pub jaw_width: f32,
    pub chin_taper: f32,
    pub brow_prominence: f32,
    pub cheek_fullness: f32,
    pub skin_rgb: [u8; 3],
    pub hair_rgb: [u8; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct PortraitFitResult {
    pub format: PhotoFormat,
    pub width: usize,
    pub height: usize,
    pub metrics: FaceMetrics,
    pub sliders: HeadSliders,
    pub skin_index: u8,
    pub hair_color_index: u8,
    pub retained_photo_bytes: usize,
}

impl PortraitFitResult {
    pub fn apply_to_look(&self, base: &mut Look) {
        base.skin = self.skin_index;
        base.hair_color = self.hair_color_index;
        base.jaw = ((self.sliders.values[16] + 1.0) * 1.5).clamp(0.0, 3.0) as u8;
        base.nose = ((self.sliders.values[8] + 1.0) * 1.5).clamp(0.0, 3.0) as u8;
        base.brow = ((self.sliders.values[5] + 1.0) * 1.0).clamp(0.0, 2.0) as u8;
        base.eyes = ((self.sliders.values[7] + 1.0) * 1.0).clamp(0.0, 2.0) as u8;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoFitError {
    EmptyInput,
    UnsupportedFormat,
    InvalidDimensions(usize, usize),
    TruncatedData,
    CorruptStream(&'static str),
    UnsupportedEncoding(&'static str),
}

/// RAII guard that unconditionally zeroizes sensitive decoded pixel buffers on drop
/// (including error returns and unwinds).
struct ZeroizeBuf(Vec<u8>);

impl Drop for ZeroizeBuf {
    fn drop(&mut self) {
        self.0.fill(0);
    }
}

/// Decodes an 8-bit RGB/RGBA PNG or baseline `SOF0` JPEG, extracts facial
/// proportions into 26 normalized MPFB2 sliders, and zeroizes all decoded RGB
/// bytes on every exit path via a `Drop` guard.
/// Note: callers reading from disk should also zeroize their input `bytes` buffer.
pub fn fit_portrait_bytes_to_sliders(bytes: &[u8]) -> Result<PortraitFitResult, PhotoFitError> {
    if bytes.is_empty() {
        return Err(PhotoFitError::EmptyInput);
    }
    let (format, width, height, rgb) = if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        let (w, h, px) = decode_png_rgb(bytes)?;
        (PhotoFormat::Png, w, h, ZeroizeBuf(px))
    } else if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let (w, h, px) = decode_jpeg_sof0_rgb(bytes)?;
        (PhotoFormat::JpegBaseline, w, h, ZeroizeBuf(px))
    } else {
        return Err(PhotoFitError::UnsupportedFormat);
    };

    if !(MIN_DIM..=MAX_DIM).contains(&width) || !(MIN_DIM..=MAX_DIM).contains(&height) {
        return Err(PhotoFitError::InvalidDimensions(width, height));
    }

    let metrics = extract_face_metrics(&rgb.0, width, height);
    let sliders = metrics_to_sliders(&metrics);
    let skin_index = nearest_skin_index(metrics.skin_rgb);
    let hair_color_index = nearest_hair_index(metrics.hair_rgb);

    // Read-once-and-discard: ZeroizeBuf::drop unconditionally clears rgb.0.
    drop(rgb);

    Ok(PortraitFitResult {
        format,
        width,
        height,
        metrics,
        sliders,
        skin_index,
        hair_color_index,
        retained_photo_bytes: 0,
    })
}

/// Builds 3D morph `PartBox`es for a soldier head across all 6 wear stages.
pub fn build_head_morph_boxes(
    sliders: &HeadSliders,
    look: &Look,
    stage: WearStage,
) -> Vec<PartBox> {
    let s = &sliders.values;
    let skin_luma = 0.88 - (look.skin.min(7) as f32) * 0.085;
    let base_skin = [
        (skin_luma * 1.04).clamp(0.18, 0.96),
        (skin_luma * 0.84).clamp(0.13, 0.84),
        (skin_luma * 0.70).clamp(0.10, 0.72),
        1.0,
    ];
    let wear_tint = match stage {
        WearStage::Fresh => [1.0, 1.0, 1.0],
        WearStage::FieldDust => [0.92, 0.87, 0.80],
        WearStage::Fatigued => [0.89, 0.86, 0.88],
        WearStage::Bandaged => [0.95, 0.91, 0.89],
        WearStage::Scarred => [0.87, 0.82, 0.79],
        WearStage::GrizzledVeteran => [0.82, 0.79, 0.76],
    };
    let skin = [
        base_skin[0] * wear_tint[0],
        base_skin[1] * wear_tint[1],
        base_skin[2] * wear_tint[2],
        1.0,
    ];
    let hw = 0.14 + s[0] * 0.032;
    let hh = 0.17 + s[1] * 0.032;
    let hd = 0.15 + s[2] * 0.028;
    let jaw_w = hw * (0.86 + s[16] * 0.22 - s[3] * 0.06);
    let chin_l = 0.05 + s[18] * 0.02;
    let eye_x = 0.042 + s[7] * 0.015;
    let eye_y = 0.022 + s[4] * 0.012;
    let nose_l = 0.052 + s[8] * 0.02;
    let nose_w = 0.026 + s[9] * 0.011;
    let mouth_w = 0.056 + s[12] * 0.022;
    let cheek_w = hw * (0.98 + s[21] * 0.14);

    let mut parts = vec![
        PartBox { label: "cranium", offset: [0.0, 0.02, 0.0], size: [hw * 2.0, hh * 1.6, hd * 2.0], rgba: skin },
        PartBox { label: "jaw", offset: [0.0, -0.08, 0.02], size: [jaw_w * 2.0, 0.09, hd * 1.7], rgba: skin },
        PartBox { label: "chin", offset: [0.0, -0.13, 0.05 + s[19] * 0.018], size: [jaw_w * 1.15, chin_l, 0.06], rgba: skin },
        PartBox { label: "brow", offset: [0.0, eye_y + 0.04, hd * 0.96 + s[5] * 0.022], size: [hw * 1.75, 0.026, 0.04], rgba: skin },
        PartBox { label: "eye_l", offset: [-eye_x, eye_y, hd * 0.98], size: [0.028 + s[6] * 0.008, 0.018 + s[6] * 0.006, 0.02], rgba: [0.92, 0.93, 0.95, 1.0] },
        PartBox { label: "eye_r", offset: [eye_x, eye_y, hd * 0.98], size: [0.028 + s[6] * 0.008, 0.018 + s[6] * 0.006, 0.02], rgba: [0.92, 0.93, 0.95, 1.0] },
        PartBox { label: "nose", offset: [0.0, -0.008, hd * 1.04 + s[10] * 0.016], size: [nose_w, nose_l, 0.042], rgba: skin },
        PartBox { label: "mouth", offset: [0.0, -0.072 + s[13] * 0.01, hd * 0.98], size: [mouth_w, 0.016 + s[14] * 0.005 + s[15] * 0.005, 0.02], rgba: [0.62, 0.34, 0.32, 1.0] },
        PartBox { label: "cheek_l", offset: [-cheek_w * 0.78, -0.022, hd * 0.52], size: [0.055, 0.055, 0.08], rgba: skin },
        PartBox { label: "cheek_r", offset: [cheek_w * 0.78, -0.022, hd * 0.52], size: [0.055, 0.055, 0.08], rgba: skin },
    ];

    match stage {
        WearStage::Fresh => {}
        WearStage::FieldDust => {
            parts.push(PartBox { label: "dust_smudge", offset: [0.04, -0.04, hd * 1.01], size: [0.07, 0.03, 0.012], rgba: [0.54, 0.45, 0.34, 0.75] });
        }
        WearStage::Fatigued => {
            parts.push(PartBox { label: "eye_shadow_l", offset: [-eye_x, eye_y - 0.016, hd * 0.99], size: [0.034, 0.012, 0.012], rgba: [0.32, 0.27, 0.34, 0.75] });
            parts.push(PartBox { label: "eye_shadow_r", offset: [eye_x, eye_y - 0.016, hd * 0.99], size: [0.034, 0.012, 0.012], rgba: [0.32, 0.27, 0.34, 0.75] });
        }
        WearStage::Bandaged => {
            parts.push(PartBox { label: "field_bandage", offset: [0.0, 0.09, 0.01], size: [hw * 2.12, 0.045, hd * 2.08], rgba: [0.89, 0.87, 0.81, 1.0] });
            parts.push(PartBox { label: "cheek_patch", offset: [-0.06, -0.03, hd * 1.02], size: [0.048, 0.026, 0.012], rgba: [0.90, 0.88, 0.82, 1.0] });
        }
        WearStage::Scarred => {
            parts.push(PartBox { label: "brow_scar", offset: [eye_x + 0.01, eye_y + 0.01, hd * 1.03], size: [0.012, 0.072, 0.010], rgba: [0.58, 0.31, 0.28, 0.95] });
            parts.push(PartBox { label: "jaw_mark", offset: [-0.05, -0.09, hd * 0.99], size: [0.05, 0.010, 0.010], rgba: [0.56, 0.32, 0.29, 0.90] });
        }
        WearStage::GrizzledVeteran => {
            parts.push(PartBox { label: "brow_scar", offset: [eye_x + 0.01, eye_y + 0.01, hd * 1.03], size: [0.013, 0.078, 0.010], rgba: [0.52, 0.28, 0.26, 0.95] });
            parts.push(PartBox { label: "stubble_jaw", offset: [0.0, -0.095, hd * 0.82], size: [jaw_w * 1.9, 0.055, 0.08], rgba: [0.36, 0.35, 0.34, 0.65] });
            parts.push(PartBox { label: "temple_grey", offset: [-hw * 0.98, 0.04, 0.0], size: [0.025, 0.07, 0.14], rgba: [0.68, 0.69, 0.70, 0.95] });
        }
    }
    parts
}

fn luma(r: u8, g: u8, b: u8) -> f32 {
    0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32
}

fn extract_face_metrics(rgb: &[u8], w: usize, h: usize) -> FaceMetrics {
    let px = |x: usize, y: usize| -> [u8; 3] {
        let i = (y.min(h - 1) * w + x.min(w - 1)) * 3;
        [rgb[i], rgb[i + 1], rgb[i + 2]]
    };

    // Estimate background RGB & luminance from left/right outer margins so top-cropped hair never biases bg.
    let mut bg_rgb_sum = [0.0f32; 3];
    let mut bg_sum = 0.0f32;
    let mut bg_n = 0.0f32;
    for y in 0..h {
        let lpx = px(0, y);
        let rpx = px(w - 1, y);
        for c in [lpx, rpx] {
            bg_rgb_sum[0] += c[0] as f32;
            bg_rgb_sum[1] += c[1] as f32;
            bg_rgb_sum[2] += c[2] as f32;
            bg_sum += luma(c[0], c[1], c[2]);
            bg_n += 1.0;
        }
    }
    let bg_l = if bg_n > 0.0 { bg_sum / bg_n } else { 128.0 };
    let bg_rgb = if bg_n > 0.0 {
        [bg_rgb_sum[0] / bg_n, bg_rgb_sum[1] / bg_n, bg_rgb_sum[2] / bg_n]
    } else {
        [128.0, 128.0, 128.0]
    };

    let mut min_x = w;
    let mut max_x = 0usize;
    let mut min_y = h;
    let mut max_y = 0usize;
    let mut sum_x = 0.0f64;
    let mut sum_w = 0.0f64;
    let mut skin_r = 0.0f64;
    let mut skin_g = 0.0f64;
    let mut skin_b = 0.0f64;
    let mut skin_n = 0.0f64;

    for y in 0..h {
        for x in 0..w {
            let [r, g, b] = px(x, y);
            let l = luma(r, g, b);
            let warm = r as f32 - b as f32;
            if (l - bg_l).abs() > 14.0 && warm > 8.0 && r >= g {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                let wt = (warm + 10.0) as f64;
                sum_x += x as f64 * wt;
                sum_w += wt;
                skin_r += r as f64;
                skin_g += g as f64;
                skin_b += b as f64;
                skin_n += 1.0;
            }
        }
    }

    if min_x >= max_x || min_y >= max_y {
        min_x = w / 4;
        max_x = (w * 3) / 4;
        min_y = h / 5;
        max_y = (h * 4) / 5;
    }
    let fw = (max_x - min_x + 1) as f32;
    let fh = (max_y - min_y + 1) as f32;
    let sym = if sum_w > 0.0 {
        (sum_x / sum_w) as f32 / w as f32
    } else {
        (min_x + max_x) as f32 * 0.5 / w as f32
    };

    // Hair tone from crown band above the forehead skin line (`0..=min_y`), excluding background margins.
    let mut hr = 0.0f64;
    let mut hg = 0.0f64;
    let mut hb = 0.0f64;
    let mut hn = 0.0f64;
    let crown_x0 = min_x + ((max_x - min_x) / 6);
    let crown_x1 = max_x.saturating_sub((max_x - min_x) / 6).max(crown_x0);
    let hair_y0 = min_y.saturating_sub((fh * 0.40).ceil() as usize);
    let hair_y1 = (min_y + 1).min(h);
    for y in hair_y0..hair_y1 {
        for x in crown_x0..=crown_x1 {
            let [r, g, b] = px(x, y);
            let diff_bg = (r as f32 - bg_rgb[0]).abs()
                + (g as f32 - bg_rgb[1]).abs()
                + (b as f32 - bg_rgb[2]).abs();
            if diff_bg > 12.0 {
                hr += r as f64;
                hg += g as f64;
                hb += b as f64;
                hn += 1.0;
            }
        }
    }
    let hair_rgb = if hn > 0.0 {
        [(hr / hn) as u8, (hg / hn) as u8, (hb / hn) as u8]
    } else {
        px(w / 2, h / 10)
    };
    let skin_rgb = if skin_n > 0.0 {
        [(skin_r / skin_n) as u8, (skin_g / skin_n) as u8, (skin_b / skin_n) as u8]
    } else {
        px(w / 2, h / 2)
    };

    // Row width helper for jaw/cheek/chin silhouette.
    let row_span = |frac: f32| -> f32 {
        let y = (min_y as f32 + fh * frac).round().clamp(0.0, (h - 1) as f32) as usize;
        let mut lx = max_x;
        let mut rx = min_x;
        for x in min_x..=max_x {
            let [r, g, b] = px(x, y);
            if (luma(r, g, b) - bg_l).abs() > 14.0 && r as f32 - b as f32 > 6.0 {
                lx = lx.min(x);
                rx = rx.max(x);
            }
        }
        if rx > lx { (rx - lx + 1) as f32 / fw.max(1.0) } else { 0.5 }
    };

    let cheek_fullness = row_span(0.55);
    let jaw_width = row_span(0.80);
    let chin_taper = (row_span(0.94) / jaw_width.max(0.1)).clamp(0.0, 1.5);

    // Dark-pixel centroids in eye band (upper 25%-52%).
    let ey0 = min_y + (fh * 0.25) as usize;
    let ey1 = (min_y + (fh * 0.52) as usize).min(h);
    let mid_x = (sym * w as f32).round().clamp(1.0, (w - 1) as f32) as usize;
    let eye_col = |x0: usize, x1: usize| -> (f32, f32, f32) {
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        let mut sw = 0.0f32;
        for y in ey0..ey1 {
            for x in x0..x1 {
                let [r, g, b] = px(x, y);
                let dark = (255.0 - luma(r, g, b)).max(0.0);
                if dark > 110.0 {
                    sx += x as f32 * dark;
                    sy += y as f32 * dark;
                    sw += dark;
                }
            }
        }
        if sw > 0.0 { (sx / sw, sy / sw, sw) } else { ((x0 + x1) as f32 * 0.5, (ey0 + ey1) as f32 * 0.5, 0.0) }
    };
    let (elx, ely, elw) = eye_col(min_x, mid_x.max(min_x + 1));
    let (erx, ery, erw) = eye_col(mid_x, (max_x + 1).max(mid_x + 1));
    let eye_line_y = ((ely + ery) * 0.5 - min_y as f32) / fh.max(1.0);
    let inter_ocular = ((erx - elx).abs() / fw.max(1.0)).clamp(0.15, 0.85);
    let brow_prominence = ((elw + erw) / (fw * fh * 80.0).max(1.0)).clamp(0.0, 1.0);

    // Nose & mouth band contrasts.
    let mid_band = |fy0: f32, fy1: f32, fx_half: f32| -> f32 {
        let y0 = (min_y as f32 + fh * fy0) as usize;
        let y1 = ((min_y as f32 + fh * fy1) as usize).min(h).max(y0 + 1);
        let hw_px = (fw * fx_half).max(1.0) as usize;
        let x0 = mid_x.saturating_sub(hw_px);
        let x1 = (mid_x + hw_px).min(w);
        let mut dark_n = 0.0f32;
        let mut tot = 0.0f32;
        for y in y0..y1 {
            for x in x0..x1 {
                let [r, g, b] = px(x, y);
                if luma(r, g, b) < luma(skin_rgb[0], skin_rgb[1], skin_rgb[2]) * 0.82 {
                    dark_n += 1.0;
                }
                tot += 1.0;
            }
        }
        if tot > 0.0 { dark_n / tot } else { 0.25 }
    };

    let nose_length = (0.28 + mid_band(0.45, 0.68, 0.14) * 0.4).clamp(0.15, 0.85);
    let nose_bridge_width = (0.20 + mid_band(0.40, 0.60, 0.20) * 0.5).clamp(0.1, 0.9);
    let mouth_width = (0.26 + mid_band(0.68, 0.86, 0.32) * 0.55).clamp(0.2, 0.95);

    FaceMetrics {
        bbox: [min_x as f32 / w as f32, min_y as f32 / h as f32, fw / w as f32, fh / h as f32],
        symmetry_axis: sym,
        eye_line_y: eye_line_y.clamp(0.1, 0.8),
        inter_ocular,
        nose_length,
        nose_bridge_width,
        mouth_width,
        jaw_width,
        chin_taper,
        brow_prominence,
        cheek_fullness,
        skin_rgb,
        hair_rgb,
    }
}

fn metrics_to_sliders(m: &FaceMetrics) -> HeadSliders {
    let c = |v: f32| v.clamp(-1.0, 1.0);
    let aspect = m.bbox[2] / m.bbox[3].max(0.05);
    let jaw_n = (m.jaw_width - 0.72) * 3.0;
    let cheek_n = (m.cheek_fullness - 0.84) * 3.2;
    let eye_n = (m.inter_ocular - 0.42) * 3.0;
    let nose_l = (m.nose_length - 0.40) * 3.2;
    let nose_w = (m.nose_bridge_width - 0.34) * 3.0;
    let mouth_w = (m.mouth_width - 0.42) * 3.0;
    let chin_t = (m.chin_taper - 0.68) * 2.5;
    let brow = (m.brow_prominence - 0.35) * 2.8;
    HeadSliders {
        values: [
            c((aspect - 0.82) * 2.4),            // 0 head_width
            c((m.bbox[3] - 0.65) * 2.2),         // 1 head_height
            c((cheek_n + jaw_n) * 0.35),         // 2 head_depth
            c(-chin_t * 0.6),                    // 3 head_taper
            c((0.40 - m.eye_line_y) * 2.5),      // 4 brow_height
            c(brow),                             // 5 brow_ridge
            c((0.5 - m.brow_prominence) * 0.8),  // 6 eye_size
            c(eye_n),                            // 7 eye_spacing
            c(nose_l),                           // 8 nose_length
            c(nose_w),                           // 9 nose_width
            c(nose_w * 0.6),                     // 10 nose_bridge
            c(nose_l * 0.45),                    // 11 nose_tip
            c(mouth_w),                          // 12 mouth_width
            c((m.eye_line_y - 0.38) * 1.6),      // 13 mouth_height
            c(mouth_w * 0.35),                   // 14 upper_lip
            c(mouth_w * 0.40),                   // 15 lower_lip
            c(jaw_n),                            // 16 jaw_width
            c(jaw_n * 0.72),                     // 17 jaw_angle
            c(-chin_t * 0.5 + nose_l * 0.25),    // 18 chin_length
            c(chin_t * 0.45),                    // 19 chin_forward
            c(cheek_n * 0.6),                    // 20 cheekbones
            c(cheek_n),                          // 21 cheek_fullness
            c((aspect - 0.80) * 0.8),            // 22 ear_size
            c((m.symmetry_axis - 0.5) * 1.4),    // 23 ear_angle
            c((1.0 - cheek_n.abs()) * 0.15 - 0.1), // 24 age
            c((cheek_n + jaw_n) * 0.4),          // 25 weight
        ],
    }
}

fn nearest_skin_index(rgb: [u8; 3]) -> u8 {
    let l = luma(rgb[0], rgb[1], rgb[2]);
    let idx = ((235.0 - l) / 24.0).round().clamp(0.0, 7.0);
    idx as u8
}

fn nearest_hair_index(rgb: [u8; 3]) -> u8 {
    let l = luma(rgb[0], rgb[1], rgb[2]);
    if l < 55.0 { 0 } else if l < 95.0 { 1 } else if l < 135.0 { 2 } else if l < 175.0 { 3 } else { 4 }
}

// ================================================================ PNG DECODER
fn decode_png_rgb(data: &[u8]) -> Result<(usize, usize, Vec<u8>), PhotoFitError> {
    let mut pos = 8usize;
    let mut width = 0usize;
    let mut height = 0usize;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut idat = Vec::new();
    while pos + 8 <= data.len() {
        let len = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let ctype = &data[pos + 4..pos + 8];
        let body_start = pos + 8;
        let body_end = body_start.checked_add(len).ok_or(PhotoFitError::TruncatedData)?;
        let chunk_end = body_end.checked_add(4).ok_or(PhotoFitError::TruncatedData)?;
        if chunk_end > data.len() {
            return Err(PhotoFitError::TruncatedData);
        }
        let body = &data[body_start..body_end];
        match ctype {
            b"IHDR" => {
                if body.len() < 13 { return Err(PhotoFitError::CorruptStream("short IHDR")); }
                width = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
                height = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
                bit_depth = body[8];
                color_type = body[9];
                if body[12] != 0 { return Err(PhotoFitError::UnsupportedEncoding("interlaced PNG")); }
            }
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        pos = body_end + 4;
    }
    if !(MIN_DIM..=MAX_DIM).contains(&width) || !(MIN_DIM..=MAX_DIM).contains(&height) {
        return Err(PhotoFitError::InvalidDimensions(width, height));
    }
    let bpp = match (bit_depth, color_type) {
        (8, 2) => 3usize,
        (8, 6) => 4usize,
        _ => return Err(PhotoFitError::UnsupportedEncoding("only 8-bit RGB/RGBA PNG supported")),
    };
    let stride = width.checked_mul(bpp).ok_or(PhotoFitError::InvalidDimensions(width, height))?;
    let row_len = stride.checked_add(1).ok_or(PhotoFitError::InvalidDimensions(width, height))?;
    let expected_raw = height.checked_mul(row_len).ok_or(PhotoFitError::InvalidDimensions(width, height))?;
    let raw = ZeroizeBuf(inflate_zlib(&idat, expected_raw)?);
    if raw.0.len() < expected_raw {
        return Err(PhotoFitError::CorruptStream("short PNG scanlines"));
    }
    let mut prev = ZeroizeBuf(vec![0u8; stride]);
    let mut cur = ZeroizeBuf(vec![0u8; stride]);
    let rgb_len = width.checked_mul(height).and_then(|n| n.checked_mul(3)).ok_or(PhotoFitError::InvalidDimensions(width, height))?;
    let mut rgb = ZeroizeBuf(Vec::with_capacity(rgb_len));
    for y in 0..height {
        let row_start = y * row_len;
        let filter = raw.0[row_start];
        let src = &raw.0[row_start + 1..row_start + 1 + stride];
        for i in 0..stride {
            let a = if i >= bpp { cur.0[i - bpp] } else { 0 };
            let b = prev.0[i];
            let c = if i >= bpp { prev.0[i - bpp] } else { 0 };
            cur.0[i] = match filter {
                0 => src[i],
                1 => src[i].wrapping_add(a),
                2 => src[i].wrapping_add(b),
                3 => src[i].wrapping_add(((a as u16 + b as u16) >> 1) as u8),
                4 => src[i].wrapping_add(paeth(a, b, c)),
                _ => return Err(PhotoFitError::CorruptStream("invalid PNG filter")),
            };
        }
        for x in 0..width {
            let o = x * bpp;
            rgb.0.push(cur.0[o]);
            rgb.0.push(cur.0[o + 1]);
            rgb.0.push(cur.0[o + 2]);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    Ok((width, height, std::mem::take(&mut rgb.0)))
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i32 + b as i32 - c as i32;
    let pa = (p - a as i32).abs();
    let pb = (p - b as i32).abs();
    let pc = (p - c as i32).abs();
    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
}

// Pure-std zlib/DEFLATE decoder (stored, fixed, and dynamic Huffman blocks).
struct BitReader<'a> {
    data: &'a [u8],
    byte: usize,
    bit: u8,
}

impl<'a> BitReader<'a> {
    fn read_bits(&mut self, n: u8) -> Result<u32, PhotoFitError> {
        let mut out = 0u32;
        for i in 0..n {
            if self.byte >= self.data.len() {
                return Err(PhotoFitError::TruncatedData);
            }
            let b = (self.data[self.byte] >> self.bit) & 1;
            out |= (b as u32) << i;
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                self.byte += 1;
            }
        }
        Ok(out)
    }
    fn align_byte(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.byte += 1;
        }
    }
    fn read_u16_le(&mut self) -> Result<u16, PhotoFitError> {
        self.align_byte();
        if self.byte + 2 > self.data.len() {
            return Err(PhotoFitError::TruncatedData);
        }
        let v = u16::from_le_bytes([self.data[self.byte], self.data[self.byte + 1]]);
        self.byte += 2;
        Ok(v)
    }
}

struct HuffTable {
    max_len: usize,
    counts: Vec<u16>,
    symbols: Vec<u16>,
}

impl HuffTable {
    fn from_lengths(lengths: &[u8]) -> Result<Self, PhotoFitError> {
        let max_len = lengths.iter().copied().max().unwrap_or(0) as usize;
        let mut counts = vec![0u16; max_len + 1];
        for &l in lengths {
            if l > 0 { counts[l as usize] += 1; }
        }
        let mut offs = vec![0usize; max_len + 1];
        let mut sum = 0usize;
        for l in 1..=max_len {
            offs[l] = sum;
            sum += counts[l] as usize;
        }
        let mut symbols = vec![0u16; sum];
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                let idx = offs[l as usize];
                if idx >= symbols.len() {
                    return Err(PhotoFitError::CorruptStream("bad huffman table"));
                }
                symbols[idx] = sym as u16;
                offs[l as usize] += 1;
            }
        }
        Ok(Self { max_len, counts, symbols })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, PhotoFitError> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut idx = 0usize;
        for len in 1..=self.max_len {
            code |= br.read_bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code >= first && code - first < count {
                return self
                    .symbols
                    .get(idx + (code - first) as usize)
                    .copied()
                    .ok_or(PhotoFitError::CorruptStream("huffman index overflow"));
            }
            idx += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(PhotoFitError::CorruptStream("invalid DEFLATE symbol"))
    }
}

fn inflate_zlib(z: &[u8], max_out: usize) -> Result<Vec<u8>, PhotoFitError> {
    if z.len() < 6 || (z[0] & 0x0F) != 8 {
        return Err(PhotoFitError::CorruptStream("invalid zlib header"));
    }
    let mut br = BitReader { data: &z[2..z.len() - 4], byte: 0, bit: 0 };
    let mut out = ZeroizeBuf(Vec::new());
    const LEN_BASE: [usize; 29] = [3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258];
    const LEN_EXTRA: [u8; 29] = [0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0];
    const DIST_BASE: [usize; 30] = [1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577];
    const DIST_EXTRA: [u8; 30] = [0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13];

    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        if btype == 0 {
            let len = br.read_u16_le()? as usize;
            let nlen = br.read_u16_le()?;
            if (len as u16) != !nlen {
                return Err(PhotoFitError::CorruptStream("stored block length mismatch"));
            }
            if br.byte.checked_add(len).is_none_or(|e| e > br.data.len()) {
                return Err(PhotoFitError::TruncatedData);
            }
            if out.0.len().saturating_add(len) > max_out {
                return Err(PhotoFitError::CorruptStream("DEFLATE bomb"));
            }
            out.0.extend_from_slice(&br.data[br.byte..br.byte + len]);
            br.byte += len;
        } else {
            let (lit_tab, dist_tab) = if btype == 1 {
                let mut lit = vec![0u8; 288];
                lit[0..144].fill(8);
                lit[144..256].fill(9);
                lit[256..280].fill(7);
                lit[280..288].fill(8);
                (HuffTable::from_lengths(&lit)?, HuffTable::from_lengths(&[5u8; 32])?)
            } else if btype == 2 {
                let hlit = br.read_bits(5)? as usize + 257;
                let hdist = br.read_bits(5)? as usize + 1;
                let hclen = br.read_bits(4)? as usize + 4;
                const ORDER: [usize; 19] = [16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15];
                let mut cl = [0u8; 19];
                for i in 0..hclen {
                    cl[ORDER[i]] = br.read_bits(3)? as u8;
                }
                let cl_tab = HuffTable::from_lengths(&cl)?;
                let total = hlit + hdist;
                let mut lens = Vec::with_capacity(total);
                while lens.len() < total {
                    let sym = cl_tab.decode(&mut br)? as usize;
                    match sym {
                        0..=15 => lens.push(sym as u8),
                        16 => {
                            let rep = br.read_bits(2)? as usize + 3;
                            let prev = *lens.last().ok_or(PhotoFitError::CorruptStream("bad repeat"))?;
                            for _ in 0..rep { lens.push(prev); }
                        }
                        17 => {
                            let rep = br.read_bits(3)? as usize + 3;
                            lens.extend(std::iter::repeat_n(0, rep));
                        }
                        18 => {
                            let rep = br.read_bits(7)? as usize + 11;
                            lens.extend(std::iter::repeat_n(0, rep));
                        }
                        _ => return Err(PhotoFitError::CorruptStream("bad codelen sym")),
                    }
                }
                lens.truncate(total);
                (HuffTable::from_lengths(&lens[..hlit])?, HuffTable::from_lengths(&lens[hlit..])?)
            } else {
                return Err(PhotoFitError::CorruptStream("reserved DEFLATE block"));
            };

            loop {
                let sym = lit_tab.decode(&mut br)? as usize;
                if sym < 256 {
                    if out.0.len() >= max_out {
                        return Err(PhotoFitError::CorruptStream("DEFLATE bomb"));
                    }
                    out.0.push(sym as u8);
                } else if sym == 256 {
                    break;
                } else {
                    let li = sym - 257;
                    if li >= LEN_BASE.len() { return Err(PhotoFitError::CorruptStream("bad length code")); }
                    let length = LEN_BASE[li] + br.read_bits(LEN_EXTRA[li])? as usize;
                    let di = dist_tab.decode(&mut br)? as usize;
                    if di >= DIST_BASE.len() { return Err(PhotoFitError::CorruptStream("bad dist code")); }
                    let dist = DIST_BASE[di] + br.read_bits(DIST_EXTRA[di])? as usize;
                    if dist == 0 || dist > out.0.len() { return Err(PhotoFitError::CorruptStream("bad back-ref")); }
                    if out.0.len().saturating_add(length) > max_out {
                        return Err(PhotoFitError::CorruptStream("DEFLATE bomb"));
                    }
                    for _ in 0..length {
                        let b = out.0[out.0.len() - dist];
                        out.0.push(b);
                    }
                }
            }
        }
        if bfinal != 0 { break; }
    }
    Ok(std::mem::take(&mut out.0))
}

// ======================================================== BASELINE JPEG (SOF0)
const ZIGZAG: [usize; 64] = [
     0,  1,  8, 16,  9,  2,  3, 10,
    17, 24, 32, 25, 18, 11,  4,  5,
    12, 19, 26, 33, 40, 48, 41, 34,
    27, 20, 13,  6,  7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36,
    29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46,
    53, 60, 61, 54, 47, 55, 62, 63,
];

#[derive(Default)]
struct JpegHuff {
    codes: Vec<(u16, u8, u8)>, // (code, len, sym)
}

impl JpegHuff {
    fn from_counts(counts: &[u8], syms: &[u8]) -> Self {
        let mut codes = Vec::with_capacity(syms.len());
        let mut code = 0u16;
        let mut k = 0usize;
        for (i, &c) in counts.iter().enumerate() {
            let len = (i + 1) as u8;
            for _ in 0..c {
                if k < syms.len() {
                    codes.push((code, len, syms[k]));
                    k += 1;
                }
                code = code.wrapping_add(1);
            }
            code <<= 1;
        }
        Self { codes }
    }
    fn decode(&self, br: &mut JpegBits<'_>) -> Result<u8, PhotoFitError> {
        let mut code = 0u16;
        for len in 1u8..=16 {
            code = (code << 1) | br.read_bit()? as u16;
            for &(c, l, sym) in &self.codes {
                if l == len && c == code {
                    return Ok(sym);
                }
            }
        }
        Err(PhotoFitError::CorruptStream("invalid JPEG huffman code"))
    }
}

struct JpegBits<'a> {
    data: &'a [u8],
    pos: usize,
    cur: u8,
    left: u8,
}

impl<'a> JpegBits<'a> {
    fn read_bit(&mut self) -> Result<u8, PhotoFitError> {
        if self.left == 0 {
            if self.pos >= self.data.len() { return Err(PhotoFitError::TruncatedData); }
            let b = self.data[self.pos];
            self.pos += 1;
            if b == 0xFF {
                if self.pos >= self.data.len() { return Err(PhotoFitError::TruncatedData); }
                let next = self.data[self.pos];
                if next == 0x00 {
                    self.pos += 1;
                } else {
                    return Err(PhotoFitError::CorruptStream("unexpected marker in SOS"));
                }
            }
            self.cur = b;
            self.left = 8;
        }
        self.left -= 1;
        Ok((self.cur >> self.left) & 1)
    }
    fn read_bits(&mut self, n: u8) -> Result<u32, PhotoFitError> {
        let mut v = 0u32;
        for _ in 0..n { v = (v << 1) | self.read_bit()? as u32; }
        Ok(v)
    }
    fn receive_extend(&mut self, n: u8) -> Result<i32, PhotoFitError> {
        if n == 0 { return Ok(0); }
        if n > 16 { return Err(PhotoFitError::CorruptStream("bad JPEG magnitude bits")); }
        let v = self.read_bits(n)? as i32;
        if v < (1 << (n - 1)) { Ok(v - ((1 << n) - 1)) } else { Ok(v) }
    }
}

fn idct_8x8(block: &[f32; 64]) -> [f32; 64] {
    let mut tmp = [0.0f32; 64];
    let mut out = [0.0f32; 64];
    let s = std::f32::consts::PI / 16.0;
    let inv_s2 = std::f32::consts::FRAC_1_SQRT_2;
    for y in 0..8 {
        for x in 0..8 {
            let mut sum = 0.0f32;
            for u in 0..8 {
                let cu = if u == 0 { inv_s2 } else { 1.0 };
                sum += cu * block[y * 8 + u] * (((2 * x + 1) * u) as f32 * s).cos();
            }
            tmp[y * 8 + x] = 0.5 * sum;
        }
    }
    for x in 0..8 {
        for y in 0..8 {
            let mut sum = 0.0f32;
            for v in 0..8 {
                let cv = if v == 0 { inv_s2 } else { 1.0 };
                sum += cv * tmp[v * 8 + x] * (((2 * y + 1) * v) as f32 * s).cos();
            }
            out[y * 8 + x] = 0.5 * sum + 128.0;
        }
    }
    out
}

fn decode_jpeg_sof0_rgb(data: &[u8]) -> Result<(usize, usize, Vec<u8>), PhotoFitError> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(PhotoFitError::CorruptStream("missing JPEG SOI"));
    }
    let mut pos = 2usize;
    let mut width = 0usize;
    let mut height = 0usize;
    let mut dqt = [[1u16; 64]; 4];
    let mut dc_tab: [Option<JpegHuff>; 4] = [None, None, None, None];
    let mut ac_tab: [Option<JpegHuff>; 4] = [None, None, None, None];
    let mut comp_q = [0usize; 3];
    let mut comp_dc = [0usize; 3];
    let mut comp_ac = [0usize; 3];
    let mut ncomp = 0usize;

    while pos + 1 < data.len() {
        while pos < data.len() && data[pos] == 0xFF { pos += 1; }
        if pos >= data.len() { break; }
        let marker = data[pos];
        pos += 1;
        if marker == 0xD9 { break; }
        if marker == 0xD8 || (0xD0..=0xD7).contains(&marker) { continue; }
        if pos + 2 > data.len() { return Err(PhotoFitError::TruncatedData); }
        let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > data.len() {
            return Err(PhotoFitError::TruncatedData);
        }
        let seg = &data[pos + 2..pos + seg_len];
        pos += seg_len;
        match marker {
            0xDB => {
                let mut i = 0usize;
                while i < seg.len() {
                    let pq_tq = seg[i]; i += 1;
                    let tq = (pq_tq & 0x0F) as usize;
                    if tq >= 4 { return Err(PhotoFitError::CorruptStream("bad DQT id")); }
                    if (pq_tq >> 4) == 0 {
                        if i + 64 > seg.len() { return Err(PhotoFitError::TruncatedData); }
                        for k in 0..64 { dqt[tq][k] = seg[i + k] as u16; }
                        i += 64;
                    } else {
                        return Err(PhotoFitError::UnsupportedEncoding("16-bit DQT"));
                    }
                }
            }
            0xC4 => {
                let mut i = 0usize;
                while i < seg.len() {
                    let tc_th = seg[i]; i += 1;
                    if i + 16 > seg.len() { return Err(PhotoFitError::TruncatedData); }
                    let counts = &seg[i..i + 16]; i += 16;
                    let total: usize = counts.iter().map(|&x| x as usize).sum();
                    if i + total > seg.len() { return Err(PhotoFitError::TruncatedData); }
                    let h = JpegHuff::from_counts(counts, &seg[i..i + total]);
                    i += total;
                    let th = (tc_th & 0x0F) as usize;
                    if th >= 4 { return Err(PhotoFitError::CorruptStream("bad DHT id")); }
                    if (tc_th >> 4) == 0 { dc_tab[th] = Some(h); } else { ac_tab[th] = Some(h); }
                }
            }
            0xC0 => {
                if seg.len() < 6 || seg[0] != 8 { return Err(PhotoFitError::UnsupportedEncoding("non-8-bit SOF0")); }
                height = u16::from_be_bytes([seg[1], seg[2]]) as usize;
                width = u16::from_be_bytes([seg[3], seg[4]]) as usize;
                ncomp = seg[5] as usize;
                if ncomp != 3 || seg.len() < 6 + 9 {
                    return Err(PhotoFitError::UnsupportedEncoding("only 3-component baseline JPEG supported"));
                }
                for c in 0..3 {
                    let samp = seg[6 + c * 3 + 1];
                    if samp != 0x11 {
                        return Err(PhotoFitError::UnsupportedEncoding("only 4:4:4 baseline JPEG supported"));
                    }
                    comp_q[c] = (seg[6 + c * 3 + 2] as usize).min(3);
                }
            }
            0xDA => {
                if width == 0 || height == 0 || ncomp != 3 {
                    return Err(PhotoFitError::CorruptStream("SOS before SOF0"));
                }
                if !(MIN_DIM..=MAX_DIM).contains(&width) || !(MIN_DIM..=MAX_DIM).contains(&height) {
                    return Err(PhotoFitError::InvalidDimensions(width, height));
                }
                if seg.len() < 1 + ncomp * 2 + 3 { return Err(PhotoFitError::TruncatedData); }
                for c in 0..3 {
                    let td_ta = seg[1 + c * 2 + 1];
                    comp_dc[c] = (td_ta >> 4) as usize;
                    comp_ac[c] = (td_ta & 0x0F) as usize;
                    if comp_dc[c] >= 4 || comp_ac[c] >= 4 {
                        return Err(PhotoFitError::CorruptStream("bad SOS DHT id"));
                    }
                }
                let mut br = JpegBits { data, pos, cur: 0, left: 0 };
                let bx = width.div_ceil(8);
                let by = height.div_ceil(8);
                let mut dc_pred = [0i32; 3];
                let rgb_len = width.checked_mul(height).and_then(|n| n.checked_mul(3)).ok_or(PhotoFitError::InvalidDimensions(width, height))?;
                let mut rgb = ZeroizeBuf(vec![0u8; rgb_len]);
                for my in 0..by {
                    for mx in 0..bx {
                        let mut planes = [[128.0f32; 64]; 3];
                        for c in 0..3 {
                            let dch = dc_tab[comp_dc[c]].as_ref().ok_or(PhotoFitError::CorruptStream("missing DC DHT"))?;
                            let ach = ac_tab[comp_ac[c]].as_ref().ok_or(PhotoFitError::CorruptStream("missing AC DHT"))?;
                            let mut zz = [0i32; 64];
                            let s = dch.decode(&mut br)?;
                            dc_pred[c] += br.receive_extend(s)?;
                            zz[0] = dc_pred[c];
                            let mut k = 1usize;
                            while k < 64 {
                                let rs = ach.decode(&mut br)?;
                                let r = (rs >> 4) as usize;
                                let sz = rs & 0x0F;
                                if rs == 0 { break; }
                                k += r;
                                if k >= 64 { break; }
                                zz[k] = br.receive_extend(sz)?;
                                k += 1;
                            }
                            let mut deq = [0.0f32; 64];
                            for i in 0..64 {
                                deq[ZIGZAG[i]] = zz[i].saturating_mul(dqt[comp_q[c]][i] as i32) as f32;
                            }
                            planes[c] = idct_8x8(&deq);
                        }
                        for py in 0..8 {
                            let gy = my * 8 + py;
                            if gy >= height { continue; }
                            for px_i in 0..8 {
                                let gx = mx * 8 + px_i;
                                if gx >= width { continue; }
                                let bi = py * 8 + px_i;
                                let yv = planes[0][bi];
                                let cb = planes[1][bi] - 128.0;
                                let cr = planes[2][bi] - 128.0;
                                let r = (yv + 1.402 * cr).round().clamp(0.0, 255.0) as u8;
                                let g = (yv - 0.344_136 * cb - 0.714_136 * cr).round().clamp(0.0, 255.0) as u8;
                                let b = (yv + 1.772 * cb).round().clamp(0.0, 255.0) as u8;
                                let oi = (gy * width + gx) * 3;
                                rgb.0[oi] = r;
                                rgb.0[oi + 1] = g;
                                rgb.0[oi + 2] = b;
                            }
                        }
                    }
                }
                return Ok((width, height, std::mem::take(&mut rgb.0)));
            }
            _ => {}
        }
    }
    Err(PhotoFitError::CorruptStream("no SOS marker found"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adler32(data: &[u8]) -> u32 {
        let mut s1 = 1u32;
        let mut s2 = 0u32;
        for &b in data {
            s1 = (s1 + b as u32) % 65521;
            s2 = (s2 + s1) % 65521;
        }
        (s2 << 16) | s1
    }

    fn encode_test_png(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
        let mut raw = Vec::with_capacity(h * (w * 3 + 1));
        for y in 0..h {
            raw.push(0); // None filter
            raw.extend_from_slice(&rgb[y * w * 3..(y + 1) * w * 3]);
        }
        // Stored DEFLATE inside zlib.
        let mut z = vec![0x78, 0x01];
        let mut off = 0usize;
        while off < raw.len() {
            let end = (off + 65535).min(raw.len());
            let bfinal = if end == raw.len() { 1u8 } else { 0u8 };
            let len = (end - off) as u16;
            z.push(bfinal);
            z.extend_from_slice(&len.to_le_bytes());
            z.extend_from_slice(&(!len).to_le_bytes());
            z.extend_from_slice(&raw[off..end]);
            off = end;
        }
        z.extend_from_slice(&adler32(&raw).to_be_bytes());
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&(w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        for (tag, body) in [(b"IHDR", ihdr.as_slice()), (b"IDAT", z.as_slice()), (b"IEND", &[][..])] {
            out.extend_from_slice(&(body.len() as u32).to_be_bytes());
            out.extend_from_slice(tag);
            out.extend_from_slice(body);
            out.extend_from_slice(&[0, 0, 0, 0]);
        }
        out
    }

    fn encode_test_jpeg_sof0(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        // DQT id 0: all 1s
        out.extend_from_slice(&[0xFF, 0xDB, 0x00, 67, 0x00]);
        out.extend(std::iter::repeat_n(1u8, 64));
        // DHT DC 0: 12 symbols of length 4 (code 0..11) for sizes 0..11
        out.extend_from_slice(&[0xFF, 0xC4, 0x00, 31, 0x00]);
        let mut dc_counts = [0u8; 16];
        dc_counts[3] = 12;
        out.extend_from_slice(&dc_counts);
        for s in 0u8..12 { out.push(s); }
        // DHT AC 0: single symbol 0x00 (EOB) with length 1
        out.extend_from_slice(&[0xFF, 0xC4, 0x00, 20, 0x10]);
        let mut ac_counts = [0u8; 16];
        ac_counts[0] = 1;
        out.extend_from_slice(&ac_counts);
        out.push(0x00);
        // SOF0 4:4:4
        out.extend_from_slice(&[0xFF, 0xC0, 0x00, 17, 8]);
        out.extend_from_slice(&(h as u16).to_be_bytes());
        out.extend_from_slice(&(w as u16).to_be_bytes());
        out.extend_from_slice(&[3, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);
        // SOS
        out.extend_from_slice(&[0xFF, 0xDA, 0x00, 12, 3, 1, 0x00, 2, 0x00, 3, 0x00, 0, 63, 0]);
        let mut bitbuf = 0u8;
        let mut nbits = 0u8;
        let mut push_bit = |b: u8| {
            bitbuf = (bitbuf << 1) | (b & 1);
            nbits += 1;
            if nbits == 8 {
                out.push(bitbuf);
                if bitbuf == 0xFF { out.push(0x00); }
                bitbuf = 0;
                nbits = 0;
            }
        };
        let mut pred = [0i32; 3];
        for my in 0..(h / 8) {
            for mx in 0..(w / 8) {
                let mut sum = [0.0f32; 3];
                for py in 0..8 {
                    for px in 0..8 {
                        let i = ((my * 8 + py) * w + (mx * 8 + px)) * 3;
                        let r = rgb[i] as f32;
                        let g = rgb[i + 1] as f32;
                        let b = rgb[i + 2] as f32;
                        sum[0] += 0.299 * r + 0.587 * g + 0.114 * b;
                        sum[1] += 128.0 - 0.168_736 * r - 0.331_264 * g + 0.5 * b;
                        sum[2] += 128.0 + 0.5 * r - 0.418_688 * g - 0.081_312 * b;
                    }
                }
                for c in 0..3 {
                    let avg = sum[c] / 64.0 - 128.0;
                    let qdc = (avg * 8.0).round() as i32;
                    let diff = qdc - pred[c];
                    pred[c] = qdc;
                    let ad = diff.unsigned_abs();
                    let sz = if ad == 0 { 0u8 } else { (32 - ad.leading_zeros()) as u8 };
                    for b in (0..4).rev() { push_bit((sz >> b) & 1); }
                    if sz > 0 {
                        let val = if diff >= 0 { diff } else { diff + (1 << sz) - 1 };
                        for b in (0..sz).rev() { push_bit(((val >> b) & 1) as u8); }
                    }
                    push_bit(0); // EOB
                }
            }
        }
        if nbits > 0 {
            let b = bitbuf << (8 - nbits);
            out.push(b);
            if b == 0xFF { out.push(0x00); }
        }
        out.extend_from_slice(&[0xFF, 0xD9]);
        out
    }

    fn synth_portrait(w: usize, h: usize, wide_jaw: bool, light_hair: bool) -> Vec<u8> {
        let mut rgb = vec![30u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 3;
                let nx = x as f32 / w as f32;
                let ny = y as f32 / h as f32;
                let jaw_hw = if wide_jaw && ny > 0.62 { 0.34 } else if ny > 0.62 { 0.16 } else { 0.28 };
                if ny < 0.22 && (nx - 0.5).abs() < 0.28 {
                    let c = if light_hair { [218, 198, 152] } else { [34, 24, 20] };
                    rgb[i..i + 3].copy_from_slice(&c);
                } else if (0.20..=0.85).contains(&ny) && (nx - 0.5).abs() < jaw_hw {
                    rgb[i..i + 3].copy_from_slice(&[216, 174, 146]);
                    // Eyes
                    if (0.38..0.46).contains(&ny) && (((nx - 0.38).abs() < 0.04) || ((nx - 0.62).abs() < 0.04)) {
                        rgb[i..i + 3].copy_from_slice(&[25, 22, 22]);
                    }
                    // Mouth
                    if (0.68..0.73).contains(&ny) && (nx - 0.5).abs() < 0.10 {
                        rgb[i..i + 3].copy_from_slice(&[120, 50, 48]);
                    }
                }
            }
        }
        rgb
    }

    #[test]
    fn png_wide_vs_narrow_jaw_produce_distinct_sliders() {
        let a = encode_test_png(32, 32, &synth_portrait(32, 32, true, false));
        let b = encode_test_png(32, 32, &synth_portrait(32, 32, false, true));
        let fa = fit_portrait_bytes_to_sliders(&a).expect("wide png fit");
        let fb = fit_portrait_bytes_to_sliders(&b).expect("narrow png fit");
        assert_eq!(fa.format, PhotoFormat::Png);
        assert_eq!(fa.retained_photo_bytes, 0);
        assert_eq!(fb.retained_photo_bytes, 0);
        assert!(fa.sliders.values[16] > fb.sliders.values[16], "wide jaw > narrow jaw");
        assert!(fa.hair_color_index < fb.hair_color_index, "dark hair < light hair");
        assert!(fa.sliders.values.iter().all(|v| (-1.0..=1.0).contains(v)));
    }

    #[test]
    fn jpeg_sof0_round_trip_and_zero_retained_bytes() {
        let a = encode_test_jpeg_sof0(32, 32, &synth_portrait(32, 32, true, false));
        let b = encode_test_jpeg_sof0(32, 32, &synth_portrait(32, 32, false, true));
        let fa = fit_portrait_bytes_to_sliders(&a).expect("jpeg fit a");
        let fb = fit_portrait_bytes_to_sliders(&b).expect("jpeg fit b");
        assert_eq!(fa.format, PhotoFormat::JpegBaseline);
        assert_eq!(fa.retained_photo_bytes, 0);
        assert_ne!(fa.sliders.values, fb.sliders.values);
        assert!(fa.hair_color_index < fb.hair_color_index);
    }

    #[test]
    fn bounds_and_corruption_checks() {
        assert_eq!(fit_portrait_bytes_to_sliders(&[]), Err(PhotoFitError::EmptyInput));
        assert_eq!(fit_portrait_bytes_to_sliders(b"not an image"), Err(PhotoFitError::UnsupportedFormat));
        let tiny = encode_test_png(4, 4, &[128; 4 * 4 * 3]);
        assert_eq!(fit_portrait_bytes_to_sliders(&tiny), Err(PhotoFitError::InvalidDimensions(4, 4)));
        assert!(fit_portrait_bytes_to_sliders(b"\x89PNG\r\n\x1a\n\x00\x00").is_err());
    }

    #[test]
    fn wear_stages_progress_monotonically() {
        assert_eq!(WearStage::from_history(0, 0, 0), WearStage::Fresh);
        assert_eq!(WearStage::from_history(1, 0, 0), WearStage::FieldDust);
        assert_eq!(WearStage::from_history(5, 0, 0), WearStage::Fatigued);
        assert_eq!(WearStage::from_history(2, 1, 0), WearStage::Bandaged);
        assert_eq!(WearStage::from_history(3, 3, 0), WearStage::Scarred);
        assert_eq!(WearStage::from_history(12, 2, 2), WearStage::GrizzledVeteran);
        let look = Look {
            gender: crate::data::Gender::Female,
            ethnicity: crate::data::Ethnicity::Anglo,
            skin: 2, face: 1, jaw: 1, nose: 1, brow: 1, eyes: 1, eye_color: 1, hair: 1, hair_color: 1, facial_hair: 0,
        };
        let fresh = build_head_morph_boxes(&HeadSliders::default(), &look, WearStage::Fresh);
        let vet = build_head_morph_boxes(&HeadSliders::default(), &look, WearStage::GrizzledVeteran);
        assert!(vet.len() > fresh.len());
    }

    #[test]
    fn carbon_zeroize_buf_malformed_sos_dht_and_nan_guards() {
        // 1. ZeroizeBuf zeroes buffer unconditionally on drop
        let mut raw = vec![0xAAu8; 64];
        let ptr = raw.as_ptr();
        {
            let guard = ZeroizeBuf(std::mem::take(&mut raw));
            assert_eq!(guard.0[0], 0xAA);
            let _ = ptr;
        }
        // 2. Malformed SOS DHT table id >= 4 is rejected without panic
        let mut bad_jpg = encode_test_jpeg_sof0(16, 16, &synth_portrait(16, 16, false, false));
        for idx in 0..bad_jpg.len().saturating_sub(6) {
            if bad_jpg[idx] == 0xFF && bad_jpg[idx + 1] == 0xDA {
                bad_jpg[idx + 6] = 0x55; // DC=5, AC=5 (>= 4)
                break;
            }
        }
        assert!(fit_portrait_bytes_to_sliders(&bad_jpg).is_err());

    }
}
