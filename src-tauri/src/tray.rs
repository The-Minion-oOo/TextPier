use tauri::{
    AppHandle, Manager, Url, WebviewWindow, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{
    MAIN_WINDOW, autostart, focus_existing_window, notify, open_in_browser,
    settings::SettingsStore, shortcut, update,
};

const TRAY_ID: &str = "textpier";
const OPEN: &str = "open";
const RELOAD: &str = "reload";
const PREVIEWS: &str = "message-previews";
const HOTKEY: &str = "hotkey";
const START_AT_LOGIN: &str = "start-at-login";
const CHECK_UPDATES: &str = "check-updates";
const AUTOMATIC_UPDATES: &str = "automatic-update-checks";
const ABOUT: &str = "about";
const QUIT: &str = "quit";
const PROJECT_URL: &str = "https://github.com/The-Minion-oOo/TextPier";

struct MenuChecks {
    previews: CheckMenuItem<tauri::Wry>,
    hotkey: CheckMenuItem<tauri::Wry>,
    start_at_login: CheckMenuItem<tauri::Wry>,
    automatic_updates: CheckMenuItem<tauri::Wry>,
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| std::io::Error::other("The tray icon is missing."))?;
    let (menu, checks) = build_menu(app)?;
    let login_check = checks.start_at_login.clone();

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("TextPier")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .show_menu_on_right_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            OPEN => focus_existing_window(app),
            RELOAD => {
                if let Some(window) = app.get_webview_window(MAIN_WINDOW)
                    && window.reload().is_err()
                {
                    log::warn!("Could not reload the main window.");
                }
            }
            PREVIEWS => {
                if let (Some(settings), Ok(enabled)) = (
                    app.try_state::<SettingsStore>(),
                    checks.previews.is_checked(),
                ) {
                    settings.set_message_previews(enabled);
                }
            }
            HOTKEY => {
                if let Ok(enabled) = checks.hotkey.is_checked() {
                    shortcut::set_enabled(app, enabled);
                }
                if checks
                    .hotkey
                    .set_checked(shortcut::is_registered(app))
                    .is_err()
                {
                    log::warn!("Could not update the global shortcut menu item.");
                }
            }
            START_AT_LOGIN => {
                toggle_start_at_login();
                refresh_start_at_login(&checks.start_at_login);
            }
            CHECK_UPDATES => update::check(app, update::CheckMode::Manual),
            AUTOMATIC_UPDATES => {
                if let (Some(settings), Ok(enabled)) = (
                    app.try_state::<SettingsStore>(),
                    checks.automatic_updates.is_checked(),
                ) {
                    settings.set_automatic_update_checks(enabled);
                }
            }
            ABOUT => show_about(app),
            QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(move |tray, event| {
            if let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                match button {
                    MouseButton::Left => toggle_main_window(tray.app_handle()),
                    MouseButton::Right => {
                        refresh_start_at_login(&login_check);
                        if tray.show_menu().is_err() {
                            log::warn!("Could not open the tray menu.");
                        }
                    }
                    _ => {}
                }
            }
        })
        .build(app)?;
    Ok(())
}

fn build_menu(app: &AppHandle) -> tauri::Result<(Menu<tauri::Wry>, MenuChecks)> {
    let open = MenuItem::with_id(app, OPEN, "Open TextPier", true, None::<&str>)?;
    let reload = MenuItem::with_id(app, RELOAD, "Reload", true, None::<&str>)?;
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
    let hotkey = CheckMenuItem::with_id(
        app,
        HOTKEY,
        format!("Global shortcut ({})", shortcut::LABEL),
        true,
        shortcut::is_registered(app),
        None::<&str>,
    )?;
    let start_at_login = CheckMenuItem::with_id(
        app,
        START_AT_LOGIN,
        "Start at login",
        true,
        false,
        None::<&str>,
    )?;
    let about = MenuItem::with_id(app, ABOUT, "About TextPier", true, None::<&str>)?;
    let check_updates =
        MenuItem::with_id(app, CHECK_UPDATES, "Check for updates", true, None::<&str>)?;
    let automatic_updates = CheckMenuItem::with_id(
        app,
        AUTOMATIC_UPDATES,
        "Check for updates automatically",
        true,
        app.try_state::<SettingsStore>()
            .is_some_and(|settings| settings.update_preferences().0),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, QUIT, "Quit TextPier", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &reload,
            &PredefinedMenuItem::separator(app)?,
            &previews,
            &hotkey,
            &start_at_login,
            &PredefinedMenuItem::separator(app)?,
            &check_updates,
            &automatic_updates,
            &about,
            &quit,
        ],
    )?;

    Ok((
        menu,
        MenuChecks {
            previews,
            hotkey,
            start_at_login,
            automatic_updates,
        },
    ))
}

fn toggle_start_at_login() {
    let result = autostart::is_enabled().and_then(|enabled| autostart::set_enabled(!enabled));
    if result.is_err() {
        log::warn!("Could not change start at login.");
    }
}

fn refresh_start_at_login(item: &CheckMenuItem<tauri::Wry>) {
    let status = autostart::is_enabled();
    let updated = item
        .set_enabled(status.is_ok())
        .and_then(|()| match status {
            Ok(enabled) => item.set_checked(enabled),
            Err(_) => {
                log::warn!("Could not read start at login.");
                Ok(())
            }
        });
    if updated.is_err() {
        log::warn!("Could not update the start at login menu item.");
    }
}

fn show_about(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let choice = rfd::AsyncMessageDialog::new()
            .set_title(format!("TextPier {}", app.package_info().version))
            .set_description("An unofficial desktop app for Google Messages for Web.\n\nNot affiliated with or endorsed by Google.\n\nMIT License")
            .set_buttons(rfd::MessageButtons::OkCancelCustom("Project page".into(), "Close".into()))
            .show()
            .await;
        if matches!(choice, rfd::MessageDialogResult::Custom(ref label) if label == "Project page")
        {
            match Url::parse(PROJECT_URL) {
                Ok(url) => open_in_browser(&app, &url),
                Err(_) => log::warn!("Could not read the project address."),
            }
        }
    });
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

pub fn toggle_main_window(app: &AppHandle) {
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
