//! Declarative plugin registry (ADR-0005).
//!
//! **Skeleton crate — planned for milestone M5.** The plugin system is
//! declarative-first: a plugin is a TOML manifest under `plugins/tools/` or
//! `plugins/templates/` — never code. v0.x never executes arbitrary
//! third-party code; script plugins arrive later behind an explicit,
//! user-approved permission model (see `docs/adr/ADR-0005.md` and
//! `docs/plugin-development.md`).
//!
//! It exists in the M0 workspace so module boundaries are real and CI
//! compiles it everywhere; it ships no behavior yet. Every planned entry
//! point returns an explicit `unimplemented!` marker tied to a ledger entry
//! in `docs/tech_debt.md`.

use std::path::Path;

/// Load and validate a plugin manifest from `path`, returning its parsed
/// form. Manifest schema (tool or template, optional download URL + SHA-256,
/// launch args, per-OS availability, i18n keys) is specified in
/// `docs/plugin-development.md` — that document describes the PLAN, not a
/// shipped feature.
///
/// `unimplemented!("tech_debt #12")` — milestone M5 work.
pub fn load_manifest(_path: &Path) -> String {
    unimplemented!("tech_debt #12")
}

/// Launch a plugin *tool* (external executable already installed on the
/// user's machine, e.g. HeidiSQL or VS Code) with the stack PATH injected,
/// Laragon-style. Launch-only: no code from the plugin is ever executed.
///
/// `unimplemented!("tech_debt #12")` — milestone M5 work.
pub fn launch_tool(_manifest_id: &str, _project_dir: &Path) {
    unimplemented!("tech_debt #12")
}
