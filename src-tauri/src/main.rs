#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod nav;

use tauri::webview::NewWindowResponse;
use tauri::{App, AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_log::{Target, TargetKind};

const MAIN_WINDOW: &str = "main";
const MESSAGES_URL: &str = "https://messages.google.com/web";

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            focus_existing_window(app);
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Warn)
                .filter(|metadata| metadata.target().starts_with("textpier"))
                .clear_targets()
                .target(Target::new(TargetKind::LogDir { file_name: None }))
                .build(),
        )
        .setup(create_main_window)
        .run(tauri::generate_context!())
}

fn create_main_window(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let profile = app.path().app_local_data_dir()?;
    let handle = app.handle().clone();

    WebviewWindowBuilder::new(
        app,
        MAIN_WINDOW,
        WebviewUrl::External(Url::parse(MESSAGES_URL)?),
    )
    .title("TextPier")
    .inner_size(1100.0, 780.0)
    .min_inner_size(480.0, 600.0)
    .center()
    .data_directory(profile)
    .on_navigation(keep_in_app_or_dispatch)
    .on_new_window(move |url, _| {
        if keep_in_app_or_dispatch(&url) {
            let app = handle.clone();
            // Reuse the guarded main webview after WebView2 finishes the popup request.
            if handle
                .run_on_main_thread(move || {
                    if let Some(window) = app.get_webview_window(MAIN_WINDOW)
                        && window.navigate(url).is_err()
                    {
                        log::warn!("Could not navigate the main window.");
                    }
                })
                .is_err()
            {
                log::warn!("Could not schedule navigation in the main window.");
            }
        }
        NewWindowResponse::Deny
    })
    .build()?;

    Ok(())
}

fn keep_in_app_or_dispatch(url: &Url) -> bool {
    if nav::is_allowed_in_app(url) {
        return true;
    }

    if url.scheme() == "https" && tauri_plugin_opener::open_url(url.as_str(), None::<&str>).is_err()
    {
        log::warn!("Could not open a link in the default browser.");
    }

    false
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
