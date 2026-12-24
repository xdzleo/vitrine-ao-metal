//! The per-title unlock loop: `process_title` (probe-first, pace, gate, POST), its `TitleOutcome`/`TitleResult`, and the transient-retry unlock.

use super::*;

pub(super) struct TitleOutcome {
    /// Numeric Xbox title id — carried so a skipped/impossible title can
    /// be REGISTERED with its id (spec item 1), not just its name.
    pub(super) title_id: String,
    pub(super) name: String,
    pub(super) result: TitleResult,
}

pub(super) enum TitleResult {
    Unlocked {
        count: usize,
        gamerscore: i32,
    },
    /// Event-based title where some achievements landed but
    /// others didn't. Distinct from `Unlocked` so the drain loop
    /// can CREDIT the successes AND ALSO surface the failures —
    /// previously partial event success folded into `Unlocked`
    /// which cleared `last_error` and hid the failures entirely.
    Partial {
        count: usize,
        gamerscore: i32,
        failed: usize,
        message: String,
    },
    EventBasedSkipped,
    /// The account's token is not authorized to write achievements for
    /// this title — Xbox rejects every unlock POST with HTTP 403
    /// `code:21 "The request's security claims were rejected."`. This
    /// is an auth-scope wall (the token lacks the per-title claim), not
    /// a transient error: EVERY achievement in the title fails the same
    /// way, so the runner early-aborts after a few and records the
    /// title here instead of hammering all N. Registered distinctly so
    /// the report can tell the user "these games can't unlock with this
    /// token" separately from real errors.
    SkippedUnauthorized,
    Error(String),
}

/// How many of `candidates` survived the safety gate BEFORE the first
/// one it blocked.
///
/// `filter_unlock_safe` returns the survivors in the original order, so
/// `approved` is a subsequence of `candidates`. The leading run where
/// the two agree is everything up to the first drop; past that point the
/// approved list has silently closed a gap.
///
/// Only that prefix may be replayed. A gate drop in the middle is a
/// HOLE, and holes are not stepped over: the verdict is re-derived every
/// run from fresh metadata and a fresh clock and is recorded nowhere, so
/// an achievement blocked today as `TimeWindowNotYetOpen` turns `Safe`
/// the moment its window opens — and it is still absent from
/// `already_done`, so a later run POSTs it AFTER everything that
/// originally followed it. Xbox stamps on receipt and cannot re-stamp.
/// Order inside a title is the rule this project does not trade.
///
/// A drop at the very end is free: the prefix is then everything the
/// gate approved anyway.
pub(super) fn safe_prefix_len(candidates: &[String], approved: &[String]) -> usize {
    candidates
        .iter()
        .zip(approved.iter())
        .take_while(|(orig, ok)| orig == ok)
        .count()
}

/// True if an error string is the HTTP 403 `code:21` "security claims
/// were rejected" rejection — the per-title auth-claim wall. Matches
/// the JSON code and the human description defensively (whitespace /
/// body-shape variants).
pub(super) fn is_security_claims_error(msg: &str) -> bool {
    // Match the unique human description, or the JSON `code` field
    // terminated by `,`/`}` so `"code":210` (or 211, …) can't
    // false-positive on a `"code":21` substring.
    msg.contains("security claims were rejected")
        || msg.contains("\"code\":21,")
        || msg.contains("\"code\": 21,")
        || msg.contains("\"code\":21}")
        || msg.contains("\"code\": 21}")
}

/// True if an error string is an HTTP 401 — the token itself is gone,
/// not just unauthorized for this one title.
///
/// This is the shape a token expiring mid-run actually takes when the
/// run has been sitting through a network outage: the link comes back,
/// the token expired while it was down, and every request 401s. It was
/// classified as a generic per-title error, so the run walked the entire
/// remaining plan issuing dead POSTs — 1,300 of them on a full plan —
/// and reported `Done` at the end. Only 403 `code:21` set
/// `token_expired`, and that is a different wall (per-title auth scope).
///
/// Matched on the message because that is what survives the
/// `Error -> String` conversion the unlock summary does before this
/// classifier sees it. `Error::Unauthorized`'s Display text is the first
/// pattern; the other two cover a raw `HttpStatus { status: 401 }`.
pub(super) fn is_token_expired_error(msg: &str) -> bool {
    msg.contains("XAUTH token is missing, invalid or expired")
        || msg.contains("401 Unauthorized")
        || msg.contains("unauthorized (401)")
}

/// Split a title's eligible entries into the bursts the SOURCE profile
/// actually produced, returning the size of each group in order.
///
/// Xbox stamps `timeUnlocked` when it receives the POST, so several
/// achievements sent in ONE request all land at the same instant — which
/// is exactly what a source profile with 71 unlocks across 2 distinct
/// timestamps did. Replaying those one request at a time cannot reproduce
/// it: each POST costs a round-trip (~1 s measured), so a 636 ms burst
/// stretches to a minute. Grouping restores it.
///
/// ORDER IS NEVER AT RISK. Only entries the source recorded at the SAME
/// instant are grouped, and the source has no ordering among those to
/// preserve. Groups are emitted in chronological order and sent
/// sequentially, so every pair with a real gap keeps that gap and its
/// order. An entry whose source timestamp is missing or differs from its
/// neighbour's is always its own group.
///
/// `max` caps a group at the server's per-request limit.
pub(super) fn burst_groups(source_ms: &[Option<i64>], max: usize) -> Vec<usize> {
    let max = max.max(1);
    let mut out: Vec<usize> = Vec::new();
    let mut i = 0usize;
    while i < source_ms.len() {
        let mut len = 1usize;
        // `None` carries no instant to compare, so it never groups.
        if let Some(t) = source_ms[i] {
            while i + len < source_ms.len() && len < max && source_ms[i + len] == Some(t) {
                len += 1;
            }
        }
        out.push(len);
        i += len;
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn process_title(
    client: &XboxClient,
    my_xuid: &str,
    title_id: String,
    game_name: String,
    scid: String,
    // Was `Vec<String>` + a separate `expected_gs: i32`. The old
    // split discarded per-achievement gamerscore, which made the
    // event-path partial-success credit use a naive proportion
    // (`succeeded/attempted * expected_gs`). That's wrong whenever
    // achievements in the same title have different point values:
    // e.g. a 100G success + 5G failure was reported as 52G.
    // Carry the per-ID gamerscore + scheduled_unix so process_title
    // can (a) sum only what actually landed, and (b) sleep until
    // each entry's scheduled time before posting — honouring the
    // target's pacing when the user opts into a multi-entry time
    // budget. Audit bug BBB-Timing#4/#9.
    //
    // Tuple shape: `(achievement_id, gamerscore, scheduled_unix_secs,
    // scheduled_subsec_ms)`. The 4th element is the SOURCE entry's
    // sub-second offset (`time_unlocked = "...:25.737Z"` → `737`)
    // preserved verbatim from the plan — the sleep helper
    // multiplies `scheduled_unix * 1000 + scheduled_subsec_ms` to
    // hit the original sub-second cadence for same-second bursts.
    // See `BBB-Subsec` on `ScheduledEntry`.
    eligible: Vec<(String, i32, i64, u16)>,
    chunk_size_override: Option<usize>,
    safety: crate::plan::safety::SafetyPolicy,
    // Semaphore from the caller — we acquire a permit JUST BEFORE
    // each unlock POST and release on POST return. Sleeping does
    // NOT hold a permit, so long waits for future scheduled times
    // don't block other titles' concurrent work. See audit bug
    // BBB-Permit-During-Sleep#2.
    sem: Arc<tokio::sync::Semaphore>,
    // Presence-ceiling gate: a permit is acquired up-front and held for
    // this title's WHOLE lifetime (unlike `sem`, which is per-POST), so
    // no more than MAX_SIMULTANEOUS_TITLES (8) titles broadcast
    // presence — via the per-title heartbeat below — at once. Xbox
    // drops presence past 8 and event-based unlocks then fail. See
    // audit: unbounded-concurrent-title-activation.
    activation_sem: Arc<tokio::sync::Semaphore>,
    // Cancellation signal — cloned from the run-level
    // `watch::Receiver<bool>` so sleeps and per-POST loops can
    // check / await cancellation without blocking on `join_next`
    // boundaries. See audit bug BBB-Sleep-Cancel#1.
    mut cancel_rx: tokio::sync::watch::Receiver<bool>,
    // Shared progress so this worker can push/pop its own title
    // into `active_titles` (drop-guard pattern below). Lets the
    // GUI render "currently processing: A, B, C" mid-run.
    shared: Arc<RwLock<BitByBitProgress>>,
    // Shared DYNAMIC presence set (title_ids). This worker inserts its
    // title_id right after acquiring the activation permit and removes
    // it on every exit path (same drop-guard discipline as
    // `active_titles`), so the keepalive loop heartbeats only titles
    // that are actually being processed — presence rotates as titles
    // start/finish, never exceeding MAX_SIMULTANEOUS_TITLES.
    active_title_ids: Arc<std::sync::Mutex<Vec<String>>>,
    // This run's id — stamped on every wire event so the shared history
    // is filterable per run and mirrored into the run's own log file.
    run_id: String,
    // Shared proactive rate pacer — acquired before every unlock POST so
    // the aggregate rate across all workers stays under Xbox's budget.
    unlock_gate: Arc<tokio::sync::Mutex<Instant>>,
    // Per-game minimum plausible completion time (seconds). `> 0` only
    // in sequential mode: the game's not-already-done unlocks are then
    // spread EVENLY across this many seconds (measured from the moment
    // the "playing" heartbeat goes out), so the last one — reaching
    // 100% — fires no earlier than `start + floor_secs`. Overrides the
    // per-entry gap_mode schedule for the active game. `0` = concurrent
    // mode: honor the scheduled_unix timings verbatim as before.
    floor_secs: u64,
    // How much of `floor_secs` is still OUTSTANDING — the total minus
    // whatever Xbox already credits me on this title. Equal to
    // `floor_secs` for a game starting fresh; smaller when resuming one
    // that was partly done. Drives the PACING; the gate keeps using
    // `floor_secs`, because that is an absolute total Xbox must show,
    // not an amount of work left to do. Spreading unlocks across the
    // full floor on every restart was what made a resumed game claim
    // its whole completion time again.
    pace_secs: u64,
    // True when OUR account already has unlocks in this title — i.e.
    // this is a resumed game, not a fresh one.
    //
    // It exists to answer one question the probe-until-first-success
    // heuristic could not: is this title known to accept writes? The
    // probe fires the first achievement with no pacing and no gate, so a
    // dead (event-only) title burns its abort threshold in seconds
    // instead of sleeping to each cadence target. Sound for a fresh
    // title. But a RESUMED one has already proven it accepts writes —
    // we landed achievements in it — and there the probe is pure damage:
    // a title left with exactly ONE eligible achievement (its last, the
    // one that flips the game to 100%) has `idx == 0`, so it took the
    // probe branch and fired that achievement seconds after going
    // online, skipping both the pacing sleep and the MinutesPlayed
    // precision gate. A network drop is a first-class way to leave a
    // title in exactly that state, and it is the single most visible
    // timestamp on the profile.
    title_proven_writable: bool,
    // `achievement_id -> display name`, from the source plan. Only used
    // to label the live unlock feed, so a missing entry degrades to the
    // raw id rather than failing anything.
    ach_names: rustc_hash::FxHashMap<String, String>,
    // `achievement_id -> the SOURCE profile's unlock instant, in ms`.
    // Drives burst grouping. The SCHEDULED time cannot be used for this:
    // the scheduler breaks same-instant ties by +1 ms apiece, so the very
    // information we need (these happened together) is gone by then.
    source_ms_by_id: rustc_hash::FxHashMap<String, i64>,
) -> TitleOutcome {
    // Acquire the presence-ceiling permit BEFORE touching `active_titles`
    // or firing any heartbeat, and hold it until this function returns.
    // At most MAX_SIMULTANEOUS_TITLES titles get past this point
    // concurrently; the rest of the spawned tasks park here until an
    // active title finishes. Cancellation is still observed: if the run
    // is stopping, `acquire_owned` may resolve after permits free, and
    // the stop checks below short-circuit the work. A closed semaphore
    // (dropped `run`) yields `Err` → treat as cancelled.
    let _activation_permit = match activation_sem.acquire_owned().await {
        Ok(p) => p,
        Err(_) => {
            return TitleOutcome {
                title_id: title_id.clone(),
                name: game_name,
                result: TitleResult::Unlocked {
                    count: 0,
                    gamerscore: 0,
                },
            }
        }
    };
    // BUG HUNTER M-bbb-active-titles: drop-guard so a title is
    // ALWAYS removed from `active_titles` on every exit path
    // (success, error, panic, cancel). Without the guard, a
    // panicking title would leave its name in `active_titles`
    // forever and the GUI would mis-display it as "still being
    // processed" until run end.
    struct ActiveGuard {
        shared: Arc<RwLock<BitByBitProgress>>,
        name: String,
        /// Also owns this title's entry in the per-game live list, so
        /// the two can never drift apart on an error/cancel/panic exit.
        title_id: String,
    }
    impl Drop for ActiveGuard {
        fn drop(&mut self) {
            {
                let mut w = self
                    .shared
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                // Remove the FIRST occurrence (we may have duplicates
                // if a future refactor processes the same title twice).
                if let Some(pos) = w.active_titles.iter().position(|n| n == &self.name) {
                    w.active_titles.swap_remove(pos);
                }
            }
            remove_active_live(&self.shared, &self.title_id);
        }
    }
    {
        let mut w = shared
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Use the human-readable game_name where available so the GUI
        // shows "Pillars of Eternity 2 - PC" not "1742482395". Fall back
        // to title_id when the plan didn't carry a game_name.
        let display = if game_name.is_empty() {
            title_id.clone()
        } else {
            game_name.clone()
        };
        w.active_titles.push(display);
    }
    let _active_guard = ActiveGuard {
        shared: shared.clone(),
        name: if game_name.is_empty() {
            title_id.clone()
        } else {
            game_name.clone()
        },
        title_id: title_id.clone(),
    };
    // Register this title in the DYNAMIC presence set so the keepalive
    // loop broadcasts it, and de-register on EVERY exit path (success,
    // error, cancel, panic) via the drop guard — so when this title
    // finishes, the next tick stops refreshing its presence and Xbox
    // lets it lapse, freeing a slot. Mirrors the `ActiveGuard` above.
    struct PresenceMembership {
        set: Arc<std::sync::Mutex<Vec<String>>>,
        title_id: String,
    }
    impl Drop for PresenceMembership {
        fn drop(&mut self) {
            let mut g = self
                .set
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(pos) = g.iter().position(|t| t == &self.title_id) {
                g.swap_remove(pos);
            }
        }
    }
    {
        let mut g = active_title_ids
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !g.iter().any(|t| t == &title_id) {
            g.push(title_id.clone());
        }
    }
    let _presence_membership = PresenceMembership {
        set: active_title_ids.clone(),
        title_id: title_id.clone(),
    };
    // Xbox presence is LAST-WRITE-WINS (docs/ARCHITECTURE.md Rule 9):
    // a heartbeat ASSERTS the full set of titles you are present in,
    // it does not add one. With a sequential window > 1 (or in
    // concurrent mode) several titles are live at once, so
    // heartbeating only our own id would silently drop every sibling
    // until the global keepalive's next tick re-asserted them — and
    // MinutesPlayed only accrues while present, which is exactly what
    // the floor gate polls. So always heartbeat the whole live set.
    // `PresenceMembership` above has already inserted us, so the
    // snapshot contains this title; the fallback is pure paranoia.
    let presence_set = || -> Vec<String> {
        let live = active_title_ids
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if live.is_empty() {
            vec![title_id.clone()]
        } else {
            live
        }
    };
    // Derive the id-only view for callers (safety gate, batch POST)
    // and a per-id gamerscore lookup so we can recompute the total
    // AFTER the safety gate runs. `eligible` is small (typical
    // title: 10–50 entries), so a HashMap is fine.
    //
    // BUG HUNTER BBB-Order-Invariant: `eligible` arrives from
    // `compute_schedule_for_title` (or `compute_tiered_schedule`)
    // followed by a `take(dispatch_budget_remaining)` slice in
    // `run()`. Both schedulers produce a Vec sorted by
    // `scheduled_unix`. The runner's per-id POST loop iterates this
    // Vec in input order, so wire-order = `eligible` order. Lock
    // that invariant at the boundary: a debug-build assertion
    // catches any future scheduler refactor that silently breaks
    // the "monotonic non-decreasing scheduled_unix" guarantee
    // before it reaches users.
    //
    // Connection affinity note (BBB-Connection-Affinity):
    // `XboxClient` holds a single `reqwest::Client` whose pool
    // (`pool_max_idle_per_host=128`, `tcp_keepalive=60s`) hands the
    // same idle socket back to sequential `.send()` calls from this
    // async task — under realistic plan timings (Capped/Tiered with
    // gaps below `pool_idle_timeout=90s`) the entire per-title POST
    // sequence reuses one TCP connection, so any Xbox shard that
    // pins by connection sees this title's POSTs in arrival order.
    // For Tiered modes whose deepest gaps exceed 90s of wall time,
    // the relative order constraint at sub-millisecond resolution
    // becomes moot anyway — the next POST is hours away on Xbox's
    // own clock. Per-title pinning was analysed and rejected: the
    // e2e wire-order test (`tests/bbb_wire_order_e2e.rs`)
    // empirically proves arrival order matches plan order across 3
    // concurrent titles with the existing pool setup.
    // ORDER IS THE ONE RULE THAT MAY NEVER BREAK. Within a title the
    // unlocks must reach the wire in the source profile's chronological
    // order, always.
    //
    // This used to be a `debug_assert!`, which is compiled OUT of release
    // builds — the only builds anyone runs. The guarantee rested entirely
    // on the upstream stable sort in
    // `compute_schedule_for_title_with_speedup` staying correct forever,
    // with nothing checking it in the shipped binary and nothing to notice
    // if a refactor broke it. The failure mode is silent and permanent:
    // Xbox stamps unlocks in the order they arrive, so a profile written
    // out of order stays out of order.
    //
    // Now it is checked at runtime and REPAIRED, not merely asserted.
    // Sorting by `(scheduled_unix, scheduled_subsec_ms)` restores the
    // source chronology, because the scheduler derives those monotonically
    // from the source timestamps. The error log keeps the upstream defect
    // loud instead of letting the self-heal hide it. Cost is one linear
    // scan over a few dozen entries per title.
    let mut eligible = eligible;
    if !eligible
        .windows(2)
        .all(|w| (w[0].2, w[0].3) <= (w[1].2, w[1].3))
    {
        tracing::error!(
            title_id = %title_id,
            game = %game_name,
            entries = eligible.len(),
            "ORDER INVARIANT: `eligible` arrived out of chronological order — \
             the wire would have replayed this title out of the source's \
             order. Re-sorting before any POST; this is an upstream bug."
        );
        eligible.sort_by_key(|e| (e.2, e.3));
    }
    // BUG HUNTER M-subsec-domain: `scheduled_subsec_ms` is a u16 in
    // the [0, 999] domain by construction — `compute_schedule_for_title`
    // and `compute_tiered_schedule` derive it via `rem_euclid(1000)`.
    // A future scheduler refactor that swaps in a buggy modulo (or
    // forgets to clamp) would let through 1000+ values, which would
    // break the wire-time comparison at `secs * 1000 + subsec_ms` and
    // silently shift POSTs by a full second. Catch any such regression
    // at debug time — invariant is a single AND, basically free.
    debug_assert!(
        eligible
            .iter()
            .all(|(_, _, _, subsec_ms)| *subsec_ms < 1000),
        "process_title precondition broken: `scheduled_subsec_ms` must be < 1000; \
         scheduler produced an out-of-domain value for title `{title_id}`."
    );
    let eligible_ids: Vec<String> = eligible.iter().map(|(id, _, _, _)| id.clone()).collect();
    // UI/perf wave: FxHashMap (rustc-hash) instead of std HashMap.
    // FxHash is ~2× faster than SipHash on short string keys, and
    // both `gs_by_id` and `scheduled_by_id` are LOCAL maps with
    // server-controlled keys (Xbox achievement_ids) — no DoS surface
    // that justifies SipHash's collision-resistance. The maps are
    // hit once per achievement during the per-title unlock loop, so
    // a 100-achievement title saves ~100 hash computations × the
    // SipHash/FxHash delta per run.
    let gs_by_id: rustc_hash::FxHashMap<String, i32> = eligible
        .iter()
        .map(|(id, gs, _, _)| (id.clone(), *gs))
        .collect();
    // Map `achievement_id → (scheduled_unix_secs, scheduled_subsec_ms)`.
    // The pair is what the sleep helper needs — combined into ms via
    // `secs * 1000 + subsec_ms` at the call site so a same-second
    // source burst fires at its original sub-second cadence.
    let scheduled_by_id: rustc_hash::FxHashMap<String, (i64, u16)> = eligible
        .iter()
        .map(|(id, _, sched, subsec)| (id.clone(), (*sched, *subsec)))
        .collect();
    // =============== PER-TITLE PRESENCE HEARTBEAT ==================
    //
    // Presence is scoped to THIS title_id (the global
    // `presence_keepalive_loop` only snapshots the first
    // `effective_concurrency` title_ids at spawn, so a rotated-in
    // title needs its own heartbeat to show "playing X"). The WHEN
    // is the lazy model (see the big comment at the up-front
    // heartbeat above): in the sequential per-game path we send it
    // only AFTER the first unlock lands, so a dead / event-based
    // title costs zero presence traffic. The up-front heartbeat only
    // fires for `is_event` titles (OneCollector needs active presence
    // to commit) and concurrent mode (no probe-first there). See
    // audit bug BBB-Presence#1/#8. A transient heartbeat failure is
    // logged at debug and the unlock proceeds anyway.
    // BUG HUNTER BBB-PreflightPermit: previously a `sem.acquire_owned()`
    // permit was held across BOTH the per-title heartbeat AND the
    // safety-gate GET. With concurrency=6 on a 9k-title plan, the
    // very first batch hit Xbox's rate-limit gate during safety GETs
    // and parked there for up to 300s WHILE STILL HOLDING the permit.
    // No new title could be dispatched, no per-POST permit could be
    // issued, and the user saw "state=Running" for minutes with zero
    // unlocks landing. Removing the preflight permit entirely is the
    // right call: the rate limiter at the HTTP retry layer
    // already throttles concurrent calls per endpoint, so the
    // permit-bound concurrency cap was redundant for these read paths.
    // The PER-POST permit (acquired just before each unlock POST in
    // the loop below) still bounds the actual mutating work to
    // `config.title_concurrency`.
    // PRESENCE, LAZILY (the user's insight): you CANNOT know a title is
    // event-based up front — the only reliable signal is a `code:49` on
    // the first direct unlock. So in the sequential per-game path we send
    // ZERO presence up front: the loop below PROBES the first achievement
    // with no presence, and only AFTER one actually lands (proving the
    // title is a normal, completable game) do we send the heartbeat (see
    // `presence_established`). A dead / event-based title thus costs ZERO
    // presence traffic — it just fails the probe and is skipped.
    //
    // Two exceptions still heartbeat up front (they don't probe-first):
    //   - `is_event` (the events bundle already LISTS this title — a
    //     known fact, not a guess): the OneCollector path needs presence
    //     to commit, so send it now and route to the event loop below.
    //   - Concurrent mode (`floor_secs == 0`, incl. the bulk chunk path):
    //     no probe-first there, so keep the one up-front heartbeat that
    //     established the "playing X" profile record.
    let is_event = client.is_event_based_title(&title_id);
    if is_event || floor_secs == 0 {
        if let Err(e) = client.send_heartbeat_bulk(my_xuid, &presence_set()).await {
            tracing::debug!(
                ?e,
                title_id = %title_id,
                "per-title presence heartbeat failed; unlock may reject if event-based"
            );
        }
    }
    // Sequential-mode anchor: the instant this game went "online"
    // (i.e. now — right before the probe). Per-game elapsed time is
    // measured from here, so the floor pacing (`floor_adjusted_target`)
    // spreads this game's unlocks across `floor_secs` from this anchor.
    // Presence itself is sent lazily (after the first landed unlock),
    // so the anchor is the go-online instant, not the heartbeat instant.
    let title_start_ms = wallclock_ms();
    // Publish the game now "online"/unlocking so the UI can show
    // "▶ NOW: <game>" while it's active (last_title only lands at
    // completion). Cleared at terminal in reconcile_terminal_state.
    {
        let mut w = shared
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        w.active_game_name = Some(game_name.clone());
    }
    // ============= UNLOCK-SAFETY GATE #2 (bit_by_bit) ==============
    // Plans can be reloaded from disk; a plan built before the
    // safety filter landed could still contain revoked or
    // expired entries. Re-check here with fresh metadata.
    let eligible_ids = match crate::plan::safety::filter_unlock_safe(
        client,
        my_xuid,
        &title_id,
        &game_name,
        &eligible_ids,
        safety,
    )
    .await
    {
        Ok((safe, skipped)) => {
            // A GATE DROP IN THE MIDDLE IS A HOLE. STOP THERE.
            //
            // `filter_unlock_safe` returns the survivors in order, so a
            // dropped middle achievement used to just vanish and the
            // rest were POSTed straight over the gap. That is the same
            // shape stop-at-hole refuses for a FAILED unlock, and for
            // the same reason — except worse, because a gate drop is not
            // even permanent: the verdict is re-derived every run from
            // fresh metadata and a fresh clock, and nothing records the
            // exclusion. An achievement blocked as
            // `TimeWindowNotYetOpen` becomes `Safe` the moment its
            // window opens, and it is still absent from `already_done`,
            // so the next run POSTs it — landing it permanently AFTER
            // everything that originally came after it.
            //
            // Order inside a title is the one rule this project does not
            // trade. So take only the leading run that survived intact;
            // whatever follows the first drop waits for a run where the
            // gate lets it through, and the title resumes AT the hole
            // with its order still true.
            //
            // A drop at the very END costs nothing: the prefix is then
            // everything before it, which is everything the gate
            // approved anyway.
            let keep = safe_prefix_len(&eligible_ids, &safe);
            if keep < safe.len() {
                tracing::warn!(
                    title_id = %title_id,
                    game = %game_name,
                    gate_skipped = skipped,
                    kept = keep,
                    dropped_after = safe.len() - keep,
                    "safety gate blocked an achievement mid-list — stopping the                      title at that point so a later run cannot land the rest                      out of the source's order"
                );
            }
            let mut safe = safe;
            safe.truncate(keep);
            safe
        }
        Err(e) => {
            let msg = e.to_string();
            // In sequential mode this GET is the title's FIRST contact
            // with the wire, so a dead token surfaces here rather than
            // at an unlock. Route it to the same clean stop instead of
            // burning the rest of the plan one 401 at a time.
            let result = if is_token_expired_error(&msg) {
                TitleResult::SkippedUnauthorized
            } else {
                TitleResult::Error(format!("safety gate: {msg}"))
            };
            return TitleOutcome {
                title_id: title_id.clone(),
                name: game_name,
                result,
            };
        }
    };
    if eligible_ids.is_empty() {
        // Everything was filtered by the safety gate. Count as an
        // unlocked-0 rather than an error so the title doesn't
        // inflate the error counter. The audit log tells the
        // real story.
        return TitleOutcome {
            title_id: title_id.clone(),
            name: game_name,
            result: TitleResult::Unlocked {
                count: 0,
                gamerscore: 0,
            },
        };
    }
    // Recompute `expected_gs` AFTER the safety gate — previously this
    // was computed over the pre-filter set and the "all succeeded"
    // branches below credited gamerscore for achievements that were
    // never actually attempted. Bug #7 from the audit: safety filter
    // removed a 50G achievement → HUD still reported the 50G as
    // earned. See audit trail + unit test
    // `safety_gate_filters_does_not_credit_removed_score`.
    //
    // Defensive lookup (audit bug BBB-#11): `gs_by_id` was built
    // from the PRE-filter `eligible` slice. Any id that survives
    // the safety gate MUST be present in the map — the gate only
    // drops ids, never mutates or adds them. If a lookup misses
    // that invariant is broken; surface a warn log so we can
    // diagnose rather than silently crediting 0G (which would
    // under-report progress to the user). `unwrap_or(0)` is the
    // safe fallback; the warn makes the rare case auditable.
    // Denominator for the sequential floor pacing: the number of
    // achievements that will ACTUALLY fire this run (post-safety-gate,
    // not-already-done). The floor is spread over exactly these, so
    // a resumed title with fewer remaining still finishes at ~floor.
    let n_eligible = eligible_ids.len();
    // Sequential pacing targets that REPLAY the speedrunner's real
    // intra-title cadence (bursts + gaps), not an even metronome — the
    // fidelity audit's #1 bot-tell fix. Precomputed once per title so
    // both the event-based and per-id loops index the same schedule;
    // in concurrent mode (floor_secs == 0) each entry falls back to its
    // verbatim plan target. Indexed by the same `idx` the loops use.
    let floor_targets: Vec<Option<(i64, u16)>> = {
        let sched: Vec<Option<(i64, u16)>> = eligible_ids
            .iter()
            .map(|id| scheduled_by_id.get(id).copied())
            .collect();
        // PACING uses the OUTSTANDING window, not the total floor —
        // see `pace_secs`. Identical for a fresh game.
        floor_adjusted_targets(&sched, pace_secs, title_start_ms)
    };
    // BURST GROUPS: the achievements the SOURCE profile unlocked at one
    // instant go out in ONE POST, so Xbox stamps them at one instant too.
    // One request per achievement cannot reproduce that — each costs a
    // round-trip (~1 s measured), so a 636 ms burst stretches to a minute.
    //
    // Only same-instant entries are grouped, so the unlock ORDER is never
    // at risk: every pair with a real gap keeps its own request and its
    // order, and the source had no ordering among the ones it recorded
    // together. `is_group_leader[i]` marks the entry that POSTs for its
    // group; `group_len[i]` is how many go with it.
    let (is_group_leader, group_len): (Vec<bool>, Vec<usize>) = {
        let src_ms: Vec<Option<i64>> = eligible_ids
            .iter()
            .map(|id| source_ms_by_id.get(id).copied())
            .collect();
        let mut leader = vec![false; eligible_ids.len()];
        let mut len = vec![1usize; eligible_ids.len()];
        let mut i = 0usize;
        for g in burst_groups(&src_ms, crate::xbox::constants::UNLOCK_CHUNK_SIZE) {
            leader[i] = true;
            len[i] = g;
            i += g;
        }
        (leader, len)
    };
    // Publish the active game's per-title progress denominators so the
    // UI can show a secondary bar ("🎮 <game> · 3/34 · ~2h to 100%")
    // during the hours one game holds a sequential run.
    {
        let mut w = shared
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        w.active_title_total = n_eligible;
        w.active_title_done = 0;
        // The card says "time to 100%", which is what REMAINS.
        w.active_title_floor_secs = pace_secs;
    }
    // Per-game card. Carries the same numbers, but keyed by title, so a
    // window > 1 renders one card per game instead of the tasks
    // overwriting each other's single slot. `started_ms` + the pacing
    // window let the GUI run its own countdown and bar with no extra
    // traffic — and it counts down the time that is actually LEFT, so a
    // resumed game no longer shows its whole completion time again.
    // The real per-achievement schedule, flattened to ms, so the card's
    // progress bar can carry one tick per achievement instead of
    // guessing an even spread. Same `floor_targets` the unlock loops
    // sleep against, so the ticks and the wire agree by construction.
    let unlock_targets_ms: Vec<i64> = floor_targets
        .iter()
        .filter_map(|t| t.map(|(s, sub)| s.saturating_mul(1000).saturating_add(i64::from(sub))))
        .collect();
    push_active_live(
        &shared,
        &title_id,
        &game_name,
        n_eligible,
        pace_secs,
        title_start_ms,
        unlock_targets_ms,
    );
    let expected_gs: i32 = eligible_ids
        .iter()
        .map(|id| match gs_by_id.get(id) {
            Some(gs) => *gs,
            None => {
                tracing::warn!(
                    title_id = %title_id,
                    ach_id = %id,
                    "gs_by_id lookup miss after safety gate — ID normalisation mismatch? \
                     Crediting 0G for this achievement to avoid over-reporting."
                );
                0
            }
        })
        .sum();

    // Event-based titles: delegate to `unlock_achievement` per ID (the
    // per-ID path auto-routes to OneCollector). Any other path would
    // return code:49 and the batch would be marked skipped.
    if is_event {
        // Validate ONCE per title. Typed API at unlock_achievement
        // prevents the arg-order class of bugs at compile time.
        let title_id_t = match crate::types::TitleId::try_from(title_id.as_str()) {
            Ok(v) => v,
            Err(e) => {
                return TitleOutcome {
                    title_id: title_id.clone(),
                    name: game_name,
                    result: TitleResult::Error(format!("bad title_id: {e}")),
                };
            }
        };
        let xuid_t = match crate::types::Xuid::try_from(my_xuid) {
            Ok(v) => v,
            Err(e) => {
                return TitleOutcome {
                    title_id: title_id.clone(),
                    name: game_name,
                    result: TitleResult::Error(format!("bad xuid: {e}")),
                };
            }
        };
        let mut succeeded = 0;
        // Sum the gamerscore of achievements that actually landed,
        // NOT `succeeded / attempted * expected_gs`. The proportion
        // formula reported a 100G success + 5G failure as 52G
        // instead of the correct 100G — the HUD and run totals
        // were lying whenever a title mixed point values.
        let mut succeeded_gs: i32 = 0;
        let mut last_error = None;
        // Consecutive-failure early-abort (mirrors the per-id path): a
        // dead event title fails every POST, so bail after a few instead
        // of walking all N. Combined with probe-until-first-success
        // (below) a dead event title dies in ~3 quick POSTs, no pacing.
        const EVENT_ABORT_THRESHOLD: usize = 3;
        let mut consecutive_fail: usize = 0;
        for (idx, id) in eligible_ids.iter().enumerate() {
            // Early exit on cancel — no point starting a new entry
            // after the user clicked Stop. See BBB-Sleep-Cancel#1.
            if *cancel_rx.borrow() {
                break;
            }
            // BBB-EventEarlyAbort: give up on a title that fails every
            // probe (no successes) after the threshold — don't POST all N.
            if succeeded == 0 && consecutive_fail >= EVENT_ABORT_THRESHOLD {
                tracing::info!(
                    title_id = %title_id,
                    consecutive_fail,
                    "event-based title: aborting after consecutive failures with zero successes"
                );
                break;
            }
            let id_t = match crate::types::AchievementId::try_from(id.as_str()) {
                Ok(v) => v,
                Err(e) => {
                    last_error = Some(format!("bad achievement_id `{id}`: {e}"));
                    continue;
                }
            };
            // Honour the target's pacing: sleep until this entry's
            // scheduled_unix before posting. When the user runs
            // bit-by-bit with `time_budget=None` (the common case)
            // everything eligible has `scheduled_unix <= now`, so
            // the sleep is a no-op. With a non-None budget, entries
            // in [now, now + budget] sleep the appropriate delta —
            // producing Xbox server timestamps that match the
            // target's original cadence instead of all collapsing
            // to a single moment. Audit bug BBB-Timing#4/#9.
            //
            // `sleep_until_scheduled_cancellable` races the sleep
            // against `cancel_rx.changed()` so Stop interrupts
            // in-flight sleeps within ms, not at the next `join_next`
            // boundary (which may be hours away). See
            // BBB-Sleep-Cancel#1.
            // In sequential mode (`floor_secs > 0`) this REPLACES the
            // plan's per-entry schedule with an even spread across the
            // per-game floor; in concurrent mode it returns the plan
            // target unchanged. Either way the sleep helper keeps the
            // cancel race + long-wait presence refresh.
            let target = floor_targets.get(idx).copied().flatten();
            // PROBE-UNTIL-FIRST-SUCCESS (sequential mode only): fire
            // achievements back-to-back with NO pacing sleep and NO floor
            // gate until ONE actually lands. Only AFTER the title proves
            // itself live (>=1 success) do we start pacing the remaining
            // unlocks across the floor + gating the last one.
            //
            // Why: a dead title (event-based / code:49) unlocks nothing,
            // so pacing it is pure wasted wall-clock. The old "pace when
            // idx > 0" meant a dead 10-cheevo game fired #0 fast, then
            // SLEPT ~5-6 min to #1's cadence target before failing again —
            // the "0/10 · next unlock in 5m 56s" the user saw. Gating on
            // "any success yet?" instead of "idx > 0" makes a dead title
            // burn through its abort threshold in seconds, while a LIVE
            // title is unchanged (its #0 lands, then #1.. pace as before).
            //
            // CONCURRENT mode (floor_secs == 0) always keeps its
            // time_budget-scheduled sleep (`|| floor_secs == 0`) so Xbox
            // timestamps match the target's pacing (BBB-Timing#4/#9).
            //
            // Accepted trade-off (user's choice): a LIVE single-remaining
            // title reaches 100% at game-start with its floor relaxed.
            if floor_secs == 0 || succeeded > 0 || title_proven_writable {
                // Publish WHEN the next unlock fires so the GUI can show
                // "next unlock in 12m" during long sequential sleeps
                // instead of looking hung (spec item 2).
                publish_next_unlock_at(&shared, target);
                if sleep_until_scheduled_cancellable(
                    target,
                    client,
                    my_xuid,
                    &title_id,
                    &presence_set(),
                    &mut cancel_rx,
                )
                .await
                .is_err()
                {
                    break; // cancelled mid-sleep (or run state torn down)
                }
            } else {
                // Probe fires now — no unlock is "scheduled for later".
                publish_next_unlock_at(&shared, None);
            }
            // PRECISION GATE (sequential): the FINAL achievement of a
            // MULTI-achievement game — the one that flips it to 100% — is
            // ALWAYS gated on OUR real MinutesPlayed reaching the floor,
            // whether or not we paced to it. Placing this OUTSIDE the pace
            // branch + gating on `idx > 0` closes the hole where a
            // probe-until-success run whose first landing is the last
            // eligible achievement would reach 100% ungated. `idx > 0`
            // means "the last but NOT also the first" — a single-remaining
            // title (idx 0 == last) keeps the accepted probe relaxation
            // (fires at game-start; dead ones die fast). Never faster to
            // 100% than the fastest TA speedrunner on the true stat.
            // The gate only runs on titles the SOURCE played for more than
            // an hour — see `FLOOR_GATE_MIN_FLOOR_SECS`. Below that the
            // wall-clock pacing already held the title for its whole floor
            // and the gate would cost more than it confirms.
            // Same reasoning as the sequential twin: the exemption is
            // "this title really only has one achievement to fire", not
            // "we are at index 0".
            if floor_secs > FLOOR_GATE_MIN_FLOOR_SECS
                && (n_eligible > 1 || title_proven_writable)
                && idx + 1 == n_eligible
            {
                match await_playtime_floor(
                    client,
                    my_xuid,
                    &title_id,
                    floor_secs,
                    &shared,
                    &mut cancel_rx,
                    &active_title_ids,
                )
                .await
                {
                    Err(()) => break, // cancelled while waiting on the floor
                    Ok(outcome) => record_floor_gate_outcome(
                        &shared, &run_id, &title_id, &game_name, floor_secs, &outcome,
                    ),
                }
            }
            // Acquire permit JUST BEFORE the POST — released on drop
            // at scope exit. Sleeping above held no permit, so other
            // titles' concurrent work wasn't blocked. See
            // BBB-Permit-During-Sleep#2.
            let Ok(_permit) = sem.clone().acquire_owned().await else {
                break; // semaphore closed (shouldn't happen)
            };
            // BUG HUNTER BBB-WireLog: capture `ts_sent` immediately
            // before the POST is dispatched and `ts_resp` immediately
            // after the response (success or fail). The pair lets a
            // post-hoc audit prove the wire-order matches the plan
            // chronology — a true forensic trail rather than just a
            // success/fail count.
            // Proactive rate-limit pace: reserve this POST's slot so the
            // aggregate rate across workers can't exceed Xbox's budget.
            // Sleeping here (before ts_sent) means drift reflects the real
            // send time, and the run can NEVER 429-fail from overflow.
            pace_unlock(&unlock_gate).await;
            let ts_sent_ms = wallclock_ms();
            let attempt =
                unlock_with_transient_retry(client, &title_id_t, &xuid_t, &id_t, &mut cancel_rx)
                    .await;
            let ts_resp_ms = wallclock_ms();
            match attempt {
                UnlockAttempt::Success(_) => {
                    succeeded += 1;
                    consecutive_fail = 0;
                    // Same invariant as the `expected_gs` recompute
                    // above: every id in `eligible_ids` was in the
                    // pre-filter `eligible` slice, so the lookup
                    // should always hit. Log on miss so the rare
                    // breakage is auditable instead of silently
                    // shipping a 0G credit to the UI. See audit bug
                    // BBB-#11.
                    let this_gs = gs_by_id.get(id).copied();
                    match this_gs {
                        Some(gs) => {
                            succeeded_gs = succeeded_gs.saturating_add(gs);
                        }
                        None => {
                            tracing::warn!(
                                title_id = %title_id,
                                ach_id = %id,
                                "gs_by_id lookup miss after successful unlock — succeeded but won't credit gamerscore"
                            );
                        }
                    }
                    // Live per-achievement tick + feed line for the dock.
                    bump_live_unlock(
                        &shared,
                        id,
                        ach_names.get(id).map_or("", String::as_str),
                        &title_id,
                        &game_name,
                        this_gs.unwrap_or(0),
                    );
                    log_wire_event(
                        &title_id,
                        id,
                        scheduled_by_id.get(id).copied(),
                        target,
                        ts_sent_ms,
                        ts_resp_ms,
                        "success",
                        None,
                        my_xuid,
                        &run_id,
                        &game_name,
                    );
                }
                UnlockAttempt::Cancelled => {
                    // BBB-1: a Stop click during the retry cool-off is
                    // NOT an unlock failure. Break out of the loop
                    // exactly like the top-of-iteration cancel check
                    // would, leaving `last_error` untouched and
                    // crediting `succeeded` honestly.
                    log_wire_event(
                        &title_id,
                        id,
                        scheduled_by_id.get(id).copied(),
                        target,
                        ts_sent_ms,
                        ts_resp_ms,
                        "cancelled",
                        None,
                        my_xuid,
                        &run_id,
                        &game_name,
                    );
                    break;
                }
                UnlockAttempt::Failed(e) => {
                    consecutive_fail = consecutive_fail.saturating_add(1);
                    tracing::warn!(
                        title_id = %title_id,
                        ach_id = %id,
                        ?e,
                        succeeded,
                        "event unlock failed — stopping this title here so the retry cannot                          land out of the source's order; resumes from this achievement next run"
                    );
                    let msg = e.to_string();
                    log_wire_event(
                        &title_id,
                        id,
                        scheduled_by_id.get(id).copied(),
                        target,
                        ts_sent_ms,
                        ts_resp_ms,
                        "failed",
                        Some(&msg),
                        my_xuid,
                        &run_id,
                        &game_name,
                    );
                    last_error = Some(msg);
                    // Same invariant as the per-id path: a retryable
                    // failure comes back on the NEXT run, and by then the
                    // achievements after it have landed — so the retry
                    // would stamp out of the source's order, permanently.
                    // Stop at the hole and resume from it.
                    break;
                }
            }
        }
        if succeeded == 0 {
            return TitleOutcome {
                title_id: title_id.clone(),
                name: game_name,
                result: TitleResult::Error(format!(
                    "event-based unlock failed for all {} achievement(s){}",
                    eligible_ids.len(),
                    last_error
                        .as_deref()
                        .map_or_else(String::new, |msg| format!(": {msg}"))
                )),
            };
        }
        // All-succeeded path is the common case for events (the
        // OneCollector path is nearly all-or-nothing). When every
        // attempted id landed, report the full expected_gs so the
        // HUD shows the exact library-progress delta the user
        // expects; partial branches into `Partial` so the drain
        // loop can credit successes AND surface the failures.
        if succeeded == eligible_ids.len() {
            return TitleOutcome {
                title_id: title_id.clone(),
                name: game_name,
                result: TitleResult::Unlocked {
                    count: succeeded,
                    gamerscore: expected_gs,
                },
            };
        }
        let failed = eligible_ids.len() - succeeded;
        let message = format!(
            "event-based unlock only {succeeded}/{} landed ({failed} failed){}",
            eligible_ids.len(),
            last_error
                .as_deref()
                .map_or_else(String::new, |msg| format!("; last error: {msg}"))
        );
        return TitleOutcome {
            title_id: title_id.clone(),
            name: game_name,
            result: TitleResult::Partial {
                count: succeeded,
                gamerscore: succeeded_gs,
                failed,
                message,
            },
        };
    }

    // Non-event title: resolve scid if we don't have one, then batch-POST.
    // ZERO_UID ("00000000-…") is the serde default for `service_config_id`
    // on Achievement payloads, so plan files built from responses where
    // Xbox omitted the field will carry ZERO_UID instead of empty. Treat
    // both as "unresolved" here — otherwise we'd POST to the URL
    // `/achievements/00000000-…-0000/update` and Xbox returns 404, which
    // the runner reports as "Error" for the entire title. See audit bug
    // BBB-Unlock#3 + client.rs `warm_scid_cache_bulk` which already
    // treats ZERO_UID as missing.
    let scid_is_missing = scid.is_empty() || scid == crate::xbox::constants::ZERO_UID;
    let effective_scid = if scid_is_missing {
        match client.resolve_service_config_id(my_xuid, &title_id).await {
            Ok(s) => s,
            Err(e) => {
                return TitleOutcome {
                    title_id: title_id.clone(),
                    name: game_name,
                    result: TitleResult::Error(format!("scid resolve: {e}")),
                };
            }
        }
    } else {
        scid
    };

    // Chunk-size policy (audit bug BBB-Timing/Forensics):
    //
    // Bit-by-bit's whole point is replicating the TARGET's chronology
    // with per-achievement timestamps that look naturally paced on
    // the user's Xbox profile. A chunk of size N POSTs N achievements
    // in ONE HTTP call, and Xbox stamps all N with the SAME
    // server-side `timeUnlocked` — so a forensic timeline-analysis
    // would see "user unlocked 64 achievements in the same
    // millisecond", which is an obvious red flag.
    //
    // So the default here is `chunk_size=1` (one POST per
    // achievement, each gets its own timestamp a few hundred ms
    // apart). Callers who explicitly opt into bulk chunking for
    // speed can override via `chunk_size_override = Some(N)`. The
    // `--strict-order` CLI flag and the GUI "strict chronology"
    // toggle wire through to the explicit-1 path; omitting those
    // USED to fall back to `UNLOCK_CHUNK_SIZE` and destroy
    // chronology. We now treat the fallback as "strict by default,
    // opt-in to speed".
    // Sequential floor pacing needs the per-id path to spread unlocks
    // over time — the bulk chunk path fires everything in one POST and
    // couldn't honor the floor. Force chunk_size=1 whenever a floor is
    // set, overriding any caller opt-in to bulk.
    let chunk_size = if floor_secs > 0 {
        1
    } else {
        chunk_size_override.unwrap_or(1)
    };
    // When chunk_size == 1 we use the per-id iteration path so we
    // can honor `scheduled_unix` per entry (sleep until each target
    // time before posting) — forensic-perfect timing. For chunk_size
    // > 1 the caller explicitly opted into bulk POSTing at the cost
    // of chronology, so we fall back to the detailed-chunked call
    // which skips per-entry sleeps. Audit bug BBB-Timing#4/#9.
    let summary = if chunk_size == 1 {
        let mut acc = crate::xbox::UnlockChunkSummary::default();
        // BUG HUNTER M-bbb-event-early-abort: when a non-event-bundle
        // title is actually event-driven on Xbox's side (rare but
        // real — bundle classification is per-title, but Xbox
        // sometimes treats individual achievements as event-only),
        // every per-id POST returns HTTP 400 with `{"code":49,
        // "description":"None of the submitted achievements may be
        // updated in this fashion."}`. The post-loop classifier
        // already handles this by routing the title to
        // `EventBasedSkipped`, but only AFTER iterating every entry
        // and burning that many slots of rate-limit budget. Live
        // 2026-04-28 run on title 158555809 wasted 18 POSTs
        // discovering what 3 would have proven — hence an early-abort
        // counter that broke out after 3 consecutive code:49 with zero
        // successes...
        //
        // ...and the same idea applied to the HTTP 403 `code:21`
        // "security claims were rejected" wall, where a token that can't
        // write to the title fails identically on every achievement —
        // one field run burned 28k such failures across 1,362 games.
        //
        // BOTH of those counters are gone now, because stop-at-hole
        // subsumes them: the first failed unlock ends the title outright
        // (a later retry would land out of the source's order, which is
        // the one rule this project never breaks). That aborts after ONE
        // wasted POST where these gates waited for three, so the budget
        // they protected is protected strictly better. The post-loop
        // classifier is unaffected — it reads `acc.last_error`, which
        // still carries the code:49 / code:21 marker.
        // Presence is sent LAZILY on the per-id (non-event) path: no
        // heartbeat went out up front, so a dead/event title (code:49)
        // costs zero presence traffic. The FIRST landed unlock proves the
        // title is a normal, completable game — only then do we send one
        // heartbeat to establish presence for the floor + the "playing X"
        // profile record; the global keepalive loop refreshes it after.
        // Concurrent mode (`floor_secs == 0`) already sent the up-front
        // heartbeat, so it starts "established" and never double-sends.
        let mut presence_established = floor_secs == 0;
        for (idx, id) in eligible_ids.iter().enumerate() {
            // Cancel check before each per-id POST — see
            // BBB-Sleep-Cancel#1.
            if *cancel_rx.borrow() {
                break;
            }
            // Members of a burst were already sent, logged and credited by
            // their group leader below.
            if !is_group_leader[idx] {
                continue;
            }
            let burst = &eligible_ids[idx..idx + group_len[idx]];
            // Sequential floor pacing (see event-path twin above): even
            // spread across the per-game floor when floor_secs > 0, else
            // the verbatim plan schedule.
            let target = floor_targets.get(idx).copied().flatten();
            // PROBE-UNTIL-FIRST-SUCCESS (sequential only) — see the
            // event-path twin: fire achievements back-to-back with no
            // pacing/gate until ONE lands, THEN pace the rest + gate the
            // last. A dead title never lands one, so it burns its abort
            // threshold in seconds instead of sleeping to each cadence
            // target. `|| floor_secs == 0` keeps CONCURRENT mode's
            // per-entry time_budget sleep intact.
            if floor_secs == 0 || !acc.succeeded_ids.is_empty() || title_proven_writable {
                publish_next_unlock_at(&shared, target);
                if sleep_until_scheduled_cancellable(
                    target,
                    client,
                    my_xuid,
                    &title_id,
                    &presence_set(),
                    &mut cancel_rx,
                )
                .await
                .is_err()
                {
                    break; // cancelled mid-sleep (or run state torn down)
                }
            } else {
                publish_next_unlock_at(&shared, None);
            }
            // PRECISION GATE (sequential): the FINAL achievement of a
            // MULTI-achievement game is ALWAYS gated, so a
            // probe-until-success run whose first landing is the last
            // eligible achievement can't reach 100% ungated. A title
            // with genuinely ONE achievement to fire keeps the probe —
            // discovering a dead title costs one POST there, and one
            // achievement appearing quickly is unremarkable.
            //
            // The exemption used to be written as `idx > 0`, which was
            // equivalent while every entry was its own group. Burst
            // grouping broke that equivalence: when a source popped an
            // entire title at ONE instant, the whole title becomes a
            // single group whose leader is idx 0 and which is also the
            // last — so `idx > 0` was false and a 3-hour game fired all
            // 24 achievements about a second after going online, past
            // both the pacing sleep and this gate. That is the single
            // most visible tell a profile can carry. The condition now
            // asks what it always meant: is there really only one
            // achievement to fire?
            //
            // Long titles only — see `FLOOR_GATE_MIN_FLOOR_SECS`.
            if floor_secs > FLOOR_GATE_MIN_FLOOR_SECS
                && (n_eligible > 1 || title_proven_writable)
                && idx + group_len[idx] == n_eligible
            {
                match await_playtime_floor(
                    client,
                    my_xuid,
                    &title_id,
                    floor_secs,
                    &shared,
                    &mut cancel_rx,
                    &active_title_ids,
                )
                .await
                {
                    Err(()) => break, // cancelled while waiting on the floor
                    Ok(outcome) => record_floor_gate_outcome(
                        &shared, &run_id, &title_id, &game_name, floor_secs, &outcome,
                    ),
                }
            }
            // Permit acquired JUST BEFORE the POST, released on
            // scope exit. See BBB-Permit-During-Sleep#2.
            let Ok(_permit) = sem.clone().acquire_owned().await else {
                break;
            };
            acc.chunks_attempted = acc.chunks_attempted.saturating_add(1);
            // BUG HUNTER BBB-WireLog: same forensic capture as the
            // event-based path — log `ts_sent` / `ts_resp` per POST.
            // Proactive rate-limit pace: reserve this POST's slot so the
            // aggregate rate across workers can't exceed Xbox's budget.
            // Sleeping here (before ts_sent) means drift reflects the real
            // send time, and the run can NEVER 429-fail from overflow.
            pace_unlock(&unlock_gate).await;
            let ts_sent_ms = wallclock_ms();
            let post_result = client
                .unlock_title_based_achievements_detailed(
                    &effective_scid,
                    &title_id,
                    my_xuid,
                    burst,
                    burst.len(),
                )
                .await;
            let ts_resp_ms = wallclock_ms();
            match post_result {
                Ok(mut chunk_summary) => {
                    // Credit, log and tick EVERY member of the burst — the
                    // POST carried all of them, so each needs its own wire
                    // line and feed row even though they share one
                    // round-trip.
                    let landed_any = burst
                        .iter()
                        .any(|b| chunk_summary.succeeded_ids.iter().any(|s| s == b));
                    let err_str = chunk_summary.last_error.as_ref().map(ToString::to_string);
                    for member in burst {
                        let member_landed = chunk_summary.succeeded_ids.iter().any(|s| s == member);
                        log_wire_event(
                            &title_id,
                            member,
                            scheduled_by_id.get(member).copied(),
                            target,
                            ts_sent_ms,
                            ts_resp_ms,
                            if member_landed { "success" } else { "failed" },
                            err_str.as_deref(),
                            my_xuid,
                            &run_id,
                            &game_name,
                        );
                    }
                    acc.succeeded_ids.append(&mut chunk_summary.succeeded_ids);
                    let landed = landed_any;
                    if landed {
                        // FIRST landing proves this is a normal game — NOW
                        // establish presence (skipped up front so a dead/
                        // event title wastes none). One heartbeat; the
                        // global keepalive loop refreshes it for the rest.
                        if !presence_established {
                            presence_established = true;
                            let _ = client.send_heartbeat_bulk(my_xuid, &presence_set()).await;
                        }
                        // Live per-achievement tick + feed line for the dock.
                        for member in burst {
                            if !acc.succeeded_ids.iter().any(|s| s == member) {
                                continue;
                            }
                            bump_live_unlock(
                                &shared,
                                member,
                                ach_names.get(member).map_or("", String::as_str),
                                &title_id,
                                &game_name,
                                gs_by_id.get(member).copied().unwrap_or(0),
                            );
                        }
                    }
                    if let Some(err) = chunk_summary.last_error {
                        // STOP THE TITLE AT THE HOLE.
                        //
                        // This used to continue past a failed unlock so a
                        // single retired achievement could not cost the
                        // whole title (BBB-Timing-2). That trade is wrong,
                        // because the hole does not stay a hole: every
                        // failure that is retryable — a 429, a throttle
                        // exhaustion, a dropped connection — is retried on
                        // the NEXT run, and by then the achievements that
                        // came AFTER it in the source have already landed.
                        // The retry therefore lands out of order, and
                        // Xbox stamps `timeUnlocked` on receipt, so the
                        // profile shows A, B, D, E, C permanently. No
                        // later run can repair it.
                        //
                        // Within a title, source order is the invariant
                        // that outranks throughput. Stopping here costs
                        // this run the remainder of one title; continuing
                        // costs the title's chronology forever.
                        //
                        // Nothing is lost: the resume model marks what
                        // landed as `already_done`, so the next run picks
                        // this title up AT the hole and continues in
                        // order. A genuinely dead achievement will park
                        // the title there, which is the honest outcome —
                        // that title's order cannot be reproduced without
                        // it — and the skipped-games registry now carries
                        // the real error text saying why.
                        tracing::warn!(
                            title_id = %title_id,
                            ach_id = %id,
                            %err,
                            landed = acc.succeeded_ids.len(),
                            "unlock failed — stopping this title here so the retry cannot land                              out of the source's order; resumes from this achievement next run",
                        );
                        acc.last_error = Some(err);
                        // The hole is now the end of this title's run. Do
                        // not POST anything that came after it in the
                        // source — see the rationale above.
                        break;
                    }
                }
                Err(e) => {
                    let msg = e.to_string();
                    log_wire_event(
                        &title_id,
                        id,
                        scheduled_by_id.get(id).copied(),
                        target,
                        ts_sent_ms,
                        ts_resp_ms,
                        "failed",
                        Some(&msg),
                        my_xuid,
                        &run_id,
                        &game_name,
                    );
                    return TitleOutcome {
                        title_id: title_id.clone(),
                        name: game_name,
                        result: TitleResult::Error(format!("precheck: {msg}")),
                    };
                }
            }
        }
        acc
    } else {
        // Opt-in bulk path — no per-entry sleep. Use the detailed
        // variant so chunks that land on Xbox BEFORE a mid-stream
        // failure get credited as `Partial`, not lost in an
        // all-or-nothing `Error`. See audit bug BBB-Unlock#2: the
        // old `_chunked` wrapper returned `Err` on chunk-N failure
        // and the `Ok` arm below then assumed 0 landed on Xbox —
        // but chunks 1..N-1 are already committed server-side, so
        // reporting "Error, 0 unlocks" under-counted up to 63 real
        // unlocks.
        //
        // Permit held only around the chunked POST call itself
        // (which may internally issue multiple HTTP requests, each
        // still serialized through the throttle gate).
        let Ok(_permit) = sem.clone().acquire_owned().await else {
            return TitleOutcome {
                title_id: title_id.clone(),
                name: game_name,
                result: TitleResult::Error("semaphore closed".into()),
            };
        };
        // Pace the batch entry too (this path is only used for
        // chunk_size>1; the bit-by-bit default chunk_size=1 uses the
        // per-id paths above). The batch's internal per-chunk POSTs also
        // pass the reactive throttle gate.
        pace_unlock(&unlock_gate).await;
        match client
            .unlock_title_based_achievements_detailed(
                &effective_scid,
                &title_id,
                my_xuid,
                &eligible_ids,
                chunk_size,
            )
            .await
        {
            Ok(s) => s,
            Err(e) => {
                return TitleOutcome {
                    title_id: title_id.clone(),
                    name: game_name,
                    result: TitleResult::Error(format!("precheck: {e}")),
                };
            }
        }
    };

    let succeeded_gs: i32 = summary
        .succeeded_ids
        .iter()
        .map(|id| match gs_by_id.get(id) {
            Some(gs) => *gs,
            None => {
                tracing::warn!(
                    title_id = %title_id,
                    ach_id = %id,
                    "gs_by_id lookup miss on chunked unlock success — crediting 0G"
                );
                0
            }
        })
        .sum();

    match summary.last_error {
        None => {
            // BUG HUNTER bbb-gs-cancel: `count` reflects only the ids that
            // actually landed, so gamerscore must too. The per-id loop can
            // break early (Stop/cancel/semaphore-closed) with NO error and
            // a partial `succeeded_ids`; crediting the full-eligible-set
            // `expected_gs` then inflates the displayed gamerscore relative
            // to `count`. Use the succeeded-only sum unless every eligible
            // id landed (in which case the two are equal anyway, preserving
            // the prior all-landed accounting exactly).
            let gamerscore = if summary.succeeded_ids.len() == eligible_ids.len() {
                expected_gs
            } else {
                succeeded_gs
            };
            TitleOutcome {
                title_id: title_id.clone(),
                name: game_name,
                result: TitleResult::Unlocked {
                    count: summary.succeeded_ids.len(),
                    gamerscore,
                },
            }
        }
        Some(e) => {
            let msg = e.to_string();
            // Classify "event-based routing required" robustly.
            // First try JSON parse of the HTTP body (the typed path —
            // `Error::HttpStatus { body, .. }` carries the Xbox
            // response verbatim), then fall back to substring match
            // for cases where the Error isn't HttpStatus or the body
            // is not JSON. Previously relied solely on substring
            // matching `"\"code\":49"`, which a whitespace-inclusive
            // variant (`{"code": 49}` with a space) would bypass. See
            // audit bug BBB-Unlock#8.
            let event_based = is_event_based_error(&e)
                || msg.contains("\"code\":49")
                || msg.contains("code 49")
                || msg.contains("None of the submitted achievements");
            if event_based && summary.succeeded_ids.is_empty() {
                // Event-based routing required AND nothing landed: code:49
                // = "none of the submitted achievements may be updated via
                // this path". Classify EventBasedSkipped so the frontend
                // prompts the user to configure the events bundle.
                TitleOutcome {
                    title_id: title_id.clone(),
                    name: game_name,
                    result: TitleResult::EventBasedSkipped,
                }
            } else if (is_security_claims_error(&msg) || is_token_expired_error(&msg))
                && summary.succeeded_ids.is_empty()
            {
                // The token can't write this title — either HTTP 403
                // code:21 (per-title auth scope) or a bare 401 (the
                // token itself is gone). Both mean "stop and re-auth",
                // and only the 403 used to say so; a 401 was a generic
                // error, so a token that expired during a network
                // outage let the run walk the whole remaining plan
                // issuing dead POSTs and still finish reporting Done.
                TitleOutcome {
                    title_id: title_id.clone(),
                    name: game_name,
                    result: TitleResult::SkippedUnauthorized,
                }
            } else if summary.succeeded_ids.is_empty() {
                // No chunks landed → full error (old behaviour).
                TitleOutcome {
                    title_id: title_id.clone(),
                    name: game_name,
                    result: TitleResult::Error(msg),
                }
            } else {
                // PARTIAL: chunks 1..N-1 committed on Xbox, chunk N
                // failed. Credit the succeeded ids + their summed
                // gamerscore, surface the failure as `failed` count
                // + `last_error`. Without this branch the runner
                // silently under-reported up to `UNLOCK_CHUNK_SIZE
                // - 1` real unlocks per errored title.
                let failed = eligible_ids
                    .len()
                    .saturating_sub(summary.succeeded_ids.len());
                TitleOutcome {
                    title_id: title_id.clone(),
                    name: game_name,
                    result: TitleResult::Partial {
                        count: summary.succeeded_ids.len(),
                        gamerscore: succeeded_gs,
                        failed,
                        message: msg,
                    },
                }
            }
        }
    }
}

/// Robust detection of Xbox's "this achievement must be unlocked via
/// the events pipeline" error (code 49). Structured: parses the
/// HttpStatus body as JSON and matches on `code == 49` — no substring
/// fragility. Returns false for any non-HttpStatus error (network,
/// argument validation, etc.) so the caller can fall back to the
/// substring heuristic as a safety net.
///
/// Audit bug BBB-Unlock#8 — the Xbox response occasionally ships
/// `{"code": 49, "description": "..."}` with a space after the colon;
/// the old substring match on `"\"code\":49"` (no space) missed that
/// variant and silently classified it as a generic Error, robbing the
/// user of the "configure events bundle" hint.
pub(super) fn is_event_based_error(e: &Error) -> bool {
    let body = match e {
        Error::HttpStatus { body, .. } => body,
        _ => return false,
    };
    // Typed JSON parse. If the body isn't JSON, the fallback
    // substring match in the caller still catches the common shape.
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return false;
    };
    v.get("code").and_then(serde_json::Value::as_i64) == Some(49)
}

/// Application-level retry wrapper around `XboxClient::unlock_achievement`
/// for the bit-by-bit event-based path.
///
/// The HTTP layer in `xbox::client::retry` already retries 429 / 503 up
/// to 4 times with throttle-gate cooperation, so by the time this
/// helper sees an `Err(HttpStatus { status: 429|5xx, .. })`, ~40 s of
/// server backoff has already been absorbed. For bit-by-bit specifically
/// we want to be a little more patient than the short-lived scan
/// request: one extra retry with a longer sleep captures the
/// "server-is-in-recovery" window. Two attempts total (initial +
/// retry). Non-transient errors (400, 401, 403, 404) bypass the retry
/// entirely — those are permanent for the given `(title, xuid, ach)`
/// tuple and another POST just burns quota.
///
/// Kept as a free function rather than a method on `XboxClient` so the
/// retry policy lives with the bit-by-bit runner it serves — other
/// unlockers may want different budgets.
/// Outcome of `unlock_with_transient_retry`.
///
/// Splitting cancellation off from the `Err` channel matters for the
/// bit-by-bit replay (the project's most timing-critical path): the
/// caller must NOT mark a Stop as a "failed unlock" or surface
/// `last_error = "cancelled during transient retry wait"` to the user.
/// See BBB-1 / BBB-2 in the bit-by-bit audit.
pub(super) enum UnlockAttempt {
    Success(#[allow(dead_code)] String),
    Cancelled,
    Failed(Error),
}

pub(super) async fn unlock_with_transient_retry(
    client: &XboxClient,
    title_id: &crate::types::TitleId,
    xuid: &crate::types::Xuid,
    achievement_id: &crate::types::AchievementId,
    cancel_rx: &mut tokio::sync::watch::Receiver<bool>,
) -> UnlockAttempt {
    // First attempt. Most calls succeed here — this is the fast path.
    match client
        .unlock_achievement(title_id, xuid, achievement_id)
        .await
    {
        Ok(v) => return UnlockAttempt::Success(v),
        Err(e) if e.is_transient_server_error() => {
            // Fall through to the single retry below. Logged at
            // debug so operators can see the retry happening without
            // cluttering warn logs during ordinary success.
            tracing::debug!(
                title_id = %title_id.as_str(),
                ach_id = %achievement_id.as_str(),
                ?e,
                "bit-by-bit unlock hit transient server error after HTTP retries; waiting before one app-level retry",
            );
        }
        Err(e) => return UnlockAttempt::Failed(e),
    }
    // One retry after a longer sleep than the HTTP layer's 10 s cap.
    // The throttle gate will have absorbed the server-advertised
    // Retry-After already; this extra pause covers the case where the
    // server's rate-limit window resets on a 30-60 s cadence.
    //
    // BBB-2: previously a `cancel_rx.changed()` arm could complete with
    // `Err(_)` when the sender was dropped, then `*cancel_rx.borrow()`
    // returned the original `false`, and we fell through to the second
    // POST WITHOUT actually waiting — defeating the entire point of the
    // 15 s cool-off. Now the closed-channel case is treated as
    // cancellation (the run state is being torn down anyway, so there's
    // no plausible reason to keep retrying), and the only way the sleep
    // arm yields is genuine elapsed time.
    let mut sleeper = std::pin::pin!(tokio::time::sleep(Duration::from_secs(15)));
    loop {
        tokio::select! {
            biased;
            res = cancel_rx.changed() => {
                if res.is_err() {
                    return UnlockAttempt::Cancelled;
                }
                if *cancel_rx.borrow() {
                    return UnlockAttempt::Cancelled;
                }
                // Spurious wake (value flipped to false). Continue
                // waiting for the rest of the cool-off — do NOT skip it.
                continue;
            }
            () = &mut sleeper => break,
        }
    }
    if *cancel_rx.borrow() {
        return UnlockAttempt::Cancelled;
    }
    match client
        .unlock_achievement(title_id, xuid, achievement_id)
        .await
    {
        Ok(v) => UnlockAttempt::Success(v),
        Err(e) => UnlockAttempt::Failed(e),
    }
}
