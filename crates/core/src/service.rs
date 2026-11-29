//! Service-domain enums and the port specification.
//!
//! `ServiceState` describes what the *service controller* observed (see the
//! `langowanserver-services` crate); it is deliberately independent of how the
//! state was determined (pid file, SCM, launchd, systemd).

use std::fmt;

use serde::{Deserialize, Serialize};

/// Lifecycle state of one service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceState {
    /// No pid file / no registered process; controller can start it.
    Stopped,
    /// Transitional: start was issued, health not yet confirmed (future use).
    Starting,
    /// The controller considers the process alive.
    Running,
    /// Transitional: stop was issued, process not yet gone (future use).
    Stopping,
    /// A pid file exists but the process is no longer alive (stale pid file).
    Crashed,
    /// The controller cannot determine a state (e.g. service has no process
    /// definition and is not managed by any native controller yet).
    Unknown,
}

impl fmt::Display for ServiceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = match self {
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Crashed => "crashed",
            Self::Unknown => "unknown",
        };
        f.write_str(word)
    }
}

/// Coarse category of a service; drives icons, default ports and
/// future install-panel grouping.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceKind {
    WebServer,
    Database,
    PhpRuntime,
    Cache,
    QuickApp,
    Tool,
    Other,
}

impl fmt::Display for ServiceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = match self {
            Self::WebServer => "web-server",
            Self::Database => "database",
            Self::PhpRuntime => "php-runtime",
            Self::Cache => "cache",
            Self::QuickApp => "quick-app",
            Self::Tool => "tool",
            Self::Other => "other",
        };
        f.write_str(word)
    }
}

/// Transport protocol of a [`PortSpec`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortProtocol {
    Tcp,
    Udp,
}

impl fmt::Display for PortProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Tcp => "tcp",
            Self::Udp => "udp",
        })
    }
}

/// One declared port of a service (declared in the stack file, checked by the
/// controller for "in use" detection).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortSpec {
    pub port: u16,
    pub protocol: PortProtocol,
    /// Optional human hint, e.g. `http`, `xdebug` (data, not UI string).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_is_kebab() {
        assert_eq!(ServiceState::Crashed.to_string(), "crashed");
        assert_eq!(ServiceKind::PhpRuntime.to_string(), "php-runtime");
        assert_eq!(ServiceKind::QuickApp.to_string(), "quick-app");
        assert_eq!(PortProtocol::Tcp.to_string(), "tcp");
    }

    #[test]
    fn service_state_deserializes_kebab() {
        // serde_json for bare values (TOML documents must be key = value; the
        // document-level path is covered by the stack-file tests).
        assert_eq!(
            serde_json::from_str::<ServiceState>("\"starting\"").unwrap(),
            ServiceState::Starting
        );
    }

    #[test]
    fn service_kind_rejects_unknown_words() {
        assert!(serde_json::from_str::<ServiceKind>("\"spaceship\"").is_err());
    }

    #[test]
    fn port_spec_roundtrip_json() {
        let spec = PortSpec {
            port: 8080,
            protocol: PortProtocol::Tcp,
            label: Some("http".into()),
        };
        let json = serde_json::to_string(&spec).unwrap();
        let back: PortSpec = serde_json::from_str(&json).unwrap();
        assert_eq!(back, spec);
    }

    #[test]
    fn port_spec_parses_from_toml_document() {
        // A TOML document must be key = value, so deserialize through a
        // wrapper (this mirrors how the stack file embeds ports).
        #[derive(Deserialize)]
        struct Wrapper {
            svc: PortSpec,
        }
        let w: Wrapper = toml::from_str("svc = { port = 53, protocol = \"udp\" }").unwrap();
        assert_eq!(w.svc.port, 53);
        assert_eq!(w.svc.protocol, PortProtocol::Udp);
        assert_eq!(w.svc.label, None);
    }
}
