# xau-rs

[![Status](https://img.shields.io/badge/status-beta-orange)](#)
[![Version](https://img.shields.io/badge/version-2.8.1--beta-blue)](#)
[![Rust](https://img.shields.io/badge/rust-1.75%2B-orange?logo=rust)](https://rustup.rs)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0078D4?logo=windows)](#)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-green)](#license)

A **Rust port of Xbox Achievement Unlocker (XAU) 2.8.1**. The original is a
.NET 9 / WPF desktop app; this rewrite ships the same Xbox Live integration as
four pieces:

1. **`xau-core`** — reusable library (Xbox Live REST client, OAuth device-code
   + SISU sign-in, memory-based XAUTH extraction, plan/replay engine).
2. **`xau-server`** — local HTTP API server, route-compatible with the C#
   `HttpServer`.
3. **`xau-cli`** (`xau`) — full-featured CLI with interactive Microsoft sign-in.
4. **`xau-gui`** — desktop shell built on Wry / WebView2 (replaces the upstream WPF UI).

> **Beta.** API surface is stable but the event-based unlock path is still
> partially wired (token obtainable via `xau login --events`; the unlock
> endpoint itself is not yet routed). Everything else (title-based unlocks,
> profile, games, achievements, spoofing, replay) is feature-equivalent with
> the upstream WPF app.

---

## Highlights

- **No `.NET` runtime, no `memory.dll`, no `XboxAuthNet.dll`.** Pure Rust,
  single self-contained `.exe`.
- **Pure-Rust ECDSA P-256 SISU signing** — `p256` + `rand_core::OsRng`,
  byte-for-byte parity with the vendored `XboxRequestSigner.cs`.
- **Wire-compatible by construction.** Every URL, header, JSON request body
  and canonical signing-bytes layout has a targeted test against the
  original C# source.
- **319+ tests** (unit + integration + proptests) covering serde
  round-trips, URL parity, the Windows memory scanner, the settings JSON
  format, and bit-by-bit replay invariants over ~262 000 random
  configurations.
- **Bit-by-bit replay** preserves per-title chronology with a 5-tier
  speedup ladder, 2-hour title-span guard, and `--strict-audit` mode.

## Status

| Area | Status |
| --- | :---: |
| Domain models (Xbox Live requests / responses) | ✅ |
| Xbox Live REST client (profile, games, achievements, stats, spoof) | ✅ |
| Title-based achievement unlock (64-entry chunking) | ✅ |
| Xbox 360 achievements (read-only) | ✅ |
| Memory-based XAUTH extraction (Windows only) | ✅ |
| Interactive OAuth device-code flow + SISU (ECDSA P-256) | ✅ |
| `xau login` / `refresh` / `logout` with persistent session | ✅ |
| GitHub / dbox.tools helpers | ✅ |
| Local HTTP API server (axum, same routes as C#) | ✅ |
| Settings persistence (JSON-compatible with C#) | ✅ |
| GUI (Wry / WebView2 desktop shell) | ✅ |
| Self-updater + firewall helper + auto-launch Xbox PC app | ✅ |
| Event-based achievements | ⚠️ token obtainable via `xau login --events`; unlock endpoint not yet wired |

---

## Requirements

- **Rust 1.75+** (only for building from source).
- **Windows 10/11 x64** for memory-based XAUTH extraction, auto-launch,
  the firewall helper and the self-updater.
- Linux/macOS builds compile cleanly and expose the HTTP/REST/CLI surface;
  Windows-only helpers return `Error::Unsupported`.

No `memory.dll`, no `XboxAuthNet` DLL, no .NET runtime needed.

## Quick start

Pre-built Windows x64 binaries live in [`dist/`](dist/):

```powershell
./dist/xau.exe --help

# Or copy it onto PATH:
copy dist\xau.exe %USERPROFILE%\Documents\XAU\xau.exe
```

Or build from source:

```bash
cargo build --release
# → target/release/xau.exe
```

Run the test suite:

```bash
cargo test --workspace                                   # 319+ tests
cargo clippy --workspace --all-targets -- -D warnings
```

---

## Authentication

Every command that talks to Xbox Live needs an `XBL3.0 x=…;…` token. The CLI
resolves it in this order (first non-empty wins):

1. `--xauth <TOKEN>` CLI flag
2. `XAU_TOKEN` environment variable
3. Persisted session at `%USERPROFILE%/Documents/XAU/auth.json`
4. Token cache at `%USERPROFILE%/Documents/XAU/xauth.txt`
5. Memory extraction from the `XboxPcApp` process (Windows only)

### Interactive sign-in (works anywhere)

```powershell
xau login
#   Open this URL in a browser:  https://www.microsoft.com/link
#   Enter the code:              ABCD1234
#   Waiting for approval…
#   Signed in. Session saved.

xau refresh   # refresh without re-prompting
```

The device-code flow uses the same `XboxAppPC` client ID
(`000000004424da1f`) as the WPF app and performs its own ECDSA-P256 SISU
signing.

### Extract from the running Xbox PC app (Windows only)

```powershell
xau get-token --cache
# → writes the token to %USERPROFILE%/Documents/XAU/xauth.txt
```

---

## CLI usage

```powershell
xau profile                           # current profile
xau games                             # current user's games (GS + achievements)
xau achievements 1234567890           # achievements for a title
xau unlock 1234567890 1               # unlock one achievement
xau unlock-all 1234567890             # unlock every achievement
xau unlock-all 1234567890 --only-missing

xau spoof 1234567890 --loop-seconds 270   # presence heartbeat (Ctrl-C to stop)
xau stop-spoof

xau search "Halo Infinite"            # dbox.tools title-ID search
xau serve --bind 127.0.0.1:8080       # start local HTTP API server

xau launch-xbox                       # launch Xbox PC app if not running
xau firewall-add --port 8080          # allow inbound TCP/8080 (run as admin)
xau update --yes                      # self-update from latest GitHub release
```

### Bit-by-bit replay

`xau replay --mode bit-by-bit` walks a target's plan **per-game in
chronological order** with real-world gaps preserved. The "santo graal"
guarantee: **per-title achievement order is NEVER broken** — proven by
4 property tests over ~262 000 random configurations.

```powershell
# Faithful replay — preserve every gap exactly (default).
xau replay --mode bit-by-bit plan.json --top-n 10 --max-gap-days 30

# 2× speedup ladder — only compresses gaps ≥ 1 hour, never short titles.
xau replay --mode bit-by-bit plan.json --max-speedup mild

# Aggressive 100× backfill — for cloning a multi-year hunter's profile.
xau replay --mode bit-by-bit plan.json --max-speedup extreme

# Bound the run to 6 hours of wall-clock work; rest defers to next run.
xau replay --mode bit-by-bit plan.json --time-budget-secs 21600

# Headless / scripted runs without the periodic presence heartbeat.
xau replay --mode bit-by-bit plan.json --no-presence
```

#### `--max-speedup` ladder

Compresses **dormant gaps** within an existing run. Per-gap caps:

| Source gap | Per-gap cap | Notes |
| --- | :---: | --- |
| ≤ 1 hour | **1×** | NEVER compressed (intra-session) |
| 1 h < gap ≤ 5 h | **2×** | Active-day cadence preserved |
| 5 h < gap ≤ 30 d | **3×** | Multi-day breaks |
| 30 d < gap ≤ 1 y | **5×** | Multi-month dormant |
| > 1 year | **100×** | Multi-year dormant |

Boundary semantics are **strict-greater** (`>1h`, `>5h`, `>30d`, `>1y`).
Plus a **2-hour title-span guard**: titles whose total source span is
≤ 2 hours are NEVER compressed regardless of tier.

Accepted CLI labels: `off|1x` `2x|mild` `3x|moderate` `5x|fast` `100x|extreme`.

#### Inspecting a plan offline

`xau bbb-summary` previews what a plan + tier will do without firing any
POSTs (no Xbox auth needed):

```powershell
xau bbb-summary plan.json --max-speedup mild --pretty
xau bbb-summary plan.json --max-speedup extreme --out summary.json
xau bbb-summary plan.json | jq '.titles[] | select(.summary.short_title_guard_active==false)'
```

Pure: no auth, no network, deterministic (same input → byte-identical output).

---

## HTTP API

Identical routes to the C# `Services/HttpServer`:

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/` and `/api/` | HTML endpoint browser |
| GET | `/api/xauth[?format=json]` | Current XAUTH token |
| GET | `/api/profile/me` | Current user profile |
| GET | `/api/profile/xuid/:xuid` | Profile by XUID |
| GET | `/api/profile/gt/:gamertag` | Profile by gamertag |
| GET | `/api/games/me` | Current user's games |
| GET | `/api/games/xuid/:xuid` | Games by XUID |
| GET | `/api/games/gt/:gamertag` | Games by gamertag |
| GET | `/api/games/search/titleid/:title_id` | Decorated title lookup |
| GET | `/api/games/search/productid/:prod_id` | Product → title IDs (Game Pass) |
| GET | `/api/achievements/:title_id` | Achievements (Xbox One → 360 fallback) |
| POST | `/api/achievements/unlock` | Unlock a single achievement |
| POST | `/api/achievements/unlockall` | Unlock every achievement of a title |
| GET | `/api/spoof/:title_id` | Presence heartbeat (~5 min TTL) |

---

## Workspace layout

```
xau-rs/
├── Cargo.toml
├── README.md
├── MIGRATION_REPORT.md          # detailed C# → Rust mapping
├── PROOF_OF_CORRECTNESS.md      # invariant proofs for the replay engine
├── docs/
│   ├── ARCHITECTURE.md          # the 11 contributor rules
│   └── BUGS_BLOCKED.md          # incidents each rule prevents
├── dist/                        # pre-built Windows x64 binaries
│   ├── xau.exe                  # CLI    (~11 MB)
│   └── xau-gui.exe              # GUI    (~10 MB)
└── crates/
    ├── xau-core/                # Library: domain + Xbox Live client + OAuth + replay
    ├── xau-server/              # Local HTTP API server (axum)
    ├── xau-cli/                 # `xau` binary
    └── xau-gui/                 # Wry / WebView2 desktop shell
```

## Design notes

- **Async throughout the I/O layer.** `tokio` is the only runtime.
  `XboxClient`, `DeviceCodeFlow` and `XboxSignedClient` each hold a shared
  `reqwest::Client` (gzip + deflate, rustls-tls) safe to call concurrently.
- **ECDSA P-256 signing is pure Rust.** No OpenSSL / BCrypt linkage —
  `p256` + `rand_core::OsRng` produce the ephemeral keypair; `sha2`
  hashes the canonical request bytes; the signature header is assembled
  byte-for-byte like the vendored `XboxRequestSigner.cs`.
- **Typed errors.** A single `xau_core::Error` enum covers IO, HTTP,
  JSON, URL, 401s, missing-argument errors and unsupported platform
  operations. The HTTP server maps them to RFC-7231-shaped JSON responses.
- **No wrappers where Rust has a good primitive.** `serde` + `serde_json`
  replace `Newtonsoft.Json`; `axum` replaces `HttpListener`; `clap`
  replaces the WPF pages; `rayon` parallelises the AoB scanner.
- **Wire-compatible on purpose.** Every URL, header, JSON body and the
  canonical ECDSA signing bytes have targeted tests against the original
  C# source. This is what lets the Rust port slot into existing tooling
  (e.g. XAU Mobile) that speaks the XAU HTTP API.

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the 11 contributor
rules (typed IDs, no `bool` modes, no `serde_json::Value` past the IPC
boundary, etc.) and [`docs/BUGS_BLOCKED.md`](docs/BUGS_BLOCKED.md) for
the concrete incidents each rule prevents.

---

## License

GPL-3.0-or-later, following the upstream project. See the upstream
[`LICENSE`](https://github.com/Fumo-Unlockers/Xbox-Achievement-Unlocker/blob/Main/LICENSE)
and [`LICENSE.MIT`](https://github.com/Fumo-Unlockers/Xbox-Achievement-Unlocker/blob/Main/LICENSE.MIT).

## Credits

- Upstream: [Fumo-Unlockers / Xbox-Achievement-Unlocker](https://github.com/Fumo-Unlockers/Xbox-Achievement-Unlocker)
- Rust port: this repository.
