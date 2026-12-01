//! Tauri commands exposed to the webview plus the shared app state.
//!
//! Every command here keeps its blocking work (stack file I/O, process
//! control, port probing) off the async runtime via
//! `tauri::async_runtime::spawn_blocking`, per the workspace quality bar.
//! UI strings are never hardcoded: they are resolved with
//! `langowanserver_core::i18n::Translator` and returned as finished text.
//!
//! M2 additions: services declared `management = "native"` are driven by the
//! per-OS native controller (Windows SCM via sc.exe + UAC, macOS launchd,
//! Linux systemd user units — automatic plain fallback), every service
//! action is recorded into the in-app event ring (mirrored to
//! `<run_dir>/service-events.jsonl`, served to the webview by
//! [`service_events`]), and PostgreSQL/MongoDB cards render disabled with a
//! tech_debt #21 pointer (service control lands in M5).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use langowanserver_core::i18n::{self, Translator};
use langowanserver_core::service::ServiceState;
use langowanserver_core::stack::{ManagementMode, Stack, STACK_FILE_NAME};
use langowanserver_core::APP_VERSION;
use langowanserver_services::{
    format_epoch, EventLog, NativeServiceController, PlainProcessController, ServiceController,
    ServicesError,
};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::persist;

/// Graceful-stop window used by dashboard buttons (CLI keeps its own flag).
pub const DEFAULT_STOP_TIMEOUT: Duration = Duration::from_secs(30);

/// Shared desktop-shell state. Deliberately tiny: the stack is re-read on
/// every dashboard refresh so external edits to the stack file show up
/// without a restart.
pub struct AppState {
    locale: Mutex<String>,
    /// Shared event logs per run dir — the in-app ring buffer lives inside
    /// each `EventLog`, so both controllers record into the same instance
    /// the webview reads.
    event_logs: Mutex<HashMap<PathBuf, Arc<EventLog>>>,
}

impl AppState {
    pub fn with_locale(locale: String) -> Self {
        Self {
            locale: Mutex::new(locale),
            event_logs: Mutex::new(HashMap::new()),
        }
    }

    pub fn locale(&self) -> String {
        self.locale
            .lock()
            .map(|l| l.clone())
            .unwrap_or_else(|_| i18n::LOCALE_EN.to_string())
    }

    pub fn set_locale(&self, locale: String) {
        if let Ok(mut guard) = self.locale.lock() {
            *guard = locale;
        }
    }

    /// One shared `EventLog` per run dir (created on first use).
    pub fn event_log_for(&self, run_dir: &Path) -> Arc<EventLog> {
        let mut logs = match self.event_logs.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        Arc::clone(
            logs.entry(run_dir.to_path_buf())
                .or_insert_with(|| Arc::new(EventLog::new(run_dir.join("service-events.jsonl")))),
        )
    }
}

// ---------------------------------------------------------------------------
// Payloads sent to the webview (all UI text pre-formatted by the translator)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct PortInfo {
    pub port: u16,
    pub protocol_label: String,
    pub state_label: String,
    pub in_use: bool,
}

#[derive(Serialize)]
pub struct ServiceCard {
    pub id: String,
    pub display_name: String,
    pub kind_label: String,
    pub state_label: String,
    /// Raw state word for CSS classes (stopped/running/... or "disabled").
    pub state_raw: String,
    pub pid: Option<u32>,
    pub enabled: bool,
    pub can_control: bool,
    /// Pre-formatted reason shown as the buttons' tooltip when the service
    /// cannot be controlled (disabled entry, or a runtime whose control is
    /// deferred — PostgreSQL/MongoDB, tech_debt #21).
    pub control_hint: Option<String>,
    /// `management = "native"` services are driven by the per-OS backend.
    pub management_native: bool,
    pub ports: Vec<PortInfo>,
}

#[derive(Serialize)]
pub struct DashboardState {
    pub locale: String,
    pub app_version: String,
    pub version_label: String,
    pub stack_label: Option<String>,
    pub stack_path: Option<String>,
    pub stack_error: Option<String>,
    pub services: Vec<ServiceCard>,
}

/// One service-action event line for the dashboard's activity panel.
#[derive(Serialize)]
pub struct EventLine {
    /// UTC timestamp, formatted (`2026-11-29T21:00:00Z`).
    pub time_label: String,
    pub backend: String,
    pub action: String,
    pub service: String,
    pub outcome: String,
    pub detail: String,
}

#[derive(Serialize)]
pub struct AboutContent {
    pub about: String,
    pub license: String,
    pub donate: String,
}

const ABOUT_MD: &str = include_str!("../../../about/about.md");
const LICENSE_MD: &str = include_str!("../../../about/license.md");
const DONATE_MD: &str = include_str!("../../../about/donate.md");

/// Runtimes whose native service control is deferred to M5 (tech_debt #21);
/// must mirror `services::native::DEFERRED_RUNTIMES`.
const DEFERRED_RUNTIMES: &[&str] = &["postgresql", "mongodb"];

/// `Some(runtime)` when this service's control is deferred.
fn deferred_runtime(svc: &langowanserver_core::stack::Service) -> Option<String> {
    svc.runtime
        .as_ref()
        .filter(|rt| DEFERRED_RUNTIMES.contains(&rt.to_lowercase().as_str()))
        .cloned()
}

// ---------------------------------------------------------------------------
// Stack loading helpers
// ---------------------------------------------------------------------------

struct LoadedStack {
    stack: Stack,
    run_dir: PathBuf,
    error: Option<String>,
}

/// Where the desktop shell looks for a stack file:
/// `LANGOWANSERVER_STACK` (dev/testing override) or
/// `<app_data_dir>/langowanserver/stack.toml`.
fn resolve_stack_path(app: &AppHandle) -> Option<PathBuf> {
    if let Ok(value) = std::env::var("LANGOWANSERVER_STACK") {
        if !value.trim().is_empty() {
            return Some(PathBuf::from(value));
        }
    }
    let base = app.path().app_data_dir().ok()?;
    Some(base.join("langowanserver").join(STACK_FILE_NAME))
}

fn translator_or_fallback(locale: &str) -> Translator {
    Translator::new(locale).unwrap_or_else(|_| {
        // The embedded en.ftl is valid by construction (unit tests); this
        // arm exists so no command path can panic on a poisoned locale.
        match Translator::new(i18n::LOCALE_EN) {
            Ok(t) => t,
            Err(err) => unreachable!("embedded en.ftl failed to parse: {err}"),
        }
    })
}

fn load_stack(app: &AppHandle, translator: &Translator) -> Option<LoadedStack> {
    let stack_path = resolve_stack_path(app)?;
    if !stack_path.exists() {
        return None; // empty state — not an error
    }
    let run_dir = stack_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.join(".langowanserver").join("run"))
        .unwrap_or_else(|| PathBuf::from(".langowanserver/run"));
    match Stack::load(&stack_path) {
        Ok(stack) => Some(LoadedStack {
            stack,
            run_dir,
            error: None,
        }),
        Err(err) => Some(LoadedStack {
            stack: Stack::default(),
            run_dir,
            error: Some(translator.message_with("msg-stack-error", &[("reason", err.to_string())])),
        }),
    }
}

/// Both controllers for one stack; `native` records into the shared event
/// log, plain too (every service action lands in the ring, scope 6).
struct Controllers {
    plain: PlainProcessController,
    native: NativeServiceController,
}

impl Controllers {
    fn build(run_dir: &Path, events: Arc<EventLog>) -> Self {
        Self {
            plain: PlainProcessController::with_event_log(run_dir, Arc::clone(&events)),
            native: NativeServiceController::with_event_log(run_dir, events),
        }
    }

    fn for_service(&self, svc: &langowanserver_core::stack::Service) -> &dyn ServiceController {
        match svc.management.unwrap_or(ManagementMode::Plain) {
            ManagementMode::Plain => &self.plain,
            ManagementMode::Native => &self.native,
        }
    }
}

fn service_card(
    svc: &langowanserver_core::stack::Service,
    controllers: &Controllers,
    translator: &Translator,
) -> ServiceCard {
    let deferred = deferred_runtime(svc);
    // A state error (e.g. unreadable pid file) renders as "unknown"; the
    // cause stays visible in the CLI and in the event log, not hidden.
    let state = if deferred.is_some() {
        ServiceState::Unknown
    } else {
        controllers
            .for_service(svc)
            .state(svc)
            .unwrap_or(ServiceState::Unknown)
    };
    let state_label = if !svc.enabled {
        translator.message("state-disabled")
    } else {
        translator.message(&i18n::state_key(state))
    };
    let state_raw = if !svc.enabled {
        "disabled".to_string()
    } else {
        state.to_string()
    };
    let pid = if state == ServiceState::Running && deferred.is_none() {
        controllers.plain.running_pid(svc).ok().flatten()
    } else {
        None
    };
    let can_control = svc.enabled && svc.process.is_some() && deferred.is_none();
    let control_hint = if let Some(runtime) = &deferred {
        Some(translator.message_with("card-deferred-hint", &[("runtime", runtime.clone())]))
    } else if !can_control {
        Some(translator.message("card-no-control-hint"))
    } else {
        None
    };
    let ports = svc
        .ports
        .iter()
        .map(|port| {
            let in_use = langowanserver_services::port_in_use(port.port, port.protocol);
            PortInfo {
                port: port.port,
                protocol_label: translator.message(&i18n::proto_key(port.protocol)),
                state_label: translator.message(if in_use { "port-in-use" } else { "port-free" }),
                in_use,
            }
        })
        .collect();
    ServiceCard {
        id: svc.id.clone(),
        display_name: svc.display_name.clone(),
        kind_label: translator.message(&i18n::kind_key(svc.kind)),
        state_label,
        state_raw,
        pid,
        enabled: svc.enabled,
        can_control,
        control_hint,
        management_native: svc.management == Some(ManagementMode::Native),
        ports,
    }
}

fn build_dashboard(app: &AppHandle) -> DashboardState {
    let locale = app.state::<AppState>().locale();
    let translator = translator_or_fallback(&locale);
    let loaded = load_stack(app, &translator);
    let (stack_error, stack_label, services) = match &loaded {
        None => (None, None, Vec::new()),
        Some(data) => {
            let services = match &data.error {
                Some(_) => Vec::new(),
                None => {
                    let events = app.state::<AppState>().event_log_for(&data.run_dir);
                    let controllers = Controllers::build(&data.run_dir, events);
                    data.stack
                        .services
                        .iter()
                        .map(|svc| service_card(svc, &controllers, &translator))
                        .collect()
                }
            };
            let label =
                translator.message_with("dash-stack-line", &[("name", data.stack.name.clone())]);
            (data.error.clone(), Some(label), services)
        }
    };
    DashboardState {
        locale,
        app_version: APP_VERSION.to_string(),
        version_label: translator
            .message_with("footer-version", &[("version", APP_VERSION.to_string())]),
        stack_label,
        stack_path: resolve_stack_path(app).map(|p| p.display().to_string()),
        stack_error,
        services,
    }
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Full dashboard payload (cards, labels, stack meta). Blocking work happens
/// on the blocking thread pool.
#[tauri::command]
pub async fn dashboard_state(app: AppHandle) -> Result<DashboardState, String> {
    tauri::async_runtime::spawn_blocking(move || build_dashboard(&app))
        .await
        .map_err(|err| err.to_string())
}

/// start/stop/restart on one service; returns a translated confirmation.
#[tauri::command]
pub async fn service_action(id: String, action: String, app: AppHandle) -> Result<String, String> {
    let outcome = tauri::async_runtime::spawn_blocking(move || perform_action(&app, &id, &action))
        .await
        .map_err(|err| err.to_string())?;
    outcome
}

fn perform_action(app: &AppHandle, id: &str, action: &str) -> Result<String, String> {
    let locale = app.state::<AppState>().locale();
    let translator = translator_or_fallback(&locale);
    let loaded =
        load_stack(app, &translator).ok_or_else(|| translator.message("dash-no-stack-title"))?;
    if let Some(err) = loaded.error {
        return Err(err);
    }
    let svc = loaded
        .stack
        .service(id)
        .ok_or_else(|| translator.message_with("msg-no-service", &[("id", id.to_string())]))?;
    if let Some(runtime) = deferred_runtime(svc) {
        return Err(translator.message_with(
            "msg-runtime-deferred",
            &[("id", id.to_string()), ("runtime", runtime)],
        ));
    }
    let events = app.state::<AppState>().event_log_for(&loaded.run_dir);
    let controllers = Controllers::build(&loaded.run_dir, events);
    let controller = controllers.for_service(svc);

    match action {
        "start" => {
            controller
                .start(svc)
                .map_err(|err| translate_control_error(&translator, err))?;
            let pid = controllers
                .plain
                .running_pid(svc)
                .ok()
                .flatten()
                .map(|p| p.to_string())
                .unwrap_or_else(|| "?".to_string());
            Ok(translator.message_with("msg-started", &[("id", id.to_string()), ("pid", pid)]))
        }
        "stop" => {
            controller
                .stop(svc, DEFAULT_STOP_TIMEOUT)
                .map_err(|err| translate_control_error(&translator, err))?;
            Ok(translator.message_with("msg-stopped", &[("id", id.to_string())]))
        }
        "restart" => {
            controller
                .restart(svc, DEFAULT_STOP_TIMEOUT)
                .map_err(|err| translate_control_error(&translator, err))?;
            Ok(translator.message_with("msg-restarted", &[("id", id.to_string())]))
        }
        other => {
            Err(translator.message_with("msg-unsupported-action", &[("action", other.to_string())]))
        }
    }
}

fn translate_control_error(translator: &Translator, err: ServicesError) -> String {
    match &err {
        ServicesError::AlreadyRunning { id } => {
            translator.message_with("msg-already-running", &[("id", id.clone())])
        }
        ServicesError::NotRunning { id } => {
            translator.message_with("msg-not-running", &[("id", id.clone())])
        }
        ServicesError::NoProcessSpec { id } => {
            translator.message_with("msg-no-process", &[("id", id.clone())])
        }
        ServicesError::NotInstalled { id } => {
            translator.message_with("msg-not-installed", &[("id", id.clone())])
        }
        ServicesError::RuntimeDeferred { runtime } => translator.message_with(
            "msg-runtime-deferred",
            &[("id", runtime.clone()), ("runtime", runtime.clone())],
        ),
        other => translator.message_with("msg-action-failed", &[("reason", other.to_string())]),
    }
}

/// The service-action event log for the dashboard activity panel: the
/// in-app ring buffer when it has content (this app recorded the actions),
/// otherwise the tail of the JSONL mirror (actions recorded by previous
/// runs, e.g. the CLI).
#[tauri::command]
pub async fn service_events(
    lines: Option<usize>,
    app: AppHandle,
) -> Result<Vec<EventLine>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let locale = app.state::<AppState>().locale();
        let translator = translator_or_fallback(&locale);
        let Some(loaded) = load_stack(app, &translator) else {
            return Ok(Vec::new());
        };
        if loaded.error.is_some() {
            return Ok(Vec::new());
        }
        let keep = lines.unwrap_or(100).max(1);
        let events = app.state::<AppState>().event_log_for(&loaded.run_dir);
        let mut items = events.ring_snapshot();
        if items.is_empty() {
            items = events.read_recent(keep);
        }
        if items.len() > keep {
            items.split_off(items.len() - keep);
        }
        Ok(items
            .into_iter()
            .map(|event| EventLine {
                time_label: format_epoch(event.ts),
                backend: event.backend,
                action: event.action,
                service: event.service,
                outcome: event.outcome,
                detail: event.detail,
            })
            .collect())
    })
    .await
    .map_err(|err| err.to_string())?
}

/// The active locale (persisted across restarts via `persist`).
#[tauri::command]
pub fn get_locale(state: State<'_, AppState>) -> String {
    state.locale()
}

/// Resolve every static UI string for `locale` into a map the frontend
/// applies to `data-i18n` elements. Dynamic keys stay server-side.
#[tauri::command]
pub async fn get_translations(locale: String) -> Result<HashMap<String, String>, String> {
    if !i18n::is_supported(&locale) {
        return Err(format!("unsupported locale: {locale}"));
    }
    i18n::bundle(&locale).map_err(|err| err.to_string())
}

/// Switch the locale: validate, persist, update window title, return the new
/// bundle for immediate re-render.
#[tauri::command]
pub async fn set_locale(
    locale: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<HashMap<String, String>, String> {
    if !i18n::is_supported(&locale) {
        return Err(format!("unsupported locale: {locale}"));
    }
    persist::save_locale(&app, &locale).await?;
    state.set_locale(locale.clone());
    let translator = translator_or_fallback(&locale);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(&translator.message("win-title"));
    }
    i18n::bundle(&locale).map_err(|err| err.to_string())
}

/// Static About page content from the bundled (owner-editable) `about/*.md`.
#[tauri::command]
pub fn about_content() -> AboutContent {
    AboutContent {
        about: ABOUT_MD.to_string(),
        license: LICENSE_MD.to_string(),
        donate: DONATE_MD.to_string(),
    }
}
