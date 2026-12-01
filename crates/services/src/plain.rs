//! Plain-process service control: spawn detached, track with a pid file,
//! graceful stop with timeout, force kill as the last resort.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use langowanserver_core::service::{ServiceState, ServiceState::*};
use langowanserver_core::stack::{ProcessSpec, Service};

use crate::events::{EventLog, ServiceEvent};
use crate::platform::{force_terminate, pid_alive, terminate_graceful};
use crate::{Result, ServiceController, ServicesError};

/// How often a stop/reap loop re-checks whether the process died.
const POLL_INTERVAL: Duration = Duration::from_millis(150);
/// Extra wait after a force kill before declaring the stop failed.
const FORCE_KILL_GRACE: Duration = Duration::from_secs(2);

/// Controller for services launched as plain detached processes.
///
/// State on disk is exactly one pid file per service under `run_dir`
/// (`.langowanserver/run/` next to the stack file by convention).
pub struct PlainProcessController {
    run_dir: PathBuf,
    /// Children spawned by *this* instance. Keeping the handle lets us reap
    /// them (no zombies faking "running") and stop them cleanly even when the
    /// graceful signal is ignored. Cross-invocation processes are tracked
    /// through the pid file instead.
    children: Mutex<HashMap<u32, Child>>,
    /// Optional service-action log (M2 ring buffer + JSONL). Recording is
    /// best-effort and never influences control flow.
    events: Option<Arc<EventLog>>,
}

impl PlainProcessController {
    /// Create a controller writing pid files under `run_dir`.
    pub fn new(run_dir: impl Into<PathBuf>) -> Self {
        Self {
            run_dir: run_dir.into(),
            children: Mutex::new(HashMap::new()),
            events: None,
        }
    }

    /// Create a controller that records every start/stop into `events`
    /// (in-app ring buffer + JSONL, shown by the GUI and `logs --events`).
    pub fn with_event_log(run_dir: impl Into<PathBuf>, events: Arc<EventLog>) -> Self {
        Self {
            run_dir: run_dir.into(),
            children: Mutex::new(HashMap::new()),
            events: Some(events),
        }
    }

    fn record(&self, service: &Service, action: &str, outcome: &Result<ServiceState>) {
        if let Some(log) = &self.events {
            let (state, detail) = match outcome {
                Ok(value) => ("ok", format!("{value:?}")),
                Err(err) => ("error", err.to_string()),
            };
            log.record(ServiceEvent::now(
                service.id.clone(),
                action,
                "plain",
                state,
                detail,
            ));
        }
    }

    /// The run directory this controller keeps its state in.
    pub fn run_dir(&self) -> &Path {
        &self.run_dir
    }

    /// The pid of `service` if this controller considers it running.
    pub fn running_pid(&self, service: &Service) -> Result<Option<u32>> {
        if self.state(service)? == Running {
            return self.read_pid(service);
        }
        Ok(None)
    }

    /// The log file `service` writes its stdout/stderr into
    /// (`<run_dir>/<svc>.log`, appended across starts; decision D-017).
    pub fn log_file(&self, service: &Service) -> PathBuf {
        self.run_dir.join(format!("{}.log", service.id))
    }

    fn lock_children(&self) -> Result<std::sync::MutexGuard<'_, HashMap<u32, Child>>> {
        self.children
            .lock()
            .map_err(|_| ServicesError::Internal("child handle registry poisoned".to_string()))
    }

    fn pid_file(&self, service: &Service) -> PathBuf {
        if let Some(spec) = &service.process {
            if let Some(custom) = &spec.pid_file {
                if custom.is_absolute() {
                    return custom.clone();
                }
                return self.run_dir.join(custom);
            }
        }
        self.run_dir.join(format!("{}.pid", service.id))
    }

    fn read_pid(&self, service: &Service) -> Result<Option<u32>> {
        let path = self.pid_file(service);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(ServicesError::PidFileIo {
                    path: path.display().to_string(),
                    source,
                })
            }
        };
        let raw = text.trim();
        if raw.is_empty() {
            return Err(ServicesError::InvalidPidFile {
                path: path.display().to_string(),
                value: "(empty)".to_string(),
            });
        }
        raw.parse::<u32>()
            .map(Some)
            .map_err(|_| ServicesError::InvalidPidFile {
                path: path.display().to_string(),
                value: raw.to_string(),
            })
    }

    fn write_pid(&self, service: &Service, pid: u32) -> Result<()> {
        fs::create_dir_all(&self.run_dir).map_err(|source| ServicesError::RunDirIo {
            path: self.run_dir.display().to_string(),
            source,
        })?;
        let path = self.pid_file(service);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = self
            .run_dir
            .join(format!(".{}.pid.tmp-{stamp}", service.id));
        fs::write(&tmp, format!("{pid}\n")).map_err(|source| ServicesError::PidFileIo {
            path: tmp.display().to_string(),
            source,
        })?;
        fs::rename(&tmp, &path).map_err(|source| ServicesError::PidFileIo {
            path: path.display().to_string(),
            source,
        })?;
        Ok(())
    }

    fn remove_pid_file(&self, service: &Service) {
        let _ = fs::remove_file(self.pid_file(service));
    }

    /// Drop registry entries whose process has exited (reaps zombies).
    fn reap_children(&self) {
        if let Ok(mut children) = self.lock_children() {
            children.retain(|_, child| matches!(child.try_wait(), Ok(None)));
        }
    }

    fn forget_child(&self, pid: u32) {
        if let Ok(mut children) = self.lock_children() {
            children.remove(&pid);
        }
    }
}

impl ServiceController for PlainProcessController {
    fn state(&self, service: &Service) -> Result<ServiceState> {
        if service.process.is_none() {
            return Ok(Unknown);
        }
        self.reap_children();
        let Some(pid) = self.read_pid(service)? else {
            return Ok(Stopped);
        };
        if let Ok(mut children) = self.lock_children() {
            if let Some(child) = children.get_mut(&pid) {
                return Ok(match child.try_wait() {
                    Ok(Some(_)) => Crashed,
                    Ok(None) => Running,
                    Err(_) => Unknown,
                });
            }
        }
        if pid_alive(pid) {
            Ok(Running)
        } else {
            Ok(Crashed)
        }
    }

    fn start(&self, service: &Service) -> Result<ServiceState> {
        let result = self.start_inner(service);
        self.record(service, "start", &result);
        result
    }

    fn stop(&self, service: &Service, timeout: Duration) -> Result<ServiceState> {
        let result = self.stop_inner(service, timeout);
        self.record(service, "stop", &result);
        result
    }
}

impl PlainProcessController {
    fn start_inner(&self, service: &Service) -> Result<ServiceState> {
        let spec = service
            .process
            .as_ref()
            .ok_or_else(|| ServicesError::NoProcessSpec {
                id: service.id.clone(),
            })?;
        if self.state(service)? == Running {
            return Err(ServicesError::AlreadyRunning {
                id: service.id.clone(),
            });
        }
        self.reap_children();
        let child = spawn_detached(spec, &self.log_file(service))?;
        let pid = child.id();
        if let Ok(mut children) = self.lock_children() {
            children.insert(pid, child);
        }
        self.write_pid(service, pid)?;
        Ok(Running)
    }

    fn stop_inner(&self, service: &Service, timeout: Duration) -> Result<ServiceState> {
        let pid = match self.read_pid(service)? {
            Some(pid) => pid,
            None => {
                return Err(ServicesError::NotRunning {
                    id: service.id.clone(),
                })
            }
        };
        if !pid_alive(pid) {
            // Stale pid file from a crashed/exited process: clean up, but
            // report the truth — there was nothing running.
            self.remove_pid_file(service);
            self.forget_child(pid);
            return Err(ServicesError::NotRunning {
                id: service.id.clone(),
            });
        }

        terminate_graceful(pid)?;
        if wait_until_dead(self, pid, timeout)? {
            return self.finish_stop(service, pid);
        }

        force_terminate(pid)?;
        if wait_until_dead(self, pid, FORCE_KILL_GRACE)? {
            return self.finish_stop(service, pid);
        }
        Err(ServicesError::ForceKillFailed {
            id: service.id.clone(),
        })
    }
}

impl PlainProcessController {
    fn finish_stop(&self, service: &Service, pid: u32) -> Result<ServiceState> {
        self.forget_child(pid);
        self.remove_pid_file(service);
        Ok(Stopped)
    }
}

/// Poll until `pid` is gone or `timeout` elapses. Reaps our own children so a
/// zombie is correctly seen as dead.
fn wait_until_dead(
    controller: &PlainProcessController,
    pid: u32,
    timeout: Duration,
) -> Result<bool> {
    let deadline = Instant::now() + timeout;
    loop {
        let (owned, exited) = {
            let mut owned = false;
            let mut exited = false;
            if let Ok(mut children) = controller.lock_children() {
                if let Some(child) = children.get_mut(&pid) {
                    owned = true;
                    exited = matches!(child.try_wait(), Ok(Some(_)));
                }
            }
            (owned, exited)
        };
        match (owned, exited) {
            (_, true) => return Ok(true),
            (true, false) => {}
            (false, _) => {
                if !pid_alive(pid) {
                    return Ok(true);
                }
            }
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// Spawn `spec` detached from our lifetime: its own process group (Unix) or
/// its own detached console (Windows), stdin closed, stdout/stderr appended
/// to `log_path` (decision D-017 — `langowanserver logs <svc>` tails this
/// file). If the log file cannot be created the spawn is an explicit error:
/// output silently vanishing is worse than a failed start.
fn spawn_detached(spec: &ProcessSpec, log_path: &Path) -> Result<Child> {
    let Some(program) = spec.start.first() else {
        return Err(ServicesError::EmptyCommand);
    };
    if program.trim().is_empty() {
        return Err(ServicesError::EmptyCommand);
    }
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).map_err(|source| ServicesError::RunDirIo {
            path: parent.display().to_string(),
            source,
        })?;
    }
    let log_file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map_err(|source| ServicesError::RunDirIo {
            path: log_path.display().to_string(),
            source,
        })?;
    let log_file_stderr = log_file
        .try_clone()
        .map_err(|source| ServicesError::RunDirIo {
            path: log_path.display().to_string(),
            source,
        })?;

    let mut command = Command::new(program);
    command.args(&spec.start[1..]);
    if let Some(dir) = &spec.working_dir {
        command.current_dir(dir);
    }
    for (key, value) in &spec.env {
        command.env(key, value);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(log_file_stderr));

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Own process group: the child survives the CLI exiting and is not
        // hit by terminal-originated signals aimed at the foreground group.
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }

    command.spawn().map_err(|source| ServicesError::Spawn {
        program: program.clone(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use langowanserver_core::service::ServiceKind;
    use std::collections::BTreeMap;

    const NEVER_PID: u32 = u32::MAX;

    fn svc(id: &str, start: &[&str]) -> Service {
        Service {
            id: id.to_string(),
            display_name: id.to_string(),
            kind: ServiceKind::Tool,
            enabled: true,
            ports: vec![],
            process: Some(ProcessSpec {
                start: start.iter().map(|s| s.to_string()).collect(),
                working_dir: None,
                env: BTreeMap::new(),
                pid_file: None,
            }),
            management: None,
            runtime: None,
        }
    }

    fn svc_no_process(id: &str) -> Service {
        Service {
            id: id.to_string(),
            display_name: id.to_string(),
            kind: ServiceKind::Tool,
            enabled: true,
            ports: vec![],
            process: None,
            management: None,
            runtime: None,
        }
    }

    #[cfg(unix)]
    fn have(bin: &str) -> bool {
        Command::new("sh")
            .args(["-c", &format!("command -v {bin} >/dev/null 2>&1")])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    #[cfg(windows)]
    fn have(bin: &str) -> bool {
        Command::new("where")
            .arg(bin)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    #[test]
    fn unknown_state_without_process_spec() {
        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc_no_process("headless");
        assert_eq!(controller.state(&service).unwrap(), Unknown);
        assert!(matches!(
            controller.start(&service),
            Err(ServicesError::NoProcessSpec { .. })
        ));
    }

    #[test]
    fn stale_pid_file_reports_crashed() {
        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc("ghost", &["sh", "-c", "true"]);
        controller.write_pid(&service, NEVER_PID).unwrap();
        assert_eq!(controller.state(&service).unwrap(), Crashed);
        assert!(matches!(
            controller.stop(&service, Duration::from_secs(1)),
            Err(ServicesError::NotRunning { .. })
        ));
        // stop cleaned the stale pid file
        assert_eq!(controller.state(&service).unwrap(), Stopped);
    }

    #[test]
    fn corrupt_pid_file_is_an_explicit_error() {
        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc("broken", &["sh", "-c", "true"]);
        fs::write(controller.pid_file(&service), "not-a-pid").unwrap();
        assert!(matches!(
            controller.state(&service),
            Err(ServicesError::InvalidPidFile { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn start_stop_lifecycle_with_sleep() {
        if !have("sleep") {
            eprintln!("skipping: `sleep` not present");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc("sleeper", &["sleep", "60"]);

        assert_eq!(controller.state(&service).unwrap(), Stopped);
        assert!(matches!(
            controller.stop(&service, Duration::from_secs(1)),
            Err(ServicesError::NotRunning { .. })
        ));

        let state = controller.start(&service).unwrap();
        assert_eq!(state, Running);
        let pid = controller.running_pid(&service).unwrap().expect("pid");
        assert_eq!(controller.state(&service).unwrap(), Running);
        assert!(pid_alive(pid));

        let state = controller.stop(&service, Duration::from_secs(10)).unwrap();
        assert_eq!(state, Stopped);
        assert!(!pid_alive(pid));
        assert!(!controller.pid_file(&service).exists());
        assert_eq!(controller.state(&service).unwrap(), Stopped);
        assert!(matches!(
            controller.stop(&service, Duration::from_secs(1)),
            Err(ServicesError::NotRunning { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn start_twice_errors_already_running() {
        if !have("sleep") {
            eprintln!("skipping: `sleep` not present");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc("double", &["sleep", "60"]);
        controller.start(&service).unwrap();
        assert!(matches!(
            controller.start(&service),
            Err(ServicesError::AlreadyRunning { .. })
        ));
        controller.stop(&service, Duration::from_secs(10)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn graceful_timeout_falls_back_to_hard_kill() {
        // NOTE: bash's `trap '' TERM` does NOT survive SIGTERM reliably in
        // non-interactive mode; perl's $SIG{TERM}='IGNORE' (SIG_IGN) does.
        if !have("perl") {
            eprintln!("skipping: `perl` not present");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc(
            "stubborn",
            &[
                "perl",
                "-e",
                "$SIG{TERM}='IGNORE'; select(undef,undef,undef,60)",
            ],
        );
        controller.start(&service).unwrap();
        // Give the child time to reach its signal-handler setup: a SIGTERM
        // during perl startup (default disposition) would just kill it and
        // defeat the purpose of this test.
        std::thread::sleep(Duration::from_millis(600));

        let started = Instant::now();
        let state = controller.stop(&service, Duration::from_secs(1)).unwrap();
        let elapsed = started.elapsed();
        assert_eq!(state, Stopped);
        assert!(
            elapsed >= Duration::from_secs(1),
            "graceful window honored: {elapsed:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn zero_timeout_goes_straight_to_force_kill() {
        if !have("sleep") {
            eprintln!("skipping: `sleep` not present");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc("zerotimeout", &["sleep", "60"]);
        controller.start(&service).unwrap();

        let started = Instant::now();
        let state = controller.stop(&service, Duration::ZERO).unwrap();
        assert_eq!(state, Stopped);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "no graceful wait expected: {:?}",
            started.elapsed()
        );
    }

    #[cfg(unix)]
    #[test]
    fn env_and_working_dir_reach_the_process() {
        if !have("sh") {
            eprintln!("skipping: `sh` not present");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let workdir = tempfile::tempdir().unwrap();
        let mut env = BTreeMap::new();
        env.insert("LGWS_TEST_VAR".to_string(), "hello".to_string());
        let mut service = svc("writer", &["sh", "-c", "echo $LGWS_TEST_VAR > out.txt"]);
        if let Some(spec) = service.process.as_mut() {
            spec.working_dir = Some(workdir.path().to_path_buf());
            spec.env = env;
        }
        let controller = PlainProcessController::new(dir.path());
        controller.start(&service).unwrap();
        // The writer exits immediately; poll the output file for a moment.
        let mut found = false;
        for _ in 0..40 {
            if let Ok(text) = fs::read_to_string(workdir.path().join("out.txt")) {
                assert_eq!(text.trim(), "hello");
                found = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(found, "env/working_dir were not applied");
        // exited child: state must be Crashed, not Running (no zombie lie)
        for _ in 0..20 {
            if controller.state(&service).unwrap() == Crashed {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(controller.state(&service).unwrap(), Crashed);
    }

    #[cfg(unix)]
    #[test]
    fn start_redirects_output_to_the_service_log() {
        if !have("sh") {
            eprintln!("skipping: `sh` not present");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc("logger", &["sh", "-c", "echo log-line-from-child"]);
        controller.start(&service).unwrap();
        let log_path = controller.log_file(&service);
        // The parent pre-creates the file (empty); poll until the child's
        // output actually lands.
        let mut found = false;
        for _ in 0..40 {
            if fs::read_to_string(&log_path)
                .map(|text| text.contains("log-line-from-child"))
                .unwrap_or(false)
            {
                found = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(found, "service log file never received the child's output");
    }

    #[cfg(unix)]
    #[test]
    fn logtail_follows_the_service_log_across_rotation() {
        if !have("sh") {
            eprintln!("skipping: `sh` not present");
            return;
        }
        use crate::logtail::tail_with;
        use std::time::{Duration, Instant};

        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc("rotator", &["sh", "-c", "echo from-service; sleep 30"]);
        controller.start(&service).unwrap();
        let log_path = controller.log_file(&service);
        // Wait for the child's output to land.
        let mut started = false;
        for _ in 0..40 {
            if log_path.exists()
                && fs::read_to_string(&log_path)
                    .map(|t| t.contains("from-service"))
                    .unwrap_or(false)
            {
                started = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(started, "log never received the child's output");

        // Simulate an external rotation, then follow into the new file.
        controller.stop(&service, Duration::from_secs(5)).unwrap();
        fs::rename(&log_path, dir.path().join("rotator.log.1")).unwrap();
        fs::write(&log_path, "after-rotation\n").unwrap();
        let mut tailer = tail_with(&log_path, true, Duration::from_millis(20));
        tailer.follow_deadline = Some(Instant::now() + Duration::from_secs(5));
        let mut lines: Vec<String> = Vec::new();
        for item in tailer {
            lines.push(item.unwrap());
        }
        assert!(lines.contains(&"after-rotation".to_string()), "{lines:?}");
    }

    #[cfg(unix)]
    #[test]
    fn event_log_receives_start_and_stop_outcomes() {
        if !have("sleep") {
            eprintln!("skipping: `sleep` not present");
            return;
        }
        use crate::events::EventLog;
        use std::sync::Arc;

        let dir = tempfile::tempdir().unwrap();
        let log = Arc::new(EventLog::new(dir.path().join("service-events.jsonl")));
        let controller = PlainProcessController::with_event_log(dir.path(), Arc::clone(&log));
        let service = svc("evented", &["sleep", "60"]);

        controller.start(&service).unwrap();
        controller.stop(&service, Duration::from_secs(10)).unwrap();

        let ring = log.ring_snapshot();
        assert_eq!(ring.len(), 2, "{ring:?}");
        assert_eq!(ring[0].action, "start");
        assert_eq!(ring[0].backend, "plain");
        assert_eq!(ring[0].outcome, "ok");
        assert!(ring[0].detail.contains("Running"), "{}", ring[0].detail);
        assert_eq!(ring[1].action, "stop");
        assert_eq!(ring[1].outcome, "ok");

        // failures are recorded too
        assert!(matches!(
            controller.stop(&service, Duration::from_secs(1)),
            Err(ServicesError::NotRunning { .. })
        ));
        let ring = log.ring_snapshot();
        assert_eq!(ring.len(), 3);
        assert_eq!(ring[2].outcome, "error");
        assert!(ring[2].detail.contains("not running"));
    }

    #[cfg(windows)]
    #[test]
    fn start_stop_lifecycle_with_ping() {
        if !have("ping") {
            eprintln!("skipping: `ping` not present");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let controller = PlainProcessController::new(dir.path());
        let service = svc("pinger", &["ping", "-n", "60", "127.0.0.1"]);

        assert_eq!(controller.state(&service).unwrap(), Stopped);
        controller.start(&service).unwrap();
        assert_eq!(controller.state(&service).unwrap(), Running);
        let state = controller.stop(&service, Duration::from_secs(3)).unwrap();
        assert_eq!(state, Stopped);
        assert_eq!(controller.state(&service).unwrap(), Stopped);
    }
}
