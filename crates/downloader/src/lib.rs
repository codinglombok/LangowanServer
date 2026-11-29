//! Fetch, checksum-verify and extract runtime distributions (ADR-0002).
//!
//! **Skeleton crate — planned for milestone M2.** It exists in the M0
//! workspace so the module boundaries are real and CI compiles it on every
//! platform; it deliberately ships no behavior yet. Every planned entry point
//! returns an explicit `unimplemented!` marker tied to a ledger entry in
//! `docs/tech_debt.md` instead of pretending to work.
//!
//! Planned contract (M2): download `PlatformPackage.url` (from
//! `langowanserver-core`'s [`langowanserver_core::catalog`] manifests) to a
//! temp file, verify the SHA-256 checksum **before** extraction, extract into
//! the data dir, and record provenance. Blocking I/O runs via
//! `spawn_blocking` at the app layer.

use std::path::Path;

/// Download `url`, verify it against `sha256` (64 hex chars), then extract
/// into `dest_dir`. Returns the path of the verified archive on disk.
///
/// `unimplemented!("tech_debt #10")` — this is milestone M2 work; see
/// `docs/tech_debt.md` entry #10 and `docs/adr/ADR-0002.md`.
pub fn download_and_verify(_url: &str, _sha256: &str, _dest_dir: &Path) -> String {
    unimplemented!("tech_debt #10")
}

/// Extract a previously downloaded archive (tar.gz/tar.xz/tar.bz2/zip) into
/// `dest_dir`, stripping `strip_components` leading path components.
///
/// `unimplemented!("tech_debt #10")` — milestone M2 work.
pub fn extract_archive(_archive: &Path, _dest_dir: &Path, _strip_components: u32) {
    unimplemented!("tech_debt #10")
}
