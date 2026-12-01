//! Domain model for LangowanServer.
//!
//! This crate holds the pure, platform-independent building blocks every other
//! crate in the workspace shares:
//!
//! * [`stack`] — the user-facing *stack* (a set of services loaded from a
//!   `langowanserver.toml` file), including transactional save with a
//!   timestamped backup.
//! * [`service`] — [`ServiceState`](service::ServiceState),
//!   [`ServiceKind`](service::ServiceKind), [`PortProtocol`](service::PortProtocol)
//!   and [`PortSpec`](service::PortSpec).
//! * [`catalog`] — data-driven runtime manifests (see ADR-0002): a runtime such
//!   as MySQL 8.4 is a TOML manifest with per-platform download URLs and
//!   SHA-256 checksums, never a vendored binary.
//! * [`preset`] — named stack recipes (`stacks/*.toml`, e.g. LAMP) that
//!   combine runtime ids, roles and optional pins into a reusable preset.
//! * [`project`] — per-project data including per-project version pinning.
//! * [`i18n`] — Fluent-based localization (ADR-0004). All desktop UI strings
//!   come from the workspace `locales/*.ftl` files through this module; there
//!   are zero hardcoded UI strings in the app shell.
//!
//! Errors use [`thiserror`](https://docs.rs/thiserror) — `anyhow` is reserved
//! for boundary crates (CLI, app). Unit tests cover every type in this crate.

pub mod catalog;
pub mod error;
pub mod i18n;
pub mod ids;
pub mod preset;
pub mod project;
pub mod service;
pub mod stack;

pub use error::{CoreError, Result};
pub use stack::{Stack, STACK_FILE_NAME};

/// The application version, taken from the workspace version at compile time.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
