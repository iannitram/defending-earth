//! Versioned, checksummed `DE1S` v1 `SaveEnvelope`, external OS user-data directory
//! resolver, atomic `IRON MAN MODE` single-slot persistence, roll-preserving `FIXED DICE`
//! snapshots, and `BookOfCitations` storage.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value, json};

use crate::data::CitationKind;
use crate::dice::DiceSnapshot;

pub const SAVE_ENVELOPE_MAGIC: &str = "DE1S";
pub const SAVE_ENVELOPE_VERSION: u32 = 1;
pub const IRON_MAN_SLOT: &str = "ironman";
pub const DATA_DIR_ENV_OVERRIDE: &str = "DEFENDING_EARTH_DATA_DIR";
pub const CITATIONS_SCHEMA_VERSION: u32 = 1;

static TEMP_WRITE_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    InvalidPath(String),
    InvalidSlot(String),
    IronManSlotViolation(String),
    Io(String),
    Parse(String),
    UnsupportedVersion(u32),
    BadMagic(String),
    ChecksumMismatch { expected: String, actual: String },
    NotFound(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath(s) => write!(f, "invalid user-data path: {s}"),
            Self::InvalidSlot(s) => write!(f, "invalid save slot: {s}"),
            Self::IronManSlotViolation(s) => write!(f, "Iron Man slot violation: {s}"),
            Self::Io(s) => write!(f, "save I/O error: {s}"),
            Self::Parse(s) => write!(f, "save parse error: {s}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported save version: {v}"),
            Self::BadMagic(m) => write!(f, "bad save magic: {m}"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "save checksum mismatch (expected {expected}, got {actual})")
            }
            Self::NotFound(s) => write!(f, "save slot not found: {s}"),
        }
    }
}

impl std::error::Error for SaveError {}

fn normalize_lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn is_inside_forbidden(candidate: &Path, forbidden: Option<&Path>) -> bool {
    let Some(f) = forbidden else {
        return false;
    };
    if !f.is_absolute() {
        return false;
    }
    let clean_f = normalize_lexical(f);
    candidate.starts_with(&clean_f)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserDataPaths {
    pub root: PathBuf,
    pub saves_dir: PathBuf,
    pub pool_path: PathBuf,
    pub citations_path: PathBuf,
}

impl UserDataPaths {
    pub fn from_validated_root(
        root: PathBuf,
        repo_dir: Option<&Path>,
        cwd: Option<&Path>,
    ) -> Result<Self, SaveError> {
        if !root.is_absolute() {
            return Err(SaveError::InvalidPath(
                "user-data root must be absolute".to_string(),
            ));
        }
        let clean = normalize_lexical(&root);
        if is_inside_forbidden(&clean, repo_dir) {
            return Err(SaveError::InvalidPath(
                "user-data root must not be inside repository directory".to_string(),
            ));
        }
        if is_inside_forbidden(&clean, cwd) {
            return Err(SaveError::InvalidPath(
                "user-data root must not be inside launch cwd".to_string(),
            ));
        }
        Ok(Self {
            saves_dir: clean.join("saves"),
            pool_path: clean.join("pool.json"),
            citations_path: clean.join("citations.json"),
            root: clean,
        })
    }

    pub fn resolve_for_os(
        os: &str,
        override_root: Option<&Path>,
        xdg_data_home: Option<&Path>,
        home: Option<&Path>,
        appdata: Option<&Path>,
        repo_dir: Option<&Path>,
        cwd: Option<&Path>,
    ) -> Result<Self, SaveError> {
        if let Some(ov) = override_root {
            return Self::from_validated_root(ov.to_path_buf(), repo_dir, cwd);
        }
        let base = match os {
            "windows" => {
                let ad = appdata.filter(|p| p.is_absolute()).ok_or_else(|| {
                    SaveError::InvalidPath("missing absolute APPDATA".to_string())
                })?;
                ad.join("DefendingEarth")
            }
            "macos" => {
                let hm = home
                    .filter(|p| p.is_absolute())
                    .ok_or_else(|| SaveError::InvalidPath("missing absolute HOME".to_string()))?;
                hm.join("Library")
                    .join("Application Support")
                    .join("DefendingEarth")
            }
            _ => {
                if let Some(xdg) = xdg_data_home.filter(|p| p.is_absolute()) {
                    xdg.join("defending-earth")
                } else {
                    let hm = home.filter(|p| p.is_absolute()).ok_or_else(|| {
                        SaveError::InvalidPath(
                            "missing absolute XDG_DATA_HOME and HOME".to_string(),
                        )
                    })?;
                    hm.join(".local").join("share").join("defending-earth")
                }
            }
        };
        Self::from_validated_root(base, repo_dir, cwd)
    }

    pub fn resolve_default() -> Result<Self, SaveError> {
        let ov = std::env::var_os(DATA_DIR_ENV_OVERRIDE).map(PathBuf::from);
        let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
        let repo_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let cwd = std::env::current_dir().ok();
        Self::resolve_for_os(
            std::env::consts::OS,
            ov.as_deref(),
            xdg.as_deref(),
            home.as_deref(),
            appdata.as_deref(),
            Some(repo_dir),
            cwd.as_deref(),
        )
    }

    pub fn slot_path(&self, slot: &str) -> Result<PathBuf, SaveError> {
        validate_slot_name(slot)?;
        Ok(self.saves_dir.join(format!("{slot}.json")))
    }

    pub fn backup_slot_path(&self, slot: &str) -> Result<PathBuf, SaveError> {
        validate_slot_name(slot)?;
        Ok(self.saves_dir.join(format!("{slot}.json.bak")))
    }
}

pub fn validate_slot_name(slot: &str) -> Result<(), SaveError> {
    if slot == IRON_MAN_SLOT {
        return Ok(());
    }
    for n in 1..=8u8 {
        if slot == format!("slot_{n}") {
            return Ok(());
        }
    }
    Err(SaveError::InvalidSlot(format!(
        "slot must be 'ironman' or 'slot_1'..'slot_8', got '{slot}'"
    )))
}

pub fn compute_checksum_hex(canonical_bytes: &[u8]) -> String {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    for (idx, &b) in canonical_bytes.iter().enumerate() {
        h1 ^= u64::from(b);
        h1 = h1.wrapping_mul(0x0000_0100_0000_01B3);
        h2 = h2
            .wrapping_add(u64::from(b).wrapping_mul((idx as u64).wrapping_add(1)))
            .rotate_left(13)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    format!("{h1:016x}{h2:016x}")
}

fn canonicalize_json(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut sorted: BTreeMap<String, Value> = BTreeMap::new();
            for (k, val) in map {
                sorted.insert(k.clone(), canonicalize_json(val));
            }
            let mut out = Map::new();
            for (k, val) in sorted {
                out.insert(k, val);
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(canonicalize_json).collect()),
        other => other.clone(),
    }
}

fn write_bytes_atomic(target: &Path, backup: Option<&Path>, bytes: &[u8]) -> Result<(), SaveError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| SaveError::Io(e.to_string()))?;
    }
    if let Some(bak) = backup {
        if target.is_file() {
            let _ = fs::copy(target, bak);
        }
    }
    let nonce = TEMP_WRITE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp_name = format!(
        "{}.tmp.{pid}.{nonce}",
        target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("save.json")
    );
    let tmp_path = target.with_file_name(tmp_name);
    {
        let mut f = File::create(&tmp_path).map_err(|e| SaveError::Io(e.to_string()))?;
        f.write_all(bytes).map_err(|e| SaveError::Io(e.to_string()))?;
        f.sync_all().map_err(|e| SaveError::Io(e.to_string()))?;
    }
    fs::rename(&tmp_path, target).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        SaveError::Io(e.to_string())
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct SaveEnvelope {
    pub magic: String,
    pub version: u32,
    pub slot: String,
    pub iron_man: bool,
    pub fixed_dice: bool,
    pub campaign_seed: u64,
    pub battles_started: u32,
    pub turn_number: u32,
    pub timestamp_label: String,
    pub campaign_dice: DiceSnapshot,
    pub battle_dice: Option<DiceSnapshot>,
    pub payload: Value,
    pub checksum_hex: String,
}

impl SaveEnvelope {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        slot: &str,
        iron_man: bool,
        fixed_dice: bool,
        campaign_seed: u64,
        battles_started: u32,
        turn_number: u32,
        timestamp_label: impl Into<String>,
        campaign_dice: DiceSnapshot,
        battle_dice: Option<DiceSnapshot>,
        payload: Value,
    ) -> Result<Self, SaveError> {
        validate_slot_name(slot)?;
        if iron_man && slot != IRON_MAN_SLOT {
            return Err(SaveError::IronManSlotViolation(format!(
                "Iron Man saves must target '{IRON_MAN_SLOT}', got '{slot}'"
            )));
        }
        let mut env = Self {
            magic: SAVE_ENVELOPE_MAGIC.to_string(),
            version: SAVE_ENVELOPE_VERSION,
            slot: slot.to_string(),
            iron_man,
            fixed_dice,
            campaign_seed,
            battles_started,
            turn_number,
            timestamp_label: timestamp_label.into(),
            campaign_dice,
            battle_dice,
            payload,
            checksum_hex: String::new(),
        };
        env.checksum_hex = env.compute_expected_checksum()?;
        Ok(env)
    }

    fn body_without_checksum(&self) -> Value {
        canonicalize_json(&json!({
            "magic": self.magic,
            "version": self.version,
            "slot": self.slot,
            "iron_man": self.iron_man,
            "fixed_dice": self.fixed_dice,
            "campaign_seed": self.campaign_seed,
            "battles_started": self.battles_started,
            "turn_number": self.turn_number,
            "timestamp_label": self.timestamp_label,
            "campaign_dice": self.campaign_dice.to_json(),
            "battle_dice": self.battle_dice.as_ref().map(DiceSnapshot::to_json),
            "payload": self.payload,
        }))
    }

    pub fn compute_expected_checksum(&self) -> Result<String, SaveError> {
        let canonical = serde_json::to_vec(&self.body_without_checksum())
            .map_err(|e| SaveError::Parse(e.to_string()))?;
        Ok(compute_checksum_hex(&canonical))
    }

    pub fn to_json_bytes(&self) -> Result<Vec<u8>, SaveError> {
        let expected = self.compute_expected_checksum()?;
        let full = canonicalize_json(&json!({
            "magic": self.magic,
            "version": self.version,
            "slot": self.slot,
            "iron_man": self.iron_man,
            "fixed_dice": self.fixed_dice,
            "campaign_seed": self.campaign_seed,
            "battles_started": self.battles_started,
            "turn_number": self.turn_number,
            "timestamp_label": self.timestamp_label,
            "campaign_dice": self.campaign_dice.to_json(),
            "battle_dice": self.battle_dice.as_ref().map(DiceSnapshot::to_json),
            "payload": self.payload,
            "checksum_hex": expected,
        }));
        serde_json::to_vec_pretty(&full).map_err(|e| SaveError::Parse(e.to_string()))
    }

    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, SaveError> {
        let v: Value = serde_json::from_slice(bytes).map_err(|e| SaveError::Parse(e.to_string()))?;
        let obj = v
            .as_object()
            .ok_or_else(|| SaveError::Parse("save envelope must be JSON object".to_string()))?;

        let magic = obj
            .get("magic")
            .and_then(Value::as_str)
            .ok_or_else(|| SaveError::Parse("missing magic".to_string()))?
            .to_string();
        if magic != SAVE_ENVELOPE_MAGIC {
            return Err(SaveError::BadMagic(magic));
        }

        let version = obj
            .get("version")
            .and_then(Value::as_u64)
            .ok_or_else(|| SaveError::Parse("missing version".to_string()))? as u32;
        if version != SAVE_ENVELOPE_VERSION {
            return Err(SaveError::UnsupportedVersion(version));
        }

        let slot = obj
            .get("slot")
            .and_then(Value::as_str)
            .ok_or_else(|| SaveError::Parse("missing slot".to_string()))?
            .to_string();
        validate_slot_name(&slot)?;

        let iron_man = obj
            .get("iron_man")
            .and_then(Value::as_bool)
            .ok_or_else(|| SaveError::Parse("missing iron_man".to_string()))?;
        if iron_man && slot != IRON_MAN_SLOT {
            return Err(SaveError::IronManSlotViolation(slot));
        }

        let fixed_dice = obj
            .get("fixed_dice")
            .and_then(Value::as_bool)
            .ok_or_else(|| SaveError::Parse("missing fixed_dice".to_string()))?;
        let campaign_seed = obj
            .get("campaign_seed")
            .and_then(Value::as_u64)
            .ok_or_else(|| SaveError::Parse("missing campaign_seed".to_string()))?;
        let battles_started = obj
            .get("battles_started")
            .and_then(Value::as_u64)
            .ok_or_else(|| SaveError::Parse("missing battles_started".to_string()))?
            as u32;
        let turn_number = obj
            .get("turn_number")
            .and_then(Value::as_u64)
            .ok_or_else(|| SaveError::Parse("missing turn_number".to_string()))?
            as u32;
        let timestamp_label = obj
            .get("timestamp_label")
            .and_then(Value::as_str)
            .ok_or_else(|| SaveError::Parse("missing timestamp_label".to_string()))?
            .to_string();

        let camp_val = obj
            .get("campaign_dice")
            .ok_or_else(|| SaveError::Parse("missing campaign_dice".to_string()))?;
        let campaign_dice = DiceSnapshot::from_json(camp_val).map_err(SaveError::Parse)?;

        let battle_dice = match obj.get("battle_dice") {
            None | Some(Value::Null) => None,
            Some(bv) => Some(DiceSnapshot::from_json(bv).map_err(SaveError::Parse)?),
        };

        let payload = obj.get("payload").cloned().unwrap_or(Value::Null);
        let checksum_hex = obj
            .get("checksum_hex")
            .and_then(Value::as_str)
            .ok_or_else(|| SaveError::Parse("missing checksum_hex".to_string()))?
            .to_string();

        let env = Self {
            magic,
            version,
            slot,
            iron_man,
            fixed_dice,
            campaign_seed,
            battles_started,
            turn_number,
            timestamp_label,
            campaign_dice,
            battle_dice,
            payload,
            checksum_hex: checksum_hex.clone(),
        };
        let expected = env.compute_expected_checksum()?;
        if expected != checksum_hex {
            return Err(SaveError::ChecksumMismatch {
                expected,
                actual: checksum_hex,
            });
        }
        Ok(env)
    }

    pub fn save_atomic(&self, paths: &UserDataPaths) -> Result<PathBuf, SaveError> {
        validate_slot_name(&self.slot)?;
        if self.iron_man && self.slot != IRON_MAN_SLOT {
            return Err(SaveError::IronManSlotViolation(self.slot.clone()));
        }
        // Prevent branching an active Iron Man campaign seed into slot_1..slot_8.
        if self.slot != IRON_MAN_SLOT {
            if let Ok(active_im) = Self::load_verified(paths, IRON_MAN_SLOT) {
                if active_im.iron_man && active_im.campaign_seed == self.campaign_seed {
                    return Err(SaveError::IronManSlotViolation(format!(
                        "cannot branch active Iron Man seed {} into '{}'",
                        self.campaign_seed, self.slot
                    )));
                }
            }
        }
        let target = paths.slot_path(&self.slot)?;
        let backup = paths.backup_slot_path(&self.slot)?;
        let bytes = self.to_json_bytes()?;
        write_bytes_atomic(&target, Some(&backup), &bytes)?;
        Ok(target)
    }

    pub fn load_verified(paths: &UserDataPaths, slot: &str) -> Result<Self, SaveError> {
        let primary = paths.slot_path(slot)?;
        let backup = paths.backup_slot_path(slot)?;
        match fs::read(&primary) {
            Ok(bytes) => match Self::from_json_bytes(&bytes) {
                Ok(env) => Ok(env),
                Err(primary_err) => {
                    if let Ok(bak_bytes) = fs::read(&backup) {
                        if let Ok(recovered) = Self::from_json_bytes(&bak_bytes) {
                            let _ = write_bytes_atomic(&primary, None, &bak_bytes);
                            return Ok(recovered);
                        }
                    }
                    Err(primary_err)
                }
            },
            Err(_) => {
                if let Ok(bak_bytes) = fs::read(&backup) {
                    if let Ok(recovered) = Self::from_json_bytes(&bak_bytes) {
                        let _ = write_bytes_atomic(&primary, None, &bak_bytes);
                        return Ok(recovered);
                    }
                }
                Err(SaveError::NotFound(slot.to_string()))
            }
        }
    }

    pub fn wipe_iron_man_slot(paths: &UserDataPaths) -> Result<(), SaveError> {
        let primary = paths.slot_path(IRON_MAN_SLOT)?;
        let backup = paths.backup_slot_path(IRON_MAN_SLOT)?;
        if primary.exists() {
            fs::remove_file(&primary).map_err(|e| SaveError::Io(e.to_string()))?;
        }
        if backup.exists() {
            fs::remove_file(&backup).map_err(|e| SaveError::Io(e.to_string()))?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CitationChronicleEntry {
    pub citation: String,
    pub earned_by: String,
    pub mission_name: String,
    pub date_label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookOfCitations {
    pub entries: BTreeMap<String, CitationChronicleEntry>,
}

impl BookOfCitations {
    pub fn record_first_earned(
        &mut self,
        kind: CitationKind,
        earned_by: &str,
        mission_name: &str,
        date_label: &str,
    ) -> bool {
        let key = kind.name().to_string();
        if self.entries.contains_key(&key) {
            return false;
        }
        self.entries.insert(
            key.clone(),
            CitationChronicleEntry {
                citation: key,
                earned_by: earned_by.to_string(),
                mission_name: mission_name.to_string(),
                date_label: date_label.to_string(),
            },
        );
        true
    }

    pub fn merge_known_citations(&mut self, known: &[CitationKind]) {
        for &ck in known {
            let _ = self.record_first_earned(ck, "Hearth Archive", "Prior Campaign", "2027");
        }
    }

    pub fn known_citation_kinds(&self) -> Vec<CitationKind> {
        CitationKind::ALL
            .into_iter()
            .filter(|ck| self.entries.contains_key(ck.name()))
            .collect()
    }

    pub fn save_atomic(&self, paths: &UserDataPaths) -> Result<(), SaveError> {
        let mut map = Map::new();
        for (k, e) in &self.entries {
            map.insert(
                k.clone(),
                json!({
                    "citation": e.citation,
                    "earned_by": e.earned_by,
                    "mission_name": e.mission_name,
                    "date_label": e.date_label,
                }),
            );
        }
        let doc = json!({
            "version": CITATIONS_SCHEMA_VERSION,
            "entries": Value::Object(map),
        });
        let bytes = serde_json::to_vec_pretty(&doc).map_err(|e| SaveError::Parse(e.to_string()))?;
        write_bytes_atomic(&paths.citations_path, None, &bytes)
    }

    pub fn load_or_default(paths: &UserDataPaths) -> Result<Self, SaveError> {
        if !paths.citations_path.is_file() {
            return Ok(Self::default());
        }
        let bytes = fs::read(&paths.citations_path).map_err(|e| SaveError::Io(e.to_string()))?;
        let v: Value = serde_json::from_slice(&bytes).map_err(|e| SaveError::Parse(e.to_string()))?;
        let mut entries = BTreeMap::new();
        if let Some(obj) = v.get("entries").and_then(Value::as_object) {
            for (k, item) in obj {
                let earned_by = item
                    .get("earned_by")
                    .and_then(Value::as_str)
                    .unwrap_or("Unknown")
                    .to_string();
                let mission_name = item
                    .get("mission_name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let date_label = item
                    .get("date_label")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                entries.insert(
                    k.clone(),
                    CitationChronicleEntry {
                        citation: k.clone(),
                        earned_by,
                        mission_name,
                        date_label,
                    },
                );
            }
        }
        Ok(Self { entries })
    }
}


/// Wave 26 / Wave 27: serializes per-soldier `species` + `face_sliders` metadata into JSON
/// (`roster_meta`) for `SaveEnvelope` persistence without storing any bitmap photos.
pub fn encode_roster_meta_json(soldiers: &[crate::data::Soldier]) -> Value {
    let entries: Vec<Value> = soldiers
        .iter()
        .map(|s| {
            let mut obj = Map::new();
            obj.insert("id".to_string(), json!(s.id));
            obj.insert("name".to_string(), json!(s.name));
            obj.insert("species".to_string(), json!(s.history.species.id()));
            if let Some(fs) = &s.history.face_sliders {
                obj.insert("face_sliders".to_string(), fs.to_json_value());
            }
            Value::Object(obj)
        })
        .collect();
    Value::Array(entries)
}

/// Wave 26 / Wave 27: restores per-soldier `species` + `face_sliders` from a `SaveEnvelope`
/// payload's `"roster_meta"` array (matched by `id`, falling back to positional index).
pub fn decode_roster_meta_into_soldiers(payload: &Value, soldiers: &mut [crate::data::Soldier]) -> usize {
    let Some(arr) = payload.get("roster_meta").and_then(Value::as_array) else {
        return 0;
    };
    let mut restored = 0usize;
    for (idx, entry) in arr.iter().enumerate() {
        let Some(obj) = entry.as_object() else { continue; };
        let id = obj.get("id").and_then(Value::as_u64).map(|v| v as usize);
        let pos = id
            .and_then(|sid| soldiers.iter().position(|s| s.id == sid))
            .unwrap_or(idx);
        let Some(sol) = soldiers.get_mut(pos) else { continue; };
        if let Some(sp_str) = obj.get("species").and_then(Value::as_str) {
            sol.history.species = crate::refugees::Species::from_id(sp_str);
        }
        sol.history.face_sliders = obj
            .get("face_sliders")
            .and_then(crate::head_sliders::FaceSliders::from_json_value);
        restored += 1;
    }
    restored
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dice::Dice;

    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TempGuard(PathBuf);
    impl TempGuard {
        fn new(tag: &str) -> Self {
            let n = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("de_saves_{tag}_{}_{}", std::process::id(), n));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).expect("temp dir");
            Self(p)
        }
    }
    impl Drop for TempGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resolves_os_user_data_paths_across_linux_windows_macos() {
        let repo = Path::new("/opt/build/defending-earth");
        let cwd = Path::new("/opt/run/cwd");

        let p_xdg = UserDataPaths::resolve_for_os(
            "linux",
            None,
            Some(Path::new("/var/lib/de_test/xdg")),
            Some(Path::new("/var/lib/de_test/acct")),
            None,
            Some(repo),
            Some(cwd),
        )
        .unwrap();
        assert_eq!(p_xdg.root, PathBuf::from("/var/lib/de_test/xdg/defending-earth"));

        let p_linux_fb = UserDataPaths::resolve_for_os(
            "linux",
            None,
            None,
            Some(Path::new("/var/lib/de_test/acct")),
            None,
            Some(repo),
            Some(cwd),
        )
        .unwrap();
        assert_eq!(
            p_linux_fb.root,
            PathBuf::from("/var/lib/de_test/acct/.local/share/defending-earth")
        );

        let p_win = UserDataPaths::resolve_for_os(
            "windows",
            None,
            None,
            None,
            Some(Path::new("/var/lib/de_test/roaming")),
            Some(repo),
            Some(cwd),
        )
        .unwrap();
        assert_eq!(p_win.root, PathBuf::from("/var/lib/de_test/roaming/DefendingEarth"));

        let p_mac = UserDataPaths::resolve_for_os(
            "macos",
            None,
            None,
            Some(Path::new("/var/lib/de_test/acct")),
            None,
            Some(repo),
            Some(cwd),
        )
        .unwrap();
        assert_eq!(
            p_mac.root,
            PathBuf::from("/var/lib/de_test/acct/Library/Application Support/DefendingEarth")
        );
    }

    #[test]
    fn rejects_relative_repo_and_cwd_paths() {
        let repo = Path::new("/opt/build/defending-earth");
        let cwd = Path::new("/opt/run/cwd");
        assert!(UserDataPaths::from_validated_root(PathBuf::from("relative/saves"), Some(repo), Some(cwd)).is_err());
        assert!(UserDataPaths::from_validated_root(repo.join("saves"), Some(repo), Some(cwd)).is_err());
        assert!(UserDataPaths::from_validated_root(cwd.join("userdata"), Some(repo), Some(cwd)).is_err());
    }

    #[test]
    fn save_envelope_roundtrip_and_checksum_tamper_detection() {
        let tg = TempGuard::new("tamper");
        let paths = UserDataPaths::from_validated_root(tg.0.join("data"), None, None).unwrap();
        let mut d = Dice::from_seed(2027);
        let _ = d.check("trooper", "shot", 65);
        let env = SaveEnvelope::new(
            "slot_1",
            false,
            true,
            2027,
            1,
            3,
            "Dec 30, 7:15pm",
            d.snapshot(),
            None,
            json!({"funds": 2500000}),
        )
        .unwrap();
        let p = env.save_atomic(&paths).unwrap();
        let loaded = SaveEnvelope::load_verified(&paths, "slot_1").unwrap();
        assert_eq!(loaded, env);

        let tampered = fs::read_to_string(&p)
            .unwrap()
            .replace("2500000", "9999999");
        fs::write(&p, tampered).unwrap();
        assert!(matches!(
            SaveEnvelope::load_verified(&paths, "slot_1"),
            Err(SaveError::ChecksumMismatch { .. })
        ));
    }

    #[test]
    fn iron_man_enforces_single_slot_and_recovers_from_interrupted_write() {
        let tg = TempGuard::new("ironman");
        let paths = UserDataPaths::from_validated_root(tg.0.join("data"), None, None).unwrap();
        let d = Dice::from_seed(45);

        assert!(SaveEnvelope::new("slot_1", true, true, 45, 1, 1, "7:00pm", d.snapshot(), None, json!({})).is_err());

        let env1 = SaveEnvelope::new(IRON_MAN_SLOT, true, true, 45, 1, 1, "7:00pm", d.snapshot(), None, json!({"t": 1})).unwrap();
        env1.save_atomic(&paths).unwrap();
        let env2 = SaveEnvelope::new(IRON_MAN_SLOT, true, true, 45, 1, 2, "7:05pm", d.snapshot(), None, json!({"t": 2})).unwrap();
        let p = env2.save_atomic(&paths).unwrap();

        let branch = SaveEnvelope::new("slot_2", false, true, 45, 1, 2, "7:06pm", d.snapshot(), None, json!({})).unwrap();
        assert!(branch.save_atomic(&paths).is_err());

        fs::write(&p, b"{corrupted").unwrap();
        let recovered = SaveEnvelope::load_verified(&paths, IRON_MAN_SLOT).unwrap();
        assert_eq!(recovered.turn_number, 1);

        SaveEnvelope::wipe_iron_man_slot(&paths).unwrap();
        assert!(SaveEnvelope::load_verified(&paths, IRON_MAN_SLOT).is_err());
    }

    #[test]
    fn fixed_dice_save_and_reload_prevents_roll_scumming() {
        let tg = TempGuard::new("fixed_dice");
        let paths = UserDataPaths::from_validated_root(tg.0.join("data"), None, None).unwrap();
        let mut live = Dice::from_seed(0xABCD_2027);
        for _ in 0..15 {
            let _ = live.check_roll("s", "shot", 55);
        }
        let env = SaveEnvelope::new(
            "slot_3",
            false,
            true,
            0xABCD_2027,
            2,
            4,
            "8:10pm",
            live.snapshot(),
            None,
            json!({}),
        )
        .unwrap();
        env.save_atomic(&paths).unwrap();

        let expected: Vec<(bool, i32)> = (0..30).map(|_| live.check_roll("s", "shot", 55)).collect();
        let reloaded = SaveEnvelope::load_verified(&paths, "slot_3").unwrap();
        let mut restored = Dice::from_snapshot(&reloaded.campaign_dice);
        let actual: Vec<(bool, i32)> = (0..30).map(|_| restored.check_roll("s", "shot", 55)).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn book_of_citations_persists_and_deduplicates_deterministically() {
        let tg = TempGuard::new("citations");
        let paths = UserDataPaths::from_validated_root(tg.0.join("data"), None, None).unwrap();
        let mut book = BookOfCitations::default();
        assert!(book.record_first_earned(CitationKind::Ranger, "V. Lin", "OP #1", "JAN 2027"));
        assert!(!book.record_first_earned(CitationKind::Ranger, "K. Ito", "OP #2", "FEB 2027"));
        book.merge_known_citations(&[CitationKind::Ghost, CitationKind::Ranger]);
        book.save_atomic(&paths).unwrap();

        let loaded = BookOfCitations::load_or_default(&paths).unwrap();
        assert_eq!(loaded, book);
        assert_eq!(loaded.entries["RANGER"].earned_by, "V. Lin");
        assert_eq!(loaded.known_citation_kinds().len(), 2);
    }

    #[test]
    fn roster_meta_round_trips_species_and_face_sliders() {
        let mut rng = crate::data::Rng::new(2027);
        let look = crate::data::Look::random(&mut rng);
        let stats = crate::refugees::species_starting_stats(crate::refugees::Species::Regent);
        let hp = stats.health;
        let tu = stats.tu;
        let fs = crate::head_sliders::FaceSliders::from_seed(0xCAFE_2027);
        let orig = vec![crate::data::Soldier {
            id: 42,
            name: "REGENT-1".to_string(),
            look,
            stats: stats.clone(),
            rank: 0,
            missions: 0,
            kills: 0,
            history: crate::data::SoldierHistory {
                species: crate::refugees::Species::Regent,
                face_sliders: Some(fs),
                ..Default::default()
            },
            weapon: crate::refugees::NO_WEAPON_SLOT,
            ammo: 0,
            spare: 0,
            armor: crate::refugees::ARMOR_IDX_REGENT_HARNESS,
            hp,
            stun: 0,
            wounds: 0,
            dead: false,
            wounded_days: 0,
            assigned: true,
            grenades: 0,
            smoke_grenades: 0,
            medkits: 0,
            tu,
            has_knife: false,
            unfed_days: 0,
        }];
        let payload = json!({ "roster_meta": encode_roster_meta_json(&orig) });
        let mut restored = orig.clone();
        restored[0].history.species = crate::refugees::Species::Human;
        restored[0].history.face_sliders = None;
        assert_eq!(decode_roster_meta_into_soldiers(&payload, &mut restored), 1);
        assert_eq!(restored[0].history.species, crate::refugees::Species::Regent);
        assert_eq!(restored[0].history.face_sliders, Some(fs));
    }
}
