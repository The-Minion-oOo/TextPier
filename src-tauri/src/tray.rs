use std::sync::Mutex;

use chrono::{DateTime, Local, TimeZone};
use tauri::{
    AppHandle, Manager, WebviewWindow, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{
    MAIN_WINDOW, about,
    accounts::{self, Account},
    autostart, focus_account, focus_existing_window, hello,
    locale::{APP_NAME, Locale},
    notify, placement,
    quiet::{self, Pause, QuietUntil},
    settings::{QuietPreferences, SettingsStore},
    shortcut::{self, HotkeyPreset},
    tray_theme::{self, TrayTheme},
    update, window_frame, zoom,
};

const TRAY_ID: &str = "textpier";
const OPEN: &str = "open";
const RELOAD: &str = "reload";
const PREVIEWS: &str = "message-previews";
const COMPACT: &str = "compact-window";
const KEEP_ON_TOP: &str = "keep-on-top";
const MICA: &str = "mica-title-bar";
const HIDE_ON_LOCK: &str = "hide-on-lock";
const SECOND_ACCOUNT: &str = "second-account";
const REMOVE_SECOND: &str = "remove-second";
const START_AT_LOGIN: &str = "start-at-login";
const CHECK_UPDATES: &str = "check-updates";
const AUTOMATIC_UPDATES: &str = "automatic-update-checks";
const ABOUT: &str = "about";
const QUIT: &str = "quit";
const PAUSE_HOUR: &str = "pause-hour";
const PAUSE_TOMORROW: &str = "pause-tomorrow";
const UNMUTE_ALL: &str = "unmute-all";
const QUIET_PRESETS: [(&str, Option<quiet::Hours>); 5] = [
    ("quiet-off", None),
    ("quiet-22-07", Some((22, 7))),
    ("quiet-23-07", Some((23, 7))),
    ("quiet-21-08", Some((21, 8))),
    ("quiet-00-08", Some((0, 8))),
];

struct MenuChecks {
    previews: CheckMenuItem<tauri::Wry>,
    mica: Option<CheckMenuItem<tauri::Wry>>,
    hide_on_lock: CheckMenuItem<tauri::Wry>,
    second_account: CheckMenuItem<tauri::Wry>,
    remove_second: MenuItem<tauri::Wry>,
    hello: HelloMenu,
    window: WindowMenu,
    hotkey: ShortcutMenu,
    start_at_login: CheckMenuItem<tauri::Wry>,
    automatic_updates: CheckMenuItem<tauri::Wry>,
    quiet: QuietMenu,
    muted: MutedMenu,
    zoom: ZoomMenu,
    sound: SoundMenu,
}

#[derive(Clone)]
struct HelloMenu {
    menu: Submenu<tauri::Wry>,
    choices: Vec<(CheckMenuItem<tauri::Wry>, hello::Mode)>,
    hint: MenuItem<tauri::Wry>,
}

impl HelloMenu {
    fn build(app: &AppHandle) -> tauri::Result<(Submenu<tauri::Wry>, Self)> {
        let locale = Locale::current();
        let menu = Submenu::new(app, locale.text("hello_title"), true)?;
        let mut choices = Vec::new();
        for (id, label, mode) in hello::Mode::CHOICES {
            let item =
                CheckMenuItem::with_id(app, id, locale.text(label), false, false, None::<&str>)?;
            menu.append(&item)?;
            choices.push((item, mode));
        }
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&MenuItem::new(
            app,
            locale.text("hello_previews"),
            false,
            None::<&str>,
        )?)?;
        let hint = MenuItem::new(
            app,
            locale.text("hello_unlock_to_change"),
            false,
            None::<&str>,
        )?;
        menu.append(&hint)?;
        Ok((
            menu.clone(),
            Self {
                menu,
                choices,
                hint,
            },
        ))
    }

    fn refresh(&self, app: &AppHandle, previews: &CheckMenuItem<tauri::Wry>) {
        let Some(settings) = app.try_state::<SettingsStore>() else {
            return;
        };
        let locale = Locale::current();
        let mode = settings.hello_lock();
        let status = hello::option(app);
        let (enabled, label) = match status {
            hello::Status::Checking => (false, "hello_title"),
            hello::Status::Unavailable => (false, "hello_unavailable"),
            _ => (true, "hello_title"),
        };
        let result = (|| {
            self.menu.set_text(locale.text(label))?;
            self.menu.set_enabled(enabled)?;
            self.hint
                .set_text(locale.text(if matches!(status, hello::Status::Locked) {
                    "hello_unlock_to_change"
                } else {
                    "hello_settings_hint"
                }))?;
            for (item, choice) in &self.choices {
                item.set_enabled(matches!(status, hello::Status::Ready))?;
                item.set_checked(*choice == mode)?;
            }
            previews.set_enabled(!mode.enabled())?;
            previews.set_checked(settings.show_message_previews())
        })();
        if result.is_err() {
            log::warn!("Could not refresh the Windows Hello menu.");
        }
    }

    fn select(&self, app: &AppHandle, id: &str) {
        if let Some((_, _, mode)) = hello::Mode::CHOICES
            .into_iter()
            .find(|(choice, _, _)| *choice == id)
        {
            hello::select(app, mode);
        }
    }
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
                placement::toggle_compact(&window)
            } else {
                placement::toggle_on_top(&window)
            };
            if let Err(error) = result {
                log::warn!("Could not change the window mode: {error}");
            }
        }
        self.refresh(app);
    }

    fn refresh(&self, app: &AppHandle) {
        let preferences = app
            .try_state::<SettingsStore>()
            .map(|settings| settings.window_preferences(accounts::active(app)))
            .unwrap_or_default();
        if let Err(error) = self
            .compact
            .set_checked(preferences.compact)
            .and_then(|()| self.keep_on_top.set_checked(preferences.is_on_top()))
            .and_then(|()| self.keep_on_top.set_enabled(!preferences.compact))
        {
            log::warn!("Could not update the window mode menu: {error}");
        }
    }
}

#[derive(Clone)]
struct QuietMenu {
    presets: Vec<CheckMenuItem<tauri::Wry>>,
    hour: CheckMenuItem<tauri::Wry>,
    tomorrow: CheckMenuItem<tauri::Wry>,
}

#[derive(Clone)]
struct MutedMenu {
    count: MenuItem<tauri::Wry>,
    unmute_all: MenuItem<tauri::Wry>,
}

#[derive(Clone)]
struct ZoomMenu {
    choices: Vec<(CheckMenuItem<tauri::Wry>, zoom::Preset)>,
}

struct SoundMenu {
    choices: Vec<(CheckMenuItem<tauri::Wry>, notify::Sound)>,
}

struct ShortcutMenu {
    choices: Vec<(CheckMenuItem<tauri::Wry>, Option<HotkeyPreset>)>,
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

impl ShortcutMenu {
    fn build(app: &AppHandle) -> tauri::Result<(Submenu<tauri::Wry>, Self)> {
        let locale = Locale::current();
        let menu = Submenu::new(app, locale.text("shortcut_menu"), true)?;
        let current = shortcut::active(app);
        let mut choices = Vec::new();
        for preset in HotkeyPreset::ALL.into_iter().map(Some).chain([None]) {
            let id = preset.map_or("off", HotkeyPreset::label);
            let label = preset.map_or_else(
                || locale.text("off").into(),
                |preset| preset.display(locale),
            );
            let item = CheckMenuItem::with_id(
                app,
                format!("shortcut-{id}"),
                label,
                true,
                preset == current,
                None::<&str>,
            )?;
            menu.append(&item)?;
            choices.push((item, preset));
        }
        Ok((menu, Self { choices }))
    }

    fn select(&self, app: &AppHandle, id: &str) {
        if let Some((_, preset)) = self
            .choices
            .iter()
            .find(|(item, _)| item.id().as_ref() == id)
        {
            shortcut::select(app, *preset);
            let current = shortcut::active(app);
            for (item, preset) in &self.choices {
                if item.set_checked(*preset == current).is_err() {
                    log::warn!("Could not update the shortcut menu.");
                }
            }
            refresh_tooltip(app);
        }
    }
}

impl QuietMenu {
    fn build(app: &AppHandle) -> tauri::Result<(Submenu<tauri::Wry>, Self)> {
        let locale = Locale::current();
        let menu = Submenu::new(app, locale.text("quiet_hours"), true)?;
        let mut presets = Vec::new();
        for (id, range) in QUIET_PRESETS {
            let label = range.map_or_else(
                || locale.text("off").into(),
                |(start, end)| format!("{start:02}:00–{end:02}:00"),
            );
            let item = CheckMenuItem::with_id(app, id, label, true, false, None::<&str>)?;
            menu.append(&item)?;
            presets.push(item);
        }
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
        menu.append_items(&[&PredefinedMenuItem::separator(app)?, &hour, &tomorrow])?;
        let checks = Self {
            presets,
            hour,
            tomorrow,
        };
        checks.refresh(app);
        Ok((menu, checks))
    }

    fn refresh(&self, app: &AppHandle) {
        let preferences = quiet_preferences(app);
        let pause = quiet::active_pause(Local::now().timestamp(), preferences.paused_until)
            .and(preferences.pause_kind);
        let choices = self
            .presets
            .iter()
            .zip(QUIET_PRESETS)
            .map(|(item, (_, range))| (item, preferences.quiet_hours == range));
        for (item, selected) in choices.chain([
            (&self.hour, pause == Some(Pause::Hour)),
            (&self.tomorrow, pause == Some(Pause::Tomorrow)),
        ]) {
            if item.set_checked(selected).is_err() {
                log::warn!("Could not update the quiet hours menu.");
            }
        }
    }

    fn select(&self, app: &AppHandle, id: &str) {
        let Some(settings) = app.try_state::<SettingsStore>() else {
            return;
        };
        if let Some((_, range)) = QUIET_PRESETS.iter().find(|preset| preset.0 == id) {
            settings.set_quiet_hours(*range);
        } else {
            let pause = match id {
                PAUSE_HOUR => Pause::Hour,
                PAUSE_TOMORROW => Pause::Tomorrow,
                _ => return,
            };
            let now = Local::now();
            if let Some(end) = quiet::pause_end(&now, pause) {
                settings.toggle_pause(now.timestamp(), pause, end);
            }
        }
        self.refresh(app);
        refresh_tooltip(app);
    }
}

impl MutedMenu {
    fn build(app: &AppHandle) -> tauri::Result<(Submenu<tauri::Wry>, Self)> {
        let locale = Locale::current();
        let menu = Submenu::new(app, locale.text("muted_conversations"), true)?;
        let count = MenuItem::new(app, "", false, None::<&str>)?;
        let unmute_all = MenuItem::with_id(
            app,
            UNMUTE_ALL,
            locale.text("unmute_all"),
            false,
            None::<&str>,
        )?;
        menu.append_items(&[&count, &unmute_all])?;
        let items = Self { count, unmute_all };
        items.refresh(app);
        Ok((menu, items))
    }

    fn refresh(&self, app: &AppHandle) {
        let count = app.try_state::<SettingsStore>().map_or(0, |settings| {
            settings.muted_sender_count(chrono::Utc::now().timestamp())
        });
        let label = Locale::current().format("muted_count", &[("count", &count.to_string())]);
        if self
            .count
            .set_text(label)
            .and_then(|()| self.unmute_all.set_enabled(count > 0))
            .is_err()
        {
            log::warn!("Could not update the muted conversations menu.");
        }
    }
}

impl ZoomMenu {
    fn build(app: &AppHandle) -> tauri::Result<(Submenu<tauri::Wry>, Self)> {
        let locale = Locale::current();
        let menu = Submenu::new(app, locale.text("text_size"), true)?;
        let saved = zoom::saved(app);
        let mut choices = Vec::new();
        for preset in zoom::Preset::ALL {
            let percent = preset.percent();
            let item = CheckMenuItem::with_id(
                app,
                format!("text-size-{percent}"),
                format!("{percent}%"),
                true,
                preset == saved,
                None::<&str>,
            )?;
            menu.append(&item)?;
            choices.push((item, preset));
        }
        Ok((menu, Self { choices }))
    }

    fn select(&self, app: &AppHandle, id: &str) {
        if let Some((_, preset)) = self
            .choices
            .iter()
            .find(|(item, _)| item.id().as_ref() == id)
            && let Some(window) = accounts::active(app).window(app)
            && zoom::apply(&window, *preset)
        {
            if let Some(settings) = app.try_state::<SettingsStore>() {
                settings.set_text_size(*preset);
            }
            for other in Account::ALL
                .into_iter()
                .filter_map(|account| account.window(app))
            {
                if other.label() != window.label() {
                    zoom::apply(&other, *preset);
                }
            }
            self.refresh(Some(*preset));
        }
    }

    fn refresh(&self, selected: Option<zoom::Preset>) {
        for (item, preset) in &self.choices {
            if item.set_checked(selected == Some(*preset)).is_err() {
                log::warn!("Could not update the text size menu.");
            }
        }
    }

    fn refresh_from_window(&self, app: &AppHandle) {
        #[cfg(windows)]
        if let Some(window) = accounts::active(app).window(app) {
            let menu = self.clone();
            if window
                .with_webview(move |view| {
                    let mut factor = 0.0;
                    // Tauri runs this callback on the thread that owns the controller.
                    if unsafe { view.controller().ZoomFactor(&mut factor) }.is_ok() {
                        menu.refresh(zoom::Preset::from_factor(factor));
                    }
                })
                .is_ok()
            {
                return;
            }
        }
        self.refresh(Some(zoom::saved(app)));
    }
}

impl SoundMenu {
    fn build(app: &AppHandle) -> tauri::Result<(Submenu<tauri::Wry>, Self)> {
        let locale = Locale::current();
        let menu = Submenu::new(app, locale.text("notification_sound"), true)?;
        let active = notify::sound(app);
        let mut choices = Vec::new();
        for sound in notify::Sound::ALL {
            let key = sound.label();
            let item = CheckMenuItem::with_id(
                app,
                format!("sound-{key}"),
                locale.text(key),
                true,
                sound == active,
                None::<&str>,
            )?;
            menu.append(&item)?;
            choices.push((item, sound));
        }
        Ok((menu, Self { choices }))
    }

    fn select(&self, app: &AppHandle, id: &str) {
        if let Some((_, active)) = self
            .choices
            .iter()
            .find(|(item, _)| item.id().as_ref() == id)
            && let Some(settings) = app.try_state::<SettingsStore>()
        {
            settings.set_notification_sound(*active);
            for (item, sound) in &self.choices {
                if item.set_checked(sound == active).is_err() {
                    log::warn!("Could not update the notification sound menu.");
                }
            }
        }
    }
}

pub fn install(window: &WebviewWindow) -> tauri::Result<()> {
    let app = window.app_handle();
    let theme = TrayTheme::current();
    tray_theme::install(window, TRAY_ID, theme);
    let icon = theme.icon(false)?;
    let (menu, checks) = build_menu(app)?;
    let login_check = checks.start_at_login.clone();
    let quiet_check = checks.quiet.clone();
    let window_check = checks.window.clone();
    let muted_check = checks.muted.clone();
    let zoom_check = checks.zoom.clone();
    let hello_check = checks.hello.clone();
    let preview_check = checks.previews.clone();
    let second_check = checks.second_account.clone();
    let remove_check = checks.remove_second.clone();

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(tooltip(
            Locale::current(),
            UnreadCounts::default(),
            accounts::second_enabled(app),
            &Local::now(),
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
            COMPACT | KEEP_ON_TOP => checks.window.select(app, event.id().as_ref()),
            MICA => {
                if let Some(item) = &checks.mica
                    && let Some(window) = app.get_webview_window(MAIN_WINDOW)
                    && let Some(settings) = app.try_state::<SettingsStore>()
                    && let Ok(enabled) = item.is_checked()
                {
                    settings.set_mica_title_bar(enabled);
                    window_frame::apply(&window);
                    if let Some(window) = app.get_webview_window(about::WINDOW) {
                        window_frame::apply(&window);
                    }
                    if let Some(window) = Account::Second.window(app) {
                        window_frame::apply(&window);
                    }
                }
            }
            PREVIEWS => {
                if let (Some(settings), Ok(enabled)) = (
                    app.try_state::<SettingsStore>(),
                    checks.previews.is_checked(),
                ) && !settings.hello_lock().enabled()
                {
                    settings.set_message_previews(enabled);
                }
            }
            HIDE_ON_LOCK => {
                if let (Some(settings), Ok(enabled)) = (
                    app.try_state::<SettingsStore>(),
                    checks.hide_on_lock.is_checked(),
                ) {
                    settings.set_hide_on_lock(enabled);
                }
            }
            SECOND_ACCOUNT => accounts::set_second(app, !accounts::second_enabled(app), true),
            REMOVE_SECOND => accounts::remove_second(app),
            UNMUTE_ALL => {
                if let Some(settings) = app.try_state::<SettingsStore>() {
                    settings.unmute_all();
                    checks.muted.refresh(app);
                }
            }
            START_AT_LOGIN => {
                toggle_start_at_login(app, &checks.start_at_login);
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
            ABOUT => about::open(app),
            QUIT => app.exit(0),
            id if id.starts_with("shortcut-") => checks.hotkey.select(app, id),
            id if id.starts_with("text-size-") => checks.zoom.select(app, id),
            id if id.starts_with("sound-") => checks.sound.select(app, id),
            id if id.starts_with("hello-") => {
                checks.hello.select(app, id);
                checks.hello.refresh(app, &checks.previews);
            }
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
                        refresh_start_at_login(app, &login_check);
                        window_check.refresh(app);
                        quiet_check.refresh(app);
                        muted_check.refresh(app);
                        refresh_tooltip(app);
                        zoom_check.refresh_from_window(app);
                        hello_check.refresh(app, &preview_check);
                        let _ = second_check.set_checked(accounts::second_enabled(app));
                        let _ = remove_check.set_enabled(accounts::has_second_profile(app));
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
    let enabled = settings
        .as_ref()
        .is_some_and(|settings| settings.show_message_previews());
    let hide_on_lock = CheckMenuItem::with_id(
        app,
        HIDE_ON_LOCK,
        locale.text("hide_on_lock"),
        true,
        settings
            .as_ref()
            .is_none_or(|settings| settings.hide_on_lock()),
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
    let remove_second = MenuItem::with_id(
        app,
        REMOVE_SECOND,
        locale.text("remove_second"),
        accounts::has_second_profile(app),
        None::<&str>,
    )?;
    let previews = CheckMenuItem::with_id(
        app,
        PREVIEWS,
        locale.text("previews"),
        true,
        enabled,
        None::<&str>,
    )?;
    let (shortcut_menu, hotkey) = ShortcutMenu::build(app)?;
    let start_at_login = CheckMenuItem::with_id(
        app,
        START_AT_LOGIN,
        locale.text("start_at_login"),
        true,
        false,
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
    let automatic_updates = CheckMenuItem::with_id(
        app,
        AUTOMATIC_UPDATES,
        locale.text("automatic_updates"),
        true,
        settings
            .as_ref()
            .is_some_and(|settings| settings.update_preferences().0),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, QUIT, locale.text("quit"), true, None::<&str>)?;
    let (quiet_hours, quiet) = QuietMenu::build(app)?;
    let (muted_conversations, muted) = MutedMenu::build(app)?;
    let (text_size, zoom) = ZoomMenu::build(app)?;
    let (notification_sound, sound) = SoundMenu::build(app)?;
    let (hello_lock, hello) = HelloMenu::build(app)?;
    hello.refresh(app, &previews);
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &reload,
            &compact,
            &keep_on_top,
            &hide_on_lock,
            &hello_lock,
            &second_account,
            &remove_second,
            &PredefinedMenuItem::separator(app)?,
            &previews,
            &notification_sound,
            &quiet_hours,
            &muted_conversations,
            &text_size,
            &shortcut_menu,
            &start_at_login,
            &PredefinedMenuItem::separator(app)?,
            &check_updates,
            &automatic_updates,
            &about,
            &quit,
        ],
    )?;
    let mica = if window_frame::supports_mica() {
        let mica = CheckMenuItem::with_id(
            app,
            MICA,
            locale.text("mica_title_bar"),
            true,
            settings
                .as_ref()
                .is_none_or(|settings| settings.mica_title_bar()),
            None::<&str>,
        )?;
        menu.insert(&mica, 4)?;
        Some(mica)
    } else {
        None
    };

    Ok((
        menu,
        MenuChecks {
            previews,
            mica,
            hide_on_lock,
            second_account,
            remove_second,
            hello,
            window: WindowMenu {
                compact,
                keep_on_top,
            },
            hotkey,
            start_at_login,
            automatic_updates,
            quiet,
            muted,
            zoom,
            sound,
        },
    ))
}

fn toggle_start_at_login(app: &AppHandle, item: &CheckMenuItem<tauri::Wry>) {
    let Ok(enabled) = autostart::is_enabled(app) else {
        refresh_start_at_login(app, item);
        return;
    };
    if !enabled && crate::storage::is_portable(app) {
        let app = app.clone();
        let item = item.clone();
        tauri::async_runtime::spawn_blocking(move || {
            static CONFIRMING: Mutex<()> = Mutex::new(());
            let Ok(_dialog) = CONFIRMING.try_lock() else {
                return;
            };
            let locale = Locale::current();
            let choice = rfd::MessageDialog::new()
                .set_title(locale.text("start_at_login"))
                .set_description(locale.text("portable_login_warning"))
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show();
            if choice == rfd::MessageDialogResult::Ok && autostart::set_enabled(true).is_err() {
                log::warn!("Could not change start at login.");
            }
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || refresh_start_at_login(&handle, &item));
        });
        return;
    }
    if autostart::set_enabled(!enabled).is_err() {
        log::warn!("Could not change start at login.");
    }
    refresh_start_at_login(app, item);
}

fn refresh_start_at_login(app: &AppHandle, item: &CheckMenuItem<tauri::Wry>) {
    let status = autostart::is_enabled(app);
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
            None,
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

pub fn refresh_tooltip(app: &AppHandle) {
    if let (Some(tray), Some(unread)) = (app.tray_by_id(TRAY_ID), app.try_state::<TrayUnread>()) {
        let Some(counts) = unread.0.lock().ok().map(|counts| *counts) else {
            return;
        };
        let tooltip = tooltip(
            Locale::current(),
            counts,
            accounts::second_enabled(app),
            &Local::now(),
            quiet_preferences(app),
            shortcut::active(app),
        );
        if tray.set_tooltip(Some(tooltip)).is_err() {
            log::warn!("Could not update the tray tooltip.");
        }
    }
}

fn tooltip<Tz: TimeZone>(
    locale: Locale,
    counts: UnreadCounts,
    two_accounts: bool,
    now: &DateTime<Tz>,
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
            let end = end.with_timezone(&now.timezone()).naive_local();
            let format = if end.date() == now.date_naive() {
                "%H:%M"
            } else {
                locale.text("pause_date_format")
            };
            text.push_str(" · ");
            text.push_str(
                &locale.format("paused_until", &[("time", &end.format(format).to_string())]),
            );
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
    fn combines_two_unread_counts_and_keeps_each_account_in_the_tooltip() -> chrono::ParseResult<()>
    {
        let mut counts = UnreadCounts::default();
        assert_eq!(counts.update(Account::Main, 2), (0, 2));
        assert_eq!(counts.update(Account::Second, 4), (2, 6));
        let now = DateTime::parse_from_rfc3339("2026-01-02T12:00:00+00:00")?;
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
    fn tooltip_keeps_the_unread_count_during_quiet_time() -> chrono::ParseResult<()> {
        let now = DateTime::parse_from_rfc3339("2026-01-02T01:00:00+00:00")?;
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
            paused_until: Some(now.timestamp() + 3_600),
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
        Ok(())
    }
}
