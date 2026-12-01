//! LangowanServer desktop shell (Tauri v2) — milestone M0 "dashboard v0".
//!
//! What this shell does in M0:
//!
//! * one status card per service of the local stack file (state + pid +
//!   ports + start/stop/restart buttons) — driven by
//!   [`langowanserver_services`], with all blocking work moved onto
//!   `tauri::async_runtime::spawn_blocking`;
//! * a system tray (localized Show / Quit, left-click raises the window);
//! * an end-to-end locale switcher for **en** and **id** — every visible
//!   string comes from the workspace `locales/*.ftl` files through
//!   [`langowanserver_core::i18n`]; there are zero hardcoded UI strings here
//!   (enforced by `.github/scripts/check_i18n.sh`);
//! * visibly **disabled** tabs for the planned Config / Install / Plugins
//!   panels, with tooltips pointing at `docs/tech_debt.md` (honesty rule);
//! * a static **About** page rendering the bundled `about/*.md` files.
//!
//! The window title is set from the locale in `setup` (the `title` in
//! `tauri.conf.json` is only the pre-setup fallback; the product name is a
//! brand and identical in every locale).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod persist;
mod tray;

use langowanserver_core::i18n::Translator;

fn main() {
    let builder = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::dashboard_state,
            commands::service_action,
            commands::service_events,
            commands::get_locale,
            commands::get_translations,
            commands::set_locale,
            commands::about_content,
        ])
        .setup(|app| {
            let locale = persist::load_locale(app.handle());
            app.manage(commands::AppState::with_locale(locale.clone()));
            tray::build(app, &locale)?;
            if let Some(window) = app.get_webview_window("main") {
                let translator = Translator::new(&locale)?;
                window.set_title(&translator.message("win-title"))?;
            }
            Ok(())
        });

    if let Err(err) = builder.run(tauri::generate_context!()) {
        eprintln!("fatal: LangowanServer desktop shell failed to start: {err}");
        std::process::exit(1);
    }
}
