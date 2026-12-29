# ArcticStrap

**ArcticStrap** is an open-source, Windows-only companion application and bootstrapper for the **official Roblox Player**, developed by **Breeze-offical** and inspired by Bloxstrap.

> **Important:** ArcticStrap does **not** reimplement, modify, or replace the Roblox Player. It is strictly a launcher/bootstrapper and companion tool for the official Roblox Player installation.

## Status

- **Stages 1.0–1.5 (Backend)**: Complete.
- **Stages 2.0–2.5 (Iced 0.13 UI)**: Complete — Dashboard, Roblox Management (installs, read-only vs per-user details, `GlobalBasicSettings_13.xml` backup/confirmed restore, profile CRUD), Network Diagnostics (independent DNS & TCP handshake probes), Settings (validated atomic save & confirmed reset), Updates (honest verification readiness & policy view), Logs (bounded sanitized tail viewer), keyboard shortcuts (`Ctrl+1`..`Ctrl+6`), back navigation, and CLI `gui` integration.
- **Stage 3 (GitHub Actions CI/CD)**: Verification pipeline configured for remote Linux checks/tests, dependency/security auditing, and Windows x86_64 MSVC cross-compilation/release packaging.

## Workspace Architecture

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the dependency graph and security invariants.

| Crate | Responsibility |
| --- | --- |
| `arctic-core` | Centralized errors, `AppConfig` + profile CRUD, GUI-safe rotating logger + `read_log_tail`, background task helper. |
| `arctic-platform` | OS-isolated `Platform` trait (`windows.rs` / `linux_stub.rs`) and `safe_fs`. |
| `arctic-roblox` | Strict version validation, install discovery, official config backup/list/restore. |
| `arctic-net` | Independent DNS & TCP handshake diagnostics (not Roblox in-game latency). |
| `arctic-updater` | Ed25519 + SHA-256 verification, keyring, HTTPS policy, staging, rollback. |
| `arctic-ui` | Iced 0.13 UI across all 6 pages with reusable components and dark accessible palette. |
| `arctic-cli` | `arctic-strap` binary wiring both CLI subcommands and `arctic-strap gui`. |

## CLI Subcommands

```text
arctic-strap gui
arctic-strap info
arctic-strap roblox discover
arctic-strap roblox backup-config
arctic-strap roblox restore-config <BACKUP_PATH>
arctic-strap net diagnose [--host <HOST>] [--port <PORT>] [--samples <N>]
arctic-strap config show | validate | reset
arctic-strap update status
```

## Honest Limitations

- **Official Roblox only**: Never modifies, patches, or injects into Roblox binaries or bypasses authentication/anti-cheat.
- **Network diagnostic scope**: DNS lookup times and TCP handshake RTT do **not** measure proprietary Roblox in-game replication latency. ICMP packet loss is marked unavailable without elevated OS APIs.
- **Updater live transport**: Ed25519 + SHA-256 verification, keyring, HTTPS allowlisting, staging, and rollback exist in `arctic-updater`, but no production update feed, pinned public key, or live HTTP transport is configured yet.
- **Exact Windows build number & Known Folders API**: Currently deferred while `unsafe_code = "forbid"` remains enforced workspace-wide.

## License

Licensed under the **GNU General Public License v3.0 only** (`GPL-3.0-only`). See [LICENSE](LICENSE).
