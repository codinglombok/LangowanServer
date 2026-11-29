//! Tauri commands exposed to the webview plus the shared app state.
//!
//! Every command here keeps its blocking work (stack file I/O, process
//! control, port probing) off the async runtime via
//! `tauri::async_runtime::spawn_blocking`, per the workspace quality bar.
//! UI strings are never hardcoded: they are resolved with
//! `langowanserver_core::i18n::Translator` and returned as finished text.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use langowanserver_core::i18n::{self, Translator};
use langowanserver_core::service::ServiceState;
use langowanserver_core::stack::{Stack, STACK_FILE_NAME};
use langowanserver_core::APP_VERSION;
use langowanserver_services::{
    port_in_use, PlainProcessController, ServiceController, ServicesError,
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
}

impl AppState {
    pub fn with_locale(locale: String) -> Self {
        Self {
            locale: Mutex::new(locale),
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

#[derive(Serialize)]
pub struct AboutContent {
    pub about: String,
    pub license: String,
    pub donate: String,
}

const ABOUT_MD: &str = include_str!("../../../about/about.md");
const LICENSE_MD: &str = include_str!("../../../about/license.md");
const DONATE_MD: &str = include_str!("../../../about/donate.md");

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

fn service_card(
    svc: &langowanserver_core::stack::Service,
    controller: &PlainProcessController,
    translator: &Translator,
) -> ServiceCard {
    // A state error (e.g. unreadable pid file) renders as "unknown"; the
    // cause stays visible in the CLI and in logs, not hidden.
    let state = controller.state(svc).unwrap_or(ServiceState::Unknown);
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
    let pid = if state == ServiceState::Running {
        controller.running_pid(svc).ok().flatten()
    } else {
        None
    };
    let ports = svc
        .ports
        .iter()
        .map(|port| {
            let in_use = port_in_use(port.port, port.protocol);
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
        can_control: svc.enabled && svc.process.is_some(),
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
                    let controller = PlainProcessController::new(&data.run_dir);
                    data.stack
                        .services
                        .iter()
                        .map(|svc| service_card(svc, &controller, &translator))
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
    let controller = PlainProcessController::new(&loaded.run_dir);

    match action {
        "start" => {
            controller
                .start(svc)
                .map_err(|err| translate_control_error(&translator, err))?;
            let pid = controller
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
        other => translator.message_with("msg-action-failed", &[("reason", other.to_string())]),
    }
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
