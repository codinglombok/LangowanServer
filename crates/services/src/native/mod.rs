//! Real per-OS service control (M2): one [`NativeServiceController`] behind
//! the existing [`ServiceController`](crate::ServiceController) trait plus a
//! native install/uninstall lifecycle ([`NativeServiceLifecycle`], defined in
//! the crate root).
//!
//! | OS | Backend | Registration | Elevation |
//! | --- | --- | --- | --- |
//! | Windows | `windows-scm` | SCM via `sc.exe create/delete` (`langowanserver-<id>`) | UAC per action (PowerShell `Start-Process -Verb RunAs`) |
//! | macOS | `launchd` | LaunchAgent plist in `~/Library/LaunchAgents` | none (user scope) |
//! | Linux | `systemd` | user unit in `~/.config/systemd/user` | none (user scope) |
//! | Linux w/o systemd, other unix | `plain-fallback` | — (delegates to `PlainProcessController`) | — |
//!
//! PostgreSQL/MongoDB are explicitly deferred to M5 (tech_debt #21): the
//! controller refuses them with [`ServicesError::RuntimeDeferred`] and the
//! dashboard renders their cards disabled.
//!
//! `LANGOWANSERVER_FORCE_PLAIN=1` forces the plain fallback on every OS —
//! the documented escape hatch for hosts where the native backend should
//! not be touched (and for tests).

// The pure builders/parsers in the OS modules are unit-tested on every CI
// OS; on other targets they are intentionally not referenced by the runtime
// dispatch, so dead-code is expected (and allowed) there.
mod linux;
#[allow(dead_code)]
mod macos;
#[allow(dead_code)]
mod windows;

use std::sync::Arc;
use std::time::Duration;

use langowanserver_core::service::ServiceState;
use langowanserver_core::stack::Service;

use crate::events::EventLog;
use crate::plain::PlainProcessController;
use crate::{Result, ServiceController, ServicesError};

/// Runtimes whose native service control is deferred (M5, tech_debt #21).
pub const DEFERRED_RUNTIMES: &[&str] = &["postgresql", "mongodb"];

/// Which native backend this controller instance uses.
#[derive(Clone, Debug)]
enum Backend {
    /// Everything delegates to the plain process controller.
    PlainFallback { reason: &'static str },
    #[cfg(target_os = "linux")]
    Systemd,
    #[cfg(target_os = "macos")]
    Launchd,
    #[cfg(windows)]
    Scm,
}

fn select_backend() -> Backend {
    if linux::force_plain() {
        return Backend::PlainFallback {
            reason: "forced by LANGOWANSERVER_FORCE_PLAIN=1",
        };
    }
    #[cfg(windows)]
    {
        Backend::Scm
    }
    #[cfg(target_os = "macos")]
    {
        Backend::Launchd
    }
    #[cfg(target_os = "linux")]
    {
        if linux::systemd_user_available() {
            Backend::Systemd
        } else {
            Backend::PlainFallback {
                reason: "no usable systemd user session (container, WSL1, …)",
            }
        }
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        Backend::PlainFallback {
            reason: "no native service backend for this OS",
        }
    }
}

/// Controller for services declared with `management = "native"`.
pub struct NativeServiceController {
    backend: Backend,
    /// Plain-process delegate (fallback backend and shared run-dir state).
    plain: PlainProcessController,
    events: Option<Arc<EventLog>>,
}

impl NativeServiceController {
    /// Build with automatic backend selection.
    pub fn new(run_dir: impl Into<std::path::PathBuf>) -> Self {
        Self::build(select_backend(), run_dir.into(), None)
    }

    /// Build with an explicit plain fallback (tests, or callers that resolved
    /// `LANGOWANSERVER_FORCE_PLAIN` themselves).
    pub fn new_fallback(run_dir: impl Into<std::path::PathBuf>, reason: &'static str) -> Self {
        Self::build(Backend::PlainFallback { reason }, run_dir.into(), None)
    }

    /// Build with service-action recording into the shared event log.
    pub fn with_event_log(run_dir: impl Into<std::path::PathBuf>, events: Arc<EventLog>) -> Self {
        Self::build(select_backend(), run_dir.into(), Some(events))
    }

    fn build(backend: Backend, run_dir: std::path::PathBuf, events: Option<Arc<EventLog>>) -> Self {
        Self {
            plain: PlainProcessController::new(run_dir),
            backend,
            events,
        }
    }

    /// The backend label used in service-event lines.
    pub fn backend_label(&self) -> &'static str {
        match &self.backend {
            Backend::PlainFallback { .. } => "plain-fallback",
            #[cfg(target_os = "linux")]
            Backend::Systemd => "systemd",
            #[cfg(target_os = "macos")]
            Backend::Launchd => "launchd",
            #[cfg(windows)]
            Backend::Scm => "windows-scm",
        }
    }

    /// Why the plain fallback is active (always populated for it).
    pub fn fallback_reason(&self) -> Option<&'static str> {
        match &self.backend {
            Backend::PlainFallback { reason } => Some(reason),
            _ => None,
        }
    }

    /// Refuse runtimes whose native control lands in M5 (tech_debt #21).
    fn guard_deferred_runtime(&self, service: &Service) -> Result<()> {
        if let Some(runtime) = &service.runtime {
            if DEFERRED_RUNTIMES.contains(&runtime.to_lowercase().as_str()) {
                return Err(ServicesError::RuntimeDeferred {
                    runtime: runtime.clone(),
                });
            }
        }
        Ok(())
    }

    fn record(&self, service: &Service, action: &str, outcome: &Result<impl std::fmt::Debug>) {
        if let Some(log) = &self.events {
            let (state, detail) = match outcome {
                Ok(value) => ("ok", format!("{value:?}")),
                Err(err) => ("error", err.to_string()),
            };
            log.record(crate::events::ServiceEvent::now(
                service.id.clone(),
                action,
                self.backend_label(),
                state,
                detail,
            ));
        }
    }
}

impl ServiceController for NativeServiceController {
    fn state(&self, service: &Service) -> Result<ServiceState> {
        self.guard_deferred_runtime(service)?;
        match &self.backend {
            Backend::PlainFallback { .. } => self.plain.state(service),
            #[cfg(target_os = "linux")]
            Backend::Systemd => linux::query_state(service),
            #[cfg(target_os = "macos")]
            Backend::Launchd => macos::query_state(service),
            #[cfg(windows)]
            Backend::Scm => windows::query_portable_state(service),
        }
    }

    fn start(&self, service: &Service) -> Result<ServiceState> {
        self.guard_deferred_runtime(service)?;
        let result = match &self.backend {
            Backend::PlainFallback { .. } => self.plain.start(service),
            #[cfg(target_os = "linux")]
            Backend::Systemd => linux::start(service),
            #[cfg(target_os = "macos")]
            Backend::Launchd => macos::start(service),
            #[cfg(windows)]
            Backend::Scm => windows::start(service),
        };
        self.record(service, "start", &result);
        result
    }

    fn stop(&self, service: &Service, timeout: Duration) -> Result<ServiceState> {
        self.guard_deferred_runtime(service)?;
        let result = match &self.backend {
            Backend::PlainFallback { .. } => self.plain.stop(service, timeout),
            #[cfg(target_os = "linux")]
            Backend::Systemd => linux::stop(service, timeout),
            #[cfg(target_os = "macos")]
            Backend::Launchd => macos::stop(service, timeout),
            #[cfg(windows)]
            Backend::Scm => windows::stop(service, timeout),
        };
        self.record(service, "stop", &result);
        result
    }
}

/// Install/uninstall a service as a *registered* OS service. Only the native
/// backends implement this meaningfully; the plain fallback answers with an
/// explicit [`ServicesError::NoNativeBackend`] (no silent pretending).
pub trait NativeServiceLifecycle {
    /// Register `service` with the OS backend (SCM / launchd / systemd user).
    /// Returns the state right after registration (`Stopped`).
    fn install(&self, service: &Service) -> Result<ServiceState>;

    /// Remove the registration. Returns the state afterwards (`Unknown` —
    /// the service no longer exists to have a state).
    fn uninstall(&self, service: &Service) -> Result<ServiceState>;

    /// Whether a registration currently exists.
    fn is_installed(&self, service: &Service) -> Result<bool>;
}

impl NativeServiceLifecycle for NativeServiceController {
    fn install(&self, service: &Service) -> Result<ServiceState> {
        self.guard_deferred_runtime(service)?;
        let result = match &self.backend {
            Backend::PlainFallback { reason } => Err(ServicesError::NoNativeBackend {
                id: service.id.clone(),
                reason: (*reason).to_string(),
            }),
            #[cfg(target_os = "linux")]
            Backend::Systemd => {
                linux::install(service, self.plain.run_dir())?;
                Ok(ServiceState::Stopped)
            }
            #[cfg(target_os = "macos")]
            Backend::Launchd => {
                macos::install(service, self.plain.run_dir())?;
                Ok(ServiceState::Stopped)
            }
            #[cfg(windows)]
            Backend::Scm => {
                windows::install(service)?;
                Ok(ServiceState::Stopped)
            }
        };
        self.record(service, "install", &result);
        result
    }

    fn uninstall(&self, service: &Service) -> Result<ServiceState> {
        self.guard_deferred_runtime(service)?;
        let result = match &self.backend {
            Backend::PlainFallback { reason } => Err(ServicesError::NoNativeBackend {
                id: service.id.clone(),
                reason: (*reason).to_string(),
            }),
            #[cfg(target_os = "linux")]
            Backend::Systemd => {
                linux::uninstall(service)?;
                Ok(ServiceState::Unknown)
            }
            #[cfg(target_os = "macos")]
            Backend::Launchd => {
                macos::uninstall(service)?;
                Ok(ServiceState::Unknown)
            }
            #[cfg(windows)]
            Backend::Scm => {
                windows::uninstall(service)?;
                Ok(ServiceState::Unknown)
            }
        };
        self.record(service, "uninstall", &result);
        result
    }

    fn is_installed(&self, service: &Service) -> Result<bool> {
        self.guard_deferred_runtime(service)?;
        match &self.backend {
            Backend::PlainFallback { .. } => Ok(false),
            #[cfg(target_os = "linux")]
            Backend::Systemd => linux::is_installed(service),
            #[cfg(target_os = "macos")]
            Backend::Launchd => macos::is_installed(service),
            #[cfg(windows)]
            Backend::Scm => windows::is_installed(&windows::scm_service_name(&service.id)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use langowanserver_core::service::ServiceKind;
    use langowanserver_core::stack::{ManagementMode, ProcessSpec};
    use std::collections::BTreeMap;

    fn svc(id: &str, runtime: Option<&str>) -> Service {
        Service {
            id: id.to_string(),
            display_name: id.to_string(),
            kind: ServiceKind::Tool,
            enabled: true,
            ports: vec![],
            process: Some(ProcessSpec {
                start: vec!["sleep".to_string(), "60".to_string()],
                working_dir: None,
                env: BTreeMap::new(),
                pid_file: None,
            }),
            management: Some(ManagementMode::Native),
            runtime: runtime.map(|r| r.to_string()),
        }
    }

    #[test]
    #[cfg(unix)]
    fn fallback_controller_delegates_and_records_events() {
        let dir = tempfile::tempdir().unwrap();
        let log = Arc::new(EventLog::new(dir.path().join("service-events.jsonl")));
        let controller =
            NativeServiceController::with_event_log(dir.path().join("run"), Arc::clone(&log));
        assert_eq!(controller.backend_label(), "plain-fallback");
        assert!(controller.fallback_reason().is_some());

        let service = svc("fallback-sleeper", None);
        // Install is refused loudly in fallback mode (no silent pretending).
        assert!(matches!(
            controller.install(&service),
            Err(ServicesError::NoNativeBackend { .. })
        ));
        assert!(!controller.is_installed(&service).unwrap());

        // start/stop go through the plain delegate — and are recorded.
        let state = controller.start(&service).unwrap();
        assert_eq!(state, ServiceState::Running);
        controller.stop(&service, Duration::from_secs(10)).unwrap();

        let ring = log.ring_snapshot();
        let actions: Vec<_> = ring.iter().map(|e| e.action.as_str()).collect();
        assert!(
            actions.contains(&"start") && actions.contains(&"stop"),
            "{ring:?}"
        );
        let start_event = ring.iter().find(|e| e.action == "start").unwrap();
        assert_eq!(start_event.backend, "plain-fallback");
        assert_eq!(start_event.outcome, "ok");
        let stop_event = ring.iter().find(|e| e.action == "stop").unwrap();
        assert_eq!(stop_event.outcome, "ok");
    }

    #[test]
    fn deferred_runtimes_are_refused_everywhere() {
        let dir = tempfile::tempdir().unwrap();
        let controller = NativeServiceController::new_fallback(dir.path(), "test");
        for runtime in ["postgresql", "mongodb", "PostgreSQL", "MongoDB"] {
            let service = svc("db", Some(runtime));
            assert!(
                matches!(
                    controller.start(&service),
                    Err(ServicesError::RuntimeDeferred { .. })
                ),
                "start must refuse {runtime}"
            );
            assert!(matches!(
                controller.stop(&service, Duration::from_secs(1)),
                Err(ServicesError::RuntimeDeferred { .. })
            ));
            assert!(matches!(
                controller.install(&service),
                Err(ServicesError::RuntimeDeferred { .. })
            ));
            assert!(matches!(
                controller.is_installed(&service),
                Err(ServicesError::RuntimeDeferred { .. })
            ));
        }
    }

    #[test]
    fn normal_runtimes_pass_the_guard() {
        let dir = tempfile::tempdir().unwrap();
        let controller = NativeServiceController::new_fallback(dir.path(), "test");
        let candidates: [Option<&str>; 5] = [
            Some("apache"),
            Some("mysql"),
            Some("mariadb"),
            Some("nginx"),
            None,
        ];
        for runtime in candidates {
            let service = svc("web", runtime);
            assert!(controller.guard_deferred_runtime(&service).is_ok());
        }
    }

    #[test]
    fn state_delegates_in_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let controller = NativeServiceController::new_fallback(dir.path(), "test");
        let service = svc("plain-state", None);
        assert_eq!(controller.state(&service).unwrap(), ServiceState::Stopped);
        // no process definition → Unknown, same as plain
        let mut headless = svc("headless", None);
        headless.process = None;
        assert_eq!(controller.state(&headless).unwrap(), ServiceState::Unknown);
    }
}
