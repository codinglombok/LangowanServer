# Changelog

All notable changes to LangowanServer are documented here. The format is
based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versions
follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html), and dates
are UTC.

While the project is `0.x`, the minor version tracks the milestone wave
(0.1 = M0 foundation) and **every release may contain breaking changes** —
the stack-file and manifest schemas are explicitly allowed to break until
1.0. SemVer guarantees start at 1.0.

## [Unreleased]

Nothing yet — changes land here between milestones.

## [0.1.0] — 2026-11-27 (milestone M0)

Foundation release: workspace skeleton, service-control core, CLI, and a
dashboard-first desktop shell with twelve seed locales (English and Bahasa
Indonesia fully reviewed; ten more machine-drafted pending native review).

### Added

- Cargo workspace with nine crates: `core`, `services`, `cli`, `app`,
  `downloader`, `config`, `plugins`, `projects`, `aichat` (the last five as
  honest skeletons with `unimplemented!("tech_debt #n")` entry points).
- `core`: `Stack`/`Service`/`ServiceState`/`ServiceKind`/`PortSpec`/`Project`
  domain types; version-catalog manifest types with validation (https-only
  URLs, SHA-256 shape, duplicate-version detection); transactional stack-file
  save with timestamped backups; Fluent-based localization layer with key
  parity tests (twelve seed locales).
- `services`: `ServiceController` trait; `PlainProcessController` with
  detached spawn (own process group / detached console), pid-file tracking,
  graceful stop with bounded timeout, SIGKILL/`TerminateProcess` fallback,
  and TCP/UDP port-in-use checks; child-handle registry preventing zombie
  processes from faking "running" state.
- `cli`: `langowanserver` (+ `lsrv` alias) with `status`, `start <svc>`,
  `stop <svc> --timeout`, driven by a local `langowanserver.toml` stack file;
  argv-only process starts (no shell interpolation).
- `app`: Tauri v2 dashboard v0 — service cards with state/pid/ports and
  start/stop/restart, tray icon (localized Show/Quit), 12-locale switcher
(en + id reviewed, 10 machine-drafted; Arabic right-to-left)
  with persistence, visibly disabled Config/Install/Plugins tabs pointing at
  `docs/tech_debt.md`, static About page from `about/*.md`, demo mode for
  browser-side UI review.
- Docs: masterplan, architecture, design, decision log + five ADRs,
  library analysis, repository structure, plugin development (plan),
  build-from-source, execution guide, ai providers (plan), tech-debt ledger
  (17 entries), changelog, roadmap M0..M9, i18n guide.
- CI: fmt + clippy `-D warnings` + tests + build matrix on Windows/macOS
  (x64+arm64)/Linux; audit-trail, i18n and tech-debt-reference guards;
  `artifacts.yml` binary packages; `release.yml` draft releases with
  SHA256SUMS; gated `publish.yml`.
- Audit trail: `logs/index.md` + the M0 session log with real command
  output.

### Notes

- `crates/app` compiles in CI (all three OS); the M0 authoring sandbox had
  no webkit2gtk system libraries, so local verification covered syntax,
  API-signature review against docs.rs 2.12.7, and everything else.
- Name availability at release time: crates.io free for `langowanserver`
  and all workspace crate names; a same-named empty GitHub repository
  (`codinglombok/LangowanServer`, created 2026-11-27, no content) already
  existed — see the M0 session log for details.

[Unreleased]: https://github.com/codinglombok/LangowanServer/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/codinglombok/LangowanServer/releases/tag/v0.1.0
