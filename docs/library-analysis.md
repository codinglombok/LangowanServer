# Library analysis

Every significant third-party crate LangowanServer uses: what it does here,
the locked version, its license, and the alternatives that were considered
and rejected. Versions below are read from `Cargo.lock` — the source of
truth — with license strings fetched from the crates.io registry API.
License compatibility: every dependency is MIT and/or Apache-2.0, matching
our dual license (ADR-0003).

## Core runtime dependencies

| Crate | Locked version | License | Used by | Role |
| --- | --- | --- | --- | --- |
| `tauri` | 2.13.0 | Apache-2.0 OR MIT | `crates/app` | Desktop shell: window, tray, IPC commands, embedded static UI. Feature flags used: `tray-icon`. |
| `tauri-build` | 2.8.0 | Apache-2.0 OR MIT | `crates/app` (build script) | Compile-time config validation, asset embedding, Windows resource/icon embedding. |
| `fluent` | 0.17.0 | Apache-2.0 OR MIT | `crates/core::i18n` | Fluent FTL parsing + formatting for all UI strings (ADR-0004). |
| `unic-langid` | 0.9.6 | MIT OR Apache-2.0 | `crates/core::i18n` | `LanguageIdentifier` parsing/validation for locale switch. |
| `clap` | 4.6.10 | MIT OR Apache-2.0 | `crates/cli` | CLI parsing, help/version generation (`--stack`, subcommands). |
| `anyhow` | 1.0.105 | MIT OR Apache-2.0 | `crates/cli` | Boundary error context + `error: {chain}` printing. |
| `serde` | 1.0.229 | MIT OR Apache-2.0 | `core`, `app` | Derive-based (de)serialization: stack files, manifests, Tauri payloads. |
| `thiserror` | 2.0.21 | MIT OR Apache-2.0 | `core`, `services` | Typed library errors (`CoreError`, `ServicesError`). |
| `toml` | 1.2.3 | MIT OR Apache-2.0 | `core`, `downloader` | Stack/manifest file parse + pretty serialization. |
| `libc` | 0.2.191 | MIT OR Apache-2.0 | `services` (unix only) | `kill(pid, sig)` for SIGTERM/SIGKILL and liveness checks. |
| `windows-sys` | 0.101.0 | MIT OR Apache-2.0 | `services` (windows only) | Raw win32 bindings: `OpenProcess`, `GetExitCodeProcess`, `TerminateProcess`, `CloseHandle`. |
| `reqwest` | 0.13.5 | MIT OR Apache-2.0 | `downloader` | Rustls-backed async HTTP downloads with streaming and bounded redirects. |
| `tokio` | 1.54.1 | MIT | `downloader`, `cli` | Async download runtime and CLI networking. |
| `futures-util` | 0.3.34 | MIT OR Apache-2.0 | `downloader` | Stream helpers for HTTP response bodies. |
| `sha2` | 0.11.3 | MIT OR Apache-2.0 | `downloader`, `cli` tests | SHA-256 integrity verification for downloaded archives. |
| `zip` | 9.9.0 | MIT OR Apache-2.0 | `downloader` | ZIP archive extraction with path traversal checks. |
| `tar` | 0.4.46 | MIT OR Apache-2.0 | `downloader` | TAR archive extraction. |
| `flate2` | 1.1.11 | MIT OR Apache-2.0 | `downloader` | Gzip decompression for TAR archives. |
| `lzma-rs` | 0.3.0 | MIT OR Apache-2.0 | `downloader` | XZ decompression for TAR archives. |

## Dev/test dependencies

| Crate | Locked version | License | Role |
| --- | --- | --- | --- |
| `tempfile` | 3.27.0 | MIT OR Apache-2.0 | Isolated test dirs for stack/save/pid-file tests. |
| `serde_json` | 1.0.154 | MIT OR Apache-2.0 | JSON roundtrip tests for serde types. |

## Planned (not yet dependencies — recorded to pre-empt re-evaluation)

| Future crate | For | Milestone | Candidate | Alternatives considered |
| --- | --- | --- | --- | --- |
| Windows SCM | native services | M2 | `windows` crate (typed win32) | raw `windows-sys` (fine for the 4 calls we need today) |
| Config parsing | php.ini/my.cnf editing | M1 | hand-rolled, format-preserving (needed for diff-style edits) | `config-rs` (loses formatting; wrong tool) |

## Rejected alternatives (decisions with reasons)

| Option | Rejected for | Where |
| --- | --- | --- |
| `egui` / `iced` for GUI | Packaging/tray maturity vs Tauri v2; system webview keeps binaries small and lets the UI be a static dir (no Node build step). Full comparison in ADR-0001 | [ADR-0001](adr/ADR-0001-gui-framework.md) |
| `rust-i18n` for i18n | Simple YAML/CSV mapping is enough for keys, but Fluent gives us proper patterns, placeholders, and future ICU pluralization; FTL files are also directly reviewable by translators | [ADR-0004](adr/ADR-0004-i18n-fluent.md) |
| Vendoring server binaries in the repo | Repo size/licensing/redistribution risk; destroys the trust chain (SHA-256 of official artifacts); blocks per-version side-by-side installs | [ADR-0002](adr/ADR-0002-download-runtimes-not-vendored.md) |
| Script plugins in 0.x | Arbitrary third-party code execution is the exact risk declarative manifests avoid; deferred behind an explicit permission model | [ADR-0005](adr/ADR-0005-declarative-first-plugins.md) |
| `regex` for id validation | One trivially-testable function beats a regex engine on the hot path | `crates/core/src/ids.rs` |
| Shell invocation for process control | Injection risk by design; argv-only via `std::process::Command` | `crates/services/src/plain.rs` |

## Note on transitive dependencies

The lockfile pins hundreds of transitive crates (tauri's stack is the
largest). Duplicate major versions inside the lock (e.g. `thiserror` 1.x
pulled by an older transitive path alongside our 2.x) are normal in cargo
and harmless; `cargo tree -d` is the review tool. A `cargo audit`/
`cargo deny` job is planned with M2's downloader work, when the dependency
surface starts touching the network.
