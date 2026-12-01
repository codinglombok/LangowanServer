//! Typed errors for the downloader crate.
//!
//! Honesty rules apply: every failure names what was attempted and what the
//! caller can do next. Nothing degrades silently — a failed checksum, an
//! escaping archive entry or an unknown runtime is a hard error.

use langowanserver_core::CoreError;

/// Convenient alias used throughout the crate.
pub type Result<T> = std::result::Result<T, DownloaderError>;

/// Every failure the download/verify/extract/install pipeline can report.
#[derive(Debug, thiserror::Error)]
pub enum DownloaderError {
    #[error(
        "no runtime manifest for `{requested}` — supported runtimes: {supported} (add a manifest under manifests/ first)"
    )]
    UnsupportedRuntime {
        requested: String,
        supported: String,
    },

    #[error("runtime `{runtime}` has no version `{version}` — available versions: {available}")]
    UnknownVersion {
        runtime: String,
        version: String,
        available: String,
    },

    #[error(
        "runtime `{runtime}` version `{version}` has no package for target `{target}` — available targets: {targets} (per-target gaps are listed in docs/tech_debt.md)"
    )]
    NoPackageForTarget {
        runtime: String,
        version: String,
        target: String,
        targets: String,
    },

    #[error(
        "runtime `{runtime}` version `{version}` target `{target}` has no package with variant `{variant}` — available variants: {variants}"
    )]
    UnknownVariant {
        runtime: String,
        version: String,
        target: String,
        variant: String,
        variants: String,
    },

    #[error(
        "checksum mismatch for `{url}`: expected sha256 {expected}, got {actual} — the archive was rejected and nothing was installed (a mismatching mirror is treated as hostile, no failover)"
    )]
    ChecksumMismatch {
        url: String,
        expected: String,
        actual: String,
    },

    #[error("download from `{url}` exceeded the size limit ({limit} bytes) — aborted")]
    SizeLimitExceeded { url: String, limit: u64 },

    #[error("HTTP {status} from `{url}`")]
    HttpStatus { status: u16, url: String },

    #[error("request to `{url}` failed")]
    Http {
        url: String,
        #[source]
        source: Box<reqwest::Error>,
    },

    #[error("failed reading archive `{path}`")]
    ArchiveIo {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error(
        "archive entry `{entry}` would escape the install directory — rejected (zip-slip protection)"
    )]
    PathTraversal { entry: String },

    #[error(
        "archive entry `{entry}` is a {entry_kind} — links are rejected during extraction (they can point outside the install directory)"
    )]
    LinkEntry { entry: String, entry_kind: String },

    #[error("archive entry `{entry}` is not a regular file or directory (type `{ty}`) — rejected")]
    UnsupportedEntry { entry: String, ty: String },

    #[error("archive entry `{entry}` has fewer than {strip} leading path components to strip")]
    StripTooDeep { entry: String, strip: u32 },

    #[error(
        "archive kind `{kind}` is not supported yet (supported: zip, tar-gz, tar-xz) — see docs/tech_debt.md #18"
    )]
    UnsupportedArchive { kind: String },

    #[error(
        "`{path}` is already installed — LangowanServer never overwrites an existing install; remove it or install a different version/variant"
    )]
    AlreadyInstalled { path: String },

    #[error(
        "platform `{os}/{arch}` is not a supported install target (supported: windows-x64, windows-arm64, mac-os-x64, mac-os-arm64, linux-x64, linux-arm64)"
    )]
    UnsupportedPlatform { os: String, arch: String },

    #[error(
        "no manifests found in `{dir}` — expected one .toml per runtime (see manifests/README.md)"
    )]
    ManifestDirEmpty { dir: String },

    #[error("failed to parse manifest `{path}`")]
    ManifestParse {
        path: String,
        #[source]
        source: Box<toml::de::Error>,
    },

    #[error("manifest `{path}` is invalid")]
    ManifestInvalid {
        path: String,
        #[source]
        source: Box<CoreError>,
    },

    #[error("I/O on `{path}` failed")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("internal error: {0}")]
    Internal(String),
}
