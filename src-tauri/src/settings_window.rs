use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use jiff::Timestamp;
use serde::Serialize;
use tauri::{
    AppHandle, Manager, UriSchemeContext, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent, Wry,
    http::{Method, Request, Response},
    webview::{NewWindowResponse, PageLoadEvent},
};

use crate::{
    about,
    accounts::{self, Account},
    autostart, hello, local_window,
    locale::Locale,
    mutes::{self, End, Entry as MuteEntry},
    notify::Sound,
    open_in_browser, quiet,
    settings::{LoadProblem, SettingsStore},
    shortcut::{self, HotkeyPreset},
    tray, update, window_frame, zoom,
};

pub const WINDOW: &str = "settings";
pub const PROTOCOL: &str = "textpier-settings-ui";
const PAGE: &str = "textpier-settings-ui://localhost/";
const WINDOWS_PAGE: &str = "http://textpier-settings-ui.localhost/";

/// The tab to show when the window opens.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Page {
    Overview,
    About,
}

impl Page {
    fn id(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::About => "about",
        }
    }
}

const QUIET_CHOICES: [(&str, Option<quiet::Hours>); 5] = [
    ("off", None),
    ("22-07", Some((22, 7))),
    ("23-07", Some((23, 7))),
    ("21-08", Some((21, 8))),
    ("00-08", Some((0, 8))),
];
const SHORTCUT_CHOICES: [(&str, HotkeyPreset); 5] = [
    ("ctrl-alt-shift-m", HotkeyPreset::CtrlAltShiftM),
    ("ctrl-alt-m", HotkeyPreset::CtrlAltM),
    ("ctrl-shift-space", HotkeyPreset::CtrlShiftSpace),
    ("alt-shift-m", HotkeyPreset::AltShiftM),
    ("ctrl-alt-t", HotkeyPreset::CtrlAltT),
];
const SOUND_CHOICES: [(&str, Sound); 3] = [
    ("windows-default", Sound::WindowsDefault),
    ("message", Sound::Message),
    ("silent", Sound::Silent),
];

fn asset(label: &str, method: &Method, path: &str) -> Option<(&'static str, &'static [u8])> {
    if label != WINDOW || method != Method::GET {
        return None;
    }
    match path {
        "/" | "/index.html" => Some((
            "text/html; charset=utf-8",
            include_bytes!("../settings/index.html"),
        )),
        "/settings.css" => Some((
            "text/css; charset=utf-8",
            include_bytes!("../settings/settings.css"),
        )),
        "/settings.js" => Some((
            "text/javascript; charset=utf-8",
            include_bytes!("../settings/settings.js"),
        )),
        "/icon.png" => Some(("image/png", include_bytes!("../icons/128x128.png"))),
        _ => None,
    }
}

pub fn serve(
    context: UriSchemeContext<'_, Wry>,
    request: Request<Vec<u8>>,
) -> Response<&'static [u8]> {
    local_window::asset_response(asset(
        context.webview_label(),
        request.method(),
        request.uri().path(),
    ))
}

#[derive(Debug, Eq, PartialEq)]
enum Action {
    RetrySave,
    Previews(bool),
    Sound(Sound),
    FlashTaskbar(bool),
    QuietHours(Option<quiet::Hours>),
    TextSize(zoom::Preset),
    Mica(bool),
    HideOnLock(bool),
    Shortcut(Option<HotkeyPreset>),
    Hello(hello::Mode),
    SecondAccount(bool),
    StartAtLogin(bool),
    AutomaticUpdates(bool),
    UnmuteAll,
    Unmute(String),
    RemoveSecond,
    ClearCache(Account),
    CheckUpdate,
    PauseHour,
    Resume,
    OpenMessages,
    RefreshDetails,
    CopyDetails,
    OpenLogs,
}

fn choice<T: Copy>(choices: &[(&str, T)], value: &str) -> Option<T> {
    choices
        .iter()
        .find(|(key, _)| *key == value)
        .map(|(_, item)| *item)
}

fn parse_action(url: &Url) -> Option<Action> {
    use Action::*;

    match url.as_str() {
        "textpier-settings://retry-save" => return Some(RetrySave),
        "textpier-settings://unmute-all" => return Some(UnmuteAll),
        "textpier-settings://remove-second" => return Some(RemoveSecond),
        "textpier-settings://check-now" => return Some(CheckUpdate),
        "textpier-settings://pause-hour" => return Some(PauseHour),
        "textpier-settings://resume" => return Some(Resume),
        "textpier-settings://open-messages" => return Some(OpenMessages),
        "textpier-settings://refresh-details" => return Some(RefreshDetails),
        "textpier-settings://copy-details" => return Some(CopyDetails),
        "textpier-settings://open-logs" => return Some(OpenLogs),
        "textpier-settings://clear-cache/main" => return Some(ClearCache(Account::Main)),
        "textpier-settings://clear-cache/second" => return Some(ClearCache(Account::Second)),
        _ => {}
    }
    if let Some(tag) = url.as_str().strip_prefix("textpier-settings://unmute/") {
        return mutes::valid_tag(tag).then(|| Unmute(tag.to_ascii_lowercase()));
    }
    let (key, value) = url
        .as_str()
        .strip_prefix("textpier-settings://set/")?
        .split_once('/')?;
    let toggle = choice(&[("on", true), ("off", false)], value);
    match key {
        "previews" => toggle.map(Previews),
        "sound" => choice(&SOUND_CHOICES, value).map(Sound),
        "flash-taskbar" => toggle.map(FlashTaskbar),
        "quiet-hours" => choice(&QUIET_CHOICES, value).map(QuietHours),
        "text-size" => zoom::Preset::ALL
            .into_iter()
            .find(|preset| value == preset.percent().to_string())
            .map(TextSize),
        "mica" => toggle.map(Mica),
        "hide-on-lock" => toggle.map(HideOnLock),
        "shortcut" if value == "off" => Some(Shortcut(None)),
        "shortcut" => choice(&SHORTCUT_CHOICES, value).map(|preset| Shortcut(Some(preset))),
        "hello" => hello::Mode::CHOICES
            .into_iter()
            .find(|(id, _, _)| *id == value)
            .map(|(_, _, mode)| Hello(mode)),
        "second-account" => toggle.map(SecondAccount),
        "start-at-login" => toggle.map(StartAtLogin),
        "automatic-updates" => toggle.map(AutomaticUpdates),
        _ => None,
    }
}

#[derive(Serialize)]
struct Preferences {
    previews: bool,
    sound: &'static str,
    flash_taskbar: bool,
    quiet_hours: Option<&'static str>,
    text_size: String,
    mica: bool,
    hide_on_lock: bool,
    shortcut: Option<&'static str>,
    hello: Option<&'static str>,
    second_account: bool,
    automatic_updates: bool,
}

impl Preferences {
    fn read(settings: &SettingsStore, hotkey: Option<HotkeyPreset>) -> Self {
        let sound = settings.notification_sound();
        let quiet = settings.quiet_preferences().quiet_hours;
        let hello = settings.hello_lock();
        Self {
            previews: settings.show_message_previews(),
            sound: SOUND_CHOICES
                .into_iter()
                .find(|(_, preset)| *preset == sound)
                .map_or("windows-default", |(key, _)| key),
            flash_taskbar: settings.flash_taskbar(),
            quiet_hours: QUIET_CHOICES
                .into_iter()
                .find(|(_, preset)| *preset == quiet)
                .map(|(key, _)| key),
            text_size: settings.text_size().percent().to_string(),
            mica: settings.mica_title_bar(),
            hide_on_lock: settings.hide_on_lock(),
            shortcut: SHORTCUT_CHOICES
                .into_iter()
                .find(|(_, preset)| Some(*preset) == hotkey)
                .map(|(key, _)| key),
            hello: hello::Mode::CHOICES
                .into_iter()
                .find(|(_, _, mode)| *mode == hello)
                .map(|(key, _, _)| key),
            second_account: settings.second_enabled(),
            automatic_updates: settings.update_preferences().0,
        }
    }
}

#[derive(Serialize)]
struct State {
    #[serde(flatten)]
    preferences: Preferences,
    unsaved: bool,
    read_only: bool,
    previews_available: bool,
    mica_available: bool,
    find_available: bool,
    hello_available: bool,
    hello_hint: &'static str,
    has_second_profile: bool,
    clear_main_cache: bool,
    clear_second_cache: bool,
    start_at_login: Option<bool>,
    muted: Vec<MutedConversation>,
    paused_until: Option<String>,
    quiet_range: Option<quiet::Hours>,
    unread: [u32; 2],
    update_status: String,
    update_action: &'static str,
}

fn state(app: &AppHandle, locale: Locale) -> Option<State> {
    let settings = app.try_state::<SettingsStore>()?;
    let status = hello::option(app);
    let now = quiet::unix_seconds(Timestamp::now());
    let muted = active_mutes(&settings, now, locale);
    let paused_until =
        quiet::active_pause(now, settings.quiet_preferences().paused_until).map(|until| {
            locale.format(
                "paused_until",
                &[(
                    "time",
                    &quiet::local_time(until)
                        .strftime(locale.text("pause_date_format"))
                        .to_string(),
                )],
            )
        });
    let (update_status, update_action) = about::update_status(
        locale,
        &app.package_info().version,
        settings.last_release_version().as_deref(),
    );
    Some(State {
        preferences: Preferences::read(&settings, shortcut::active(app)),
        unsaved: settings.unsaved(),
        read_only: settings.problem() == Some(LoadProblem::Unreadable),
        previews_available: !settings.hello_lock().enabled(),
        mica_available: window_frame::supports_mica(),
        find_available: crate::find::supported(app),
        hello_available: matches!(status, hello::Status::Ready),
        hello_hint: locale.text(match status {
            hello::Status::Unavailable => "hello_unavailable",
            hello::Status::Locked => "hello_unlock_to_change",
            _ => "hello_settings_hint",
        }),
        has_second_profile: settings.problem() != Some(LoadProblem::Unreadable)
            && accounts::has_second_profile(app),
        clear_main_cache: cfg!(windows) && Account::Main.window(app).is_some(),
        clear_second_cache: cfg!(windows) && Account::Second.window(app).is_some(),
        start_at_login: autostart::is_enabled(app).ok(),
        muted,
        paused_until,
        quiet_range: settings.quiet_preferences().quiet_hours,
        unread: tray::unread(app),
        update_status,
        update_action,
    })
}

#[derive(Serialize)]
struct MutedConversation {
    tag: String,
    title: String,
    ends: String,
}

fn active_mutes(settings: &SettingsStore, now: i64, locale: Locale) -> Vec<MutedConversation> {
    settings
        .muted_conversations(now)
        .into_iter()
        .filter_map(|(tag, entry)| {
            let ends = match entry.end() {
                End::At(end) => {
                    let end = quiet::local_time(Timestamp::from_second(end).ok()?);
                    locale.format(
                        "muted_until",
                        &[(
                            "time",
                            &end.strftime(locale.text("pause_date_format")).to_string(),
                        )],
                    )
                }
                End::Always => locale.text("mute_always").into(),
            };
            let title = match entry {
                MuteEntry::Conversation { account, title, .. } => {
                    let title = crate::bridge::clean_text(&title, 64, false);
                    format!("{title}{}", account.suffix())
                }
                MuteEntry::Legacy(_) => locale.text("muted_previous").into(),
            };
            Some(MutedConversation { tag, title, ends })
        })
        .collect()
}

#[derive(Serialize)]
struct Choices {
    sound: Vec<(&'static str, &'static str)>,
    quiet_hours: Vec<(&'static str, String)>,
    text_size: Vec<(String, String)>,
    shortcut: Vec<(&'static str, String)>,
    hello: Vec<(&'static str, &'static str)>,
}

fn choices(locale: Locale) -> Choices {
    Choices {
        sound: SOUND_CHOICES
            .into_iter()
            .map(|(key, preset)| (key, locale.text(preset.label())))
            .collect(),
        quiet_hours: QUIET_CHOICES
            .into_iter()
            .map(|(key, range)| {
                let caption = range.map_or_else(
                    || locale.text("off").to_owned(),
                    |(start, end)| format!("{start:02}:00–{end:02}:00"),
                );
                (key, caption)
            })
            .collect(),
        text_size: zoom::Preset::ALL
            .into_iter()
            .map(|preset| {
                (
                    preset.percent().to_string(),
                    format!("{}%", preset.percent()),
                )
            })
            .collect(),
        shortcut: std::iter::once(("off", locale.text("off").to_owned()))
            .chain(
                SHORTCUT_CHOICES
                    .into_iter()
                    .map(|(key, preset)| (key, preset.display(locale))),
            )
            .collect(),
        hello: hello::Mode::CHOICES
            .into_iter()
            .map(|(key, label, _)| (key, locale.text(label)))
            .collect(),
    }
}

const LABELS: &[&str] = &[
    "settings_unsaved",
    "settings_unreadable",
    "retry_save",
    "settings_title",
    "tab_overview",
    "tab_about",
    "settings_notifications",
    "settings_window",
    "settings_privacy",
    "settings_accounts",
    "open",
    "unread_none",
    "unread_one",
    "unread_messages",
    "count_unread",
    "count_unread_main",
    "count_unread_second",
    "count_muted",
    "quiet_today",
    "quiet_now",
    "quiet_from",
    "quiet_until",
    "quiet_off",
    "pause_hour",
    "pause_hint",
    "resume_notifications",
    "show_all",
    "previews",
    "previews_locked",
    "notification_sound",
    "flash_taskbar",
    "flash_taskbar_hint",
    "quiet_hours",
    "unmute_all",
    "unmute",
    "unmute_sender",
    "muted_conversations",
    "muted_none",
    "text_size",
    "mica_title_bar",
    "hide_on_lock",
    "shortcut_menu",
    "find_conversation",
    "find_hint",
    "hello_title",
    "hello_previews",
    "second_account",
    "remove_second",
    "start_at_login",
    "automatic_updates",
    "portable_login_warning",
    "settings_troubleshooting",
    "clear_cache_reload",
    "clear_second_cache_reload",
    "about_details",
    "about_copy_details",
    "about_copied",
    "about_open_logs",
    "about_website",
    "release_notes",
    "about_changelog",
    "about_privacy",
    "about_report_problem",
    "about_license",
    "about_disclaimer",
];

pub fn refresh(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW)
        && let Some(state) = state(app, Locale::current())
        && let Ok(json) = serde_json::to_string(&state)
        && window
            .eval(format!("window.textPierSettingsRender?.({json})"))
            .is_err()
    {
        log::warn!("Could not update Settings.");
    }
}

fn dispatch(app: &AppHandle, url: &Url) {
    if url.scheme() == "https" {
        open_in_browser(app, url);
    } else if let Some(action) = parse_action(url) {
        let handle = app.clone();
        if app
            .run_on_main_thread(move || {
                if hello::settings_access_allowed(&handle)
                    && handle.get_webview_window(WINDOW).is_some()
                {
                    let details_only =
                        matches!(action, Action::RefreshDetails | Action::CopyDetails);
                    apply(&handle, action);
                    if !details_only {
                        refresh(&handle);
                    }
                }
            })
            .is_err()
        {
            log::warn!("Could not schedule the settings change.");
        }
    }
}

fn apply(app: &AppHandle, action: Action) {
    let Some(settings) = app.try_state::<SettingsStore>() else {
        return;
    };
    match action {
        Action::RetrySave => settings.retry_save(),
        Action::Previews(enabled) => {
            if !settings.hello_lock().enabled() {
                settings.set_message_previews(enabled);
            }
        }
        Action::Sound(sound) => settings.set_notification_sound(sound),
        Action::FlashTaskbar(enabled) => settings.set_flash_taskbar(enabled),
        Action::QuietHours(hours) => {
            settings.set_quiet_hours(hours);
            tray::refresh_tooltip(app);
            crate::thumbbar::refresh(app);
        }
        Action::TextSize(preset) => {
            if let Some(active) = accounts::active(app).window(app)
                && zoom::apply(&active, preset)
            {
                settings.set_text_size(preset);
                for other in Account::ALL
                    .into_iter()
                    .filter_map(|account| account.window(app))
                {
                    if other.label() != active.label() {
                        zoom::apply(&other, preset);
                    }
                }
            }
        }
        Action::Mica(enabled) => {
            if window_frame::supports_mica() {
                settings.set_mica_title_bar(enabled);
                for label in [Account::Main.label(), Account::Second.label(), WINDOW] {
                    if let Some(window) = app.get_webview_window(label) {
                        window_frame::apply(&window);
                    }
                }
            }
        }
        Action::HideOnLock(enabled) => settings.set_hide_on_lock(enabled),
        Action::Shortcut(preset) => shortcut::select(app, preset),
        Action::Hello(mode) => hello::select(app, mode),
        Action::SecondAccount(enabled) => accounts::set_second(app, enabled, true),
        Action::StartAtLogin(enabled) => set_start_at_login(app, enabled),
        Action::AutomaticUpdates(enabled) => settings.set_automatic_update_checks(enabled),
        Action::UnmuteAll => settings.unmute_all(),
        Action::Unmute(tag) => settings.unmute_sender(&tag),
        Action::RemoveSecond
            if settings.problem() != Some(LoadProblem::Unreadable)
                && accounts::has_second_profile(app) =>
        {
            accounts::remove_second(app)
        }
        Action::RemoveSecond => {}
        Action::CheckUpdate => update::check(app, update::CheckMode::Manual),
        Action::PauseHour => {
            if let Some(end) = quiet::pause_end(&quiet::local_now(), quiet::Pause::Hour) {
                settings.pause(quiet::Pause::Hour, end);
                tray::pause_changed(app);
            }
        }
        Action::Resume => {
            settings.resume();
            tray::pause_changed(app);
        }
        Action::OpenMessages => crate::focus_account(app, accounts::active(app)),
        Action::RefreshDetails => refresh_details(app, false),
        Action::CopyDetails => refresh_details(app, true),
        Action::OpenLogs => about::open_logs(app),
        #[cfg(windows)]
        Action::ClearCache(account) => crate::cache::confirm(app, account),
        #[cfg(not(windows))]
        Action::ClearCache(_) => {}
    }
}

fn refresh_details(app: &AppHandle, copy: bool) {
    let Some(window) = app.get_webview_window(WINDOW) else {
        return;
    };
    tauri::async_runtime::spawn_blocking(move || {
        let memory = crate::memory::private_working_set();
        let handle = window.app_handle().clone();
        let _ = handle.run_on_main_thread(move || {
            let app = window.app_handle();
            if !hello::settings_access_allowed(app) || !matches!(window.is_visible(), Ok(true)) {
                return;
            }
            let details = about::details(app, Locale::current(), memory);
            #[cfg(windows)]
            let copied = copy
                && matches!(window.is_focused(), Ok(true))
                && crate::code_clipboard::copy_details(&window, &about::plain_details(&details));
            #[cfg(not(windows))]
            let copied = {
                let _ = copy;
                false
            };
            if let Ok(json) = serde_json::to_string(&details) {
                let _ = window.eval(format!("window.textPierDetails?.({json}, {copied})"));
            }
        });
    });
}

fn set_start_at_login(app: &AppHandle, enabled: bool) {
    if !matches!(autostart::is_enabled(app), Ok(current) if current != enabled) {
        return;
    }
    if enabled && crate::storage::is_portable(app) {
        let Some(settings) = app.get_webview_window(WINDOW) else {
            return;
        };
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            static CONFIRMING: Mutex<()> = Mutex::new(());
            let Ok(_dialog) = CONFIRMING.try_lock() else {
                return;
            };
            let locale = Locale::current();
            let choice = rfd::MessageDialog::new()
                .set_parent(&settings)
                .set_title(locale.text("start_at_login"))
                .set_description(locale.text("portable_login_warning"))
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show();
            let handle = app.clone();
            let accepted = choice == rfd::MessageDialogResult::Ok;
            let _ = app.run_on_main_thread(move || {
                if accepted
                    && hello::settings_access_allowed(&handle)
                    && autostart::set_enabled(true).is_err()
                {
                    log::warn!("Could not change start at login.");
                }
                refresh(&handle);
            });
        });
    } else if autostart::set_enabled(enabled).is_err() {
        log::warn!("Could not change start at login.");
    }
}

#[cfg(windows)]
pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.hide();
        if window.close().is_err() {
            log::warn!("Could not close Settings.");
        }
    }
}

// The last tab asked for, so a second choice wins while the window is still opening.
static REQUESTED: Mutex<Page> = Mutex::new(Page::Overview);

fn requested_page() -> Page {
    REQUESTED.lock().map_or(Page::Overview, |page| *page)
}

pub fn open(app: &AppHandle, page: Page) {
    if let Ok(mut requested) = REQUESTED.lock() {
        *requested = page;
    }
    let app = app.clone();
    // WebView2 creation must run outside the tray's native event handler.
    tauri::async_runtime::spawn_blocking(move || {
        static OPENING: Mutex<()> = Mutex::new(());
        let Ok(_opening) = OPENING.try_lock() else {
            return;
        };
        let shown = if let Some(window) = app.get_webview_window(WINDOW) {
            show(window)
        } else {
            build(&app)
        };
        if shown.is_err() {
            log::warn!("Could not open Settings.");
        }
    });
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let locale = Locale::current();
    let version = app.package_info().version.to_string();
    let initial = serde_json::json!({
        "lang": locale.tag(),
        "strings": LABELS.iter().map(|&key| (key, locale.text(key))).collect::<std::collections::BTreeMap<_, _>>(),
        "choices": choices(locale),
        "state": state(app, locale),
        "live": true,
        "portable": crate::storage::is_portable(app),
        "page": requested_page().id(),
        "release_url": format!("{}/tag/v{version}", update::RELEASES),
        "version": version,
    });
    let script = format!(
        "Object.defineProperty(window, 'textPierSettings', {{ value: Object.freeze({initial}) }});"
    );
    let started = AtomicBool::new(false);
    let handle = app.clone();
    let popup_handle = app.clone();
    let address = Url::parse(PAGE).map_err(std::io::Error::other)?;
    let profile = crate::storage::local_window_profile(app, WINDOW)?;
    let window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::CustomProtocol(address))
        .title(locale.text("settings_title"))
        .data_directory(profile)
        .inner_size(900.0, 620.0)
        .min_inner_size(420.0, 400.0)
        .skip_taskbar(true)
        .visible(false)
        .theme(None)
        .initialization_script(script)
        .on_navigation(move |url| {
            if matches!(url.as_str(), PAGE | WINDOWS_PAGE) && !started.swap(true, Ordering::Relaxed)
            {
                return true;
            }
            dispatch(&handle, url);
            false
        })
        .on_new_window(move |url, _| {
            dispatch(&popup_handle, &url);
            NewWindowResponse::Deny
        })
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Finished {
                refresh(webview.app_handle());
            }
        })
        .build()?;
    #[cfg(windows)]
    crate::nav::block_unreadable(&window).inspect_err(|_| {
        let _ = window.destroy();
    })?;
    if local_window::center_on_main_monitor(app, &window).is_err() {
        let _ = window.center();
    }
    window_frame::apply_tinted(&window);
    #[cfg(windows)]
    local_window::close_with_escape(&window);
    let themed = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::ThemeChanged(_) => window_frame::apply_tinted(&themed),
        WindowEvent::Focused(true) => refresh(themed.app_handle()),
        WindowEvent::Destroyed => hello::settings_closed(themed.app_handle()),
        _ => {}
    });
    show(window)
}

fn show(window: WebviewWindow) -> tauri::Result<()> {
    window.clone().run_on_main_thread(move || {
        let app = window.app_handle();
        refresh(app);
        if !hello::settings_access_allowed(app) {
            let _ = window.close();
            return;
        }
        // A new window reads its first tab from the initial data instead.
        let _ = window.eval(format!(
            "window.textPierSettingsOpen?.('{}')",
            requested_page().id()
        ));
        if window.show().and_then(|()| window.set_focus()).is_err() {
            log::warn!("Could not show Settings.");
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_fixed_settings_actions() -> Result<(), Box<dyn std::error::Error>> {
        use Action::*;
        for (path, expected) in [
            ("retry-save", RetrySave),
            ("set/previews/on", Previews(true)),
            ("set/previews/off", Previews(false)),
            ("set/flash-taskbar/on", FlashTaskbar(true)),
            (
                "set/sound/windows-default",
                Sound(crate::notify::Sound::WindowsDefault),
            ),
            ("set/quiet-hours/23-07", QuietHours(Some((23, 7)))),
            ("set/quiet-hours/off", QuietHours(None)),
            ("set/text-size/125", TextSize(zoom::Preset::Percent125)),
            ("set/mica/off", Mica(false)),
            ("set/hide-on-lock/on", HideOnLock(true)),
            (
                "set/shortcut/alt-shift-m",
                Shortcut(Some(HotkeyPreset::AltShiftM)),
            ),
            ("set/shortcut/off", Shortcut(None)),
            ("set/hello/hello-every-open", Hello(hello::Mode::EveryOpen)),
            ("set/second-account/on", SecondAccount(true)),
            ("set/start-at-login/off", StartAtLogin(false)),
            ("set/automatic-updates/on", AutomaticUpdates(true)),
            ("unmute-all", UnmuteAll),
            ("unmute/0123456789ABCDEF", Unmute("0123456789abcdef".into())),
            ("remove-second", RemoveSecond),
            ("check-now", CheckUpdate),
            ("pause-hour", PauseHour),
            ("resume", Resume),
            ("open-messages", OpenMessages),
            ("refresh-details", RefreshDetails),
            ("copy-details", CopyDetails),
            ("open-logs", OpenLogs),
            ("clear-cache/main", ClearCache(Account::Main)),
            ("clear-cache/second", ClearCache(Account::Second)),
        ] {
            let url = Url::parse(&format!("textpier-settings://{path}"))?;
            assert_eq!(parse_action(&url), Some(expected), "{path}");
        }
        for input in [
            "textpier-settings://retry-save?path=settings",
            "https://textpier-settings.localhost/set/previews/on",
            "textpier-settings://open/previews/on",
            "textpier-settings://set/previews",
            "textpier-settings://set/unknown/on",
            "textpier-settings://set/previews/true",
            "textpier-settings://set/previews/ON",
            "textpier-settings://set/previews/%6fn",
            "textpier-settings://set/previews/on/extra",
            "textpier-settings://set/previews/on?",
            "textpier-settings://set/previews/on#",
            "textpier-settings://set:123/previews/on",
            "textpier-settings://user@set/previews/on",
            "textpier-settings://set/quiet-hours/04-05",
            "textpier-settings://set/text-size/0125",
            "textpier-settings://set/shortcut/any",
            "textpier-settings://unmute/0123456789abcde",
            "textpier-settings://unmute/0123456789abcdeg",
            "textpier-settings://unmute/0123456789abcdef?",
            "textpier-settings://unmute/0123456789abcdef#part",
            "textpier-settings://unmute/0123456789abcdef/extra",
            "textpier-settings://unmute/a%620123456789abcd",
            "textpier-settings://remove-second/",
            "textpier-settings://check-now?url=https://example.com",
            "textpier-settings://pause-hour/",
            "textpier-settings://resume?",
            "textpier-settings://open-messages#second",
            "textpier-settings://refresh-details?copy=true",
            "textpier-settings://copy-details?text=value",
            "textpier-settings://copy-details/",
            "textpier-settings://open-logs?path=other",
            "textpier-settings://open-logs#other",
            "textpier-settings://open-logs.example",
            "textpier-settings://user@open-logs",
            "textpier-settings://clear-cache/main?",
            "textpier-settings://clear-cache/second/trail",
            "textpier-settings://clear-cache/main#fragment",
            "textpier-settings://clear-cache/other",
            "textpier-settings://clear-cache/%6dain",
            PAGE,
            WINDOWS_PAGE,
        ] {
            assert_eq!(parse_action(&Url::parse(input)?), None, "{input}");
        }
        Ok(())
    }

    #[test]
    fn each_option_matches_a_known_action() -> Result<(), Box<dyn std::error::Error>> {
        let options = serde_json::to_value(choices(Locale::English))?;
        let Some(options) = options.as_object() else {
            return Err(std::io::Error::other("Expected an object of settings choices.").into());
        };
        for (key, values) in options {
            for option in values.as_array().into_iter().flatten() {
                let value = option[0].as_str().unwrap_or_default();
                let url = Url::parse(&format!(
                    "textpier-settings://set/{}/{value}",
                    key.replace('_', "-")
                ))?;
                assert!(parse_action(&url).is_some(), "{url}");
            }
        }
        Ok(())
    }

    #[test]
    fn reads_every_saved_settings_control_and_applies_hello_preview_policy()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::open(dir.path().into());
        store.set_message_previews(false);
        store.set_notification_sound(Sound::Message);
        store.set_flash_taskbar(true);
        store.set_quiet_hours(Some((21, 8)));
        store.set_text_size(zoom::Preset::Percent125);
        store.set_mica_title_bar(false);
        store.set_hide_on_lock(false);
        store.set_hotkey(Some(HotkeyPreset::CtrlShiftSpace));
        store.set_hello_lock(hello::Mode::AwayFive);
        store.set_second_enabled(true);
        store.set_automatic_update_checks(false);

        let reopened = SettingsStore::open(dir.path().into());
        assert_eq!(
            serde_json::to_value(Preferences::read(&reopened, reopened.hotkey()))?,
            serde_json::json!({
                "previews": false,
                "sound": "message",
                "flash_taskbar": true,
                "quiet_hours": "21-08",
                "text_size": "125",
                "mica": false,
                "hide_on_lock": false,
                "shortcut": "ctrl-shift-space",
                "hello": "hello-away-five",
                "second_account": true,
                "automatic_updates": false,
            })
        );
        reopened.set_message_previews(true);
        assert!(!Preferences::read(&reopened, None).previews);
        reopened.set_hello_lock(hello::Mode::Off);
        assert!(Preferences::read(&reopened, None).previews);
        Ok(())
    }

    #[test]
    fn settings_assets_are_get_only_and_exclusive_to_settings() {
        for path in [
            "/",
            "/index.html",
            "/settings.css",
            "/settings.js",
            "/icon.png",
        ] {
            assert!(asset(WINDOW, &Method::GET, path).is_some());
            assert!(asset(WINDOW, &Method::POST, path).is_none());
            assert!(asset(crate::MAIN_WINDOW, &Method::GET, path).is_none());
            assert!(asset(Account::Second.label(), &Method::GET, path).is_none());
        }
        assert!(asset(WINDOW, &Method::GET, "/unknown").is_none());
    }
}
