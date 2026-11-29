//! Project templates and scaffolding (PHP native, WordPress, Laravel).
//!
//! **Skeleton crate — planned for milestone M5.** Templates are declarative
//! manifests under `plugins/templates/` (ADR-0005) — file trees, not code —
//! with optional remote archives fetched through the downloader's
//! checksum-verified pipeline.
//!
//! It exists in the M0 workspace so module boundaries are real and CI
//! compiles it everywhere; it ships no behavior yet. Every planned entry
//! point returns an explicit `unimplemented!` marker tied to a ledger entry
//! in `docs/tech_debt.md`.

use std::path::Path;

/// Scaffold a new project from template `template_id` into `target_dir`,
/// returning the list of created files. Template ids come from
/// `plugins/templates/*.toml` (`php-native`, `wordpress`, `laravel`, ...).
///
/// `unimplemented!("tech_debt #13")` — milestone M5 work; see
/// `docs/tech_debt.md` entry #13.
pub fn scaffold(_template_id: &str, _target_dir: &Path) -> Vec<String> {
    unimplemented!("tech_debt #13")
}
