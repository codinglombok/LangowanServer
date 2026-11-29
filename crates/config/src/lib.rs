//! Safe parse/edit of server configuration files.
//!
//! **Skeleton crate — planned for milestone M1.** It will implement
//! transactional edits (temp file + rename + timestamped backup — the rule
//! already proven in `langowanserver-core`'s `Stack::save`) for:
//!
//! * `httpd.conf` (Apache), `nginx.conf`
//! * `php.ini` — including validated edits and one-click extension toggles
//! * `my.cnf`, PostgreSQL and MongoDB configs
//!
//! It exists in the M0 workspace so module boundaries are real and CI
//! compiles it everywhere; it ships no behavior yet. Every planned entry
//! point returns an explicit `unimplemented!` marker tied to a ledger entry
//! in `docs/tech_debt.md`.

use std::path::Path;

/// Set `key = value` inside `section` of `config_path`, transactionally, with
/// a timestamped backup of the previous file. Returns the backup path.
///
/// `unimplemented!("tech_debt #11")` — this is milestone M1 work; see
/// `docs/tech_debt.md` entry #11.
pub fn edit_setting(_config_path: &Path, _section: &str, _key: &str, _value: &str) -> String {
    unimplemented!("tech_debt #11")
}

/// Validate a `php.ini`-style edit without writing anything. Returns the list
/// of human-readable problems (empty = valid).
///
/// `unimplemented!("tech_debt #11")` — milestone M1 work.
pub fn validate_ini_edit(_ini_text: &str) -> Vec<String> {
    unimplemented!("tech_debt #11")
}
