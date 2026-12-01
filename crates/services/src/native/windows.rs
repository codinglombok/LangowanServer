//! Windows: install/remove/start/stop Apache & MySQL as real Windows
//! services through the Service Control Manager (scope 1 of the M2 prompt).
//!
//! * The SCM is driven through `sc.exe` (the canonical SCM command line).
//!   Native `windows`-crate SCM calls were rejected for M2: they add unsafe
//!   API surface that CI cannot execute either — see ADR-0006.
//! * Service names are prefixed `langowanserver-`.
//! * Privileged operations (create/delete/start/stop) run through
//!   PowerShell `Start-Process -Verb RunAs` → the standard UAC prompt with
//!   per-action consent; the app itself stays unelevated.
//! * State is parsed from `sc query` output; the pid of a running service
//!   comes from `sc queryex` (used only for the last-resort tree kill:
//!   `taskkill /PID <pid> /T`, per scope 5).
//!
//! Pure builders/parsers compile everywhere (unit-tested in CI on Linux);
//! the shelling-out ops are `#[cfg(windows)]`.

#[cfg(windows)]
use crate::{Result, ServicesError};
use langowanserver_core::service::ServiceState;
#[cfg(windows)]
use langowanserver_core::stack::{ProcessSpec, Service};

/// Prefix of every SCM service this project installs.
pub const SERVICE_PREFIX: &str = "langowanserver-";

/// SCM service name for a service id: `langowanserver-apache`.
pub fn scm_service_name(id: &str) -> String {
    format!("{SERVICE_PREFIX}{id}")
}

// ---------------------------------------------------------------------------
// sc query / queryex parsing (pure — tested on every platform)
// ---------------------------------------------------------------------------

/// States found in `sc query` output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScmState {
    Stopped,
    StartPending,
    StopPending,
    Running,
    Paused,
}

impl ScmState {
    /// Map to the portable [`ServiceState`] (Paused has no portable peer and
    /// becomes `Unknown`; documented in ADR-0006).
    pub fn to_service_state(self) -> ServiceState {
        match self {
            Self::Running => ServiceState::Running,
            Self::Stopped => ServiceState::Stopped,
            Self::StartPending => ServiceState::Starting,
            Self::StopPending => ServiceState::Stopping,
            Self::Paused => ServiceState::Unknown,
        }
    }
}

/// Parse the `STATE : <n>  <WORD>` line of real `sc query` output:
/// `        STATE              : 4  RUNNING` (+ optional flags line).
pub fn parse_sc_query(text: &str) -> Option<ScmState> {
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((left, right)) = trimmed.split_once(':') {
            if left.trim() != "STATE" {
                continue;
            }
            let mut words = right.split_whitespace();
            // Prefer the numeric code (robust against wording), fall back to
            // the word: 1 STOPPED, 2 START_PENDING, 3 STOP_PENDING,
            // 4 RUNNING, 7 PAUSED (5/6 CONTINUE-/PAUSE_PENDING → Paused).
            let code = words.next().and_then(|w| w.parse::<u32>().ok());
            let word = words.next().map(|w| w.trim_end_matches('_').to_uppercase());
            return Some(match (code, word.as_deref()) {
                (Some(1), _) | (_, Some("STOPPED")) => ScmState::Stopped,
                (Some(2), _) | (_, Some("START")) => ScmState::StartPending,
                (Some(3), _) | (_, Some("STOP")) => ScmState::StopPending,
                (Some(4), _) | (_, Some("RUNNING")) => ScmState::Running,
                (Some(7), _) | (Some(5) | Some(6), _) | (_, Some("PAUSED")) => ScmState::Paused,
                _ => return None,
            });
        }
    }
    None
}

/// Parse the `PID : <n>` line of `sc queryex` output.
pub fn parse_sc_queryex_pid(text: &str) -> Option<u32> {
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((left, right)) = trimmed.split_once(':') {
            if left.trim() == "PID" {
                return right.split_whitespace().next()?.parse::<u32>().ok();
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Command builders (pure — tested on every platform)
// ---------------------------------------------------------------------------

/// Quote one argv element for a Windows service `binPath` command line
/// (standard CreateProcess rules as used by SCM services): elements with
/// whitespace or quotes are wrapped in `"`, inner `"` escaped as `\"`.
pub fn windows_quote_arg(arg: &str) -> String {
    let escaped = arg.replace('"', "\\\"");
    if escaped.is_empty() || escaped.chars().any(|c| c.is_whitespace()) {
        format!("\"{escaped}\"")
    } else {
        escaped
    }
}

/// The full `binPath= <value>` argument: the service command line SCM will
/// hand to CreateProcess. Example for Apache:
/// `"C:\Apache24\bin\httpd.exe" -k runservice`.
pub fn bin_path_value(start: &[String]) -> String {
    start
        .iter()
        .map(|arg| windows_quote_arg(arg))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The exact `sc.exe create` argument vector (argument style matches sc's
/// quirky `option= value` requirement — note the trailing space on the key).
pub fn build_sc_create_args(name: &str, display_name: &str, start: &[String]) -> Vec<String> {
    vec![
        "create".to_string(),
        name.to_string(),
        "binPath=".to_string(),
        bin_path_value(start),
        format!("DisplayName= \"{display_name} (LangowanServer)\""),
        "start= demand".to_string(),
    ]
}

/// Escape one element for a PowerShell single-quoted string (`'` → `''`).
pub fn ps_single_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// Build the PowerShell argument vector that runs `program args` elevated
/// via `Start-Process -Verb RunAs` and propagates the exit code. Exit code
/// 1223 (ERROR_CANCELLED) is returned when the user declines the UAC prompt.
pub fn build_elevated_powershell_args(program: &str, args: &[String]) -> Vec<String> {
    let arg_list = args
        .iter()
        .map(|a| ps_single_quote(a))
        .collect::<Vec<_>>()
        .join(", ");
    let script = format!(
        "try {{ $p = Start-Process -FilePath {} -ArgumentList @({}) -Verb RunAs -Wait -PassThru; if ($p) {{ exit $p.ExitCode }} else {{ exit 1 }} }} catch {{ Write-Output ($_.Exception.Message); exit 1223 }}",
        ps_single_quote(program),
        arg_list
    );
    vec![
        "-NoProfile".to_string(),
        "-NonInteractive".to_string(),
        "-Command".to_string(),
        script,
    ]
}

// ---------------------------------------------------------------------------
// Live SCM operations (Windows only)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod ops {
    use super::*;
    use std::process::Command;
    use std::time::{Duration, Instant};

    /// Poll cadence for state waits.
    pub(super) const POLL_INTERVAL: Duration = Duration::from_millis(150);
    /// Extra wait after the tree kill before declaring the stop failed.
    pub(super) const FORCE_KILL_GRACE: Duration = Duration::from_secs(2);
    /// How long `sc start` may take before reporting the observed state
    /// (MySQL first start can be slow; the observed pending state is honest).
    pub(super) const START_POLL_SECS: u64 = 30;
    /// Window after install/delete before the state is re-checked.
    pub(super) const REGISTRATION_POLL_SECS: u64 = 10;
    /// PowerShell reports this when the UAC prompt was declined/cancelled.
    pub(super) const UAC_CANCELLED: u32 = 1223;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn silent(command: &mut Command) -> &mut Command {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW)
    }

    /// Run `sc.exe <args>` directly (no elevation — used for query/queryex).
    fn sc(args: &[String]) -> Result<(u32, String)> {
        let output = silent(Command::new("sc.exe").args(args))
            .output()
            .map_err(|source| ServicesError::ExternalTool {
                tool: "sc.exe".to_string(),
                detail: source.to_string(),
            })?;
        Ok((
            output.status.code().unwrap_or(1) as u32,
            String::from_utf8_lossy(&output.stdout).to_string(),
        ))
    }

    /// Run one operation elevated through the UAC prompt (scope 1).
    fn sc_elevated(args: &[String]) -> Result<()> {
        let ps_args = build_elevated_powershell_args("sc.exe", args);
        let output = silent(Command::new("powershell").args(&ps_args))
            .output()
            .map_err(|source| ServicesError::ExternalTool {
                tool: "powershell".to_string(),
                detail: source.to_string(),
            })?;
        let code = output.status.code().unwrap_or(1);
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if code == 0 {
            return Ok(());
        }
        Err(ServicesError::ElevationFailed {
            operation: format!("sc.exe {}", args.join(" ")),
            exit_code: code as u32,
            detail: if code == UAC_CANCELLED as i32 {
                "the UAC elevation prompt was declined or cancelled".to_string()
            } else {
                stdout
            },
        })
    }

    /// `sc query <name>` → portable state; exit 1060 = service not installed.
    fn query(name: &str) -> Result<Option<ScmState>> {
        let (code, stdout) = sc(&["query".to_string(), name.to_string()])?;
        if code == 1060 {
            return Ok(None);
        }
        if code != 0 {
            return Err(ServicesError::ExternalTool {
                tool: format!("sc.exe query {name}"),
                detail: stdout.trim().to_string(),
            });
        }
        Ok(parse_sc_query(&stdout))
    }

    fn query_state(name: &str) -> Result<ServiceState> {
        match query(name)? {
            None => Ok(ServiceState::Unknown), // not installed
            Some(state) => Ok(state.to_service_state()),
        }
    }

    pub(crate) fn is_installed(name: &str) -> Result<bool> {
        Ok(query(name)?.is_some())
    }

    pub(crate) fn install(service: &Service) -> Result<()> {
        let Some(spec) = &service.process else {
            return Err(ServicesError::NoProcessSpec {
                id: service.id.clone(),
            });
        };
        if spec
            .start
            .first()
            .map(|p| p.trim().is_empty())
            .unwrap_or(true)
        {
            return Err(ServicesError::EmptyCommand);
        }
        let name = scm_service_name(&service.id);
        let args = build_sc_create_args(&name, &service.display_name, &spec.start);
        sc_elevated(&args)?;
        poll_for(name, |state| state.is_some(), REGISTRATION_POLL_SECS)?;
        Ok(())
    }

    pub(crate) fn uninstall(service: &Service) -> Result<()> {
        let name = scm_service_name(&service.id);
        sc_elevated(&["delete".to_string(), name.clone()])?;
        poll_for(name, |state| state.is_none(), REGISTRATION_POLL_SECS)?;
        Ok(())
    }

    pub(crate) fn query_portable_state(service: &Service) -> Result<ServiceState> {
        query_state(&scm_service_name(&service.id))
    }

    pub(crate) fn start(service: &Service) -> Result<ServiceState> {
        let name = scm_service_name(&service.id);
        match query_state(&name)? {
            ServiceState::Unknown => {
                return Err(ServicesError::NotInstalled {
                    id: service.id.clone(),
                })
            }
            ServiceState::Running => {
                return Err(ServicesError::AlreadyRunning {
                    id: service.id.clone(),
                })
            }
            _ => {}
        }
        sc_elevated(&["start".to_string(), name.clone()])?;
        // Wait for RUNNING within the start window; a still-pending service
        // is reported as observed (honesty over false success).
        poll_until(&name, ScmState::Running, START_POLL_SECS).map(|state| {
            state
                .map(|s| s.to_service_state())
                .unwrap_or(ServiceState::Unknown)
        })
    }

    pub(crate) fn stop(service: &Service, timeout: Duration) -> Result<ServiceState> {
        let name = scm_service_name(&service.id);
        match query_state(&name)? {
            ServiceState::Unknown => {
                return Err(ServicesError::NotInstalled {
                    id: service.id.clone(),
                })
            }
            ServiceState::Stopped => {
                return Err(ServicesError::NotRunning {
                    id: service.id.clone(),
                })
            }
            _ => {}
        }
        sc_elevated(&["stop".to_string(), name.clone()])?;
        if let Some(ScmState::Stopped) = poll_until(&name, ScmState::Stopped, timeout.as_secs())? {
            return Ok(ServiceState::Stopped);
        }
        // Last resort only (scope 5): tree-kill the service pid.
        let pid = match sc(&["queryex".to_string(), name.clone()])? {
            (0, stdout) => parse_sc_queryex_pid(&stdout),
            _ => None,
        };
        if let Some(pid) = pid {
            taskkill_tree(pid, false)?;
            if let Some(ScmState::Stopped) =
                poll_until(&name, ScmState::Stopped, FORCE_KILL_GRACE.as_secs())?
            {
                return Ok(ServiceState::Stopped);
            }
            taskkill_tree(pid, true)?;
            if let Some(ScmState::Stopped) =
                poll_until(&name, ScmState::Stopped, FORCE_KILL_GRACE.as_secs())?
            {
                return Ok(ServiceState::Stopped);
            }
        }
        Err(ServicesError::ForceKillFailed {
            id: service.id.clone(),
        })
    }

    /// `taskkill /PID <pid> [/T] [/F]` — elevated, because service processes
    /// run as SYSTEM. `/T /F` only after the softer tree-kill failed.
    fn taskkill_tree(pid: u32, force: bool) -> Result<()> {
        let mut args = vec!["/PID".to_string(), pid.to_string(), "/T".to_string()];
        if force {
            args.push("/F".to_string());
        }
        let ps_args = build_elevated_powershell_args("taskkill.exe", &args);
        let output = silent(Command::new("powershell").args(&ps_args))
            .output()
            .map_err(|source| ServicesError::ExternalTool {
                tool: "powershell".to_string(),
                detail: source.to_string(),
            })?;
        if output.status.code().unwrap_or(1) == 0 {
            Ok(())
        } else {
            Err(ServicesError::ElevationFailed {
                operation: format!("taskkill.exe {}", args.join(" ")),
                exit_code: output.status.code().unwrap_or(1) as u32,
                detail: String::from_utf8_lossy(&output.stdout).trim().to_string(),
            })
        }
    }

    /// Poll `sc query` until `predicate` holds or `secs` elapse.
    fn poll_for(
        name: String,
        predicate: impl Fn(Option<ScmState>) -> bool,
        secs: u64,
    ) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(secs);
        loop {
            if predicate(query(&name)?) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(ServicesError::Timeout {
                    id: name,
                    operation: "sc query".to_string(),
                    timeout_secs: secs,
                });
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    /// Poll until `target` is reached; returns the last observed state.
    fn poll_until(name: &str, target: ScmState, secs: u64) -> Result<Option<ScmState>> {
        let deadline = Instant::now() + Duration::from_secs(secs);
        loop {
            let observed = query(name)?;
            if observed == Some(target) {
                return Ok(observed);
            }
            if Instant::now() >= deadline {
                return Ok(observed);
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

#[cfg(windows)]
pub(crate) use ops::{install, is_installed, query_portable_state, start, stop, uninstall};

#[cfg(test)]
mod tests {
    use super::*;

    const SC_QUERY_RUNNING: &str = r"SERVICE_NAME: langowanserver-apache
        TYPE               : 10  WIN32_OWN_PROCESS
        STATE              : 4  RUNNING
                                (STOPPABLE, NOT_PAUSABLE, ACCEPTS_SHUTDOWN)
        WIN32_EXIT_CODE    : 0  (0x0)
        SERVICE_EXIT_CODE  : 0  (0x0)
        CHECKPOINT         : 0x0
        WAIT_HINT          : 0x0
";

    const SC_QUERY_STOPPED: &str = r"SERVICE_NAME: langowanserver-mysql
        TYPE               : 10  WIN32_OWN_PROCESS
        STATE              : 1  STOPPED
        WIN32_EXIT_CODE    : 1077  (0x435)
        SERVICE_EXIT_CODE  : 0  (0x0)
        CHECKPOINT         : 0x0
        WAIT_HINT          : 0x0
";

    const SC_QUERY_START_PENDING: &str = r"SERVICE_NAME: langowanserver-mysql
        TYPE               : 10  WIN32_OWN_PROCESS
        STATE              : 2  START_PENDING
        NOT_STOPPABLE
        WAIT_HINT          : 0x2710
";

    const SC_QUERYEX: &str = r"SERVICE_NAME: langowanserver-apache
        TYPE               : 10  WIN32_OWN_PROCESS
        STATE              : 4  RUNNING
                                (STOPPABLE, NOT_PAUSABLE, ACCEPTS_SHUTDOWN)
        WIN32_EXIT_CODE    : 0  (0x0)
        SERVICE_EXIT_CODE  : 0  (0x0)
        CHECKPOINT         : 0x0
        WAIT_HINT          : 0x0
        PID                : 4711
        FLAGS              :
";

    #[test]
    fn service_name_is_prefixed() {
        assert_eq!(scm_service_name("apache"), "langowanserver-apache");
    }

    #[test]
    fn sc_query_states_map() {
        assert_eq!(parse_sc_query(SC_QUERY_RUNNING), Some(ScmState::Running));
        assert_eq!(parse_sc_query(SC_QUERY_STOPPED), Some(ScmState::Stopped));
        assert_eq!(
            parse_sc_query(SC_QUERY_START_PENDING),
            Some(ScmState::StartPending)
        );
        assert_eq!(parse_sc_query("no state here"), None);
        assert_eq!(
            parse_sc_query(SC_QUERY_RUNNING).unwrap().to_service_state(),
            ServiceState::Running
        );
        assert_eq!(
            parse_sc_query(SC_QUERY_START_PENDING)
                .unwrap()
                .to_service_state(),
            ServiceState::Starting
        );
    }

    #[test]
    fn sc_queryex_pid_is_parsed() {
        assert_eq!(parse_sc_queryex_pid(SC_QUERYEX), Some(4711));
        assert_eq!(parse_sc_queryex_pid(SC_QUERY_RUNNING), None);
    }

    #[test]
    fn bin_path_quoting_matches_windows_rules() {
        assert_eq!(
            windows_quote_arg("C:\\Apache\\bin\\httpd.exe"),
            "C:\\Apache\\bin\\httpd.exe"
        );
        assert_eq!(
            windows_quote_arg("C:\\my tools\\httpd.exe"),
            "\"C:\\my tools\\httpd.exe\""
        );
        assert_eq!(windows_quote_arg("-k"), "-k");
        assert_eq!(windows_quote_arg("say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(
            bin_path_value(&[
                "C:\\Apache24\\bin\\httpd.exe".to_string(),
                "-k".to_string(),
                "runservice".to_string(),
            ]),
            "C:\\Apache24\\bin\\httpd.exe -k runservice"
        );
        assert_eq!(
            bin_path_value(&["C:\\Program Files\\MySQL\\mysqld.exe".to_string()]),
            "\"C:\\Program Files\\MySQL\\mysqld.exe\""
        );
    }

    #[test]
    fn sc_create_args_match_sc_syntax() {
        let args = build_sc_create_args(
            "langowanserver-apache",
            "Apache",
            &["C:\\Apache\\httpd.exe".to_string()],
        );
        assert_eq!(args[0], "create");
        assert_eq!(args[1], "langowanserver-apache");
        assert_eq!(args[2], "binPath=");
        assert_eq!(args[3], "C:\\Apache\\httpd.exe");
        assert_eq!(args[4], "DisplayName= \"Apache (LangowanServer)\"");
        assert_eq!(args[5], "start= demand");
    }

    #[test]
    fn powershell_elevation_vector_escapes_quotes() {
        let args = build_elevated_powershell_args(
            "sc.exe",
            &["create".to_string(), "langowanserver-apache".to_string()],
        );
        assert_eq!(args[0], "-NoProfile");
        assert_eq!(args[1], "-NonInteractive");
        assert_eq!(args[2], "-Command");
        let script = &args[3];
        assert!(
            script.contains("Start-Process -FilePath 'sc.exe'"),
            "{script}"
        );
        assert!(
            script.contains("-ArgumentList @('create', 'langowanserver-apache')"),
            "{script}"
        );
        assert!(script.contains("-Verb RunAs -Wait -PassThru"), "{script}");
        assert!(script.contains("exit $p.ExitCode"), "{script}");
        // single quotes inside an argument are doubled for PowerShell
        let tricky = build_elevated_powershell_args(
            "sc.exe",
            &["binPath=".to_string(), "'quoted'".to_string()],
        );
        assert!(tricky[3].contains("'''quoted'''"), "{}", tricky[3]);
    }
}
