//! Cross-machine save synchronization via `save-relay` (`v1.0.0-rc.5`)
//! with a strict headless runtime guard.

use std::collections::BTreeMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use save_relay::api::{Action as ApiAction, Held, Side, SyncReport};
use save_relay::creds::KeyringStore;
use save_relay::error::Error as RelayError;
#[allow(unused_imports)]
use save_relay::hub;
use save_relay::layout::Layout;
use save_relay::local::{Config, LocalStore};
use save_relay::manifest::{Manifest, SAVES_FROM_LAUNCHER};
use save_relay::platform::{AppDirs, PathVars};
use save_relay::remote::Remote;
use save_relay::session::{Connector, TransportConnector, unix_now};
use save_relay::sync::{
    Game as SyncGame, Resolve, Session as SyncSession, checkpoint, pull, push,
};

use crate::saves::UserDataPaths;

pub const SHIPPED_MANIFEST_JSON: &str = include_str!("../assets/save-relay.json");
pub const HUB_FEATURE_ENABLED: bool = true;
pub const CONFLICT_BACKUPS_DIR: &str = "conflict_backups";

const HEADLESS_DISABLE_FLAGS: &[&str] = &[
    "--demo",
    "--self-test",
    "--bench",
    "--bench-campaigns",
    "--agent-play",
    "--ai-test",
    "--screenshot",
];

pub fn should_disable_relay_for_args(args: &[String]) -> Option<&'static str> {
    for arg in args {
        for &flag in HEADLESS_DISABLE_FLAGS {
            if arg == flag {
                return Some(flag);
            }
        }
        if arg.starts_with("--bench-") {
            return Some("--bench-");
        }
    }
    None
}

pub fn default_manifest() -> Manifest {
    Manifest {
        format: 1,
        id: "defending-earth".to_string(),
        name: "Defending Earth".to_string(),
        saves: BTreeMap::new(),
        saves_from: Some(SAVES_FROM_LAUNCHER.to_string()),
        include: vec![
            "pool.json".to_string(),
            "citations.json".to_string(),
            "saves/*.json".to_string(),
        ],
        exclude: vec![
            "**/*.tmp*".to_string(),
            "**/*.bak".to_string(),
            "conflict_backups/**".to_string(),
        ],
        strict_scope: false,
    }
}

pub fn shipped_manifest() -> Manifest {
    serde_json::from_str::<Manifest>(SHIPPED_MANIFEST_JSON).unwrap_or_else(|_| default_manifest())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayConflictChoice {
    KeepServer,
    KeepLocal,
}

impl RelayConflictChoice {
    fn as_resolve(self) -> Resolve {
        match self {
            Self::KeepServer => Resolve::KeepServer,
            Self::KeepLocal => Resolve::KeepLocal,
        }
    }

    fn backup_label(self) -> &'static str {
        match self {
            Self::KeepServer => "keep_server",
            Self::KeepLocal => "keep_local",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayConflictSummary {
    pub local_device: String,
    pub local_updated_12h: String,
    pub local_summary: String,
    pub server_device: String,
    pub server_updated_12h: String,
    pub server_summary: String,
    pub backup_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayHeldSummary {
    pub device: String,
    pub since: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayBootOutcome {
    DisabledHeadless { reason: &'static str },
    SyncOff,
    Synced,
    HeldElsewhere(RelayHeldSummary),
    ConflictDetected(RelayConflictSummary),
    OfflineOrDeferred { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayPushOutcome {
    DisabledHeadless { reason: &'static str },
    SyncOff,
    Pushed,
    Noop,
    HeldElsewhere(RelayHeldSummary),
    ConflictDetected(RelayConflictSummary),
    OfflineOrDeferred { message: String },
}

enum RelayMode {
    DisabledHeadless {
        reason: &'static str,
    },
    SyncOff,
    ConfiguredLive {
        store: LocalStore,
        config: Config,
        remote: Option<Arc<dyn Remote>>,
        clock: fn() -> u64,
    },
    ConfiguredCustom {
        store: LocalStore,
        config: Config,
        remote: Arc<dyn Remote>,
        clock: fn() -> u64,
    },
}

pub struct SaveRelaySession {
    paths: UserDataPaths,
    manifest: Manifest,
    mode: RelayMode,
    lock_held: bool,
    live_network_or_keyring_calls: Arc<AtomicU64>,
    last_backup_path: Option<PathBuf>,
}

impl SaveRelaySession {
    pub fn from_cli_args(args: &[String], paths: UserDataPaths) -> Self {
        let counter = Arc::new(AtomicU64::new(0));
        if let Some(reason) = should_disable_relay_for_args(args) {
            return Self {
                paths,
                manifest: default_manifest(),
                mode: RelayMode::DisabledHeadless { reason },
                lock_held: false,
                live_network_or_keyring_calls: counter,
                last_backup_path: None,
            };
        }

        let manifest = shipped_manifest();
        let mode = match PathVars::current() {
            Ok(vars) => {
                let dirs = AppDirs::from_vars(&vars);
                let store = LocalStore::new(dirs);
                match store.load_config() {
                    Ok(Some(config)) => RelayMode::ConfiguredLive {
                        store,
                        config,
                        remote: None,
                        clock: unix_now,
                    },
                    Ok(None) | Err(RelayError::NotSetUp) => RelayMode::SyncOff,
                    Err(_) => RelayMode::SyncOff,
                }
            }
            Err(_) => RelayMode::SyncOff,
        };

        Self {
            paths,
            manifest,
            mode,
            lock_held: false,
            live_network_or_keyring_calls: counter,
            last_backup_path: None,
        }
    }

    pub fn with_custom_remote(
        paths: UserDataPaths,
        store: LocalStore,
        remote: Arc<dyn Remote>,
        config: Config,
        clock: fn() -> u64,
    ) -> Self {
        Self {
            paths,
            manifest: shipped_manifest(),
            mode: RelayMode::ConfiguredCustom {
                store,
                config,
                remote,
                clock,
            },
            lock_held: false,
            live_network_or_keyring_calls: Arc::new(AtomicU64::new(0)),
            last_backup_path: None,
        }
    }

    pub fn live_calls(&self) -> u64 {
        self.live_network_or_keyring_calls.load(Ordering::Relaxed)
    }

    pub fn is_disabled(&self) -> bool {
        matches!(self.mode, RelayMode::DisabledHeadless { .. })
    }

    pub fn is_lock_held(&self) -> bool {
        self.lock_held
    }

    pub fn last_backup_path(&self) -> Option<&Path> {
        self.last_backup_path.as_deref()
    }

    pub fn pull_on_boot(&mut self) -> RelayBootOutcome {
        self.run_pull(None, false)
    }

    pub fn recheck_held(&mut self) -> RelayBootOutcome {
        self.run_pull(None, false)
    }

    pub fn resolve_held_play_anyway(&mut self) -> RelayBootOutcome {
        self.run_pull(None, true)
    }

    pub fn resolve_conflict(
        &mut self,
        choice: RelayConflictChoice,
    ) -> std::result::Result<RelayBootOutcome, String> {
        if let RelayMode::DisabledHeadless { reason } = self.mode {
            return Ok(RelayBootOutcome::DisabledHeadless { reason });
        }
        if matches!(self.mode, RelayMode::SyncOff) {
            return Ok(RelayBootOutcome::SyncOff);
        }

        let now = self.current_time();
        let backup_dir = create_local_conflict_backup(&self.paths, now, choice.backup_label())?;
        self.last_backup_path = Some(backup_dir);

        Ok(self.run_pull(Some(choice.as_resolve()), false))
    }

    pub fn push_on_save(&mut self) -> RelayPushOutcome {
        match &self.mode {
            RelayMode::DisabledHeadless { reason } => {
                return RelayPushOutcome::DisabledHeadless { reason };
            }
            RelayMode::SyncOff => return RelayPushOutcome::SyncOff,
            RelayMode::ConfiguredLive { .. } | RelayMode::ConfiguredCustom { .. } => {}
        }

        let Some((remote, store, config, now)) = self.acquire_remote_context() else {
            return RelayPushOutcome::OfflineOrDeferred {
                message: "Save-relay remote unavailable; save kept locally.".to_string(),
            };
        };

        let layout = match Layout::new(&config.root) {
            Ok(layout) => layout,
            Err(err) => {
                return RelayPushOutcome::OfflineOrDeferred {
                    message: format_relay_error(&err),
                };
            }
        };

        let game = self.sync_game();
        let session = SyncSession {
            remote: remote.as_ref(),
            layout,
            device: config.device.clone(),
            now,
        };

        match checkpoint(&session, &game, &store, None) {
            Ok(report) => self.interpret_push_report(report, true),
            Err(err) => RelayPushOutcome::OfflineOrDeferred {
                message: format_relay_error(&err),
            },
        }
    }

    pub fn push_on_exit(&mut self) -> RelayPushOutcome {
        match &self.mode {
            RelayMode::DisabledHeadless { reason } => {
                return RelayPushOutcome::DisabledHeadless { reason };
            }
            RelayMode::SyncOff => return RelayPushOutcome::SyncOff,
            RelayMode::ConfiguredLive { .. } | RelayMode::ConfiguredCustom { .. } => {}
        }

        let Some((remote, store, config, now)) = self.acquire_remote_context() else {
            return RelayPushOutcome::OfflineOrDeferred {
                message: "Save-relay remote unavailable on exit; saves remain local.".to_string(),
            };
        };

        let layout = match Layout::new(&config.root) {
            Ok(layout) => layout,
            Err(err) => {
                return RelayPushOutcome::OfflineOrDeferred {
                    message: format_relay_error(&err),
                };
            }
        };

        let game = self.sync_game();
        let session = SyncSession {
            remote: remote.as_ref(),
            layout,
            device: config.device.clone(),
            now,
        };

        match push(&session, &game, &store, None) {
            Ok(report) => {
                let outcome = self.interpret_push_report(report, false);
                if matches!(outcome, RelayPushOutcome::Pushed | RelayPushOutcome::Noop) {
                    self.lock_held = false;
                }
                outcome
            }
            Err(err) => RelayPushOutcome::OfflineOrDeferred {
                message: format_relay_error(&err),
            },
        }
    }

    fn run_pull(&mut self, resolve: Option<Resolve>, anyway: bool) -> RelayBootOutcome {
        match &self.mode {
            RelayMode::DisabledHeadless { reason } => {
                return RelayBootOutcome::DisabledHeadless { reason };
            }
            RelayMode::SyncOff => return RelayBootOutcome::SyncOff,
            RelayMode::ConfiguredLive { .. } | RelayMode::ConfiguredCustom { .. } => {}
        }

        let Some((remote, store, config, now)) = self.acquire_remote_context() else {
            return RelayBootOutcome::OfflineOrDeferred {
                message: "Save-relay remote unavailable; continuing offline.".to_string(),
            };
        };

        let layout = match Layout::new(&config.root) {
            Ok(layout) => layout,
            Err(err) => {
                return RelayBootOutcome::OfflineOrDeferred {
                    message: format_relay_error(&err),
                };
            }
        };

        let game = self.sync_game();
        let session = SyncSession {
            remote: remote.as_ref(),
            layout,
            device: config.device.clone(),
            now,
        };

        match pull(&session, &game, &store, resolve, anyway) {
            Ok(report) => self.interpret_boot_report(report),
            Err(err) => RelayBootOutcome::OfflineOrDeferred {
                message: format_relay_error(&err),
            },
        }
    }

    fn sync_game(&self) -> SyncGame {
        SyncGame {
            manifest: self.manifest.clone(),
            saves_dir: self.paths.root.clone(),
        }
    }

    fn current_time(&self) -> u64 {
        match &self.mode {
            RelayMode::ConfiguredLive { clock, .. }
            | RelayMode::ConfiguredCustom { clock, .. } => clock(),
            RelayMode::DisabledHeadless { .. } | RelayMode::SyncOff => 0,
        }
    }

    fn acquire_remote_context(&mut self) -> Option<(Arc<dyn Remote>, LocalStore, Config, u64)> {
        match &mut self.mode {
            RelayMode::DisabledHeadless { .. } | RelayMode::SyncOff => None,
            RelayMode::ConfiguredCustom {
                store,
                config,
                remote,
                clock,
            } => Some((Arc::clone(remote), store.clone(), config.clone(), clock())),
            RelayMode::ConfiguredLive {
                store,
                config,
                remote,
                clock,
            } => {
                if let Some(existing) = remote.as_ref() {
                    return Some((Arc::clone(existing), store.clone(), config.clone(), clock()));
                }
                let opened = open_live_remote(config, &self.live_network_or_keyring_calls)?;
                *remote = Some(Arc::clone(&opened));
                Some((opened, store.clone(), config.clone(), clock()))
            }
        }
    }

    fn interpret_boot_report(&mut self, report: SyncReport) -> RelayBootOutcome {
        match report.sync.action {
            ApiAction::Noop | ApiAction::Adopted | ApiAction::Pulled | ApiAction::Pushed => {
                self.lock_held = true;
                RelayBootOutcome::Synced
            }
            ApiAction::Held => {
                self.lock_held = false;
                RelayBootOutcome::HeldElsewhere(summarize_held(report.held.as_ref()))
            }
            ApiAction::Conflict => {
                self.lock_held = false;
                RelayBootOutcome::ConflictDetected(summarize_conflict(
                    &report,
                    self.last_backup_path.clone(),
                ))
            }
            ApiAction::Offline | ApiAction::Deferred => RelayBootOutcome::OfflineOrDeferred {
                message: "Save-relay deferred sync; continuing with local saves.".to_string(),
            },
        }
    }

    fn interpret_push_report(&mut self, report: SyncReport, keep_lock: bool) -> RelayPushOutcome {
        match report.sync.action {
            ApiAction::Pushed | ApiAction::Adopted => {
                self.lock_held = keep_lock;
                RelayPushOutcome::Pushed
            }
            ApiAction::Noop | ApiAction::Pulled => {
                self.lock_held = keep_lock;
                RelayPushOutcome::Noop
            }
            ApiAction::Held => {
                RelayPushOutcome::HeldElsewhere(summarize_held(report.held.as_ref()))
            }
            ApiAction::Conflict => RelayPushOutcome::ConflictDetected(summarize_conflict(
                &report,
                self.last_backup_path.clone(),
            )),
            ApiAction::Offline | ApiAction::Deferred => RelayPushOutcome::OfflineOrDeferred {
                message: "Save-relay deferred push; local saves remain intact.".to_string(),
            },
        }
    }
}

impl Drop for SaveRelaySession {
    fn drop(&mut self) {
        if self.is_disabled() || !self.lock_held {
            return;
        }
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _ = self.push_on_exit();
        }));
    }
}

fn open_live_remote(config: &Config, live_calls: &AtomicU64) -> Option<Arc<dyn Remote>> {
    live_calls.fetch_add(1, Ordering::Relaxed);
    let creds = KeyringStore::new();
    let connector = TransportConnector::live();
    let opened = connector.open(config, &creds).ok()?;
    Some(Arc::from(opened.remote))
}

fn format_unix_12h(ts: u64) -> String {
    let day_secs = ts % 86_400;
    let hour = ((day_secs / 3_600) % 24) as u8;
    let minute = ((day_secs % 3_600) / 60) as u8;
    crate::design_tokens::format_time_12h(hour, minute)
}

fn parse_iso_or_unix_to_12h(raw: &str) -> String {
    if let Ok(ts) = raw.trim().parse::<u64>() {
        return format_unix_12h(ts);
    }
    if let Some(t_pos) = raw.find('T') {
        let time_part = &raw[t_pos + 1..];
        let mut parts = time_part.split(':');
        if let (Some(h_str), Some(m_str)) = (parts.next(), parts.next()) {
            if let (Ok(h), Ok(m)) = (h_str.parse::<u8>(), m_str.parse::<u8>()) {
                return crate::design_tokens::format_time_12h(h, m);
            }
        }
    }
    if raw.trim().is_empty() {
        "recently".to_string()
    } else {
        raw.to_string()
    }
}

fn summarize_held(held: Option<&Held>) -> RelayHeldSummary {
    match held {
        Some(h) => RelayHeldSummary {
            device: if h.device.is_empty() {
                "another device".to_string()
            } else {
                h.device.clone()
            },
            since: parse_iso_or_unix_to_12h(&h.since),
        },
        None => RelayHeldSummary {
            device: "another device".to_string(),
            since: "recently".to_string(),
        },
    }
}

fn summarize_side(side: Option<&Side>, fallback_device: &str) -> (String, String, String) {
    match side {
        Some(s) => {
            let dev = if s.device.is_empty() {
                fallback_device.to_string()
            } else {
                s.device.clone()
            };
            let when = parse_iso_or_unix_to_12h(&s.time);
            let detail = match s.revision {
                Some(rev) => format!("Revision #{rev}"),
                None => "Local saves".to_string(),
            };
            (dev, when, detail)
        }
        None => (
            fallback_device.to_string(),
            "recently".to_string(),
            "Modified saves".to_string(),
        ),
    }
}

fn summarize_conflict(report: &SyncReport, backup_path: Option<PathBuf>) -> RelayConflictSummary {
    let (local_device, local_updated_12h, mut local_summary) =
        summarize_side(report.sync.local.as_ref(), "this device");
    let (server_device, server_updated_12h, mut server_summary) =
        summarize_side(report.sync.server.as_ref(), "cloud server");

    if let Some(card) = report.local_card.as_ref() {
        if let Some(p) = card.place.as_deref().filter(|s| !s.is_empty()) {
            local_summary = p.to_string();
        }
    }
    if let Some(card) = report.server_card.as_ref() {
        if let Some(p) = card.place.as_deref().filter(|s| !s.is_empty()) {
            server_summary = p.to_string();
        }
    }

    RelayConflictSummary {
        local_device,
        local_updated_12h,
        local_summary,
        server_device,
        server_updated_12h,
        server_summary,
        backup_path,
    }
}

fn format_relay_error(err: &RelayError) -> String {
    match err {
        RelayError::NotSetUp => "Save sync is not configured.".to_string(),
        RelayError::AuthFailed => "Save sync authentication failed.".to_string(),
        RelayError::ReauthNeeded(msg) => format!("Save sync sign-in expired ({msg})."),
        RelayError::Unreachable(msg) => format!("Save sync server unreachable ({msg})."),
        RelayError::Busy(msg) => format!("Save sync is busy ({msg})."),
        other => format!("Save sync deferred ({other})."),
    }
}

pub fn create_local_conflict_backup(
    paths: &UserDataPaths,
    now: u64,
    label: &str,
) -> std::result::Result<PathBuf, String> {
    let base = paths.root.join(CONFLICT_BACKUPS_DIR);
    let mut candidate = base.join(format!("{now}_{label}"));
    let mut suffix = 1u32;
    while candidate.exists() {
        candidate = base.join(format!("{now}_{label}_{suffix}"));
        suffix += 1;
    }

    let saves_backup = candidate.join("saves");
    fs::create_dir_all(&saves_backup)
        .map_err(|e| format!("failed creating conflict backup directory: {e}"))?;

    if paths.pool_path.is_file() {
        fs::copy(&paths.pool_path, candidate.join("pool.json"))
            .map_err(|e| format!("failed backing up pool.json: {e}"))?;
    }
    if paths.citations_path.is_file() {
        fs::copy(&paths.citations_path, candidate.join("citations.json"))
            .map_err(|e| format!("failed backing up citations.json: {e}"))?;
    }
    if paths.saves_dir.is_dir() {
        let entries = fs::read_dir(&paths.saves_dir)
            .map_err(|e| format!("failed reading saves directory for backup: {e}"))?;
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Some(fname) = p.file_name() {
                    fs::copy(&p, saves_backup.join(fname))
                        .map_err(|e| format!("failed backing up save slot: {e}"))?;
                }
            }
        }
    }

    Ok(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use save_relay::local::FORMAT;
    use save_relay::remote::MemoryRemote;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempSandbox {
        dir: PathBuf,
    }

    impl TempSandbox {
        fn new(tag: &str) -> Self {
            let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "de_relay_test_{tag}_{}_{}",
                std::process::id(),
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create relay test sandbox");
            Self { dir }
        }

        fn make_device(&self, name: &str) -> (UserDataPaths, LocalStore, Config) {
            let root = self.dir.join(format!("{name}_userdata"));
            let cfg_dir = self.dir.join(format!("{name}_cfg"));
            let state_dir = self.dir.join(format!("{name}_state"));
            let fake_repo = self.dir.join("fake_repo");
            let fake_cwd = self.dir.join("fake_cwd");
            for d in [&root, &cfg_dir, &state_dir, &fake_repo, &fake_cwd] {
                fs::create_dir_all(d).expect("create device subdir");
            }
            fs::create_dir_all(root.join("saves")).expect("create saves dir");
            let paths = UserDataPaths::from_validated_root(
                root,
                Some(fake_repo.as_path()),
                Some(fake_cwd.as_path()),
            )
            .expect("valid user data paths");
            let store = LocalStore::new(AppDirs {
                config: cfg_dir,
                data: state_dir,
            });
            let config = Config {
                format: FORMAT,
                server: "https://relay.invalid/dav".to_string(),
                user: "commander".to_string(),
                root: "/SaveRelay".to_string(),
                device: name.to_string(),
            };
            store.save_config(&config).expect("save local relay config");
            (paths, store, config)
        }
    }

    impl Drop for TempSandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn clock_1000() -> u64 {
        1_700_001_000
    }
    fn clock_2000() -> u64 {
        1_700_002_000
    }
    fn clock_3000() -> u64 {
        1_700_003_000
    }

    #[test]
    fn headless_flags_disable_relay_with_zero_io() {
        let sb = TempSandbox::new("headless");
        let (paths, _, _) = sb.make_device("ci-runner");

        for flag in [
            "--demo",
            "--self-test",
            "--bench",
            "--bench-campaigns",
            "--bench-sea",
            "--ai-test",
            "--screenshot",
        ] {
            let args = vec!["defending_earth".to_string(), flag.to_string()];
            assert!(should_disable_relay_for_args(&args).is_some());

            let mut session = SaveRelaySession::from_cli_args(&args, paths.clone());
            assert!(session.is_disabled());
            assert!(matches!(
                session.pull_on_boot(),
                RelayBootOutcome::DisabledHeadless { .. }
            ));
            assert!(matches!(
                session.push_on_save(),
                RelayPushOutcome::DisabledHeadless { .. }
            ));
            assert!(matches!(
                session.push_on_exit(),
                RelayPushOutcome::DisabledHeadless { .. }
            ));
            assert_eq!(session.live_calls(), 0);
            assert!(!session.is_lock_held());
        }
    }

    #[test]
    fn manifest_json_validates_against_save_relay_manifest_parser() {
        let parsed: Manifest =
            serde_json::from_str(SHIPPED_MANIFEST_JSON).expect("parse assets/save-relay.json");
        assert_eq!(parsed.format, 1);
        assert_eq!(parsed.id, "defending-earth");
        assert_eq!(parsed.name, "Defending Earth");
        assert_eq!(parsed.saves_from.as_deref(), Some("launcher"));
        assert!(parsed.include.iter().any(|p| p == "pool.json"));
        assert!(parsed.include.iter().any(|p| p == "citations.json"));
        assert!(parsed.include.iter().any(|p| p == "saves/*.json"));
        assert!(std::hint::black_box(HUB_FEATURE_ENABLED));
    }

    #[test]
    fn two_devices_pull_and_push_saves_and_pool_json_over_memory_remote() {
        let sb = TempSandbox::new("two_devices");
        let remote: Arc<dyn Remote> = Arc::new(MemoryRemote::new());

        let (paths_a, store_a, cfg_a) = sb.make_device("desktop-linux");
        let (paths_b, store_b, cfg_b) = sb.make_device("steam-deck");

        let mut sess_a = SaveRelaySession::with_custom_remote(
            paths_a.clone(),
            store_a,
            Arc::clone(&remote),
            cfg_a,
            clock_1000,
        );
        assert_eq!(sess_a.pull_on_boot(), RelayBootOutcome::Synced);
        assert!(sess_a.is_lock_held());

        fs::write(&paths_a.pool_path, br#"{"version":1,"soldiers":[{"name":"A"}]}"#)
            .expect("write pool_a");
        fs::write(&paths_a.citations_path, br#"{"version":1,"entries":[]}"#)
            .expect("write citations_a");
        fs::write(
            paths_a.saves_dir.join("slot_1.json"),
            br#"{"slot":"slot_1","turn":4}"#,
        )
        .expect("write slot_1_a");

        assert_eq!(sess_a.push_on_exit(), RelayPushOutcome::Pushed);
        assert!(!sess_a.is_lock_held());
        assert_eq!(sess_a.live_calls(), 0);

        let mut sess_b = SaveRelaySession::with_custom_remote(
            paths_b.clone(),
            store_b,
            Arc::clone(&remote),
            cfg_b,
            clock_2000,
        );
        assert_eq!(sess_b.pull_on_boot(), RelayBootOutcome::Synced);
        assert_eq!(
            fs::read(&paths_b.pool_path).expect("pool_b"),
            fs::read(&paths_a.pool_path).expect("pool_a")
        );
        assert_eq!(
            fs::read(paths_b.saves_dir.join("slot_1.json")).expect("slot_1_b"),
            fs::read(paths_a.saves_dir.join("slot_1.json")).expect("slot_1_a")
        );
        let _ = sess_b.push_on_exit();
    }

    #[test]
    fn open_elsewhere_lock_blocks_second_device_until_first_exits_or_play_anyway() {
        let sb = TempSandbox::new("held_lock");
        let remote: Arc<dyn Remote> = Arc::new(MemoryRemote::new());

        let (paths_a, store_a, cfg_a) = sb.make_device("steam-deck");
        let (paths_b, store_b, cfg_b) = sb.make_device("desktop-win");

        fs::write(&paths_a.pool_path, br#"{"version":1,"soldiers":[]}"#).expect("seed pool");
        let mut sess_a = SaveRelaySession::with_custom_remote(
            paths_a.clone(),
            store_a,
            Arc::clone(&remote),
            cfg_a,
            clock_1000,
        );
        assert_eq!(sess_a.pull_on_boot(), RelayBootOutcome::Synced);
        fs::write(paths_a.saves_dir.join("ironman.json"), br#"{"turn":1}"#).expect("write turn 1");
        assert_eq!(sess_a.push_on_save(), RelayPushOutcome::Pushed);
        assert!(sess_a.is_lock_held(), "checkpoint keeps lock held");

        let mut sess_b = SaveRelaySession::with_custom_remote(
            paths_b,
            store_b,
            Arc::clone(&remote),
            cfg_b,
            clock_2000,
        );
        match sess_b.pull_on_boot() {
            RelayBootOutcome::HeldElsewhere(held) => {
                assert_eq!(held.device, "steam-deck");
                assert!(!held.since.is_empty());
            }
            other => panic!("expected HeldElsewhere, got {other:?}"),
        }

        assert!(matches!(
            sess_a.push_on_exit(),
            RelayPushOutcome::Pushed | RelayPushOutcome::Noop
        ));
        assert_eq!(sess_b.recheck_held(), RelayBootOutcome::Synced);
        assert!(sess_b.is_lock_held());

        match sess_a.pull_on_boot() {
            RelayBootOutcome::HeldElsewhere(held) => assert_eq!(held.device, "desktop-win"),
            other => panic!("expected HeldElsewhere from desktop-win, got {other:?}"),
        }
        assert_eq!(sess_a.resolve_held_play_anyway(), RelayBootOutcome::Synced);
        let _ = sess_a.push_on_exit();
        let _ = sess_b.push_on_exit();
    }

    #[test]
    fn conflict_creates_local_backup_before_keep_server_or_keep_local() {
        let sb = TempSandbox::new("conflict_backup");
        let remote: Arc<dyn Remote> = Arc::new(MemoryRemote::new());

        let (paths_a, store_a, cfg_a) = sb.make_device("device-a");
        let (paths_b, store_b, cfg_b) = sb.make_device("device-b");

        let mut sess_a = SaveRelaySession::with_custom_remote(
            paths_a.clone(),
            store_a,
            Arc::clone(&remote),
            cfg_a,
            clock_1000,
        );
        assert_eq!(sess_a.pull_on_boot(), RelayBootOutcome::Synced);
        fs::write(&paths_a.pool_path, br#"{"pool":"v1"}"#).expect("v1 pool");
        fs::write(paths_a.saves_dir.join("ironman.json"), br#"{"turn":1}"#).expect("v1 save");
        assert_eq!(sess_a.push_on_exit(), RelayPushOutcome::Pushed);

        let mut sess_b = SaveRelaySession::with_custom_remote(
            paths_b.clone(),
            store_b,
            Arc::clone(&remote),
            cfg_b,
            clock_2000,
        );
        assert_eq!(sess_b.pull_on_boot(), RelayBootOutcome::Synced);
        assert!(matches!(
            sess_b.push_on_exit(),
            RelayPushOutcome::Noop | RelayPushOutcome::Pushed
        ));

        assert_eq!(sess_a.pull_on_boot(), RelayBootOutcome::Synced);
        fs::write(&paths_a.pool_path, br#"{"pool":"server_v2"}"#).expect("server v2 pool");
        fs::write(
            paths_a.saves_dir.join("ironman.json"),
            br#"{"turn":9,"from":"server"}"#,
        )
        .expect("server v2 save");
        assert_eq!(sess_a.push_on_exit(), RelayPushOutcome::Pushed);

        let local_b_pool = br#"{"pool":"local_b_diverged"}"#;
        let local_b_save = br#"{"turn":5,"from":"local_b"}"#;
        fs::write(&paths_b.pool_path, local_b_pool).expect("local b pool");
        fs::write(paths_b.saves_dir.join("ironman.json"), local_b_save).expect("local b save");

        match sess_b.pull_on_boot() {
            RelayBootOutcome::ConflictDetected(summary) => {
                assert!(!summary.server_device.is_empty());
                assert!(!summary.local_summary.is_empty());
            }
            other => panic!("expected ConflictDetected, got {other:?}"),
        }

        let outcome = sess_b
            .resolve_conflict(RelayConflictChoice::KeepServer)
            .expect("resolve conflict KeepServer");
        assert_eq!(outcome, RelayBootOutcome::Synced);

        let backup_dir = sess_b
            .last_backup_path()
            .expect("backup path recorded")
            .to_path_buf();
        assert!(backup_dir.starts_with(paths_b.root.join(CONFLICT_BACKUPS_DIR)));
        assert_eq!(
            fs::read(backup_dir.join("pool.json")).expect("backed-up pool.json"),
            local_b_pool
        );
        assert_eq!(
            fs::read(backup_dir.join("saves").join("ironman.json")).expect("backed-up ironman.json"),
            local_b_save
        );
        assert_eq!(
            fs::read(&paths_b.pool_path).expect("active pool_b"),
            br#"{"pool":"server_v2"}"#
        );
        assert_eq!(
            fs::read(paths_b.saves_dir.join("ironman.json")).expect("active save_b"),
            br#"{"turn":9,"from":"server"}"#
        );
        let _ = sess_b.push_on_exit();
    }

    #[test]
    fn drop_releases_held_lock_cleanly_on_unexpected_close() {
        let sb = TempSandbox::new("drop_release");
        let remote: Arc<dyn Remote> = Arc::new(MemoryRemote::new());
        let (paths_a, store_a, cfg_a) = sb.make_device("laptop-mac");
        let (paths_b, store_b, cfg_b) = sb.make_device("steam-deck");

        fs::write(&paths_a.pool_path, br#"{"pool":"drop_test"}"#).expect("write pool");
        {
            let mut sess_a = SaveRelaySession::with_custom_remote(
                paths_a,
                store_a,
                Arc::clone(&remote),
                cfg_a,
                clock_1000,
            );
            assert_eq!(sess_a.pull_on_boot(), RelayBootOutcome::Synced);
            assert!(sess_a.is_lock_held());
        }

        let mut sess_b =
            SaveRelaySession::with_custom_remote(paths_b, store_b, remote, cfg_b, clock_3000);
        assert_eq!(sess_b.pull_on_boot(), RelayBootOutcome::Synced);
        let _ = sess_b.push_on_exit();
    }

    #[test]
    fn iso_and_unix_timestamps_format_as_12h_human_clock() {
        assert_eq!(parse_iso_or_unix_to_12h("2026-12-30T19:12:04Z"), "7:12pm");
        assert_eq!(parse_iso_or_unix_to_12h("2026-12-30T00:05:00Z"), "12:05am");
        assert_eq!(parse_iso_or_unix_to_12h(""), "recently");
    }
}
