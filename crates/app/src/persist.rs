//! Locale persistence and small path helpers for the desktop shell.
//!
//! The selected locale survives restarts in a one-line file under the app
//! data directory. `load_locale` runs synchronously during `setup` (before
//! the event loop starts) and reads a file of at most a few bytes; `save_locale`
//! runs on the blocking thread pool like every other filesystem access.

use langowanserver_core::i18n::{self, LOCALE_EN};
use tauri::{AppHandle, Manager};

fn locale_file(app: &AppHandle) -> Option<std::path::PathBuf> {
    let base = app.path().app_data_dir().ok()?;
    Some(base.join("langowanserver").join("locale.txt"))
}

/// The saved locale, or `en` when nothing valid is saved (first run, corrupt
/// file, unknown locale string).
pub fn load_locale(app: &AppHandle) -> String {
    if let Some(path) = locale_file(app) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let candidate = text.trim().to_string();
            if i18n::is_supported(&candidate) {
                return candidate;
            }
        }
    }
    LOCALE_EN.to_string()
}

/// Persist `locale`; runs on the blocking thread pool.
pub async fn save_locale(app: &AppHandle, locale: &str) -> Result<(), String> {
    let path = locale_file(app).ok_or_else(|| "app data dir is unavailable".to_string())?;
    let locale = locale.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        std::fs::write(&path, format!("{locale}\n")).map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}
