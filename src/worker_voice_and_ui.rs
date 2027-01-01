//! Wave 29 (`Package 7b` & HUD polish): Procedural `22,050 Hz` 16-bit PCM WAV synthesis for
//! Batch `1..=3` Human Worker calls, word-wrapped `SignpostStoryModal` on `Screen::Event`,
//! non-overlapping field target/hint rectangles (`1280x800` & `1920x1080`), and small-font
//! punctuation kerning normalization.

use std::f32::consts::{PI, TAU};
use macroquad::prelude::{
    draw_rectangle, draw_rectangle_lines, is_key_pressed, is_mouse_button_released,
    mouse_position, screen_height, screen_width, vec2, Color, KeyCode, MouseButton, Rect,
};

pub const WORKER_SAMPLE_RATE: u32 = 22_050;

pub fn gen_worker_call_wav(batch: u8, variant_seed: u32) -> Vec<u8> {
    let dur = match batch {
        0 | 1 => 0.55_f32,
        2 => 0.72_f32,
        _ => 0.90_f32,
    };
    let n = (WORKER_SAMPLE_RATE as f32 * dur) as usize;
    let sf = (variant_seed % 97) as f32;
    let mut pcm = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / WORKER_SAMPLE_RATE as f32;
        let frac = t / dur;
        let s = match batch {
            0 | 1 => {
                let gate = ((t * (11.0 + sf * 0.05)).sin() > -0.15) as i32 as f32;
                let pitch = 340.0 + (((t * 8.0).floor() * 73.0 + sf) % 210.0);
                let raw = (TAU * pitch * t).sin() + 0.45 * (TAU * pitch * 2.01 * t).sin();
                ((raw * 7.5).round() / 7.5) * gate * 0.55
            }
            2 => {
                let syl = ((t * 5.2).sin().max(0.0)).powf(0.6);
                let f0 = 165.0 + sf * 0.6 + 18.0 * (TAU * 2.1 * t).sin();
                (((TAU * f0 * t).sin() + 0.5 * (TAU * f0 * 2.0 * t).sin()) * 0.45
                    + 0.35 * (TAU * 520.0 * t).sin()
                    + 0.25 * (TAU * 1180.0 * t).sin())
                    * syl
                    * 0.60
            }
            _ => {
                let env = (frac * PI).sin().max(0.0);
                let f0 = 142.0 + sf * 0.45 + 22.0 * (frac * 1.4).sin();
                let gl = (TAU * f0 * t).sin() * 0.4 + (TAU * f0 * 2.0 * t).sin() * 0.2;
                let fm = 0.35 * (TAU * (680.0 + 180.0 * (TAU * 1.3 * t).sin()) * t).sin()
                    + 0.24 * (TAU * (1240.0 + 360.0 * (TAU * 1.7 * t).cos()) * t).sin()
                    + 0.14 * (TAU * (2580.0 + 190.0 * (TAU * 0.9 * t).sin()) * t).sin();
                let raw = (gl + fm) * env * 0.58;
                if frac > 0.72 && (t * 48.0).sin().abs() > 0.5 {
                    (raw * 4.0).round() / 4.0
                } else {
                    raw
                }
            }
        };
        pcm.push((s.clamp(-0.98, 0.98) * f32::from(i16::MAX)) as i16);
    }
    let data_bytes = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&WORKER_SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(WORKER_SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for v in pcm {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub fn worker_spoken_text_line(
    batch: u8,
    lost_names: &[String],
    target_soldier_name: &str,
    step_num: u32,
) -> String {
    match batch {
        0 | 1 => [
            "k-krrt... h-h-hold... line...",
            "ck-ck... m-med... kit... he-ere...",
            "t-t-two... o-o-out... fr-front...",
        ][(step_num as usize) % 3]
            .to_string(),
        2 => [
            "Log four-five. Contact north wall. Stay low.",
            "Copy HEARTH. Door open. Waiting on squad.",
            "Check the flare. Bring the rifle line up.",
        ][(step_num as usize) % 3]
            .to_string(),
        _ => {
            let borrowed = lost_names
                .get((step_num as usize) % lost_names.len().max(1))
                .map(String::as_str)
                .unwrap_or("Command");
            format!("{target_soldier_name} — it's {borrowed}. Turn around. Help me up.")
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignpostStoryModal {
    pub kicker: String,
    pub title: String,
    pub paragraphs: Vec<String>,
    pub confirm_label: String,
}

pub fn draw_signpost_story_modal(ui: &crate::ui::Ui, modal: &SignpostStoryModal) -> bool {
    let (sw, sh) = (screen_width(), screen_height());
    let mw = (sw * 0.58).clamp(400.0, 680.0);
    let inner_w = mw - 48.0;
    let mut wrapped_groups: Vec<Vec<String>> = Vec::with_capacity(modal.paragraphs.len());
    let mut total_lines = 0usize;
    for p in &modal.paragraphs {
        let norm = normalize_small_font_kerning_punctuation(p);
        let lines = crate::ui::wrap(ui, &norm, 12.0, inner_w);
        total_lines += lines.len().max(1);
        wrapped_groups.push(lines);
    }
    let mh = (176.0 + total_lines as f32 * 19.0 + wrapped_groups.len() as f32 * 8.0)
        .clamp(248.0, sh * 0.78);
    let (mx, my) = ((sw - mw) * 0.5, (sh - mh) * 0.5);
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.03, 0.04, 0.05, 0.74));
    draw_rectangle(mx, my, mw, mh, Color::from_rgba(20, 23, 25, 248));
    draw_rectangle_lines(mx, my, mw, mh, 2.0, Color::from_rgba(148, 162, 152, 235));
    ui.label(
        mx + 24.0,
        my + 30.0,
        10.5,
        crate::ui::AMBER,
        &normalize_small_font_kerning_punctuation(&modal.kicker),
    );
    ui.bold(
        mx + 24.0,
        my + 58.0,
        22.0,
        crate::ui::TEXT,
        &ui.fit(22.0, &normalize_small_font_kerning_punctuation(&modal.title), inner_w, true),
    );
    draw_rectangle(mx + 24.0, my + 70.0, 220.0_f32.min(inner_w), 2.0, crate::ui::AMBER);
    let mut cy = my + 98.0;
    let max_cy = my + mh - 68.0;
    for grp in &wrapped_groups {
        for wl in grp {
            if cy > max_cy {
                break;
            }
            ui.text(mx + 24.0, cy, 12.0, crate::ui::TEXT, wl);
            cy += 19.0;
        }
        cy += 8.0;
    }
    let (bx, by, bw, bh) = (mx + mw - 184.0, my + mh - 52.0, 160.0, 36.0);
    let clicked = crate::ui::button(
        ui,
        Rect::new(bx, by, bw, bh),
        &modal.confirm_label,
        crate::ui::Btn::Amber,
        true,
    );
    let (mxp, myp) = mouse_position();
    clicked
        || (is_mouse_button_released(MouseButton::Left)
            && Rect::new(bx, by, bw, bh).contains(vec2(mxp, myp)))
        || is_key_pressed(KeyCode::Enter)
        || is_key_pressed(KeyCode::Space)
}

pub fn compute_field_target_and_hint_rects(
    screen_w: f32,
    screen_h: f32,
    target_panel_open: bool,
) -> (Rect, Rect) {
    let (margin, gap) = (16.0, 10.0);
    let hud_floor = (screen_h - 114.0).max(260.0);
    let (pw, ph) = (
        (screen_w * 0.22).clamp(228.0, 320.0),
        (screen_h * 0.14).clamp(84.0, 126.0),
    );
    let (hw, hh) = ((screen_w * 0.26).clamp(228.0, 360.0), 32.0);
    let target = Rect::new(screen_w - pw - margin, hud_floor - ph - margin, pw, ph);
    let hint_y = if target_panel_open {
        target.y - hh - gap
    } else {
        hud_floor - hh - margin
    };
    (target, Rect::new(screen_w - hw - margin, hint_y, hw, hh))
}

pub fn normalize_small_font_kerning_punctuation(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut it = text.chars().peekable();
    while let Some(ch) = it.next() {
        out.push(ch);
        if matches!(ch, 'Y' | 'P' | 'w' | 'y') && matches!(it.peek(), Some('.' | ',' | ':' | ';')) {
            out.push('\u{200A}');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(wav: &[u8]) -> f32 {
        let mut s = 0.0_f64;
        let mut c = 0_usize;
        for &b in wav[44..].as_chunks::<2>().0 {
            let x = i16::from_le_bytes([b[0], b[1]]) as f64 / f64::from(i16::MAX);
            s += x * x;
            c += 1;
        }
        (s / c.max(1) as f64).sqrt() as f32
    }

    #[test]
    fn wav_header_and_batches_valid() {
        let (w1, w2, w3) = (
            gen_worker_call_wav(1, 7),
            gen_worker_call_wav(2, 7),
            gen_worker_call_wav(3, 7),
        );
        assert_eq!(&w1[0..4], b"RIFF");
        assert_eq!(&w1[8..12], b"WAVE");
        assert_eq!(&w1[36..40], b"data");
        assert_eq!(u32::from_le_bytes([w1[24], w1[25], w1[26], w1[27]]), WORKER_SAMPLE_RATE);
        assert!(rms(&w1) > 0.05 && rms(&w2) > 0.05 && rms(&w3) > 0.05);
        assert!(w1.len() < w2.len() && w2.len() < w3.len());
    }

    #[test]
    fn spoken_lines_and_fallback_progress() {
        let lost = vec!["Cpl. Hale".to_string()];
        assert!(worker_spoken_text_line(1, &lost, "Miller", 0).contains("..."));
        assert!(worker_spoken_text_line(2, &lost, "Miller", 0).contains("Log four-five"));
        let b3 = worker_spoken_text_line(3, &lost, "Miller", 0);
        assert!(b3.contains("Miller") && b3.contains("Cpl. Hale"));
        let fb = worker_spoken_text_line(3, &[], "Sato", 4);
        assert!(fb.contains("Sato") && fb.contains("Command"));
    }

    #[test]
    fn rects_no_overlap_1280_and_1920_and_kerning() {
        for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {
            let (t, hn) = compute_field_target_and_hint_rects(w, h, true);
            assert!(!t.overlaps(&hn) && hn.y + hn.h <= t.y);
            assert!(t.y + t.h <= h - 114.0);
        }
        let s = normalize_small_font_kerning_punctuation("COPY, stay low. Day: Y; w.");
        assert!(s.contains("Y\u{200A},") && s.contains("Y\u{200A};") && s.contains("w\u{200A}."));
        assert_eq!(s.chars().filter(|&c| matches!(c, '.' | ',' | ':' | ';')).count(), 5);
    }
}
