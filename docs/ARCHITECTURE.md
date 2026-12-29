# ArcticStrap Architecture

ArcticStrap is a 100% Rust, Windows-only companion application and bootstrapper
for the official Roblox Player, developed by **Breeze-offical** under
`GPL-3.0-only`.

## Dependency Graph

```text
                arctic-cli (binary: arctic-strap)
                 /     |        |         |     \
   arctic-updater  arctic-roblox  arctic-net  arctic-platform  arctic-core
         |              |             |              |
         +--------------+-------------+--------------+---> arctic-core
                        |
                   arctic-platform ---> arctic-core

   arctic-ui (Stage 2.0 Iced launcher — not wired in yet)
```

- `arctic-core`: centralized `ArcticError`, persistent `AppConfig`, GUI-safe
  rotating file + `stderr` logger, and lightweight cooperative background task
  helper (`spawn_cancellable`).
- `arctic-platform`: OS isolation boundary (`Platform` trait, `OsInfo`,
  `InstallScope`, `RobloxInstallRoot`) and safe filesystem primitives
  (`safe_fs`: symlink refusal, canonical child containment, bounded reads,
  atomic writes, backup/restore).
- `arctic-roblox`: strict `RobloxVersion` validation (`version-<16..=64 hex>`),
  per-user & machine-wide installation discovery, and safe backup/restore/write
  for official `GlobalBasicSettings_13.xml`.
- `arctic-net`: independent DNS resolution and TCP handshake diagnostics with
  latency/jitter statistics and explicit `Measured` vs `Unavailable` loss
  semantics.
- `arctic-updater`: Ed25519 signature verification (`verify_strict`), SHA-256
  digest verification (constant-time equality), keyring with rotation &
  revocation, `SemVer` anti-downgrade policy, HTTPS-only URL allowlisting,
  private staging, handoff plan generation, and rollback snapshots.
- `arctic-ui`: Iced 0.13 launcher consuming backend crates across 6 pages
  (`Dashboard`, `Roblox`, `Network`, `Settings`, `Updates`, `Logs`) with shared
  components, high-contrast dark theme, `Ctrl+1`..`Ctrl+6` shortcuts, back
  history, and non-blocking `Task::perform` backend calls.
- `arctic-cli`: integrates all backend crates and `arctic-ui` via subcommands
  (`gui`, `info`, `roblox`, `net`, `config`, `update`).

## Security Invariants

1. **`unsafe_code = "forbid"`**: Kept workspace-wide. Any future Windows FFI
   (`SHGetKnownFolderPath`, `RtlGetVersion` via `windows-sys`) requires an
   explicitly approved design change (`deny` + narrow `#[allow(unsafe_code)]`
   confined to `crates/arctic-platform/src/windows.rs`) or a vetted safe wrapper.
2. **Official Roblox boundaries**: Never replaces the official Roblox Player,
   never bypasses authentication or anti-cheat, never injects into protected
   processes, and never intercepts or replaces proprietary Roblox networking.
3. **Filesystem containment**: Rejects symlinks, requires absolute roots,
   checks canonical containment when paths exist, enforces byte limits on reads,
   and writes files atomically via temp file + `sync_all` + `rename`.
4. **Update trust chain**: Manifests are never deserialized until detached
   Ed25519 signature verification succeeds against an active pinned key. Staged
   artifacts are never executed before size + SHA-256 verification succeeds and
   are deleted immediately on failure.
5. **Log integrity**: Control characters are escaped prior to emitting text or
   JSON Lines log records. GUI mode disables `stderr` and writes strictly to a
   size-bounded rotating log file.

## Stage Boundaries

- **Stages 1.0–1.5 (current)**: Complete backend architecture and CLI wiring.
- **Stage 2.0 (next, not started)**: Iced graphical UI consuming backend crates.
- **Final Stage (after UI)**: GitHub Actions CI/CD for Linux checks/tests and
  Windows MSVC cross-compilation/release verification.
