use tauri::{
    AppHandle, Manager, PhysicalPosition, WebviewWindow,
    http::{Response, StatusCode, header},
};

use crate::MAIN_WINDOW;

const CSP: &str = "default-src 'none'; style-src 'self'; img-src 'self' data:; script-src 'self'";

pub fn asset_response(asset: Option<(&'static str, &'static [u8])>) -> Response<&'static [u8]> {
    let (status, kind, bytes) = asset.map_or(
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

#[cfg(windows)]
pub fn close_with_escape(window: &WebviewWindow) {
    use webview2_com::{
        AcceleratorKeyPressedEventHandler,
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

    let handler_window = window.clone();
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
                let window = handler_window.clone();
                // Close after the synchronous keyboard callback unwinds.
                tauri::async_runtime::spawn_blocking(move || {
                    if window.close().is_err() {
                        log::warn!("Could not close the local window.");
                    }
                });
                Ok(())
            }));
            let mut token = Default::default();
            // The controller owns the handler until the local webview closes.
            if unsafe {
                view.controller()
                    .add_AcceleratorKeyPressed(&handler, &mut token)
            }
            .is_err()
            {
                log::warn!("Could not register Escape for the local window.");
            }
        })
        .is_err()
    {
        log::warn!("Could not access the local webview to register Escape.");
    }
}

pub fn center_on_main_monitor(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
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
