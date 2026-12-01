//! Progress events emitted during an install, consumable by the CLI (one
//! line per phase + throttled percent updates) and by the GUI (forwarded to
//! the webview; wiring is planned, see docs/tech_debt.md #20).

use std::sync::Arc;

/// Coarse phase of an install; reported through [`ProgressEvent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Manifest/package resolution (target, variant, mirrors).
    Resolving,
    /// Bytes on the wire (resume-aware).
    Downloading,
    /// SHA-256 verification of the downloaded archive.
    Verifying,
    /// Extracting the archive into the temporary install directory.
    Extracting,
    /// Writing provenance + atomically moving the directory into place.
    Installing,
    /// Install completed successfully (carries no progress counters).
    Done,
}

impl std::fmt::Display for Phase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Resolving => "resolving",
            Self::Downloading => "downloading",
            Self::Verifying => "verifying",
            Self::Extracting => "extracting",
            Self::Installing => "installing",
            Self::Done => "done",
        })
    }
}

/// One progress notification. `bytes_done`/`bytes_total` are only meaningful
/// during [`Phase::Downloading`]; `bytes_total` is `None` while the server
/// has not disclosed a length (streamed responses).
#[derive(Clone, Debug)]
pub struct ProgressEvent {
    pub runtime: String,
    pub version: String,
    pub phase: Phase,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    /// Human-readable detail (plain English; CLI-diagnostic text, D-009).
    pub detail: String,
}

/// Callback invoked with every progress event. Cheap to clone (shared).
pub type ProgressSink = Arc<dyn Fn(&ProgressEvent) + Send + Sync>;

/// A sink that ignores everything (library defaults, tests).
pub fn quiet() -> ProgressSink {
    Arc::new(|_| {})
}
