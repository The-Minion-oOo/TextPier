use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

use crate::focus_existing_window;

pub fn register_click_handler(app: &AppHandle) -> tauri_plugin_notification::Result<()> {
    let handle = app.clone();
    app.notification().on_action(move |action| {
        if action.action_id() == "tap" {
            let app = handle.clone();
            if handle
                .run_on_main_thread(move || focus_existing_window(&app))
                .is_err()
            {
                log::warn!("Could not schedule window focus after a notification click.");
            }
        }
    })
}

pub fn show(app: &AppHandle, title: &str, body: &str) {
    if app
        .notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .is_err()
    {
        log::warn!("Could not show a Windows notification.");
    }
}
