//! Integration test: drives the real `langowanserver` binary against a
//! generated stack file (status → start → status → stop → status).
//!
//! Skips when the platform helper (`sleep` on Unix, `ping` on Windows) is
//! absent — the milestone rules require skip-if-absent, not fake failures.

use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(unix)]
const START_CMD: &[&str] = &["sleep", "120"];
#[cfg(windows)]
const START_CMD: &[&str] = &["ping", "-n", "120", "127.0.0.1"];

#[cfg(unix)]
const STOP_TIMEOUT: &str = "15";
#[cfg(windows)]
// taskkill without /F may fail on console apps; the controller then force-
// kills after the timeout. Keep the test fast on Windows.
const STOP_TIMEOUT: &str = "2";

fn helper_available() -> bool {
    #[cfg(unix)]
    {
        Command::new("sh")
            .args(["-c", "command -v sleep >/dev/null 2>&1"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(windows)]
    {
        Command::new("where")
            .arg("ping")
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

fn run_cli(args: &[&str], cwd: &Path) -> (bool, String) {
    // File-backed capture avoids waiting for EOF on anonymous pipes that a
    // detached Windows service process can keep inherited after the CLI exits.
    let stdout = tempfile::NamedTempFile::new().expect("failed to create CLI stdout capture");
    let stderr = tempfile::NamedTempFile::new().expect("failed to create CLI stderr capture");
    let mut out = Command::new(env!("CARGO_BIN_EXE_langowanserver"))
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(stdout.reopen().expect("failed to open CLI stdout capture"))
        .stderr(stderr.reopen().expect("failed to open CLI stderr capture"))
        .spawn()
        .expect("failed to spawn the langowanserver binary");
    let status = out
        .wait()
        .expect("failed to wait for the langowanserver binary");
    let stdout = std::fs::read_to_string(stdout.path()).expect("failed to read CLI stdout capture");
    let stderr = std::fs::read_to_string(stderr.path()).expect("failed to read CLI stderr capture");
    (status.success(), format!("{stdout}{stderr}"))
}

#[test]
fn status_start_stop_flow() {
    if !helper_available() {
        eprintln!("skipping: helper binary (`sleep`/`ping`) not present");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let stack_path = dir.path().join("langowanserver.toml");
    let stack_str = format!(
        "[stack]\nname = \"cli-test\"\n\n[service.demo-sleeper]\ndisplay_name = \"Demo Sleeper\"\nkind = \"tool\"\nenabled = true\nports = [{{ port = 18080, protocol = \"tcp\", label = \"demo\" }}]\n\n[service.demo-sleeper.process]\nstart = [\"{}\", \"{}\"]\n",
        START_CMD[0],
        START_CMD[1..].join("\", \"")
    );
    std::fs::write(&stack_path, stack_str).unwrap();
    let stack_arg = stack_path.to_string_lossy().to_string();

    // status: stopped
    let (ok, out) = run_cli(&["--stack", &stack_arg, "status"], dir.path());
    assert!(ok, "status failed: {out}");
    assert!(
        out.contains("demo-sleeper") && out.contains("stopped"),
        "{out}"
    );
    assert!(out.contains("18080/tcp=free"), "{out}");

    // start
    let (ok, out) = run_cli(
        &["--stack", &stack_arg, "start", "demo-sleeper"],
        dir.path(),
    );
    assert!(ok, "start failed: {out}");
    assert!(out.contains("started `demo-sleeper`"), "{out}");

    // status: running with pid; port now in use by nothing (sleep doesn't
    // listen) — assert the port line exists either way
    let (ok, out) = run_cli(&["--stack", &stack_arg, "status"], dir.path());
    assert!(ok, "status after start failed: {out}");
    assert!(
        out.contains("running (pid ") && out.contains("18080/tcp="),
        "{out}"
    );

    // double start: explicit error, exit code 1
    let (ok, out) = run_cli(
        &["--stack", &stack_arg, "start", "demo-sleeper"],
        dir.path(),
    );
    assert!(!ok, "second start must fail");
    assert!(out.contains("already running"), "{out}");

    // stop
    let (ok, out) = run_cli(
        &[
            "--stack",
            &stack_arg,
            "stop",
            "demo-sleeper",
            "--timeout",
            STOP_TIMEOUT,
        ],
        dir.path(),
    );
    assert!(ok, "stop failed: {out}");
    assert!(out.contains("stopped `demo-sleeper`"), "{out}");

    // status: stopped again
    let (ok, out) = run_cli(&["--stack", &stack_arg, "status"], dir.path());
    assert!(ok, "status after stop failed: {out}");
    assert!(
        out.contains("stopped") && !out.contains("running (pid"),
        "{out}"
    );

    // stop when not running: explicit error, exit code 1
    let (ok, out) = run_cli(
        &[
            "--stack",
            &stack_arg,
            "stop",
            "demo-sleeper",
            "--timeout",
            STOP_TIMEOUT,
        ],
        dir.path(),
    );
    assert!(!ok, "stop of a stopped service must fail");
    assert!(out.contains("not running"), "{out}");

    // unknown service: explicit error listing available ids
    let (ok, out) = run_cli(&["--stack", &stack_arg, "start", "nope"], dir.path());
    assert!(!ok, "unknown service must fail");
    assert!(
        out.contains("no service `nope`") && out.contains("demo-sleeper"),
        "{out}"
    );
}

#[test]
fn alias_binary_lsrv_works() {
    let out = Command::new(env!("CARGO_BIN_EXE_lsrv"))
        .arg("--version")
        .output()
        .expect("failed to spawn lsrv");
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("langowanserver 0.1.0"), "{text}");
}

#[test]
fn missing_stack_file_is_an_explicit_error() {
    let dir = tempfile::tempdir().unwrap();
    let (ok, out) = run_cli(&["status"], dir.path());
    assert!(!ok);
    assert!(out.contains("no stack file"), "{out}");
}
