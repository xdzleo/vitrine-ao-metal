//! Our OWN credited playtime per title, remembered across runs.
//!
//! Xbox's `MinutesPlayed` for our account is what the pacing subtracts:
//! a title we have already sunk time into only has to serve the
//! REMAINDER of the source's floor, not the whole thing again. It also
//! feeds the fastest-first ranking, since a title that owes less time
//! costs less to finish.
//!
//! The run fetches it live, but that fetch is scoped and time-boxed —
//! sequential mode only, only titles we already hold achievements in,
//! 30 seconds with one retry. When it comes back short, every title is
//! priced as if nothing were banked: it re-paces a floor it has already
//! served, and it sorts behind titles that genuinely cost less. That is
//! wasted hours, and on a run with `top_n_titles` set it can drop a
//! part-finished title out of the run entirely.
//!
//! This cache makes the answer cumulative. Whatever a run manages to
//! read is kept, so the next run starts from it instead of from nothing.
//!
//! # Why a stale value is SAFE
//!
//! Credited playtime only ever grows — we never un-play a game. So a
//! cached number is a LOWER BOUND on the truth, and the pacing uses it
//! as `remaining = floor - banked`: too small a `banked` makes
//! `remaining` too LARGE, i.e. the run paces the title for longer than
//! it strictly must. The error direction is always toward more patience,
//! never less. Under-pacing — finishing a game faster than the source
//! did — is the direction that would matter, and this cache cannot
//! cause it.
//!
//! The hard guarantee does not rest here either: `floor_gate` polls the
//! LIVE value from Xbox before releasing a title's final achievement, so
//! the playtime story is confirmed against the server, not against this
//! file.
//!
//! Keyed by our xuid in the FILENAME, so signing into a second account
//! cannot inherit the first one's numbers.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// On-disk shape. `titles` maps `title_id -> credited SECONDS`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Store {
    /// Whose playtime this is. Cross-checked on load as a second guard
    /// behind the per-xuid filename.
    #[serde(default)]
    xuid: String,
    /// Unix seconds of the last successful merge, for the human reading
    /// the file. Nothing keys off it — see the staleness note above.
    #[serde(default)]
    updated_unix: i64,
    #[serde(default)]
    titles: HashMap<String, i64>,
}

fn store_path(xuid: &str) -> Option<PathBuf> {
    // The xuid becomes a filename, so refuse anything that is not a
    // plain decimal id rather than letting it reach a path join.
    if xuid.is_empty() || !xuid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    crate::plan::storage::plans_dir()
        .ok()
        .map(|d| d.join(format!("my-playtime-{xuid}.json")))
}

/// Everything we have ever read for this account, in SECONDS.
///
/// Empty on a first run, an unreadable file, or an xuid mismatch — all
/// of which degrade to exactly the old behaviour.
#[must_use]
pub fn load(xuid: &str) -> HashMap<String, i64> {
    let Some(path) = store_path(xuid) else {
        return HashMap::new();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return HashMap::new();
    };
    let Ok(store) = serde_json::from_str::<Store>(&text) else {
        // Corrupt file: start over rather than fail the run. The values
        // are re-derivable from Xbox.
        tracing::warn!(path = %path.display(), "playtime cache unreadable — ignoring");
        return HashMap::new();
    };
    if !store.xuid.is_empty() && store.xuid != xuid {
        tracing::warn!("playtime cache belongs to another account — ignoring");
        return HashMap::new();
    }
    store.titles.into_iter().filter(|(_, v)| *v > 0).collect()
}

/// Merge freshly-read values in and persist.
///
/// Takes the MAX per title, which is the whole reason a stale entry is
/// safe: credited playtime only grows, so a smaller number is either
/// older or a partial read, and neither should be allowed to walk the
/// cache backwards.
///
/// Returns the merged map so the caller can use it directly. Best-effort
/// on the write: failing to persist costs the next run a re-fetch, and
/// must never fail this one.
pub fn merge_and_save(xuid: &str, fresh: &HashMap<String, i64>) -> HashMap<String, i64> {
    let mut merged = load(xuid);
    for (tid, secs) in fresh {
        if *secs <= 0 {
            continue;
        }
        merged
            .entry(tid.clone())
            .and_modify(|cur| {
                if *secs > *cur {
                    *cur = *secs;
                }
            })
            .or_insert(*secs);
    }
    let Some(path) = store_path(xuid) else {
        return merged;
    };
    let store = Store {
        xuid: xuid.to_string(),
        updated_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0)),
        titles: merged.clone(),
    };
    if let Ok(json) = serde_json::to_string(&store) {
        if let Err(e) = crate::fs_atomic::write_atomic(&path, json.as_bytes()) {
            tracing::warn!(error = %e, "could not persist the playtime cache");
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_non_numeric_xuid_never_reaches_a_path() {
        // The xuid becomes a filename; traversal attempts must not.
        for bad in ["", "../evil", "abc", "123/../x", "12 3"] {
            assert!(store_path(bad).is_none(), "{bad} must be refused");
        }
        assert!(store_path("2535472188303050").is_some());
    }

    #[test]
    fn merge_takes_the_max_and_never_walks_backwards() {
        // Playtime only grows, so a smaller reading is stale or partial
        // and must not lower what we already know. This is what makes a
        // stale cache safe: `remaining = floor - banked` errs toward
        // MORE pacing, never less.
        let mut cached: HashMap<String, i64> = HashMap::new();
        cached.insert("t1".into(), 3600);
        cached.insert("t2".into(), 600);

        let mut fresh: HashMap<String, i64> = HashMap::new();
        fresh.insert("t1".into(), 1800); // stale/partial — must be ignored
        fresh.insert("t2".into(), 900); // grew — must win
        fresh.insert("t3".into(), 60); // new
        fresh.insert("t4".into(), 0); // no data — must not be stored

        // Same rule `merge_and_save` applies, without touching disk.
        for (tid, secs) in &fresh {
            if *secs <= 0 {
                continue;
            }
            cached
                .entry(tid.clone())
                .and_modify(|cur| {
                    if *secs > *cur {
                        *cur = *secs;
                    }
                })
                .or_insert(*secs);
        }
        assert_eq!(cached["t1"], 3600, "a smaller reading must not lower it");
        assert_eq!(cached["t2"], 900, "a larger reading wins");
        assert_eq!(cached["t3"], 60);
        assert!(!cached.contains_key("t4"), "zero is absence, not a value");
    }
}
