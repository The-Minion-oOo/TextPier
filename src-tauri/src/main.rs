#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod badge;
mod bridge;
mod nav;
mod notify;
mod placement;
mod settings;
mod shortcut;
mod tray;

use std::sync::Mutex;
use std::time::Instant;

use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{App, AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_log::{Target, TargetKind};

const MAIN_WINDOW: &str = "main";
const MESSAGES_URL: &str = "https://messages.google.com/web";
const START_HIDDEN: &str = "--minimized";

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|arg| arg == START_HIDDEN) {
                focus_existing_window(app);
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args([START_HIDDEN])
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(shortcut::plugin())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(placement::SAVED_STATE)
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
        .run(tauri::generate_context!())
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    app.manage(settings::SettingsStore::open(app.path().app_config_dir()?));
    app.manage(Mutex::new(bridge::NotificationBucket::default()));
    app.manage(Mutex::new(nav::SignInReturns::default()));
    if notify::register_click_handler(app.handle()).is_err() {
        log::warn!("Could not register the notification click handler.");
    }
    shortcut::restore(app.handle());
    let tray_ready = tray::install(app.handle()).is_ok();
    if !tray_ready {
        log::warn!("Could not create the tray icon.");
    }

    let window = create_main_window(app)?;
    tray::handle_close(&window);
    placement::prepare(&window);
    if !tray_ready || !std::env::args_os().skip(1).any(|arg| arg == START_HIDDEN) {
        focus_existing_window(app.handle());
    }
    Ok(())
}

fn create_main_window(app: &App) -> Result<tauri::WebviewWindow, Box<dyn std::error::Error>> {
    let profile = app.path().app_local_data_dir()?;
    let handle = app.handle().clone();
    let navigation_handle = handle.clone();

    let window = WebviewWindowBuilder::new(
        app,
        MAIN_WINDOW,
        WebviewUrl::External(Url::parse(MESSAGES_URL)?),
    )
    .title("TextPier")
    .inner_size(1100.0, 780.0)
    .min_inner_size(480.0, 600.0)
    .center()
    .visible(false)
    .theme(None)
    .data_directory(profile)
    .initialization_script(include_str!("../inject/bridge.js"))
    .on_navigation(move |url| keep_in_app_or_dispatch(&navigation_handle, url))
    .on_page_load(|window, payload| {
        if payload.event() == PageLoadEvent::Started && !nav::is_messages_origin(payload.url()) {
            bridge::update_unread(&window, 0);
        }
    })
    .on_new_window(move |url, _| {
        if keep_in_app_or_dispatch(&handle, &url) {
            navigate_main_window(&handle, url);
        }
        NewWindowResponse::Deny
    })
    .build()?;

    Ok(window)
}

fn keep_in_app_or_dispatch(app: &AppHandle, url: &Url) -> bool {
    if nav::is_allowed_in_app(url) {
        return true;
    }

    if nav::is_post_sign_in_page(url) {
        handle_sign_in_follow_up(app, url);
    } else {
        open_in_browser(url);
    }

    false
}

fn handle_sign_in_follow_up(app: &AppHandle, url: &Url) {
    let action = app
        .try_state::<Mutex<nav::SignInReturns>>()
        .and_then(|returns| {
            returns
                .lock()
                .ok()
                .map(|mut window| window.next(Instant::now()))
        });
    match action {
        Some(nav::SignInFollowUp::ReturnToMessages) => match Url::parse(MESSAGES_URL) {
            Ok(messages_url) => navigate_main_window(app, messages_url),
            Err(_) => log::warn!("Could not read the Messages address."),
        },
        Some(nav::SignInFollowUp::OpenInBrowser) => {
            log::warn!("Google sign-in follow-ups repeated. Opening the next page in the browser.");
            open_in_browser(url);
        }
        Some(nav::SignInFollowUp::Ignore) => {}
        None => log::warn!("Could not check the sign-in return limit."),
    }
}

fn open_in_browser(url: &Url) {
    if url.scheme() == "https" && tauri_plugin_opener::open_url(url.as_str(), None::<&str>).is_err()
    {
        log::warn!("Could not open a link in the default browser.");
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
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        if window.show().is_err() {
            log::warn!("Could not show the main window.");
        }
        if window.unminimize().is_err() {
            log::warn!("Could not restore the main window.");
        }
        if window.set_focus().is_err() {
            log::warn!("Could not focus the main window.");
        }
    }
}
