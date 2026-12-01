//! Integration tests for the M2 CLI surface, driven through the real
//! `langowanserver` binary:
//!
//! 1. `management = "native"` services with the plain fallback active
//!    (`LANGOWANSERVER_FORCE_PLAIN=1`, deterministic on every CI runner):
//!    `service install` refuses loudly, start/stop work through the fallback,
//!    and `logs --events` shows the recorded actions.
//! 2. PostgreSQL/MongoDB runtime deferral (tech_debt #21): explicit refusal,
//!    no silent control.
//! 3. Port-conflict reporting with the owning pid (Linux: /proc-based owner;
//!    other platforms fall back to "owner unknown").
//!
//! Everything exercised here runs in CI (Linux path + plain fallback, per the
//! milestone honesty note); the native SCM/launchd/systemd paths need the
//! manual checklist in docs/service-control.md.

use std::net::TcpListener;
use std::path::Path;
use std::process::Command;

fn helper_available() -> bool {
    Command::new("sh")
        .args(["-c", "command -v sleep >/dev/null 2>&1"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn run_cli(args: &[&str], cwd: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_langowanserver"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("failed to spawn the langowanserver binary");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

const NATIVE_STACK: &str = r#"
[stack]
name = "m2-native-test"

[service.native-sleeper]
display_name = "Native sleeper"
kind = "tool"
enabled = true
management = "native"

[service.native-sleeper.process]
start = ["sleep", "120"]

[service.mongo]
display_name = "Mongo deferred"
kind = "database"
enabled = true
runtime = "mongodb"
management = "native"

[service.mongo.process]
start = ["sleep", "120"]
"#;

fn write_stack(dir: &Path) -> String {
    let path = dir.join("langowanserver.toml");
    std::fs::write(&path, NATIVE_STACK).unwrap();
    path.to_string_lossy().to_string()
}

/// Forces the deterministic plain fallback for every CLI child process this
/// test binary spawns (documented escape hatch, scope 3).
fn force_plain_fallback() {
    std::env::set_var("LANGOWANSERVER_FORCE_PLAIN", "1");
}

#[test]
fn native_fallback_lifecycle_and_event_log() {
    if !helper_available() {
        eprintln!("skipping: `sleep` not present");
        return;
    }
    force_plain_fallback();
    let dir = tempfile::tempdir().unwrap();
    let stack_arg = write_stack(dir.path());

    // `service install` refuses loudly in fallback mode — no silent success.
    let (ok, out) = run_cli(
        &[
            "--stack",
            &stack_arg,
            "service",
            "install",
            "native-sleeper",
        ],
        dir.path(),
    );
    assert!(!ok, "fallback install must fail");
    assert!(
        out.contains("cannot be registered natively here") && out.contains("plain-process"),
        "{out}"
    );

    // start/stop work through the plain fallback…
    let (ok, out) = run_cli(
        &["--stack", &stack_arg, "start", "native-sleeper"],
        dir.path(),
    );
    assert!(ok, "fallback start failed: {out}");
    assert!(out.contains("started `native-sleeper`"), "{out}");

    // …and status marks the management mode honestly.
    let (ok, out) = run_cli(&["--stack", &stack_arg, "status"], dir.path());
    assert!(ok, "status failed: {out}");
    assert!(
        out.contains("[native → plain-fallback: forced by LANGOWANSERVER_FORCE_PLAIN=1]"),
        "{out}"
    );
    assert!(out.contains("running (via plain-fallback)"), "{out}");

    let (ok, out) = run_cli(
        &[
            "--stack",
            &stack_arg,
            "stop",
            "native-sleeper",
            "--timeout",
            "15",
        ],
        dir.path(),
    );
    assert!(ok, "fallback stop failed: {out}");

    // the service-action event log recorded both actions
    let (ok, out) = run_cli(&["--stack", &stack_arg, "logs", "--events"], dir.path());
    assert!(ok, "logs --events failed: {out}");
    assert!(out.contains("plain-fallback"), "{out}");
    assert!(out.contains("start"), "{out}");
    assert!(out.contains("stop"), "{out}");
    assert!(out.contains("native-sleeper"), "{out}");

    // --lines N truncates from the end (last event only)
    let (ok, out) = run_cli(
        &["--stack", &stack_arg, "logs", "--events", "--lines", "1"],
        dir.path(),
    );
    assert!(ok);
    assert!(out.contains("stop"), "{out}");
    assert!(!out.contains("start    "), "{out}");
}

#[test]
fn postgres_and_mongo_native_control_is_refused() {
    force_plain_fallback();
    let dir = tempfile::tempdir().unwrap();
    let stack_arg = write_stack(dir.path());

    let (ok, out) = run_cli(&["--stack", &stack_arg, "start", "mongo"], dir.path());
    assert!(!ok, "mongodb start must be refused");
    assert!(
        out.contains("milestone M5") && out.contains("tech_debt #21"),
        "{out}"
    );

    let (ok, out) = run_cli(&["--stack", &stack_arg, "status"], dir.path());
    assert!(ok, "status still succeeds");
    assert!(
        out.contains("ERROR: service control for runtime `mongodb`"),
        "{out}"
    );

    let (ok, out) = run_cli(
        &["--stack", &stack_arg, "service", "install", "mongo"],
        dir.path(),
    );
    assert!(!ok, "mongodb install must be refused");
    assert!(out.contains("milestone M5"), "{out}");
}

#[test]
fn status_reports_the_port_owner_pid() {
    // Hold a port from the test process itself; the CLI must name the pid.
    let listener = match TcpListener::bind(("127.0.0.1", 18191)) {
        Ok(listener) => listener,
        Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => {
            eprintln!("skipping: test port 18191 already bound on this host");
            return;
        }
        Err(err) => panic!("bind failed: {err}"),
    };
    let dir = tempfile::tempdir().unwrap();
    let stack_path = dir.path().join("langowanserver.toml");
    std::fs::write(
        &stack_path,
        r#"
[stack]
name = "m2-port-test"

[service.port-holder]
display_name = "Port holder probe"
kind = "tool"
enabled = true
ports = [{ port = 18191, protocol = "tcp", label = "probe" }]

[service.port-holder.process]
start = ["sleep", "120"]
"#,
    )
    .unwrap();
    let stack_arg = stack_path.to_string_lossy().to_string();
    let (ok, out) = run_cli(&["--stack", &stack_arg, "status"], dir.path());
    assert!(ok, "status failed: {out}");
    assert!(out.contains("18191/tcp=in-use"), "{out}");
    // Linux CI resolves the owner through /proc; other platforms may only
    // say "owner unknown" (tool missing) — both are honest.
    #[cfg(target_os = "linux")]
    {
        let expected = format!("in-use by pid {}", std::process::id());
        assert!(out.contains(&expected), "{out}");
    }
    drop(listener);
    let (ok, out) = run_cli(&["--stack", &stack_arg, "status"], dir.path());
    assert!(ok);
    assert!(out.contains("18191/tcp=free"), "{out}");
}
