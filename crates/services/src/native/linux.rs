//! Linux: systemd **user** units (scope 3 of the M2 prompt) plus the honest
//! plain-process fallback when systemd is absent (containers, WSL1, WSL2
//! without `systemd=true`).
//!
//! Unit files live in `~/.config/systemd/user/langowanserver-<id>.service`
//! (no root required — dev stacks are per-user, see ADR-0006). Lifecycle
//! signals go through `systemctl --user`; graceful stop is implemented here
//! as SIGTERM (cgroup-wide, via `systemctl kill`) → bounded wait → SIGKILL
//! with the caller-configurable timeout, mirroring plain-process semantics.
//!
//! Everything here that shells out is `#[cfg(target_os = "linux")]`; the
//! pure builders/parsers are compiled everywhere so CI unit-tests them on
//! Linux. The live systemd path is exercised in CI only when the runner has
//! a usable systemd user session (`systemd_user_available`).

use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

use langowanserver_core::service::ServiceState;
use langowanserver_core::stack::{ProcessSpec, Service};

use crate::{Result, ServicesError};

/// Poll cadence for state waits.
#[cfg(target_os = "linux")]
pub(crate) const POLL_INTERVAL: Duration = Duration::from_millis(150);
/// Extra wait after SIGKILL before declaring the stop failed.
#[cfg(target_os = "linux")]
pub(crate) const FORCE_KILL_GRACE: Duration = Duration::from_secs(2);
/// How long `systemctl --user start` may take before we report the observed
/// (transitional) state.
#[cfg(target_os = "linux")]
pub(crate) const START_POLL_SECS: u64 = 15;

/// Prefix of every unit this project installs (mirrors the SCM prefix).
pub const UNIT_PREFIX: &str = "langowanserver-";

/// Unit file name for a service id: `langowanserver-apache.service`.
pub fn unit_file_name(id: &str) -> String {
    format!("{UNIT_PREFIX}{id}.service")
}

/// User-unit path: `<home>/.config/systemd/user/<unit>`.
pub fn unit_path(home: &Path, id: &str) -> PathBuf {
    home.join(".config")
        .join("systemd")
        .join("user")
        .join(unit_file_name(id))
}

/// `LANGOWANSERVER_FORCE_PLAIN=1` forces the plain-process fallback even on
/// a systemd host (documented escape hatch; also used by tests).
pub fn force_plain() -> bool {
    std::env::var("LANGOWANSERVER_FORCE_PLAIN")
        .map(|v| v.trim() == "1")
        .unwrap_or(false)
}

/// `true` when a usable systemd **user** session exists: `/run/systemd/system`
/// present, `XDG_RUNTIME_DIR` set, and `systemctl --user is-system-running`
/// exits 0 (running) or 1 (degraded — still functional). Containers and WSL1
/// fail the first check; WSL2 without systemd too; WSL2 with systemd passes.
pub fn systemd_user_available() -> bool {
    if force_plain() {
        return false;
    }
    if !Path::new("/run/systemd/system").is_dir() {
        return false;
    }
    if std::env::var("XDG_RUNTIME_DIR")
        .map(|v| v.trim().is_empty())
        .unwrap_or(true)
    {
        return false;
    }
    match std::process::Command::new("systemctl")
        .args(["--user", "is-system-running"])
        .status()
    {
        Ok(status) => matches!(status.code(), Some(0) | Some(1)),
        Err(_) => false,
    }
}

// ---------------------------------------------------------------------------
// Unit-file generation (pure — tested on every platform)
// ---------------------------------------------------------------------------

/// Quote one argv element for a systemd `ExecStart` line:
/// `%` is doubled (specifiers), words with whitespace/quotes/`;`/`#`/`\`
/// are double-quoted with `\` and `"` escaped inside.
pub fn systemd_quote_arg(arg: &str) -> String {
    let escaped = arg.replace('%', "%%");
    let needs_quotes = escaped.is_empty()
        || escaped
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | ';' | '#' | '\\'));
    if needs_quotes {
        format!("\"{}\"", escaped.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        escaped
    }
}

/// Full `ExecStart=` value from the stack-file argument vector.
pub fn exec_start_value(start: &[String]) -> String {
    start
        .iter()
        .map(|arg| systemd_quote_arg(arg))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Build the user unit for `service`. Requires a process definition (the
/// native controller manages *registered programs*, not abstract services).
pub fn build_unit(service: &Service, run_dir: &Path) -> Result<String> {
    let Some(spec) = &service.process else {
        return Err(ServicesError::NoProcessSpec {
            id: service.id.clone(),
        });
    };
    validate_argv(spec)?;
    let log_path = run_dir.join(format!("{}.log", service.id));
    let mut unit = String::new();
    unit.push_str("[Unit]\n");
    unit.push_str(&format!("Description={}\n", service.display_name));
    unit.push_str("\n[Service]\n");
    unit.push_str("Type=simple\n");
    unit.push_str(&format!("ExecStart={}\n", exec_start_value(&spec.start)));
    if let Some(dir) = &spec.working_dir {
        unit.push_str(&format!("WorkingDirectory={}\n", dir.display()));
    }
    for (key, value) in &spec.env {
        unit.push_str(&format!(
            "Environment=\"{}={}\" \n",
            key.replace(['"', '\\'], ""),
            value.replace(['"', '\\'], "")
        ));
    }
    unit.push_str(&format!("StandardOutput=append:{}\n", log_path.display()));
    unit.push_str(&format!("StandardError=append:{}\n", log_path.display()));
    // systemd's own TERM→KILL bound inside the unit; the controller keeps an
    // independent, caller-configurable window on top (scope 5).
    unit.push_str("TimeoutStopSec=45\n");
    unit.push_str("\n[Install]\n");
    unit.push_str("WantedBy=default.target\n");
    Ok(unit)
}

fn validate_argv(spec: &ProcessSpec) -> Result<()> {
    match spec.start.first() {
        None => Err(ServicesError::EmptyCommand),
        Some(program) if program.trim().is_empty() => Err(ServicesError::EmptyCommand),
        Some(_) => Ok(()),
    }
}

/// Map `systemctl --user is-active` output to a [`ServiceState`].
pub fn parse_is_active_output(text: &str) -> ServiceState {
    match text.trim() {
        "active" => ServiceState::Running,
        "activating" => ServiceState::Starting,
        "deactivating" => ServiceState::Stopping,
        "inactive" => ServiceState::Stopped,
        "failed" => ServiceState::Crashed,
        _ => ServiceState::Unknown,
    }
}

// ---------------------------------------------------------------------------
// Live systemd operations (Linux only)
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
mod ops {
    use super::*;
    use std::process::Command;

    pub(crate) fn home_dir() -> Result<PathBuf> {
        match std::env::var("HOME") {
            Ok(home) if !home.trim().is_empty() => Ok(PathBuf::from(home)),
            _ => Err(ServicesError::Internal("$HOME is not set".to_string())),
        }
    }

    /// Run `systemctl --user <args>` and return its stdout (with stderr
    /// carried in the error when the call fails).
    pub(crate) fn systemctl(args: &[&str]) -> Result<String> {
        let output = Command::new("systemctl")
            .arg("--user")
            .args(args)
            .output()
            .map_err(|source| ServicesError::ExternalTool {
                tool: "systemctl".to_string(),
                detail: source.to_string(),
            })?;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        if output.status.success() {
            Ok(stdout)
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(ServicesError::ExternalTool {
                tool: format!("systemctl --user {}", args.join(" ")),
                detail: stderr.trim().to_string(),
            })
        }
    }

    pub(crate) fn unit_installed(service: &Service) -> Result<bool> {
        let home = home_dir()?;
        Ok(unit_path(&home, &service.id).is_file())
    }

    pub(crate) fn is_installed(service: &Service) -> Result<bool> {
        unit_installed(service)
    }

    pub(crate) fn install(service: &Service, run_dir: &Path) -> Result<()> {
        let unit = crate::native::linux::build_unit(service, run_dir)?;
        let home = home_dir()?;
        let path = unit_path(&home, &service.id);
        std::fs::create_dir_all(
            path.parent()
                .ok_or_else(|| ServicesError::Internal("unit path has no parent".to_string()))?,
        )
        .map_err(|source| ServicesError::InstallFileIo {
            path: path.display().to_string(),
            source,
        })?;
        std::fs::write(&path, unit).map_err(|source| ServicesError::InstallFileIo {
            path: path.display().to_string(),
            source,
        })?;
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", "--quiet", &unit_file_name(&service.id)])?;
        Ok(())
    }

    pub(crate) fn uninstall(service: &Service) -> Result<()> {
        let home = home_dir()?;
        let path = unit_path(&home, &service.id);
        // disable may fail when the unit is gone already — the removal of
        // the file below is the authority; keep going either way.
        let _ = systemctl(&["disable", "--now", &unit_file_name(&service.id)]);
        std::fs::remove_file(&path).map_err(|source| ServicesError::InstallFileIo {
            path: path.display().to_string(),
            source,
        })?;
        systemctl(&["daemon-reload"])?;
        Ok(())
    }

    pub(crate) fn query_state(service: &Service) -> Result<ServiceState> {
        if !unit_installed(service)? {
            return Ok(ServiceState::Unknown); // not installed
        }
        let out = systemctl(&["is-active", &unit_file_name(&service.id)])?;
        Ok(crate::native::linux::parse_is_active_output(&out))
    }

    pub(crate) fn start(service: &Service) -> Result<ServiceState> {
        systemctl(&["start", &unit_file_name(&service.id)])?;
        poll_state(
            &unit_file_name(&service.id),
            ServiceState::Running,
            START_POLL_SECS,
        )
    }

    pub(crate) fn stop(service: &Service, timeout: Duration) -> Result<ServiceState> {
        let unit = unit_file_name(&service.id);
        if !unit_installed(service)? {
            return Err(ServicesError::NotInstalled {
                id: service.id.clone(),
            });
        }
        match query_state(service)? {
            ServiceState::Stopped => {
                return Err(ServicesError::NotRunning {
                    id: service.id.clone(),
                })
            }
            ServiceState::Unknown => {
                return Err(ServicesError::NotRunning {
                    id: service.id.clone(),
                })
            }
            _ => {}
        }
        // Graceful: cgroup-wide SIGTERM through systemd (scope 5).
        systemctl(&["kill", "--signal=SIGTERM", "--kill-whom=all", &unit])?;
        if poll_state(&unit, ServiceState::Stopped, timeout.as_secs())? != ServiceState::Stopped {
            // Bounded fallback: SIGKILL, then the post-kill grace window.
            systemctl(&["kill", "--signal=SIGKILL", "--kill-whom=all", &unit])?;
            if poll_state(&unit, ServiceState::Stopped, FORCE_KILL_GRACE.as_secs())?
                != ServiceState::Stopped
            {
                return Err(ServicesError::ForceKillFailed {
                    id: service.id.clone(),
                });
            }
        }
        Ok(ServiceState::Stopped)
    }

    /// Poll `is-active` until it reports `target` or `secs` elapse; returns
    /// the last observed state.
    fn poll_state(unit: &str, target: ServiceState, secs: u64) -> Result<ServiceState> {
        let deadline = Instant::now() + Duration::from_secs(secs);
        loop {
            let out = systemctl(&["is-active", unit])?;
            let observed = crate::native::linux::parse_is_active_output(&out);
            if observed == target || Instant::now() >= deadline {
                return Ok(observed);
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) use ops::{install, is_installed, query_state, start, stop, uninstall};

// (non-Linux builds compile only the pure parts above)

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn apache_service() -> Service {
        let mut env = BTreeMap::new();
        env.insert("FOO".to_string(), "bar baz".to_string());
        Service {
            id: "apache".to_string(),
            display_name: "Apache HTTP Server".to_string(),
            kind: langowanserver_core::service::ServiceKind::WebServer,
            enabled: true,
            ports: vec![],
            process: Some(ProcessSpec {
                start: [
                    "/opt/httpd/bin/httpd".to_string(),
                    "-k".to_string(),
                    "runservice".to_string(),
                ]
                .into_iter()
                .collect(),
                working_dir: Some(PathBuf::from("/opt/httpd")),
                env,
                pid_file: None,
            }),
            management: Some(langowanserver_core::stack::ManagementMode::Native),
            runtime: Some("apache".to_string()),
        }
    }

    #[test]
    fn quoting_keeps_plain_words_bare() {
        assert_eq!(systemd_quote_arg("apache"), "apache");
        assert_eq!(systemd_quote_arg("-k"), "-k");
        assert_eq!(systemd_quote_arg("runservice"), "runservice");
        assert_eq!(systemd_quote_arg("100%ready"), "100%%ready");
        assert_eq!(systemd_quote_arg(""), "\"\"");
    }

    #[test]
    fn quoting_wraps_and_escapes() {
        assert_eq!(
            systemd_quote_arg("/opt/my tools/httpd"),
            "\"/opt/my tools/httpd\""
        );
        assert_eq!(systemd_quote_arg("say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(systemd_quote_arg("a\\b"), "\"a\\\\b\"");
        assert_eq!(systemd_quote_arg("a b; rm"), "\"a b; rm\"");
    }

    #[test]
    fn unit_contains_expected_directives() {
        let run_dir = Path::new("/run/dir");
        let unit = build_unit(&apache_service(), run_dir).unwrap();
        assert!(unit.starts_with("[Unit]\nDescription=Apache HTTP Server\n"));
        assert!(unit.contains("Type=simple\n"));
        assert!(unit.contains("ExecStart=/opt/httpd/bin/httpd -k runservice\n"));
        assert!(unit.contains("WorkingDirectory=/opt/httpd\n"));
        assert!(unit.contains("Environment=\"FOO=bar baz\" \n"));
        assert!(unit.contains("StandardOutput=append:/run/dir/apache.log\n"));
        assert!(unit.contains("StandardError=append:/run/dir/apache.log\n"));
        assert!(unit.contains("TimeoutStopSec=45\n"));
        assert!(unit.ends_with("[Install]\nWantedBy=default.target\n"));
    }

    #[test]
    fn unit_quotes_paths_with_spaces() {
        let mut service = apache_service();
        if let Some(spec) = service.process.as_mut() {
            spec.start = vec!["/opt/my tools/httpd".to_string()];
            spec.working_dir = None;
            spec.env = BTreeMap::new();
        }
        let unit = build_unit(&service, Path::new("/tmp/run")).unwrap();
        assert!(
            unit.contains("ExecStart=\"/opt/my tools/httpd\"\n"),
            "{unit}"
        );
    }

    #[test]
    fn unit_requires_a_process_definition() {
        let mut service = apache_service();
        service.process = None;
        assert!(matches!(
            build_unit(&service, Path::new("/tmp")),
            Err(ServicesError::NoProcessSpec { .. })
        ));
    }

    #[test]
    fn unit_name_and_path_convention() {
        assert_eq!(unit_file_name("apache"), "langowanserver-apache.service");
        let home = Path::new("/home/dev");
        assert_eq!(
            unit_path(home, "apache"),
            PathBuf::from("/home/dev/.config/systemd/user/langowanserver-apache.service")
        );
    }

    #[test]
    fn is_active_words_map_to_states() {
        for (word, state) in [
            ("active", ServiceState::Running),
            ("activating", ServiceState::Starting),
            ("deactivating", ServiceState::Stopping),
            ("inactive\n", ServiceState::Stopped),
            ("failed", ServiceState::Crashed),
            ("garbage", ServiceState::Unknown),
        ] {
            assert_eq!(parse_is_active_output(word), state, "{word}");
        }
    }
}
