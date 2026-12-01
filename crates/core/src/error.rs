//! Error type for the domain crate.
//!
//! Library crates use [`thiserror`]; boundary crates (CLI, desktop app) wrap
//! these in `anyhow` and add user-facing context. See
//! `docs/architecture.md`, section "Error strategy".

/// Convenient alias used throughout the crate.
pub type Result<T> = std::result::Result<T, CoreError>;

/// Every domain-level failure LangowanServer can report from this crate.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("invalid service id `{id}`: must match {pattern}")]
    InvalidServiceId { id: String, pattern: &'static str },

    #[error("duplicate service id `{id}` in stack")]
    DuplicateServiceId { id: String },

    #[error("service `{id}` is enabled but has no process definition")]
    EnabledWithoutProcess { id: String },

    #[error("service `{id}` has an empty `process.start` command")]
    EmptyStartCommand { id: String },

    #[error("port conflict: service `{a}` and service `{b}` both use port {port}/{protocol}")]
    PortConflict {
        a: String,
        b: String,
        port: u16,
        protocol: String,
    },

    #[error("stack name must not be empty")]
    EmptyStackName,

    #[error("service `{id}` display_name must not be empty")]
    InvalidDisplayName { id: String },

    #[error("service `{id}` has an invalid runtime id `{runtime}`: must match {pattern}")]
    InvalidRuntimeId {
        id: String,
        runtime: String,
        pattern: &'static str,
    },

    #[error("invalid project name `{name}`: must not be empty")]
    InvalidProjectName { name: String },

    #[error("failed to parse stack file `{path}`")]
    StackParse {
        path: String,
        #[source]
        source: toml::de::Error,
    },

    #[error("failed to serialize stack file `{path}`")]
    StackSerialize {
        path: String,
        #[source]
        source: toml::ser::Error,
    },

    #[error("failed to access `{path}`")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("invalid artifact id `{id}`: must match {pattern}")]
    InvalidArtifactId { id: String, pattern: &'static str },

    #[error("invalid artifact manifest: {0}")]
    InvalidManifest(String),

    #[error("`{value}` is not a valid SHA-256 checksum (expected 64 hex characters)")]
    InvalidSha256 { value: String },

    #[error("URL `{url}` must use https:// (see ADR-0002)")]
    InsecureUrl { url: String },

    #[error("artifact `{id}` lists no versions")]
    EmptyVersions { id: String },

    #[error("version `{version}` of artifact `{id}` lists no platform packages")]
    EmptyPackages { id: String, version: String },

    #[error("artifact `{id}` lists version `{version}` more than once")]
    DuplicateVersion { id: String, version: String },

    #[error("`{value}` is not a valid version string (must not be empty or whitespace)")]
    InvalidVersion { value: String },

    #[error("localization error: {0}")]
    I18n(String),

    #[error("locale `{locale}` is not supported")]
    InvalidLocale { locale: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_conflict_message_contains_both_services() {
        let err = CoreError::PortConflict {
            a: "apache".into(),
            b: "nginx".into(),
            port: 80,
            protocol: "tcp".into(),
        };
        let msg = err.to_string();
        assert!(msg.contains("apache") && msg.contains("nginx") && msg.contains("80/tcp"));
    }

    #[test]
    fn stack_parse_keeps_source_error() {
        let source = toml::from_str::<toml::Value>("stack = [bad").unwrap_err();
        let err = CoreError::StackParse {
            path: "langowanserver.toml".into(),
            source,
        };
        assert!(err.to_string().contains("langowanserver.toml"));
    }
}
