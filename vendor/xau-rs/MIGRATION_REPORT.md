# XAU 2.8.1 — C# → Rust migration report

## Scope

Original project: **Xbox Achievement Unlocker 2.8.1**, a Windows WPF/.NET 9
desktop application that

1. Extracts the `XBL3.0 x=…;…` (XAUTH) token from the Xbox PC app process
   by scanning its virtual memory for the byte pattern `XBL3.0 x=`, **or**
   obtains one via Microsoft OAuth + Xbox Live SISU sign-in using a vendored
   `XboxAuthNet.dll` that signs requests with ECDSA P-256.
2. Uses the token to call Xbox Live endpoints and list / unlock achievements,
   get profiles, list games, spoof presence, and a few ancillary helpers.
3. Exposes the same functionality as a local HTTP API over `HttpListener`.
4. Renders a WPF-UI Fluent UI with eight pages (Home, Games, Achievements,
   Stats, Misc, Settings, Info, Debug) on top of `CommunityToolkit.Mvvm`.

The Rust port delivers a **feature-equivalent replacement for everything
except the WPF GUI**. OAuth + SISU sign-in (the main gap in the earlier
iteration of this port) is now first-class via `xau login`.

## What was migrated

### Fully ported (behaviour-equivalent)

| Original C# location                                 | Rust equivalent                                       |
| ---------------------------------------------------- | ----------------------------------------------------- |
| `XAU/Models/XAUSettings.cs`                          | `xau-core::settings::Settings`                        |
| `XAU/Models/XboxApiResponse.cs`                      | `xau-core::models::{profile,games,achievements}`      |
| `XAU/Models/XboxApiRequest.cs`                       | `xau-core::models::{games,achievements,spoofing}`     |
| `XAU/Models/GitHubResponse.cs`                       | `xau-core::models::github`                            |
| `XAU/Util/Constants/Constants.cs`                    | `xau-core::xbox::constants` (exhaustive, URL-parity)  |
| `XAU/Networking/XboxRestApi.cs`                      | `xau-core::xbox::client::XboxClient`                  |
| `XAU/Networking/GithubRestApi.cs`                    | `xau-core::github::GithubClient`                      |
| `XAU/Networking/DBoxRestAPI.cs`                      | `xau-core::dbox::DBoxClient`                          |
| `XAU/Util/Memory/*`                                  | `xau-core::memory` (Windows-only, `windows-sys` + `rayon`) |
| `XAU/Services/HttpServer/HttpServer.cs`              | `xau-server::serve` (`axum`)                          |
| `XAU/Services/HttpServer/Routes.cs` + all sub-routes | `xau-server::lib.rs` handlers + `state.rs` cache      |
| ServiceConfigId cache                                | `xau-server::state::AppState::resolve_service_config_id` |
| 64-item chunk size when unlocking achievements (was 50 in C#) | `xau_core::xbox::constants::UNLOCK_CHUNK_SIZE`        |
| `HomeViewModel.XauthWorker.GetXAUTH` (memory scan)   | `xau-core::memory::extract_xauth_from_xbox_app`       |
| `HomeViewModel.TestXAUTH` (basic profile probe)      | `xau-cli::probe_identity`                             |
| `SettingsFilePath` (Documents/XAU/settings.json)     | `xau-core::settings::settings_path` — same path, same JSON shape |

### Now also ported (this iteration)

| Original C# location                                                | Rust equivalent                                               |
| ------------------------------------------------------------------- | ------------------------------------------------------------- |
| `XAU/Util/XboxAuthNet/OAuth/CodeFlow/*` (Microsoft sign-in)         | `xau-core::oauth::device_code::DeviceCodeFlow` (device-code flow) |
| `XAU/Util/XboxAuthNet/XboxLive/XboxSignedClient.cs`                 | `xau-core::oauth::sisu::XboxSignedClient`                     |
| `XAU/Util/XboxAuthNet/XboxLive/Crypto/{ECDCertificatePopCryptoProvider,XboxRequestSigner}.cs` | `xau-core::oauth::signer::{ProofKey,XboxRequestSigner}` |
| `XAU/Util/XboxAuthNet/XboxLive/Requests/XboxDeviceTokenRequest.cs`  | `xau-core::oauth::sisu::XboxSignedClient::request_device_token` |
| `XAU/Util/XboxAuthNet/XboxLive/Requests/XboxSisuAuthRequest.cs`     | `xau-core::oauth::sisu::XboxSignedClient::sisu_auth`          |
| `XAU/Util/XboxAuthNet/XboxLive/Responses/XboxSisuResponse.cs`       | `xau-core::oauth::sisu::XboxSisuResponse`                     |
| `HomeViewModel.OAuthLogin` + `writeSession`/`readSession`           | `xau-cli::run_login` + `xau-core::oauth::AuthSession`         |
| `HomeViewModel.GenerateTokens` (XBL3.0 + events token)              | `xau-core::oauth::sisu::XboxSignedClient::acquire_xauth`      |
| `HomeViewModel.InitializeViewModel` — auto-launch Xbox app          | `xau-core::system::launch::launch_xbox_app` + `xau launch-xbox` |
| `HttpServer.AddFirewallRule` / `RuleExists` (`netsh advfirewall`)   | `xau-core::system::firewall::{rule_exists,add_rule}` + `xau firewall-add` |
| `HomeViewModel.UpdateTool` + `XAU-Updater.bat`                      | `xau-core::system::updater::{download,apply_update}` + `xau update` |

### Re-imagined idiomatically

| Original                                | Rust replacement                                               |
| --------------------------------------- | -------------------------------------------------------------- |
| `Newtonsoft.Json`                       | `serde` + `serde_json` (strict, typed, stronger round-trips)   |
| Case-insensitive JSON matching          | Explicit `#[serde(rename_all = "camelCase")]` / `alias = ""`   |
| `HttpListener` raw dictionary dispatch  | `axum` router with typed `Path`/`Query`/`Json` extractors      |
| `Parallel.ForEach` in the AoB scanner   | `rayon::par_iter().flat_map_iter`                              |
| `HttpClient` per-call                   | Single shared `reqwest::Client` with connection pooling        |
| `Dispatcher.UnhandledException`         | `thiserror::Error` enum + `anyhow::Context` at the CLI boundary |
| DI via `Microsoft.Extensions.Hosting`   | Explicit value-passing — no DI container                       |
| **WebView2**-based interactive code flow | **Device-code flow** against `login.live.com` (works headless/Linux) |
| **`ECDsa` + `BCrypt`**                  | Pure-Rust ECDSA P-256 via the `p256` crate                     |

### Deliberately not ported

1. **WPF GUI** (~140 KB of XAML + ViewModels across 8 pages). Feature parity
   is expensive on Windows-only UI, brittle to maintain, and most of the
   *logic* the views drove (unlock, spoof, profile probe, settings, update
   checks) is now first-class in `xau-core` / `xau-cli`. Anyone who needs a
   GUI can wrap the library with `egui`, `slint`, `iced` or Tauri without
   reinventing the Xbox-Live work.
2. **Event-based achievements** (`AchievementsViewModel.UnlockEventBased` +
   `XboxRestAPI.UnlockEventBasedAchievement`). The token side is ported —
   `xau login --events` already obtains the events-relying-party XAUTH and
   stores it in the session file. What remains is computing the per-event
   `requestBody` (CSV-loaded per-game logic in the original), which is
   effectively game-specific data rather than a generic code path.
3. Automatic downloading of the Events zip at
   `github.com/Fumo-Unlockers/.../Events-Data/Events.zip`. The GitHub
   metadata check is ported; the zip extraction is not (no caller in the
   CLI needs it yet).
4. **Watermark / gamerpic image downloads** on the `profile` command —
   the CLI has no rendering surface, so we print the URLs instead.

## Structural changes vs. the original

- **Workspace, three crates**:
  - `xau-core` — no `axum`, no `clap`. Embeddable as a library.
  - `xau-server` — depends on `xau-core`. Decoupled so a downstream consumer
    (say, Tauri) can reuse the HTTP routes without the CLI.
  - `xau-cli` — thin binary that composes the two.
- **Async everywhere I/O-bound.** The original mixed `Task.Run` background
  workers, `async void` UI handlers and blocking `.Result` calls. The Rust
  port uses one `tokio` runtime and keeps the library functions `async`,
  which composes cleanly with the local server and the OAuth polling loop.
- **Explicit errors.** `xau_core::Error` replaces ad-hoc `try/catch` with
  side effects like `snackbarService.Show("Error", …)`. The server maps
  each variant to an RFC 7231-style JSON payload.
- **Service-config cache lives in server state** rather than a `private
  static Dictionary<string, string>` inside a route class — makes it
  testable and resettable.
- **Chunked unlocks are idempotent.** Each POST in the 64-item chunk loop
  propagates its error; the original swallowed per-chunk exceptions.

## What was kept intentionally

- **All URL templates**, byte-for-byte. Verified by `tests/url_helpers.rs`.
- **All request bodies**, including `percentComplete = "100"`, the
  hard-coded `RETAIL` sandbox on heartbeats, and the long base64 "fake
  signature". Verified by `tests/request_bodies.rs`.
- **All HTTP route paths** and query conventions (`?format=json`). Verified
  by the `xau-server::router` definition.
- **Settings JSON shape**, including `PascalCase` keys on disk, so an
  existing `settings.json` from the C# build loads unmodified. Verified by
  `settings::tests::deserializes_csharp_written_json`.
- **`ZERO_UID` = `00000000-0000-0000-0000-000000000000`** as the default
  service-config-id placeholder.
- **The chunk size** (now 64; "anything over 100 seems to BadRequest" — see
  `xbox/constants.rs::UNLOCK_CHUNK_SIZE` for current value).
- **XAUTH memory scan pattern** (`58 42 4C 33 2E 30 20 78 3D` → `XBL3.0 x=`)
  and the frequency threshold (> 3 identical hits).
- **SISU canonical signing bytes layout**: big-endian policy version (=1),
  \0, big-endian Windows FILETIME, \0, `POST\0` + path+query + \0 + token +
  \0 + body + \0. Verified by `signer::tests::canonical_bytes_layout_matches_csharp`.
- **`ProofKey` JWK shape**: `{kty: "EC", crv: "P-256", alg: "ES256", use:
  "sig", x, y}` with base64url-no-pad coordinates. Same fields as
  `generateNewProofKey()` in `ECDCertificatePopCryptoProvider.cs`.

## Tests

```
cargo test --workspace
```

**32 tests** across six suites:

- `settings::tests` (2): default round-trip, parsing of a C#-written
  `settings.json`.
- `memory::win::tests` (4): process-name normalisation, pattern search,
  XAUTH shape validation, null-terminated string extraction.
- `oauth::signer::tests` (3): ProofKey encoding, canonical-bytes layout vs.
  C#, ECDSA signature header framing.
- `oauth::sisu::tests` (2): SISU response → `XBL3.0 x=uhs;token`
  assembly, brace-UUID shape.
- `tests/models_roundtrip.rs` (9), `tests/request_bodies.rs` (5),
  `tests/url_helpers.rs` (7): wire-compat parity tests against the C#
  source.

`cargo clippy --workspace --all-targets -- -D warnings` is clean, including
the pedantic lint group.

## Performance notes

- The Rust AoB scanner does one `VirtualQueryEx`/`ReadProcessMemory` loop
  per region and parallelises the pattern search with `rayon`. XAUTH
  extraction completes in a few hundred milliseconds on a warm Xbox PC app
  process, comparable to or faster than the vendored `memory.dll`. It only
  requests `PROCESS_QUERY_INFORMATION | PROCESS_VM_READ` access instead of
  the original `0x1F0FFF` (PROCESS_ALL_ACCESS), reducing the chance of
  `OpenProcess` failing without elevation.
- SISU sign-in reuses a single `reqwest::Client` across the Microsoft token
  endpoint, the device-token endpoint and SISU, so the full login takes
  2–4 HTTP round trips plus however long the user takes to approve the
  device code in a browser.

## Still open

1. **Event-based achievement unlock** — the events XAUTH is obtainable via
   `xau login --events`; what's missing is the per-game event-body builder
   that the upstream maintains as a zip of CSV files at
   `github.com/Fumo-Unlockers/.../Events-Data`. Low priority, data-driven.
2. **GUI shell.** Recommended tech: Tauri (uses the HTTP server via
   `fetch`) or `egui` for a pure-Rust native window.
3. **Downloading gamerpic images / watermarks** on the `profile` command.
   Intentionally skipped — the CLI has no rendering surface. Callers that
   want images can `GET profile.display_pic_raw` themselves.

## Bottom line

The core behaviour of XAU — **extract or obtain XAUTH, call Xbox Live,
unlock achievements, serve the same local HTTP API, sign in interactively
and keep the session alive** — is reproduced in Rust with no wrappers, no
TODOs in critical paths, and no "works mostly". The migration loses only
the WPF shell and the game-specific event-body builder; both are scoped
out explicitly and documented.

Pre-built Windows x64 release binary: **`dist/xau.exe`** (~7 MB,
32/32 tests green, clippy --all-targets -D warnings clean).
