use tauri::AppHandle;

use crate::{quiet, settings::SettingsStore};

pub fn is_quiet(settings: &SettingsStore) -> bool {
    let preferences = settings.quiet_preferences();
    quiet::is_quiet(
        &chrono::Local::now(),
        preferences.quiet_hours,
        preferences.paused_until,
    )
}

#[cfg(windows)]
pub fn show(app: &AppHandle, title: &str, body: &str) {
    use crate::focus_existing_window;
    use tauri::Manager;

    let handle = app.clone();
    let title = title.to_owned();
    let body = body.to_owned();
    tauri::async_runtime::spawn(async move {
        if handle
            .try_state::<SettingsStore>()
            .is_some_and(|settings| is_quiet(&settings))
        {
            return;
        }
        // The installer registers this ID with the TextPier Start menu icon.
        let notification = tauri_winrt_notification::Toast::new(&handle.config().identifier);
        let callback_handle = handle.clone();
        if notification
            .title(&title)
            .text1(&body)
            .on_activated(move |_| {
                let handle = callback_handle.clone();
                if callback_handle
                    .run_on_main_thread(move || focus_existing_window(&handle))
                    .is_err()
                {
                    log::warn!("Could not schedule window focus after a notification click.");
                }
                Ok(())
            })
            .show()
            .is_err()
        {
            log::warn!("Could not show a Windows notification.");
        }
    });
}

#[cfg(not(windows))]
pub fn show(_: &AppHandle, _: &str, _: &str) {}
