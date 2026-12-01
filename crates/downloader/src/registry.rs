//! The manifest registry: every `manifests/<id>.toml` loaded and validated.
//!
//! This is the single place where "which runtimes does this LangowanServer
//! know about?" is answered. An unknown runtime must fail with the full list
//! of supported ids (honesty rule from the M1 prompt), never with a guess.

use std::collections::BTreeMap;
use std::path::Path;

use langowanserver_core::catalog::RuntimeManifest;

use crate::error::{DownloaderError, Result};

/// All validated runtime manifests, keyed by their `id` field.
#[derive(Debug)]
pub struct ManifestRegistry {
    manifests: BTreeMap<String, RuntimeManifest>,
}

impl ManifestRegistry {
    /// Load every `*.toml` in `dir` and validate it. Any parse or validation
    /// failure aborts the whole load — a broken manifest must not be
    /// silently skipped.
    pub fn load_dir(dir: &Path) -> Result<Self> {
        let mut manifests = BTreeMap::new();
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .map_err(|source| DownloaderError::Io {
                path: dir.display().to_string(),
                source,
            })?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|p| p.extension().map(|e| e == "toml").unwrap_or(false))
            .collect();
        paths.sort();
        if paths.is_empty() {
            return Err(DownloaderError::ManifestDirEmpty {
                dir: dir.display().to_string(),
            });
        }
        for path in paths {
            let text = std::fs::read_to_string(&path).map_err(|source| DownloaderError::Io {
                path: path.display().to_string(),
                source,
            })?;
            let manifest: RuntimeManifest =
                toml::from_str(&text).map_err(|source| DownloaderError::ManifestParse {
                    path: path.display().to_string(),
                    source: Box::new(source),
                })?;
            manifest
                .validate()
                .map_err(|source| DownloaderError::ManifestInvalid {
                    path: path.display().to_string(),
                    source: Box::new(source),
                })?;
            if manifests.insert(manifest.id.clone(), manifest).is_some() {
                return Err(DownloaderError::ManifestInvalid {
                    path: path.display().to_string(),
                    source: Box::new(langowanserver_core::CoreError::InvalidManifest(format!(
                        "duplicate manifest id `{}` (each runtime may appear in only one file)",
                        path.file_stem().and_then(|s| s.to_str()).unwrap_or("?")
                    ))),
                });
            }
        }
        Ok(Self { manifests })
    }

    /// The manifest for `id`, or the honesty error listing every supported
    /// runtime.
    pub fn get(&self, id: &str) -> Result<&RuntimeManifest> {
        self.manifests
            .get(id)
            .ok_or_else(|| DownloaderError::UnsupportedRuntime {
                requested: id.to_string(),
                supported: self.supported_list(),
            })
    }

    /// Sorted, comma-separated list of supported runtime ids (for errors).
    pub fn supported_list(&self) -> String {
        self.manifests
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Number of loaded manifests.
    pub fn len(&self) -> usize {
        self.manifests.len()
    }

    /// True when nothing loaded.
    pub fn is_empty(&self) -> bool {
        self.manifests.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
id = "mysql"
display_name = "MySQL"
category = "database"
homepage = "https://dev.mysql.com/"

[[versions]]
version = "8.4.9"

[[versions.packages]]
target = "linux-x64"
url = "https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.9-linux-glibc2.17-x86_64-minimal.tar.xz"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
archive = "tar-xz"
strip_components = 1
binaries = ["bin/mysqld", "bin/mysql"]
"#;

    const BROKEN: &str = "this is not [ valid toml";

    #[test]
    fn loads_validates_and_lists_supported() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("mysql.toml"), GOOD).unwrap();
        let reg = ManifestRegistry::load_dir(dir.path()).unwrap();
        assert_eq!(reg.len(), 1);
        assert!(reg.get("mysql").is_ok());
        let err = reg.get("nginx").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("no runtime manifest for `nginx`") && msg.contains("mysql"),
            "honesty error must list supported runtimes: {msg}"
        );
    }

    #[test]
    fn empty_dir_is_an_explicit_error() {
        let dir = tempfile::tempdir().unwrap();
        let err = ManifestRegistry::load_dir(dir.path()).unwrap_err();
        assert!(matches!(err, DownloaderError::ManifestDirEmpty { .. }));
    }

    #[test]
    fn broken_manifest_aborts_the_load() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("mysql.toml"), GOOD).unwrap();
        std::fs::write(dir.path().join("broken.toml"), BROKEN).unwrap();
        let err = ManifestRegistry::load_dir(dir.path()).unwrap_err();
        assert!(err.to_string().contains("broken.toml"));
    }
}
