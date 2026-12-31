//! Rule dice. Every roll that decides a game rule goes through `Dice`, and
//! every draw is logged. The generator inside is private, so no rule roll can
//! skip the log. Visual effects and building things (maps, faces, names) do
//! not use `Dice` directly: effects use their own unlogged `Rng`, and builders
//! get a child generator from `Dice::generator` or `Dice::child_stream`.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::data::Rng;

/// One logged rule roll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roll {
    /// Who acted: a unit, a craft, a base, or "campaign".
    pub who: String,
    /// A short fixed label for the kind of roll, such as "shot" or "damage".
    pub what: &'static str,
    /// For a percent check, the chance out of 100. None for other rolls.
    pub odds: Option<i32>,
    /// The number that came up.
    pub roll: i32,
    /// For a percent check, whether it passed. None for other rolls.
    pub passed: Option<bool>,
}

/// Serializable owned roll record for `DiceSnapshot`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoggedRollRecord {
    pub who: String,
    pub what: String,
    pub odds: Option<i32>,
    pub roll: i32,
    pub passed: Option<bool>,
}

/// Cursor state for a deterministic named child stream (`FIXED DICE` mid-session save/reload).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildStreamCursor {
    pub state: u32,
    pub draws: u64,
}

/// Exact serializable state of a `Dice` stream and its named child cursors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiceSnapshot {
    pub root_seed: u64,
    pub rng_state: u32,
    pub draw_count: u64,
    pub child_streams: BTreeMap<String, ChildStreamCursor>,
}

impl DiceSnapshot {
    pub fn to_json(&self) -> Value {
        let mut children = serde_json::Map::new();
        for (name, cur) in &self.child_streams {
            children.insert(
                name.clone(),
                json!({
                    "state": cur.state,
                    "draws": cur.draws,
                }),
            );
        }
        json!({
            "root_seed": self.root_seed.to_string(),
            "rng_state": self.rng_state,
            "draw_count": self.draw_count,
            "child_streams": Value::Object(children),
        })
    }

    pub fn from_json(v: &Value) -> Result<Self, String> {
        let obj = v
            .as_object()
            .ok_or_else(|| "DiceSnapshot must be a JSON object".to_string())?;
        let root_seed = match obj.get("root_seed") {
            Some(Value::String(s)) => s
                .parse::<u64>()
                .map_err(|e| format!("invalid DiceSnapshot root_seed '{s}': {e}"))?,
            Some(Value::Number(n)) => n
                .as_u64()
                .ok_or_else(|| "invalid numeric DiceSnapshot root_seed".to_string())?,
            _ => return Err("missing DiceSnapshot root_seed".to_string()),
        };
        let rng_state_u64 = obj
            .get("rng_state")
            .and_then(Value::as_u64)
            .ok_or_else(|| "missing DiceSnapshot rng_state".to_string())?;
        let rng_state = u32::try_from(rng_state_u64)
            .map_err(|_| format!("DiceSnapshot rng_state out of u32 range: {rng_state_u64}"))?;
        let draw_count = obj
            .get("draw_count")
            .and_then(Value::as_u64)
            .ok_or_else(|| "missing DiceSnapshot draw_count".to_string())?;
        let mut child_streams = BTreeMap::new();
        if let Some(cs_val) = obj.get("child_streams") {
            let cs_obj = cs_val
                .as_object()
                .ok_or_else(|| "DiceSnapshot child_streams must be an object".to_string())?;
            for (k, cv) in cs_obj {
                let cobj = cv
                    .as_object()
                    .ok_or_else(|| format!("child_stream '{k}' must be an object"))?;
                let st_u64 = cobj
                    .get("state")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| format!("child_stream '{k}' missing state"))?;
                let st = u32::try_from(st_u64)
                    .map_err(|_| format!("child_stream '{k}' state out of u32 range"))?;
                let dr = cobj
                    .get("draws")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| format!("child_stream '{k}' missing draws"))?;
                child_streams.insert(k.clone(), ChildStreamCursor { state: st, draws: dr });
            }
        }
        Ok(Self {
            root_seed,
            rng_state,
            draw_count,
            child_streams,
        })
    }
}

/// One splitmix64 step. Turns any number into a well-spread 64-bit number.
fn mix64(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Mix a 64-bit seed down to the generator's 32-bit state.
fn seed32(seed: u64) -> u64 {
    let z = mix64(seed);
    ((z ^ (z >> 32)) as u32) as u64
}

fn hash_stream_label(root_seed: u64, stream_id: &str) -> u32 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325 ^ mix64(root_seed);
    for &b in stream_id.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    seed32(h) as u32
}

pub struct Dice {
    root_seed: u64,
    rng: Rng,
    draw_count: u64,
    child_streams: BTreeMap<String, ChildStreamCursor>,
    log: Vec<Roll>,
}

impl Dice {
    pub fn from_seed(seed: u64) -> Self {
        Self {
            root_seed: seed,
            rng: Rng::new(seed32(seed)),
            draw_count: 0,
            child_streams: BTreeMap::new(),
            log: Vec::new(),
        }
    }

    /// A battle's own dice, from the campaign seed and the battle's number
    /// (1, 2, 3...). Same inputs, same battle.
    pub fn for_battle(campaign_seed: u64, battle_number: u32) -> Self {
        let b = mix64((battle_number as u64).wrapping_mul(0xD1B5_4A32_D192_ED03));
        Self::from_seed(mix64(campaign_seed) ^ b)
    }

    fn push(&mut self, who: &str, what: &'static str, odds: Option<i32>, roll: i32, passed: Option<bool>) {
        self.log.push(Roll {
            who: who.to_string(),
            what,
            odds,
            roll,
            passed,
        });
    }

    /// Percent check. Rolls 0..=99 and passes when roll < odds. So odds 100
    /// (or more) ALWAYS passes and odds 0 (or less) NEVER passes.
    pub fn check(&mut self, who: &str, what: &'static str, odds: i32) -> bool {
        self.check_roll(who, what, odds).0
    }

    /// Same as `check`, but also returns the roll (the shot code needs it to size a miss).
    pub fn check_roll(&mut self, who: &str, what: &'static str, odds: i32) -> (bool, i32) {
        let roll = self.rng.rand(99);
        self.draw_count = self.draw_count.saturating_add(1);
        let passed = roll < odds;
        self.push(who, what, Some(odds), roll, Some(passed));
        (passed, roll)
    }

    /// Logged uniform integer in lo..=hi. If hi <= lo it returns lo (still logged).
    pub fn range(&mut self, who: &str, what: &'static str, lo: i32, hi: i32) -> i32 {
        let v = self.rng.range(lo, hi);
        self.draw_count = self.draw_count.saturating_add(1);
        self.push(who, what, None, v, None);
        v
    }

    /// Logged uniform index in 0..len (for picking from a list). len must be > 0.
    pub fn index(&mut self, who: &str, what: &'static str, len: usize) -> usize {
        assert!(len > 0, "Dice::index needs len > 0");
        let v = self.rng.rand(len as i32 - 1);
        self.draw_count = self.draw_count.saturating_add(1);
        self.push(who, what, None, v, None);
        v as usize
    }

    /// A child generator for building things (a map, a face, a name, weather).
    /// Draws ONE logged value and seeds a plain Rng from it. The child's own
    /// draws are not logged. This keeps generators from shifting the rule rolls.
    pub fn generator(&mut self, what: &'static str) -> Rng {
        // Two 15-bit draws give a 30-bit value to seed from.
        let hi = self.rng.next_u32() as u64;
        let lo = self.rng.next_u32() as u64;
        self.draw_count = self.draw_count.saturating_add(2);
        let v = (hi << 15) | lo;
        self.push("generator", what, None, v as i32, None);
        Rng::new(seed32(v))
    }

    /// Returns an isolated named child `Rng` seeded from `(root_seed, stream_id)` (never drawing
    /// from the main `rng` stream!) and resuming from its saved cursor if previously advanced.
    pub fn child_stream(&mut self, stream_id: &str) -> Rng {
        let root = self.root_seed;
        let cursor = self
            .child_streams
            .entry(stream_id.to_string())
            .or_insert_with(|| ChildStreamCursor {
                state: hash_stream_label(root, stream_id),
                draws: 0,
            });
        Rng(cursor.state)
    }

    /// Records the updated `Rng` state and draw count for a named child stream.
    pub fn advance_child_cursor(&mut self, stream_id: &str, rng: &Rng, draws_delta: u64) {
        let root = self.root_seed;
        let entry = self
            .child_streams
            .entry(stream_id.to_string())
            .or_insert_with(|| ChildStreamCursor {
                state: hash_stream_label(root, stream_id),
                draws: 0,
            });
        entry.state = rng.0;
        entry.draws = entry.draws.saturating_add(draws_delta);
    }

    pub fn rng_state(&self) -> u32 {
        self.rng.0
    }

    pub fn draw_count(&self) -> u64 {
        self.draw_count
    }

    pub fn child_streams(&self) -> &BTreeMap<String, ChildStreamCursor> {
        &self.child_streams
    }

    pub fn snapshot(&self) -> DiceSnapshot {
        DiceSnapshot {
            root_seed: self.root_seed,
            rng_state: self.rng.0,
            draw_count: self.draw_count,
            child_streams: self.child_streams.clone(),
        }
    }

    pub fn from_snapshot(snap: &DiceSnapshot) -> Self {
        Self {
            root_seed: snap.root_seed,
            rng: Rng(snap.rng_state),
            draw_count: snap.draw_count,
            child_streams: snap.child_streams.clone(),
            log: Vec::new(),
        }
    }

    pub fn log(&self) -> &[Roll] {
        &self.log
    }

    pub fn take_log(&mut self) -> Vec<Roll> {
        std::mem::take(&mut self.log)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odds_100_always_passes() {
        let mut d = Dice::from_seed(7);
        let n = (0..10_000).filter(|_| d.check("t", "x", 100)).count();
        assert_eq!(n, 10_000);
    }

    #[test]
    fn odds_0_never_passes() {
        let mut d = Dice::from_seed(7);
        let n = (0..10_000).filter(|_| d.check("t", "x", 0)).count();
        assert_eq!(n, 0);
    }

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Dice::from_seed(42);
        let mut b = Dice::from_seed(42);
        for _ in 0..200 {
            assert_eq!(a.range("t", "x", 0, 1000), b.range("t", "x", 0, 1000));
        }
    }

    #[test]
    fn battles_differ() {
        let mut a = Dice::for_battle(99, 1);
        let mut b = Dice::for_battle(99, 2);
        let sa: Vec<i32> = (0..20).map(|_| a.range("t", "x", 0, 1000)).collect();
        let sb: Vec<i32> = (0..20).map(|_| b.range("t", "x", 0, 1000)).collect();
        assert_ne!(sa, sb);
        let mut c = Dice::for_battle(99, 1);
        let sc: Vec<i32> = (0..20).map(|_| c.range("t", "x", 0, 1000)).collect();
        assert_eq!(sa, sc);
    }

    #[test]
    fn seeds_one_and_two_differ() {
        let mut a = Dice::from_seed(1);
        let mut b = Dice::from_seed(2);
        let sa: Vec<i32> = (0..20).map(|_| a.range("t", "x", 0, 1000)).collect();
        let sb: Vec<i32> = (0..20).map(|_| b.range("t", "x", 0, 1000)).collect();
        assert_ne!(sa, sb);
    }

    #[test]
    fn every_call_adds_one_entry() {
        let mut d = Dice::from_seed(5);
        d.check("t", "a", 50);
        assert_eq!(d.log().len(), 1);
        d.check_roll("t", "b", 50);
        assert_eq!(d.log().len(), 2);
        d.range("t", "c", 0, 9);
        assert_eq!(d.log().len(), 3);
        d.index("t", "d", 5);
        assert_eq!(d.log().len(), 4);
        let _ = d.generator("e");
        assert_eq!(d.log().len(), 5);
        let taken = d.take_log();
        assert_eq!(taken.len(), 5);
        assert!(d.log().is_empty());
    }

    #[test]
    fn check_covers_0_to_99() {
        let mut d = Dice::from_seed(3);
        let mut seen = [false; 100];
        for _ in 0..20_000 {
            let (_, r) = d.check_roll("t", "x", 50);
            assert!((0..=99).contains(&r));
            seen[r as usize] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }

    #[test]
    fn fixed_dice_snapshot_restore_at_roll_25_matches_next_50_calls_identically() {
        let mut live = Dice::from_seed(0xDEC0_2027_0045);
        for i in 0..25 {
            let _ = live.check_roll("unit", "shot", 30 + (i % 40));
            let mut cs = live.child_stream("map_weather");
            let _ = cs.next_u32();
            live.advance_child_cursor("map_weather", &cs, 1);
        }
        let snap_json = live.snapshot().to_json();
        let snap = DiceSnapshot::from_json(&snap_json).expect("decode DiceSnapshot");
        let mut restored = Dice::from_snapshot(&snap);

        for i in 0..50 {
            let a = (
                live.check_roll("unit", "shot", 25 + (i % 50)),
                live.range("unit", "dmg", 1, 80),
                live.index("unit", "pick", 7),
            );
            let b = (
                restored.check_roll("unit", "shot", 25 + (i % 50)),
                restored.range("unit", "dmg", 1, 80),
                restored.index("unit", "pick", 7),
            );
            assert_eq!(a, b);
            let mut cs_a = live.child_stream("map_weather");
            let mut cs_b = restored.child_stream("map_weather");
            assert_eq!(cs_a.next_u32(), cs_b.next_u32());
            live.advance_child_cursor("map_weather", &cs_a, 1);
            restored.advance_child_cursor("map_weather", &cs_b, 1);
        }
        assert_eq!(live.rng_state(), restored.rng_state());
        assert_eq!(live.draw_count(), restored.draw_count());
    }
}
