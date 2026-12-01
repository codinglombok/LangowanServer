//! Stack presets: named, data-driven combinations of runtimes
//! (`stacks/*.toml`) such as LAMP or LEMP.
//!
//! A preset is *not* a stack file — it is a recipe the install panel and the
//! future "new stack from preset" flow turn into a `langowanserver.toml`.
//! Keeping presets as data (not code) means adding or editing one never
//! requires a rebuild, mirroring the data-driven manifests (ADR-0002).
//!
//! Cross-checks against the runtime manifests (does `runtime = "mysql"`
//! exist? does the pinned variant exist?) are done by the downloader crate,
//! which owns the manifest registry; `StackPreset::validate` here covers the
//! preset-internal invariants only.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::ids::is_valid_id;

/// The role a runtime plays inside a preset. Kept in sync with
/// [`crate::service::ServiceKind`]; SQLite (embedded, no service) uses
/// `Database` — whether a role becomes a *service* is decided later from the
/// runtime manifest, not here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PresetRole {
    WebServer,
    Database,
    PhpRuntime,
    Tool,
}

/// One runtime slot inside a preset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetRuntime {
    /// Runtime manifest id (`manifests/<id>.toml`), e.g. `apache`.
    pub runtime: String,
    /// Role this runtime plays in the preset.
    pub role: PresetRole,
    /// Optional pinned version; `None` = whatever the manifest offers when
    /// the stack is generated (resolves at install time, not preset time).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Optional package variant (e.g. `ts`/`nts` for PHP).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// PHP extension slugs the preset needs (e.g. `mongodb` for MEAN-ish).
    /// Only meaningful (and only allowed) for the `php-runtime` role; actual
    /// extension installation is planned work — presets only record intent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub php_extensions: Vec<String>,
}

/// A named stack recipe (`stacks/<id>.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackPreset {
    /// Machine id, e.g. `lamp` — also the file name.
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub runtimes: Vec<PresetRuntime>,
}

impl StackPreset {
    /// Validate preset-internal invariants.
    pub fn validate(&self) -> Result<()> {
        if !is_valid_id(&self.id) {
            return Err(CoreError::InvalidServiceId {
                id: self.id.clone(),
                pattern: crate::ids::ID_PATTERN,
            });
        }
        if self.display_name.trim().is_empty() {
            return Err(CoreError::InvalidDisplayName {
                id: self.id.clone(),
            });
        }
        if self.description.trim().is_empty() {
            return Err(CoreError::InvalidManifest(format!(
                "preset `{}`: description must not be empty",
                self.id
            )));
        }
        if self.runtimes.is_empty() {
            return Err(CoreError::InvalidManifest(format!(
                "preset `{}`: must list at least one runtime",
                self.id
            )));
        }
        let mut seen = std::collections::HashSet::new();
        for rt in &self.runtimes {
            if !is_valid_id(&rt.runtime) {
                return Err(CoreError::InvalidArtifactId {
                    id: rt.runtime.clone(),
                    pattern: crate::ids::ID_PATTERN,
                });
            }
            if !seen.insert(rt.runtime.clone()) {
                return Err(CoreError::InvalidManifest(format!(
                    "preset `{}`: runtime `{}` listed more than once",
                    self.id, rt.runtime
                )));
            }
            if let Some(version) = &rt.version {
                if version.trim().is_empty() {
                    return Err(CoreError::InvalidVersion {
                        value: version.clone(),
                    });
                }
            }
            if let Some(variant) = &rt.variant {
                if !is_valid_id(variant) {
                    return Err(CoreError::InvalidManifest(format!(
                        "preset `{}`: runtime `{}` has invalid variant `{variant}`",
                        self.id, rt.runtime
                    )));
                }
            }
            if !rt.php_extensions.is_empty() && rt.role != PresetRole::PhpRuntime {
                return Err(CoreError::InvalidManifest(format!(
                    "preset `{}`: runtime `{}` lists php_extensions but its role is not php-runtime",
                    self.id, rt.runtime
                )));
            }
            for ext in &rt.php_extensions {
                if !is_valid_id(ext) {
                    return Err(CoreError::InvalidManifest(format!(
                        "preset `{}`: php extension `{ext}` must match {}",
                        self.id,
                        crate::ids::ID_PATTERN
                    )));
                }
            }
        }
        Ok(())
    }

    /// Load and validate one preset file.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(|source| CoreError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let preset: Self = toml::from_str(&text).map_err(|source| CoreError::StackParse {
            path: path.display().to_string(),
            source,
        })?;
        preset.validate()?;
        Ok(preset)
    }

    /// Load every `*.toml` preset in `dir`, sorted by id. Unknown ids inside
    /// the directory fail loudly (honesty rules) — a preset that does not
    /// parse is a data bug, not something to skip silently.
    pub fn load_dir(dir: &Path) -> Result<Vec<Self>> {
        let mut out = Vec::new();
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .map_err(|source| CoreError::Io {
                path: dir.display().to_string(),
                source,
            })?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|p| p.extension().map(|e| e == "toml").unwrap_or(false))
            .collect();
        paths.sort();
        for path in paths {
            out.push(Self::load(&path)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAMP: &str = r#"
id = "lamp"
display_name = "LAMP"
description = "Apache HTTP Server + MySQL + PHP (classic web stack)"

[[runtimes]]
runtime = "apache"
role = "web-server"

[[runtimes]]
runtime = "mysql"
role = "database"

[[runtimes]]
runtime = "php"
role = "php-runtime"
variant = "ts"
php_extensions = []
"#;

    #[test]
    fn parses_and_validates_lamp() {
        let p: StackPreset = toml::from_str(LAMP).unwrap();
        p.validate().unwrap();
        assert_eq!(p.runtimes.len(), 3);
        assert_eq!(p.runtimes[0].role, PresetRole::WebServer);
        assert_eq!(p.runtimes[2].variant.as_deref(), Some("ts"));
    }

    #[test]
    fn rejects_duplicate_runtime_and_empty_description() {
        let mut p: StackPreset = toml::from_str(LAMP).unwrap();
        p.runtimes.push(p.runtimes[0].clone());
        assert!(matches!(p.validate(), Err(CoreError::InvalidManifest(_))));
        p.runtimes.pop();
        p.description = "  ".into();
        assert!(matches!(p.validate(), Err(CoreError::InvalidManifest(_))));
    }

    #[test]
    fn rejects_php_extensions_on_non_php_role() {
        let mut p: StackPreset = toml::from_str(LAMP).unwrap();
        p.runtimes[1].php_extensions = vec!["mongodb".into()];
        assert!(matches!(p.validate(), Err(CoreError::InvalidManifest(_))));
    }

    #[test]
    fn rejects_unknown_role_and_bad_id() {
        let bad: std::result::Result<StackPreset, _> = toml::from_str(
            r#"
id = "lamp"
display_name = "LAMP"
description = "d"

[[runtimes]]
runtime = "apache"
role = "webserver-typo"
"#,
        );
        assert!(bad.is_err(), "unknown role must not deserialize");
        let mut p: StackPreset = toml::from_str(LAMP).unwrap();
        p.id = "LAMP!".into();
        assert!(matches!(
            p.validate(),
            Err(CoreError::InvalidServiceId { .. })
        ));
    }

    #[test]
    fn load_dir_reads_sorted_and_fails_on_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("lamp.toml"),
            r#"
id = "lamp"
display_name = "LAMP"
description = "d"

[[runtimes]]
runtime = "apache"
role = "web-server"
"#,
        )
        .unwrap();
        std::fs::write(dir.path().join("broken.toml"), "not = [valid").unwrap();
        let err = StackPreset::load_dir(dir.path()).unwrap_err();
        assert!(err.to_string().contains("broken.toml"));
        std::fs::remove_file(dir.path().join("broken.toml")).unwrap();
        std::fs::write(
            dir.path().join("aaa.toml"),
            r#"
id = "aaa"
display_name = "A"
description = "d"

[[runtimes]]
runtime = "nginx"
role = "web-server"
"#,
        )
        .unwrap();
        let presets = StackPreset::load_dir(dir.path()).unwrap();
        assert_eq!(presets.len(), 2);
        assert_eq!(presets[0].id, "aaa");
    }
}
