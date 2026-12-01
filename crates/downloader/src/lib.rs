//! Fetch, checksum-verify and extract runtime distributions (ADR-0002).
//!
//! **Implemented in M1** (was a skeleton; tech_debt #10 closed). The crate
//! turns a [`langowanserver_core::catalog::RuntimeManifest`] into an
//! installed runtime directory:
//!
//! 1. **Resolve** — [`registry::ManifestRegistry::load_dir`] loads every
//!    `manifests/<id>.toml` and validates it. An unknown runtime fails with
//!    the full list of supported ids — no silent fallbacks, no fake progress.
//! 2. **Download** — async (`reqwest` + `tokio`), redirect-limited,
//!    size-capped, **resumable**: interrupted downloads continue from the
//!    `.part` file via HTTP `Range` when the server supports it, and restart
//!    from zero when it does not (both are safe; only the checksum decides).
//!    Mirrors from the manifest are tried in order on network failures — but
//!    a checksum mismatch aborts immediately (a mirror serving different
//!    bytes is treated as hostile).
//! 3. **Verify** — SHA-256 is computed *while streaming* and re-checked from
//!    disk **before** extraction; a mismatch means "nothing was installed".
//! 4. **Extract** — zip / tar.gz / tar.xz with zip-slip protection
//!    (`extract::extract`): absolute paths, `..` components, drive-letter
//!    prefixes and backslash names are rejected; symlinks/hardlinks are
//!    rejected outright. `tar-bz2` is an explicit "not supported yet" error
//!    (tech_debt #18).
//! 5. **Install** — extraction happens in a deterministic `.tmp-` workspace
//!    (so resume works across runs) and the final directory appears by an
//!    atomic rename; existing installs are never overwritten
//!    (`AlreadyInstalled`). A `provenance.json` (url, sha256, target, date,
//!    app version) lands inside every install.
//!
//! Progress events ([`progress::ProgressEvent`]) cover every phase and are
//! consumed by the CLI (progress lines) and, later, the GUI. Blocking work
//! (extraction) runs inside `spawn_blocking` so callers never stall an async
//! runtime.
//!
//! Boundary contract: boundary crates may drive this with their own progress
//! sink; the CLI builds a single-threaded tokio runtime per command.

pub mod error;
pub mod extract;
pub mod fetch;
pub mod install;
pub mod progress;
pub mod registry;

pub use error::{DownloaderError, Result};
pub use install::{
    current_target, install_package, InstallLayout, InstallOptions, DEFAULT_MAX_BYTES,
};
pub use progress::{Phase, ProgressEvent, ProgressSink};
pub use registry::ManifestRegistry;
