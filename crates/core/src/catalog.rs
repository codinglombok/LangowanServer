//! Data-driven runtime manifests (ADR-0002).
//!
//! LangowanServer never ships Apache/Nginx/MySQL/… binaries in the repository.
//! A runtime is described by a *manifest* (TOML, one file under `manifests/`)
//! that lists, per target platform, an official download URL, a SHA-256
//! checksum and the archive layout. The downloader crate (tech_debt #10,
//! M2) will fetch, verify and extract these archives at runtime.
//!
//! The types here are the contract between `manifests/*.toml` files and the
//! downloader; they are shipped in M0 so manifest tooling and validation can
//! be built and tested before any network code exists.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::ids::is_valid_id;

/// Platforms the product promises to support (see `docs/masterplan.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TargetOs {
    WindowsX64,
    WindowsArm64,
    MacOsUniversal,
    MacOsX64,
    MacOsArm64,
    LinuxX64,
    LinuxArm64,
}

/// Archive container used by an upstream distribution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArchiveKind {
    TarGz,
    TarXz,
    TarBz2,
    Zip,
}

/// What a manifest entry is for (drives install-panel grouping).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ManifestCategory {
    WebServer,
    Database,
    PhpRuntime,
    QuickApp,
    Tool,
}

/// One downloadable package of one version, for one target platform.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformPackage {
    pub target: TargetOs,
    /// Official upstream URL (https only, enforced by validation).
    pub url: String,
    /// SHA-256 of the archive, 64 hex characters.
    pub sha256: String,
    pub archive: ArchiveKind,
    /// Leading path components to strip when extracting (tar --strip-components).
    #[serde(default)]
    pub strip_components: u32,
    /// Executable paths inside the archive (relative, after stripping).
    pub binaries: Vec<String>,
}

/// One upstream version with all its platform packages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeVersion {
    pub version: String,
    pub packages: Vec<PlatformPackage>,
}

/// A full runtime manifest (`manifests/<id>.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeManifest {
    /// Machine id, e.g. `mysql` — also the file name.
    pub id: String,
    /// Display name, e.g. `MySQL` (data, translated via i18n keys elsewhere).
    pub display_name: String,
    pub category: ManifestCategory,
    /// Upstream homepage (https only).
    pub homepage: String,
    pub versions: Vec<RuntimeVersion>,
}

impl RuntimeManifest {
    /// Validate the manifest against the invariants the downloader relies on.
    pub fn validate(&self) -> Result<()> {
        if !is_valid_id(&self.id) {
            return Err(CoreError::InvalidArtifactId {
                id: self.id.clone(),
                pattern: crate::ids::ID_PATTERN,
            });
        }
        if self.display_name.trim().is_empty() {
            return Err(CoreError::InvalidManifest(format!(
                "artifact `{}`: display_name must not be empty",
                self.id
            )));
        }
        if !self.homepage.starts_with("https://") {
            return Err(CoreError::InsecureUrl {
                url: self.homepage.clone(),
            });
        }
        if self.versions.is_empty() {
            return Err(CoreError::EmptyVersions {
                id: self.id.clone(),
            });
        }
        let mut seen = HashSet::new();
        for ver in &self.versions {
            if ver.version.trim().is_empty() {
                return Err(CoreError::InvalidVersion {
                    value: ver.version.clone(),
                });
            }
            if !seen.insert(ver.version.clone()) {
                return Err(CoreError::DuplicateVersion {
                    id: self.id.clone(),
                    version: ver.version.clone(),
                });
            }
            if ver.packages.is_empty() {
                return Err(CoreError::EmptyPackages {
                    id: self.id.clone(),
                    version: ver.version.clone(),
                });
            }
            for pkg in &ver.packages {
                if !is_sha256_hex(&pkg.sha256) {
                    return Err(CoreError::InvalidSha256 {
                        value: pkg.sha256.clone(),
                    });
                }
                if !pkg.url.starts_with("https://") {
                    return Err(CoreError::InsecureUrl {
                        url: pkg.url.clone(),
                    });
                }
                if pkg.binaries.is_empty() {
                    return Err(CoreError::InvalidManifest(format!(
                        "artifact `{}` version `{}`: packages must list at least one binary path",
                        self.id, ver.version
                    )));
                }
            }
        }
        Ok(())
    }

    /// Look a version up by its upstream version string.
    pub fn version(&self, version: &str) -> Option<&RuntimeVersion> {
        self.versions.iter().find(|v| v.version == version)
    }
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MYSQL: &str = r#"
id = "mysql"
display_name = "MySQL"
category = "database"
homepage = "https://dev.mysql.com/"

[[versions]]
version = "8.4.3"

[[versions.packages]]
target = "linux-x64"
url = "https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.3-linux-glibc2.28-x86_64.tar.xz"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
archive = "tar-xz"
strip_components = 1
binaries = ["bin/mysqld", "bin/mysql"]

[[versions.packages]]
target = "windows-x64"
url = "https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.3-winx64.zip"
sha256 = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"
archive = "zip"
binaries = ["bin/mysqld.exe"]
"#;

    #[test]
    fn parses_and_validates_full_manifest() {
        let m: RuntimeManifest = toml::from_str(MYSQL).unwrap();
        assert_eq!(m.id, "mysql");
        assert_eq!(m.category, ManifestCategory::Database);
        m.validate().unwrap();
        assert_eq!(m.version("8.4.3").unwrap().packages.len(), 2);
        assert!(m.version("9.9.9").is_none());
    }

    #[test]
    fn rejects_bad_checksum() {
        let mut m: RuntimeManifest = toml::from_str(MYSQL).unwrap();
        m.versions[0].packages[0].sha256 = "tooshort".into();
        assert!(matches!(m.validate(), Err(CoreError::InvalidSha256 { .. })));
    }

    #[test]
    fn rejects_insecure_url() {
        let mut m: RuntimeManifest = toml::from_str(MYSQL).unwrap();
        m.versions[0].packages[0].url = "http://example.com/mysql.tar.xz".into();
        assert!(matches!(m.validate(), Err(CoreError::InsecureUrl { .. })));
        m.versions[0].packages[0].url =
            m.versions[0].packages[0].url.replace("http://", "https://");
        assert!(m.validate().is_ok());
    }

    #[test]
    fn rejects_duplicate_versions_and_missing_binaries() {
        let mut m: RuntimeManifest = toml::from_str(MYSQL).unwrap();
        let copy = m.versions[0].clone();
        m.versions.push(copy);
        assert!(matches!(
            m.validate(),
            Err(CoreError::DuplicateVersion { .. })
        ));
        m.versions.pop();
        m.versions[0].packages[0].binaries.clear();
        assert!(matches!(m.validate(), Err(CoreError::InvalidManifest(_))));
    }

    #[test]
    fn rejects_empty_versions_list() {
        let m = RuntimeManifest {
            id: "nginx".into(),
            display_name: "Nginx".into(),
            category: ManifestCategory::WebServer,
            homepage: "https://nginx.org/".into(),
            versions: vec![],
        };
        assert!(matches!(m.validate(), Err(CoreError::EmptyVersions { .. })));
    }
}
