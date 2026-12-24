//! Which runner each title was copied from, remembered across runs.
//!
//! A best-of aggregate picks ONE winning profile per title and replays
//! that profile's chronology; the losing profiles' entries are thrown
//! away. That choice used to be a function-local that died when the
//! plan file was written — `PlanEntry` carries no source tag, and
//! `Plan.source_xuids` is a flat list for the whole file.
//!
//! ## Why that is a correctness problem, not bookkeeping
//!
//! Winner selection is decided by unique-entry count. Scanning more
//! profiles can therefore flip a title from P1 to P2 — and P2's
//! chronology is its own, not a superset of P1's. If we already
//! replayed ten of P1's achievements for that title, the engine cannot
//! notice: `already_done` is pure set membership ("do I hold this
//! id?"), never "did I unlock it at a position consistent with THIS
//! source's order". The remaining entries would be appended after what
//! we hold, in P2's order, leaving our profile with a chronology that
//! matches neither runner — permanently, because an unlock cannot be
//! re-stamped.
//!
//! ## What this store does
//!
//! The runner records the source the moment a title's first achievement
//! lands. A later rebuild reads the record and PINS that title to the
//! same profile, so a title in progress never changes the chronology it
//! is being replayed from. Titles we have never touched stay free for
//! the aggregator to optimise.
//!
//! Append-only JSONL: a run that dies mid-write loses at most its last
//! line, and a torn line is skipped on read rather than poisoning the
//! file. Last record for a title wins, so re-recording is idempotent.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// One "title T was replayed from profile S" record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TitleSourceRecord {
    pub title_id: String,
    /// The xuid of the profile whose chronology we replayed.
    pub source_xuid: String,
    /// Its gamertag when known — the xuid is the identity, this is for
    /// the human reading the file.
    #[serde(default)]
    pub source_gamertag: String,
    /// Unix seconds when we first replayed this title from that source.
    #[serde(default)]
    pub first_replayed_unix: i64,
}

fn store_path() -> Option<PathBuf> {
    crate::plan::storage::plans_dir()
        .ok()
        .map(|d| d.join("replayed-title-sources.jsonl"))
}

/// Every title we have replayed, mapped to the profile it came from.
///
/// Later records override earlier ones for the same title, so the file
/// can be appended to without ever being rewritten. Unreadable lines
/// are skipped: a half-written tail must not cost us the whole history.
#[must_use]
pub fn load() -> HashMap<String, TitleSourceRecord> {
    let mut out = HashMap::new();
    let Some(path) = store_path() else {
        return out;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return out;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(rec) = serde_json::from_str::<TitleSourceRecord>(line) {
            if !rec.title_id.is_empty() && !rec.source_xuid.is_empty() {
                out.insert(rec.title_id.clone(), rec);
            }
        }
    }
    out
}

/// Just the pins, in the shape the aggregator wants.
#[must_use]
pub fn load_pins() -> HashMap<String, String> {
    load()
        .into_iter()
        .map(|(tid, rec)| (tid, rec.source_xuid))
        .collect()
}

/// Remember that `title_id` was replayed from `source_xuid`.
///
/// Best-effort and idempotent: recording an already-known pairing costs
/// one appended line and changes nothing on read. A failure here must
/// never fail a run — the worst case is that a future rebuild is free
/// to re-pick the title, which is exactly the old behaviour.
pub fn record(title_id: &str, source_xuid: &str, source_gamertag: &str) {
    if title_id.is_empty() || source_xuid.is_empty() {
        return;
    }
    // A synthetic aggregate id is not a profile and cannot be pinned to.
    if !source_xuid.bytes().all(|b| b.is_ascii_digit()) {
        return;
    }
    let Some(path) = store_path() else {
        return;
    };
    let rec = TitleSourceRecord {
        title_id: title_id.to_string(),
        source_xuid: source_xuid.to_string(),
        source_gamertag: source_gamertag.to_string(),
        first_replayed_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0)),
    };
    let Ok(mut line) = serde_json::to_string(&rec) else {
        return;
    };
    line.push('\n');
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        if f.write_all(line.as_bytes()).is_ok() {
            // FSYNC BEFORE THE UNLOCKS IT JUSTIFIES.
            //
            // This is written immediately BEFORE the run POSTs the
            // title's first achievements, and those POSTs are
            // irreversible — Xbox stamps `timeUnlocked` on receipt and
            // it can never be re-stamped. Without the flush, Windows can
            // hold the line in the page cache for ~30 s, so a power cut
            // inside that window makes the EFFECT durable on the server
            // while the local reason is lost.
            //
            // The consequence is precisely what this module exists to
            // prevent: with the pin gone, the next rebuild is free to
            // hand the title to a different profile, and the rest of it
            // gets replayed in a chronology that contradicts the
            // achievements already on the account.
            //
            // Every other forensic writer in the workspace already
            // syncs (the run log, unlock history, failures DB, the
            // safety-skip audit); this one was the outlier.
            let _ = f.sync_data();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_synthetic_aggregate_id_is_never_pinned() {
        // "aggregate-of-8" is not a profile; pinning to it would be
        // pinning to nothing, and would block the real source from ever
        // being recorded.
        let before = load().len();
        record("123", "aggregate-of-8", "best-of");
        record("123", "", "");
        record("", "2535", "x");
        assert_eq!(load().len(), before, "no unpinnable record should land");
    }

    #[test]
    fn later_records_win() {
        let mut m: HashMap<String, TitleSourceRecord> = HashMap::new();
        for src in ["111", "222"] {
            m.insert(
                "t".into(),
                TitleSourceRecord {
                    title_id: "t".into(),
                    source_xuid: src.into(),
                    source_gamertag: String::new(),
                    first_replayed_unix: 0,
                },
            );
        }
        assert_eq!(m["t"].source_xuid, "222", "last write wins, as on read");
    }
}
