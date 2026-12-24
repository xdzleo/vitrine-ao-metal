# Bugs Blocked By Architecture Rules

Inventory of the 43 bugs found in the 2-round audit, indexed by which
[`ARCHITECTURE.md`](./ARCHITECTURE.md) rule blocks them going forward.

This doc is the **justification layer** for the rules. If someone
wants to remove a rule, they read the bug list and see what reopens.
If someone wants to weaken a rule, they see the concrete user-facing
pain that rule prevents.

Format: `RX · status · bug description / prevention`

Status codes:
- ✅ **blocked** — rule in effect, the bug class is impossible to introduce
- 🟡 **enforced-by-review** — rule exists, enforcement is human (PR review)
- 🔴 **mitigated** — rule catches variants but edge cases can still land

---

## Rule 1 · Typed newtypes for domain IDs

**Enforcement**: compiler via `xau_core::types`; `#[derive(TryFrom)]`
bounds.

- ✅ **R2#6** · `install_client` accepted empty xuid → `/profile/xuid()/...` 400s. Now `Xuid::try_from("")` returns `ValidationError::Empty`.
- ✅ **arg-order swap** (unlock path) · `unlock_achievement(ach_id, title_id, xuid)` compiled. Now the three typed params are incompatible.
- ✅ **R2#14** · `make_default_filename` byte-slice panic on UTF-8 boundary → now char-wise; `Gamertag::try_from` trims.
- ✅ **R1#13 (storage)** · byte-boundary panic in `built_at[..10]` → same fix via newtype-backed validation.
- 🟡 **future**: plan files shipping with corrupt id fields won't load silently — `serde(try_from)` surfaces at parse time.

## Rule 2 · `enum` over `bool` in public API

**Enforcement**: human review (PR checklist).

- 🟡 **historical** · bit-by-bit `resume: bool` ambiguity. A `ResumeMode` enum would have prevented "resume from what?" confusion.
- 🟡 **preventive**: any future `include_complete: bool` / `strict: bool` / `force: bool` flag that grows a third state.

## Rule 3 · `serde_json::Value` only at IPC boundary

**Enforcement**: clippy `disallowed-methods` bans `Value::as_str` in
non-IPC paths (Onda 3); typed request structs at all handlers.

- ✅ **R1#8** · IPC request struct missing `deny_unknown_fields` let `selectedTitles` (camelCase) silently fall to default.
- ✅ **R1#7** · `plans.scan_started` branch that silently matched. Typed parsing with `match` on structured input.
- 🟡 **future**: any Rust-side rename of an IPC field surfaces as compile error in the `ts-rs` export, which fails the JS build.

## Rule 4 · Silent error swallow = `#[allow]` + justify

**Enforcement**: clippy `disallowed-methods` on `.ok()`; CI blocks
`#[allow]` without adjacent comment (Onda 3).

- ✅ **R1#13** · `let _ = stop_heartbeat(...)` on drop path. Now: `if let Err(e) = ... { tracing::debug!(?e, "why it's ok"); }`.
- ✅ **R1#6** · `permit.acquire_owned().await.ok()` silently swallowed semaphore-closed. Now: `let Ok(_p) = ... else { return }`.
- ✅ **R2#34** · Logout handler threw, `setLoggedIn(false)` never ran. Now wrapped in `try/finally`.
- ✅ **R2#35** · Replay-stop handler no try/catch → no feedback. Now wrapped.
- 🔴 **partial**: JS-side `.catch(() => {})` on network calls can still swallow. Under review.

## Rule 5 · Strong time types, not integers

**Enforcement**: human review; clippy `cast_possible_wrap` = warn
(Onda 1) surfaces the worst sites.

- ✅ **R2#2** · `time_budget = Duration::MAX` → `d.as_secs() as i64` wrapped negative. Fixed via `i64::try_from`; runners now use `Duration` end-to-end.
- 🔴 **mitigated**: time_unlocked in `PlanEntry` is still `String` (ISO-8601). Parsed at the boundary (scheduler) via `parse_iso_public`. Full migration = Phase 5 of the refactor plan.

## Rule 6 · Partial success as sum type

**Enforcement**: compiler via `match` exhaustiveness on `TitleResult`
/ `BatchOutcome`.

- ✅ **R1#1** · `joins.abort_all()` cancellations counted as panics. Now `e.is_cancelled()` routes to its own variant.
- ✅ **R2#11** · `Stopped` state under-reported counters. Enum variant captures this.
- ✅ **R2#33** · Nuclear `JoinError` silent warn, no counter increment. Pattern applied: panic path advances `processed` + surfaces via variant.
- ✅ **R1#11** · bit-by-bit safety-gate filter silently credited pre-filter gamerscore. Recomputed via typed variant boundary.
- ✅ **R2#22** · safety gate `Err` on one metadata fetch dropped entire title. Will return `Ok((unchanged_ids, 0))` with warn — future refactor.

## Rule 7 · Owned tasks + `CancellationToken`

**Enforcement**: clippy `disallowed-methods` bans raw `tokio::spawn`
(Onda 3 target); `JoinSet`/`Worker` struct pattern required.

- ✅ **R1#9** · scan workers not aborted on stall → `AtomicBool abort_flag` + `sem.close()`. Future: `CancellationToken` replaces hand-rolled.
- ✅ **R1#10** · parse_retry_after HTTP-date fallthrough. Not lifecycle but same family (silent-acceptance).
- 🟡 **R2#42** · presence keepalive + spoof_farm mutual kill. Arbitration = Rule 9 (pending).
- 🟡 **future**: multi-scan cards firing without supervisor.

## Rule 8 · Identity change cancels dependent tasks

**Enforcement**: broadcast `CancellationToken` child from `SessionState`
transitions (Onda 6 target).

- 🟡 **preventive**: "bit-by-bit continued after I logged out" — reported once informally, not yet a numbered bug.
- 🟡 **preventive**: "presence heartbeat for deleted profile" — TTL masks this today; would surface if presence TTL dropped.

## Rule 9 · Central arbitration for shared endpoints

**Enforcement**: single `PresenceCoordinator` module (Onda 6 target).

- 🟡 **R2#42** · bit-by-bit keepalive + spoof_farm both POST to `/presence`, last-write-wins. Needs coordinator; ticket open.
- 🟡 **preventive**: future feature that writes to `/achievements/update` from a second thread.

## Rule 10 · Cache TTL + invalidation documented

**Enforcement**: human review; doc comment on every cache field.

- ✅ **MyUnlocksCache** (ipc.rs) · 5-min TTL documented; invalidates on xuid change; fallback = re-fetch.
- ✅ **community cache client** · 10-min TTL documented; refresh on plan rebuild.
- 🟡 **throttle_gates** (xbox/client.rs) · TTL implicit in server Retry-After. Lazy cleanup on `wait_at_gate`. Audit R2#12 flagged noise risk, not correctness.

## Rule 11 · JS↔Rust contract generated once

**Enforcement**: `ts-rs::TS` derive on all request structs (Onda 5 target).

- ✅ **R1#8** · camelCase/snake_case mismatch between JS and typed Rust struct. `deny_unknown_fields` closes the silent-drop variant; `ts-rs` closes the typo-at-JS-side variant.
- 🟡 **preventive**: Rust field rename without JS update.

---

## Bugs that rules do NOT fully block

These **logic-level bugs** aren't caught by types + lints. Property
tests (proptest) and integration harness cover them where fixed-case
unit tests miss. Listed below, annotated by status:

**#IDENTITY-001 · FIXED (generation counter)** · `build_client_from_xauth`
and `install_client` took `identity_swap` AFTER `validate_token.await`.
Logout racing an in-flight login could run to completion, write
`LoggedOut`, then the resolving login wrote `LoggedIn` over it. The
`identity_swap` lock alone doesn't close this because it's taken too
late. Fix: `identity_generation: AtomicU64` captured before await,
verified under the lock; mismatch aborts the stale commit. Logout
bumps the counter so all in-flight installs bail.

**#SELECT-VS-TOPN · FIXED (was claimed fixed in an earlier session
but wasn't — the fix had only landed in the `estimate` path, not
`run`)** · `bit_by_bit::run()` applied `selected_titles` retain AND
then `top_n_titles` retain-and-truncate. When a caller passed both,
explicitly-picked titles without 100% completion totals got silently
dropped, contradicting the documented "explicit selection overrides
ranking" precedence. Fix: single `has_explicit_selection` gate
around both the 100%-complete retain AND the final truncate — now
`run()` matches `estimate()`'s behavior (same code pattern).

**#IPC-DENY-UNKNOWN · FIXED** · All 9 request structs in
`ipc/requests.rs` now carry `#[serde(deny_unknown_fields)]`. The
earlier module docstring claimed the typed refactor "removed silent
field drop" but without `deny_unknown_fields` it only caught type
mismatches; unknown field NAMES (camelCase typos on the JS side)
still silently fell to default. Fix closes the full class.

**#GHOST-CARD · FIXED** · `_multi_scan.js::reQueue` created the
replacement card via `addScanCard(newId, …)` BEFORE `invoke`, but
the failure path only showed a toast. The new card sat in "queued"
forever because the backend never emitted events for a scan it
didn't accept. Fix: catch branch now calls `updateScanCard(newId,
{status: "error", errorText})`, mirroring the `queueScan()` pattern.

**#DUPLICATE-SCAN-STARTED · FIXED** · The gamertag-only path emitted
`plans.scan_started` twice — once as "resolving…" signal, once
canonical. Frontend listener treated every emit as a state
transition, so gamertag scans showed duplicate start events. Fix:
the resolving-phase signal moved to a distinct
`plans.scan_resolving` event (advisory — updates label only). Canonical
`scan_started` fires exactly once per scan.

---

**#SCHED-001 · FIXED BY PROPTEST** · `compute_schedule_for_title`
scheduled_unix non-monotonic when Scaled mode + future-scheduled
entries. `running_user_last` only advanced when `scheduled <= now`,
so entry N+1 (deferred to future) didn't anchor N+2. When
scaled-gap(N+1→N+2) < scaled-gap(N→N+1), N+2 could land BEFORE
N+1. Fix: unconditionally update the anchor. Caught by
`tests/prop_schedule.rs::schedule_is_monotonic` on the FIRST run.



- **R2#10** · Event-based detection via `msg.contains("\"code\":49")` — fragile substring. Fix: parse body as JSON. Rule 3 (typed parsing at boundaries) helps but isn't automatic.
- **R2#13** · `parse_imf_fixdate` rejects single-digit days — boundary case the tests didn't cover. Fuzz would have caught.
- **R1#3** · `run()` vs `estimate()` precedence divergence on `selected_titles` + `top_n_titles`. Two functions reimplementing the same logic; property test + integration (same input → same output) would have failed.
- **R2#20** · scan `abort_flag` not checked after retry sleep. Race window; `loom` test could prove.
- **R2#24** · nuclear BulkScan doesn't apply device filter. Contract drift between code paths; integration test would catch.
- **R2#29** · aggregate junk detection inconsistent with builder. Shared helper `TitleTotals::is_valid()` consolidates; rule 3 informs the refactor.
- **R2#38** · `prompt()` path traversal unsanitized. UI concern; CSP + backend canonicalize.

These drive the **Phase 4 (proptest)** and **Phase 7 (integration
harness)** of the refactor plan — they're the "runtime safety net"
that catches what compile-time safety doesn't.

---

## How to add a bug to this inventory

When fixing a bug that belongs here (i.e., a class that should never
reopen):

1. Add the bug row under the rule that now blocks it.
2. If no rule blocks it, add the rule to `ARCHITECTURE.md` first.
3. Reference the rule number in the commit message.
4. Update enforcement (lint / test / doc) in the same PR.

When relaxing enforcement:

1. List which bugs reopen (read this doc).
2. If you accept the risk, document why in the PR description.
3. Move the bug to "mitigated" with the rationale.

This doc is a living record. It's only useful if it's kept current.
