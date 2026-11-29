//! OS-level service control for LangowanServer.
//!
//! M0 ships the [`ServiceController`] trait and one implementation,
//! [`plain::PlainProcessController`], which starts/stops arbitrary programs
//! from the stack file as detached processes and tracks them with pid files.
//! Native integrations — Windows SCM services, launchd, systemd — are planned
//! for later milestones behind the same trait (tech_debt #1,
//! `docs/tech_debt.md`), so nothing in this trait exposes plain-process
//! details.
//!
//! Design notes:
//!
//! * Library crate: errors are [`thiserror`](https://docs.rs/thiserror)
//!   typed; `anyhow` is used only at boundaries (CLI, app).
//! * Graceful stop: SIGTERM (Unix) / `taskkill` without `/F` (Windows), then
//!   a bounded wait, then SIGKILL / `TerminateProcess`, then a short
//!   post-kill wait. Never unbounded.
//! * Port probing: [`port_in_use`] binds `127.0.0.1:<port>` on TCP or UDP.
//!   Limitations (privileged ports, IPv6-only listeners, interface-specific
//!   binds) are recorded as tech_debt #4.
//! * A pid file alone is an honest-but-fragile contract: PID reuse is not yet
//!   detected (tech_debt #3). Children spawned by the *current* controller
//!   instance are reaped through a handle registry, so zombies do not fake
//!   "running" state in tests and long-lived apps.

use std::time::Duration;

use langowanserver_core::service::{PortProtocol, ServiceState};
use langowanserver_core::stack::Service;

pub mod plain;

#[cfg(unix)]
mod platform_unix;
#[cfg(windows)]
mod platform_windows;

pub(crate) mod platform {
    #[cfg(unix)]
    pub use crate::platform_unix::{force_terminate, pid_alive, terminate_graceful};
    #[cfg(windows)]
    pub use crate::platform_windows::{force_terminate, pid_alive, terminate_graceful};
}

pub use plain::PlainProcessController;

/// Typed error for service-control operations.
#[derive(Debug, thiserror::Error)]
pub enum ServicesError {
    #[error("service `{id}` is already running")]
    AlreadyRunning { id: String },

    #[error("service `{id}` is not running")]
    NotRunning { id: String },

    #[error(
        "service `{id}` has no process definition and cannot be controlled in plain-process mode"
    )]
    NoProcessSpec { id: String },

    #[error("service has an empty start command")]
    EmptyCommand,

    #[error("pid file `{path}` does not contain a valid process id (found `{value}`)")]
    InvalidPidFile { path: String, value: String },

    #[error("could not read or write pid file `{path}`")]
    PidFileIo {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("could not access run directory `{path}`")]
    RunDirIo {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to start `{program}`")]
    Spawn {
        program: String,
        #[source]
        source: std::io::Error,
    },

    #[error("process control call failed for pid {pid}")]
    Control {
        pid: u32,
        #[source]
        source: std::io::Error,
    },

    #[error("service `{id}` survived the graceful stop window and could not be force-killed")]
    ForceKillFailed { id: String },

    #[error("internal error: {0}")]
    Internal(String),
}

/// Convenient alias used throughout the crate.
pub type Result<T> = std::result::Result<T, ServicesError>;

/// The one interface the CLI and the desktop app use to drive services.
///
/// All methods are blocking (spawning, polling loops); boundary crates are
/// responsible for moving calls off their async runtimes
/// (`tauri::async_runtime::spawn_blocking` in the app).
pub trait ServiceController: Send + Sync {
    /// Current state of `service` as observed by this controller.
    fn state(&self, service: &Service) -> Result<ServiceState>;

    /// Start `service`. Errors when it is already running or has no
    /// controllable process definition.
    fn start(&self, service: &Service) -> Result<ServiceState>;

    /// Stop `service`: graceful first, force-kill after `timeout`, never
    /// longer. Errors when the service is not running.
    fn stop(&self, service: &Service, timeout: Duration) -> Result<ServiceState>;

    /// Restart `service` (stop, then start). Errors when it is not running —
    /// an explicit error, not a silent start (honesty rules).
    fn restart(&self, service: &Service, timeout: Duration) -> Result<ServiceState> {
        self.stop(service, timeout)?;
        self.start(service)
    }
}

/// Returns `true` when something is listening on `127.0.0.1:port` for the
/// given protocol.
///
/// Known limitations (tech_debt #4): a privileged port failing with
/// `PermissionDenied` is reported as *free* (only `AddrInUse` counts as
/// "in use"); IPv6-only listeners and interface-specific binds outside the
/// loopback are not detected.
pub fn port_in_use(port: u16, protocol: PortProtocol) -> bool {
    match protocol {
        PortProtocol::Tcp => matches!(
            std::net::TcpListener::bind(("127.0.0.1", port)),
            Err(err) if err.kind() == std::io::ErrorKind::AddrInUse
        ),
        PortProtocol::Udp => matches!(
            std::net::UdpSocket::bind(("127.0.0.1", port)),
            Err(err) if err.kind() == std::io::ErrorKind::AddrInUse
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tcp_port_free_then_bound_then_free() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(port_in_use(port, PortProtocol::Tcp));
        drop(listener);
        assert!(!port_in_use(port, PortProtocol::Tcp));
    }

    #[test]
    fn udp_port_free_then_bound() {
        let socket = std::net::UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        assert!(port_in_use(port, PortProtocol::Udp));
        drop(socket);
        assert!(!port_in_use(port, PortProtocol::Udp));
    }
}
