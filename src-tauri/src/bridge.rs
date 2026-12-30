use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};

use jiff::Timestamp;
use tauri::{AppHandle, Manager, State, UserAttentionType, WebviewWindow};

use crate::{
    accounts::Account,
    locale::{APP_NAME, Locale},
    nav, notify, quiet,
    settings::SettingsStore,
    tray,
};

const MAX_COUNT: u32 = 999;
const MAX_TITLE: usize = 120;
const MAX_BODY: usize = 400;
const BURST: usize = 10;
const REFILL_DELAY: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct NotificationBucket {
    used_at: VecDeque<Instant>,
}

impl NotificationBucket {
    fn take(&mut self, now: Instant) -> bool {
        // Each spent token returns ten seconds after use.
        while self
            .used_at
            .front()
            .is_some_and(|&spent| now.saturating_duration_since(spent) >= REFILL_DELAY)
        {
            self.used_at.pop_front();
        }
        if self.used_at.len() == BURST {
            return false;
        }

        self.used_at.push_back(now);
        true
    }
}

pub(crate) fn from_messages(window: &WebviewWindow) -> bool {
    messages_account(window).is_some()
}

fn messages_account(window: &WebviewWindow) -> Option<Account> {
    let account = window
        .url()
        .ok()
        .and_then(|url| allowed_account(window.label(), &url));
    if account.is_none() {
        log::debug!("Ignored a page command outside Messages for Web.");
    }
    account
}

fn allowed_account(label: &str, url: &tauri::Url) -> Option<Account> {
    Account::from_label(label).filter(|_| nav::is_messages_origin(url))
}

fn clamp_count(count: u32) -> u32 {
    count.min(MAX_COUNT)
}

#[tauri::command]
pub fn set_unread(window: WebviewWindow, count: u32) {
    if let Some(account) = messages_account(&window) {
        let count = clamp_count(count);
        tray::set_unread(window.app_handle(), account, count);
        #[cfg(windows)]
        crate::unread_fallback::observe(&window, account, count);
    }
}

pub fn update_unread(window: &WebviewWindow, count: u32) {
    if let Some(account) = Account::from_label(window.label()) {
        tray::set_unread(window.app_handle(), account, count);
    }
}

#[cfg(not(windows))]
pub fn refresh_badges(_: &AppHandle) {}

#[cfg(windows)]
pub fn refresh_badges(app: &AppHandle) {
    let count = tray::total_unread(app);
    let icon = (count != 0).then(|| {
        let (width, height, pixels) = crate::badge::badge_rgba(count);
        tauri::image::Image::new_owned(pixels, width, height)
    });
    for window in Account::ALL
        .into_iter()
        .filter_map(|account| account.window(app))
    {
        if window.set_overlay_icon(icon.clone()).is_err() {
            log::warn!("Could not update the unread badge.");
        }
    }
}

#[tauri::command]
pub fn notify(
    window: WebviewWindow,
    title: String,
    body: String,
    settings: State<'_, SettingsStore>,
) {
    let Some(account) = messages_account(&window) else {
        return;
    };
    if !allows_notification(&window, &settings) {
        return;
    }
    let sender = clean_text(&title, MAX_TITLE, false);
    let tag = settings.sender_tag(account, &title);
    let muted =
        settings.is_conversation_muted(account, &title, quiet::unix_seconds(Timestamp::now()));
    let app = window.app_handle();
    let now = Instant::now();
    if !muted && !take_notification_slot(app, now) {
        return;
    }

    if !muted {
        if !show_page_toast(app, &settings, account, tag, &sender, &body) {
            return;
        }
        flash_taskbar(&window, &settings);
    }
    // A muted or accepted notification accounts for its unread rise.
    #[cfg(windows)]
    crate::unread_fallback::record_page_toast(app, account, now);
}

fn show_page_toast(
    app: &AppHandle,
    settings: &SettingsStore,
    account: Account,
    tag: Option<String>,
    sender: &str,
    body: &str,
) -> bool {
    let show_previews = settings.show_message_previews();
    let (title, body) = notification_text(Locale::current(), sender, body, show_previews);
    let codes = notify::notification_codes(&body, show_previews);
    notify::show(
        app,
        account,
        tag,
        title,
        &body,
        codes,
        show_previews && !sender.is_empty(),
    )
}

// Windows stops the flashing when the window comes to the front.
pub(crate) fn flash_taskbar(window: &WebviewWindow, settings: &SettingsStore) {
    if settings.flash_taskbar()
        && window
            .request_user_attention(Some(UserAttentionType::Informational))
            .is_err()
    {
        log::warn!("Could not flash the taskbar button.");
    }
}

pub(crate) fn allows_notification(window: &WebviewWindow, settings: &SettingsStore) -> bool {
    matches!(tray::is_visible_and_focused(window), Ok(false)) && !notify::is_quiet(settings)
}

pub(crate) fn take_notification_slot(app: &AppHandle, now: Instant) -> bool {
    app.try_state::<Mutex<NotificationBucket>>()
        .is_some_and(|bucket| bucket.lock().is_ok_and(|mut bucket| bucket.take(now)))
}

fn notification_text<'a>(
    locale: Locale,
    sender: &'a str,
    body: &str,
    show_previews: bool,
) -> (&'a str, String) {
    let new_message = locale.text("new_message");
    if !show_previews {
        return (APP_NAME, new_message.into());
    }

    let title = if sender.is_empty() {
        new_message
    } else {
        sender
    };
    (title, clean_text(body, MAX_BODY, true))
}

pub(crate) fn clean_text(input: &str, limit: usize, allow_newline: bool) -> String {
    let allowed = |c: char| {
        (!c.is_control() || (allow_newline && c == '\n'))
            && !matches!(
                c,
                '\u{200b}'..='\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{2060}'..='\u{2064}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{061c}'
                    | '\u{feff}'
                    // XML does not allow these two, so Windows would reject the toast.
                    | '\u{fffe}'
                    | '\u{ffff}'
            )
    };
    let mut chars = input
        .trim_matches(|c: char| c.is_whitespace() || !allowed(c))
        .chars()
        .filter(|&c| allowed(c));

    let mut text: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        text.pop();
        text.push('…');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_messages_windows_get_the_two_messages_commands()
    -> Result<(), Box<dyn std::error::Error>> {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/remote.json"))?;
        assert_eq!(capability["local"], false);
        assert_eq!(capability["windows"], serde_json::json!(["main", "second"]));
        assert_eq!(
            capability["permissions"],
            serde_json::json!(["allow-set-unread", "allow-notify"])
        );
        assert_eq!(
            capability["remote"]["urls"],
            serde_json::json!(["https://messages.google.com/*"])
        );
        let messages = tauri::Url::parse("https://messages.google.com/web")?;
        assert_eq!(allowed_account("main", &messages), Some(Account::Main));
        assert_eq!(allowed_account("second", &messages), Some(Account::Second));
        assert_eq!(allowed_account("about", &messages), None);
        assert_eq!(
            allowed_account(
                "second",
                &tauri::Url::parse("https://accounts.google.com/")?
            ),
            None
        );
        Ok(())
    }

    fn format_notification(locale: Locale, title: &str, body: &str) -> (String, String) {
        let sender = clean_text(title, MAX_TITLE, false);
        let (title, body) = notification_text(locale, &sender, body, true);
        (title.into(), body)
    }

    #[test]
    fn clamps_unread_counts() {
        assert_eq!(clamp_count(0), 0);
        assert_eq!(clamp_count(42), 42);
        assert_eq!(clamp_count(999), 999);
        assert_eq!(clamp_count(u32::MAX), 999);
    }

    #[test]
    fn strips_controls_except_body_newlines_and_trims_whitespace() {
        let text = format_notification(
            Locale::English,
            " \u{0}Sam\nExample\t ",
            "\n First\r\nSecond\u{7f} \n",
        );
        assert_eq!(text, ("SamExample".into(), "First\nSecond".into()));
        assert_eq!(
            format_notification(Locale::English, "\r\n\t ", "").0,
            "New message"
        );
    }

    #[test]
    fn strips_invisible_controls_from_a_spoofed_sender_and_preview() {
        let title = "\u{feff} Example\u{202e}\u{2066} Sender\u{2069}\u{200f} ";
        let body = " First\u{200b}\u{2028}\u{2029}\u{2060}\u{061c}\nSecond ";
        assert_eq!(
            format_notification(Locale::English, title, body),
            ("Example Sender".into(), "First\nSecond".into())
        );
    }

    #[test]
    fn truncates_at_character_boundaries_within_the_limits() {
        let (title, body) =
            format_notification(Locale::English, &"é".repeat(121), &"界".repeat(401));
        assert_eq!(title, format!("{}…", "é".repeat(119)));
        assert_eq!(body, format!("{}…", "界".repeat(399)));
        assert_eq!(
            clean_text(&"é".repeat(120), MAX_TITLE, false),
            "é".repeat(120)
        );
    }

    #[test]
    fn hides_both_preview_fields() {
        assert_eq!(
            notification_text(Locale::French, "Sender", "Sample", false),
            (APP_NAME, "Nouveau message".into())
        );
    }

    #[test]
    fn limits_each_ten_second_window_to_ten_notifications() {
        let mut bucket = NotificationBucket::default();
        let start = Instant::now();
        for _ in 0..9 {
            assert!(bucket.take(start));
        }
        assert!(bucket.take(start + Duration::from_secs(1)));
        assert!(!bucket.take(start + Duration::from_millis(9_999)));
        for _ in 0..9 {
            assert!(bucket.take(start + REFILL_DELAY));
        }
        assert!(!bucket.take(start + REFILL_DELAY));
        assert!(bucket.take(start + Duration::from_secs(11)));
    }
}
