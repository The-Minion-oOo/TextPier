use tauri::{
    AppHandle, Manager, WebviewWindow, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{MAIN_WINDOW, focus_existing_window, notify, settings::SettingsStore};

const TRAY_ID: &str = "textpier";
const OPEN: &str = "open";
const PREVIEWS: &str = "message-previews";
const QUIT: &str = "quit";

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| std::io::Error::other("The tray icon is missing."))?;
    let (menu, previews) = build_menu(app)?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("TextPier")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            OPEN => focus_existing_window(app),
            PREVIEWS => {
                if let (Some(settings), Ok(enabled)) =
                    (app.try_state::<SettingsStore>(), previews.is_checked())
                {
                    settings.set_message_previews(enabled);
                }
            }
            QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn build_menu(app: &AppHandle) -> tauri::Result<(Menu<tauri::Wry>, CheckMenuItem<tauri::Wry>)> {
    let open = MenuItem::with_id(app, OPEN, "Open TextPier", true, None::<&str>)?;
    let enabled = app
        .try_state::<SettingsStore>()
        .is_some_and(|settings| settings.show_message_previews());
    let previews = CheckMenuItem::with_id(
        app,
        PREVIEWS,
        "Show message previews",
        true,
        enabled,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, QUIT, "Quit TextPier", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &PredefinedMenuItem::separator(app)?,
            &previews,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    Ok((menu, previews))
}

pub fn handle_close(window: &WebviewWindow) {
    let app = window.app_handle().clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event
            && app.tray_by_id(TRAY_ID).is_some()
            && let Some(window) = app.get_webview_window(MAIN_WINDOW)
            && hide_window(&window)
        {
            api.prevent_close();
        }
    });
}

pub fn is_visible_and_focused(window: &WebviewWindow) -> tauri::Result<bool> {
    Ok(window.is_visible()? && window.is_focused()?)
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        if matches!(is_visible_and_focused(&window), Ok(true)) {
            hide_window(&window);
        } else {
            focus_existing_window(app);
        }
    }
}

fn hide_window(window: &WebviewWindow) -> bool {
    if window.hide().is_err() {
        log::warn!("Could not hide the main window.");
        return false;
    }

    let app = window.app_handle();
    if app
        .try_state::<SettingsStore>()
        .is_some_and(|settings| settings.take_tray_hint())
    {
        notify::show(
            app,
            "TextPier",
            "TextPier is still running. Use the tray icon to open it or quit.",
        );
    }
    true
}

pub fn set_unread(app: &AppHandle, count: u32) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let tooltip = if count == 0 {
            "TextPier".into()
        } else {
            format!("TextPier: {count} unread")
        };
        if tray.set_tooltip(Some(tooltip)).is_err() {
            log::warn!("Could not update the tray tooltip.");
        }
    }
}
