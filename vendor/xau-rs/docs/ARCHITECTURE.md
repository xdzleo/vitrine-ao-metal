# Architecture · xau-rs

This doc is the **contract** every contributor agrees to. Rules below
block specific bug classes we've actually observed in this codebase —
see [`BUGS_BLOCKED.md`](./BUGS_BLOCKED.md) for the concrete incidents
each rule prevents.

Rules are enforced via compiler (`#[forbid]`, typed APIs), CI (`clippy
-D warnings`, `cargo deny`), and human review (PR checklist in
[`../CONTRIBUTING.md`](../CONTRIBUTING.md)). When enforcement isn't
mechanical, the rule still applies — "we didn't have a lint for it" is
not a defence.

---

## The 11 rules

### Rule 1 · IDs críticos sempre `newtype`, nunca `String` / `u64` cru

Domain values that identify real things (users, titles, achievements,
config IDs) flow as typed wrappers from `crate::types`:
`Xuid`, `TitleId`, `AchievementId`, `ServiceConfigId`, `Gamertag`.

```rust
// BAD — three String args you can accidentally shuffle
fn unlock(title_id: &str, xuid: &str, ach_id: &str) -> Result<()>;

// GOOD — compile-time ordering enforced
fn unlock(title_id: &TitleId, xuid: &Xuid, ach_id: &AchievementId) -> Result<()>;
```

Validation happens **at the API boundary** (when data crosses from
JSON / CLI / external source into the core). Internals carry the
typed value; no re-validation needed mid-flight.

**Blocks**: R2 #6 empty xuid in `install_client`, entire arg-order-swap
class across unlock/heartbeat paths.

---

### Rule 2 · `bool` em API pública APENAS pra yes/no óbvio; tudo mais é `enum`

```rust
// BAD — at the call site you need to remember what `true` means
start_bit_by_bit(client, plan, config, resume: bool, presence: bool);

// GOOD — self-documenting, exhaustive match, grows without breakage
enum ResumeMode { Fresh, FromCache, FromPath(PathBuf) }
enum Presence { Keepalive, Off }
```

Applies to config struct fields, request args, function params. A `bool`
is OK when the field name genuinely reads as a yes/no question
(`is_logged_in`, `include_already_complete`). It's NOT ok for modes,
flags that branch behaviour, or anything that might grow a third state.

**Blocks**: historical bit-by-bit `resume: bool` ambiguity; any future
"just add a flag" that ossifies bad design.

---

### Rule 3 · `serde_json::Value` APENAS na fronteira IPC; core usa structs tipadas

The IPC bridge (`crates/xau-gui/src/ipc`) parses the incoming
`serde_json::Value` into a `#[derive(Deserialize)]` struct **once**,
at the handler entry. From that point on, the core receives typed
data. Nothing in `xau-core` takes `Value` as a parameter.

```rust
// BAD — value flows deep into core, accessed via .get("xxx") stringly
pub async fn build_plan(opts: serde_json::Value) -> Result<Plan>;

// GOOD — typed boundary, unknown fields rejected
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanBuildArgs { gamertag: Option<Gamertag>, ... }
pub async fn build_plan(opts: BuildOptions) -> Result<Plan>;
```

Every handler struct gets `#[serde(deny_unknown_fields)]` so a JS-side
typo in a field name becomes a visible error, not a silent default.

**Blocks**: R1 #8 silent field drop (camelCase mismatch), entire "JSON
field renamed on one side but not the other" class.

---

### Rule 4 · `.ok()` / `.unwrap_or_default()` em caminho crítico = `#[allow]` + justificativa

Silent error-swallowing is the reason we shipped "looks logged in but
every IPC returns Unauthorized" for two weeks. Every site that
genuinely needs to ignore an error writes a comment saying WHY:

```rust
// BAD — why? where does the Err go?
let _ = client.stop_heartbeat(&xuid).await;

// GOOD — acceptable because:
// (a) drop path, can't propagate
// (b) Xbox TTL (~5 min) cleans up anyway if we miss
if let Err(e) = client.stop_heartbeat(&xuid).await {
    tracing::debug!(?e, "stop_heartbeat on drop failed; TTL will clean up");
}
```

The lint `clippy::disallowed-methods` bans `.ok()` on `Result` and
`.unwrap_or_default()` on non-trivial types. Exceptions must carry
`#[allow]` with a comment explaining. Review rejects allows without
comments.

**Blocks**: R1 #13 PresenceSender::stop swallow, R2 #34 logout UI
swallow, any future "it just failed silently, no one noticed" bug.

---

### Rule 5 · Tempo importante como `Instant` / `Duration` / `OffsetDateTime`; String só no serialize

Unix timestamps and ISO strings are **wire format**, not working
format. Parse once, at ingest. Work with types that encode "is this
an instant or a duration?" at the type level.

```rust
// BAD — which is it? unix-seconds? unix-millis? ISO string?
fn schedule(entry: &PlanEntry, now: i64, gap: i64) -> i64;

// GOOD — can't mix up unit
fn schedule(entry: &PlanEntry, now: Instant, gap: Duration) -> Instant;
```

Serialization boundaries (plan JSON on disk, Xbox API responses) go
via `Serialize`/`Deserialize` — the typed value owns the format.

**Blocks**: the `d.as_secs() as i64` wrap bug in bit-by-bit
`time_budget = Duration::MAX` (R2 #2), entire "which unit is this int
in" class.

---

### Rule 6 · Partial success = sum type, nunca contadores

When something can partially fail, model the states explicitly. Don't
add "succeeded"/"failed" counters that handlers then interpret via
heuristics.

```rust
// BAD — downstream has to reconstruct what actually happened
struct Outcome { succeeded: u32, failed: u32, name: String }

// GOOD — every state is nameable, exhaustive match mandatory
enum TitleResult {
    Unlocked { count: usize, gamerscore: i32 },
    Partial { succeeded: Vec<...>, failed: Vec<...>, reason: ... },
    Blocked(BlockReason),
    Error(ErrorKind),
    EventBasedSkipped,
}
```

Consumers `match` exhaustively. Adding a state breaks all the match
arms; compiler lists them.

**Blocks**: R1 #1 aborted-as-panic miscount, R1 #11 Stopped state
under-reports, the entire "is this result good or bad?" ambiguity.

---

### Rule 7 · `tokio::spawn` sem dono = banido; supervisor com `JoinSet` + `CancellationToken`

Every long-running task has:
1. A clear owner (stored in a struct, not fire-and-forget)
2. A cancel mechanism (`CancellationToken`)
3. Shutdown on drop (via `JoinSet::abort_all()` in Drop)

```rust
// BAD — nobody knows when this task exits
tokio::spawn(async move { loop { heartbeat().await; sleep(180s).await; } });

// GOOD — owner can stop it, Drop cleans up
struct Keepalive {
    handle: tokio::task::JoinHandle<()>,
    cancel: CancellationToken,
}
impl Drop for Keepalive {
    fn drop(&mut self) {
        self.cancel.cancel();
        self.handle.abort();
    }
}
```

The `clippy::disallowed-methods` bans `tokio::spawn` at module scope.
Handlers that genuinely need fire-and-forget (e.g. event emission)
carry `#[allow]` with justification.

**Blocks**: R1 #9 orphan scan workers, R2 #42 presence + spoof_farm
crosstalk, the entire "task is still running but we forgot about it"
class.

---

### Rule 8 · Job morre em logout / identity change

Any task that holds an identity-scoped resource (Xbox client, xuid
embedded in URL, events token) MUST be cancellable on identity change.
`SessionState::LoggedOut` = every dependent task sees its cancel
signal within one tick.

Implementation: the bridge broadcasts a `CancellationToken` child
that all identity-scoped tasks descend from. `logout` calls
`token.cancel()` before the state swap; descendants abort.

**Blocks**: the "bit-by-bit kept running after I logged out" class,
"presence heartbeat for deleted profile" class.

---

### Rule 9 · Duas coisas mutando o mesmo Xbox endpoint = arbitragem central

Presence heartbeat is written by both the spoof farm AND bit-by-bit
keepalive. Xbox's endpoint is last-write-wins. Without arbitration,
they stomp each other.

```rust
// BAD — independent writers to /presence
spoof_farm.send_heartbeat(xuid, &farm_titles).await;  // thread 1
bit_by_bit.send_heartbeat(xuid, &bbb_titles).await;   // thread 2

// GOOD — single coordinator merges title sets, one physical POST
presence_coordinator.register_titles("farm", farm_titles);
presence_coordinator.register_titles("bitbybit", bbb_titles);
// Coordinator sends union, broadcasts on drop of either registration.
```

**Blocks**: R2 #42 farm+bit-by-bit mutual kill, and future "two
features wrote to achievements concurrently" bugs.

---

### Rule 10 · Cache tem TTL explícita + invalidate-on-condition documentado

Every cached value answers three questions at declaration:
- How long is it valid? (TTL)
- What invalidates it besides TTL? (identity change, explicit refresh, user mutation)
- What's the fallback when stale? (re-fetch, return None, return stale)

```rust
pub struct MyUnlocksCache {
    /// Valid for MY_UNLOCKS_TTL after `fetched_at`.
    /// Invalidates on: xuid change, explicit `plan.refresh`.
    /// Fallback: re-fetch (blocking; <15s on mega-profile).
    pub fetched_at: Instant,
    pub xuid: Xuid,
    pub keys: Arc<HashSet<(TitleId, AchievementId)>>,
}
```

**Blocks**: the "cache showed stale data after profile switch" class.

---

### Rule 11 · Contrato JS ↔ Rust gerado UMA vez

Don't maintain parallel definitions. Rust owns the shape via
`#[derive(ts_rs::TS)]`; JS `.d.ts` is generated. TypeScript compiler
catches field-name mismatches at the JS build step.

```rust
#[derive(Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
pub(super) struct BitByBitStartArgs { ... }
```

**Blocks**: R1 #8 camelCase/snake_case mismatch, future "added field
to Rust, forgot on JS side" class.

---

## Not-rules (explicit non-goals)

We DON'T mandate:

- **100% test coverage** — coverage is a lower bound, not a quality
  signal. Property tests over the logic hot-paths count for more than
  line coverage of getters.
- **Zero `unwrap`** — mutex poison recovery via `PoisonError::into_inner`
  is a legitimate `.expect` site. The rule is "justify exceptions in
  comments", not "remove them all".
- **Async-only or sync-only** — the codebase mixes both. Async where I/O
  happens; sync where state swaps take <1µs.
- **Feature-flag everything** — features that aren't tested in CI are
  technical debt. Keep the combinatorial surface small.

---

## How this document stays current

When a new bug class is observed:
1. Add the rule that would have blocked it (if missing)
2. Add the bug to `BUGS_BLOCKED.md` referencing the rule
3. Add enforcement (lint, test, CI gate) in the same PR

When removing or relaxing a rule:
1. Identify which bug classes reopen (check `BUGS_BLOCKED.md`)
2. Replace with stronger enforcement OR accept the risk with rationale
3. PR description explains the trade-off

If a rule is consistently ignored in review, it's either wrong or
unenforceable. Change it or enforce it; don't let it rot.
