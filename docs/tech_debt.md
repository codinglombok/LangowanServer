# Tech debt ledger

This is the project's honesty ledger. Every feature that is planned but not
implemented — and every shortcut that will bite later — gets a numbered entry
here with an impact statement, a payoff plan and an owner milestone. Code
that defers work points at an entry with `unimplemented!("tech_debt #n")`
(verified in CI by `.github/scripts/check_tech_debt_refs.sh`), and UI that
defers work renders as visibly disabled with a tooltip pointing to this file.

Rules:

1. Entries are append-only by number; an entry changes only its text
   (status, payoff plan), never its number or meaning.
2. An entry is closed when the code, tests and docs land together in the
   owning milestone — with the session log proving it.
3. "Owner milestone" is the milestone expected to close it; the roadmap links
   here.

| # | Title | Impact | Payoff plan | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| 1 | Native service controllers (Windows SCM, launchd, systemd) | Services installed as real system services cannot be detected or driven in M0; plain-process control only | Implement `ServiceController` per platform behind the existing trait: SCM query/start/stop via the `windows` crate, `launchctl` and `systemctl` integrations; keep plain-process as fallback | M1 (spike) – M2 | open |
| 2 | CLI `restart` subcommand | The desktop dashboard can restart services; the CLI cannot yet — asymmetric UX | Add `langowanserver restart <svc> [--timeout S]` calling the same trait method; add integration test | M1 | open |
| 3 | PID-reuse detection | A stale pid file whose pid was recycled by another process makes a dead service look running (or start/stop the wrong process) | Record process start time alongside the pid (Unix: `/proc/<pid>/stat` field 22; Windows: `GetProcessTimes`) and compare before acting | M2 | open |
| 4 | Port probing limits | `port_in_use` binds loopback only: IPv6-only listeners, interface-specific binds and privileged-port `PermissionDenied` cases are mis-detected as "free" | Probe via connect-style checks per address family; treat permission failures explicitly in status output | M2 | open |
| 5 | Tray is not locale-reactive | Tray labels are frozen at startup; switching language in the UI leaves tray menu in the old language until restart | Rebuild tray menu on locale switch (needs `TrayIcon::set_menu`); add tray service actions while there | M3 | open |
| 6 | No GUI end-to-end tests in CI | Dashboard regressions (rendering, locale switch, button wiring) are only caught manually | Add `tauri-driver`/WebDriver smoke tests: launch window, switch locale, click demo-safe actions on a temp stack | M3 | open |
| 7 | Installers, code signing and auto-update packaging | M0 ships raw binaries only; users on Windows/macOS expect signed installers and updates | NSIS/MSI + DMG + deb/rpm/AppImage + portable tar.gz via Tauri bundler; signing certificates; update feed (tech_debt #16 rides along) | M7 | open |
| 8 | macOS universal + Linux aarch64 CI matrix | Product promises macOS universal and Linux aarch64; M0 CI covers macOS arm64/x64 natively but no Linux aarch64 build or cross jobs | Add `aarch64-unknown-linux-gnu` cross job (cross-rs or cargo-zigbuild) and lipo-based universal mac packaging | M8 | open |
| 9 | Ten machine-drafted locales pending native review | The ten non-en/id seed locales (es, fr, de, pt-BR, zh-CN, ru, ja, ko, ar, hi) ship as machine-drafted FTL files — key-complete and CI-verified, but no native speaker has reviewed wording/terminology yet | Review each side-by-side with en.ftl per `docs/i18n.md` ("Reviewing the machine-drafted locales"), fix wording, record review in the session log; Arabic RTL layout already verified visually | M8 | open |
| 10 | Downloader not implemented | No runtime can be fetched/verified/extracted — the data-driven install story cannot start | `crates/downloader` entry points are `unimplemented!("tech_debt #10")`; implement fetch (redirect-safe, size cap), SHA-256 verify before extract, extraction per `ArchiveKind`, provenance record | M2 | open |
| 11 | Config editors not implemented | httpd.conf/nginx.conf/php.ini/my.cnf cannot be edited safely yet | `crates/config` entry points are `unimplemented!("tech_debt #11")`; implement transactional edit (temp+rename+backup, proven in `Stack::save`), INI parser with validation, section-aware writers | M1 | open |
| 12 | Plugin registry not implemented | No manifest loading, enable/disable state or launcher | `crates/plugins` entry points are `unimplemented!("tech_debt #12")`; implement manifest schema (see `docs/plugin-development.md` — a plan, not shipped), state store, launch-only launcher with PATH injection | M5 | open |
| 13 | Project scaffolding not implemented | No template-based project creation | `crates/projects` entry points are `unimplemented!("tech_debt #13")`; implement declarative template manifests (file trees + optional checksum-verified archives) | M5 | open |
| 14 | AI assistant not implemented | No provider-agnostic chat backend | `crates/aichat` entry points are `unimplemented!("tech_debt #14")`; provider config (base URL, model, key), chat UI panel, suggestions→manifest-draft flow, explicit opt-in | M9 | open |
| 15 | No stack-file editor in the GUI | Users edit `langowanserver.toml` by hand; the dashboard only reads it | Config panel (M6) gains a validated stack-file editor using the same transactional-save helper | M6 | open |
| 16 | No auto-update feed for the app itself | Updates are manual; there is no signed update channel yet | Ship update manifest + verifier alongside release packaging (M7) | M7 | open |
| 17 | Stale-pid-file UX on crashed services | After a crash, the dashboard shows `crashed`; pressing Stop reports "not running" (correct but blunt); nothing records *when/why* it exited | Auto-clean stale pid files on status, add a per-service event log (append-only JSONL in run dir) with last exit reason | M3 | open |
