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

### Dependency maintenance

#### Changed

- Updated the Rust workspace dependencies, including Reqwest, TOML, ZIP,
  SHA-2, and Tauri; the minimum supported Rust version is now 1.92.

### Milestone M2 — real service control per OS (2026-11-29, session 5)

#### Added

- `crates/services/src/native/` (was a `tech_debt #1` spike): real per-OS
  service control behind the existing `ServiceController` trait —
  **Windows SCM** services named `langowanserver-<id>` driven through
  `sc.exe` with per-action UAC elevation (PowerShell
  `Start-Process -Verb RunAs`; exit 1223 reported as "prompt declined"),
  state parsed from `sc query` (RUNNING/STOPPED/START_PENDING/STOP_PENDING/
  PAUSED→unknown, exit 1060 = not installed) and the pid from `sc queryex`
  for the last-resort `taskkill /PID <pid> /T` tree kill; **macOS launchd
  user agents** (plists in `~/Library/LaunchAgents`, reverse-DNS label
  `io.github.codinglombok.langowanserver.<id>`,
  bootstrap/bootout/kickstart/kill); **Linux systemd user units**
  (`~/.config/systemd/user/`, daemon-reload/enable, cgroup-wide SIGTERM →
  configurable wait → SIGKILL) with an **automatic plain-process fallback**
  when no usable systemd user session exists (containers, WSL1; escape hatch
  `LANGOWANSERVER_FORCE_PLAIN=1`).
- `services::portprobe` (closes the core of tech_debt #4): port conflict
  detection reporting the **owning pid + process name** (Linux parses
  `/proc/net/{tcp,tcp6,udp,udp6}` and maps inodes through `/proc/<pid>/fd` —
  no external tool, IPv6 included; macOS `lsof`; Windows `netstat -ano`),
  explicit `permission-denied` for privileged ports and `find_free_port`
  ("suggest next free port") used by `status`.
- Service-action **event log** (scope 6): in-app ring buffer (500) mirrored
  to append-only JSONL `<run_dir>/service-events.jsonl` (single `.old`
  rotation at 256 KiB); dashboard activity panel via the new `service_events`
  command, CLI view via `langowanserver logs --events [--lines N]
  [--service <id>]`.
- Stack schema (backward-compatible): services gain `management = "native"`
  (default `plain`) and `runtime = <manifest id>`; PostgreSQL/MongoDB
  services are refused by the native controller with a typed
  `RuntimeDeferred` error (tech_debt #21, M5) and their dashboard cards
  render disabled with a ledger tooltip.
- CLI: `service install <svc>` / `service uninstall <svc>`; `status` marks
  native services (`[native]` / `[native → plain-fallback: <reason>]`) and
  renders rich port lines (`8080/tcp=in-use by pid 4711 (nginx) → suggest
  8081`).
- Docs: [ADR-0006](adr/ADR-0006-service-control-per-os.md) (SCM/UAC/launchd/
  systemd approach + why system-level daemons are out of scope for v0.x),
  [docs/service-control.md](service-control.md) (per-OS behavior, state
  mapping, stack examples and the manual Windows/macOS test checklists for
  what CI cannot exercise), decisions D-019..D-021.

#### Changed

- Graceful stop on Windows now ends with `taskkill /PID <pid> /T [/F]` (tree
  kill) as the last resort instead of a bare `TerminateProcess`.
- Dashboard: cards know `can_control`/`control_hint`/`management_native`;
  PostgreSQL/MongoDB cards disabled with the tech_debt #21 pointer; every
  start/stop from the GUI records into the shared event ring.
- i18n: five new keys (`events-title`, `events-empty`, `card-deferred-hint`,
  `msg-runtime-deferred`, `msg-not-installed`) added to all twelve locales
  (en + id reviewed; ten machine-drafted per tech_debt #9).

#### Closed

- tech_debt #1 (native service controllers) and #4 (port probing) — closed
  in M2 with 140 workspace tests (94 → 140); #21 and #22 opened for the
  deferred PostgreSQL/MongoDB control and GUI install/remove buttons; #2,
  #3, #18, #20 carry updated owner notes (their M2 prompts did not include
  them).

### Milestone M1 — runtime downloader + stack presets (2026-11-29, session 4)

#### Added

- `crates/downloader` (was a `tech_debt #10` skeleton): async resumable
  fetch (HTTP `Range` continuation with graceful restart when the server
  lacks range support, hard size cap), streaming + on-disk SHA-256
  verification strictly before extraction, zip/tar.gz/tar.xz extraction with
  zip-slip path-traversal protection (absolute paths, `..`, drive-letter
  prefixes and backslash names rejected; symlinks/hardlinks rejected),
  atomic install into a deterministic temp workspace + rename,
  `provenance.json` per install, mirror failover on network errors only
  (a checksum mismatch is a hard failure), progress events for GUI and CLI,
  and a manifest registry that fails unknown runtimes with the list of
  supported ids — no silent fallbacks.
- Runtime manifests `manifests/*.toml` for Apache HTTPD 2.4.71, Nginx 1.30.8,
  MySQL 8.4.9, MariaDB 11.8.10, PostgreSQL 18.7, MongoDB 9.0.8, PHP 8.5.13
  (NTS/TS × x64/x86 Windows variants + Linux source), SQLite 3.54.1
  (`cli-tools` + `embedded`, no service). Exact versions, SHA-256 checksums
  with official provenance cited per package; MongoDB/PostgreSQL pinned from
  official sources only.
- Stack presets `stacks/*.toml`: LAMP, LEMP, PHP + SQLite, PHP + PostgreSQL,
  MEAN-ish (Nginx + MongoDB + PHP mongodb extension) — data recipes with a
  validating loader (`core::preset`).
- CLI: `langowanserver logs <svc> [--follow] [--lines N]` (rotation-aware
  log tail over the new per-service log files), `install <runtime>
  --version <V> [--variant NAME] [--manifests DIR] [--install-root DIR]`
  with progress output, and `presets` listing.
- `services::logtail` — blocking, follow + rotate-aware log-tail iterator
  (inode + size-shrink rotation detection) with `read_recent`.
- Malicious/benign test archives committed under `testdata/`
  (`zip-slip-evil.zip`, `tarslip-evil.tar.gz`, `tarbz2-sample.tar.bz2`,
  `zip-ok.zip`) powering the checksum / zip-slip / resume test matrix.
- Docs: downloader data-flow in `docs/architecture.md`, manifest contract in
  `manifests/README.md`, tech-debt #18/#19/#20, decisions D-014..D-018.

#### Changed

- Service start now redirects a child's stdout/stderr into
  `<run_dir>/<svc>.log` (append mode) instead of /dev/null — decision D-017.
- Catalog schema (backward-compatible): `PlatformPackage` gains optional
  `variant`, `mirrors` and `package_kind` (`source` packages may omit
  `binaries`); `TargetOs` gains `windows-x86` as a download-target only
  (decision D-016); loopback http URLs are a documented validation exception
  for local test servers.

#### Closed

- tech_debt #10 (downloader) — closed in M1 with 23 tests; #18, #19, #20
  opened for what M1 deliberately did not do (tar-bz2 + streaming xz,
  per-target manifest gaps + source builds + PHP extensions, GUI install
  tab wiring).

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
