//! The install pipeline: resolve → download (resumable, mirrors) → verify
//! SHA-256 → extract (zip-slip-safe) → provenance → atomic rename.
//!
//! Layout under the install root:
//!
//! ```text
//! <root>/
//!   <runtime>/<version>[-<variant>]/     ← final installs (rename targets)
//!   .tmp-<runtime>-<version>[-<variant>]/ ← download + extract workspace
//! ```
//!
//! The `.tmp-` workspace is *deterministic* per (runtime, version, variant)
//! so an interrupted download can resume across runs. The final directory is
//! never touched until the verified archive is fully extracted next to it;
//! the move into place is a same-filesystem rename — atomic, no partial
//! install is ever visible under `<runtime>/`.

use std::path::{Path, PathBuf};

use langowanserver_core::catalog::{PackageKind, PlatformPackage, RuntimeManifest, TargetOs};

use crate::error::{DownloaderError, Result};
use crate::extract::extract;
use crate::fetch::{download_file, sha256_of};
use crate::progress::{Phase, ProgressEvent, ProgressSink};

/// Default hard cap for one archive (1 GiB) — dev-tool runtimes are smaller;
/// the cap exists so a confused server response can't fill the disk.
pub const DEFAULT_MAX_BYTES: u64 = 1024 * 1024 * 1024;

/// Install-root layout helper.
#[derive(Clone, Debug)]
pub struct InstallLayout {
    root: PathBuf,
}

impl InstallLayout {
    /// Layout rooted at `root` (created lazily by installs).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The install root this layout works in.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Final install directory for a runtime/version/variant triple.
    pub fn install_path(&self, runtime: &str, version: &str, variant: Option<&str>) -> PathBuf {
        self.root.join(runtime).join(&match variant {
            Some(v) => format!("{version}-{v}"),
            None => version.to_string(),
        })
    }

    /// Deterministic download/extract workspace (resume across runs).
    fn work_dir(&self, runtime: &str, version: &str, variant: Option<&str>) -> PathBuf {
        self.root.join(format!(".tmp-{runtime}-{}{}", version, {
            match variant {
                Some(v) => format!("-{v}"),
                None => String::new(),
            }
        }))
    }
}

/// Tunables for [`install_package`].
#[derive(Clone, Copy, Debug)]
pub struct InstallOptions {
    /// Hard cap for the archive size in bytes.
    pub max_bytes: u64,
    /// Resume an interrupted `.part` download when possible.
    pub resume: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_BYTES,
            resume: true,
        }
    }
}

/// Resolve, download, verify, extract and atomically install one package.
///
/// Returns the final install directory. Progress is reported through
/// `progress` for every phase; the GUI and the CLI both render these events.
#[allow(clippy::too_many_arguments)]
pub async fn install_package(
    manifest: &RuntimeManifest,
    version: &str,
    variant: Option<&str>,
    target: TargetOs,
    layout: &InstallLayout,
    options: InstallOptions,
    progress: &ProgressSink,
) -> Result<PathBuf> {
    let progress = progress.clone();
    let runtime = manifest.id.as_str();
    let emit = |phase: Phase, done: u64, total: Option<u64>, detail: String| {
        progress(&ProgressEvent {
            runtime: runtime.to_string(),
            version: version.to_string(),
            phase,
            bytes_done: done,
            bytes_total: total,
            detail,
        });
    };

    emit(Phase::Resolving, 0, None, format!("target {target:?}"));

    let ver = manifest
        .version(version)
        .ok_or_else(|| DownloaderError::UnknownVersion {
            runtime: runtime.to_string(),
            version: version.to_string(),
            available: manifest.version_strings().join(", "),
        })?;
    let package: &PlatformPackage = match ver.package(target, variant) {
        Some(p) => p,
        None => {
            return Err(match variant {
                Some(v) => DownloaderError::UnknownVariant {
                    runtime: runtime.to_string(),
                    version: version.to_string(),
                    target: format!("{target:?}"),
                    variant: v.to_string(),
                    variants: join_or_none(ver.variants_for(target)),
                },
                None => DownloaderError::NoPackageForTarget {
                    runtime: runtime.to_string(),
                    version: version.to_string(),
                    target: format!("{target:?}"),
                    targets: join_targets(ver),
                },
            });
        }
    };

    let final_dir = layout.install_path(runtime, version, variant);
    if final_dir.exists() {
        return Err(DownloaderError::AlreadyInstalled {
            path: final_dir.display().to_string(),
        });
    }

    let work_dir = layout.work_dir(runtime, version, variant);
    tokio::fs::create_dir_all(&work_dir)
        .await
        .map_err(|source| DownloaderError::Io {
            path: work_dir.display().to_string(),
            source,
        })?;
    let part_path = work_dir.join("archive.part");

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(10))
        .connect_timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|source| DownloaderError::Internal(source.to_string()))?;

    // Primary URL first, then mirrors — but only for *network* failures.
    // A checksum mismatch is a hostile/broken mirror: fail hard, never try
    // the next source with different bytes.
    let mut urls: Vec<&str> = vec![package.url.as_str()];
    urls.extend(package.mirrors.iter().map(|s| s.as_str()));
    let mut last_err: Option<DownloaderError> = None;
    let mut fetched = None;
    for url in &urls {
        match download_file(
            &client,
            url,
            &part_path,
            options.max_bytes,
            options.resume,
            (runtime, version),
            &progress,
        )
        .await
        {
            Ok(f) => {
                fetched = Some((f, url));
                break;
            }
            Err(err @ DownloaderError::ChecksumMismatch { .. }) => return Err(err),
            Err(err) => {
                last_err = Some(err);
                continue;
            }
        }
    }
    let (fetched, used_url) = fetched.ok_or_else(|| {
        last_err.unwrap_or_else(|| {
            DownloaderError::Internal("no download URL was attempted".to_string())
        })
    })?;

    // From here on every failure is a *verification or layout* failure: the
    // workspace contents are unusable, so they are wiped (unlike network
    // errors, where the `.part` file is kept for the resume attempt).
    let verified = async {
        emit(
            Phase::Verifying,
            0,
            Some(fetched.bytes),
            used_url.to_string(),
        );
        let on_disk = sha256_of(&part_path).await?;
        if !on_disk.eq_ignore_ascii_case(&package.sha256) {
            return Err(DownloaderError::ChecksumMismatch {
                url: used_url.to_string(),
                expected: package.sha256.clone(),
                actual: on_disk,
            });
        }

        emit(Phase::Extracting, 0, Some(fetched.bytes), String::new());
        let extracted_dir = work_dir.join("extracted");
        let _ = tokio::fs::remove_dir_all(&extracted_dir).await;
        let archive_kind = package.archive;
        let strip = package.strip_components;
        let extracted_dir_for_worker = extracted_dir.clone();
        let part_path_for_worker = part_path.clone();
        let written = tokio::task::spawn_blocking(move || {
            extract(
                &part_path_for_worker,
                archive_kind,
                &extracted_dir_for_worker,
                strip,
            )
        })
        .await
        .map_err(|source| {
            DownloaderError::Internal(format!("extract worker panicked: {source}"))
        })??;

        emit(
            Phase::Installing,
            0,
            Some(written),
            final_dir.display().to_string(),
        );
        write_provenance(
            &extracted_dir,
            runtime,
            version,
            variant,
            target,
            package,
            used_url,
        )?;

        tokio::fs::create_dir_all(&final_dir.parent().unwrap_or(&layout.root))
            .await
            .map_err(|source| DownloaderError::Io {
                path: layout.root.display().to_string(),
                source,
            })?;
        tokio::fs::rename(&extracted_dir, &final_dir)
            .await
            .map_err(|source| DownloaderError::Io {
                path: final_dir.display().to_string(),
                source,
            })?;
        Ok::<u64, DownloaderError>(written)
    }
    .await;

    let written = match verified {
        Ok(written) => written,
        Err(err) => {
            let _ = tokio::fs::remove_dir_all(&work_dir).await;
            return Err(err);
        }
    };

    // The workspace still holds the verified `.part` archive; drop it to keep
    // the install root tidy.
    let _ = tokio::fs::remove_dir_all(&work_dir).await;

    if package.package_kind == PackageKind::Source {
        // Honesty note surfaced to the caller: this is extracted source, not
        // a runnable runtime (build step is a later milestone).
        emit(
            Phase::Done,
            written,
            None,
            format!(
                "{} (source package — extracted only, a build step is required before use)",
                final_dir.display()
            ),
        );
    } else {
        emit(Phase::Done, written, None, final_dir.display().to_string());
    }
    Ok(final_dir)
}

fn join_or_none(list: Vec<impl AsRef<str>>) -> String {
    if list.is_empty() {
        "(none)".to_string()
    } else {
        list.iter()
            .map(|s| s.as_ref())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn join_targets(ver: &langowanserver_core::catalog::RuntimeVersion) -> String {
    let mut targets: Vec<String> = ver
        .packages
        .iter()
        .map(|p| format!("{:?}", p.target))
        .collect();
    targets.sort();
    targets.dedup();
    join_or_none(targets)
}

/// Provenance record (ADR-0002): where the bytes came from, how they were
/// verified. Written into every install.
fn write_provenance(
    extracted_dir: &Path,
    runtime: &str,
    version: &str,
    variant: Option<&str>,
    target: TargetOs,
    package: &PlatformPackage,
    url: &str,
) -> Result<()> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let record = serde_json::json!({
        "runtime": runtime,
        "version": version,
        "variant": variant,
        "target": format!("{target:?}"),
        "package_kind": match package.package_kind {
            PackageKind::Binary => "binary",
            PackageKind::Source => "source",
        },
        "url": url,
        "sha256": package.sha256,
        "archive": format!("{:?}", package.archive),
        "installed_utc_epoch": stamp,
        "langowanserver_version": langowanserver_core::APP_VERSION,
    });
    let path = extracted_dir.join("provenance.json");
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&record).map_err(|source| {
            DownloaderError::Internal(format!("provenance serialization: {source}"))
        })?,
    )
    .map_err(|source| DownloaderError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}

/// Map the running platform to a [`TargetOs`] (for CLI defaults).
pub fn current_target() -> Result<TargetOs> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Ok(TargetOs::WindowsX64),
        ("windows", "x86") => Ok(TargetOs::WindowsX86),
        ("windows", "aarch64") => Ok(TargetOs::WindowsArm64),
        ("macos", "x86_64") => Ok(TargetOs::MacOsX64),
        ("macos", "aarch64") => Ok(TargetOs::MacOsArm64),
        ("linux", "x86_64") => Ok(TargetOs::LinuxX64),
        ("linux", "aarch64") => Ok(TargetOs::LinuxArm64),
        (os, arch) => Err(DownloaderError::UnsupportedPlatform {
            os: os.to_string(),
            arch: arch.to_string(),
        }),
    }
}
