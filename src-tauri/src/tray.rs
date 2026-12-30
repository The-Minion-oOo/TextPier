use std::sync::Mutex;

use jiff::{Timestamp, ZonedDateTime};
use tauri::{
    AppHandle, Manager, WebviewWindow, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{
    MAIN_WINDOW,
    accounts::{self, Account},
    find, focus_account, focus_existing_window, hello,
    locale::{APP_NAME, Locale},
    notify, placement,
    quiet::{self, Pause, QuietUntil},
    settings::{QuietPreferences, SettingsStore},
    settings_window::Page,
    shortcut::{self, HotkeyPreset},
    tray_theme::{self, TrayTheme},
    update, zoom,
};

const TRAY_ID: &str = "textpier";
const OPEN: &str = "open";
const RELOAD: &str = "reload";
const FIND: &str = "find-conversation";
const COMPACT: &str = "compact-window";
const KEEP_ON_TOP: &str = "keep-on-top";
const SECOND_ACCOUNT: &str = "second-account";
const CHECK_UPDATES: &str = "check-updates";
const ABOUT: &str = "about";
const QUIT: &str = "quit";
const PAUSE_HOUR: &str = "pause-hour";
const PAUSE_TOMORROW: &str = "pause-tomorrow";
const SETTINGS: &str = "settings";
const LOCK_NOW: &str = "lock-now";

struct MenuChecks {
    second_account: CheckMenuItem<tauri::Wry>,
    window: WindowMenu,
    quiet: QuietMenu,
}

#[derive(Clone)]
struct WindowMenu {
    compact: CheckMenuItem<tauri::Wry>,
    keep_on_top: CheckMenuItem<tauri::Wry>,
}

impl WindowMenu {
    fn select(&self, app: &AppHandle, id: &str) {
        if let Some(window) = accounts::active(app).window(app) {
            let result = if id == COMPACT {
                placement::toggle_compact(&window).map(|_| ())
            } else {
                placement::toggle_on_top(&window)
            };
            if result.is_err() {
                log::warn!("Could not change the window mode.");
            }
        }
        self.refresh(app);
    }

    fn refresh(&self, app: &AppHandle) {
        let preferences = app
            .try_state::<SettingsStore>()
            .map(|settings| settings.window_preferences(accounts::active(app)))
            .unwrap_or_default();
        if self
            .compact
            .set_checked(preferences.compact)
            .and_then(|()| self.keep_on_top.set_checked(preferences.is_on_top()))
            .and_then(|()| self.keep_on_top.set_enabled(!preferences.compact))
            .is_err()
        {
            log::warn!("Could not update the window mode menu.");
        }
    }
}

#[derive(Clone)]
struct QuietMenu {
    hour: CheckMenuItem<tauri::Wry>,
    tomorrow: CheckMenuItem<tauri::Wry>,
}

#[derive(Default)]
pub struct TrayUnread(Mutex<UnreadCounts>);

#[derive(Clone, Copy, Default)]
struct UnreadCounts([u32; 2]);

impl UnreadCounts {
    fn total(self) -> u32 {
        self.0.iter().sum()
    }

    fn update(&mut self, account: Account, count: u32) -> (u32, u32) {
        let before = self.total();
        self.0[account.index()] = count;
        (before, self.total())
    }
}

impl QuietMenu {
    fn build(app: &AppHandle) -> tauri::Result<(Submenu<tauri::Wry>, Self)> {
        let locale = Locale::current();
        let menu = Submenu::new(app, locale.text("pause_notifications"), true)?;
        let hour = CheckMenuItem::with_id(
            app,
            PAUSE_HOUR,
            locale.text("pause_hour"),
            true,
            false,
            None::<&str>,
        )?;
        let tomorrow = CheckMenuItem::with_id(
            app,
            PAUSE_TOMORROW,
            locale.text("pause_tomorrow"),
            true,
            false,
            None::<&str>,
        )?;
        menu.append_items(&[&hour, &tomorrow])?;
        let checks = Self { hour, tomorrow };
        checks.refresh(app);
        Ok((menu, checks))
    }

    fn refresh(&self, app: &AppHandle) {
        let preferences = quiet_preferences(app);
        let pause = quiet::active_pause(
            quiet::unix_seconds(Timestamp::now()),
            preferences.paused_until,
        )
        .and(preferences.pause_kind);
        for (item, selected) in [
            (&self.hour, pause == Some(Pause::Hour)),
            (&self.tomorrow, pause == Some(Pause::Tomorrow)),
        ] {
            if item.set_checked(selected).is_err() {
                log::warn!("Could not update the quiet hours menu.");
            }
        }
    }

    fn select(&self, app: &AppHandle, id: &str) {
        let Some(settings) = app.try_state::<SettingsStore>() else {
            return;
        };
        let pause = match id {
            PAUSE_HOUR => Pause::Hour,
            PAUSE_TOMORROW => Pause::Tomorrow,
            _ => return,
        };
        let now = quiet::local_now();
        if let Some(end) = quiet::pause_end(&now, pause) {
            settings.toggle_pause(quiet::unix_seconds(now.timestamp()), pause, end);
        }
        self.refresh(app);
        pause_changed(app);
    }
}

// Offer the command only while the Windows Hello lock is on.
fn refresh_lock(app: &AppHandle, menu: &Menu<tauri::Wry>, lock: &MenuItem<tauri::Wry>) {
    let enabled = app
        .try_state::<SettingsStore>()
        .is_some_and(|settings| settings.hello_lock().enabled());
    let shown = menu.get(LOCK_NOW).is_some();
    let result = match (enabled, shown) {
        (true, false) => menu.items().and_then(|items| {
            let after = items.iter().position(|item| item.id() == SECOND_ACCOUNT);
            menu.insert(lock, after.map_or(items.len(), |index| index + 1))
        }),
        (false, true) => menu.remove(lock),
        _ => Ok(()),
    };
    if result.is_err() {
        log::warn!("Could not update the lock command.");
    }
}

pub fn install(window: &WebviewWindow) -> tauri::Result<()> {
    let app = window.app_handle();
    let theme = TrayTheme::current();
    tray_theme::install(window, TRAY_ID, theme);
    let icon = theme.icon(false)?;
    let (menu, checks) = build_menu(app)?;
    let quiet_check = checks.quiet.clone();
    let window_check = checks.window.clone();
    let second_check = checks.second_account.clone();
    let lock = MenuItem::with_id(
        app,
        LOCK_NOW,
        Locale::current().text("lock_now"),
        true,
        None::<&str>,
    )?;
    let lock_menu = menu.clone();

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(tooltip(
            Locale::current(),
            UnreadCounts::default(),
            accounts::second_enabled(app),
            &quiet::local_now(),
            quiet_preferences(app),
            shortcut::active(app),
        ))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .show_menu_on_right_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            OPEN => focus_account(app, accounts::active(app)),
            RELOAD => {
                if let Some(window) = accounts::active(app).window(app) {
                    zoom::apply_saved(&window);
                    if window.reload().is_err() {
                        log::warn!("Could not reload the main window.");
                    }
                }
            }
            FIND => {
                if let Some(window) = accounts::active(app).window(app) {
                    hello::check_find(&window);
                }
            }
            COMPACT | KEEP_ON_TOP => checks.window.select(app, event.id().as_ref()),
            SECOND_ACCOUNT => crate::hello::toggle_second_account(app),
            LOCK_NOW => hello::lock_now(app),
            SETTINGS => hello::open_settings(app, Page::Overview),
            CHECK_UPDATES => update::check(app, update::CheckMode::Manual),
            ABOUT => hello::open_settings(app, Page::About),
            QUIT => app.exit(0),
            id => checks.quiet.select(app, id),
        })
        .on_tray_icon_event(move |tray, event| {
            let app = tray.app_handle();
            match event {
                TrayIconEvent::Enter { .. } => refresh_tooltip(app),
                TrayIconEvent::Click {
                    button,
                    button_state: MouseButtonState::Up,
                    ..
                } => match button {
                    MouseButton::Left => {
                        tray_theme::refresh(app, TRAY_ID);
                        toggle_main_window(app);
                    }
                    MouseButton::Right => {
                        tray_theme::refresh(app, TRAY_ID);
                        window_check.refresh(app);
                        refresh_lock(app, &lock_menu, &lock);
                        quiet_check.refresh(app);
                        refresh_tooltip(app);
                        let _ = second_check.set_checked(accounts::second_enabled(app));
                        if tray.show_menu().is_err() {
                            log::warn!("Could not open the tray menu.");
                        }
                    }
                    _ => {}
                },
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => tray_theme::refresh(app, TRAY_ID),
                _ => {}
            }
        })
        .build(app)?;
    Ok(())
}

pub fn refresh_theme(app: &AppHandle) {
    let _ = tray_theme::queue_refresh(app, TRAY_ID);
}

fn build_menu(app: &AppHandle) -> tauri::Result<(Menu<tauri::Wry>, MenuChecks)> {
    let locale = Locale::current();
    let open = MenuItem::with_id(app, OPEN, locale.text("open"), true, None::<&str>)?;
    let reload = MenuItem::with_id(app, RELOAD, locale.text("reload"), true, None::<&str>)?;
    let settings = app.try_state::<SettingsStore>();
    let preferences = settings
        .as_ref()
        .map(|settings| settings.window_preferences(Account::Main))
        .unwrap_or_default();
    let compact = CheckMenuItem::with_id(
        app,
        COMPACT,
        locale.text("compact"),
        true,
        preferences.compact,
        None::<&str>,
    )?;
    let keep_on_top = CheckMenuItem::with_id(
        app,
        KEEP_ON_TOP,
        locale.text("keep_on_top"),
        !preferences.compact,
        preferences.is_on_top(),
        None::<&str>,
    )?;
    let second_account = CheckMenuItem::with_id(
        app,
        SECOND_ACCOUNT,
        locale.text("second_account"),
        true,
        accounts::second_enabled(app),
        None::<&str>,
    )?;
    let settings_item = MenuItem::with_id(
        app,
        SETTINGS,
        locale.text("settings_menu"),
        true,
        None::<&str>,
    )?;
    let about = MenuItem::with_id(app, ABOUT, locale.text("about"), true, None::<&str>)?;
    let check_updates = MenuItem::with_id(
        app,
        CHECK_UPDATES,
        locale.text("check_updates"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, QUIT, locale.text("quit"), true, None::<&str>)?;
    let (pause_notifications, quiet) = QuietMenu::build(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &reload,
            &compact,
            &keep_on_top,
            &pause_notifications,
            &second_account,
            &PredefinedMenuItem::separator(app)?,
            &settings_item,
            &check_updates,
            &about,
            &quit,
        ],
    )?;

    if find::supported(app) {
        let find = MenuItem::with_id(
            app,
            FIND,
            locale.text("find_conversation"),
            true,
            None::<&str>,
        )?;
        menu.insert(&find, 2)?;
    }

    Ok((
        menu,
        MenuChecks {
            second_account,
            window: WindowMenu {
                compact,
                keep_on_top,
            },
            quiet,
        },
    ))
}

pub fn handle_close(window: &WebviewWindow) {
    let app = window.app_handle().clone();
    let Some(account) = Account::from_label(window.label()) else {
        return;
    };
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event
            && app.tray_by_id(TRAY_ID).is_some()
            && let Some(window) = account.window(&app)
            && hide_window(&window)
        {
            api.prevent_close();
        }
    });
}

pub fn watch_window(window: &WebviewWindow) {
    tray_theme::watch_secondary(window, TRAY_ID);
}

pub fn is_visible_and_focused(window: &WebviewWindow) -> tauri::Result<bool> {
    Ok(window.is_visible()? && !window.is_minimized()? && window.is_focused()?)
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
    hello::observe_hidden(window);
    if app
        .try_state::<SettingsStore>()
        .is_some_and(|settings| settings.take_tray_hint())
    {
        notify::show(
            app,
            Account::Main,
            None,
            APP_NAME,
            Locale::current().text("tray_hint"),
            Default::default(),
            false,
        );
    }
    true
}

pub fn set_unread(app: &AppHandle, account: Account, count: u32) {
    let Some(state) = app.try_state::<TrayUnread>() else {
        return;
    };
    let Some((before, after)) = state
        .0
        .lock()
        .ok()
        .map(|mut counts| counts.update(account, count))
    else {
        return;
    };
    if (before == 0) != (after == 0) {
        refresh_theme(app);
    }
    #[cfg(windows)]
    if before > 0 && after == 0 {
        notify::clear_history(app);
    }
    crate::bridge::refresh_badges(app);
    refresh_tooltip(app);
    if before != after {
        crate::settings_window::refresh(app);
    }
}

/// Unread counts for the main and second account.
pub fn unread(app: &AppHandle) -> [u32; 2] {
    app.try_state::<TrayUnread>()
        .and_then(|state| state.0.lock().ok().map(|counts| counts.0))
        .unwrap_or_default()
}

pub fn total_unread(app: &AppHandle) -> u32 {
    app.try_state::<TrayUnread>()
        .and_then(|state| state.0.lock().ok().map(|counts| counts.total()))
        .unwrap_or_default()
}

pub fn has_unread(app: &AppHandle) -> bool {
    total_unread(app) > 0
}

fn quiet_preferences(app: &AppHandle) -> QuietPreferences {
    app.try_state::<SettingsStore>()
        .map(|settings| settings.quiet_preferences())
        .unwrap_or_default()
}

pub fn pause_changed(app: &AppHandle) {
    refresh_tooltip(app);
    crate::settings_window::refresh(app);
    crate::thumbbar::refresh(app);
}

pub fn refresh_tooltip(app: &AppHandle) {
    if let (Some(tray), Some(unread)) = (app.tray_by_id(TRAY_ID), app.try_state::<TrayUnread>()) {
        let Some(counts) = unread.0.lock().ok().map(|counts| *counts) else {
            return;
        };
        let tooltip = tooltip(
            Locale::current(),
            counts,
            accounts::second_enabled(app),
            &quiet::local_now(),
            quiet_preferences(app),
            shortcut::active(app),
        );
        if tray.set_tooltip(Some(tooltip)).is_err() {
            log::warn!("Could not update the tray tooltip.");
        }
    }
}

fn tooltip(
    locale: Locale,
    counts: UnreadCounts,
    two_accounts: bool,
    now: &ZonedDateTime,
    preferences: QuietPreferences,
    hotkey: Option<HotkeyPreset>,
) -> String {
    let count = counts.total();
    let mut text = if two_accounts {
        locale.format(
            "tray_two_counts",
            &[
                ("count", &count.to_string()),
                ("main", &counts.0[0].to_string()),
                ("second", &counts.0[1].to_string()),
            ],
        )
    } else if count == 0 {
        APP_NAME.into()
    } else {
        locale.format("tray_unread", &[("count", &count.to_string())])
    };
    match quiet::quiet_until(now, preferences.quiet_hours, preferences.paused_until) {
        Some(QuietUntil::Scheduled(hour)) => {
            text.push_str(" · ");
            text.push_str(&locale.format("quiet_until", &[("time", &format!("{hour:02}:00"))]));
        }
        Some(QuietUntil::Paused(end)) => {
            let end = end.to_zoned_datetime(now.time_zone().clone());
            let format = if end.date() == now.date() {
                "%H:%M"
            } else {
                locale.text("pause_date_format")
            };
            text.push_str(" · ");
            text.push_str(&locale.format(
                "paused_until",
                &[("time", &end.strftime(format).to_string())],
            ));
        }
        None => {}
    }
    text.push_str(" · ");
    match hotkey {
        Some(preset) => text.push_str(&preset.display(locale)),
        None => text.push_str(locale.text("shortcut_off")),
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combines_two_unread_counts_and_keeps_each_account_in_the_tooltip() -> Result<(), jiff::Error>
    {
        let mut counts = UnreadCounts::default();
        assert_eq!(counts.update(Account::Main, 2), (0, 2));
        assert_eq!(counts.update(Account::Second, 4), (2, 6));
        let now = "2026-01-02T12:00:00+00:00[UTC]".parse::<ZonedDateTime>()?;
        assert_eq!(
            tooltip(
                Locale::English,
                counts,
                true,
                &now,
                QuietPreferences::default(),
                None
            ),
            "TextPier: 6 unread · 1: 2 · 2: 4 · Shortcut off",
        );
        assert_eq!(counts.update(Account::Main, 0), (6, 4));
        assert_eq!(counts.update(Account::Second, 0), (4, 0));
        Ok(())
    }

    #[test]
    fn tooltip_keeps_the_unread_count_during_quiet_time() -> Result<(), jiff::Error> {
        let now = "2026-01-02T01:00:00+00:00[UTC]".parse::<ZonedDateTime>()?;
        let preferences = QuietPreferences {
            quiet_hours: Some((22, 7)),
            ..QuietPreferences::default()
        };
        assert_eq!(
            tooltip(
                Locale::English,
                UnreadCounts([3, 0]),
                false,
                &now,
                preferences,
                Some(HotkeyPreset::CtrlAltM)
            ),
            "TextPier: 3 unread · Quiet hours until 07:00 · Ctrl+Alt+M"
        );
        let paused = QuietPreferences {
            paused_until: Some(now.timestamp().as_second() + 3_600),
            ..preferences
        };
        assert_eq!(
            tooltip(
                Locale::English,
                UnreadCounts([3, 0]),
                false,
                &now,
                paused,
                None
            ),
            "TextPier: 3 unread · Paused until 02:00 · Shortcut off"
        );
        let tomorrow = QuietPreferences {
            paused_until: Some(now.timestamp().as_second() + 25 * 3_600),
            ..preferences
        };
        assert_eq!(
            tooltip(
                Locale::English,
                UnreadCounts([3, 0]),
                false,
                &now,
                tomorrow,
                None
            ),
            "TextPier: 3 unread · Paused until Jan 03 02:00 · Shortcut off"
        );
        Ok(())
    }
}
