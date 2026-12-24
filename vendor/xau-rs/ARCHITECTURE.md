# Architecture — where everything lives

xau-rs scans an Xbox profile into a chronological **Plan** of achievements, then
replays those achievements onto *your* account through several runner strategies.
This document is the map: **what each module owns, and which file to open to
change X.** Every `.rs` file also carries a `//!` module doc with the same intent.

```
Xbox profile ──scan──▶  Plan ──save/aggregate──▶  Plan ──replay──▶  your account
             builder.rs        storage/aggregate        one of 3 runners
```

## The four crates

| Crate | Role | Open when… |
|---|---|---|
| **`xau-core`** | All logic: Xbox HTTP, auth, plan model, the runners. No UI. | changing behavior |
| **`xau-gui`** | wry/WebView2 desktop app: a Rust IPC bridge + an embedded HTML/JS/CSS frontend. | changing the app UI |
| **`xau-cli`** | `xau …` command-line front-end over `xau-core`. | changing a CLI command |
| **`xau-server`** | Optional loopback HTTP API (axum) over `xau-core`. | changing the local API |

The data flow lives entirely in `xau-core`; `xau-gui`/`xau-cli`/`xau-server` are
thin front-ends that call into it and poll its progress snapshots.

---

## `xau-core` — the engine

### `plan/` — scan → plan → replay (the heart)

| File | Owns | Open to… |
|---|---|---|
| `plan/mod.rs` | `Plan` / `PlanEntry` on-disk model + the shared per-title span & G-rate **ranking** helpers | change the plan shape or how titles are ranked |
| `plan/builder.rs` | `build_plan` (scan a target xuid → Plan) + profile totals / preview / enumerate reads | change how a plan is built |
| `plan/aggregate.rs` | `best_of_aggregate` — merge N plans into the fastest per-title "best-of" | change how multiple profiles combine |
| `plan/storage.rs` | the saved-plan library on disk (`Documents/XAU/plans/*.json`): list / load / atomic save | change plan persistence |
| `plan/safety.rs` | the single "is this achievement safe to unlock?" gate (revoked / expired / not-yet-open) | change unlock-safety rules |
| `plan/discontinued.rs` | hard blocklist of discontinued/unsafe titles (embedded + user override file) | edit the blocklist |
| `plan/runner_lock.rs` | cross-process RAII "one runner per xuid" lock (heartbeat + stale eviction) | change run exclusivity |
| **`plan/runner.rs`** | the **Mirror** + **Bulk** runners, the ISO-time parser, and **all JSONL forensic-log / failures-DB helpers** | bulk/mirror replay, or anything touching the audit logs |
| **`plan/bit_by_bit/`** | the flagship **bit-by-bit** runner (see below) — split into a module tree | the sophisticated per-title replay |
| `plan/bit_by_bit_estimate.rs` | pure, network-free estimator mirroring the bbb scheduler (GUI preview / forecast). **Two models, picked by `config.sequential`**: concurrent = gap schedule + request-rate ceiling; sequential = sum of per-game playtime floors, `sequential_window` at a time | change the preview/forecast math |
| `plan/nuclear.rs` | "nuclear" runner: 100% every title your own profile has touched | change brute-force unlock |
| `plan/bbb_report.rs` | turn a bit-by-bit run's JSONL log into a report (order/drift/verdict) | change the post-run report |

#### `plan/bit_by_bit/` (was one 8.5k-line file — now one responsibility per module)

| Submodule | Owns |
|---|---|
| `bit_by_bit.rs` (facade) | module tree + public-API re-exports; **start here** |
| `config.rs` | `BitByBitConfig`, `CatchUpMode`, the concurrency ceiling |
| `gap_speedup.rs` | `GapMode`, `MaxSpeedup`, the per-gap/per-title speedup math, and `floor_speedup_secs` (the tier applied to a sequential playtime floor — a separate ladder, because the per-gap one is calibrated for dormant gaps) |
| `progress.rs` | `BitByBitProgress` (the polled snapshot), `BitByBitState`, `BitByBitHandle`, `RecentUnlock`, `SkippedGame` |
| `scheduling.rs` | per-title schedule construction from the plan chronology (`ScheduledEntry`, catch-up, tiered) |
| `pacing.rs` | wall-clock pacing: floor-adjusted targets, the rate pacer, cancellable sleep-to-target |
| `floor_gate.rs` | the sequential playtime-floor precision gate (never 100% faster than the speedrunner — unless the user picks a `max_speedup` tier, which divides the floor on purpose) |
| `process_title.rs` | the per-title unlock loop (`process_title`: probe → pace → gate → POST) |
| `dispatch.rs` | orchestration: `start_bit_by_bit`, the `run` dispatch loop, outcome bookkeeping, terminal reconcile |
| `presence.rs` | the presence keepalive loop (so event-based unlocks commit) |
| `logging.rs` | run-log writers (`bbb_run_start`/`bbb_wire`/`bbb_run_end`) |
| `time.rs` | wall-clock helpers |
| `tests.rs` | the unit-test suite |

### `xbox/` — the Xbox Live HTTP layer

| File | Owns |
|---|---|
| `xbox/mod.rs` | facade — re-exports `XboxClient`, farm, validate |
| `xbox/client.rs` | `XboxClient` construction + the throttle-gate + endpoint families |
| `xbox/client/retry.rs` | **the HTTP choke point**: throttle parking, 401 token rotation, 429/5xx backoff |
| `xbox/client/scan.rs` | the bulk profile-wide achievement scan (paginated, parallel, multi-token) |
| `xbox/client/unlock.rs` | per-title achievement reads + all write/unlock POSTs |
| `xbox/constants.rs` | **every URL, header, and tuning constant** — change an endpoint here |
| `xbox/validate.rs` | standalone XAUTH token validator |
| `xbox/farm.rs` | multi-title presence "farm" loop |

### Auth & credentials

| File | Owns |
|---|---|
| `oauth/mod.rs` | the device-code → SISU → XSTS sign-in facade |
| `oauth/device_code.rs` | Microsoft device-code OAuth flow |
| `oauth/sisu.rs` | Xbox SISU XSTS token exchange |
| `oauth/signer.rs` | the ECDSA P-256 request signer (Xbox proof-of-possession) |
| `oauth/session.rs` | persistent `auth.json` session (skip re-login) |
| `oauth/token_pool.rs` | the multi-account XAUTH token pool + lifecycle state machine |
| `oauth/redact.rs` | token redaction for logs |
| `memory/win.rs` | Windows XAUTH memory scanner (read tokens out of the Xbox app) |
| `memory/{mod,stub}.rs` | cross-platform facade + non-Windows stub |

### Events (telemetry unlock path) & OS integration

| File | Owns |
|---|---|
| `events/bundle.rs` | download + render the `Events.zip` OneCollector templates |
| `events/unlock.rs` | POST a rendered telemetry event (stat-based achievements) |
| `events/replacement.rs` | the Data.json replacement-rule engine |
| `system/{firewall,launch,updater}.rs` | Windows firewall rule, launch the Xbox app, self-update |

### Crate root & shared types

| File | Owns |
|---|---|
| `lib.rs` | module declarations + headline re-exports |
| `types.rs` | validated newtypes (`Xuid`, `TitleId`, `AchievementId`, …) |
| `error.rs` | the crate-wide `Error`/`Result` + log redaction |
| `settings.rs` | persistent app settings + the GUI-wire DTO |
| `fs_atomic.rs` | the one atomic-write helper used everywhere |
| `models/*.rs` | serde DTOs for each Xbox endpoint family (achievements/games/profile/…) |
| `community.rs`, `dbox.rs`, `github.rs` | small external-service clients (prebuilt-plan cache, title search, update-check) |

---

## `xau-gui` — the desktop app

`main.rs` builds the window + WebView; `ipc.rs` is the **IpcBridge** whose
`dispatch()` routes every `method` string to a handler. Handlers are grouped by
concern under `ipc/`:

| File | Handles |
|---|---|
| `ipc.rs` | the bridge core + the `dispatch()` routing table |
| `ipc/requests.rs` | typed request DTOs (`deny_unknown_fields`) |
| `ipc/session_state.rs` | the logged-in/out session sum-type |
| `ipc/auth.rs` | `auth.*` (login/refresh/logout/resume/memory) |
| `ipc/profile.rs` | `profile.*` (profile + totals) |
| `ipc/games.rs` | `games.*` / `achievements.*` / `search.*` |
| `ipc/plan.rs` | `plan.*` (build/preview/summary for "follow a profile") |
| `ipc/replay.rs` | the runner handlers — nuclear + **bit-by-bit** start/stop/status/estimate/report |
| `ipc/plans_folder.rs` | `plans.*` (library + best-of aggregate + background multi-scan) |
| `ipc/community_pool.rs` | `community.*` / `pool.*` |
| `ipc/spoof_farm.rs` | `spoof.*` / `farm.*` presence |
| `ipc/system.rs` | settings / launch / firewall / events / releases |
| `ipc/error_ux.rs` | XauError → localized, actionable UX error |

### Frontend (`web/`, embedded via `include_str!`, composed at startup)

| File | Owns |
|---|---|
| `index.html` | the whole UI shell (sidebar + every page `<section>`) |
| `css/_core.css` | app shell + components + games/achievements |
| `css/_plan.css` | plan/follow + bit-by-bit-specific styling |
| `js/_state_auth.js` | **loads first**: `$`/`invoke`/`toast` helpers, the page router, auth |
| `js/_pool.js` | the token-pool UI |
| `js/_plans_library.js` | the saved-plan library UI |
| `js/_multi_scan.js` | the background multi-scan queue cards |
| `js/_games_farm.js` | games/achievements rendering + spoof/farm UIs |
| `js/_plan_replay.js` | the follow-plan flow + the **entire bit-by-bit dashboard** |

---

## `xau-cli` & `xau-server`

- **`xau-cli/main.rs`** — the clap grammar + async dispatch + XAUTH/client bootstrap.
  Commands live in `commands/`: `replay.rs` (replay / bit-by-bit / nuclear),
  `auth.rs`, `pool.rs`, `community.rs`, `bbb_forecast.rs`, `bbb_report.rs`, `bbb_summary.rs`.
- **`xau-server/`** — `lib.rs` (axum router + loopback CSRF middleware + route handlers),
  `state.rs` (shared identity), `index_html.rs` (static help page).

---

## Forensic logs (all under `Documents/XAU/`)

`unlock-history.jsonl` (every attempt) · `replay-errors.jsonl` · `failed-titles.jsonl`
(the cross-run failures DB) · `unlock-safety-skipped.jsonl` · `bbb-runs/*.jsonl`
(one self-contained log per bit-by-bit run). Path + append helpers all live in
`plan/runner.rs`; the bbb run log is parsed back by `plan/bbb_report.rs`.

---

## Remaining god-files (candidates for the same treatment)

`bit_by_bit.rs` was the worst (8.5k lines → 12 submodules). Still large and
worth splitting when next touched, with a suggested decomposition each:
`plan/runner.rs` (→ `replay` / `isotime` / `audit_log`), `plan/builder.rs`
(→ `build` / `totals` / `preview` / `civil`), `xbox/client.rs`, `xbox/client/scan.rs`,
`oauth/token_pool.rs`, `xau-cli/main.rs`, and the GUI's `ipc.rs` / `ipc/plan.rs` /
`js/_plan_replay.js`.
