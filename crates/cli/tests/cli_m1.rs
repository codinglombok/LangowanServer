//! M1 integration tests for the new CLI commands: `logs`, `install`,
//! `presets`.
//!
//! `install` is exercised end-to-end against a local file server (see the
//! downloader tests for the server helper), plus the honesty error for an
//! unknown runtime. `logs` runs against a real started service; `presets`
//! against the committed `stacks/` directory.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;

fn repo_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

use std::path::PathBuf;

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

fn helper_available() -> bool {
    #[cfg(unix)]
    {
        Command::new("sh")
            .args(["-c", "command -v sh >/dev/null 2>&1"])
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

#[cfg(unix)]
const START_CMD: &[&str] = &["sh", "-c", "echo log-marker-from-service; sleep 120"];
#[cfg(windows)]
const START_CMD: &[&str] = &["ping", "-n", "120", "127.0.0.1"];

#[test]
fn logs_shows_service_output_and_errors_honestly() {
    if !helper_available() {
        eprintln!("skipping: helper binary not present");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("langowanserver.toml"),
        r#"
[stack]
name = "logs-test"

[service.echo-svc]
display_name = "Echo service"
kind = "tool"
enabled = true

[service.echo-svc.process]
start = ["SH_PLACEHOLDER_0", "SH_PLACEHOLDER_1"]
"#,
    )
    .unwrap();

    // Windows services get a ping command; Unix the echo marker.
    let start_literal = START_CMD
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join("\", \"");
    let content = std::fs::read_to_string(dir.path().join("langowanserver.toml"))
        .unwrap()
        .replace(
            "start = [\"SH_PLACEHOLDER_0\", \"SH_PLACEHOLDER_1\"]",
            &format!(
                "start = [{}]",
                start_literal
                    .split("\", \"")
                    .map(|s| format!("\"{s}\""))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    std::fs::write(dir.path().join("langowanserver.toml"), content).unwrap();

    let stack_arg = format!(
        "--stack={}",
        dir.path().join("langowanserver.toml").display()
    );

    // Unknown service: the honesty error lists what exists.
    let (ok, out) = run_cli(&["logs", "nope", &stack_arg], dir.path());
    assert!(!ok, "logs for an unknown service must fail");
    assert!(
        out.contains("no service `nope`") && out.contains("echo-svc"),
        "{out}"
    );

    let (ok, out) = run_cli(&["start", "echo-svc", &stack_arg], dir.path());
    assert!(ok, "start failed: {out}");

    let mut found = false;
    for _ in 0..30 {
        let (_, out) = run_cli(&["logs", "echo-svc", &stack_arg], dir.path());
        if out.contains("log-marker-from-service") {
            found = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert!(found, "`logs` never showed the service output");
    let _ = run_cli(&["stop", "echo-svc", &stack_arg], dir.path());
}

#[test]
fn install_unknown_runtime_lists_supported() {
    let dir = tempfile::tempdir().unwrap();
    let manifests = dir.path().join("manifests");
    std::fs::create_dir_all(&manifests).unwrap();
    std::fs::write(
        manifests.join("demo.toml"),
        r#"
id = "demo"
display_name = "Demo runtime"
category = "tool"
homepage = "https://example.invalid/"

[[versions]]
version = "1.0.0"

[[versions.packages]]
target = "linux-x64"
url = "https://example.invalid/demo.zip"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
archive = "zip"
binaries = ["demo"]
"#,
    )
    .unwrap();
    let (ok, out) = run_cli(
        &[
            "install",
            "notaruntime",
            "--version",
            "1.0.0",
            "--manifests",
            manifests.to_str().unwrap(),
        ],
        dir.path(),
    );
    assert!(!ok, "installing an unknown runtime must fail");
    assert!(
        out.contains("supported runtimes: demo"),
        "honesty error must list supported runtimes: {out}"
    );
}

#[test]
fn install_missing_version_lists_available_versions() {
    let dir = tempfile::tempdir().unwrap();
    let manifests = dir.path().join("manifests");
    std::fs::create_dir_all(&manifests).unwrap();
    std::fs::write(
        manifests.join("demo.toml"),
        r#"
id = "demo"
display_name = "Demo runtime"
category = "tool"
homepage = "https://example.invalid/"

[[versions]]
version = "1.0.0"

[[versions.packages]]
target = "linux-x64"
url = "https://example.invalid/demo.zip"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
archive = "zip"
binaries = ["demo"]

[[versions]]
version = "2.0.0"

[[versions.packages]]
target = "linux-x64"
url = "https://example.invalid/demo.zip"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
archive = "zip"
binaries = ["demo"]
"#,
    )
    .unwrap();
    let (ok, out) = run_cli(
        &[
            "install",
            "demo",
            "--manifests",
            manifests.to_str().unwrap(),
        ],
        dir.path(),
    );
    assert!(!ok, "install without --version must fail");
    assert!(out.contains("available versions"), "{out}");
}

#[test]
fn install_end_to_end_against_local_server() {
    // Local file server serving the benign testdata zip.
    let bytes = std::fs::read(repo_dir().join("testdata/zip-ok.zip")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let body_len = bytes.len();
    let handle = std::thread::spawn(move || {
        // Serve a single request (the test performs exactly one install).
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = Vec::new();
            let mut byte = [0u8; 1];
            while !(buf.ends_with(b"\r\n\r\n")) {
                if stream.read(&mut byte).unwrap_or(0) == 0 {
                    break;
                }
                buf.push(byte[0]);
            }
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {body_len}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&bytes);
            let _ = stream.flush();
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let manifests = dir.path().join("manifests");
    std::fs::create_dir_all(&manifests).unwrap();
    let sha = {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(std::fs::read(repo_dir().join("testdata/zip-ok.zip")).unwrap());
        hex::encode(h.finalize())
    };
    let url = format!("http://{addr}/zip-ok.zip");
    std::fs::write(
        manifests.join("demo.toml"),
        format!(
            r#"
id = "demo"
display_name = "Demo runtime"
category = "tool"
homepage = "https://example.invalid/"

[[versions]]
version = "1.0.0"

[[versions.packages]]
target = "{target}"
url = "{url}"
sha256 = "{sha}"
archive = "zip"
binaries = ["hello.txt"]
"#,
            target = current_target_str(),
            url = url,
            sha = sha,
        ),
    )
    .unwrap();

    let (ok, out) = run_cli(
        &[
            "install",
            "demo",
            "--version",
            "1.0.0",
            "--manifests",
            manifests.to_str().unwrap(),
            "--install-root",
            dir.path().join("runtimes").to_str().unwrap(),
        ],
        dir.path(),
    );
    assert!(ok, "install must succeed: {out}");
    assert!(out.contains("installed `demo` 1.0.0"), "{out}");
    assert!(out.contains("checksum verified"), "{out}");
    let installed = dir.path().join("runtimes/demo/1.0.0");
    assert!(installed.join("hello.txt").exists());
    assert!(installed.join("provenance.json").exists());

    handle.join().unwrap();

    // Second install of the same runtime/version must refuse (no overwrite).
    let (ok, out) = run_cli(
        &[
            "install",
            "demo",
            "--version",
            "1.0.0",
            "--manifests",
            manifests.to_str().unwrap(),
            "--install-root",
            dir.path().join("runtimes").to_str().unwrap(),
        ],
        dir.path(),
    );
    assert!(!ok, "second install must refuse to overwrite");
    assert!(out.contains("already installed"), "{out}");
}

fn current_target_str() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "windows-x64",
        ("windows", "aarch64") => "windows-arm64",
        ("macos", "x86_64") => "mac-os-x64",
        ("macos", "aarch64") => "mac-os-arm64",
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        _ => "linux-x64",
    }
}

#[test]
fn presets_lists_the_committed_presets() {
    let stacks = repo_dir().join("stacks");
    let (ok, out) = run_cli(
        &["presets", "--stacks-dir", stacks.to_str().unwrap()],
        &repo_dir(),
    );
    assert!(ok, "presets listing failed: {out}");
    for expected in [
        "lamp",
        "lemp",
        "php-sqlite",
        "php-postgresql",
        "mean-ish",
        "LAMP",
    ] {
        assert!(
            out.contains(expected),
            "presets output missing {expected}: {out}"
        );
    }
}
