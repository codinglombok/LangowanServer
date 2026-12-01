# Roadmap — M0..M9

One milestone per development session (see `docs/execution-guide.md` for the
session and audit-trail rules). Every milestone has acceptance criteria; a
milestone is "shipped" only when CI is green on all three OS, its audit log
exists under `logs/`, and the criteria are demonstrably met. Milestones M1+
below describe the **plan**, not shipped features — the shipped state is
always what M0's section says plus whatever later milestone sections have
been marked shipped with a session-log link.

## M0 — Foundation (shipped 2026-11-27)

Scope delivered: workspace skeleton (9 crates) compiling on all 3 OS in CI;
`crates/core` domain types with unit tests; `crates/services` with the
`ServiceController` trait and plain-process implementations for Windows and
Unix (graceful stop with timeout, force-kill fallback, port-in-use checks);
`crates/cli` with `status`, `start <svc>`, `stop <svc>` driven by a local
TOML stack file (`langowanserver` + `lsrv` binaries); desktop shell
`crates/app` = dashboard v0 (status cards with start/stop/restart, tray icon,
en + id locale switcher end-to-end, visibly disabled Config/Install/Plugins
tabs pointing at this repo's tech-debt ledger, static About page from
`about/*.md`); all documents in `docs/`; `.github/` CI + templates; the
append-only audit trail.

Acceptance criteria (all verified — see `logs/` M0 session log):

- [x] `cargo test --workspace` green (47 tests: core 34, services 10, cli 3)
- [x] `cargo clippy --workspace --all-targets -- -D warnings` clean
- [x] `cargo fmt --all -- --check` clean
- [x] Cross-target `cargo check` of core/services/cli passes for
      `x86_64-pc-windows-msvc` and `aarch64-apple-darwin`
- [x] CLI smoke: status → start → running(pid) → stop → stopped on Linux
- [x] Fluent bundles for en/id verified by unit tests (key parity, no
      placeholders in static keys)
- [x] CI workflows present for windows/macos/linux incl. audit-trail,
      i18n and tech-debt-reference guards
- Note: `crates/app` compiles in CI, not in the M0 authoring sandbox (no
  webkit2gtk system libs there); every Tauri API used was verified against
  docs.rs 2.12.7 signatures.

## M1 — Runtime downloader + stack presets (shipped 2026-11-29)

Scope delivered (prompt pack `M1-v1`, which re-ordered the plan below —
see the note under the next section): `crates/downloader` implemented
(async resumable fetch with size cap and mirror failover, SHA-256 verify
before extract, zip-slip-safe zip/tar.gz/tar.xz extraction with the crafted
malicious archives committed under `testdata/`, atomic install with
provenance records, progress events for GUI and CLI); eight runtime
manifests (apache, nginx, mysql, mariadb, postgresql, mongodb, php with
thread-safety + arch variants, sqlite embedded + cli-tools) with pinned
versions and official-source SHA-256 checksums; five stack presets
(LAMP, LEMP, PHP + SQLite, PHP + PostgreSQL, MEAN-ish) in `stacks/*.toml`
with a validating loader in `core::preset`; a rotation-aware log-tail API
plus per-service log files and the `langowanserver logs <svc>` CLI command
(and `install` / `presets` commands); honest errors for unsupported
runtimes, unknown versions/variants/targets, unsupported archive kinds and
already-installed runtimes.

Acceptance criteria (all verified — see `logs/` M1 session log):

- [x] `cargo test --workspace` green (89 tests: core 43, services 18,
      downloader lib 8 + integration 15, cli 3 + M1 integration 5 … exact
      counts in the session log)
- [x] checksum verify: valid installs, corrupted content rejected before
      extraction, truncated files rejected — nothing half-installed
- [x] zip-slip rejection with `testdata/zip-slip-evil.zip` and
      `testdata/tarslip-evil.tar.gz` (traversal, absolute path, symlink)
- [x] resume-after-interrupt: the client provably sends
      `Range: bytes=<part-len>` and completes the install
- [x] all eight manifests + five presets validate in-repo (registry +
      preset loader, covered by `real_manifests_and_presets_validate`)
- [x] CLI end-to-end install against a local server lands
      `<root>/<runtime>/<version>/` with `provenance.json`; second install
      refuses (already installed); unknown runtime lists supported ones
- Note: the milestone pack was executed in a sandbox without webkit2gtk
  (as in M0): `crates/app` compiles in CI only; the GUI install tab stays
  disabled (tech_debt #20).

## M1 — Config editing + manifest format v1 (planned — scope moved)

> Note (2026-11-29): the M1 prompt pack (`M1-v1`) delivered the *downloader*
> scope above (originally planned as M2) plus manifests and presets. The
> config-editor scope listed here was **not** part of the executed M1 and
> moves to the next milestone (tech_debt #11, owner M2); the manifest-format
> part of this section shipped with M1 above. The shipped state is
> authoritative.

- `crates/config`: transactional editors for `httpd.conf`, `nginx.conf`,
  `php.ini`, `my.cnf` (temp file + rename + timestamped backup; validated
  INI edits). Closes tech_debt #11.
- Manifest format v1 in `manifests/`: apache, nginx, mysql, mariadb,
  postgresql, mongodb, php, sqlite with real upstream URLs and SHA-256
  checksums, validated in CI against `langowanserver-core::catalog`.
  *(shipped 2026-11-29 with the downloader milestone — see above)*
- CLI: `restart` subcommand, `--json` output flag for status. Closes
  tech_debt #2.
- Spike: Windows SCM / launchd / systemd detection (read-only) behind
  `ServiceController` (tech_debt #1 spike).

Acceptance: all eight manifests validate in CI; a config edit test proves
backup + rollback; CLI restart integration-tested with a sleep service.

## M2 — Real service control per OS (shipped 2026-11-29)

> Note (2026-11-29): the M2 prompt pack (`M2-v1`, "real service control per
> OS") re-ordered the plan again. The downloader part of the old M2 section
> had already shipped with M1; what M2 actually delivered is the service
> control below. The GUI install panel (tech_debt #20) and PID-reuse
> protection (tech_debt #3) were **not** part of the pack and stay open
> (owner M3); the deferred tar.bz2/streaming-xz work is tech_debt #18. The
> shipped state is authoritative.

Scope delivered (prompt pack `M2-v1`): `crates/services/src/native/` behind
the existing `ServiceController` trait plus a new `NativeServiceLifecycle`
(`install`/`uninstall`/`is_installed`) — Windows SCM services
(`langowanserver-<id>`) installed/removed via `sc.exe` with per-action UAC
elevation, state mapped from `sc query`, last-resort `taskkill /PID <pid> /T`
tree kill; macOS launchd user agents under `~/Library/LaunchAgents` (user
services only, system daemons documented out of scope in ADR-0006); Linux
systemd user units with automatic plain-process fallback when systemd is
absent (containers, WSL1; `LANGOWANSERVER_FORCE_PLAIN=1` escape hatch);
port-conflict detection reporting the owning pid + process name with a
"next free port" suggestion (Linux `/proc/net` parsing incl. IPv6, macOS
`lsof`, Windows `netstat -ano`); graceful stop SIGTERM → configurable wait →
SIGKILL per backend; every service action appended to an in-app ring buffer
mirrored to `<run_dir>/service-events.jsonl`, shown in the dashboard activity
panel and `langowanserver logs --events`; PostgreSQL/MongoDB control
explicitly deferred to M5 (tech_debt #21) with disabled dashboard cards.

Acceptance criteria (see `logs/` M2 session log):

- [x] `cargo test --workspace` green (140 tests, was 94 — new: native
      parsers/builders per OS, port-probe fixtures + live self-detection,
      event ring/rotation, M2 CLI integration: fallback lifecycle, event
      log, runtime deferral, port-owner reporting)
- [x] `cargo clippy --workspace --all-targets -- -D warnings` clean (app
      excluded in the sandbox — no webkit2gtk; compiles in CI, same as
      M0/M1)
- [x] cross-target `cargo check` of core/services passes for
      `x86_64-pc-windows-msvc` and `aarch64-apple-darwin` (the Windows-only
      SCM ops caught and fixed two type errors this way); cli/downloader
      cross-check deferred to CI (rustls→ring needs MSVC/Apple C toolchains
      — same limitation as M1, documented)
- [x] CI guards green locally: fmt, audit-trail, i18n (five new keys in all
      twelve locales), tech-debt references
- [x] Linux live behavior proven in CI-style runs: native fallback
      lifecycle end-to-end through the real binary, event log contents,
      port owner = own pid, privileged port reported `permission-denied`
- [x] Windows/macOS native paths: unit-tested builders/parsers + manual
      test checklists published in `docs/service-control.md` (honesty
      clause of the prompt)

## M3 — Real web stack control + tray + GUI tests (planned)

- Apache/Nginx/PHP services start/stop/restart from downloaded distributions;
  per-project PHP version switch (CLI + dashboard).
- Tray: locale-reactive labels, per-service quick actions (tech_debt #5).
- Stale-pid UX + per-service event log (tech_debt #17).
- GUI end-to-end smoke tests in CI via tauri-driver (tech_debt #6).

Acceptance: on all 3 OS, an Apache + PHP stack starts and serves a phpinfo
page in a CI job; locale switch updates tray immediately; WebDriver test
green.

## M4 — Databases (planned)

- MySQL/MariaDB/PostgreSQL/MongoDB lifecycle: data dir bootstrap, port
  management, first-run credentials handling (local dev defaults, no
  insecure-but-quiet defaults).
- SQLite embedded runtime (no service) with per-project pinning.

Acceptance: each database engine starts on CI runners, accepts a connection,
and survives restart with persisted data.

## M5 — Plugins + projects (planned)

- `crates/plugins` real: manifest registry, enable/disable state,
  launch-only launcher with stack PATH injection (tech_debt #12). Bundled
  declarative tools: HeidiSQL, Notepad++, VS Code, Git CLI, GitHub Desktop,
  per-OS terminal.
- `crates/projects` real: php-native, WordPress, Laravel templates
  (tech_debt #13); built-in MD editor + PDF viewer plugins.
- Plugin gallery tab enabled with installed/bundled tools.

Acceptance: a declarative tool manifest installs nothing and still launches
the external editor with the project folder; WordPress template creates a
running local site against the M4 stack.

## M6 — Config panel + quick apps (planned)

- Config panel UI enabled: php.ini editor with validated edits and one-click
  extension toggles (M1 crate + UI), stack-file editor (tech_debt #15).
- Quick apps as manifests: phpMyAdmin, Adminer, MailPit, pgAdmin, Mongo
  Express.
- Per-project version pinning UI.

Acceptance: a php.ini change through the UI is validated, applied
transactionally, and reflected by a restarted PHP runtime; each quick app
reachable from the dashboard.

## M7 — Packaging + updates (planned)

- Installer bundles per OS: NSIS/MSI, DMG, deb/rpm/AppImage, portable
  tar.gz; code signing where keys are available (tech_debt #7).
- Auto-update feed + verifier (tech_debt #16).
- `release.yml` hardened: full matrix → draft Release + SHA256SUMS.

Acceptance: a tagged build produces installable artifacts for all promised
targets; update feed test path upgrades a previous version in place.

## M8 — i18n completion + secondary platforms (planned)

- Native-speaker review of the ten machine-drafted locales (tech_debt #9);
  right-to-left polish beyond the M0 Arabic support (layout already RTL).
- macOS universal builds + Linux aarch64 in CI and packaging (tech_debt #8);
  Windows-on-ARM stays experimental (documented, no promise).

Acceptance: all 12 seed locales pass key-parity CI and visual smoke; Linux
aarch64 artifact produced by CI.

## M9 — Optional AI assistant (planned)

- `crates/aichat` real (tech_debt #14): provider-agnostic config
  (`docs/ai-providers.md`), chat panel, suggestions → manifest draft → user
  review. Opt-in only, off by default, no telemetry.

Acceptance: with no provider configured the panel is hidden; with a
configured local provider (e.g. an OpenAI-compatible endpoint) a manifest
draft can be generated, reviewed and saved — never auto-applied.
