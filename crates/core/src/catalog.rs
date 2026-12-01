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
///
/// `WindowsX86` is an additive extension (M1): 32-bit Windows is **not** a
/// CI/packaging promise, but PHP upstream ships thread-safe x86 builds and
/// manifests may pin them so the downloader can install them (decision
/// D-016). Nothing outside manifests targets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TargetOs {
    WindowsX64,
    WindowsX86,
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

/// Whether a package is a ready-to-run binary distribution or an upstream
/// source distribution. Source packages are fetched, verified and extracted,
/// but do *not* yield runnable binaries — the layout under `binaries` (when
/// listed) describes the tree after a future build step. Honesty rule: a
/// source package must never pretend to contain executables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackageKind {
    #[default]
    Binary,
    Source,
}

/// One downloadable package of one version, for one target platform.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformPackage {
    pub target: TargetOs,
    /// Official upstream URL (https only, enforced by validation).
    pub url: String,
    /// Official mirrors tried in order after `url` fails (https only).
    /// Mirrors must be run by the upstream project or its documented
    /// infrastructure — ADR-0002 forbids third-party mirrors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mirrors: Vec<String>,
    /// SHA-256 of the archive, 64 hex characters.
    pub sha256: String,
    pub archive: ArchiveKind,
    /// Leading path components to strip when extracting (tar --strip-components).
    #[serde(default)]
    pub strip_components: u32,
    /// Executable paths inside the archive (relative, after stripping).
    /// Required for `PackageKind::Binary`; source packages may omit it.
    #[serde(default)]
    pub binaries: Vec<String>,
    /// Distinguishes multiple packages of the same runtime+version+target,
    /// e.g. `nts`/`ts` (PHP thread safety) or `cli-tools`/`embedded`
    /// (SQLite). `None` = the single/default package for that target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// Binary distribution (default) or upstream source distribution.
    #[serde(default)]
    pub package_kind: PackageKind,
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
                if !is_allowed_url(&pkg.url) {
                    return Err(CoreError::InsecureUrl {
                        url: pkg.url.clone(),
                    });
                }
                for mirror in &pkg.mirrors {
                    if !is_allowed_url(mirror) {
                        return Err(CoreError::InsecureUrl {
                            url: mirror.clone(),
                        });
                    }
                }
                if let Some(variant) = &pkg.variant {
                    if !is_valid_id(variant) {
                        return Err(CoreError::InvalidManifest(format!(
                            "artifact `{}` version `{}`: variant `{variant}` must match {}",
                            self.id,
                            ver.version,
                            crate::ids::ID_PATTERN
                        )));
                    }
                }
                if pkg.binaries.is_empty() && pkg.package_kind == PackageKind::Binary {
                    return Err(CoreError::InvalidManifest(format!(
                        "artifact `{}` version `{}`: binary packages must list at least one binary path",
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

    /// All version strings, in manifest order.
    pub fn version_strings(&self) -> Vec<&str> {
        self.versions.iter().map(|v| v.version.as_str()).collect()
    }
}

impl RuntimeVersion {
    /// Find the package for `target`. When `variant` is `Some`, only a
    /// package carrying exactly that variant matches; `None` matches the
    /// single package without a variant label (and is an error-prone lookup
    /// if the manifest lists several labelled packages — callers should
    /// surface the available variants, see `variants_for`).
    pub fn package(&self, target: TargetOs, variant: Option<&str>) -> Option<&PlatformPackage> {
        self.packages
            .iter()
            .find(|p| p.target == target && p.variant.as_deref() == variant)
    }

    /// Distinct variant labels available for `target` (sorted, deduped).
    /// Empty when the target has one unlabelled package.
    pub fn variants_for(&self, target: TargetOs) -> Vec<&str> {
        let mut seen: Vec<&str> = self
            .packages
            .iter()
            .filter(|p| p.target == target)
            .filter_map(|p| p.variant.as_deref())
            .collect();
        seen.sort_unstable();
        seen.dedup();
        seen
    }
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Download-source rule (ADR-0002): https only — with one narrow, documented
/// exception for loopback `http://127.0.0.1`/`http://localhost`, which exists
/// so the downloader can be integration-tested against an in-process file
/// server without touching the network. Loopback is inherently local trust;
/// any *remote* plain-http URL stays rejected.
fn is_allowed_url(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host); // strip userinfo
    let host = host.split(':').next().unwrap_or(host); // strip port
    host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost")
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
    fn loopback_http_is_allowed_for_local_test_servers_only() {
        let mut m: RuntimeManifest = toml::from_str(MYSQL).unwrap();
        m.versions[0].packages[0].url = "http://127.0.0.1:8080/mysql.tar.xz".into();
        assert!(
            m.validate().is_ok(),
            "loopback is the documented test exception"
        );
        m.versions[0].packages[0].url = "http://localhost:1234/mysql.tar.xz".into();
        assert!(m.validate().is_ok());
        for hostile in [
            "http://evil.com/mysql.tar.xz",
            "http://127.0.0.1.evil.com/mysql.tar.xz",
            "http://localhost@evil.com/mysql.tar.xz",
            "ftp://127.0.0.1/mysql.tar.xz",
        ] {
            m.versions[0].packages[0].url = hostile.into();
            assert!(
                matches!(m.validate(), Err(CoreError::InsecureUrl { .. })),
                "{hostile} must be rejected"
            );
        }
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

    #[test]
    fn source_packages_may_omit_binaries() {
        let m: RuntimeManifest = toml::from_str(
            r#"
id = "apache"
display_name = "Apache HTTP Server"
category = "web-server"
homepage = "https://httpd.apache.org/"

[[versions]]
version = "2.4.71"

[[versions.packages]]
target = "linux-x64"
url = "https://downloads.apache.org/httpd/httpd-2.4.71.tar.gz"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
archive = "tar-gz"
strip_components = 1
package_kind = "source"
"#,
        )
        .unwrap();
        m.validate().unwrap();
    }

    #[test]
    fn mirrors_and_variants_validate() {
        let m: RuntimeManifest = toml::from_str(
            r#"
id = "php"
display_name = "PHP"
category = "php-runtime"
homepage = "https://www.php.net/"

[[versions]]
version = "8.5.13"

[[versions.packages]]
target = "windows-x64"
variant = "nts"
url = "https://windows.php.net/downloads/releases/php-8.5.13-nts-Win32-vs17-x64.zip"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
archive = "zip"
binaries = ["php.exe"]

[[versions.packages]]
target = "windows-x64"
variant = "ts"
url = "https://windows.php.net/downloads/releases/php-8.5.13-ts-Win32-vs17-x64.zip"
mirrors = ["https://downloads.php.net/~windows/releases/php-8.5.13-ts-Win32-vs17-x64.zip"]
sha256 = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"
archive = "zip"
binaries = ["php.exe"]
"#,
        )
        .unwrap();
        m.validate().unwrap();
        let v = m.version("8.5.13").unwrap();
        assert_eq!(v.variants_for(TargetOs::WindowsX64), vec!["nts", "ts"]);
        assert!(v.package(TargetOs::WindowsX64, Some("ts")).is_some());
        assert!(v.package(TargetOs::WindowsX64, None).is_none());
    }

    #[test]
    fn rejects_insecure_mirror_and_bad_variant() {
        let base = |toml_text: &str| -> RuntimeManifest { toml::from_str(toml_text).unwrap() };
        let insecure_mirror = base(
            r#"
id = "php"
display_name = "PHP"
category = "php-runtime"
homepage = "https://www.php.net/"

[[versions]]
version = "8.5.13"

[[versions.packages]]
target = "windows-x64"
url = "https://windows.php.net/x.zip"
mirrors = ["http://mirror.example.com/x.zip"]
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
archive = "zip"
binaries = ["php.exe"]
"#,
        );
        assert!(matches!(
            insecure_mirror.validate(),
            Err(CoreError::InsecureUrl { .. })
        ));
        let bad_variant = base(
            r#"
id = "php"
display_name = "PHP"
category = "php-runtime"
homepage = "https://www.php.net/"

[[versions]]
version = "8.5.13"

[[versions.packages]]
target = "windows-x64"
variant = "NTS!"
url = "https://windows.php.net/x.zip"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
archive = "zip"
binaries = ["php.exe"]
"#,
        );
        assert!(matches!(
            bad_variant.validate(),
            Err(CoreError::InvalidManifest(_))
        ));
    }
}
