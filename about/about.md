# About LangowanServer

LangowanServer is a free, open-source, local development-stack control panel
for desktop systems — in the spirit of XAMPP, WAMP and Laragon, but rebuilt
around three principles the classic tools never had:

1. **Data-driven runtimes.** Apache, Nginx, MySQL, MariaDB, PostgreSQL,
   MongoDB and PHP are never shipped inside the application. LangowanServer
   downloads official distributions at runtime into a user data directory and
   verifies every download against a SHA-256 checksum. Adding "MySQL 8.4" is
   adding a TOML manifest, not rebuilding the app.
2. **Declarative-first plugins.** Tools (HeidiSQL, VS Code, Git CLI, ...),
   project templates and quick apps are TOML manifests. Version 0.x never
   executes third-party code; nothing is downloaded or run without a
   checksum, and script plugins (later, opt-in) will ask permission
   explicitly.
3. **Honest milestones.** Every shipped feature is verified; every planned
   feature is visibly marked as planned — in the UI (disabled controls with
   tooltips), in the roadmap, and in an append-only audit log of every
   development session (`logs/`).

## What "Langowan" means

The name comes from *Langowan* — a place name from North Sulawesi, Indonesia,
the home region of the project's initiator. It is a proper noun, used here as
a brand; it is not an acronym.

## Who it is for

- PHP/web developers who maintain several local projects with different
  runtime version requirements.
- Students and teachers who need a reproducible local stack without admin
  ceremony where possible.
- Developers on Windows, macOS and Linux who want the same panel everywhere.

## Where to learn more

Everything lives in the repository documentation, which is generated with the
code and kept in sync by CI:

- `docs/masterplan.md` — vision, users, comparison with XAMPP/WAMP/Laragon
- `docs/architecture.md` — crates, data flow, service and plugin design
- `docs/roadmap.md` — milestone plan M0..M9 with acceptance criteria
- `docs/tech_debt.md` — the honest ledger of what is not implemented yet
- `logs/index.md` — one row per development session, append-only

## Status

This is milestone 0 (M0) software: the workspace, service-control core, CLI,
and a dashboard shell with English and Indonesian localization are real and
tested. Installing real runtimes through the GUI is a later milestone — see
`docs/roadmap.md` before relying on anything.
