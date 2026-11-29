//! Headless LangowanServer CLI: `langowanserver` (alias `lsrv`).
//!
//! M0 command set (exact milestone scope):
//!
//! ```text
//! langowanserver status
//! langowanserver start <service-id>
//! langowanserver stop <service-id> [--timeout SECONDS]
//! ```
//!
//! Everything is driven by a local stack TOML file — `./langowanserver.toml`
//! by default, `--stack <file>` to point elsewhere. See `examples/` in the
//! repository and `docs/execution-guide.md` for how the milestone scope is
//! enforced.
//!
//! Conventions (see `docs/decision.md`, D-009): CLI output is plain English
//! diagnostic text in M0; localization applies to the desktop UI. Errors use
//! `anyhow` at this boundary; typed errors come from the library crates.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{anyhow, bail, Context};
use clap::{Parser, Subcommand};

use langowanserver_core::stack::{Stack, STACK_FILE_NAME};
use langowanserver_services::{PlainProcessController, ServiceController};

/// CLI argument definition (clap derive).
#[derive(Parser)]
#[command(
    name = "langowanserver",
    version,
    about = "LangowanServer control panel CLI (M0: status / start / stop)",
    after_help = "Milestone 0 ships plain-process control only. The full command set (php, vhost, plugin, project, ...) is planned in docs/roadmap.md."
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
    let (stack_path, stack) = load_stack(cli.stack.as_deref())?;
    let stack_dir = stack_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let run_dir = stack_dir.join(".langowanserver").join("run");
    let controller = PlainProcessController::new(&run_dir);

    match cli.command {
        Command::Status => status(&stack, &controller),
        Command::Start { service } => start(&stack, &controller, &service),
        Command::Stop { service, timeout } => {
            stop(&stack, &controller, &service, Duration::from_secs(timeout))
        }
    }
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

fn status(stack: &Stack, controller: &PlainProcessController) -> anyhow::Result<()> {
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
        let state_line = match controller.state(svc) {
            Ok(state) => match state {
                langowanserver_core::service::ServiceState::Running => {
                    let pid = controller
                        .running_pid(svc)
                        .ok()
                        .flatten()
                        .map(|p| p.to_string())
                        .unwrap_or_else(|| "?".to_string());
                    format!("{state} (pid {pid})")
                }
                other => other.to_string(),
            },
            Err(err) => format!("ERROR: {err}"),
        };
        let ports = if svc.ports.is_empty() {
            "ports: -".to_string()
        } else {
            let parts = svc
                .ports
                .iter()
                .map(|p| {
                    let in_use = langowanserver_services::port_in_use(p.port, p.protocol);
                    let mark = if in_use { "in-use" } else { "free" };
                    format!("{}/{}={mark}", p.port, p.protocol)
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("ports: {parts}")
        };
        let enabled = if svc.enabled { "" } else { " (disabled)" };
        println!(
            "  {:<id_width$}  {:<12}  {:<22}  {}{enabled}",
            svc.id,
            svc.kind.to_string(),
            state_line,
            ports,
        );
    }
    Ok(())
}

fn start(stack: &Stack, controller: &PlainProcessController, id: &str) -> anyhow::Result<()> {
    let svc = find_service(stack, id)?;
    if !svc.enabled {
        eprintln!("warning: `{id}` is disabled in the stack file; starting it explicitly anyway");
    }
    controller.start(svc)?;
    let pid = controller
        .running_pid(svc)
        .ok()
        .flatten()
        .map(|p| p.to_string())
        .unwrap_or_else(|| "?".to_string());
    println!("started `{id}` (pid {pid})");
    Ok(())
}

fn stop(
    stack: &Stack,
    controller: &PlainProcessController,
    id: &str,
    timeout: Duration,
) -> anyhow::Result<()> {
    let svc = find_service(stack, id)?;
    controller.stop(svc, timeout)?;
    println!("stopped `{id}`");
    Ok(())
}
