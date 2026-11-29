# LangowanServer

**A local development-stack control panel — data-driven and plugin-based.**
The spiritual successor of XAMPP / WAMP / Laragon: Apache, Nginx, MySQL,
MariaDB, PostgreSQL, MongoDB, PHP and quick apps, controlled from one
dashboard or one CLI — with side-by-side versions, per-project pinning and a
declarative plugin system. 100% Rust, no Electron, no bundled server
binaries.

> **Status: milestone M0 (foundation).** The workspace, the service-control
> core, the CLI and the dashboard shell are real and tested. Installing
> real runtimes through the GUI is planned for M2 — see the
> [roadmap](docs/roadmap.md) before relying on anything, and the
> [tech-debt ledger](docs/tech_debt.md) for everything not implemented yet.
> Unimplemented features fail loudly, never fake success.

| Badges | |
| --- | --- |
| CI | [![CI](https://github.com/codinglombok/LangowanServer/actions/workflows/ci.yml/badge.svg)](https://github.com/codinglombok/LangowanServer/actions/workflows/ci.yml) |
| License | [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE) |
| Rust | [![rust](https://img.shields.io/badge/rust-stable%20%E2%89%A51.77-dea584.svg)](docs/build-from-source.md) |
| Crates | [![crates.io](https://img.shields.io/crates/v/langowanserver-core.svg)](https://crates.io/crates/langowanserver-core) |

*Canonical repository home: https://github.com/codinglombok/LangowanServer — source, releases, issue tracker and
Discussions all live there.*

## What works in M0

- **CLI** — `langowanserver` (alias `lsrv`): `status`, `start <svc>`,
  `stop <svc>` driven by a local `langowanserver.toml` stack file. Plain
  detached processes, graceful stop with timeout, force-kill fallback,
  port-in-use checks, honest pid-file semantics (`crashed` is reported as
  `crashed`).
- **Desktop dashboard v0** — service status cards with start/stop/restart,
  system tray, 12-locale switcher end-to-end (en + id reviewed; es, fr, de,
pt-BR, zh-CN, ru, ja, ko, ar, hi machine-drafted pending review),
  static About page. Config / Install / Plugins tabs are **visibly
  disabled** with tooltips pointing at the tech-debt ledger — planned work,
  not dead ends.
- **Foundations** — typed domain model, transactional stack-file edits with
  timestamped backups, Fluent i18n with zero hardcoded UI strings (CI
  enforced), append-only development audit trail in `logs/`.

## Quickstart (CLI)

```bash
# build (see docs/build-from-source.md for per-OS prerequisites)
cargo build --release -p langowanserver-cli

# copy the safe example stack (starts a harmless `sleep` process)
cp examples/dev-stack.toml langowanserver.toml

./target/release/langowanserver status
./target/release/langowanserver start demo-sleeper
./target/release/langowanserver status
./target/release/langowanserver stop demo-sleeper
```

`process.start` is an argument vector — LangowanServer never runs it
through a shell. Example for Windows: `examples/dev-stack.windows.toml`.

Desktop shell: `cargo build --release --workspace` and run
`langowanserver-app` (Linux needs the webkit2gtk-4.1 dev packages listed in
[build-from-source](docs/build-from-source.md)).

## Screenshots

Real dashboard screenshots (demo mode in a browser; the Tauri shell renders
the same UI with live data). Locale switcher, disabled planned tabs, honest
state pills and per-state buttons all visible:

<p>
  <img src="docs/img/dashboard-en.png" alt="Dashboard in English" width="420">
  <img src="docs/img/dashboard-id.png" alt="Dashboard in Bahasa Indonesia" width="420">
</p>
<p>
  <img src="docs/img/dashboard-de.png" alt="Dashboard in German" width="420">
  <img src="docs/img/dashboard-ja.png" alt="Dashboard in Japanese" width="420">
</p>
<p>
  <img src="docs/img/dashboard-ko.png" alt="Dashboard in Korean" width="420">
  <img src="docs/img/dashboard-zh-CN.png" alt="Dashboard in Simplified Chinese" width="420">
</p>
<p>
  <img src="docs/img/dashboard-ar.png" alt="Dashboard in Arabic, right-to-left" width="420">
  <img src="docs/img/dashboard-fr.png" alt="Dashboard in French" width="420">
</p>

English, Bahasa Indonesia, German, Japanese, Korean, 简体中文, العربية
(right-to-left) and Français — eight of the twelve seed locales shown; en and
id are fully reviewed, the other ten are machine-drafted pending native
review (`docs/i18n.md`, `docs/tech_debt.md` #9).


## How it stays honest

- Every development session is logged (append-only) under `logs/`, with
  real command output and a reality report — CI fails a milestone commit
  without its log row.
- Unimplemented entry points literally say so:
  `unimplemented!("tech_debt #10")`, cross-referenced by CI with
  [docs/tech_debt.md](docs/tech_debt.md).
- The dashboard shows planned features as disabled controls with tooltips
  naming the tech-debt file. No fake buttons.

## Documentation

| Doc | Contents |
| --- | --- |
| [docs/masterplan.md](docs/masterplan.md) | vision, users, comparison vs XAMPP/WAMP/Laragon, non-goals |
| [docs/architecture.md](docs/architecture.md) | crates, data flow, service-control & plugin design |
| [docs/design.md](docs/design.md) | dashboard/panels UX, wireframes-as-text |
| [docs/roadmap.md](docs/roadmap.md) | M0..M9 with acceptance criteria |
| [docs/decision.md](docs/decision.md) + [docs/adr/](docs/adr) | every decision and its reasoning |
| [docs/tech_debt.md](docs/tech_debt.md) | the honest ledger: impact, payoff plan, owner milestone |
| [docs/plugin-development.md](docs/plugin-development.md) | plugin manifest spec (plan for M5) |
| [docs/build-from-source.md](docs/build-from-source.md) | per-OS compile guide + "build on GitHub instead" |
| [docs/execution-guide.md](docs/execution-guide.md) | how the repo is driven; audit-trail rules |
| [docs/i18n.md](docs/i18n.md) | translator guide |
| [docs/ai-providers.md](docs/ai-providers.md) | optional AI panel setup (plan for M9) |
| [docs/changelog.md](docs/changelog.md) | Keep a Changelog + SemVer |

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md). In short: milestone scope is
frozen, honesty rules apply, i18n keys must be added to every locale file,
and plugin PRs are manifest diffs reviewed like security patches. The
community follows the [Contributor Covenant](CODE_OF_CONDUCT.md).

## License

Dual-licensed under your choice of [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE) — see [LICENSE](LICENSE). Downloaded runtimes
keep their own licenses; LangowanServer fetches them from official sources
and verifies SHA-256 checksums ([ADR-0002](docs/adr/ADR-0002-download-runtimes-not-vendored.md)).
