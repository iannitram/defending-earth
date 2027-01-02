//! Persistent player Soldier Pool and cross-campaign Book of Citations (`Package 10a` & `Package 3f`).
//!
//! Privacy & repository hygiene (`docs/CODE_MAP.md` lines 1466–1487):
//! - Default `pool.json` lives strictly in the player's OS user-data directory outside the repository.
//! - Never falls back to `./pool.json`, `CARGO_MANIFEST_DIR`, or the current working directory.
//! - Debug/CLI modes (`--demo`, `--screenshot`, `--self-test`, `--ai-test`, `--bench`) ignore `pool.json`.

use std::path::{Path, PathBuf};
use macroquad::prelude::*;
use crate::data::{
    CitationKind, Ethnicity, Gender, Look, PortraitWear, RibbonAward, RibbonKind, Rng,
    LostSoldier, Soldier, isolated_soldier_rng, RIBBON_LEVEL_THRESHOLDS,
};
use crate::ui::{
    self, AMBER, BG, Btn, CYAN, CYAN_DIM, DIM, GREEN, MAX_BIO_LEN, MAX_NAME_LEN, MAX_NICKNAME_LEN,
    PANEL, PANEL_2, RIBBON_BOARD_BG, TEXT, button, panel, poll_focused_text_input,
    sanitize_pool_text, text_input_box, wrap,
};
use crate::{Game, Screen};

pub const POOL_FILE_VERSION: u32 = 1;
/// Chance (`0..=100`) on an interactive `HIRE` / `BUY` to pull an unfielded pool operative (`isolated_soldier_rng`).
pub const HIRE_POOL_ARRIVAL_ODDS: i32 = 65;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolSoldier {
    pub pool_id: u64,
    pub name: String,
    pub nickname: String,
    pub bio: String,
    pub look: Look,
    pub face_sliders: Option<crate::head_sliders::FaceSliders>,
    pub favoured_ribbon: Option<RibbonKind>,
    pub start_with_me: bool,
    pub deployments: u32,
}

impl PoolSoldier {
    pub fn new_random(pool_id: u64, rng: &mut Rng) -> Self {
        let look = Look::random(rng);
        let name = sanitize_pool_text(&look.name(rng), MAX_NAME_LEN);
        let face_sliders = Some(crate::head_sliders::FaceSliders::from_look(&look));
        Self {
            pool_id,
            name,
            nickname: String::new(),
            bio: String::new(),
            look,
            face_sliders,
            favoured_ribbon: None,
            start_with_me: true,
            deployments: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolFile {
    pub version: u32,
    pub next_pool_id: u64,
    pub soldiers: Vec<PoolSoldier>,
    pub known_citations: Vec<CitationKind>,
}

impl Default for PoolFile {
    fn default() -> Self {
        Self::new()
    }
}

impl PoolFile {
    pub fn new() -> Self {
        Self {
            version: POOL_FILE_VERSION,
            next_pool_id: 1,
            soldiers: Vec::new(),
            known_citations: Vec::new(),
        }
    }

    pub fn allocate_id(&mut self) -> u64 {
        let max_existing = self.soldiers.iter().map(|s| s.pool_id).max().unwrap_or(0);
        if self.next_pool_id <= max_existing {
            self.next_pool_id = max_existing.saturating_add(1);
        }
        if self.next_pool_id == 0 {
            self.next_pool_id = 1;
        }
        let id = self.next_pool_id;
        self.next_pool_id = self.next_pool_id.saturating_add(1);
        id
    }

    pub fn record_citations(&mut self, citations: &[CitationKind]) -> bool {
        let mut added = false;
        for &ck in citations {
            if !self.known_citations.contains(&ck) {
                self.known_citations.push(ck);
                added = true;
            }
        }
        added
    }
}

// ---------------------------------------------------------------- PATH RESOLUTION (OUTSIDE REPO)
fn is_inside_dir(candidate: &Path, forbidden: Option<&Path>) -> bool {
    let Some(dir) = forbidden else { return false };
    if dir.as_os_str().is_empty() {
        return false;
    }
    candidate.starts_with(dir)
}

/// Pure OS-parameterized default path resolver (unit-testable across Linux, Windows, and macOS).
/// Rejects relative base directories and any path inside `repo_dir` or `cwd`.
pub fn resolve_pool_path_for_os(
    os: &str,
    xdg_data_home: Option<&Path>,
    home: Option<&Path>,
    appdata: Option<&Path>,
    repo_dir: Option<&Path>,
    cwd: Option<&Path>,
) -> Option<PathBuf> {
    let base: PathBuf = match os {
        "windows" => {
            let ad = appdata.filter(|p| p.is_absolute())?;
            ad.join("DefendingEarth")
        }
        "macos" => {
            let hm = home.filter(|p| p.is_absolute())?;
            hm.join("Library").join("Application Support").join("DefendingEarth")
        }
        _ => {
            if let Some(xdg) = xdg_data_home.filter(|p| p.is_absolute()) {
                xdg.join("defending-earth")
            } else {
                let hm = home.filter(|p| p.is_absolute())?;
                hm.join(".local").join("share").join("defending-earth")
            }
        }
    };
    let full = base.join("pool.json");
    if !full.is_absolute() || is_inside_dir(&full, repo_dir) || is_inside_dir(&full, cwd) {
        return None;
    }
    Some(full)
}

/// Resolves the player's external `pool.json` path on the host OS, strictly outside the repository.
pub fn default_pool_path() -> Option<PathBuf> {
    let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let repo_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cwd = std::env::current_dir().ok();
    resolve_pool_path_for_os(
        std::env::consts::OS,
        xdg.as_deref(),
        home.as_deref(),
        appdata.as_deref(),
        Some(repo_dir),
        cwd.as_deref(),
    )
}

/// Returns `true` when CLI arguments indicate a headless, benchmark, or debug capture session
/// where external photo import must be disabled.
pub fn pool_disabled_for_debug_args(args: &[String]) -> bool {
    args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--bench"
                | "--campaign-bench"
                | "--headless"
                | "--shot"
                | "--shots"
                | "--check"
                | "--test"
                | "--debug"
                | "--soak"
        )
    })
}

/// Resolves the player's external photo import directory (`<user_data_dir>/import`) alongside
/// `default_pool_path()`, strictly outside the repository and current working directory.
pub fn default_photo_import_dir() -> Option<PathBuf> {
    let dir = default_pool_path()?.with_file_name("import");
    let repo_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cwd = std::env::current_dir().ok();
    if !dir.is_absolute() || is_inside_dir(&dir, Some(repo_dir)) || is_inside_dir(&dir, cwd.as_deref()) {
        return None;
    }
    Some(dir)
}

/// Converts the 26 normalized `photo_fit_10c::HeadSliders` values into clamped `FaceSliders`.
/// Uses `base` only if a value is non-finite.
pub fn head_sliders_26_to_face_sliders(
    hs: &crate::photo_fit_10c::HeadSliders,
    base: &Look,
) -> crate::head_sliders::FaceSliders {
    let fallback = crate::head_sliders::FaceSliders::from_look(base);
    let mut out = crate::head_sliders::FaceSliders::default();
    for (i, def) in crate::head_sliders::SLIDER_DEFS.iter().enumerate() {
        let raw = hs.values[i];
        let v = if raw.is_finite() {
            raw * def.limit
        } else {
            fallback.get(i)
        };
        out.set(i, v);
    }
    out.clamp_all();
    out
}

/// Converts `FaceSliders` back into normalized `[-1.0, 1.0]` `photo_fit_10c::HeadSliders` for
/// 3D morph silhouette preview rendering.
pub fn face_sliders_to_head_sliders_26(
    fs: &crate::head_sliders::FaceSliders,
) -> crate::photo_fit_10c::HeadSliders {
    let mut out = crate::photo_fit_10c::HeadSliders::default();
    for (i, def) in crate::head_sliders::SLIDER_DEFS.iter().enumerate() {
        let lim = def.limit.max(1e-4);
        out.values[i] = (fs.get(i) / lim).clamp(-1.0, 1.0);
    }
    out
}

struct ZeroizeBytes(Vec<u8>);

impl Drop for ZeroizeBytes {
    fn drop(&mut self) {
        self.0.fill(0);
    }
}

const MAX_IMPORT_BYTES: u64 = 4 * 1024 * 1024;

/// Scans `dir` in sorted filename order for the first `.png`/`.jpg`/`.jpeg` file `<= 4 MB`,
/// decodes and fits its facial proportions to 26 `HeadSliders`, immediately zeroizes the raw
/// file buffer via a `Drop` guard, and returns `(sliders, sanitized_stem)` without retaining
/// any image bytes or filesystem path.
pub fn fit_first_portrait_in_dir(
    dir: &Path,
    headless_or_debug: bool,
) -> Result<(crate::photo_fit_10c::HeadSliders, String), &'static str> {
    if headless_or_debug {
        return Err("PHOTO IMPORT DISABLED IN HEADLESS/DEBUG MODE");
    }
    let repo_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cwd = std::env::current_dir().ok();
    if is_inside_dir(dir, Some(repo_dir)) || is_inside_dir(dir, cwd.as_deref()) {
        return Err("IMPORT DIR MUST BE OUTSIDE REPO/CWD");
    }
    let entries = std::fs::read_dir(dir).map_err(|_| "IMPORT FOLDER NOT FOUND")?;
    let mut candidates: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| {
                        let lo = e.to_ascii_lowercase();
                        lo == "png" || lo == "jpg" || lo == "jpeg"
                    })
                    .unwrap_or(false)
        })
        .collect();
    candidates.sort();
    let path = candidates.into_iter().next().ok_or("NO PNG/JPG FOUND IN IMPORT DIR")?;
    let meta = std::fs::metadata(&path).map_err(|_| "FAILED TO STAT PORTRAIT")?;
    if meta.len() == 0 || meta.len() > MAX_IMPORT_BYTES {
        return Err("PORTRAIT EXCEEDS 4 MB LIMIT");
    }
    let buf = ZeroizeBytes(std::fs::read(&path).map_err(|_| "FAILED TO READ PORTRAIT")?);
    let fit = crate::photo_fit_10c::fit_portrait_bytes_to_sliders(&buf.0)
        .map_err(|_| "PORTRAIT DECODE FAILED")?;
    drop(buf);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| sanitize_pool_text(s, MAX_NAME_LEN))
        .unwrap_or_else(|| "IMPORT".to_string());
    Ok((fit.sliders, stem))
}

/// Renders a compact 26-part 3D-projected morph silhouette preview box using
/// `photo_fit_10c::build_head_morph_boxes`.
pub fn draw_head_morph_preview(
    r: Rect,
    hs: &crate::photo_fit_10c::HeadSliders,
    look: &Look,
    stage: crate::photo_fit_10c::WearStage,
) {
    draw_rectangle(r.x, r.y, r.w, r.h, Color { r: 0.014, g: 0.028, b: 0.038, a: 0.94 });
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, Color { a: 0.45, ..CYAN_DIM });
    let parts = crate::photo_fit_10c::build_head_morph_boxes(hs, look, stage);
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.54;
    let scale = r.h.min(r.w) * 1.95;
    // Project front-3/4 view (slight perspective from offset[2]).
    for p in parts {
        let z_persp = 1.0 / (1.0 - p.offset[2] * 0.65).max(0.5);
        let pw = (p.size[0] * scale * z_persp).max(1.5);
        let ph = (p.size[1] * scale * z_persp).max(1.5);
        let px = cx + p.offset[0] * scale * z_persp - pw * 0.5;
        let py = cy - p.offset[1] * scale * z_persp - ph * 0.5;
        let col = Color::new(p.rgba[0], p.rgba[1], p.rgba[2], p.rgba[3].clamp(0.2, 1.0));
        draw_rectangle(px, py, pw, ph, col);
        draw_rectangle_lines(px, py, pw, ph, 0.5, Color { r: 0.02, g: 0.06, b: 0.08, a: 0.45 });
    }
}

// ---------------------------------------------------------------- JSON SERIALIZATION
fn gender_to_str(g: Gender) -> &'static str {
    match g {
        Gender::Male => "Male",
        Gender::Female => "Female",
    }
}

fn gender_from_str(s: &str) -> Gender {
    if s.trim().eq_ignore_ascii_case("female") {
        Gender::Female
    } else {
        Gender::Male
    }
}

fn ethnicity_to_str(e: Ethnicity) -> &'static str {
    match e {
        Ethnicity::Anglo => "Anglo",
        Ethnicity::Nordic => "Nordic",
        Ethnicity::Slavic => "Slavic",
        Ethnicity::Hispanic => "Hispanic",
        Ethnicity::African => "African",
        Ethnicity::Arab => "Arab",
        Ethnicity::SouthAsian => "SouthAsian",
        Ethnicity::EastAsian => "EastAsian",
        Ethnicity::Pacific => "Pacific",
    }
}

fn ethnicity_from_str(s: &str) -> Ethnicity {
    let clean = s.trim();
    match clean.to_ascii_lowercase().as_str() {
        "anglo" => Ethnicity::Anglo,
        "nordic" => Ethnicity::Nordic,
        "slavic" => Ethnicity::Slavic,
        "hispanic" => Ethnicity::Hispanic,
        "african" => Ethnicity::African,
        "arab" => Ethnicity::Arab,
        "southasian" | "south asian" => Ethnicity::SouthAsian,
        "eastasian" | "east asian" => Ethnicity::EastAsian,
        "pacific" => Ethnicity::Pacific,
        _ => Ethnicity::Anglo,
    }
}

fn look_to_json(look: &Look) -> serde_json::Value {
    serde_json::json!({
        "gender": gender_to_str(look.gender),
        "ethnicity": ethnicity_to_str(look.ethnicity),
        "skin": look.skin,
        "face": look.face,
        "jaw": look.jaw,
        "nose": look.nose,
        "brow": look.brow,
        "eyes": look.eyes,
        "eye_color": look.eye_color,
        "hair": look.hair,
        "hair_color": look.hair_color,
        "facial_hair": look.facial_hair,
    })
}

fn u8_clamped(v: &serde_json::Value, key: &str, max: u8) -> u8 {
    v.get(key)
        .and_then(|x| x.as_u64())
        .map(|n| (n.min(max as u64)) as u8)
        .unwrap_or(0)
}

fn look_from_json(v: &serde_json::Value) -> Result<Look, String> {
    let obj = v.as_object().ok_or_else(|| "look must be a JSON object".to_string())?;
    let _ = obj;
    let gender = v.get("gender").and_then(|x| x.as_str()).map(gender_from_str).unwrap_or(Gender::Male);
    let ethnicity = v.get("ethnicity").and_then(|x| x.as_str()).map(ethnicity_from_str).unwrap_or(Ethnicity::Anglo);
    Ok(Look {
        gender,
        ethnicity,
        skin: u8_clamped(v, "skin", 5),
        face: u8_clamped(v, "face", 3),
        jaw: u8_clamped(v, "jaw", 3),
        nose: u8_clamped(v, "nose", 3),
        brow: u8_clamped(v, "brow", 2),
        eyes: u8_clamped(v, "eyes", 2),
        eye_color: u8_clamped(v, "eye_color", 4),
        hair: u8_clamped(v, "hair", 5),
        hair_color: u8_clamped(v, "hair_color", 7),
        facial_hair: if gender == Gender::Female { 0 } else { u8_clamped(v, "facial_hair", 3) },
    })
}

/// Serializes `PoolFile` to clean, human-readable pretty JSON.
pub fn pool_to_json(pool: &PoolFile) -> String {
    let soldiers: Vec<serde_json::Value> = pool
        .soldiers
        .iter()
        .map(|ps| {
            let mut obj = serde_json::json!({
                "pool_id": ps.pool_id,
                "name": sanitize_pool_text(&ps.name, MAX_NAME_LEN),
                "nickname": sanitize_pool_text(&ps.nickname, MAX_NICKNAME_LEN),
                "bio": sanitize_pool_text(&ps.bio, MAX_BIO_LEN),
                "favoured_ribbon": ps.favoured_ribbon.map(|r| r.id()),
                "start_with_me": ps.start_with_me,
                "deployments": ps.deployments,
                "look": look_to_json(&ps.look),
            });
            if let (Some(fs), Some(map)) = (&ps.face_sliders, obj.as_object_mut()) {
                map.insert("face_sliders".to_string(), fs.to_json_value());
            }
            obj
        })
        .collect();
    let citations: Vec<&'static str> = pool.known_citations.iter().map(|c| c.id()).collect();
    let doc = serde_json::json!({
        "version": pool.version,
        "next_pool_id": pool.next_pool_id,
        "known_citations": citations,
        "soldiers": soldiers,
    });
    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{\n  \"version\": 1,\n  \"next_pool_id\": 1,\n  \"known_citations\": [],\n  \"soldiers\": []\n}".to_string())
}

/// Parses and validates a `PoolFile` from JSON text.
pub fn pool_from_json(raw: &str) -> Result<PoolFile, String> {
    let root: serde_json::Value = serde_json::from_str(raw).map_err(|e| format!("invalid JSON: {}", e))?;
    let obj = root.as_object().ok_or_else(|| "pool.json root must be an object".to_string())?;
    let version = obj
        .get("version")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "missing numeric 'version'".to_string())? as u32;
    if version == 0 || version > POOL_FILE_VERSION {
        return Err(format!("unsupported pool.json version {}", version));
    }
    let raw_next_id = obj.get("next_pool_id").and_then(|v| v.as_u64()).unwrap_or(1);
    let arr = obj
        .get("soldiers")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "missing 'soldiers' array".to_string())?;

    let mut soldiers = Vec::with_capacity(arr.len());
    let mut max_id = 0u64;
    for (idx, item) in arr.iter().enumerate() {
        let sobj = item
            .as_object()
            .ok_or_else(|| format!("soldiers[{}] must be an object", idx))?;
        let mut pid = sobj
            .get("pool_id")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| format!("soldiers[{}] missing pool_id", idx))?;
        if pid == 0 || soldiers.iter().any(| existing: &PoolSoldier | existing.pool_id == pid) {
            pid = max_id.saturating_add(1).max(1);
        }
        max_id = max_id.max(pid);
        let name_raw = sobj.get("name").and_then(|v| v.as_str()).unwrap_or("OPERATIVE");
        let mut name = sanitize_pool_text(name_raw, MAX_NAME_LEN);
        if name.trim().is_empty() {
            name = format!("OPERATIVE {}", pid);
        }
        let nickname = sanitize_pool_text(
            sobj.get("nickname").and_then(|v| v.as_str()).unwrap_or(""),
            MAX_NICKNAME_LEN,
        );
        let bio = sanitize_pool_text(
            sobj.get("bio").and_then(|v| v.as_str()).unwrap_or(""),
            MAX_BIO_LEN,
        );
        let favoured_ribbon = sobj
            .get("favoured_ribbon")
            .and_then(|v| v.as_str())
            .and_then(RibbonKind::from_id);
        let start_with_me = sobj.get("start_with_me").and_then(|v| v.as_bool()).unwrap_or(true);
        let deployments = sobj.get("deployments").and_then(|v| v.as_u64()).unwrap_or(0).min(u32::MAX as u64) as u32;
        let look_val = sobj
            .get("look")
            .ok_or_else(|| format!("soldiers[{}] missing look", idx))?;
        let look = look_from_json(look_val)?;
        let face_sliders = sobj
            .get("face_sliders")
            .and_then(crate::head_sliders::FaceSliders::from_json_value);

        soldiers.push(PoolSoldier {
            pool_id: pid,
            name,
            nickname,
            bio,
            look,
            face_sliders,
            favoured_ribbon,
            start_with_me,
            deployments,
        });
    }

    let mut known_citations = Vec::new();
    if let Some(carr) = obj.get("known_citations").and_then(|v| v.as_array()) {
        for c in carr {
            if let Some(ck) = c.as_str().and_then(CitationKind::from_id) {
                if !known_citations.contains(&ck) {
                    known_citations.push(ck);
                }
            }
        }
    }

    let next_pool_id = raw_next_id.max(max_id.saturating_add(1)).max(1);
    Ok(PoolFile {
        version: POOL_FILE_VERSION,
        next_pool_id,
        soldiers,
        known_citations,
    })
}

/// Loads `PoolFile` from an explicit path. Missing or broken files return `(PoolFile::new(), Some(warning))`.
pub fn load_pool_from(path: &Path) -> (PoolFile, Option<String>) {
    match std::fs::read_to_string(path) {
        Ok(raw) => match pool_from_json(&raw) {
            Ok(pool) => (pool, None),
            Err(err) => (
                PoolFile::new(),
                Some(format!("POOL FILE CORRUPTED ({}) — STARTED EMPTY.", err.to_uppercase())),
            ),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => (
            PoolFile::new(),
            Some("NO POOL FILE ON DISK YET — READY TO CREATE OPERATIVES.".to_string()),
        ),
        Err(err) => (
            PoolFile::new(),
            Some(format!("COULD NOT READ POOL FILE ({}) — STARTED EMPTY.", err)),
        ),
    }
}

/// Saves `PoolFile` to an explicit path, creating parent directories if needed.
pub fn save_pool_to(path: &Path, pool: &PoolFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {}", e))?;
        }
    }
    let json = pool_to_json(pool);
    std::fs::write(path, json).map_err(|e| format!("write failed: {}", e))
}

/// Loads `pool.json` from the OS external user-data folder (`default_pool_path`).
pub fn load_default_pool() -> (PoolFile, Option<String>) {
    let Some(path) = default_pool_path() else {
        return (
            PoolFile::new(),
            Some("EXTERNAL USER DATA FOLDER UNAVAILABLE — RUNNING IN MEMORY ONLY.".to_string()),
        );
    };
    if !path.exists() {
        if let Some(parent) = path.parent().and_then(|p| p.parent()) {
            let legacy = parent.join("defending-earth").join("pool.json");
            if legacy != path && legacy.is_file() {
                return load_pool_from(&legacy);
            }
        }
    }
    load_pool_from(&path)
}

/// Saves `pool.json` to the OS external user-data folder (`default_pool_path`).
pub fn save_default_pool(pool: &PoolFile) -> Result<PathBuf, String> {
    let path = default_pool_path()
        .ok_or_else(|| "external user data folder unavailable (refusing to write inside repo)".to_string())?;
    save_pool_to(&path, pool)?;
    Ok(path)
}

// ---------------------------------------------------------------- CAMPAIGN ARRIVAL (ZERO DICE DRIFT)
fn apply_pool_entry_to_soldier(s: &mut Soldier, ps: &mut PoolSoldier) {
    ps.deployments = ps.deployments.saturating_add(1);
    if !ps.name.trim().is_empty() {
        s.name = ps.name.clone();
    }
    s.look = ps.look;
    s.history.pool_id = Some(ps.pool_id);
    s.history.deployments = ps.deployments;
    s.history.nickname = ps.nickname.clone();
    s.history.bio = ps.bio.clone();
    s.history.face_sliders = ps.face_sliders;
    s.history.favoured_ribbon = ps.favoured_ribbon;
    s.history.ribbons = [0; 11];
    s.history.ribbon_points = crate::head_sliders::favoured_ribbon_head_start(ps.favoured_ribbon);
    s.history.ribbon_history.clear();
    if let Some(rk) = ps.favoured_ribbon {
        let idx = rk.index();
        s.history.ribbons[idx] = 1;
        s.history.ribbon_points[idx] = RIBBON_LEVEL_THRESHOLDS[0];
        s.history.ribbon_history.push(RibbonAward {
            ribbon: rk,
            level: 1,
            mission_name: "PRIOR SERVICE".to_string(),
            date_label: "ENLISTMENT".to_string(),
            deed: "Favoured specialty head start on arrival".to_string(),
        });
    }
}

/// Overwrites up to the first `8` starting soldiers with ticked `start_with_me` pool operatives.
/// Increments `deployments` on applied pool operatives without touching `Stats`, traits, or `Game.dice`.
pub fn apply_pool_to_starting_roster(soldiers: &mut [Soldier], pool: &mut PoolFile) -> usize {
    let mut applied = 0usize;
    let mut used_ids: Vec<u64> = Vec::new();
    for ps in pool.soldiers.iter_mut() {
        if applied >= 8 || applied >= soldiers.len() {
            break;
        }
        if !ps.start_with_me || used_ids.contains(&ps.pool_id) {
            continue;
        }
        used_ids.push(ps.pool_id);
        apply_pool_entry_to_soldier(&mut soldiers[applied], ps);
        applied += 1;
    }
    applied
}

/// Returns indices in `pool.soldiers` whose `pool_id` has not yet appeared in this campaign
/// across `soldier`, `existing` (living or KIA), or `lost` (MIA).
pub fn unfielded_pool_indices(
    soldier: &Soldier,
    existing: &[Soldier],
    lost: &[LostSoldier],
    pool: &PoolFile,
) -> Vec<usize> {
    pool.soldiers
        .iter()
        .enumerate()
        .filter(|(_, ps)| {
            let pid = Some(ps.pool_id);
            soldier.history.pool_id != pid
                && existing.iter().all(|s| s.history.pool_id != pid)
                && lost.iter().all(|ls| ls.history.pool_id != pid)
        })
        .map(|(i, _)| i)
        .collect()
}

/// When hiring/buying a soldier in an interactive campaign, deterministically rolls an isolated `Rng`
/// seeded from `(campaign_seed, soldier.id)` (never `Game.dice`) to populate the recruit from an
/// unfielded `PoolSoldier`. Each `pool_id` can appear at most once per campaign across `existing` and `lost`.
pub fn maybe_apply_pool_on_hire(
    soldier: &mut Soldier,
    existing: &[Soldier],
    lost: &[LostSoldier],
    pool: &mut PoolFile,
    campaign_seed: u64,
) -> bool {
    let candidates = unfielded_pool_indices(soldier, existing, lost, pool);
    if candidates.is_empty() {
        return false;
    }
    let mut rng = isolated_soldier_rng(campaign_seed, soldier.id as u64, 0x10A_412E);
    if !rng.chance(HIRE_POOL_ARRIVAL_ODDS) {
        return false;
    }
    let pick_idx = candidates[(rng.next_u32() as usize) % candidates.len()];
    apply_pool_entry_to_soldier(soldier, &mut pool.soldiers[pick_idx]);
    true
}

// ---------------------------------------------------------------- SCREEN::POOL UI
#[derive(Clone, Debug, Default)]
pub struct PoolUiState {
    pub selected: usize,
    pub list_scroll: usize,
    pub active_field: Option<usize>, // 0 = name, 1 = nickname, 2 = bio
    pub show_citations_book: bool,
    pub show_face_sliders: bool,
    pub slider_page: usize,
    pub dress_preview: bool,
    pub dirty: bool,
}

pub fn update_pool(g: &mut Game) {
    if g.pool_ui.active_field.is_some() {
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Enter) {
            g.pool_ui.active_field = None;
            if g.pool_ui.dirty {
                let _ = save_default_pool(&g.pool);
                g.pool_ui.dirty = false;
            }
            return;
        }
        if is_key_pressed(KeyCode::Tab) {
            g.pool_ui.active_field = match g.pool_ui.active_field {
                Some(0) => Some(1),
                Some(1) => Some(2),
                _ => Some(0),
            };
            return;
        }
        if let Some(ps) = g.pool.soldiers.get_mut(g.pool_ui.selected) {
            let changed = match g.pool_ui.active_field {
                Some(0) => poll_focused_text_input(&mut ps.name, MAX_NAME_LEN),
                Some(1) => poll_focused_text_input(&mut ps.nickname, MAX_NICKNAME_LEN),
                Some(2) => poll_focused_text_input(&mut ps.bio, MAX_BIO_LEN),
                _ => false,
            };
            if changed {
                g.pool_ui.dirty = true;
            }
        }
    } else {
        // Drain stray character buffer when unfocused so opening a field never dumps stale keys.
        while get_char_pressed().is_some() {}
        if is_key_pressed(KeyCode::Escape) {
            if g.pool_ui.dirty {
                let _ = save_default_pool(&g.pool);
                g.pool_ui.dirty = false;
            }
            g.screen = Screen::Title;
        }
    }
}

pub fn draw_pool(g: &mut Game) {
    let w = screen_width();
    let h = screen_height();
    let t = g.elapsed;
    g.globe.time = t;
    g.globe.yaw += 0.0004;
    g.globe.draw(t);
    draw_rectangle(0.0, 0.0, w, h, Color { r: 0.01, g: 0.02, b: 0.035, a: 0.90 });

    // Top bar
    draw_rectangle(0.0, 0.0, w, 48.0, Color { r: 0.012, g: 0.030, b: 0.042, a: 0.96 });
    draw_rectangle(0.0, 48.0, w, 1.0, Color { a: 0.6, ..CYAN });
    g.ui.label(16.0, 29.0, 12.0, AMBER, "PERSISTENT ROSTER");
    g.ui.bold(164.0, 31.0, 18.0, TEXT, "SOLDIER POOL");

    let ticked_count = g.pool.soldiers.iter().filter(|s| s.start_with_me).count();
    g.ui.text(
        332.0,
        30.0,
        10.5,
        DIM,
        &format!(
            "{} OPERATIVES  //  {} START WITH ME (FIRST 8)",
            g.pool.soldiers.len(),
            ticked_count
        ),
    );

    let book_label = format!("BOOK OF CITATIONS ({}/4)", g.pool.known_citations.len());
    if button(
        &g.ui,
        Rect::new(w - 498.0, 10.0, 188.0, 28.0),
        &book_label,
        if g.pool_ui.show_citations_book { Btn::Primary } else { Btn::Normal },
        true,
    ) {
        g.pool_ui.show_citations_book = !g.pool_ui.show_citations_book;
        g.pool_ui.active_field = None;
    }

    if button(&g.ui, Rect::new(w - 300.0, 10.0, 118.0, 28.0), "SAVE POOL", Btn::Amber, true) {
        g.pool_ui.active_field = None;
        match save_default_pool(&g.pool) {
            Ok(_) => {
                g.pool_ui.dirty = false;
                g.pool_warning = None;
                g.toast("SOLDIER POOL SAVED");
            }
            Err(e) => {
                g.pool_warning = Some(format!("SAVE FAILED: {}", e.to_uppercase()));
                g.toast("POOL SAVE FAILED");
            }
        }
    }

    if button(&g.ui, Rect::new(w - 172.0, 10.0, 156.0, 28.0), "BACK TO TITLE", Btn::Normal, true) {
        g.pool_ui.active_field = None;
        if g.pool_ui.dirty {
            let _ = save_default_pool(&g.pool);
            g.pool_ui.dirty = false;
        }
        g.screen = Screen::Title;
        return;
    }

    // Status / warning line (stored strictly outside repo)
    let mut top_y = 58.0;
    if let Some(warn) = &g.pool_warning {
        let wr = Rect::new(16.0, top_y, w - 32.0, 24.0);
        draw_rectangle(wr.x, wr.y, wr.w, wr.h, Color { r: 0.14, g: 0.10, b: 0.04, a: 0.90 });
        draw_rectangle_lines(wr.x, wr.y, wr.w, wr.h, 1.0, AMBER);
        g.ui.text(wr.x + 10.0, wr.y + 16.0, 9.5, AMBER, &g.ui.fit(9.5, warn, wr.w - 20.0, false));
        top_y += 30.0;
    }

    let body_h = (h - top_y - 16.0).max(300.0);
    let left_w = (w * 0.31).clamp(300.0, 440.0);
    let left = Rect::new(16.0, top_y, left_w, body_h);
    let right = Rect::new(left.right() + 14.0, top_y, w - left.right() - 30.0, body_h);
    panel(left, PANEL, CYAN_DIM);
    panel(right, PANEL, CYAN_DIM);

    // ---------------- LEFT COLUMN: POOL LIST ----------------
    g.ui.label(left.x + 12.0, left.y + 22.0, 10.0, CYAN, "POOL ROSTER");
    if button(&g.ui, Rect::new(left.right() - 144.0, left.y + 8.0, 132.0, 24.0), "+ NEW OPERATIVE", Btn::Primary, true) {
        g.pool_ui.active_field = None;
        let pid = g.pool.allocate_id();
        let mut rng = g.fx.clone();
        let _ = rng.next_u32();
        g.fx = rng.clone();
        let ps = PoolSoldier::new_random(pid, &mut rng);
        g.pool.soldiers.push(ps);
        g.pool_ui.selected = g.pool.soldiers.len() - 1;
        g.pool_ui.show_citations_book = false;
        let _ = save_default_pool(&g.pool);
        g.pool_warning = None;
        g.pool_ui.dirty = false;
    }

    let list_top = left.y + 40.0;
    let row_h = 46.0;
    let max_rows = ((left.h - 92.0) / row_h).max(1.0) as usize;
    let max_scroll = g.pool.soldiers.len().saturating_sub(max_rows);
    g.pool_ui.list_scroll = g.pool_ui.list_scroll.min(max_scroll);
    if g.pool_ui.selected >= g.pool.soldiers.len() {
        g.pool_ui.selected = g.pool.soldiers.len().saturating_sub(1);
    }

    if g.pool.soldiers.is_empty() {
        g.ui.text(left.x + 14.0, list_top + 24.0, 10.5, DIM, "No pool operatives created yet.");
        g.ui.text(left.x + 14.0, list_top + 42.0, 9.5, DIM, "Click + NEW OPERATIVE to design soldiers");
        g.ui.text(left.x + 14.0, list_top + 58.0, 9.5, DIM, "who join every future campaign.");
    } else {
        let start = g.pool_ui.list_scroll;
        let mut toggled_idx: Option<usize> = None;
        for (vis, idx) in (start..g.pool.soldiers.len()).take(max_rows).enumerate() {
            let ps = g.pool.soldiers[idx].clone();
            let r = Rect::new(left.x + 8.0, list_top + vis as f32 * row_h, left.w - 16.0, row_h - 4.0);
            let sel = idx == g.pool_ui.selected && !g.pool_ui.show_citations_book;
            let (mx, my) = mouse_position();
            let hover = r.contains(vec2(mx, my));
            draw_rectangle(
                r.x,
                r.y,
                r.w,
                r.h,
                if sel {
                    Color { r: 0.06, g: 0.19, b: 0.23, a: 1.0 }
                } else if hover {
                    Color { a: 0.16, ..PANEL_2 }
                } else {
                    Color { a: 0.10, ..PANEL }
                },
            );
            if sel {
                draw_rectangle(r.x, r.y, 2.5, r.h, CYAN);
            }

            // `[X]` / `[ ]` START WITH ME checkbox
            let cb = Rect::new(r.x + 6.0, r.y + 9.0, 24.0, 24.0);
            let cb_hov = cb.contains(vec2(mx, my));
            draw_rectangle(cb.x, cb.y, cb.w, cb.h, Color { a: 0.7, ..BG });
            draw_rectangle_lines(cb.x, cb.y, cb.w, cb.h, 1.0, if ps.start_with_me { GREEN } else { CYAN_DIM });
            g.ui.bcenter(
                cb.x + cb.w * 0.5,
                cb.y + 16.0,
                10.0,
                if ps.start_with_me { GREEN } else { DIM },
                if ps.start_with_me { "X" } else { "" },
            );

            // Mini portrait
            let pr_sz = 34.0;
            draw_rectangle(r.x + 36.0, r.y + 4.0, pr_sz, pr_sz, Color { a: 0.8, ..BG });
            let wear = PortraitWear {
                veteran_mark: ps.deployments > 1,
                ..Default::default()
            };
            ui::portrait_worn(r.x + 36.0, r.y + 4.0, pr_sz, &ps.look, wear);

            let title = if ps.nickname.trim().is_empty() {
                ps.name.clone()
            } else {
                format!("{} \"{}\"", ps.name, ps.nickname)
            };
            g.ui.bold(
                r.x + 76.0,
                r.y + 16.0,
                10.5,
                TEXT,
                &g.ui.fit(10.5, &title, r.w - 150.0, true),
            );
            let sub = format!(
                "{}  //  DEPLOYMENTS: {}",
                if ps.start_with_me { "START SQUAD" } else { "RECRUIT POOL" },
                ps.deployments
            );
            g.ui.text(r.x + 76.0, r.y + 31.0, 8.5, if ps.start_with_me { GREEN } else { DIM }, &sub);

            if let Some(rk) = ps.favoured_ribbon {
                ui::draw_ribbon_bar(r.right() - 48.0, r.y + 14.0, 40.0, 11.5, rk, 1);
            }

            if is_mouse_button_released(MouseButton::Left) {
                if cb_hov {
                    toggled_idx = Some(idx);
                } else if hover {
                    if g.pool_ui.dirty {
                        let _ = save_default_pool(&g.pool);
                        g.pool_ui.dirty = false;
                    }
                    g.pool_ui.selected = idx;
                    g.pool_ui.active_field = None;
                    g.pool_ui.show_citations_book = false;
                }
            }
        }
        if let Some(ti) = toggled_idx {
            g.pool.soldiers[ti].start_with_me = !g.pool.soldiers[ti].start_with_me;
            let _ = save_default_pool(&g.pool);
            g.pool_ui.dirty = false;
        }
    }

    // Bottom controls of left list
    let bot_y = left.bottom() - 38.0;
    let can_del = !g.pool.soldiers.is_empty();
    if button(&g.ui, Rect::new(left.x + 10.0, bot_y, 112.0, 26.0), "DELETE", Btn::Danger, can_del) {
        g.pool_ui.active_field = None;
        if g.pool_ui.selected < g.pool.soldiers.len() {
            g.pool.soldiers.remove(g.pool_ui.selected);
            if g.pool_ui.selected >= g.pool.soldiers.len() {
                g.pool_ui.selected = g.pool.soldiers.len().saturating_sub(1);
            }
            let _ = save_default_pool(&g.pool);
            g.pool_ui.dirty = false;
        }
    }
    if max_scroll > 0 {
        if button(&g.ui, Rect::new(left.right() - 62.0, bot_y, 24.0, 26.0), "<", Btn::Ghost, g.pool_ui.list_scroll > 0) {
            g.pool_ui.list_scroll = g.pool_ui.list_scroll.saturating_sub(1);
        }
        if button(&g.ui, Rect::new(left.right() - 34.0, bot_y, 24.0, 26.0), ">", Btn::Ghost, g.pool_ui.list_scroll < max_scroll) {
            g.pool_ui.list_scroll = (g.pool_ui.list_scroll + 1).min(max_scroll);
        }
    }

    // ---------------- RIGHT COLUMN: BOOK OF CITATIONS OR OPERATIVE EDITOR ----------------
    if g.pool_ui.show_citations_book {
        draw_book_of_citations(&g.ui, right, &g.pool.known_citations);
        return;
    }

    let Some(ps_snapshot) = g.pool.soldiers.get(g.pool_ui.selected).cloned() else {
        g.ui.bold(right.x + 24.0, right.y + 42.0, 16.0, CYAN, "NO OPERATIVE SELECTED");
        g.ui.text(right.x + 24.0, right.y + 68.0, 11.0, TEXT, "Create soldiers here once; ticked operatives take places in your starting 8.");
        g.ui.text(right.x + 24.0, right.y + 88.0, 11.0, DIM, "Unticked (or extra) operatives arrive at random when hiring recruits in a campaign.");
        g.ui.text(right.x + 24.0, right.y + 108.0, 11.0, DIM, "Stats, Strengths, and Fears are dealt fresh every campaign and stay hidden until triggered.");
        return;
    };

    // Left sub-card inside right editor: live portrait & service summary
    let card_w = 224.0;
    let pr = Rect::new(right.x + 16.0, right.y + 16.0, card_w, 264.0);
    let wear = PortraitWear {
        veteran_mark: ps_snapshot.deployments > 1,
        ..Default::default()
    };
    if let Some(fs) = &ps_snapshot.face_sliders {
        let mut preview_ribbons = [0u8; 11];
        if let Some(rk) = ps_snapshot.favoured_ribbon {
            preview_ribbons[rk.index()] = 1;
        }
        crate::head_sliders::draw_slider_portrait_card(
            pr,
            &ps_snapshot.look,
            fs,
            wear,
            g.pool_ui.dress_preview,
            &preview_ribbons,
        );
    } else {
        ui::portrait_card(&g.ui, pr, ps_snapshot.look, g.elapsed, true, wear);
    }

    let mut cy = pr.bottom() + 20.0;
    g.ui.bold(pr.x, cy, 16.0, TEXT, &g.ui.fit(16.0, &ps_snapshot.name, card_w, true));
    cy += 18.0;
    if !ps_snapshot.nickname.trim().is_empty() {
        g.ui.bold(pr.x, cy, 11.0, CYAN, &format!("\"{}\"", ps_snapshot.nickname));
        cy += 16.0;
    }
    g.ui.text(
        pr.x,
        cy,
        9.5,
        AMBER,
        &format!("PAST DEPLOYMENTS: {}", ps_snapshot.deployments),
    );
    cy += 18.0;

    let start_label = if ps_snapshot.start_with_me {
        "[X] START WITH ME"
    } else {
        "[ ] START WITH ME"
    };
    if button(
        &g.ui,
        Rect::new(pr.x, cy, card_w, 28.0),
        start_label,
        if ps_snapshot.start_with_me { Btn::Primary } else { Btn::Normal },
        true,
    ) {
        let sel = g.pool_ui.selected;
        g.pool.soldiers[sel].start_with_me = !ps_snapshot.start_with_me;
        let _ = save_default_pool(&g.pool);
        g.pool_ui.dirty = false;
    }
    cy += 38.0;

    g.ui.label(pr.x, cy, 8.5, DIM, "FAVOURED RIBBON (L1 HEAD START)");
    cy += 8.0;
    draw_rectangle(pr.x, cy, card_w, 34.0, RIBBON_BOARD_BG);
    draw_rectangle_lines(pr.x, cy, card_w, 34.0, 1.0, CYAN_DIM);
    if let Some(rk) = ps_snapshot.favoured_ribbon {
        ui::draw_ribbon_bar(pr.x + 8.0, cy + 9.0, 56.0, 16.0, rk, 1);
        g.ui.bold(pr.x + 72.0, cy + 21.0, 10.5, TEXT, rk.name());
    } else {
        g.ui.text(pr.x + 10.0, cy + 21.0, 9.5, DIM, "NONE (CLEAN RIBBON BOARD)");
    }
    cy += 48.0;

    if !ps_snapshot.bio.trim().is_empty() {
        g.ui.label(pr.x, cy, 8.5, DIM, "BACKGROUND");
        cy += 14.0;
        for line in wrap(&g.ui, &ps_snapshot.bio, 9.0, card_w).into_iter().take(4) {
            g.ui.text(pr.x, cy, 9.0, TEXT, &line);
            cy += 13.0;
        }
        cy += 6.0;
    }

    // Compact 26-part 3D-projected morph silhouette preview (Wave 46)
    if cy + 88.0 <= right.bottom() - 12.0 {
        let preview_fs = ps_snapshot
            .face_sliders
            .unwrap_or_else(|| crate::head_sliders::FaceSliders::from_look(&ps_snapshot.look));
        let preview_hs = face_sliders_to_head_sliders_26(&preview_fs);
        let stage = crate::photo_fit_10c::WearStage::from_history(
            ps_snapshot.deployments,
            0,
            0,
        );
        g.ui.label(pr.x, cy + 8.0, 7.5, DIM, "3D MORPH PREVIEW");
        draw_head_morph_preview(
            Rect::new(pr.x, cy + 12.0, card_w, 72.0),
            &preview_hs,
            &ps_snapshot.look,
            stage,
        );
    }

    // Right sub-panel: text inputs + favoured ribbon + shared Look controls
    let fx = pr.right() + 20.0;
    let fw = (right.right() - fx - 16.0).max(280.0);
    let row = if h < 760.0 { 27.0 } else { 31.0 };
    let mut fy = right.y + 16.0;

    let sel = g.pool_ui.selected;
    // Clicking outside text boxes defocuses
    let name_r = Rect::new(fx + 86.0, fy, (fw - 236.0).max(120.0), 26.0);
    let rand_r = Rect::new(name_r.right() + 8.0, fy, (right.right() - 16.0 - name_r.right() - 8.0).max(110.0), 26.0);
    let nick_r = Rect::new(fx + 86.0, fy + row, 170.0, 26.0);
    let bio_r = Rect::new(fx + 86.0, fy + row * 2.0, fw - 86.0, 26.0);

    if is_mouse_button_released(MouseButton::Left) {
        let mp = vec2(mouse_position().0, mouse_position().1);
        if !name_r.contains(mp) && !nick_r.contains(mp) && !bio_r.contains(mp) && g.pool_ui.active_field.is_some() {
            g.pool_ui.active_field = None;
            if g.pool_ui.dirty {
                let _ = save_default_pool(&g.pool);
                g.pool_ui.dirty = false;
            }
        }
    }

    g.ui.label(fx, fy + 17.0, 9.0, DIM, "NAME");
    text_input_box(
        &g.ui,
        name_r,
        &g.pool.soldiers[sel].name,
        "TYPE NAME (MAX 22)...",
        0,
        &mut g.pool_ui.active_field,
        g.elapsed,
    );
    if button(&g.ui, rand_r, "RANDOMIZE NAME", Btn::Normal, true) {
        g.pool_ui.active_field = None;
        let mut rng = g.fx.clone();
        let _ = rng.next_u32();
        g.fx = rng.clone();
        let nm = sanitize_pool_text(&g.pool.soldiers[sel].look.name(&mut rng), MAX_NAME_LEN);
        g.pool.soldiers[sel].name = nm;
        let _ = save_default_pool(&g.pool);
        g.pool_ui.dirty = false;
    }
    fy += row;

    g.ui.label(fx, fy + 17.0, 9.0, DIM, "NICKNAME");
    text_input_box(
        &g.ui,
        nick_r,
        &g.pool.soldiers[sel].nickname,
        "CALLSIGN (MAX 16)",
        1,
        &mut g.pool_ui.active_field,
        g.elapsed,
    );
    g.ui.text(nick_r.right() + 12.0, fy + 17.0, 8.5, DIM, "CLICK FIELD TO TYPE  //  TAB NEXT");
    fy += row;

    g.ui.label(fx, fy + 17.0, 9.0, DIM, "BIO");
    text_input_box(
        &g.ui,
        bio_r,
        &g.pool.soldiers[sel].bio,
        "SHORT BACKGROUND NOTE (FLAVOUR ONLY, MAX 60)",
        2,
        &mut g.pool_ui.active_field,
        g.elapsed,
    );
    fy += row + 6.0;

    // Favoured ribbon selector (`NONE` + 11 `RibbonKind`s = 12 cells in 6x2 grid)
    g.ui.label(fx, fy + 16.0, 9.0, DIM, "FAVOURED");
    let cols = 6usize;
    let cell_w = ((fw - 86.0) - (cols as f32 - 1.0) * 4.0) / cols as f32;
    let cur_fav = g.pool.soldiers[sel].favoured_ribbon;
    for slot in 0..12usize {
        let opt_rk = if slot == 0 { None } else { RibbonKind::from_index(slot - 1) };
        let cx = fx + 86.0 + (slot % cols) as f32 * (cell_w + 4.0);
        let r_y = fy + (slot / cols) as f32 * 24.0;
        let rr = Rect::new(cx, r_y, cell_w, 21.0);
        let is_sel = cur_fav == opt_rk;
        let hov = rr.contains(vec2(mouse_position().0, mouse_position().1));
        draw_rectangle(
            rr.x,
            rr.y,
            rr.w,
            rr.h,
            if is_sel {
                Color { r: 0.06, g: 0.20, b: 0.24, a: 1.0 }
            } else if hov {
                Color { a: 0.16, ..PANEL_2 }
            } else {
                Color { a: 0.08, ..PANEL }
            },
        );
        draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, 1.0, if is_sel { CYAN } else { Color { a: 0.3, ..CYAN_DIM } });
        let lbl = match opt_rk {
            None => "NONE",
            Some(rk) => rk.name(),
        };
        g.ui.center(rr.x + rr.w * 0.5, rr.y + 14.0, 7.5, if is_sel { CYAN } else { TEXT }, lbl);
        if hov && is_mouse_button_released(MouseButton::Left) {
            g.pool_ui.active_field = None;
            g.pool.soldiers[sel].favoured_ribbon = opt_rk;
            let _ = save_default_pool(&g.pool);
            g.pool_ui.dirty = false;
        }
    }
    fy += 54.0;

    if g.pool_ui.show_face_sliders {
        let mut fs = g.pool.soldiers[sel]
            .face_sliders
            .unwrap_or_else(|| crate::head_sliders::FaceSliders::from_look(&g.pool.soldiers[sel].look));
        let per_page = 9usize;
        let pages = crate::head_sliders::SLIDER_COUNT.div_ceil(per_page);
        let page = g.pool_ui.slider_page.min(pages.saturating_sub(1));
        let start = page * per_page;
        let end = (start + per_page).min(crate::head_sliders::SLIDER_COUNT);
        g.ui.label(
            fx,
            fy + 10.0,
            8.5,
            AMBER,
            &format!("26-SLIDER HEAD DESIGNER // PAGE {}/{}", page + 1, pages),
        );
        if button(&g.ui, Rect::new(fx + fw - 134.0, fy - 2.0, 62.0, 20.0), "< PREV", Btn::Ghost, page > 0) {
            g.pool_ui.slider_page = page.saturating_sub(1);
        }
        if button(&g.ui, Rect::new(fx + fw - 66.0, fy - 2.0, 62.0, 20.0), "NEXT >", Btn::Ghost, page + 1 < pages) {
            g.pool_ui.slider_page = page + 1;
        }
        let mut sy = fy + 24.0;
        let mut changed_fs = false;
        for idx in start..end {
            let def = &crate::head_sliders::SLIDER_DEFS[idx];
            let (smin, smax) = (-def.limit, def.limit);
            let cur = fs.get(idx);
            let step = ((smax - smin) * 0.10).max(0.05);
            g.ui.text(fx, sy + 13.0, 8.0, TEXT, def.label);
            if button(&g.ui, Rect::new(fx + 148.0, sy, 24.0, 19.0), "-", Btn::Ghost, cur > smin + 1e-4) {
                fs.set(idx, cur - step);
                changed_fs = true;
            }
            let frac = ((fs.get(idx) - smin) / (smax - smin).max(1e-4)).clamp(0.0, 1.0);
            ui::bar(
                Rect::new(fx + 176.0, sy + 6.0, (fw - 252.0).max(60.0), 7.0),
                frac,
                1.0,
                CYAN,
                Color { a: 0.35, ..BLACK },
            );
            if button(&g.ui, Rect::new(fx + fw - 70.0, sy, 24.0, 19.0), "+", Btn::Ghost, cur < smax - 1e-4) {
                fs.set(idx, cur + step);
                changed_fs = true;
            }
            g.ui.text(fx + fw - 42.0, sy + 13.0, 7.5, DIM, &format!("{:+.2}", fs.get(idx)));
            sy += 22.0;
        }
        if changed_fs {
            g.pool.soldiers[sel].face_sliders = Some(fs);
            let _ = save_default_pool(&g.pool);
            g.pool_ui.dirty = false;
        }
    } else {
        // Shared Look appearance form
        let mut edited_look = g.pool.soldiers[sel].look;
        let look_changed = crate::base::draw_look_controls(&g.ui, &mut edited_look, fx, fy, fw, (row - 3.0).max(23.0));
        if look_changed {
            g.pool_ui.active_field = None;
            g.pool.soldiers[sel].look = edited_look;
            g.pool.soldiers[sel].face_sliders = Some(crate::head_sliders::FaceSliders::from_look(&edited_look));
            let _ = save_default_pool(&g.pool);
            g.pool_ui.dirty = false;
        }
    }

    // Bottom randomize look + 26-slider / dress uniform toggles inside editor
    let rand_look_r = Rect::new(fx + 86.0, right.bottom() - 38.0, 156.0, 28.0);
    if button(&g.ui, rand_look_r, "RANDOMIZE FACE", Btn::Normal, true) {
        g.pool_ui.active_field = None;
        let mut rng = g.fx.clone();
        let seed = u64::from(rng.next_u32()) << 32 | u64::from(rng.next_u32());
        g.fx = rng.clone();
        let new_look = Look::random(&mut rng);
        g.pool.soldiers[sel].look = new_look;
        g.pool.soldiers[sel].face_sliders = Some(crate::head_sliders::FaceSliders::from_seed(seed));
        let _ = save_default_pool(&g.pool);
        g.pool_ui.dirty = false;
    }
    let slider_btn_r = Rect::new(rand_look_r.right() + 8.0, right.bottom() - 38.0, 138.0, 28.0);
    if button(
        &g.ui,
        slider_btn_r,
        if g.pool_ui.show_face_sliders { "PRESET LOOK" } else { "26-SLIDER FACE" },
        if g.pool_ui.show_face_sliders { Btn::Primary } else { Btn::Normal },
        true,
    ) {
        g.pool_ui.show_face_sliders = !g.pool_ui.show_face_sliders;
    }
    let dress_btn_r = Rect::new(slider_btn_r.right() + 8.0, right.bottom() - 38.0, 118.0, 28.0);
    if button(
        &g.ui,
        dress_btn_r,
        if g.pool_ui.dress_preview { "DRESS UNIFORM" } else { "FIELD KIT" },
        if g.pool_ui.dress_preview { Btn::Primary } else { Btn::Ghost },
        true,
    ) {
        g.pool_ui.dress_preview = !g.pool_ui.dress_preview;
    }
    let fit_btn_r = Rect::new(dress_btn_r.right() + 8.0, right.bottom() - 38.0, 148.0, 28.0);
    let cli_args: Vec<String> = std::env::args().collect();
    let is_dbg = pool_disabled_for_debug_args(&cli_args)
        || g.dbg_seed.is_some()
        || g.dbg_clock.is_some()
        || g.dbg_biome.is_some()
        || g.dbg_site.is_some()
        || g.dbg_weather.is_some()
        || g.dbg_frametime;
    if button(&g.ui, fit_btn_r, "FIT PHOTO [IMPORT]", Btn::Amber, !is_dbg) {
        g.pool_ui.active_field = None;
        match default_photo_import_dir() {
            Some(dir) => match fit_first_portrait_in_dir(&dir, is_dbg) {
                Ok((hs, _stem)) => {
                    let base_look = g.pool.soldiers[sel].look;
                    let fs = head_sliders_26_to_face_sliders(&hs, &base_look);
                    g.pool.soldiers[sel].face_sliders = Some(fs);
                    let _ = save_default_pool(&g.pool);
                    g.pool_ui.dirty = false;
                    g.toast("PHOTO FITTED TO 26 SLIDERS (ZERO BYTES KEPT)");
                }
                Err(msg) => {
                    g.pool_warning = Some(msg.to_string());
                    g.toast(msg);
                }
            },
            None => {
                let msg = "IMPORT DIR UNAVAILABLE";
                g.pool_warning = Some(msg.to_string());
                g.toast(msg);
            }
        }
    }
}

fn draw_book_of_citations(ui: &ui::Ui, right: Rect, known: &[CitationKind]) {
    ui.label(right.x + 22.0, right.y + 26.0, 10.0, AMBER, "CROSS-CAMPAIGN ARCHIVE");
    ui.bold(right.x + 22.0, right.y + 50.0, 22.0, CYAN, "BOOK OF CITATIONS");
    ui.text(
        right.x + 22.0,
        right.y + 72.0,
        10.5,
        DIM,
        "Hidden abilities stay secret until one of your soldiers earns the ribbon combination in battle.",
    );
    draw_rectangle(right.x + 22.0, right.y + 84.0, right.w - 44.0, 1.0, Color { a: 0.4, ..CYAN_DIM });

    let mut y = right.y + 102.0;
    for ck in CitationKind::ALL {
        let unlocked = known.contains(&ck);
        let card = Rect::new(right.x + 22.0, y, right.w - 44.0, 82.0);
        draw_rectangle(
            card.x,
            card.y,
            card.w,
            card.h,
            if unlocked {
                Color { r: 0.04, g: 0.11, b: 0.14, a: 0.92 }
            } else {
                Color { a: 0.35, ..PANEL_2 }
            },
        );
        draw_rectangle_lines(
            card.x,
            card.y,
            card.w,
            card.h,
            1.0,
            if unlocked { AMBER } else { Color { a: 0.35, ..CYAN_DIM } },
        );
        if unlocked {
            let (r1, r2) = ck.required_ribbons();
            ui::draw_ribbon_bar(card.x + 14.0, card.y + 18.0, 56.0, 16.0, r1, 2);
            ui::draw_ribbon_bar(card.x + 14.0, card.y + 42.0, 56.0, 16.0, r2, 2);
            ui.bold(card.x + 86.0, card.y + 26.0, 15.0, AMBER, ck.name());
            ui.label(card.x + 86.0, card.y + 43.0, 9.5, CYAN, &format!("UNLOCKED BY: {}", ck.recipe_label()));
            ui.text(card.x + 86.0, card.y + 62.0, 10.5, TEXT, ck.effect_desc());
        } else {
            ui.bold(card.x + 18.0, card.y + 32.0, 13.0, DIM, "CITATION // UNDISCOVERED");
            ui.text(
                card.x + 18.0,
                card.y + 54.0,
                10.0,
                DIM,
                "Reach Level 2 in a matching pair of ribbons during a campaign to record this citation forever.",
            );
        }
        y += 94.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::GameData;
    use crate::dice::Dice;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(1);

    struct TempPoolDir(PathBuf);

    impl TempPoolDir {
        fn new(tag: &str) -> Self {
            let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = PathBuf::from("/tmp").join(format!(
                "de_w7_pool_test_{}_{}_{}",
                tag,
                std::process::id(),
                n
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("create isolated /tmp test dir");
            Self(dir)
        }

        fn pool_path(&self) -> PathBuf {
            self.0.join("defending-earth").join("pool.json")
        }
    }

    impl Drop for TempPoolDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn default_pool_path_resolves_outside_repo_across_os_and_rejects_repo_or_cwd() {
        let repo = Path::new("/workspace/defending-earth");
        let cwd = Path::new("/workspace/defending-earth");

        // Linux XDG_DATA_HOME preference
        let p_xdg = resolve_pool_path_for_os(
            "linux",
            Some(Path::new("/var/lib/de_test/linux_user/.local/share_custom")),
            Some(Path::new("/var/lib/de_test/linux_user")),
            None,
            Some(repo),
            Some(cwd),
        )
        .expect("xdg path");
        assert_eq!(p_xdg, PathBuf::from("/var/lib/de_test/linux_user/.local/share_custom/defending-earth/pool.json"));
        assert!(!p_xdg.starts_with(repo));

        // Linux HOME fallback when XDG_DATA_HOME is absent
        let p_home = resolve_pool_path_for_os(
            "linux",
            None,
            Some(Path::new("/var/lib/de_test/linux_user")),
            None,
            Some(repo),
            Some(cwd),
        )
        .expect("home path");
        assert_eq!(p_home, PathBuf::from("/var/lib/de_test/linux_user/.local/share/defending-earth/pool.json"));

        // Windows APPDATA
        let p_win = resolve_pool_path_for_os(
            "windows",
            None,
            None,
            Some(Path::new("/var/lib/de_test/win_roaming")),
            Some(repo),
            Some(cwd),
        )
        .expect("windows path");
        assert_eq!(p_win, PathBuf::from("/var/lib/de_test/win_roaming/DefendingEarth/pool.json"));

        // macOS Application Support
        let p_mac = resolve_pool_path_for_os(
            "macos",
            None,
            Some(Path::new("/var/lib/de_test/mac_user")),
            None,
            Some(repo),
            Some(cwd),
        )
        .expect("macos path");
        assert_eq!(
            p_mac,
            PathBuf::from("/var/lib/de_test/mac_user/Library/Application Support/DefendingEarth/pool.json")
        );

        // Rejects relative paths and paths inside repo or cwd (never falls back to ./pool.json)
        assert_eq!(
            resolve_pool_path_for_os("linux", Some(Path::new("relative_dir")), None, None, Some(repo), Some(cwd)),
            None
        );
        assert_eq!(
            resolve_pool_path_for_os("linux", Some(repo), None, None, Some(repo), Some(cwd)),
            None
        );
        assert_eq!(
            resolve_pool_path_for_os("linux", None, None, None, Some(repo), Some(cwd)),
            None
        );

        // Host `default_pool_path()`, if present, must be strictly outside `CARGO_MANIFEST_DIR`.
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        if let Some(host_path) = default_pool_path() {
            assert!(host_path.is_absolute());
            assert!(!host_path.starts_with(manifest_dir));
        }
    }

    #[test]
    fn pool_json_roundtrip_to_temp_file_and_corrupted_json_fallback() {
        let tmp = TempPoolDir::new("roundtrip");
        let path = tmp.pool_path();

        // Missing file returns empty PoolFile + non-fatal warning string
        let (empty, warn_missing) = load_pool_from(&path);
        assert_eq!(empty, PoolFile::new());
        assert!(warn_missing.is_some());

        let mut pool = PoolFile::new();
        let id1 = pool.allocate_id();
        let id2 = pool.allocate_id();
        pool.known_citations = vec![CitationKind::Ranger, CitationKind::Ghost];
        pool.soldiers.push(PoolSoldier {
            pool_id: id1,
            name: "Elena Vance".to_string(),
            nickname: "LANTERN".to_string(),
            bio: "Search radar technician from northern relay post.".to_string(),
            look: Look {
                gender: Gender::Female,
                ethnicity: Ethnicity::Nordic,
                skin: 1,
                face: 2,
                jaw: 1,
                nose: 0,
                brow: 1,
                eyes: 2,
                eye_color: 3,
                hair: 3,
                hair_color: 4,
                facial_hair: 0,
            },
            face_sliders: None,
            favoured_ribbon: Some(RibbonKind::Scout),
            start_with_me: true,
            deployments: 3,
        });
        pool.soldiers.push(PoolSoldier {
            pool_id: id2,
            name: "Marcus Cole".to_string(),
            nickname: "ANVIL".to_string(),
            bio: "Breach sapper.".to_string(),
            look: Look {
                gender: Gender::Male,
                ethnicity: Ethnicity::Anglo,
                skin: 2,
                face: 1,
                jaw: 3,
                nose: 2,
                brow: 2,
                eyes: 0,
                eye_color: 1,
                hair: 0,
                hair_color: 1,
                facial_hair: 2,
            },
            face_sliders: None,
            favoured_ribbon: None,
            start_with_me: false,
            deployments: 0,
        });

        save_pool_to(&path, &pool).expect("save pool to isolated /tmp path");
        let (loaded, warn_ok) = load_pool_from(&path);
        assert_eq!(warn_ok, None);
        assert_eq!(loaded, pool);

        // Corrupted JSON falls back cleanly to an empty PoolFile + warning string
        std::fs::write(&path, "{ broken json: [1, 2, ").expect("write broken json");
        let (broken_pool, warn_corrupt) = load_pool_from(&path);
        assert_eq!(broken_pool, PoolFile::new());
        assert!(warn_corrupt.is_some());
    }

    #[test]
    fn starting_8_arrival_and_unique_hire_arrival_have_zero_main_dice_drift() {
        let data = GameData::load();
        let mut dice_a = Dice::from_seed(2027);
        let mut dice_b = Dice::from_seed(2027);
        let mut next_a = 1usize;
        let mut next_b = 1usize;

        let mut roster_a: Vec<Soldier> = (0..8)
            .map(|_| crate::make_soldier_with_dice(&mut dice_a, &mut next_a, &data))
            .collect();
        let roster_b: Vec<Soldier> = (0..8)
            .map(|_| crate::make_soldier_with_dice(&mut dice_b, &mut next_b, &data))
            .collect();
        let orig_stats_0 = roster_a[0].stats.clone();

        let mut rng = Rng::new(77);
        let mut pool = PoolFile::new();
        // 9 ticked + 2 unticked = 11 pool operatives total
        for i in 0..11 {
            let pid = pool.allocate_id();
            let mut ps = PoolSoldier::new_random(pid, &mut rng);
            ps.name = format!("Operative {:02}", i + 1);
            ps.nickname = format!("OP{:02}", i + 1);
            ps.bio = format!("Fictional test operative {}", i + 1);
            ps.start_with_me = i < 9;
            ps.deployments = if i == 0 { 2 } else { 0 };
            ps.favoured_ribbon = if i == 0 { Some(RibbonKind::Shotgun) } else { None };
            pool.soldiers.push(ps);
        }

        // Apply pool to starting 8: overwrites first 8 only, leaves stats and main Dice 100% untouched!
        let count = apply_pool_to_starting_roster(&mut roster_a, &mut pool);
        assert_eq!(count, 8);
        assert_eq!(roster_a[0].name, "Operative 01");
        assert_eq!(roster_a[0].history.pool_id, Some(1));
        assert_eq!(roster_a[0].history.deployments, 3, "deployments incremented 2 -> 3");
        assert_eq!(pool.soldiers[0].deployments, 3);
        assert_eq!(roster_a[0].history.nickname, "OP01");
        assert_eq!(roster_a[0].ribbon_level(RibbonKind::Shotgun), 1, "favoured ribbon starts at L1");
        assert_eq!(roster_a[0].stats, orig_stats_0, "stats must never change from pool arrival");
        assert_eq!(pool.soldiers[8].deployments, 0, "9th ticked operative waits for hiring");

        // Suppose soldier 1 goes MIA (`LostSoldier`) and soldier 2 is KIA (`dead = true`):
        // neither may ever be hired again in the same campaign.
        let lost = vec![LostSoldier::from_soldier(&roster_a[1], crate::data::LostKind::LeftBehind, "TEST SITE")];
        roster_a.remove(1);
        roster_a[1].dead = true;

        // Hire 30 recruits: remaining 3 unfielded pool IDs (9, 10, 11) arrive at most once each, with zero Dice drift!
        for _ in 0..30 {
            let mut hire_a = crate::make_soldier_with_dice(&mut dice_a, &mut next_a, &data);
            let _ = crate::make_soldier_with_dice(&mut dice_b, &mut next_b, &data);
            let _ = maybe_apply_pool_on_hire(&mut hire_a, &roster_a, &lost, &mut pool, 2027);
            roster_a.push(hire_a);
        }
        let _ = roster_b;

        // Verify zero main Dice drift: logs and next 25 rule rolls match bit-for-bit!
        assert_eq!(dice_a.log().len(), dice_b.log().len());
        for _ in 0..25 {
            assert_eq!(dice_a.range("test", "sync", 0, 1000), dice_b.range("test", "sync", 0, 1000));
        }

        // Verify every pool_id 1..=11 appears at most once across active + KIA + MIA!
        let mut seen_ids: Vec<u64> = roster_a
            .iter()
            .filter_map(|s| s.history.pool_id)
            .chain(lost.iter().filter_map(|ls| ls.history.pool_id))
            .collect();
        seen_ids.sort_unstable();
        let unique_check: Vec<u64> = (1..=11).collect();
        assert_eq!(seen_ids, unique_check, "each pool operative must appear at most once per campaign");
    }

    #[test]
    fn text_input_filtering_enforces_printable_ascii_and_field_length_caps() {
        assert_eq!(sanitize_pool_text("Clara\n\tVance🚀!", MAX_NAME_LEN), "ClaraVance!");
        let long = "ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890";
        assert_eq!(sanitize_pool_text(long, MAX_NAME_LEN).len(), 22);
        assert_eq!(sanitize_pool_text(long, MAX_NICKNAME_LEN).len(), 16);
        let long60 = "0123456789".repeat(8);
        assert_eq!(sanitize_pool_text(&long60, MAX_BIO_LEN).len(), 60);

        let mut buf = String::new();
        assert!(!ui::apply_char_to_field(&mut buf, '\u{8}', MAX_NICKNAME_LEN));
        for c in "WATCHTOWER_ALPHA_99".chars() {
            ui::apply_char_to_field(&mut buf, c, MAX_NICKNAME_LEN);
        }
        assert_eq!(buf, "WATCHTOWER_ALPHA");
        assert_eq!(buf.len(), 16);
    }

    fn crc32_test(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }

    fn adler32_test(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &x in data {
            a = (a + x as u32) % 65_521;
            b = (b + a) % 65_521;
        }
        (b << 16) | a
    }

    fn synth_png_16x16() -> Vec<u8> {
        let (w, h) = (16usize, 16usize);
        let mut raw = Vec::with_capacity(h * (1 + w * 3));
        for y in 0..h {
            raw.push(0); // filter none
            for x in 0..w {
                let skin = (4..12).contains(&x) && (3..14).contains(&y);
                let px = if skin { [214u8, 172, 144] } else { [32, 28, 26] };
                raw.extend_from_slice(&px);
            }
        }
        let mut z = vec![0x78u8, 0x01, 0x01];
        let len = raw.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(&raw);
        z.extend_from_slice(&adler32_test(&raw).to_be_bytes());

        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut push_chunk = |tag: &[u8; 4], data: &[u8]| {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let mut body = Vec::with_capacity(4 + data.len());
            body.extend_from_slice(tag);
            body.extend_from_slice(data);
            out.extend_from_slice(&body);
            out.extend_from_slice(&crc32_test(&body).to_be_bytes());
        };
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&(w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        push_chunk(b"IHDR", &ihdr);
        push_chunk(b"IDAT", &z);
        push_chunk(b"IEND", &[]);
        out
    }

    #[test]
    fn wave_46_photo_import_refuses_headless_fits_png_and_retains_zero_bytes() {
        assert!(pool_disabled_for_debug_args(&["defending-earth".to_string(), "--bench".to_string()]));
        assert!(!pool_disabled_for_debug_args(&["defending-earth".to_string()]));

        let tmp = std::env::temp_dir().join(format!("de_w46_import_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let png_path = tmp.join("a_test_portrait.png");
        std::fs::write(&png_path, synth_png_16x16()).unwrap();

        // Headless/debug refusal
        assert!(fit_first_portrait_in_dir(&tmp, true).is_err());

        // Normal fit returns 26 clamped sliders & sanitized stem
        let (hs, stem) = fit_first_portrait_in_dir(&tmp, false).expect("fit synthetic png");
        assert_eq!(stem, "a_test_portrait");
        assert!(hs.values.iter().all(|v| v.is_finite() && (-1.0..=1.0).contains(v)));

        // Convert to FaceSliders and round-trip into PoolFile JSON verifying zero image retention
        let mut rng = crate::data::Rng::new(77);
        let mut pool = PoolFile::default();
        let mut ps = PoolSoldier::new_random(1, &mut rng);
        let fs = head_sliders_26_to_face_sliders(&hs, &ps.look);
        ps.face_sliders = Some(fs);
        pool.soldiers.push(ps);
        let json = pool_to_json(&pool);
        assert!(!json.contains("a_test_portrait"));
        assert!(!json.contains("PNG"));
        assert!(json.contains("face_sliders"));

        let round = face_sliders_to_head_sliders_26(&fs);
        assert!(round.values.iter().all(|v| v.is_finite() && (-1.0..=1.0).contains(v)));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
