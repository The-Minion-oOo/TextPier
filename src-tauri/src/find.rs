use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, WebviewWindow};

#[derive(Default)]
pub struct Support(AtomicBool);

pub fn supported(app: &AppHandle) -> bool {
    app.try_state::<Support>()
        .is_some_and(|support| support.0.load(Ordering::Relaxed))
}

#[cfg(not(windows))]
pub fn install(_: &WebviewWindow) {}

#[cfg(windows)]
pub use native::{install, open};

#[cfg(windows)]
mod native {
    use std::sync::Once;

    use tauri::{async_runtime, webview::PlatformWebview};
    use webview2_com::{
        AcceleratorKeyPressedEventHandler, FindStartCompletedHandler,
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, ICoreWebView2_28, ICoreWebView2Environment15,
            ICoreWebView2Find,
        },
    };
    use windows::core::{Interface, w};
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::{
            GetKeyState, VK_CONTROL, VK_ESCAPE, VK_F3, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
        },
        WindowsAndMessaging::GetForegroundWindow,
    };

    use super::{Manager, Ordering, Support, WebviewWindow};

    const F: u32 = b'F' as u32;
    const F3: u32 = VK_F3 as u32;
    const ESCAPE: u32 = VK_ESCAPE as u32;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum FindAction {
        Open,
        Next,
        Previous,
        Close,
    }

    fn key_action(
        key: u32,
        control: bool,
        shift: bool,
        alt: bool,
        system: bool,
    ) -> Option<FindAction> {
        if alt || system {
            return None;
        }
        match (key, control, shift) {
            (F, true, false) => Some(FindAction::Open),
            (F3, false, false) => Some(FindAction::Next),
            (F3, false, true) => Some(FindAction::Previous),
            (ESCAPE, false, false) => Some(FindAction::Close),
            _ => None,
        }
    }

    fn windows_find(view: &PlatformWebview) -> windows::core::Result<ICoreWebView2Find> {
        // Access the controller and its interfaces on the webview's owning thread.
        unsafe {
            view.controller()
                .CoreWebView2()?
                .cast::<ICoreWebView2_28>()?
                .Find()
        }
    }

    fn unavailable() {
        static LOGGED: Once = Once::new();
        LOGGED.call_once(|| {
            log::info!("Find in conversation is unavailable in this WebView2 runtime.")
        });
    }

    pub fn install(window: &WebviewWindow) {
        let handler_window = window.clone();
        let Ok(hwnd) = window.hwnd().map(|handle| handle.0 as usize) else {
            log::warn!("Could not get the Messages window for Find in conversation.");
            return;
        };

        if window
            .with_webview(move |view| {
                if windows_find(&view).is_err()
                    || view
                        .environment()
                        .cast::<ICoreWebView2Environment15>()
                        .is_err()
                {
                    unavailable();
                    return;
                }

                let (send, mut actions) = async_runtime::channel(16);
                let handler =
                    AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else {
                            return Ok(());
                        };
                        let mut key = 0;
                        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                        let mut physical = Default::default();
                        // The controller provides event args on its owning thread.
                        unsafe {
                            args.VirtualKey(&mut key)?;
                            if !matches!(key, F | F3 | ESCAPE)
                                || GetForegroundWindow() as usize != hwnd
                            {
                                return Ok(());
                            }
                            args.KeyEventKind(&mut kind)?;
                            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
                                return Ok(());
                            }

                            let held = |key| GetKeyState(i32::from(key)) < 0;
                            if let Some(action) = key_action(
                                key,
                                held(VK_CONTROL),
                                held(VK_SHIFT),
                                held(VK_MENU),
                                held(VK_LWIN) || held(VK_RWIN),
                            ) {
                                args.SetHandled(true)?;
                                args.PhysicalKeyStatus(&mut physical)?;
                                if !physical.WasKeyDown.as_bool()
                                    || matches!(action, FindAction::Next | FindAction::Previous)
                                {
                                    let _ = send.try_send(action);
                                }
                            }
                        }
                        Ok(())
                    }));
                let mut token = Default::default();
                // The controller owns the handler and closes the queue when the webview closes.
                if unsafe {
                    view.controller()
                        .add_AcceleratorKeyPressed(&handler, &mut token)
                }
                .is_err()
                {
                    log::warn!("Could not register Find in conversation shortcuts.");
                    return;
                }
                if let Some(support) = handler_window.try_state::<Support>() {
                    support.0.store(true, Ordering::Relaxed);
                }
                async_runtime::spawn(async move {
                    while let Some(action) = actions.recv().await {
                        let window = handler_window.clone();
                        // WebView2 cannot call into the browser from the synchronous key callback.
                        if handler_window
                            .run_on_main_thread(move || {
                                if matches!(window.is_focused(), Ok(true)) {
                                    perform(&window, action);
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                });
            })
            .is_err()
        {
            log::warn!("Could not access the Messages webview to register Find in conversation.");
        }
    }

    pub fn open(window: &WebviewWindow) {
        perform(window, FindAction::Open);
    }

    fn perform(window: &WebviewWindow, action: FindAction) {
        if !crate::hello::allows_window_mode(window) {
            return;
        }
        if window
            .with_webview(move |view| {
                let result = windows_find(&view).and_then(|find| unsafe {
                    match action {
                        FindAction::Open => {
                            let options = view
                                .environment()
                                .cast::<ICoreWebView2Environment15>()?
                                .CreateFindOptions()?;
                            // WebView2 opens its default bar for an empty term. It owns the user's input.
                            options.SetFindTerm(w!(""))?;
                            let completed = FindStartCompletedHandler::create(Box::new(|status| {
                                if status.is_err() {
                                    log::warn!("WebView2 could not start Find in conversation.");
                                }
                                Ok(())
                            }));
                            find.Start(&options, &completed)
                        }
                        FindAction::Next => find.FindNext(),
                        FindAction::Previous => find.FindPrevious(),
                        FindAction::Close => find.Stop(),
                    }
                });
                if result.is_err() {
                    log::warn!("Could not run Find in conversation.");
                }
            })
            .is_err()
        {
            log::warn!("Could not access the Messages webview for Find in conversation.");
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn routes_find_shortcuts() {
            assert_eq!(
                key_action(F, true, false, false, false),
                Some(FindAction::Open)
            );
            assert_eq!(
                key_action(F3, false, false, false, false),
                Some(FindAction::Next)
            );
            assert_eq!(
                key_action(F3, false, true, false, false),
                Some(FindAction::Previous)
            );
            assert_eq!(
                key_action(ESCAPE, false, false, false, false),
                Some(FindAction::Close)
            );
        }

        #[test]
        fn leaves_other_keys_and_modifiers_to_the_webview() {
            for (key, control, shift, alt, system) in [
                (F, false, false, false, false),
                (F, true, true, false, false),
                (F, true, false, true, false),
                (F, true, false, false, true),
                (F3, true, false, false, false),
                (F3, false, false, true, false),
                (ESCAPE, false, true, false, false),
                (b'C' as u32, true, false, false, false),
                (b'P' as u32, true, false, false, false),
            ] {
                assert_eq!(key_action(key, control, shift, alt, system), None);
            }
        }
    }
}
