# LangowanServer masterplan

## Vision

LangowanServer is a local development-stack control panel for desktop
systems: one window (and one CLI) that starts, stops, configures and versions
the services a web developer actually uses — web servers, databases, PHP
runtimes, quick apps — plus the tools around them. It is the spiritual
successor of XAMPP, WAMP and Laragon, rebuilt on three principles those tools
never had:

1. **Data-driven runtimes.** Nothing server-ish ships inside the app. A
   runtime is a TOML manifest (`manifests/*.toml`) listing official download
   URLs and SHA-256 checksums per platform; the app fetches and verifies at
   install time (ADR-0002). Supporting "MySQL 8.4 alongside MySQL 8.0" means
   editing data, not rebuilding the app.
2. **Declarative-first plugins.** Tools (HeidiSQL, VS Code, Git CLI, ...),
   project templates and quick apps are manifests, not code. Version 0.x
   never executes third-party code (ADR-0005).
3. **Honest milestones.** Every session is logged (`logs/`), every planned
   feature is visibly marked planned (disabled UI with tooltips to
   `docs/tech_debt.md`), and every claim in the docs maps to something CI
   verifies.

## Who it is for

- **Web/PHP developers with several projects** who need PHP 8.2 for one
  project and 8.4 for another, side by side, pinned per project.
- **Students and educators** who need a one-click local stack that behaves
  the same on Windows, macOS and Linux lab machines.
- **Developers switching OS** who don't want to relearn a different panel
  per platform (Laragon is Windows-only; XAMPP's UX predates modern
  expectations).

## Comparison with the classics

| Aspect | XAMPP | WAMP | Laragon | LangowanServer (target) |
| --- | --- | --- | --- | --- |
| Runtime delivery | bundled, fixed set | bundled | bundled | official distributions downloaded + SHA-256 verified (ADR-0002) |
| Side-by-side versions | limited | limited | some | first-class, per-project pinning |
| Adding a runtime | reinstall | reinstall | some | add/extend a TOML manifest |
| Plugin model | none | none | some | declarative manifests, no third-party code in 0.x (ADR-0005) |
| Config editing | raw files | dialogs | dialogs | transactional + validated edits with timestamped backups |
| Cross-platform | yes | no (Windows) | no (Windows) | Windows 10+, macOS 13+, Linux x64+aarch64 |
| i18n | partial | no | partial | Fluent from day one, 12 seed locales, zero hardcoded UI strings |
| AI assistant | no | no | no | optional, provider-agnostic, opt-in (M9) |
| Process honesty | n/a | n/a | n/a | unimplemented features error explicitly; audit trail in repo |
| License | GPL | freeware | MIT (app) | MIT OR Apache-2.0 |

## Product scope (target, not all shipped)

- **Web servers:** Apache, Nginx — start/stop/restart, configure.
- **Databases:** MySQL / MariaDB, PostgreSQL, MongoDB; SQLite as an embedded
  runtime (no service). Side-by-side versions, per-project pinning, version
  switcher.
- **PHP:** multiple versions side by side, realtime per-project switch,
  php.ini editor with validated edits and one-click extension toggles.
- **Quick apps:** phpMyAdmin, Adminer, MailPit, pgAdmin, Mongo Express.
- **Plugins:** enable/disable external tools (HeidiSQL, Notepad++, VS Code,
  Git CLI, GitHub Desktop, per-OS terminal with stack PATH injected);
  project templates (PHP native, WordPress, Laravel); built-in MD editor and
  PDF viewer.
- **Surfaces:** dashboard-first GUI, config panel, plugin gallery, install
  panel, about/donation pages, optional AI assistant panel (M9), system tray,
  CLI (`langowanserver` / `lsrv`).

## Non-goals

- **Not a production hosting tool.** Local development first; hardening for
  internet-facing use is out of scope.
- **Not a general package manager.** It orchestrates a curated set of
  development runtimes and tools, not arbitrary software.
- **No cloud dependency.** Everything works offline once runtimes are
  installed; no account, no telemetry, no phoning home.
- **No C++, no Electron.** 100% Rust core; GUI via Tauri v2's system webview
  (ADR-0001) — no Chromium bundling.
- **No silent third-party code execution.** Script plugins, if they ever
  arrive, require an explicit, reviewed permission model (ADR-0005).
- **No promises on experimental targets.** Windows-on-ARM is documented as
  experimental until it graduates (M8); nothing pretends otherwise.

## Where things live

- `docs/architecture.md` — how the pieces fit (crates, data flow, designs)
- `docs/roadmap.md` — M0..M9 with acceptance criteria
- `docs/tech_debt.md` — what is not implemented yet, with payoff plans
- `docs/decision.md` + `docs/adr/` — every decision and its reasoning
- `docs/execution-guide.md` — how this repo is driven, session by session
