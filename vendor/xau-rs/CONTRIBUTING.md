# Contributing to xau-rs

Before opening a PR, read [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).
It's ~5 minutes and covers the 11 rules the codebase lives by. PRs
that violate a rule get sent back with a reference to it — the rule
exists because ignoring it has cost us real bugs (see
[`docs/BUGS_BLOCKED.md`](docs/BUGS_BLOCKED.md)).

## Before you push

Run locally:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo test --workspace
cargo build --release --workspace
```

If any of those fail, CI will fail. Don't expect reviewers to run
them for you.

### CI gates (what WILL block your PR)

- **`.github/workflows/ci.yml`** — runs on every push + PR:
  - `cargo fmt --check` — formatting must match
  - `cargo clippy` — workspace DENY lints must pass
    (`await_holding_lock`, `fallible_impl_from`, `panic_in_result_fn`,
    `dbg_macro`, `todo`, `unimplemented`, `correctness`, `suspicious`)
  - `cargo nextest run` — all tests pass
  - `cargo build --release` — release profile also compiles

- **`.github/workflows/security.yml`** — runs on dep changes + weekly:
  - `cargo deny check` — license policy + advisory bans
    (config in `deny.toml`)
  - `cargo audit` — RustSec advisories
  - `cargo udeps` — unused deps (informational, doesn't block)

### Known baseline warnings (temporary)

The workspace currently has ~600 pre-existing clippy warnings
(mostly `expect_used` on mutex poison + `println!` in the CLI / tests).
These are scheduled for a dedicated baseline-cleanup PR. Until then:

- **Do NOT add new `.unwrap()` / `.expect()` without a `// SAFETY:`
  comment.** The rule applies now, even though CI doesn't block
  (yet) on the warning level — reviewers will flag it.
- **Do NOT add new `println!` / `eprintln!` in production code** —
  use `tracing`. CLI binaries have a blanket `#[allow]` planned.
- **Do NOT add new `as` casts on integer types** without a comment
  explaining why truncation/wrap/sign-loss is safe.

After the baseline-cleanup PR lands, `RUSTFLAGS="-D warnings"` flips
on in CI and every new warning becomes a hard block.

## PR checklist

Copy this into your PR description and tick what applies:

### Correctness (mandatory)

- [ ] No new `String` / `u64` for domain IDs — used
      `Xuid`/`TitleId`/`AchievementId`/`ServiceConfigId` from
      `xau_core::types`
- [ ] No new `bool` in public API selecting behavior — introduced
      an `enum` instead
- [ ] No new `serde_json::Value` inside `xau-core` — stayed at the
      IPC boundary in `crates/xau-gui/src/ipc/requests.rs`
- [ ] No new `.unwrap()` / `.expect()` without a `// SAFETY:` /
      `// INVARIANT:` comment explaining why it can't fail
- [ ] No new `.ok()` on `Result` used to silence errors — at
      minimum logged via `.map_err(|e| { tracing::warn!(?e); e })?`
- [ ] No new `tokio::spawn` without a `JoinHandle` stored AND a
      `CancellationToken` passed through (or `JoinSet` owning)
- [ ] If you migrated an IPC handler, it now has
      `#[serde(deny_unknown_fields)]`
- [ ] If you added a state enum, every `match` on it is
      exhaustive (no `_ =>` wildcard on internal sum types)

### Lifecycle (mandatory for new tasks / long-running state)

- [ ] Any new task I spawn is cancelled when: logout fires, identity
      changes, the user clicks Stop on the relevant UI
- [ ] Any new cache I add has a declared TTL, a documented
      invalidation trigger, and a fallback strategy
- [ ] Any new Xbox endpoint I call is classified: read-only
      (OK to rotate via pool) or mutating (pinned to active
      identity via `headers_with_active`)
- [ ] No two features mutate the same Xbox endpoint without
      arbitration (see Rule 9)

### Tests (strongly recommended)

- [ ] Unit tests cover the new code's happy path
- [ ] At least one unit test covers an error path (bad input,
      network failure mocked, etc.)
- [ ] If the change touched pure logic (scheduling, math,
      validation), I considered adding a `proptest` (not required
      but appreciated)
- [ ] If the change is a bug fix, I added a regression test that
      fails against the pre-fix code

### Docs (when touching public surface)

- [ ] New public types/functions have doc comments explaining
      intent, not just what they literally do
- [ ] If I added a new rule / removed one / weakened enforcement,
      I updated `docs/ARCHITECTURE.md`
- [ ] If I fixed a bug that belongs in the inventory, I added it
      to `docs/BUGS_BLOCKED.md` with which rule now blocks it

### Discipline (always)

- [ ] Every `#[allow(clippy::...)]` I added has a comment
      explaining why
- [ ] No commented-out code left behind
- [ ] No `dbg!` / `println!` / `print!` added (use `tracing`)
- [ ] If the PR touches CI or tooling, `docs/ARCHITECTURE.md`
      reflects the change

---

## What a good PR looks like

- **One change, one PR.** If you're fixing a bug AND adding a
  feature, split them. Reviewers can't evaluate entangled diffs.
- **Description explains "why", not "what".** The code shows what
  you did; the PR body should explain why you chose this approach
  over alternatives.
- **Commits are atomic.** Each commit compiles + tests pass. If I
  `git bisect`, the tree should never be in a broken state.
- **Title is one line, imperative: "Fix X", "Add Y", "Remove Z".**
  Not "fixes #123" (put that in the body).

## What gets a PR rejected fast

- `#[allow]` without a comment explaining
- New `.unwrap()` on a `Result` that's actually fallible
- New `tokio::spawn` that returns `JoinHandle<()>` and immediately
  drops it
- `if` conditions on inline `&str` comparisons with Xbox error
  messages — parse the JSON, don't substring-match
- New handler taking `args: serde_json::Value` instead of a typed
  struct
- "I'll add tests in a follow-up" (no)

## How review works

- Reviewer's first job: check the checklist above. Anything
  unticked needs either a fix or a rationale.
- Reviewer's second job: look for invariants the type system
  doesn't catch — the 25% of bug classes that lints don't cover
  (logic bugs, UX mismatch, performance regressions).
- Reviewer is expected to RUN the code if the PR touches a
  user-facing flow. Not just read it.
- If CI is red, reviewer does NOT review. Fix CI first.

## Bug reports

Bug reports live in GitHub Issues. A good one has:

- What you expected
- What happened instead
- Minimal reproduction (plan JSON, exact gamertag, exact button
  clicks)
- Logs from the debug console (press F12 in the app, copy the
  `[INFO] / [WARN]` lines)
- xau-gui.exe version (shown at bottom of the app)

Without those four, we can't tell a real bug from a transient
Xbox API hiccup.

---

That's it. The rules exist to protect your time and mine — when
you're 6 months deep in the code and wonder why something is a
type and not a string, the answer is in
`docs/BUGS_BLOCKED.md`. Read it, trust the process, ship good code.
