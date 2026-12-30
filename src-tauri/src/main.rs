#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Keep log messages to fixed descriptions and numeric error codes. Omit personal
// data, message text, URLs and local paths, including those in error strings.
mod about;
mod accounts;
mod autostart;
#[cfg(any(windows, test))]
mod badge;
mod bridge;
#[cfg(windows)]
mod cache;
#[cfg(windows)]
mod code_clipboard;
mod find;
mod hello;
mod jump_list;
mod local_window;
mod locale;
mod memory;
mod mutes;
mod nav;
mod notify;
mod one_time_code;
#[cfg(any(windows, test))]
mod pairing;
mod placement;
mod quiet;
mod settings;
mod settings_window;
mod shortcut;
mod storage;
mod thumbbar;
mod tray;
mod tray_theme;
#[cfg(windows)]
mod unread_fallback;
mod update;
mod window_frame;
mod zoom;

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Instant;

use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{App, AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_log::{Target, TargetKind};

use accounts::Account;

const MAIN_WINDOW: &str = Account::Main.label();
const MESSAGES_URL: &str = "https://messages.google.com/web";
const MY_ACCOUNT_URL: &str = "https://myaccount.google.com/";
const START_HIDDEN: &str = "--minimized";

fn main() -> tauri::Result<()> {
    let storage = storage::Storage::detect(&std::env::current_exe()?)?;
    let log_target = if let Some(path) = storage.portable_log_dir() {
        #[cfg(windows)]
        if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_some() {
            return Err(
                std::io::Error::other("A shared WebView2 profile override is active.").into(),
            );
        }
        std::fs::create_dir_all(&path)?;
        TargetKind::Folder {
            path,
            file_name: None,
        }
    } else {
        TargetKind::LogDir { file_name: None }
    };
    let mut builder = tauri::Builder::default()
        .register_uri_scheme_protocol(about::PROTOCOL, about::serve)
        .register_uri_scheme_protocol(settings_window::PROTOCOL, settings_window::serve)
        .plugin(tauri_plugin_single_instance::init(
            |app, args, _| match jump_list::launch(args.into_iter().skip(1)) {
                jump_list::Launch::Normal => focus_existing_window(app),
                jump_list::Launch::Task(task) => task.run(app),
                jump_list::Launch::Hidden | jump_list::Launch::Ignore => {}
            },
        ))
        .plugin(shortcut::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build());
    if storage.portable_root().is_none() {
        builder = builder.plugin(
            tauri_plugin_window_state::Builder::new()
                // Read the previous layout without replacing it with compact bounds.
                .with_state_flags(tauri_plugin_window_state::StateFlags::empty())
                .skip_initial_state(MAIN_WINDOW)
                .skip_initial_state(Account::Second.label())
                .build(),
        );
    }
    builder
        .manage(storage)
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Warn)
                .filter(|metadata| metadata.target().starts_with("textpier"))
                .clear_targets()
                .target(Target::new(log_target))
                .build(),
        )
        .invoke_handler(tauri::generate_handler![bridge::set_unread, bridge::notify])
        .setup(setup)
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event {
                for window in Account::ALL
                    .into_iter()
                    .filter_map(|account| account.window(app))
                {
                    placement::save(&window);
                }
            }
            #[cfg(windows)]
            if matches!(event, tauri::RunEvent::Exit) {
                code_clipboard::clear_on_exit(app);
            }
            #[cfg(windows)]
            if matches!(event, tauri::RunEvent::Exit) {
                for window in Account::ALL
                    .into_iter()
                    .filter_map(|account| account.window(app))
                {
                    tray_theme::uninstall(&window);
                }
            }
        });
    Ok(())
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    use jump_list::{Launch, Task};

    let launch = jump_list::launch(std::env::args_os().skip(1));
    if launch == Launch::Task(Task::Quit) {
        app.handle().exit(0);
        return Ok(());
    }
    #[cfg(windows)]
    jump_list::assign_app_id(&app.config().identifier);
    let settings = settings::SettingsStore::open(storage::settings_dir(app.handle())?);
    #[cfg(windows)]
    if settings.new_mute_salt() {
        notify::clear_history(app.handle());
    }
    let settings_problem = settings.problem();
    app.manage(settings);
    app.manage(accounts::Active::default());
    app.manage(placement::NormalState::default());
    app.manage(tray::TrayUnread::default());
    app.manage(find::Support::default());
    #[cfg(windows)]
    app.manage(code_clipboard::CopiedCode::default());
    #[cfg(windows)]
    app.manage(Mutex::new([
        unread_fallback::UnreadFallback::default(),
        unread_fallback::UnreadFallback::default(),
    ]));
    #[cfg(windows)]
    app.manage(pairing::Watches::default());
    app.manage(Mutex::new(bridge::NotificationBucket::default()));
    app.manage(Mutex::new(nav::ExternalLinks::default()));
    app.manage(update::CheckState::default());
    #[cfg(windows)]
    if !storage::is_portable(app.handle()) && autostart::quote_existing_entry().is_err() {
        log::warn!("Could not check the previous start at login entry.");
    }
    shortcut::restore(app.handle());
    let window = create_messages_window(app.handle(), Account::Main)?;
    hello::start(&window);
    #[cfg(windows)]
    {
        mutes::start_cleanup(app.handle());
        thumbbar::start(app.handle());
    }
    prepare_messages_window(&window)?;
    let tray_ready = tray::install(&window).is_ok();
    if !tray_ready {
        log::warn!("Could not create the tray icon.");
    }

    #[cfg(windows)]
    jump_list::refresh(
        &app.config().identifier,
        accounts::second_enabled(app.handle()),
    );
    if !tray_ready || matches!(launch, Launch::Normal | Launch::Ignore) {
        focus_existing_window(app.handle());
    }
    if accounts::second_enabled(app.handle()) && launch != Launch::Task(Task::OpenSecond) {
        accounts::set_second(app.handle(), true, matches!(launch, Launch::Normal));
    }
    if let Launch::Task(task) = launch {
        task.run(app.handle());
    }
    let warning = settings_problem
        .map(settings::LoadProblem::message)
        .or_else(|| {
            let shared = launch == Launch::Normal
                && storage::is_portable_outside_home(app.handle())
                && app
                    .try_state::<settings::SettingsStore>()
                    .is_some_and(|settings| settings.take_portable_warning());
            shared.then_some("portable_shared_folder")
        });
    if let Some(warning) = warning {
        let locale = locale::Locale::current();
        tauri::async_runtime::spawn(async move {
            rfd::AsyncMessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(locale::APP_NAME)
                .set_description(locale.text(warning))
                .show()
                .await;
        });
    }
    if launch != Launch::Task(Task::CheckUpdates) {
        update::check(app.handle(), update::CheckMode::Automatic);
    }
    Ok(())
}

fn prepare_messages_window(window: &tauri::WebviewWindow) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        nav::block_unreadable(window)?;
        pairing::install(window);
    }
    find::install(window);
    zoom::apply_saved(window);
    window_frame::apply(window);
    tray::handle_close(window);
    placement::prepare(window);
    Ok(())
}

fn create_messages_window(
    app: &AppHandle,
    account: Account,
) -> Result<tauri::WebviewWindow, Box<dyn std::error::Error>> {
    let profile = account.profile(&storage::profile_dir(app)?);
    let handle = app.clone();
    let navigation_handle = handle.clone();
    let on_google_sign_in = Arc::new(AtomicBool::new(false));
    let navigation_source = Arc::clone(&on_google_sign_in);
    let sign_in_returns = Mutex::new(nav::SignInReturns::default());

    let window = WebviewWindowBuilder::new(
        app,
        account.label(),
        WebviewUrl::External(Url::parse(MESSAGES_URL)?),
    )
    .title(format!("{}{}", locale::APP_NAME, account.suffix()))
    .inner_size(1100.0, 780.0)
    .min_inner_size(placement::MIN_WIDTH, placement::MIN_HEIGHT)
    .center()
    .visible(false)
    .theme(None)
    .zoom_hotkeys_enabled(true)
    // Let the page take files dropped on it. The navigation check covers the rest.
    .disable_drag_drop_handler()
    .data_directory(profile)
    .initialization_script(include_str!("../inject/bridge.js"))
    .on_navigation(move |url| {
        keep_in_app_or_dispatch(
            &navigation_handle,
            account,
            url,
            navigation_source
                .load(Ordering::Relaxed)
                .then_some(&sign_in_returns),
        )
    })
    .on_page_load(move |window, payload| {
        if payload.event() != PageLoadEvent::Started {
            return;
        }
        #[cfg(windows)]
        unread_fallback::reset(window.app_handle(), account);
        if let Some(messages) = account.window(window.app_handle()) {
            find::close(&messages);
        }
        let url = payload.url();
        on_google_sign_in.store(nav::is_google_sign_in(url), Ordering::Relaxed);
        if !nav::is_messages_origin(url) {
            bridge::update_unread(&window, 0);
        }
        // Canceled follow-ups never start loading.
        if !nav::is_allowed_in_app(url) {
            return_to_messages(window.app_handle(), account);
        }
    })
    .on_new_window(move |url, _| {
        if keep_in_app_or_dispatch(&handle, account, &url, None) {
            navigate_messages_window(&handle, account, url);
        }
        NewWindowResponse::Deny
    })
    .on_permission_request(|_, _| tauri::webview::PermissionResponse::Deny)
    .build()?;

    let handle = window.app_handle().clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Focused(true)) {
            accounts::mark_active(&handle, account);
            #[cfg(windows)]
            unread_fallback::cancel(&handle, account);
        }
    });

    Ok(window)
}

fn keep_in_app_or_dispatch(
    app: &AppHandle,
    account: Account,
    url: &Url,
    sign_in: Option<&Mutex<nav::SignInReturns>>,
) -> bool {
    if nav::is_allowed_in_app(url) {
        return true;
    }

    if let Some(sign_in) = sign_in
        && nav::should_return_after_sign_in(url, true)
    {
        handle_sign_in_follow_up(app, account, sign_in);
    } else {
        open_in_browser(app, url);
    }

    false
}

fn handle_sign_in_follow_up(
    app: &AppHandle,
    account: Account,
    sign_in: &Mutex<nav::SignInReturns>,
) {
    let action = sign_in
        .lock()
        .ok()
        .map(|mut window| window.next(Instant::now()));
    match action {
        Some(nav::SignInFollowUp::ReturnToMessages) => return_to_messages(app, account),
        Some(nav::SignInFollowUp::OpenInBrowser) => {
            log::warn!("Google sign-in follow-ups repeated. Opening My Account in the browser.");
            match Url::parse(MY_ACCOUNT_URL) {
                Ok(url) => open_in_browser(app, &url),
                Err(_) => log::warn!("Could not read the Google My Account address."),
            }
        }
        Some(nav::SignInFollowUp::Ignore) => {}
        None => log::warn!("Could not check the sign-in return limit."),
    }
}

fn open_in_browser(app: &AppHandle, url: &Url) {
    if url.scheme() != "https" {
        return;
    }
    let action = app
        .try_state::<Mutex<nav::ExternalLinks>>()
        .and_then(|links| {
            links
                .lock()
                .ok()
                .map(|mut links| links.next(Instant::now()))
        });
    match action {
        Some(nav::ExternalLink::Open) => {
            if tauri_plugin_opener::open_url(url.as_str(), None::<&str>).is_err() {
                log::warn!("Could not open a link in the default browser.");
            }
        }
        Some(nav::ExternalLink::DropAndLog) => log::debug!("Dropped repeated browser links."),
        Some(nav::ExternalLink::Drop) => {}
        None => log::warn!("Could not check the browser link limit."),
    }
}

fn return_to_messages(app: &AppHandle, account: Account) {
    match Url::parse(MESSAGES_URL) {
        Ok(url) => navigate_messages_window(app, account, url),
        Err(_) => log::warn!("Could not read the Messages address."),
    }
}

fn navigate_messages_window(app: &AppHandle, account: Account, url: Url) {
    let app = app.clone();
    // Queue navigation after WebView2 finishes the current navigation or popup callback.
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        if app
            .run_on_main_thread(move || {
                if let Some(window) = account.window(&handle)
                    && window.navigate(url).is_err()
                {
                    log::warn!("Could not navigate the Messages window.");
                }
            })
            .is_err()
        {
            log::warn!("Could not schedule navigation in the Messages window.");
        }
    });
}

fn focus_existing_window(app: &AppHandle) {
    focus_account(app, Account::Main);
}

fn focus_account(app: &AppHandle, account: Account) {
    let handle = app.clone();
    if app
        .run_on_main_thread(move || {
            if let Some(window) = account.window(&handle) {
                hello::check_open(&window);
            }
        })
        .is_err()
    {
        log::warn!("Could not schedule opening TextPier.");
    }
}

fn show_messages_window(window: &tauri::WebviewWindow) {
    if window.show().is_err() {
        log::warn!("Could not show the Messages window.");
        return;
    }
    tray::refresh_theme(window.app_handle());
    if matches!(window.is_visible(), Ok(true)) && window.unminimize().is_err() {
        log::warn!("Could not restore the Messages window.");
    }
    if placement::restore_initial_maximized(window).is_err() {
        log::warn!("Could not restore the maximized Messages window.");
    }
    if window.set_focus().is_err() {
        log::warn!("Could not focus the Messages window.");
    }
}
