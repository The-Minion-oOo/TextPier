#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
mod autostart;
#[cfg(any(windows, test))]
mod badge;
mod bridge;
#[cfg(windows)]
mod code_clipboard;
mod hello;
mod jump_list;
mod locale;
mod nav;
mod notify;
mod one_time_code;
mod placement;
mod quiet;
mod settings;
mod shortcut;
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

const MAIN_WINDOW: &str = "main";
const MESSAGES_URL: &str = "https://messages.google.com/web";
const MY_ACCOUNT_URL: &str = "https://myaccount.google.com/";
const START_HIDDEN: &str = "--minimized";

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .register_uri_scheme_protocol(about::PROTOCOL, about::serve)
        .plugin(tauri_plugin_single_instance::init(
            |app, args, _| match jump_list::launch(args.into_iter().skip(1)) {
                jump_list::Launch::Normal => focus_existing_window(app),
                jump_list::Launch::Task(task) => task.run(app),
                jump_list::Launch::Hidden | jump_list::Launch::Ignore => {}
            },
        ))
        .plugin(shortcut::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                // Read the previous layout without replacing it with compact bounds.
                .with_state_flags(tauri_plugin_window_state::StateFlags::empty())
                .skip_initial_state(MAIN_WINDOW)
                .build(),
        )
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Warn)
                .filter(|metadata| metadata.target().starts_with("textpier"))
                .clear_targets()
                .target(Target::new(TargetKind::LogDir { file_name: None }))
                .build(),
        )
        .invoke_handler(tauri::generate_handler![bridge::set_unread, bridge::notify])
        .setup(setup)
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event
                && let Some(window) = app.get_webview_window(MAIN_WINDOW)
            {
                placement::save(&window);
            }
            #[cfg(windows)]
            if matches!(event, tauri::RunEvent::Exit) {
                code_clipboard::clear_on_exit(app);
            }
            #[cfg(windows)]
            if matches!(event, tauri::RunEvent::Exit)
                && let Some(window) = app.get_webview_window(MAIN_WINDOW)
            {
                tray_theme::uninstall(&window);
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
    app.manage(settings::SettingsStore::open(app.path().app_config_dir()?));
    #[cfg(windows)]
    app.manage(code_clipboard::CopiedCode::default());
    #[cfg(windows)]
    app.manage(Mutex::new(unread_fallback::UnreadFallback::default()));
    app.manage(Mutex::new(bridge::NotificationBucket::default()));
    app.manage(Mutex::new(nav::SignInReturns::default()));
    app.manage(Mutex::new(nav::ExternalLinks::default()));
    app.manage(update::CheckState::default());
    #[cfg(windows)]
    if autostart::quote_existing_entry().is_err() {
        log::warn!("Could not check the previous start at login entry.");
    }
    shortcut::restore(app.handle());
    let window = create_main_window(app)?;
    hello::start(&window);
    zoom::apply_saved(&window);
    window_frame::apply(&window);
    let tray_ready = tray::install(&window).is_ok();
    if !tray_ready {
        log::warn!("Could not create the tray icon.");
    }

    tray::handle_close(&window);
    placement::prepare(&window);
    #[cfg(windows)]
    jump_list::refresh(&app.config().identifier);
    if !tray_ready || matches!(launch, Launch::Normal | Launch::Ignore) {
        focus_existing_window(app.handle());
    }
    if let Launch::Task(task) = launch {
        task.run(app.handle());
    }
    if launch != Launch::Task(Task::CheckUpdates) {
        update::check(app.handle(), update::CheckMode::Automatic);
    }
    Ok(())
}

fn create_main_window(app: &App) -> Result<tauri::WebviewWindow, Box<dyn std::error::Error>> {
    let profile = app.path().app_local_data_dir()?;
    let handle = app.handle().clone();
    let navigation_handle = handle.clone();
    let on_google_sign_in = Arc::new(AtomicBool::new(false));
    let navigation_source = Arc::clone(&on_google_sign_in);

    let window = WebviewWindowBuilder::new(
        app,
        MAIN_WINDOW,
        WebviewUrl::External(Url::parse(MESSAGES_URL)?),
    )
    .title(locale::APP_NAME)
    .inner_size(1100.0, 780.0)
    .min_inner_size(placement::MIN_WIDTH, placement::MIN_HEIGHT)
    .center()
    .visible(false)
    .theme(None)
    .zoom_hotkeys_enabled(true)
    .data_directory(profile)
    .initialization_script(include_str!("../inject/bridge.js"))
    .on_navigation(move |url| {
        keep_in_app_or_dispatch(
            &navigation_handle,
            url,
            navigation_source.load(Ordering::Relaxed),
        )
    })
    .on_page_load(move |window, payload| {
        if payload.event() != PageLoadEvent::Started {
            return;
        }
        #[cfg(windows)]
        unread_fallback::reset(window.app_handle());
        let url = payload.url();
        on_google_sign_in.store(nav::is_google_sign_in(url), Ordering::Relaxed);
        if !nav::is_messages_origin(url) {
            bridge::update_unread(&window, 0);
        }
        // Canceled follow-ups never start loading.
        if !nav::is_allowed_in_app(url) {
            return_to_messages(window.app_handle());
        }
    })
    .on_new_window(move |url, _| {
        if keep_in_app_or_dispatch(&handle, &url, false) {
            navigate_main_window(&handle, url);
        }
        NewWindowResponse::Deny
    })
    .build()?;

    #[cfg(windows)]
    {
        let handle = window.app_handle().clone();
        window.on_window_event(move |event| {
            if matches!(event, tauri::WindowEvent::Focused(true)) {
                unread_fallback::cancel(&handle);
            }
        });
    }

    Ok(window)
}

fn keep_in_app_or_dispatch(app: &AppHandle, url: &Url, from_google_sign_in: bool) -> bool {
    if nav::is_allowed_in_app(url) {
        return true;
    }

    if nav::should_return_after_sign_in(url, from_google_sign_in) {
        handle_sign_in_follow_up(app);
    } else {
        open_in_browser(app, url);
    }

    false
}

fn handle_sign_in_follow_up(app: &AppHandle) {
    let action = app
        .try_state::<Mutex<nav::SignInReturns>>()
        .and_then(|returns| {
            returns
                .lock()
                .ok()
                .map(|mut window| window.next(Instant::now()))
        });
    match action {
        Some(nav::SignInFollowUp::ReturnToMessages) => return_to_messages(app),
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

fn return_to_messages(app: &AppHandle) {
    match Url::parse(MESSAGES_URL) {
        Ok(url) => navigate_main_window(app, url),
        Err(_) => log::warn!("Could not read the Messages address."),
    }
}

fn navigate_main_window(app: &AppHandle, url: Url) {
    let app = app.clone();
    // Queue navigation after WebView2 finishes the current navigation or popup callback.
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        if app
            .run_on_main_thread(move || {
                if let Some(window) = handle.get_webview_window(MAIN_WINDOW)
                    && window.navigate(url).is_err()
                {
                    log::warn!("Could not navigate the main window.");
                }
            })
            .is_err()
        {
            log::warn!("Could not schedule navigation in the main window.");
        }
    });
}

fn focus_existing_window(app: &AppHandle) {
    let handle = app.clone();
    if app
        .run_on_main_thread(move || {
            if let Some(window) = handle.get_webview_window(MAIN_WINDOW) {
                hello::check_open(&window);
            }
        })
        .is_err()
    {
        log::warn!("Could not schedule opening TextPier.");
    }
}

fn show_main_window(window: &tauri::WebviewWindow) {
    if window.show().is_err() {
        log::warn!("Could not show the main window.");
    } else {
        tray::refresh_theme(window.app_handle());
    }
    if window.unminimize().is_err() {
        log::warn!("Could not restore the main window.");
    }
    if window.set_focus().is_err() {
        log::warn!("Could not focus the main window.");
    }
}
