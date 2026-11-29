//! System tray for the desktop shell.
//!
//! M0 scope: localized **Show** and **Quit** menu items, left-click raises
//! the dashboard window, right-click opens the menu. The tray labels are
//! resolved once at startup with the saved locale — switching the language
//! in the UI does not re-render the tray until restart (tech_debt #5,
//! `docs/tech_debt.md`).

use langowanserver_core::i18n::Translator;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager};

pub fn build(app: &App, locale: &str) -> Result<(), Box<dyn std::error::Error>> {
    let translator = Translator::new(locale)?;
    let show = MenuItem::with_id(
        app,
        "show",
        translator.message("tray-show"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(
        app,
        "quit",
        translator.message("tray-quit"),
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    let mut builder = TrayIconBuilder::with_id("langowanserver-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip(translator.message("win-title"))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.handle().default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
