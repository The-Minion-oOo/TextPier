use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::{accounts::Account, one_time_code::Codes, quiet, settings::SettingsStore};

#[cfg(any(windows, test))]
use crate::{locale::Locale, mutes::Duration as MuteDuration};
#[cfg(windows)]
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::{IPropertyValue, TypedEventHandler},
    UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager},
    core::{HSTRING, IInspectable, Interface, h},
};

#[cfg(any(windows, test))]
const COPY_CODE: &str = "copy-code";
#[cfg(any(windows, test))]
const MUTE_SENDER: &str = "mute-sender";
#[cfg(windows)]
const MUTE_DURATION: &str = "mute-duration";

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sound {
    #[default]
    WindowsDefault,
    Message,
    Silent,
}

impl Sound {
    #[cfg(all(test, windows))]
    const ALL: [Self; 3] = [Self::WindowsDefault, Self::Message, Self::Silent];

    pub fn label(self) -> &'static str {
        match self {
            Self::WindowsDefault => "sound_windows_default",
            Self::Message => "sound_message",
            Self::Silent => "sound_silent",
        }
    }

    #[cfg(windows)]
    fn audio_attribute(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::WindowsDefault => None,
            Self::Message => Some(("src", "ms-winsoundevent:Notification.SMS")),
            Self::Silent => Some(("silent", "true")),
        }
    }
}

pub fn sound(app: &AppHandle) -> Sound {
    use tauri::Manager;

    app.try_state::<SettingsStore>()
        .map(|settings| settings.notification_sound())
        .unwrap_or_default()
}

#[cfg(any(windows, test))]
#[derive(Debug, PartialEq, Eq)]
enum ToastAction<'a> {
    Copy(&'a str),
    Mute(&'a str, MuteDuration),
    Focus,
    Ignore,
}

#[cfg(any(windows, test))]
fn toast_action<'a>(
    argument: Option<&str>,
    code: Option<&'a str>,
    mute_tag: Option<&'a str>,
    duration: Option<MuteDuration>,
) -> ToastAction<'a> {
    match (argument, code, mute_tag, duration) {
        (Some(COPY_CODE), Some(code), _, _) => ToastAction::Copy(code),
        (Some(MUTE_SENDER), _, Some(tag), Some(duration)) => ToastAction::Mute(tag, duration),
        (None, _, _, _) => ToastAction::Focus,
        _ => ToastAction::Ignore,
    }
}

#[cfg(any(windows, test))]
fn message_buttons(
    locale: Locale,
    code: Option<&str>,
    can_mute: bool,
) -> [Option<(&'static str, &'static str)>; 2] {
    [
        code.map(|_| (locale.text("copy_code"), COPY_CODE)),
        can_mute.then(|| (locale.text("mute"), MUTE_SENDER)),
    ]
}

pub fn notification_codes(body: &str, show_previews: bool) -> Codes {
    if show_previews {
        return crate::one_time_code::find_codes(body);
    }
    Codes::default()
}

pub fn is_quiet(settings: &SettingsStore) -> bool {
    let preferences = settings.quiet_preferences();
    quiet::is_quiet(
        &quiet::local_now(),
        preferences.quiet_hours,
        preferences.paused_until,
    )
}

#[cfg(windows)]
fn focus_from_banner(app: &AppHandle, account: Account) {
    crate::focus_account(app, account);
}

// Return whether Windows accepted the toast. Quiet hours count as accepted.
#[cfg(windows)]
pub fn show(
    app: &AppHandle,
    account: Account,
    tag: Option<String>,
    title: &str,
    body: &str,
    codes: Codes,
    can_mute: bool,
) -> bool {
    use crate::code_clipboard;
    use tauri::Manager;

    if app
        .try_state::<SettingsStore>()
        .is_some_and(|settings| is_quiet(&settings))
    {
        return true;
    }
    let callback_handle = app.clone();
    let result = (|| {
        let locale = Locale::current();
        let mute_tag = tag.as_ref().filter(|_| can_mute);
        let code = codes.copyable().map(str::to_owned);
        let buttons = message_buttons(locale, code.as_deref(), mute_tag.is_some());
        let toast = make_toast(
            locale,
            account,
            title,
            &codes.mask(body),
            tag.as_deref(),
            &buttons,
            sound(app),
        )?;
        let sender = mute_tag.map(|_| title.to_owned());
        let mute_tag = tag.filter(|_| can_mute);
        // Windows receives action names without the code or sender tag in arguments.
        toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
            move |_, args| {
                let args = args
                    .as_ref()
                    .and_then(|args| args.cast::<ToastActivatedEventArgs>().ok());
                let action = args
                    .as_ref()
                    .and_then(|args| args.Arguments().ok())
                    .filter(|arguments| !arguments.is_empty())
                    .map(|arguments| arguments.to_string_lossy());
                let duration = if action.as_deref() == Some(MUTE_SENDER) {
                    args.as_ref().and_then(selected_duration)
                } else {
                    None
                };
                let result = match toast_action(
                    action.as_deref(),
                    code.as_deref(),
                    mute_tag.as_deref(),
                    duration,
                ) {
                    ToastAction::Copy(code) => {
                        let code = code.to_owned();
                        let handle = callback_handle.clone();
                        callback_handle.run_on_main_thread(move || {
                            if handle
                                .try_state::<SettingsStore>()
                                .is_some_and(|settings| settings.show_message_previews())
                                && let Some(window) = account.window(&handle)
                            {
                                code_clipboard::copy(&window, &code);
                            }
                        })
                    }
                    ToastAction::Mute(tag, duration) => {
                        let tag = tag.to_owned();
                        let sender = sender.clone();
                        let handle = callback_handle.clone();
                        callback_handle.run_on_main_thread(move || {
                            let now = quiet::local_now();
                            if let Some(settings) = handle.try_state::<SettingsStore>()
                                && settings.show_message_previews()
                                && (account == Account::Main || settings.second_enabled())
                                && let Some(end) = duration.end(&now)
                                && let Some(entry) = sender
                                    .as_deref()
                                    .and_then(|title| crate::mutes::Entry::new(account, title, end))
                            {
                                settings.mute_sender(
                                    tag,
                                    entry,
                                    quiet::unix_seconds(now.timestamp()),
                                );
                                crate::settings_window::refresh(&handle);
                            }
                        })
                    }
                    ToastAction::Focus => {
                        focus_from_banner(&callback_handle, account);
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
    result.is_ok()
}

#[cfg(windows)]
fn selected_duration(args: &ToastActivatedEventArgs) -> Option<MuteDuration> {
    let value = args
        .UserInput()
        .ok()?
        .Lookup(&HSTRING::from(MUTE_DURATION))
        .ok()?
        .cast::<IPropertyValue>()
        .ok()?
        .GetString()
        .ok()?;
    MuteDuration::from_choice(&value.to_string_lossy())
}

#[cfg(not(windows))]
pub fn show(
    _: &AppHandle,
    _: Account,
    _: Option<String>,
    _: &str,
    _: &str,
    _: Codes,
    _: bool,
) -> bool {
    true
}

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
pub fn clear_second_history(app: &AppHandle) {
    let cleared = ToastNotificationManager::History().and_then(|history| {
        history.RemoveGroupWithId(
            notification_group(Account::Second),
            &HSTRING::from(&app.config().identifier),
        )
    });
    if cleared.is_err() {
        log::warn!("Could not clear second account notifications.");
    }
}

#[cfg(windows)]
pub fn show_unread(app: &AppHandle, account: Account, increase: u32) {
    let handle = app.clone();
    let result = (|| {
        let toast = unread_toast(Locale::current(), account, increase, sound(app))?;
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            focus_from_banner(&handle, account);
            Ok(())
        }))?;
        deliver(app, &toast)
    })();
    if result.is_err() {
        log::warn!("Could not show an unread notification.");
    }
}

#[cfg(windows)]
fn unread_toast(
    locale: Locale,
    account: Account,
    increase: u32,
    sound: Sound,
) -> windows::core::Result<ToastNotification> {
    let text = if increase == 1 {
        locale.text("new_message").into()
    } else {
        locale.format("unread_messages", &[("count", &increase.to_string())])
    };
    let tag = match account {
        Account::Main => "unread",
        Account::Second => "unread-2",
    };
    make_toast(
        locale,
        account,
        crate::locale::APP_NAME,
        &text,
        Some(tag),
        &[],
        sound,
    )
}

#[cfg(windows)]
fn notification_group(account: Account) -> &'static HSTRING {
    match account {
        Account::Main => h!("messages"),
        Account::Second => h!("messages-2"),
    }
}

#[cfg(windows)]
fn make_toast(
    locale: Locale,
    account: Account,
    title: &str,
    body: &str,
    tag: Option<&str>,
    buttons: &[Option<(&str, &str)>],
    sound: Sound,
) -> windows::core::Result<ToastNotification> {
    let xml = XmlDocument::new()?;
    xml.LoadXml(h!(r#"<toast><visual><binding template="ToastGeneric"><text/><text/></binding></visual></toast>"#))?;
    let nodes = xml.GetElementsByTagName(h!("text"))?;
    let title = format!("{title}{}", account.suffix());
    nodes.Item(0)?.SetInnerText(&HSTRING::from(title))?;
    nodes.Item(1)?.SetInnerText(&HSTRING::from(body))?;
    if let Some((key, value)) = sound.audio_attribute() {
        let audio = xml.CreateElement(h!("audio"))?;
        audio.SetAttribute(&HSTRING::from(key), &HSTRING::from(value))?;
        xml.DocumentElement()?.AppendChild(&audio)?;
    }
    if buttons.iter().any(Option::is_some) {
        let actions = xml.CreateElement(h!("actions"))?;
        let duration_id = HSTRING::from(MUTE_DURATION);
        if buttons
            .iter()
            .flatten()
            .any(|&(_, action)| action == MUTE_SENDER)
        {
            let input = xml.CreateElement(h!("input"))?;
            input.SetAttribute(h!("id"), &duration_id)?;
            input.SetAttribute(h!("type"), h!("selection"))?;
            input.SetAttribute(h!("defaultInput"), h!("hour"))?;
            for (key, label, _) in MuteDuration::CHOICES {
                let selection = xml.CreateElement(h!("selection"))?;
                selection.SetAttribute(h!("id"), &HSTRING::from(key))?;
                selection.SetAttribute(h!("content"), &HSTRING::from(locale.text(label)))?;
                input.AppendChild(&selection)?;
            }
            actions.AppendChild(&input)?;
        }
        for &(label, action) in buttons.iter().flatten() {
            let button = xml.CreateElement(h!("action"))?;
            button.SetAttribute(h!("content"), &HSTRING::from(label))?;
            button.SetAttribute(h!("arguments"), &HSTRING::from(action))?;
            if action == MUTE_SENDER {
                button.SetAttribute(h!("hint-inputId"), &duration_id)?;
            }
            actions.AppendChild(&button)?;
        }
        xml.DocumentElement()?.AppendChild(&actions)?;
    }
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    if let Some(tag) = tag {
        toast.SetTag(&HSTRING::from(tag))?;
        toast.SetGroup(notification_group(account))?;
    }
    Ok(toast)
}

#[cfg(test)]
mod tests {
    use super::{
        COPY_CODE, Locale, MUTE_SENDER, MuteDuration, ToastAction, message_buttons,
        notification_codes, toast_action,
    };
    use crate::accounts::Account;

    #[test]
    fn offers_message_actions_only_for_visible_previews() {
        let body = "Your code is 142653.";
        let locale = Locale::German;
        let preview = notification_codes(body, true);
        let preview = preview.copyable();
        assert_eq!(preview, Some("142653"));
        assert_eq!(
            message_buttons(locale, preview, true),
            [
                Some(("Code kopieren", COPY_CODE)),
                Some(("Stummschalten", MUTE_SENDER)),
            ]
        );
        let redacted = notification_codes(body, false);
        assert_eq!(
            message_buttons(locale, redacted.copyable(), false),
            [None, None]
        );
        assert_eq!(
            message_buttons(locale, None, true),
            [None, Some(("Stummschalten", MUTE_SENDER))]
        );
    }

    #[test]
    fn copies_only_the_in_memory_code_for_the_copy_action() {
        assert_eq!(
            toast_action(None, Some("142653"), None, None),
            ToastAction::Focus
        );
        assert_eq!(
            toast_action(Some(COPY_CODE), Some("142653"), None, None),
            ToastAction::Copy("142653")
        );
        assert_eq!(
            toast_action(Some(COPY_CODE), None, None, None),
            ToastAction::Ignore
        );
        assert_eq!(
            toast_action(Some("142653"), Some("724081"), None, None),
            ToastAction::Ignore
        );
    }

    #[test]
    fn mute_uses_only_the_sender_tag_from_the_toast_callback() {
        let tag = "0123456789abcdef";
        assert_eq!(
            toast_action(
                Some(MUTE_SENDER),
                None,
                Some(tag),
                Some(MuteDuration::EightHours)
            ),
            ToastAction::Mute(tag, MuteDuration::EightHours)
        );
        assert_eq!(
            toast_action(Some(MUTE_SENDER), None, None, Some(MuteDuration::Hour)),
            ToastAction::Ignore
        );
        assert_eq!(
            toast_action(Some(MUTE_SENDER), None, Some(tag), None),
            ToastAction::Ignore
        );
        assert_eq!(
            toast_action(Some(tag), None, Some(tag), Some(MuteDuration::Hour)),
            ToastAction::Ignore
        );
    }

    #[test]
    fn sender_tags_are_stable_and_vary_by_salt_account_and_sender() {
        use crate::mutes::sender_tag;

        let sender = "Example Sender";
        let salt = [7; 32];
        let tag = sender_tag(&salt, Account::Main, sender);
        assert_eq!(tag, sender_tag(&salt, Account::Main, sender));
        assert_ne!(tag, sender_tag(&salt, Account::Main, "Another Sender"));
        assert_ne!(tag, sender_tag(&salt, Account::Second, sender));
        assert_ne!(tag, sender_tag(&[9; 32], Account::Main, sender));
        assert!(tag.as_deref().is_some_and(crate::mutes::valid_tag));
    }

    #[cfg(windows)]
    #[test]
    fn long_message_toast_offers_one_copy_action_without_the_digits() -> windows::core::Result<()> {
        let body = crate::one_time_code::LONG_EXAMPLE;
        let locale = Locale::English;
        let codes = notification_codes(body, true);
        let preview = codes.mask(body);
        let buttons = message_buttons(locale, codes.copyable(), true);
        let toast = super::make_toast(
            locale,
            Account::Main,
            "Example Air",
            &preview,
            None,
            &buttons,
            super::Sound::default(),
        )?;
        let xml = toast.Content()?.GetXml()?.to_string_lossy();
        assert_eq!(codes.copyable(), Some("482915"));
        assert!(xml.contains(&body.replace("482915", "••••••")));
        assert!(!xml.contains("482915"));
        assert_eq!(
            xml.matches("content=\"Copy code\" arguments=\"copy-code\"")
                .count(),
            1
        );
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn cleaned_text_always_builds_a_toast() -> windows::core::Result<()> {
        let body = crate::bridge::clean_text("Lunch\u{fffe} at\u{ffff} noon\u{0}?", 400, true);
        let toast = super::make_toast(
            Locale::English,
            Account::Main,
            "Example Sender",
            &body,
            None,
            &[],
            super::Sound::default(),
        )?;
        let xml = toast.Content()?.GetXml()?.to_string_lossy();
        assert!(xml.contains("Lunch at noon?"));
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn page_toasts_keep_the_sender_tag_and_escape_preview_text() -> windows::core::Result<()> {
        let tag = crate::mutes::sender_tag(&[7; 32], Account::Main, "Example Sender")
            .expect("a nonempty sender should have a tag");
        let buttons = [
            Some(("Copy & paste", COPY_CODE)),
            Some(("Mute", MUTE_SENDER)),
        ];
        let first = super::make_toast(
            Locale::English,
            Account::Main,
            "Example Sender",
            "<first preview>",
            Some(&tag),
            &buttons,
            super::Sound::default(),
        )?;
        let second = super::make_toast(
            Locale::English,
            Account::Main,
            "TextPier",
            "New message",
            Some(&tag),
            &[],
            super::Sound::default(),
        )?;
        assert_eq!(first.Tag()?, second.Tag()?);
        assert_eq!(first.Group()?.to_string_lossy(), "messages");
        let xml = first.Content()?.GetXml()?.to_string_lossy();
        assert!(xml.contains("&lt;first preview&gt;"));
        assert!(xml.contains("Copy &amp; paste"));
        assert!(xml.contains("arguments=\"copy-code\""));
        assert!(xml.contains("arguments=\"mute-sender\""));
        assert!(xml.contains("type=\"selection\""));
        assert!(xml.contains("defaultInput=\"hour\""));
        assert!(xml.contains("hint-inputId=\"mute-duration\""));
        for (key, label, _) in MuteDuration::CHOICES {
            assert!(xml.contains(&format!("id=\"{key}\"")));
            assert!(xml.contains(Locale::English.text(label)));
        }
        assert!(!xml.contains(&tag));
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn unread_toasts_share_a_tag_and_have_no_preview_or_actions() -> windows::core::Result<()> {
        for (count, expected) in [(1, "New message"), (3, "3 unread messages")] {
            let toast = super::unread_toast(
                Locale::English,
                crate::accounts::Account::Main,
                count,
                super::Sound::default(),
            )?;
            assert_eq!(toast.Tag()?.to_string_lossy(), "unread");
            assert_eq!(toast.Group()?.to_string_lossy(), "messages");
            let xml = toast.Content()?.GetXml()?.to_string_lossy();
            assert!(xml.contains(expected));
            assert!(!xml.contains("<actions"));
        }
        let second = super::unread_toast(
            Locale::English,
            crate::accounts::Account::Second,
            1,
            super::Sound::default(),
        )?;
        assert_eq!(second.Tag()?.to_string_lossy(), "unread-2");
        assert!(
            second
                .Content()?
                .GetXml()?
                .to_string_lossy()
                .contains("TextPier (2)")
        );
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn page_and_generic_toasts_share_the_sound_preference() -> windows::core::Result<()> {
        use super::Sound;

        for sound in Sound::ALL {
            for toast in [
                super::make_toast(
                    Locale::English,
                    Account::Main,
                    "Example Sender",
                    "Sample",
                    None,
                    &[],
                    sound,
                )?,
                super::unread_toast(Locale::English, crate::accounts::Account::Main, 2, sound)?,
            ] {
                let xml = toast.Content()?.GetXml()?.to_string_lossy();
                assert!(xml.contains("<visual>"));
                match sound {
                    Sound::WindowsDefault => assert!(!xml.contains("<audio")),
                    Sound::Message => {
                        assert!(xml.contains("src=\"ms-winsoundevent:Notification.SMS\""))
                    }
                    Sound::Silent => assert!(xml.contains("silent=\"true\"")),
                }
            }
        }
        Ok(())
    }
}
