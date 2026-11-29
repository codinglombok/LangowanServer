//! Per-project data: which template it came from and which runtime versions it
//! pins. Projects are local directories the user registered with
//! LangowanServer; full project management ships in a later milestone
//! (see `docs/roadmap.md`, M5).

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

/// Built-in project templates (data-driven scaffolding comes with the
/// `langowanserver-projects` crate, tech_debt #13).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProjectTemplate {
    #[serde(rename = "php-native")]
    PhpNative,
    #[serde(rename = "wordpress")]
    WordPress,
    #[serde(rename = "laravel")]
    Laravel,
    #[serde(rename = "other")]
    Other,
}

/// One registered project with its per-runtime version pins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub path: PathBuf,
    pub template: ProjectTemplate,
    /// runtime artifact id -> pinned version, e.g. `php -> 8.3.14`.
    /// Pinning is enforced at launch time by the version switcher (M6).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pinned: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at_unix: Option<u64>,
}

impl Project {
    /// Create a project record; the name must not be empty.
    pub fn new(name: &str, path: PathBuf, template: ProjectTemplate) -> Result<Self> {
        if name.trim().is_empty() {
            return Err(CoreError::InvalidProjectName {
                name: name.to_string(),
            });
        }
        Ok(Self {
            name: name.to_string(),
            path,
            template,
            pinned: BTreeMap::new(),
            created_at_unix: None,
        })
    }

    /// Pin `runtime` (e.g. `"php"`) to `version` (e.g. `"8.3.14"`).
    /// Re-pinning overwrites the previous value.
    pub fn pin(&mut self, runtime: &str, version: &str) -> Result<()> {
        if version.trim().is_empty() {
            return Err(CoreError::InvalidVersion {
                value: version.to_string(),
            });
        }
        self.pinned
            .insert(runtime.to_string(), version.trim().to_string());
        Ok(())
    }

    /// The pinned version of `runtime`, if any.
    pub fn pinned_version(&self, runtime: &str) -> Option<&str> {
        self.pinned.get(runtime).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_and_repin() {
        let mut p = Project::new(
            "shop",
            PathBuf::from("/srv/shop"),
            ProjectTemplate::WordPress,
        )
        .unwrap();
        p.pin("php", "8.3.14").unwrap();
        p.pin("php", "8.4.1").unwrap();
        p.pin("mariadb", "11.4").unwrap();
        assert_eq!(p.pinned_version("php"), Some("8.4.1"));
        assert_eq!(p.pinned_version("mariadb"), Some("11.4"));
        assert_eq!(p.pinned_version("nginx"), None);
    }

    #[test]
    fn empty_version_is_rejected() {
        let mut p = Project::new("x", PathBuf::from("/x"), ProjectTemplate::PhpNative).unwrap();
        assert!(matches!(
            p.pin("php", "   "),
            Err(CoreError::InvalidVersion { .. })
        ));
    }

    #[test]
    fn empty_name_is_rejected() {
        assert!(matches!(
            Project::new("  ", PathBuf::from("/x"), ProjectTemplate::Other),
            Err(CoreError::InvalidProjectName { .. })
        ));
    }

    #[test]
    fn template_names_roundtrip_through_toml() {
        let p = Project::new("wp", PathBuf::from("/wp"), ProjectTemplate::WordPress).unwrap();
        let text = toml::to_string_pretty(&p).unwrap();
        assert!(text.contains("wordpress"), "{text}");
        let back: Project = toml::from_str(&text).unwrap();
        assert_eq!(back.template, ProjectTemplate::WordPress);
    }
}
