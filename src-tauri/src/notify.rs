use tauri::AppHandle;

use crate::{quiet, settings::SettingsStore};

#[cfg(any(windows, test))]
use crate::locale::Locale;
#[cfg(windows)]
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager},
    core::{HSTRING, IInspectable, Interface, h},
};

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

#[cfg(any(windows, test))]
fn copy_button(locale: Locale, code: Option<&str>) -> Option<(&'static str, &'static str)> {
    code.map(|_| (locale.text("copy_code"), COPY_CODE))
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
fn focus_from_banner(app: &AppHandle) {
    let handle = app.clone();
    if app
        .run_on_main_thread(move || crate::focus_existing_window(&handle))
        .is_err()
    {
        log::warn!("Could not restore the window after a notification click.");
    }
}

#[cfg(windows)]
fn sender_tag(sender: &str) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;

    // Use the 16-character tag limit supported by the desktop toast API.
    let mut tag = String::with_capacity(16);
    for byte in Sha256::digest(sender.as_bytes()).iter().take(8) {
        let _ = write!(&mut tag, "{byte:02x}");
    }
    tag
}

#[cfg(windows)]
pub fn show(app: &AppHandle, sender: Option<&str>, title: &str, body: &str, code: Option<String>) {
    use crate::{MAIN_WINDOW, code_clipboard};
    use tauri::Manager;

    if app
        .try_state::<SettingsStore>()
        .is_some_and(|settings| is_quiet(&settings))
    {
        return;
    }
    let callback_handle = app.clone();
    let result = (|| {
        let tag = sender.map(sender_tag);
        let button = copy_button(Locale::current(), code.as_deref());
        let toast = make_toast(title, body, tag.as_deref(), button)?;
        // The code stays in the callback. Windows receives only the action name.
        toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
            move |_, args| {
                let action = args
                    .as_ref()
                    .and_then(|args| args.cast::<ToastActivatedEventArgs>().ok())
                    .and_then(|args| args.Arguments().ok())
                    .filter(|arguments| !arguments.is_empty())
                    .map(|arguments| arguments.to_string_lossy());
                let result = match toast_action(action.as_deref(), code.as_deref()) {
                    ToastAction::Copy(code) => {
                        let code = code.to_owned();
                        let handle = callback_handle.clone();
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
                        focus_from_banner(&callback_handle);
                        Ok(())
                    }
                    ToastAction::Ignore => Ok(()),
                };
                if result.is_err() {
                    log::warn!("Could not schedule the notification action.");
                }
                Ok(())
            },
        ))?;
        deliver(app, &toast)
    })();
    if result.is_err() {
        log::warn!("Could not show a Windows notification.");
    }
}

#[cfg(not(windows))]
pub fn show(_: &AppHandle, _: Option<&str>, _: &str, _: &str, _: Option<String>) {}

#[cfg(windows)]
fn deliver(app: &AppHandle, toast: &ToastNotification) -> windows::core::Result<()> {
    // The installer registers this ID with the TextPier Start menu icon.
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(&app.config().identifier))?
        .Show(toast)
}

#[cfg(windows)]
pub fn clear_history(app: &AppHandle) {
    let cleared = ToastNotificationManager::History()
        .and_then(|history| history.ClearWithId(&HSTRING::from(&app.config().identifier)));
    if cleared.is_err() {
        log::warn!("Could not clear TextPier notifications.");
    }
}

#[cfg(windows)]
pub fn show_unread(app: &AppHandle, increase: u32) {
    let handle = app.clone();
    let result = (|| {
        let toast = unread_toast(Locale::current(), increase)?;
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            focus_from_banner(&handle);
            Ok(())
        }))?;
        deliver(app, &toast)
    })();
    if result.is_err() {
        log::warn!("Could not show an unread notification.");
    }
}

#[cfg(windows)]
fn unread_toast(locale: Locale, increase: u32) -> windows::core::Result<ToastNotification> {
    let text = if increase == 1 {
        locale.text("new_message").into()
    } else {
        locale.format("unread_messages", &[("count", &increase.to_string())])
    };
    make_toast(crate::locale::APP_NAME, &text, Some("unread"), None)
}

#[cfg(windows)]
fn make_toast(
    title: &str,
    body: &str,
    tag: Option<&str>,
    button: Option<(&str, &str)>,
) -> windows::core::Result<ToastNotification> {
    let xml = XmlDocument::new()?;
    xml.LoadXml(h!(r#"<toast><visual><binding template="ToastGeneric"><text/><text/></binding></visual></toast>"#))?;
    let nodes = xml.GetElementsByTagName(h!("text"))?;
    nodes.Item(0)?.SetInnerText(&HSTRING::from(title))?;
    nodes.Item(1)?.SetInnerText(&HSTRING::from(body))?;
    if let Some((label, action)) = button {
        let buttons = xml.CreateElement(h!("actions"))?;
        let button = xml.CreateElement(h!("action"))?;
        button.SetAttribute(h!("content"), &HSTRING::from(label))?;
        button.SetAttribute(h!("arguments"), &HSTRING::from(action))?;
        buttons.AppendChild(&button)?;
        xml.DocumentElement()?.AppendChild(&buttons)?;
    }
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    if let Some(tag) = tag {
        toast.SetTag(&HSTRING::from(tag))?;
        toast.SetGroup(h!("messages"))?;
    }
    Ok(toast)
}

#[cfg(test)]
mod tests {
    use super::{COPY_CODE, Locale, ToastAction, copy_button, notification_code, toast_action};

    #[test]
    fn offers_copy_only_for_visible_previews() {
        let body = "Your code is 142653.";
        let locale = Locale::German;
        let preview = notification_code(body, true);
        assert_eq!(preview.as_deref(), Some("142653"));
        assert_eq!(
            copy_button(locale, preview.as_deref()),
            Some(("Code kopieren", COPY_CODE))
        );
        let redacted = notification_code(body, false);
        assert_eq!(copy_button(locale, redacted.as_deref()), None);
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

    #[cfg(windows)]
    #[test]
    fn sender_tags_are_stable_distinct_and_contain_only_the_hash() {
        let sender = "Example Sender";
        let tag = super::sender_tag(sender);
        assert_eq!(tag, super::sender_tag(sender));
        assert_ne!(tag, super::sender_tag("Another Sender"));
        assert_eq!(tag.len(), 16);
        assert!(tag.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert!(!tag.contains(sender));
    }

    #[cfg(windows)]
    #[test]
    fn page_toasts_keep_the_sender_tag_and_escape_preview_text() -> windows::core::Result<()> {
        let tag = super::sender_tag("Example Sender");
        let button = Some(("Copy & paste", COPY_CODE));
        let first = super::make_toast("Example Sender", "<first preview>", Some(&tag), button)?;
        let second = super::make_toast("TextPier", "New message", Some(&tag), None)?;
        assert_eq!(first.Tag()?, second.Tag()?);
        assert_eq!(first.Group()?.to_string_lossy(), "messages");
        let xml = first.Content()?.GetXml()?.to_string_lossy();
        assert!(xml.contains("&lt;first preview&gt;"));
        assert!(xml.contains("Copy &amp; paste"));
        assert!(xml.contains("arguments=\"copy-code\""));
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn unread_toasts_share_a_tag_and_have_no_preview_or_actions() -> windows::core::Result<()> {
        for (count, expected) in [(1, "New message"), (3, "3 unread messages")] {
            let toast = super::unread_toast(Locale::English, count)?;
            assert_eq!(toast.Tag()?.to_string_lossy(), "unread");
            assert_eq!(toast.Group()?.to_string_lossy(), "messages");
            let xml = toast.Content()?.GetXml()?.to_string_lossy();
            assert!(xml.contains(expected));
            assert!(!xml.contains("<actions"));
        }
        Ok(())
    }
}
