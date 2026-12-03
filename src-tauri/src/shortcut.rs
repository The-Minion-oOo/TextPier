use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{
    Code, Error, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

use crate::{notify, settings::SettingsStore, tray};

static CONFLICT_SHOWN: AtomicBool = AtomicBool::new(false);
pub const LABEL: &str = "Ctrl+Alt+Shift+M";

fn hotkey() -> Shortcut {
    Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT),
        Code::KeyM,
    )
}

pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if *shortcut == hotkey() && event.state == ShortcutState::Pressed {
                let handle = app.clone();
                if app
                    .run_on_main_thread(move || tray::toggle_main_window(&handle))
                    .is_err()
                {
                    log::warn!("Could not schedule the global shortcut action.");
                }
            }
        })
        .build()
}

pub fn restore(app: &AppHandle) {
    if app
        .try_state::<SettingsStore>()
        .is_some_and(|settings| settings.hotkey_enabled())
    {
        set_registration(app, true);
    }
}

pub fn is_registered(app: &AppHandle) -> bool {
    app.global_shortcut().is_registered(hotkey())
}

pub fn set_enabled(app: &AppHandle, enabled: bool) {
    if set_registration(app, enabled)
        && let Some(settings) = app.try_state::<SettingsStore>()
    {
        settings.set_hotkey_enabled(enabled);
    }
}

fn set_registration(app: &AppHandle, enabled: bool) -> bool {
    let global = app.global_shortcut();
    if enabled == global.is_registered(hotkey()) {
        return true;
    }

    if enabled {
        if let Err(error) = global.register(hotkey()) {
            log::warn!("Could not register the {LABEL} global shortcut: {error}");
            // The plugin reports a registration collision as text.
            if matches!(&error, Error::GlobalHotkey(reason) if reason.starts_with("HotKey already registered:"))
                && !CONFLICT_SHOWN.swap(true, Ordering::Relaxed)
            {
                notify::show(
                    app,
                    "TextPier",
                    &format!("{LABEL} is used by another app, so the TextPier shortcut is off."),
                );
            }
            return false;
        }
    } else if global.unregister(hotkey()).is_err() {
        log::warn!("Could not unregister the {LABEL} global shortcut.");
        return false;
    }
    true
}
