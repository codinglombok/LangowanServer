//! Headless LangowanServer CLI: `langowanserver` (alias `lsrv`).
//!
//! M2 command set:
//!
//! ```text
//! langowanserver status
//! langowanserver start <service-id>
//! langowanserver stop <service-id> [--timeout SECONDS]
//! langowanserver logs <service-id> [--follow] [--lines N]
//! langowanserver logs --events [--lines N] [--service <id>]
//! langowanserver service install <service-id>
//! langowanserver service uninstall <service-id>
//! langowanserver install <runtime-id> --version <V> [--variant NAME]
//!                        [--manifests DIR] [--install-root DIR]
//! langowanserver presets [--stacks-dir DIR]
//! ```
//!
//! `status`/`start`/`stop` are M0 scope; `logs`, `install` and `presets`
//! landed in M1 (runtime downloader + stack presets). M2 adds the service
//! management split (stack-file `management = "native"` services are driven
//! by the per-OS native controller: Windows SCM via sc.exe + UAC, macOS
//! launchd user agents, Linux systemd user units with an automatic
//! plain-process fallback), `service install/uninstall`, the service-action
//! event log (`logs --events`) and port-conflict reporting with the owning
//! pid (scope 4).
//!
//! Conventions (see `docs/decision.md`, D-009): CLI output is plain English
//! diagnostic text; localization applies to the desktop UI. Errors use
//! `anyhow` at this boundary; typed errors come from the library crates.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context};
use clap::{Parser, Subcommand};

use langowanserver_core::preset::StackPreset;
use langowanserver_core::service::ServiceState;
use langowanserver_core::stack::{ManagementMode, Service, Stack, STACK_FILE_NAME};
use langowanserver_downloader::{
    current_target, install_package, InstallLayout, InstallOptions, ManifestRegistry, Phase,
    ProgressSink,
};
use langowanserver_services::{
    format_event_line, port_usage, read_recent, tail, EventLog, NativeServiceController,
    PlainProcessController, PortUsage, ServiceController,
};

/// CLI argument definition (clap derive).
#[derive(Parser)]
#[command(
    name = "langowanserver",
    version,
    about = "LangowanServer control panel CLI",
    after_help = "Data-driven: runtime manifests live in manifests/*.toml, stack presets in stacks/*.toml. See docs/roadmap.md for the shipped scope."
)]
pub struct Cli {
    /// Path to the stack file (default: ./langowanserver.toml)
    #[arg(long, global = true, value_name = "FILE")]
    stack: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show the state of every service in the stack
    Status,
    /// Start one service
    Start { service: String },
    /// Gracefully stop one service (force-kill after the timeout)
    Stop {
        service: String,
        /// Seconds to wait for a graceful exit before force-killing
        #[arg(long, default_value_t = 30, value_name = "SECONDS")]
        timeout: u64,
    },
    /// Show (or follow) a service's stdout/stderr log — or the service-action
    /// event log with --events
    Logs {
        /// Service id (omit for --events to see every service)
        service: Option<String>,
        /// Show the service-action event log instead of stdout/stderr
        #[arg(long, conflicts_with = "follow")]
        events: bool,
        /// Keep streaming as new lines arrive (Ctrl+C to stop)
        #[arg(short, long)]
        follow: bool,
        /// Show only the last N lines (default: everything on disk)
        #[arg(short, long, value_name = "N")]
        lines: Option<usize>,
    },
    /// Register a `management = "native"` service with the OS
    /// (Windows SCM with UAC, macOS LaunchAgent, Linux systemd user unit)
    Service {
        #[command(subcommand)]
        action: ServiceAction,
    },
    /// Download, SHA-256-verify and install a runtime from the manifests
    Install {
        /// Runtime id from manifests/ (e.g. mysql, php, apache)
        runtime: String,
        /// Upstream version to install (e.g. 8.4.9) — never chosen silently
        #[arg(long, value_name = "V")]
        version: Option<String>,
        /// Package variant (e.g. `nts`/`ts` for PHP, `cli-tools`/`embedded` for SQLite)
        #[arg(long, value_name = "NAME")]
        variant: Option<String>,
        /// Manifest directory (default: ./manifests, then <binary-dir>/manifests)
        #[arg(long, value_name = "DIR")]
        manifests: Option<PathBuf>,
        /// Install root (default: ./.langowanserver/runtimes)
        #[arg(long, value_name = "DIR")]
        install_root: Option<PathBuf>,
    },
    /// List the available stack presets (recipes — not runnable stacks yet)
    Presets {
        /// Preset directory (default: ./stacks, then <binary-dir>/stacks)
        #[arg(long, value_name = "DIR")]
        stacks_dir: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum ServiceAction {
    /// Register the service (Windows: `sc create` behind a UAC prompt;
    /// macOS: LaunchAgent plist; Linux: systemd user unit)
    Install { service: String },
    /// Remove the registration again
    Uninstall { service: String },
}

/// Process exit point used by both binaries (`langowanserver`, `lsrv`).
pub fn main_result() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

/// Parse arguments and dispatch. The library function behind `main_result`.
pub fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match &cli.command {
        // Data-driven commands — they never need a stack file.
        Command::Install {
            runtime,
            version,
            variant,
            manifests,
            install_root,
        } => install(
            runtime,
            version.as_deref(),
            variant.as_deref(),
            manifests.as_deref(),
            install_root.as_deref(),
        ),
        Command::Presets { stacks_dir } => presets(stacks_dir.as_deref()),

        // Stack-driven commands share the stack + controller setup.
        Command::Status => stack_command(cli.stack.as_deref(), status),
        Command::Start { service } => {
            let service = service.clone();
            stack_command(cli.stack.as_deref(), move |env| start(env, &service))
        }
        Command::Stop { service, timeout } => {
            let (service, timeout) = (service.clone(), *timeout);
            stack_command(cli.stack.as_deref(), move |env| {
                stop(env, &service, Duration::from_secs(timeout))
            })
        }
        Command::Logs {
            service,
            events,
            follow,
            lines,
        } => {
            let (service, events, follow, lines) = (service.clone(), *events, *follow, *lines);
            stack_command(cli.stack.as_deref(), move |env| {
                logs(env, service.as_deref(), events, follow, lines)
            })
        }
        Command::Service { action } => match action {
            ServiceAction::Install { service } => {
                let service = service.clone();
                stack_command(cli.stack.as_deref(), move |env| {
                    service_install(env, &service)
                })
            }
            ServiceAction::Uninstall { service } => {
                let service = service.clone();
                stack_command(cli.stack.as_deref(), move |env| {
                    service_uninstall(env, &service)
                })
            }
        },
    }
}

/// Everything a stack-driven command needs: the stack, both controllers
/// (plain + native) and the shared service-action event log.
struct StackEnv {
    stack: Stack,
    plain: PlainProcessController,
    native: NativeServiceController,
    events: Arc<EventLog>,
}

impl StackEnv {
    /// The controller that owns `service` per its `management` mode.
    fn controller_for(&self, service: &Service) -> &dyn ServiceController {
        match service.management.unwrap_or(ManagementMode::Plain) {
            ManagementMode::Plain => &self.plain,
            ManagementMode::Native => &self.native,
        }
    }

    fn is_native(&self, service: &Service) -> bool {
        service.management == Some(ManagementMode::Native)
    }
}

/// Load the stack, build both controllers + the event log and hand them to
/// `f`. Native services without a usable systemd session fall back to plain
/// automatically (scope 3).
fn stack_command(
    stack_arg: Option<&Path>,
    f: impl FnOnce(&StackEnv) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let (stack_path, stack) = load_stack(stack_arg)?;
    let stack_dir = stack_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let run_dir = stack_dir.join(".langowanserver").join("run");
    let events = Arc::new(EventLog::new(run_dir.join("service-events.jsonl")));
    let plain = PlainProcessController::with_event_log(&run_dir, Arc::clone(&events));
    let native = NativeServiceController::with_event_log(&run_dir, Arc::clone(&events));
    f(&StackEnv {
        stack,
        plain,
        native,
        events,
    })
}

fn load_stack(explicit: Option<&Path>) -> anyhow::Result<(PathBuf, Stack)> {
    let path = match explicit {
        Some(p) => p.to_path_buf(),
        None => PathBuf::from(STACK_FILE_NAME),
    };
    if !path.exists() {
        bail!(
            "no stack file at `{}` — pass --stack <file> or create {} in the current directory (see examples/ in the repository)",
            path.display(),
            STACK_FILE_NAME
        );
    }
    let stack =
        Stack::load(&path).with_context(|| format!("loading stack file `{}`", path.display()))?;
    Ok((path, stack))
}

fn find_service<'a>(
    stack: &'a Stack,
    id: &str,
) -> anyhow::Result<&'a langowanserver_core::stack::Service> {
    stack.service(id).ok_or_else(|| {
        let available = stack
            .services
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        anyhow!(
            "no service `{id}` in stack `{}` (available: {})",
            stack.name,
            if available.is_empty() {
                "(none)"
            } else {
                available.as_str()
            }
        )
    })
}

fn status(env: &StackEnv) -> anyhow::Result<()> {
    let stack = &env.stack;
    println!(
        "Stack `{}` — {} service(s)",
        stack.name,
        stack.services.len()
    );
    let id_width = stack
        .services
        .iter()
        .map(|s| s.id.len())
        .max()
        .unwrap_or(4)
        .max(2);
    for svc in &stack.services {
        let controller = env.controller_for(svc);
        let state_line = match controller.state(svc) {
            Ok(ServiceState::Running) => pid_hint(env, svc),
            Ok(other) => other.to_string(),
            Err(err) => format!("ERROR: {err}"),
        };
        let ports = if svc.ports.is_empty() {
            "ports: -".to_string()
        } else {
            let parts = svc
                .ports
                .iter()
                .map(|p| render_port(p.port, p.protocol))
                .collect::<Vec<_>>()
                .join(", ");
            format!("ports: {parts}")
        };
        let enabled = if svc.enabled { "" } else { " (disabled)" };
        let management = match svc.management.unwrap_or(ManagementMode::Plain) {
            ManagementMode::Plain => String::new(),
            ManagementMode::Native => match env.native.fallback_reason() {
                Some(reason) => format!(" [native → plain-fallback: {reason}]"),
                None => " [native]".to_string(),
            },
        };
        println!(
            "  {:<id_width$}  {:<12}  {:<22}  {}{enabled}{management}",
            svc.id,
            svc.kind.to_string(),
            state_line,
            ports,
        );
    }
    Ok(())
}

/// The pid annotation for a running service (plain pid file; native
/// backends report the managing instance instead of a pid).
fn pid_hint(env: &StackEnv, svc: &Service) -> String {
    if !env.is_native(svc) {
        if let Some(pid) = env.plain.running_pid(svc).ok().flatten() {
            return format!("running (pid {pid})");
        }
        return "running".to_string();
    }
    format!("running (via {})", env.native.backend_label())
}

/// Rich per-port rendering: owner pid + suggested next free port (scope 4).
fn render_port(port: u16, protocol: langowanserver_core::service::PortProtocol) -> String {
    match port_usage(port, protocol) {
        PortUsage::Free => format!("{port}/{protocol}=free"),
        PortUsage::PermissionDenied => {
            format!("{port}/{protocol}=permission-denied (privileged port)")
        }
        PortUsage::InUseUnknown => format!("{port}/{protocol}=in-use (owner unknown)"),
        PortUsage::InUseBy(owner) => {
            let name = owner.name.as_deref().unwrap_or("unknown name");
            let suggest = langowanserver_services::find_free_port(port, protocol)
                .map(|next| format!(" → suggest {next}"))
                .unwrap_or_default();
            format!(
                "{port}/{protocol}=in-use by pid {} ({name}){suggest}",
                owner.pid
            )
        }
    }
}

fn start(env: &StackEnv, id: &str) -> anyhow::Result<()> {
    let svc = find_service(&env.stack, id)?;
    if !svc.enabled {
        eprintln!("warning: `{id}` is disabled in the stack file; starting it explicitly anyway");
    }
    env.controller_for(svc).start(svc)?;
    let state = env
        .controller_for(svc)
        .state(svc)
        .unwrap_or(ServiceState::Unknown);
    if state == ServiceState::Running {
        println!("started `{id}` ({})", pid_hint(env, svc));
    } else {
        println!("started `{id}` — observed state: {state}");
    }
    Ok(())
}

fn stop(env: &StackEnv, id: &str, timeout: Duration) -> anyhow::Result<()> {
    let svc = find_service(&env.stack, id)?;
    env.controller_for(svc).stop(svc, timeout)?;
    println!("stopped `{id}`");
    Ok(())
}

/// Show (or follow) the service's stdout/stderr log (decision D-017), or the
/// service-action event log with `--events` (M2 scope 6).
fn logs(
    env: &StackEnv,
    id: Option<&str>,
    events: bool,
    follow: bool,
    lines: Option<usize>,
) -> anyhow::Result<()> {
    if events {
        return events_log(env, id, lines);
    }
    let Some(id) = id else {
        bail!("`logs <service-id>` needs a service id — use `logs --events` for the service-action log");
    };
    let svc = find_service(&env.stack, id)?;
    if svc.process.is_none() {
        bail!("service `{id}` has no plain-process definition — nothing writes a log file yet");
    }
    let path = env.plain.log_file(svc);
    let keep = lines.unwrap_or(usize::MAX);
    let existing = read_recent(&path, keep)
        .with_context(|| format!("reading log file `{}`", path.display()))?;
    if existing.is_empty() {
        println!("(no log output yet for `{id}` — file {})", path.display());
        if !follow {
            return Ok(());
        }
    }
    for line in &existing {
        println!("{line}");
    }
    if !follow {
        return Ok(());
    }
    println!("— following {} (Ctrl+C to stop) —", path.display());
    for item in tail(&path, true) {
        match item {
            Ok(line) => println!("{line}"),
            Err(err) => bail!("log tail failed: {err}"),
        }
    }
    Ok(())
}

/// The service-action event log (ring buffer mirror on disk): every
/// install/uninstall/start/stop recorded by the GUI or the CLI.
fn events_log(env: &StackEnv, id: Option<&str>, lines: Option<usize>) -> anyhow::Result<()> {
    let keep = lines.unwrap_or(100);
    let mut events = env.events.read_recent(keep);
    if let Some(id) = id {
        events.retain(|event| event.service == id);
    }
    if events.is_empty() {
        println!(
            "(no service actions recorded yet — event file: {})",
            env.events.file_path().display()
        );
        return Ok(());
    }
    for event in &events {
        println!("{}", format_event_line(event));
    }
    Ok(())
}

/// Register a native service with the OS (scope 1–3). Plain-managed
/// services have nothing to register — say so instead of pretending.
fn service_install(env: &StackEnv, id: &str) -> anyhow::Result<()> {
    let svc = find_service(&env.stack, id)?;
    require_native_management(svc)?;
    use langowanserver_services::NativeServiceLifecycle as _;
    let state = env.native.install(svc)?;
    let backend = env.native.backend_label();
    println!("installed `{id}` as {backend} service — state: {state}");
    if env.native.backend_label() == "windows-scm" {
        println!("note: privileged operations ran through the UAC elevation prompt");
    }
    Ok(())
}

fn service_uninstall(env: &StackEnv, id: &str) -> anyhow::Result<()> {
    let svc = find_service(&env.stack, id)?;
    require_native_management(svc)?;
    use langowanserver_services::NativeServiceLifecycle as _;
    env.native.uninstall(svc)?;
    println!("uninstalled `{id}` (registration removed)");
    Ok(())
}

fn require_native_management(svc: &Service) -> anyhow::Result<()> {
    if svc.management != Some(ManagementMode::Native) {
        bail!(
            "service `{}` uses plain-process management (the default); add `management = \"native\"` to its `[service.{}]` entry to register it as a real OS service",
            svc.id,
            svc.id
        );
    }
    Ok(())
}

/// Resolve a data directory: explicit flag → `./<name>` → next to the binary.
fn resolve_data_dir(explicit: Option<&Path>, name: &str) -> anyhow::Result<PathBuf> {
    if let Some(dir) = explicit {
        return Ok(dir.to_path_buf());
    }
    let cwd_candidate = PathBuf::from(name);
    if cwd_candidate.is_dir() {
        return Ok(cwd_candidate);
    }
    let binary_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    if let Some(bin) = binary_dir {
        let candidate = bin.join(name);
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }
    bail!(
        "no `{name}` directory found (looked in . and next to the binary) — pass --{name} <dir> or run from the repository root"
    );
}

/// Download → verify → extract → install one runtime, with progress lines.
fn install(
    runtime: &str,
    version: Option<&str>,
    variant: Option<&str>,
    manifests_dir: Option<&Path>,
    install_root: Option<&Path>,
) -> anyhow::Result<()> {
    let manifests_dir = resolve_data_dir(manifests_dir, "manifests")?;
    let registry = ManifestRegistry::load_dir(&manifests_dir)
        .with_context(|| format!("loading manifests from `{}`", manifests_dir.display()))?;
    let manifest = registry.get(runtime)?;
    let version = match version {
        Some(v) => v.to_string(),
        None => {
            bail!(
                "no --version given for `{runtime}` — available versions: {} (LangowanServer never picks a version silently)",
                manifest.version_strings().join(", ")
            );
        }
    };
    let target = current_target().context("determining the install target")?;
    let root = install_root
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(".langowanserver").join("runtimes"));

    let printer = std::sync::Mutex::new(ProgressPrinter::default());
    let sink: ProgressSink = Arc::new(move |event| {
        if let Ok(mut guard) = printer.lock() {
            guard.print(event);
        }
    });

    let runtime_rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("building the async runtime")?;
    let installed = runtime_rt.block_on(install_package(
        manifest,
        &version,
        variant,
        target,
        &InstallLayout::new(&root),
        InstallOptions::default(),
        &sink,
    ))?;
    println!(
        "installed `{runtime}` {version}{} → {} (checksum verified)",
        variant.map(|v| format!(" [{v}]")).unwrap_or_default(),
        installed.display()
    );
    Ok(())
}

/// CLI progress rendering: one line per phase; download bytes update a
/// single `\r` line so a long fetch stays readable.
#[derive(Default)]
struct ProgressPrinter {
    in_download_line: bool,
}

impl ProgressPrinter {
    fn print(&mut self, event: &langowanserver_downloader::ProgressEvent) {
        match event.phase {
            Phase::Downloading => {
                match event.bytes_total {
                    Some(total) if total > 0 => {
                        let pct = event.bytes_done * 100 / total;
                        eprint!(
                            "\r  downloading… {} / {} bytes ({pct}%)",
                            event.bytes_done, total
                        );
                    }
                    _ => {
                        eprint!("\r  downloading… {} bytes", event.bytes_done);
                    }
                }
                self.in_download_line = true;
            }
            Phase::Done => {
                if self.in_download_line {
                    eprintln!();
                    self.in_download_line = false;
                }
                println!("  done: {}", event.detail);
            }
            other => {
                if self.in_download_line {
                    eprintln!();
                    self.in_download_line = false;
                }
                if event.detail.is_empty() {
                    println!("  {other}…");
                } else {
                    println!("  {other}… {}", event.detail);
                }
            }
        }
    }
}

/// List the stack presets (data in stacks/*.toml).
fn presets(stacks_dir: Option<&Path>) -> anyhow::Result<()> {
    let stacks_dir = resolve_data_dir(stacks_dir, "stacks")?;
    let presets = StackPreset::load_dir(&stacks_dir)
        .with_context(|| format!("loading presets from `{}`", stacks_dir.display()))?;
    if presets.is_empty() {
        println!("(no presets found in {})", stacks_dir.display());
        return Ok(());
    }
    println!("Available stack presets ({}):", presets.len());
    for preset in &presets {
        println!(
            "  {:<12} {} — {}",
            preset.id, preset.display_name, preset.description
        );
        let runtimes = preset
            .runtimes
            .iter()
            .map(|rt| {
                let version = rt
                    .version
                    .as_deref()
                    .map(|v| format!("@{v}"))
                    .unwrap_or_default();
                let ext = if rt.php_extensions.is_empty() {
                    String::new()
                } else {
                    format!(" (extensions: {})", rt.php_extensions.join(", "))
                };
                format!("{}{version} [{:?}]{ext}", rt.runtime, rt.role)
            })
            .collect::<Vec<_>>()
            .join(", ");
        println!("    runtimes: {runtimes}");
    }
    Ok(())
}
