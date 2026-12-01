//! M1 acceptance tests for the downloader pipeline.
//!
//! Covering the milestone prompt's test requirements:
//! * checksum verify — valid / corrupted / truncated
//! * zip-slip rejection using the crafted malicious archives committed under
//!   `testdata/` (repo root)
//! * resume-after-interrupt
//!
//! Every HTTP fixture in these tests is a local file server on 127.0.0.1:0
//! that records the requests it received, so tests can assert that a resume
//! actually sent a `Range` header instead of guessing.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use langowanserver_core::catalog::{
    ArchiveKind, ManifestCategory, PackageKind, PlatformPackage, RuntimeManifest, TargetOs,
};
use langowanserver_downloader::extract::extract;
use langowanserver_downloader::{
    DownloaderError, InstallLayout, InstallOptions, ManifestRegistry, Phase,
};
use tempfile::TempDir;

const ZIP_OK_SHA256: &str = "6a1d04c7f3ac20cde8387eb6d62e9283ff3219729d07285edd39800e59a7c627";

fn testdata(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata")
        .join(name)
}

fn read_bytes(name: &str) -> Vec<u8> {
    std::fs::read(testdata(name)).unwrap()
}

/// Minimal HTTP/1.1 file server: serves any GET whose path is in `routes`
/// (404 otherwise), understands `Range: bytes=N-` requests (206 + remainder),
/// records one line per request (`"GET <path> range=<start>"`). Dies when the
/// returned guard is dropped.
struct TestServer {
    base_url: String,
    requests: Arc<Mutex<Vec<String>>>,
    _guard: std::sync::mpsc::Sender<()>,
}

impl TestServer {
    fn spawn(routes: Vec<(String, Vec<u8>)>) -> Self {
        Self::spawn_with(routes, false)
    }

    /// `ignore_range` = answer 200 + full body even when a Range header is
    /// present (simulating servers without resume support).
    fn spawn_with(routes: Vec<(String, Vec<u8>)>, ignore_range: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let requests: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let req_log = Arc::clone(&requests);
        std::thread::spawn(move || {
            listener.set_nonblocking(false).unwrap();
            // Accept until the guard is dropped.
            while rx.try_recv().is_err() {
                let (mut stream, _) = match listener.accept() {
                    Ok(x) => x,
                    Err(_) => break,
                };
                if let Some((line, range_start)) = read_request(&mut stream) {
                    req_log.lock().unwrap().push(format!(
                        "{line} range={}",
                        range_start
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| "-".to_string())
                    ));
                    let path = line.split_whitespace().nth(1).unwrap_or("/");
                    let route = routes
                        .iter()
                        .find(|(p, _)| *p == path.trim_start_matches('/'));
                    let body: &[u8] = route.map(|(_, b)| b.as_slice()).unwrap_or(b"");
                    if route.is_none() {
                        let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                        let _ = stream.write_all(resp.as_bytes());
                        let _ = stream.flush();
                        continue;
                    }
                    if let Some(start) = range_start.filter(|_| !ignore_range) {
                        let slice = &body[start as usize..];
                        let header = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                            slice.len(),
                            start,
                            body.len() - 1,
                            body.len()
                        );
                        let _ = stream.write_all(header.as_bytes());
                        let _ = stream.write_all(slice);
                    } else {
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(header.as_bytes());
                        let _ = stream.write_all(body);
                    }
                    let _ = stream.flush();
                }
            }
        });
        Self {
            base_url: format!("http://{addr}"),
            requests,
            _guard: tx,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.base_url, path)
    }

    fn recorded(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

fn read_request(stream: &mut TcpStream) -> Option<(String, Option<u64>)> {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    // Read until end of headers.
    loop {
        match stream.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => {
                buf.push(byte[0]);
                if buf.ends_with(b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => return None,
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines = text.lines();
    let request_line = lines.next()?.to_string();
    let range_start = lines.find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case("range")
            .then(|| {
                let spec = v.trim().trim_start_matches("bytes=");
                let start = spec.split('-').next().unwrap_or("0");
                start.parse::<u64>().ok()
            })
            .flatten()
    });
    Some((request_line, range_start))
}

/// Build a minimal in-memory manifest for one package.
fn one_package_manifest(id: &str, version: &str, pkg: PlatformPackage) -> RuntimeManifest {
    RuntimeManifest {
        id: id.to_string(),
        display_name: id.to_string(),
        category: ManifestCategory::Tool,
        homepage: "https://example.invalid/".to_string(),
        versions: vec![langowanserver_core::catalog::RuntimeVersion {
            version: version.to_string(),
            packages: vec![pkg],
        }],
    }
}

fn zip_package(url: &str, sha256: &str) -> PlatformPackage {
    PlatformPackage {
        target: TargetOs::LinuxX64,
        url: url.to_string(),
        mirrors: vec![],
        sha256: sha256.to_string(),
        archive: ArchiveKind::Zip,
        strip_components: 0,
        binaries: vec!["bin/tool.sh".to_string()],
        variant: None,
        package_kind: PackageKind::Binary,
    }
}

async fn install(
    manifest: &RuntimeManifest,
    root: &TempDir,
    options: InstallOptions,
) -> Result<PathBuf, DownloaderError> {
    langowanserver_downloader::install_package(
        manifest,
        &manifest.versions[0].version.clone(),
        None,
        TargetOs::LinuxX64,
        &InstallLayout::new(root.path()),
        options,
        &langowanserver_downloader::progress::quiet(),
    )
    .await
}

#[tokio::test]
async fn install_zip_ok_checksum_valid_and_provenance_written() {
    let server = TestServer::spawn(vec![("ok.zip".into(), read_bytes("zip-ok.zip"))]);
    let root = TempDir::new().unwrap();
    let manifest = one_package_manifest(
        "demo",
        "1.0.0",
        zip_package(&server.url("ok.zip"), ZIP_OK_SHA256),
    );

    let dir = install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap();
    assert_eq!(dir, root.path().join("demo/1.0.0"));
    assert!(dir.join("hello.txt").exists());
    assert!(dir.join("bin/tool.sh").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("hello.txt")).unwrap(),
        "hello from langowanserver testdata\n"
    );
    let provenance = std::fs::read_to_string(dir.join("provenance.json")).unwrap();
    assert!(provenance.contains(&format!("\"url\": \"{}\"", server.url("ok.zip"))));
    assert!(provenance.contains(ZIP_OK_SHA256));
    // The workspace is cleaned up after a successful install.
    assert!(!root.path().join(".tmp-demo-1.0.0").exists());
}

#[tokio::test]
async fn corrupted_content_is_rejected_before_extraction() {
    let mut bytes = read_bytes("zip-ok.zip");
    bytes[10] ^= 0xFF; // flip one byte mid-file
    let server = TestServer::spawn(vec![("evil.zip".into(), bytes)]);
    let root = TempDir::new().unwrap();
    let manifest = one_package_manifest(
        "demo",
        "1.0.0",
        zip_package(&server.url("evil.zip"), ZIP_OK_SHA256),
    );

    let err = install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("checksum mismatch"), "{msg}");
    assert!(
        msg.contains(ZIP_OK_SHA256),
        "error names the expected checksum: {msg}"
    );
    assert!(matches!(err, DownloaderError::ChecksumMismatch { .. }));
    // Nothing installed, nothing half-installed.
    assert!(!root.path().join("demo").exists());
    assert!(!root.path().join(".tmp-demo-1.0.0").exists());
}

#[tokio::test]
async fn truncated_file_is_rejected() {
    let bytes = read_bytes("zip-ok.zip");
    let truncated = bytes[..bytes.len() - 40].to_vec();
    let server = TestServer::spawn(vec![("cut.zip".into(), truncated)]);
    let root = TempDir::new().unwrap();
    let manifest = one_package_manifest(
        "demo",
        "1.0.0",
        zip_package(&server.url("cut.zip"), ZIP_OK_SHA256),
    );

    let err = install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap_err();
    assert!(
        matches!(err, DownloaderError::ChecksumMismatch { .. }),
        "{err}"
    );
    assert!(!root.path().join("demo").exists());
}

#[tokio::test]
async fn zip_slip_evil_archive_is_rejected_with_nothing_extracted() {
    let server = TestServer::spawn(vec![("evil.zip".into(), read_bytes("zip-slip-evil.zip"))]);
    let root = TempDir::new().unwrap();
    let sha = langowanserver_downloader::fetch::sha256_of(&testdata("zip-slip-evil.zip"))
        .await
        .unwrap();
    let manifest = one_package_manifest(
        "slipper",
        "1.0.0",
        zip_package(&server.url("evil.zip"), &sha),
    );

    let err = install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("escape the install directory") || msg.contains("symlink"),
        "zip-slip must be called out: {msg}"
    );
    // The install root itself must contain no escaped payload: the parent of
    // root is where a `..`-traversal entry would have landed.
    let outside = root.path().parent().unwrap();
    assert!(!outside.join("escaped-traversal.txt").exists());
    assert!(!outside.join("tmp").join("absolute-escape.txt").exists());
    assert!(!root.path().join("slipper").exists());
}

#[tokio::test]
async fn tar_gz_slip_archive_is_rejected() {
    let server = TestServer::spawn(vec![(
        "evil.tar.gz".into(),
        read_bytes("tarslip-evil.tar.gz"),
    )]);
    let root = TempDir::new().unwrap();
    let sha = langowanserver_downloader::fetch::sha256_of(&testdata("tarslip-evil.tar.gz"))
        .await
        .unwrap();
    let mut pkg = zip_package(&server.url("evil.tar.gz"), &sha);
    pkg.archive = ArchiveKind::TarGz;
    let manifest = one_package_manifest("slipper", "1.0.0", pkg);

    let err = install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("symlink") || msg.contains("escape the install directory"),
        "tar slip must be called out: {msg}"
    );
    let outside = root.path().parent().unwrap();
    assert!(!outside.join("escaped-traversal.txt").exists());
}

#[tokio::test]
async fn resume_after_interrupt_continues_from_part_file() {
    let full = read_bytes("zip-ok.zip");
    let server = TestServer::spawn(vec![("ok.zip".into(), full.clone())]);
    let root = TempDir::new().unwrap();
    let manifest = one_package_manifest(
        "demo",
        "1.0.0",
        zip_package(&server.url("ok.zip"), ZIP_OK_SHA256),
    );

    // Simulate an interrupted first attempt: half of the bytes already on
    // disk in the deterministic workspace.
    let work = root.path().join(".tmp-demo-1.0.0");
    std::fs::create_dir_all(&work).unwrap();
    let half = &full[..full.len() / 2];
    std::fs::write(work.join("archive.part"), half).unwrap();

    let dir = install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap();
    assert!(dir.join("hello.txt").exists());
    let requests = server.recorded();
    let resumed_request = requests
        .iter()
        .find(|r| r.contains("range="))
        .expect("the resume attempt must have sent a Range header");
    assert!(
        resumed_request.contains(&format!("range={}", half.len() as u64)),
        "resume must continue from the part-file length: {resumed_request}"
    );
}

#[tokio::test]
async fn server_without_range_support_restarts_download_from_zero() {
    // A server that ignores the Range header (always answers 200) must still
    // yield a correct install: the downloader discards the stale prefix and
    // restarts instead of appending onto unrelated bytes.
    let full = read_bytes("zip-ok.zip");
    let server = TestServer::spawn_with(vec![("ok.zip".into(), full)], true);
    let root = TempDir::new().unwrap();
    let manifest = one_package_manifest(
        "demo",
        "1.0.0",
        zip_package(&server.url("ok.zip"), ZIP_OK_SHA256),
    );
    let work = root.path().join(".tmp-demo-1.0.0");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("archive.part"), b"stale-prefix-bytes").unwrap();

    install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap();
    let requests = server.recorded();
    assert!(
        requests.iter().any(|r| r.contains("range=")),
        "the client asked for a resume, the server just has no range support: {requests:?}"
    );
}

#[tokio::test]
async fn already_installed_is_an_explicit_error() {
    let server = TestServer::spawn(vec![("ok.zip".into(), read_bytes("zip-ok.zip"))]);
    let root = TempDir::new().unwrap();
    let manifest = one_package_manifest(
        "demo",
        "1.0.0",
        zip_package(&server.url("ok.zip"), ZIP_OK_SHA256),
    );
    install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap();

    let err = install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("already installed") && msg.contains("1.0.0"),
        "{msg}"
    );
}

#[tokio::test]
async fn mirror_failover_after_network_404_but_not_after_checksum_mismatch() {
    let good = read_bytes("zip-ok.zip");
    // Two servers: primary answers 404 (network-level failure), mirror serves
    // the real bytes.
    let primary = TestServer::spawn(vec![]);
    let mirror = TestServer::spawn(vec![("mirror.zip".into(), good)]);
    let root = TempDir::new().unwrap();
    let mut pkg = zip_package(&primary.url("missing.zip"), ZIP_OK_SHA256);
    pkg.mirrors = vec![mirror.url("mirror.zip")];
    let manifest = one_package_manifest("demo", "1.0.0", pkg);

    install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap();
    assert!(mirror.recorded().iter().any(|r| r.contains("mirror.zip")));

    // A mirror serving *different bytes* must hard-fail — never silently try
    // another source afterwards. Fresh root: the previous scenario installed
    // demo 1.0.0 already and installs never overwrite.
    let bad_mirror = TestServer::spawn(vec![("bad.zip".into(), b"hostile bytes".to_vec())]);
    let root2 = TempDir::new().unwrap();
    let mut pkg = zip_package(&primary.url("missing.zip"), ZIP_OK_SHA256);
    pkg.mirrors = vec![bad_mirror.url("bad.zip")];
    let manifest = one_package_manifest("demo", "1.0.0", pkg);
    let err = install(&manifest, &root2, InstallOptions::default())
        .await
        .unwrap_err();
    assert!(
        matches!(err, DownloaderError::ChecksumMismatch { .. }),
        "{err}"
    );
}

#[tokio::test]
async fn size_limit_is_enforced() {
    let server = TestServer::spawn(vec![("ok.zip".into(), read_bytes("zip-ok.zip"))]);
    let root = TempDir::new().unwrap();
    let manifest = one_package_manifest(
        "demo",
        "1.0.0",
        zip_package(&server.url("ok.zip"), ZIP_OK_SHA256),
    );
    let err = install(
        &manifest,
        &root,
        InstallOptions {
            max_bytes: 10,
            ..Default::default()
        },
    )
    .await
    .unwrap_err();
    assert!(
        matches!(err, DownloaderError::SizeLimitExceeded { .. }),
        "{err}"
    );
}

#[tokio::test]
async fn no_package_for_target_lists_available_targets() {
    let server = TestServer::spawn(vec![("ok.zip".into(), read_bytes("zip-ok.zip"))]);
    let root = TempDir::new().unwrap();
    let mut pkg = zip_package(&server.url("ok.zip"), ZIP_OK_SHA256);
    pkg.target = TargetOs::WindowsX64;
    let manifest = one_package_manifest("demo", "1.0.0", pkg);
    let err = install(&manifest, &root, InstallOptions::default())
        .await
        .unwrap_err();
    let msg = err.to_string();
    assert!(
        matches!(err, DownloaderError::NoPackageForTarget { .. })
            && msg.contains("WindowsX64")
            && msg.contains("LinuxX64"),
        "{msg}"
    );
}

#[tokio::test]
async fn unknown_variant_lists_available_variants() {
    let server = TestServer::spawn(vec![("ok.zip".into(), read_bytes("zip-ok.zip"))]);
    let root = TempDir::new().unwrap();
    let mut pkg = zip_package(&server.url("ok.zip"), ZIP_OK_SHA256);
    pkg.variant = Some("ts".to_string());
    let manifest = one_package_manifest("php-like", "1.0.0", pkg);
    let err = langowanserver_downloader::install_package(
        &manifest,
        "1.0.0",
        Some("nts"),
        TargetOs::LinuxX64,
        &InstallLayout::new(root.path()),
        InstallOptions::default(),
        &langowanserver_downloader::progress::quiet(),
    )
    .await
    .unwrap_err();
    let msg = err.to_string();
    assert!(
        matches!(err, DownloaderError::UnknownVariant { .. }) && msg.contains("ts"),
        "{msg}"
    );
}

#[tokio::test]
async fn progress_events_cover_every_phase() {
    let server = TestServer::spawn(vec![("ok.zip".into(), read_bytes("zip-ok.zip"))]);
    let root = TempDir::new().unwrap();
    let manifest = one_package_manifest(
        "demo",
        "1.0.0",
        zip_package(&server.url("ok.zip"), ZIP_OK_SHA256),
    );
    let events: Arc<Mutex<Vec<Phase>>> = Arc::new(Mutex::new(Vec::new()));
    let sink_events = Arc::clone(&events);
    let sink: langowanserver_downloader::ProgressSink =
        Arc::new(move |ev| sink_events.lock().unwrap().push(ev.phase));
    langowanserver_downloader::install_package(
        &manifest,
        "1.0.0",
        None,
        TargetOs::LinuxX64,
        &InstallLayout::new(root.path()),
        InstallOptions::default(),
        &sink,
    )
    .await
    .unwrap();
    let seen = events.lock().unwrap().clone();
    for phase in [
        Phase::Resolving,
        Phase::Downloading,
        Phase::Verifying,
        Phase::Extracting,
        Phase::Installing,
        Phase::Done,
    ] {
        assert!(
            seen.contains(&phase),
            "phase {phase:?} missing from {seen:?}"
        );
    }
}

#[test]
fn tar_bz2_is_an_explicit_unsupported_error() {
    let out = TempDir::new().unwrap();
    let err = extract(
        &testdata("tarbz2-sample.tar.bz2"),
        ArchiveKind::TarBz2,
        out.path(),
        0,
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(
        matches!(err, DownloaderError::UnsupportedArchive { .. }) && msg.contains("tar-bz2"),
        "{msg}"
    );
}

#[test]
fn registry_reports_supported_runtimes_for_unknown_id() {
    let dir = TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("apache.toml"),
        r#"
id = "apache"
display_name = "Apache HTTP Server"
category = "web-server"
homepage = "https://httpd.apache.org/"

[[versions]]
version = "2.4.71"

[[versions.packages]]
target = "linux-x64"
url = "https://downloads.apache.org/httpd/httpd-2.4.71.tar.gz"
sha256 = "6b0433674ded858d2ac01e95345935ce127d5d287471762f0a7f10f4969cbfe8"
archive = "tar-gz"
strip_components = 1
package_kind = "source"
"#,
    )
    .unwrap();
    let reg = ManifestRegistry::load_dir(dir.path()).unwrap();
    let err = reg.get("notaruntime").unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("supported runtimes: apache"),
        "honesty error must list supported runtimes: {msg}"
    );
}

/// The committed manifests (all eight runtimes) load, validate and carry
/// official-source https URLs; the committed presets reference exactly those
/// runtime ids.
#[test]
fn real_manifests_and_presets_validate() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let reg = ManifestRegistry::load_dir(&repo.join("manifests")).unwrap();
    let expected = [
        "apache",
        "mariadb",
        "mongodb",
        "mysql",
        "nginx",
        "php",
        "postgresql",
        "sqlite",
    ];
    for id in expected {
        assert!(
            reg.get(id).is_ok(),
            "manifest `{id}` must load and validate"
        );
    }
    assert_eq!(reg.len(), expected.len());

    let presets = langowanserver_core::preset::StackPreset::load_dir(&repo.join("stacks"))
        .expect("all stack presets must parse and validate");
    let ids: Vec<&str> = presets.iter().map(|p| p.id.as_str()).collect();
    for preset_id in ["lamp", "lemp", "mean-ish", "php-postgresql", "php-sqlite"] {
        assert!(ids.contains(&preset_id), "preset `{preset_id}` missing");
    }
    for preset in &presets {
        for rt in &preset.runtimes {
            assert!(
                reg.get(&rt.runtime).is_ok(),
                "preset `{}` references unknown runtime `{}`",
                preset.id,
                rt.runtime
            );
            if let (Some(version), Some(manifest)) = (&rt.version, reg.get(&rt.runtime).ok()) {
                assert!(
                    manifest.version(version).is_some(),
                    "preset `{}` pins unknown version {version} of `{}`",
                    preset.id,
                    rt.runtime
                );
            }
        }
    }
}
