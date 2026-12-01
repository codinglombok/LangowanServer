//! The user-facing *stack*: a named set of services declared in a local
//! `langowanserver.toml` file.
//!
//! The stack file is the single source of truth for the CLI and (in M0) for the
//! desktop dashboard. Two rules matter here:
//!
//! 1. **No shell.** `process.start` is an argument vector; the first entry is
//!    the program. LangowanServer never interprets the value through a shell,
//!    so configuration cannot inject commands (see `docs/architecture.md`).
//! 2. **Transactional writes.** [`Stack::save`] writes to a temp file and
//!    renames, and keeps a timestamped `<file>.bak-<unix-seconds>` copy of the
//!    previous content (quality bar, `docs/architecture.md`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::ids::is_valid_id;
use crate::service::{PortProtocol, PortSpec, ServiceKind};

/// Canonical file name of a stack file.
pub const STACK_FILE_NAME: &str = "langowanserver.toml";

/// How a service is launched and stopped in plain-process mode (M0).
///
/// Native controllers (Windows SCM, launchd, systemd) will add their own
/// definitions in later milestones (tech_debt #1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessSpec {
    /// Argument vector; element 0 is the program. Never run via a shell.
    pub start: Vec<String>,
    /// Working directory for the launched process.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<PathBuf>,
    /// Extra environment variables for the launched process.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// Optional pid-file override. Relative paths are resolved against the
    /// controller run directory; defaults to `<run_dir>/<service-id>.pid`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid_file: Option<PathBuf>,
}

/// How a service is driven by [`langowanserver_services`].
///
/// * [`ManagementMode::Plain`] (default) — detached process + pid file (M0).
/// * [`ManagementMode::Native`] — registered as a real OS service: Windows SCM
///   (`langowanserver-<id>`), macOS launchd user agent, or a systemd user
///   unit (M2, tech_debt #1); Linux without systemd falls back to plain
///   automatically (containers, WSL1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ManagementMode {
    Plain,
    Native,
}

impl fmt::Display for ManagementMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Plain => "plain",
            Self::Native => "native",
        })
    }
}

/// One service inside a stack (domain view; the `id` is always present).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Service {
    pub id: String,
    pub display_name: String,
    pub kind: ServiceKind,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<PortSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process: Option<ProcessSpec>,
    /// How the service is controlled (default: plain detached process).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub management: Option<ManagementMode>,
    /// Which manifest runtime backs this service (e.g. `apache`, `mysql`).
    /// Used by the dashboard to mark runtimes whose service control is
    /// deferred (PostgreSQL/MongoDB land in M5 — tech_debt #21) and by the
    /// native controller to refuse those runtimes explicitly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
}

fn default_enabled() -> bool {
    true
}

/// A named set of services, loaded from / saved to a stack file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    pub name: String,
    pub services: Vec<Service>,
}

impl Stack {
    /// Look a service up by id.
    pub fn service(&self, id: &str) -> Option<&Service> {
        self.services.iter().find(|s| s.id == id)
    }

    /// Validate the whole stack: ids, enabled/process pairing and port
    /// conflicts between *enabled* services.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(CoreError::EmptyStackName);
        }
        let mut ids = HashSet::new();
        let mut ports_seen: HashMap<(u16, PortProtocol), String> = HashMap::new();
        for svc in &self.services {
            if !is_valid_id(&svc.id) {
                return Err(CoreError::InvalidServiceId {
                    id: svc.id.clone(),
                    pattern: crate::ids::ID_PATTERN,
                });
            }
            if !ids.insert(svc.id.clone()) {
                return Err(CoreError::DuplicateServiceId { id: svc.id.clone() });
            }
            if svc.display_name.trim().is_empty() {
                return Err(CoreError::InvalidDisplayName { id: svc.id.clone() });
            }
            if let Some(runtime) = &svc.runtime {
                if !is_valid_id(runtime) {
                    return Err(CoreError::InvalidRuntimeId {
                        id: svc.id.clone(),
                        runtime: runtime.clone(),
                        pattern: crate::ids::ID_PATTERN,
                    });
                }
            }
            if svc.enabled {
                let Some(spec) = &svc.process else {
                    return Err(CoreError::EnabledWithoutProcess { id: svc.id.clone() });
                };
                if spec.start.is_empty() || spec.start.iter().any(|a| a.trim().is_empty()) {
                    return Err(CoreError::EmptyStartCommand { id: svc.id.clone() });
                }
                for port in &svc.ports {
                    if let Some(prev) =
                        ports_seen.insert((port.port, port.protocol), svc.id.clone())
                    {
                        return Err(CoreError::PortConflict {
                            a: prev,
                            b: svc.id.clone(),
                            port: port.port,
                            protocol: port.protocol.to_string(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    /// Load and validate a stack file.
    pub fn load(path: &Path) -> Result<Stack> {
        let text = fs::read_to_string(path).map_err(|source| CoreError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let file: StackFile = toml::from_str(&text).map_err(|source| CoreError::StackParse {
            path: path.display().to_string(),
            source,
        })?;
        let mut stack = Stack {
            name: file.stack.name,
            services: Vec::with_capacity(file.service.len()),
        };
        for (id, entry) in file.service {
            stack.services.push(Service {
                id,
                display_name: entry.display_name,
                kind: entry.kind,
                enabled: entry.enabled,
                ports: entry.ports,
                process: entry.process,
                management: entry.management,
                runtime: entry.runtime,
            });
        }
        stack.validate()?;
        Ok(stack)
    }

    /// Validate, then write transactionally (temp file + rename) with a
    /// timestamped backup of the previous content.
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let mut file = StackFile {
            stack: StackFileHeader {
                name: self.name.clone(),
            },
            service: BTreeMap::new(),
        };
        for svc in &self.services {
            file.service.insert(
                svc.id.clone(),
                ServiceEntry {
                    display_name: svc.display_name.clone(),
                    kind: svc.kind,
                    enabled: svc.enabled,
                    ports: svc.ports.clone(),
                    process: svc.process.clone(),
                    management: svc.management,
                    runtime: svc.runtime.clone(),
                },
            );
        }
        let body = toml::to_string_pretty(&file).map_err(|source| CoreError::StackSerialize {
            path: path.display().to_string(),
            source,
        })?;

        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(dir).map_err(|source| CoreError::Io {
            path: dir.display().to_string(),
            source,
        })?;

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if path.exists() {
            let backup = PathBuf::from(format!("{}.bak-{stamp}", path.display()));
            fs::copy(path, &backup).map_err(|source| CoreError::Io {
                path: backup.display().to_string(),
                source,
            })?;
        }

        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| STACK_FILE_NAME.to_string());
        let tmp = dir.join(format!(".{file_name}.tmp-{stamp}"));
        fs::write(&tmp, body).map_err(|source| CoreError::Io {
            path: tmp.display().to_string(),
            source,
        })?;
        fs::rename(&tmp, path).map_err(|source| CoreError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// File format (TOML): [stack] header + [service.<id>] tables.
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
struct StackFile {
    stack: StackFileHeader,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    service: BTreeMap<String, ServiceEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct StackFileHeader {
    name: String,
}

/// File representation of a service (id comes from the TOML table key).
#[derive(Debug, Serialize, Deserialize)]
struct ServiceEntry {
    display_name: String,
    kind: ServiceKind,
    #[serde(default = "default_enabled")]
    enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ports: Vec<PortSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    process: Option<ProcessSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    management: Option<ManagementMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runtime: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
[stack]
name = "dev"

[service.demo-web]
display_name = "Demo Web"
kind = "web-server"
enabled = true
ports = [{ port = 8080, protocol = "tcp", label = "http" }]

[service.demo-web.process]
start = ["sleep", "30"]

[service.demo-db]
display_name = "Demo DB"
kind = "database"
enabled = false
ports = [{ port = 3306, protocol = "tcp" }]

[service.demo-db.process.env]
FOO = "bar"

[service.demo-db.process]
start = ["sleep", "30"]
working_dir = "/tmp"
"#;

    fn write_sample(dir: &Path) -> PathBuf {
        let path = dir.join(STACK_FILE_NAME);
        fs::write(&path, SAMPLE).unwrap();
        path
    }

    #[test]
    fn parses_sample_from_disk_and_keeps_field_order_stable() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_sample(dir.path());
        let stack = Stack::load(&path).unwrap();
        assert_eq!(stack.name, "dev");
        assert_eq!(stack.services.len(), 2);
        let web = stack.service("demo-web").unwrap();
        assert_eq!(web.kind, ServiceKind::WebServer);
        assert_eq!(web.ports.len(), 1);
        assert_eq!(web.process.as_ref().unwrap().start, vec!["sleep", "30"]);
        let db = stack.service("demo-db").unwrap();
        assert!(!db.enabled);
        assert_eq!(
            db.process
                .as_ref()
                .unwrap()
                .env
                .get("FOO")
                .map(String::as_str),
            Some("bar")
        );
    }

    #[test]
    fn rejects_port_conflict_between_enabled_services() {
        let stack = Stack {
            name: "dev".into(),
            services: vec![
                Service {
                    id: "a".into(),
                    display_name: "A".into(),
                    kind: ServiceKind::WebServer,
                    enabled: true,
                    ports: vec![PortSpec {
                        port: 80,
                        protocol: PortProtocol::Tcp,
                        label: None,
                    }],
                    process: Some(ProcessSpec {
                        start: vec!["x".into()],
                        working_dir: None,
                        env: BTreeMap::new(),
                        pid_file: None,
                    }),
                    management: None,
                    runtime: None,
                },
                Service {
                    id: "b".into(),
                    display_name: "B".into(),
                    kind: ServiceKind::WebServer,
                    enabled: true,
                    ports: vec![PortSpec {
                        port: 80,
                        protocol: PortProtocol::Tcp,
                        label: None,
                    }],
                    process: Some(ProcessSpec {
                        start: vec!["x".into()],
                        working_dir: None,
                        env: BTreeMap::new(),
                        pid_file: None,
                    }),
                    management: None,
                    runtime: None,
                },
            ],
        };
        let err = stack.validate().unwrap_err();
        assert!(err.to_string().contains("port conflict"), "{err}");
        // disabled services may shadow ports
        let mut disabled = stack.clone();
        disabled.services[1].enabled = false;
        disabled.services[1].process = None;
        assert!(disabled.validate().is_ok());
    }

    #[test]
    fn enabled_service_requires_process() {
        let stack = Stack {
            name: "dev".into(),
            services: vec![Service {
                id: "a".into(),
                display_name: "A".into(),
                kind: ServiceKind::Tool,
                enabled: true,
                ports: vec![],
                process: None,
                management: None,
                runtime: None,
            }],
        };
        assert!(matches!(
            stack.validate(),
            Err(CoreError::EnabledWithoutProcess { .. })
        ));
    }

    #[test]
    fn rejects_invalid_and_duplicate_ids() {
        let make = |id: &str| Service {
            id: id.to_string(),
            display_name: "X".into(),
            kind: ServiceKind::Tool,
            enabled: false,
            ports: vec![],
            process: None,
            management: None,
            runtime: None,
        };
        let bad = Stack {
            name: "s".into(),
            services: vec![make("Bad-Id")],
        };
        assert!(matches!(
            bad.validate(),
            Err(CoreError::InvalidServiceId { .. })
        ));
        let dup = Stack {
            name: "s".into(),
            services: vec![make("a"), make("a")],
        };
        assert!(matches!(
            dup.validate(),
            Err(CoreError::DuplicateServiceId { .. })
        ));
    }

    #[test]
    fn rejects_bad_toml_and_reports_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.toml");
        std::fs::write(&path, "[stack\nname = nope").unwrap();
        let err = Stack::load(&path).unwrap_err();
        assert!(err.to_string().contains("broken.toml"), "{err}");
    }

    #[test]
    fn save_is_transactional_and_makes_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_sample(dir.path());

        let mut stack = Stack::load(&path).unwrap();
        stack.name = "renamed".into();
        stack.save(&path).unwrap();

        let reloaded = Stack::load(&path).unwrap();
        assert_eq!(reloaded.name, "renamed");

        let entries: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert!(
            entries
                .iter()
                .any(|n| n.starts_with("langowanserver.toml.bak-")),
            "{entries:?}"
        );
        assert!(!entries.iter().any(|n| n.contains(".tmp-")), "{entries:?}");
    }

    #[test]
    fn roundtrip_through_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stack.toml");
        let stack = Stack {
            name: "ci".into(),
            services: vec![Service {
                id: "one".into(),
                display_name: "One".into(),
                kind: ServiceKind::Cache,
                enabled: false,
                ports: vec![PortSpec {
                    port: 11211,
                    protocol: PortProtocol::Tcp,
                    label: None,
                }],
                process: None,
                management: None,
                runtime: None,
            }],
        };
        stack.save(&path).unwrap();
        let back = Stack::load(&path).unwrap();
        assert_eq!(back, stack);
    }

    #[test]
    fn management_and_runtime_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stack.toml");
        let text = r#"
[stack]
name = "native-stack"

[service.apache]
display_name = "Apache 2.4"
kind = "web-server"
enabled = false
runtime = "apache"
management = "native"

[service.apache.process]
start = ["apache", "-k", "runservice"]
"#;
        fs::write(&path, text).unwrap();
        let stack = Stack::load(&path).unwrap();
        let apache = stack.service("apache").unwrap();
        assert_eq!(apache.management, Some(ManagementMode::Native));
        assert_eq!(apache.runtime.as_deref(), Some("apache"));
        stack.save(&path).unwrap();
        let back = Stack::load(&path).unwrap();
        assert_eq!(back, stack);
        // default (missing fields) stays plain-mode for old stack files
        let legacy = r#"
[stack]
name = "legacy"

[service.old]
display_name = "Old"
kind = "tool"
enabled = false

[service.old.process]
start = ["sleep", "1"]
"#;
        let path2 = dir.path().join("legacy.toml");
        fs::write(&path2, legacy).unwrap();
        let stack2 = Stack::load(&path2).unwrap();
        let old = stack2.service("old").unwrap();
        assert_eq!(old.management, None);
        assert_eq!(old.runtime, None);
    }

    #[test]
    fn invalid_runtime_id_is_rejected() {
        let stack = Stack {
            name: "s".into(),
            services: vec![Service {
                id: "db".into(),
                display_name: "DB".into(),
                kind: ServiceKind::Database,
                enabled: false,
                ports: vec![],
                process: None,
                management: Some(ManagementMode::Native),
                runtime: Some("Not A Runtime".into()),
            }],
        };
        assert!(matches!(
            stack.validate(),
            Err(CoreError::InvalidRuntimeId { .. })
        ));
    }
}
