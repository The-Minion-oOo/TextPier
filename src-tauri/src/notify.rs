use tauri::AppHandle;

use crate::{quiet, settings::SettingsStore};

#[cfg(any(windows, test))]
const COPY_CODE: &str = "copy-code";

#[cfg(any(windows, test))]
#[derive(Debug, PartialEq, Eq)]
enum ToastAction<'a> {
    Copy(&'a str),
    Focus,
    Ignore,
}

#[cfg(any(windows, test))]
fn toast_action<'a>(argument: Option<&str>, code: Option<&'a str>) -> ToastAction<'a> {
    match (argument, code) {
        (Some(COPY_CODE), Some(code)) => ToastAction::Copy(code),
        (None, _) => ToastAction::Focus,
        _ => ToastAction::Ignore,
    }
}

pub fn notification_code(body: &str, show_previews: bool) -> Option<String> {
    if show_previews {
        return crate::one_time_code::find_one_time_code(body);
    }
    None
}

pub fn is_quiet(settings: &SettingsStore) -> bool {
    let preferences = settings.quiet_preferences();
    quiet::is_quiet(
        &chrono::Local::now(),
        preferences.quiet_hours,
        preferences.paused_until,
    )
}

#[cfg(windows)]
pub fn show(app: &AppHandle, title: &str, body: &str, code: Option<String>) {
    use crate::{MAIN_WINDOW, code_clipboard, focus_existing_window, locale::Locale};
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
        // Windows receives only the action name. Its handler keeps the code in memory.
        let notification = if code.is_some() {
            notification.add_button(Locale::current().text("copy_code"), COPY_CODE)
        } else {
            notification
        };
        let callback_handle = handle.clone();
        if notification
            .title(&title)
            .text1(&body)
            .on_activated(move |action| {
                let handle = callback_handle.clone();
                let result = match toast_action(action.as_deref(), code.as_deref()) {
                    ToastAction::Copy(code) => {
                        let code = code.to_owned();
                        callback_handle.run_on_main_thread(move || {
                            if handle
                                .try_state::<SettingsStore>()
                                .is_some_and(|settings| settings.show_message_previews())
                                && let Some(window) = handle.get_webview_window(MAIN_WINDOW)
                            {
                                code_clipboard::copy(&window, &code);
                            }
                        })
                    }
                    ToastAction::Focus => {
                        callback_handle.run_on_main_thread(move || focus_existing_window(&handle))
                    }
                    ToastAction::Ignore => Ok(()),
                };
                if result.is_err() {
                    log::warn!("Could not schedule the notification action.");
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
pub fn show(_: &AppHandle, _: &str, _: &str, _: Option<String>) {}

#[cfg(test)]
mod tests {
    use super::{COPY_CODE, ToastAction, notification_code, toast_action};

    #[test]
    fn offers_copy_only_for_visible_previews() {
        let body = "Your code is 142653.";
        assert_eq!(notification_code(body, false), None);
        assert_eq!(notification_code(body, true).as_deref(), Some("142653"));
    }

    #[test]
    fn copies_only_the_in_memory_code_for_the_copy_action() {
        assert_eq!(toast_action(None, Some("142653")), ToastAction::Focus);
        assert_eq!(
            toast_action(Some(COPY_CODE), Some("142653")),
            ToastAction::Copy("142653")
        );
        assert_eq!(toast_action(Some(COPY_CODE), None), ToastAction::Ignore);
        assert_eq!(
            toast_action(Some("142653"), Some("724081")),
            ToastAction::Ignore
        );
    }
}
