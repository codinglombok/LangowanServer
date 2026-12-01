//! macOS: launchd **user agents** (scope 2 of the M2 prompt) — plists under
//! `~/Library/LaunchAgents`, no root, no system-level daemons (the "why" is
//! ADR-0006: v0.x controls per-user dev stacks; system daemons need root,
//! a much harder uninstall story, and cannot be tested safely).
//!
//! Lifecycle: `launchctl bootstrap/bootout` (install/uninstall), `kickstart`
//! (start), `kill` (stop: SIGTERM → bounded wait → SIGKILL with the
//! caller-configurable timeout). State comes from `launchctl print` output.
//!
//! Pure builders/parsers compile everywhere for unit tests; the shelling-out
//! ops are `#[cfg(target_os = "macos")]`.

use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
use langowanserver_core::service::ServiceState;
use langowanserver_core::stack::Service;

use crate::{Result, ServicesError};

/// Reverse-DNS label prefix (canonical repo home: github.com/codinglombok).
pub const LABEL_PREFIX: &str = "io.github.codinglombok.langowanserver.";

/// launchd label for a service id.
pub fn launchd_label(id: &str) -> String {
    format!("{LABEL_PREFIX}{id}")
}

/// Plist path: `<home>/Library/LaunchAgents/<label>.plist`.
pub fn plist_path(home: &Path, id: &str) -> PathBuf {
    home.join("Library")
        .join("LaunchAgents")
        .join(format!("{}.plist", launchd_label(id)))
}

// ---------------------------------------------------------------------------
// Plist generation (pure — tested on every platform)
// ---------------------------------------------------------------------------

/// Escape a string for XML text content (`<`, `>`, `&`).
pub fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Build a LaunchAgent plist. `RunAtLoad`/`KeepAlive` stay false: the user
/// (or LangowanServer) decides when the service runs — launchd is the
/// registrar and babysitter, not an autostart surprise.
pub fn build_plist(service: &Service, run_dir: &Path) -> Result<String> {
    let Some(spec) = &service.process else {
        return Err(ServicesError::NoProcessSpec {
            id: service.id.clone(),
        });
    };
    match spec.start.first() {
        None => return Err(ServicesError::EmptyCommand),
        Some(program) if program.trim().is_empty() => return Err(ServicesError::EmptyCommand),
        _ => {}
    }
    let log_path = run_dir.join(format!("{}.log", service.id));
    let mut plist = String::new();
    plist.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    plist.push_str("<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n");
    plist.push_str("<plist version=\"1.0\">\n<dict>\n");
    plist.push_str(&format!(
        "  <key>Label</key><string>{}</string>\n",
        xml_escape(&launchd_label(&service.id))
    ));
    plist.push_str("  <key>ProgramArguments</key>\n  <array>\n");
    for arg in &spec.start {
        plist.push_str(&format!("    <string>{}</string>\n", xml_escape(arg)));
    }
    plist.push_str("  </array>\n");
    if let Some(dir) = &spec.working_dir {
        plist.push_str(&format!(
            "  <key>WorkingDirectory</key><string>{}</string>\n",
            xml_escape(&dir.display().to_string())
        ));
    }
    plist.push_str("  <key>RunAtLoad</key><false/>\n");
    plist.push_str("  <key>KeepAlive</key><false/>\n");
    plist.push_str(&format!(
        "  <key>StandardOutPath</key><string>{}</string>\n",
        xml_escape(&log_path.display().to_string())
    ));
    plist.push_str(&format!(
        "  <key>StandardErrorPath</key><string>{}</string>\n",
        xml_escape(&log_path.display().to_string())
    ));
    plist.push_str("</dict>\n</plist>\n");
    Ok(plist)
}

// ---------------------------------------------------------------------------
// launchctl print parsing (pure — tested on every platform)
// ---------------------------------------------------------------------------

/// What `launchctl print gui/<uid>/<label>` says about the service state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchdState {
    Running,
    Waiting,
    NotRunning,
}

/// Parse the `state = <word>` line of `launchctl print` output.
pub fn parse_launchctl_print(text: &str) -> Option<LaunchdState> {
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("state =") {
            return match rest.trim() {
                "running" => Some(LaunchdState::Running),
                "waiting" => Some(LaunchdState::Waiting),
                "not running" => Some(LaunchdState::NotRunning),
                _ => Some(LaunchdState::NotRunning),
            };
        }
    }
    None
}

/// Parse `id -u` output ("501\n").
pub fn parse_uid(text: &str) -> Option<u32> {
    text.trim().parse::<u32>().ok()
}

// ---------------------------------------------------------------------------
// Live launchctl operations (macOS only)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod ops {
    use super::*;
    use std::process::Command;
    use std::time::{Duration, Instant};

    /// Poll cadence for state waits.
    pub(super) const POLL_INTERVAL: Duration = Duration::from_millis(150);
    /// Extra wait after SIGKILL before declaring the stop failed.
    pub(super) const FORCE_KILL_GRACE: Duration = Duration::from_secs(2);
    /// How long `launchctl kickstart` may take before reporting the observed
    /// (transitional) state.
    pub(super) const START_POLL_SECS: u64 = 15;

    fn home_dir() -> Result<PathBuf> {
        match std::env::var("HOME") {
            Ok(home) if !home.trim().is_empty() => Ok(PathBuf::from(home)),
            _ => Err(ServicesError::Internal("$HOME is not set".to_string())),
        }
    }

    fn current_uid() -> Result<u32> {
        let output = Command::new("id").arg("-u").output().map_err(|source| {
            ServicesError::ExternalTool {
                tool: "id -u".to_string(),
                detail: source.to_string(),
            }
        })?;
        parse_uid(&String::from_utf8_lossy(&output.stdout))
            .ok_or_else(|| ServicesError::Internal("`id -u` output not numeric".to_string()))
    }

    /// Run `launchctl <args>`; errors carry the tool name + stderr.
    fn launchctl(args: &[&str]) -> Result<String> {
        let output = Command::new("launchctl")
            .args(args)
            .output()
            .map_err(|source| ServicesError::ExternalTool {
                tool: "launchctl".to_string(),
                detail: source.to_string(),
            })?;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        if output.status.success() {
            Ok(stdout)
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(ServicesError::ExternalTool {
                tool: format!("launchctl {}", args.join(" ")),
                detail: stderr.trim().to_string(),
            })
        }
    }

    fn target(uid: u32, service: &Service) -> String {
        format!("gui/{uid}/{}", launchd_label(&service.id))
    }

    fn state_of(service: &Service) -> Result<Option<LaunchdState>> {
        if !is_installed(service)? {
            return Ok(None);
        }
        let uid = current_uid()?;
        let out = launchctl(&["print", &target(uid, service)])?;
        Ok(parse_launchctl_print(&out))
    }

    pub(crate) fn is_installed(service: &Service) -> Result<bool> {
        let home = home_dir()?;
        Ok(plist_path(&home, &service.id).is_file())
    }

    pub(crate) fn install(service: &Service, run_dir: &Path) -> Result<()> {
        let plist = crate::native::macos::build_plist(service, run_dir)?;
        let home = home_dir()?;
        let path = plist_path(&home, &service.id);
        std::fs::create_dir_all(
            path.parent()
                .ok_or_else(|| ServicesError::Internal("plist path has no parent".to_string()))?,
        )
        .map_err(|source| ServicesError::InstallFileIo {
            path: path.display().to_string(),
            source,
        })?;
        std::fs::write(&path, plist).map_err(|source| ServicesError::InstallFileIo {
            path: path.display().to_string(),
            source,
        })?;
        let uid = current_uid()?;
        launchctl(&[
            "bootstrap",
            &format!("gui/{uid}"),
            &path.display().to_string(),
        ])?;
        Ok(())
    }

    pub(crate) fn uninstall(service: &Service) -> Result<()> {
        let home = home_dir()?;
        let path = plist_path(&home, &service.id);
        // bootout may fail when the agent is not bootstrapped — file removal
        // is the authority; tolerate and continue.
        if let Ok(uid) = current_uid() {
            let _ = launchctl(&["bootout", &target(uid, service)]);
        }
        std::fs::remove_file(&path).map_err(|source| ServicesError::InstallFileIo {
            path: path.display().to_string(),
            source,
        })?;
        Ok(())
    }

    pub(crate) fn query_state(service: &Service) -> Result<ServiceState> {
        match state_of(service)? {
            None => Ok(ServiceState::Unknown), // not installed
            Some(LaunchdState::Running) => Ok(ServiceState::Running),
            Some(LaunchdState::Waiting) | Some(LaunchdState::NotRunning) => {
                Ok(ServiceState::Stopped)
            }
        }
    }

    pub(crate) fn start(service: &Service) -> Result<ServiceState> {
        if !is_installed(service)? {
            return Err(ServicesError::NotInstalled {
                id: service.id.clone(),
            });
        }
        if query_state(service)? == ServiceState::Running {
            return Err(ServicesError::AlreadyRunning {
                id: service.id.clone(),
            });
        }
        let uid = current_uid()?;
        launchctl(&["kickstart", &target(uid, service)])?;
        let deadline = Instant::now() + Duration::from_secs(START_POLL_SECS);
        loop {
            match state_of(service)? {
                Some(LaunchdState::Running) => return Ok(ServiceState::Running),
                _ => {}
            }
            if Instant::now() >= deadline {
                return Ok(ServiceState::Starting);
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    pub(crate) fn stop(service: &Service, timeout: Duration) -> Result<ServiceState> {
        if !is_installed(service)? {
            return Err(ServicesError::NotInstalled {
                id: service.id.clone(),
            });
        }
        match state_of(service)? {
            None => {
                return Err(ServicesError::NotInstalled {
                    id: service.id.clone(),
                })
            }
            Some(LaunchdState::Waiting) | Some(LaunchdState::NotRunning) => {
                return Err(ServicesError::NotRunning {
                    id: service.id.clone(),
                })
            }
            Some(LaunchdState::Running) => {}
        }
        let uid = current_uid()?;
        // Graceful: SIGTERM (scope 5), then the bounded wait, then SIGKILL.
        launchctl(&["kill", "TERM", &target(uid, service)])?;
        let deadline = Instant::now() + timeout;
        loop {
            if state_of(service)? != Some(LaunchdState::Running) {
                return Ok(ServiceState::Stopped);
            }
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        launchctl(&["kill", "KILL", &target(uid, service)])?;
        let deadline = Instant::now() + FORCE_KILL_GRACE;
        loop {
            if state_of(service)? != Some(LaunchdState::Running) {
                return Ok(ServiceState::Stopped);
            }
            if Instant::now() >= deadline {
                return Err(ServicesError::ForceKillFailed {
                    id: service.id.clone(),
                });
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use ops::{install, is_installed, query_state, start, stop, uninstall};

#[cfg(test)]
mod tests {
    use super::*;
    use langowanserver_core::service::ServiceKind;
    use langowanserver_core::stack::{ManagementMode, ProcessSpec};
    use std::collections::BTreeMap;

    fn apache_service() -> Service {
        Service {
            id: "apache".to_string(),
            display_name: "Apache HTTP Server".to_string(),
            kind: ServiceKind::WebServer,
            enabled: true,
            ports: vec![],
            process: Some(ProcessSpec {
                start: vec![
                    "/opt/httpd/bin/httpd".to_string(),
                    "-k".to_string(),
                    "runservice".to_string(),
                ],
                working_dir: None,
                env: BTreeMap::new(),
                pid_file: None,
            }),
            management: Some(ManagementMode::Native),
            runtime: Some("apache".to_string()),
        }
    }

    #[test]
    fn label_and_plist_path_convention() {
        assert_eq!(
            launchd_label("apache"),
            "io.github.codinglombok.langowanserver.apache"
        );
        assert_eq!(
            plist_path(Path::new("/Users/dev"), "apache"),
            PathBuf::from(
                "/Users/dev/Library/LaunchAgents/io.github.codinglombok.langowanserver.apache.plist"
            )
        );
    }

    #[test]
    fn plist_contains_expected_keys() {
        let plist = build_plist(&apache_service(), Path::new("/Users/dev/run")).unwrap();
        assert!(plist.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(plist.contains(
            "<key>Label</key><string>io.github.codinglombok.langowanserver.apache</string>"
        ));
        assert!(plist.contains("<key>ProgramArguments</key>"));
        assert!(plist.contains("<string>/opt/httpd/bin/httpd</string>"));
        assert!(plist.contains("<string>-k</string>"));
        assert!(plist.contains("<key>RunAtLoad</key><false/>"));
        assert!(plist.contains("<key>KeepAlive</key><false/>"));
        assert!(
            plist.contains("<key>StandardOutPath</key><string>/Users/dev/run/apache.log</string>")
        );
        assert!(plist.ends_with("</dict>\n</plist>\n"));
    }

    #[test]
    fn plist_escapes_xml_specials() {
        let mut service = apache_service();
        service.display_name = "A <b> & \"weird\" name".into();
        if let Some(spec) = service.process.as_mut() {
            spec.start = vec!["/opt/a&b/httpd<1>".into()];
        }
        let plist = build_plist(&service, Path::new("/tmp/run")).unwrap();
        assert!(
            plist.contains("<string>/opt/a&amp;b/httpd&lt;1&gt;</string>"),
            "{plist}"
        );
    }

    #[test]
    fn plist_requires_a_process_definition() {
        let mut service = apache_service();
        service.process = None;
        assert!(matches!(
            build_plist(&service, Path::new("/tmp")),
            Err(ServicesError::NoProcessSpec { .. })
        ));
    }

    #[test]
    fn launchctl_print_states_are_parsed() {
        let fixture = "io.github.codinglombok.langowanserver.apache => {
	program = /opt/httpd/bin/httpd
	state = running
	pid = 4711
}";
        assert_eq!(parse_launchctl_print(fixture), Some(LaunchdState::Running));
        let waiting = fixture.replace("running", "waiting");
        assert_eq!(parse_launchctl_print(&waiting), Some(LaunchdState::Waiting));
        let not_running = fixture.replace("running", "not running");
        assert_eq!(
            parse_launchctl_print(&not_running),
            Some(LaunchdState::NotRunning)
        );
        assert_eq!(parse_launchctl_print("no state line"), None);
    }

    #[test]
    fn uid_output_is_parsed() {
        assert_eq!(parse_uid("501\n"), Some(501));
        assert_eq!(parse_uid(" 0 "), Some(0));
        assert_eq!(parse_uid("n/a"), None);
    }
}
