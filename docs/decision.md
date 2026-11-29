# Decision log

One row per decision that shapes the project. Full reasoning lives in the
linked ADR (`docs/adr/`); decisions without an ADR were scoped tightly enough
to be argued inline — the row itself carries the essential rationale. Dates
are UTC. Status: `accepted` / `superseded by D-xxx` / `revisit-by M#`.

| ID | Date | Decision | Rationale (short) | Link |
| --- | --- | --- | --- | --- |
| D-001 | 2026-11-27 | Desktop GUI = Tauri v2 (Rust core + web frontend, plain static UI directory, no Node build step) | Small binaries, system webview, best packaging story; egui/iced rejected for mature packaging/tray ecosystem (details in ADR) | [ADR-0001](adr/ADR-0001-gui-framework.md) |
| D-002 | 2026-11-27 | Never vendor server binaries; download official distributions at runtime with SHA-256 verification | Repo size/licensing/redistribution risk, checksum trust chain, per-version side-by-side installs (details in ADR) | [ADR-0002](adr/ADR-0002-download-runtimes-not-vendored.md) |
| D-003 | 2026-11-27 | Dual license `MIT OR Apache-2.0` | Rust ecosystem convention; MIT for simplicity, Apache-2.0 for the explicit patent grant (details in ADR) | [ADR-0003](adr/ADR-0003-license.md) |
| D-004 | 2026-11-27 | i18n = Project Fluent (`fluent` crate), en default, en+id shipping in M0 | Mature spec + tooling, ICU-style plural handling later, FTL files reviewable by translators; rust-i18n rejected (details in ADR) | [ADR-0004](adr/ADR-0004-i18n-fluent.md) |
| D-005 | 2026-11-27 | Plugins are declarative-first (TOML manifests); 0.x never executes third-party code | Security: manifests carry URLs+SHA-256+launch args only; script plugins deferred behind an explicit permission model | [ADR-0005](adr/ADR-0005-declarative-first-plugins.md) |
| D-006 | 2026-11-27 | Stack-file (de)serialization lives in `crates/core`, not the CLI | Both the CLI and the desktop dashboard load `langowanserver.toml`; core is the shared domain home; validation must not drift between the two frontends | (this row) |
| D-007 | 2026-11-27 | CLI binaries: `langowanserver` + alias `lsrv` in `crates/cli`; desktop binary named `langowanserver-app` with `productName: LangowanServer` | The milestone spec fixes the CLI binary name; two crates cannot share a binary name without `cargo run` ambiguity, so the GUI takes a suffixed name while bundling keeps the product name | (this row) |
| D-008 | 2026-11-27 | M0 service control = plain detached processes + pid files only | Milestone scope; native SCM/launchd/systemd arrive behind the same `ServiceController` trait (tech_debt #1) | (this row) |
| D-009 | 2026-11-27 | CLI output is plain English in M0; Fluent localization applies to the desktop UI | CLI text is diagnostic (errors from libraries, exit codes); translating it adds keys without user value; revisit if the CLI grows interactive output | (this row) |
| D-010 | 2026-11-27 | FTL keys use dash-separated ids (`dash-stack-line`), never dots | Fluent grammar has no dotted message ids — dotted keys parsed as junk; verified the hard way during M0 (see session log) | (this row) |
| D-011 | 2026-11-27 | All UI strings resolve on the Rust side; the frontend receives finished text (static bundle + pre-formatted dynamic values) | One translation engine (fluent-rs), no placeholder syntax leaking into JS, no second i18n implementation to keep in sync; `STATIC_KEYS` vs dynamic keys enforced by unit test | (this row) |
| D-012 | 2026-11-27 | Run state lives in `<stack_dir>/.langowanserver/run/` (pid files); `LANGOWANSERVER_STACK` env var overrides the stack path (desktop + tests) | Keeps run state next to the stack it belongs to, self-contained and removable; the env var makes GUI-vs-CLI testing deterministic without touching user dirs | (this row) |
| D-013 | 2026-11-27 | Locale choice persists in `<app_data_dir>/langowanserver/locale.txt`; tray labels resolve once at startup | Smallest honest persistence (no settings store yet); tray re-render deferred with tech_debt #5 | (this row) |
