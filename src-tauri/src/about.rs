use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use semver::Version;
use tauri::{
    AppHandle, Manager, PhysicalPosition, UriSchemeContext, Url, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent, Wry,
    http::{Method, Request, Response, StatusCode, header},
    webview::NewWindowResponse,
};

use crate::{
    MAIN_WINDOW, autostart,
    bridge::clean_text,
    locale::{APP_NAME, Locale},
    notify, open_in_browser, quiet,
    settings::SettingsStore,
    shortcut, update, window_frame,
};

pub const WINDOW: &str = "about";
pub const PROTOCOL: &str = "textpier-about-ui";
const PAGE: &str = "textpier-about-ui://localhost/";
const WINDOWS_PAGE: &str = "http://textpier-about-ui.localhost/";
const COPY_DETAILS: &str = "textpier-about://copy-details";
const CHECK_UPDATE: &str = "textpier-about://install";
const CSP: &str = "default-src 'none'; style-src 'self'; img-src 'self' data:; script-src 'self'";

const LABELS: &[&str] = &[
    "about",
    "about_at_a_glance",
    "about_details",
    "about_copy_details",
    "about_app_version",
    "about_windows_edition",
    "about_windows_version",
    "about_windows_build",
    "about_architecture",
    "about_webview_version",
    "about_website",
    "release_notes",
    "about_changelog",
    "about_privacy",
    "about_report_problem",
    "about_license",
    "about_disclaimer",
    "shortcut_menu",
    "notification_sound",
    "quiet_hours",
    "start_at_login",
    "mica_title_bar",
];
const DETAILS: [(&str, &str); 6] = [
    ("about_app_version", "version"),
    ("about_windows_edition", "windows_edition"),
    ("about_windows_version", "windows_version"),
    ("about_windows_build", "windows_build"),
    ("about_architecture", "architecture"),
    ("about_webview_version", "webview_version"),
];

type Data = BTreeMap<&'static str, String>;

fn asset(label: &str, method: &Method, path: &str) -> Option<(&'static str, &'static [u8])> {
    if label != WINDOW || method != Method::GET {
        return None;
    }
    match path {
        "/" | "/index.html" => Some((
            "text/html; charset=utf-8",
            include_bytes!("../about/index.html"),
        )),
        "/about.css" => Some((
            "text/css; charset=utf-8",
            include_bytes!("../about/about.css"),
        )),
        "/about.js" => Some((
            "text/javascript; charset=utf-8",
            include_bytes!("../about/about.js"),
        )),
        "/icon.png" => Some(("image/png", include_bytes!("../icons/128x128.png"))),
        _ => None,
    }
}

pub fn serve(
    context: UriSchemeContext<'_, Wry>,
    request: Request<Vec<u8>>,
) -> Response<&'static [u8]> {
    let resource = asset(
        context.webview_label(),
        request.method(),
        request.uri().path(),
    );
    let (status, kind, bytes) = resource.map_or(
        (StatusCode::NOT_FOUND, "text/plain", &[][..]),
        |(kind, bytes)| (StatusCode::OK, kind, bytes),
    );
    let mut response = Response::new(bytes);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(kind));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        header::HeaderValue::from_static(CSP),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    response
}

#[derive(Debug, PartialEq, Eq)]
enum Navigation {
    Page,
    Browser,
    CopyDetails,
    CheckUpdate,
    Ignore,
}

fn navigation(url: &Url) -> Navigation {
    match url.as_str() {
        PAGE | WINDOWS_PAGE => Navigation::Page,
        COPY_DETAILS => Navigation::CopyDetails,
        CHECK_UPDATE => Navigation::CheckUpdate,
        _ if url.scheme() == "https" => Navigation::Browser,
        _ => Navigation::Ignore,
    }
}

fn dispatch(app: &AppHandle, url: &Url, action: Navigation, details: &Arc<String>) {
    match action {
        Navigation::Browser => open_in_browser(app, url),
        Navigation::CheckUpdate => update::check(app, update::CheckMode::Manual),
        Navigation::CopyDetails => {
            #[cfg(windows)]
            {
                let handle = app.clone();
                let details = Arc::clone(details);
                if app
                    .run_on_main_thread(move || {
                        if let Some(window) = handle.get_webview_window(WINDOW) {
                            crate::code_clipboard::copy_details(&window, &details);
                        }
                    })
                    .is_err()
                {
                    log::warn!("Could not schedule a copy of the About details.");
                }
            }
            #[cfg(not(windows))]
            let _ = details;
        }
        Navigation::Page | Navigation::Ignore => {}
    }
}

pub fn open(app: &AppHandle) {
    let app = app.clone();
    // WebView2 creation must run outside the tray's native event handler.
    tauri::async_runtime::spawn_blocking(move || {
        static OPENING: Mutex<()> = Mutex::new(());
        let Ok(_opening) = OPENING.try_lock() else {
            return;
        };
        let shown = if let Some(window) = app.get_webview_window(WINDOW) {
            window.show().and_then(|()| window.set_focus())
        } else {
            build(&app)
        };
        if shown.is_err() {
            log::warn!("Could not open the About window.");
        }
    });
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let locale = Locale::current();
    let data = data(app, locale);
    let details = Arc::new(plain_details(&data));
    let popup_details = Arc::clone(&details);
    let script = format!(
        "Object.defineProperty(window, 'textPierAbout', {{ value: Object.freeze({}) }});",
        serde_json::to_string(&data)?
    );
    let handle = app.clone();
    let popup_handle = app.clone();
    let started = AtomicBool::new(false);
    let page = Url::parse(PAGE).map_err(std::io::Error::other)?;
    let window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::CustomProtocol(page))
        .title(locale.text("about"))
        .inner_size(420.0, 520.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .visible(false)
        .theme(None)
        .initialization_script(script)
        .on_navigation(move |url| {
            let action = navigation(url);
            if action == Navigation::Page && !started.swap(true, Ordering::Relaxed) {
                return true;
            }
            dispatch(&handle, url, action, &details);
            false
        })
        .on_new_window(move |url, _| {
            dispatch(&popup_handle, &url, navigation(&url), &popup_details);
            NewWindowResponse::Deny
        })
        .build()?;
    if center_on_main_monitor(app, &window).is_err() {
        log::warn!("Could not center About on the main window's monitor.");
        let _ = window.center();
    }
    window_frame::apply(&window);
    #[cfg(windows)]
    close_with_escape(&window);
    let themed = window.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::ThemeChanged(_)) {
            window_frame::apply(&themed);
        }
    });
    window.show()?;
    window.set_focus()
}

#[cfg(windows)]
fn close_with_escape(window: &WebviewWindow) {
    use webview2_com::{
        AcceleratorKeyPressedEventHandler,
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

    let about = window.clone();
    if window
        .with_webview(move |view| {
            let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut key = 0;
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                let mut physical = Default::default();
                // WebView2 supplies the event arguments on its owning thread.
                unsafe {
                    args.VirtualKey(&mut key)?;
                    if key != u32::from(VK_ESCAPE) {
                        return Ok(());
                    }
                    args.KeyEventKind(&mut kind)?;
                    args.PhysicalKeyStatus(&mut physical)?;
                    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || physical.WasKeyDown.as_bool()
                    {
                        return Ok(());
                    }
                    args.SetHandled(true)?;
                }
                let window = about.clone();
                // Close after the synchronous keyboard callback unwinds.
                tauri::async_runtime::spawn_blocking(move || {
                    if window.close().is_err() {
                        log::warn!("Could not close the About window.");
                    }
                });
                Ok(())
            }));
            let mut token = Default::default();
            // The controller owns the handler until the About webview closes.
            if unsafe {
                view.controller()
                    .add_AcceleratorKeyPressed(&handler, &mut token)
            }
            .is_err()
            {
                log::warn!("Could not register Escape for the About window.");
            }
        })
        .is_err()
    {
        log::warn!("Could not access the About webview to register Escape.");
    }
}

fn center_on_main_monitor(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = app
        .get_webview_window(MAIN_WINDOW)
        .and_then(|main| main.current_monitor().ok().flatten())
    else {
        return window.center();
    };
    let area = monitor.work_area();
    let size = window.outer_size()?;
    let x = (area.size.width.saturating_sub(size.width) / 2) as i32;
    let y = (area.size.height.saturating_sub(size.height) / 2) as i32;
    window.set_position(PhysicalPosition::new(
        area.position.x.saturating_add(x),
        area.position.y.saturating_add(y),
    ))
}

fn data(app: &AppHandle, locale: Locale) -> Data {
    let settings = app.try_state::<SettingsStore>();
    let current = &app.package_info().version;
    let latest = settings
        .as_ref()
        .and_then(|settings| settings.last_release_version());
    let (status, action) = update_status(locale, current, latest.as_deref());
    let unknown = locale.text("about_unavailable");
    let (edition, display, build) = windows_details(unknown);
    let hotkey = shortcut::active(app).map_or_else(
        || locale.text("off").into(),
        |preset| preset.display(locale),
    );
    let quiet = settings
        .as_ref()
        .map(|settings| settings.quiet_preferences())
        .unwrap_or_default();
    let quiet = if let Some(until) =
        quiet::active_pause(chrono::Utc::now().timestamp(), quiet.paused_until)
    {
        locale.format(
            "paused_until",
            &[(
                "time",
                &until
                    .with_timezone(&chrono::Local)
                    .format("%H:%M")
                    .to_string(),
            )],
        )
    } else {
        quiet.quiet_hours.map_or_else(
            || locale.text("off").into(),
            |(start, end)| format!("{start:02}:00–{end:02}:00"),
        )
    };
    let state_text = |on| locale.text(if on { "about_on" } else { "off" }).to_owned();
    let login = autostart::is_enabled(app)
        .map(state_text)
        .unwrap_or_else(|_| unknown.into());
    let mica = if window_frame::supports_mica() {
        state_text(
            settings
                .as_ref()
                .is_none_or(|settings| settings.mica_title_bar()),
        )
    } else {
        unknown.into()
    };
    let mut data: Data = LABELS
        .iter()
        .map(|&key| (key, locale.text(key).into()))
        .collect();
    data.extend([
        ("language", locale.tag().into()),
        ("app_name", APP_NAME.into()),
        ("version", current.to_string()),
        ("status", status),
        ("update_action", action.into()),
        ("shortcut_value", hotkey),
        (
            "sound_value",
            locale.text(notify::sound(app).label()).into(),
        ),
        ("quiet_value", quiet),
        ("login_value", login),
        ("mica_value", mica),
        ("windows_edition", edition),
        ("windows_version", display),
        ("windows_build", build),
        ("architecture", architecture().into()),
        (
            "webview_version",
            tauri::webview_version()
                .map_or_else(|_| unknown.into(), |value| clean_text(&value, 48, false)),
        ),
        (
            "release_url",
            format!("{}/tag/v{current}", update::RELEASES),
        ),
    ]);
    data
}

fn update_status(
    locale: Locale,
    current: &Version,
    latest: Option<&str>,
) -> (String, &'static str) {
    match latest
        .filter(|latest| latest.len() <= 64)
        .and_then(|latest| Version::parse(latest).ok())
    {
        Some(version) if version.cmp_precedence(current).is_gt() => (
            locale.format(
                "about_update_available",
                &[("version", &version.to_string())],
            ),
            locale.text("install"),
        ),
        Some(_) => (locale.text("about_up_to_date").into(), ""),
        None => (
            locale.text("about_not_checked").into(),
            locale.text("about_check_now"),
        ),
    }
}

fn plain_details(data: &Data) -> String {
    DETAILS
        .iter()
        .filter_map(|(label, value)| Some(format!("{}: {}", data.get(label)?, data.get(value)?)))
        .collect::<Vec<_>>()
        .join("\r\n")
}

#[cfg(windows)]
fn windows_details(unknown: &str) -> (String, String, String) {
    use winreg::{
        RegKey,
        enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY},
    };

    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        KEY_READ | KEY_WOW64_64KEY,
    ) else {
        return (unknown.into(), unknown.into(), unknown.into());
    };
    let edition = key
        .get_value::<String, _>("EditionID")
        .map_or_else(|_| unknown.into(), |value| clean_text(&value, 48, false));
    let display = key
        .get_value::<String, _>("DisplayVersion")
        .or_else(|_| key.get_value("ReleaseId"))
        .map_or_else(|_| unknown.into(), |value| clean_text(&value, 32, false));
    let build = key
        .get_value::<String, _>("CurrentBuildNumber")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .map_or_else(
            || unknown.into(),
            |build| {
                key.get_value::<u32, _>("UBR").map_or_else(
                    |_| build.to_string(),
                    |revision| format!("{build}.{revision}"),
                )
            },
        );
    (edition, display, build)
}

#[cfg(not(windows))]
fn windows_details(unknown: &str) -> (String, String, String) {
    (unknown.into(), unknown.into(), unknown.into())
}

#[cfg(windows)]
fn architecture() -> &'static str {
    use windows_sys::Win32::System::SystemInformation::{
        GetNativeSystemInfo, PROCESSOR_ARCHITECTURE_AMD64, PROCESSOR_ARCHITECTURE_ARM64,
        PROCESSOR_ARCHITECTURE_INTEL, SYSTEM_INFO,
    };

    let mut info = SYSTEM_INFO::default();
    // Windows initializes the system information structure before it is read.
    unsafe { GetNativeSystemInfo(&mut info) };
    match unsafe { info.Anonymous.Anonymous.wProcessorArchitecture } {
        PROCESSOR_ARCHITECTURE_ARM64 => "ARM64",
        PROCESSOR_ARCHITECTURE_AMD64 => "x64",
        PROCESSOR_ARCHITECTURE_INTEL => "x86",
        _ => std::env::consts::ARCH,
    }
}

#[cfg(not(windows))]
fn architecture() -> &'static str {
    std::env::consts::ARCH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_only_the_exact_about_actions() -> Result<(), Box<dyn std::error::Error>> {
        for (value, expected) in [
            (PAGE, Navigation::Page),
            (WINDOWS_PAGE, Navigation::Page),
            (COPY_DETAILS, Navigation::CopyDetails),
            (CHECK_UPDATE, Navigation::CheckUpdate),
            ("https://example.test/releases", Navigation::Browser),
            (
                "http://textpier-about-ui.localhost/other",
                Navigation::Ignore,
            ),
            (
                "textpier-about://copy-details?text=value",
                Navigation::Ignore,
            ),
            ("textpier-about://copy-details/", Navigation::Ignore),
            ("textpier-about://install#anything", Navigation::Ignore),
            ("textpier-about://check-now", Navigation::Ignore),
            ("textpier-about://install@other", Navigation::Ignore),
            ("file:///example.html", Navigation::Ignore),
        ] {
            assert_eq!(navigation(&Url::parse(value)?), expected);
        }
        Ok(())
    }

    #[test]
    fn serves_only_bundled_get_assets_to_the_about_window() {
        assert!(asset(WINDOW, &Method::GET, "/").is_some());
        assert!(asset(MAIN_WINDOW, &Method::GET, "/").is_none());
        assert!(asset(WINDOW, &Method::POST, "/").is_none());
        assert!(asset(WINDOW, &Method::GET, "/../../settings.json").is_none());
    }

    #[test]
    fn shows_last_successful_check_against_the_installed_version() -> Result<(), semver::Error> {
        let current = Version::parse("0.3.5")?;
        let locale = Locale::English;
        assert_eq!(update_status(locale, &current, None).1, "Check now");
        assert_eq!(
            update_status(locale, &current, Some("invalid")).1,
            "Check now"
        );
        assert_eq!(
            update_status(locale, &current, Some("0.3.5")),
            ("Up to date".into(), "")
        );
        assert_eq!(
            update_status(locale, &current, Some("0.4.0")),
            ("Version 0.4.0 is available".into(), "Install")
        );
        Ok(())
    }

    #[test]
    fn copies_only_the_displayed_diagnostic_fields() {
        let mut data = BTreeMap::from([("other", "omitted".into())]);
        data.extend(
            DETAILS
                .into_iter()
                .flat_map(|(label, value)| [(label, label.into()), (value, "Sample".into())]),
        );
        let details = plain_details(&data);
        assert_eq!(details.lines().count(), DETAILS.len());
        assert!(!details.contains("omitted"));
    }
}
