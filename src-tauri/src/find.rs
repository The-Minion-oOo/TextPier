use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, WebviewWindow};

#[derive(Default)]
pub struct Support {
    available: AtomicBool,
    #[cfg(windows)]
    sessions: [std::sync::Arc<std::sync::Mutex<native::Session>>; 2],
}

pub fn supported(app: &AppHandle) -> bool {
    app.try_state::<Support>()
        .is_some_and(|support| support.available.load(Ordering::Relaxed))
}

#[cfg(not(windows))]
pub fn install(_: &WebviewWindow) {}

#[cfg(not(windows))]
pub fn close(_: &WebviewWindow) {}

#[cfg(windows)]
pub use native::{close, install, open};

#[cfg(windows)]
mod native {
    use std::sync::{Arc, Mutex, Once};

    use tauri::{async_runtime, webview::PlatformWebview};
    use webview2_com::{
        AcceleratorKeyPressedEventHandler, FindStartCompletedHandler,
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, ICoreWebView2_28,
            ICoreWebView2AcceleratorKeyPressedEventArgs2, ICoreWebView2Environment15,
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
    use crate::accounts::Account;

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

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum KeyRoute {
        Handle(FindAction),
        Page,
        PageWithoutBrowserShortcut,
    }

    fn key_route(
        key: u32,
        control: bool,
        shift: bool,
        alt: bool,
        system: bool,
        open: bool,
    ) -> KeyRoute {
        use KeyRoute::{Handle, Page, PageWithoutBrowserShortcut};

        if alt || system {
            return Page;
        }
        match (key, control, shift, open) {
            (F, true, false, _) => Handle(FindAction::Open),
            (F3, false, false, true) => Handle(FindAction::Next),
            (F3, false, true, true) => Handle(FindAction::Previous),
            (F3, false, _, false) => PageWithoutBrowserShortcut,
            (ESCAPE, false, false, true) => Handle(FindAction::Close),
            _ => Page,
        }
    }

    #[derive(Default)]
    pub(super) struct Session {
        start_id: u64,
        starting: bool,
        open: bool,
    }

    impl Session {
        fn start(&mut self) -> u64 {
            self.start_id = self.start_id.wrapping_add(1);
            self.starting = true;
            self.start_id
        }

        fn accepted(&mut self, start_id: u64) {
            if self.start_id == start_id && self.starting {
                self.open = true;
            }
        }

        fn complete(&mut self, start_id: u64, success: bool) {
            if self.start_id == start_id {
                self.starting = false;
                self.open = success;
            }
        }

        fn close(&mut self) -> bool {
            let needs_stop = self.starting || self.open;
            self.start_id = self.start_id.wrapping_add(1);
            self.starting = false;
            self.open = false;
            needs_stop
        }
    }

    fn session(window: &WebviewWindow) -> Option<Arc<Mutex<Session>>> {
        let account = Account::from_label(window.label())?;
        let support = window.try_state::<Support>()?;
        Some(Arc::clone(&support.sessions[account.index()]))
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
        let Some(session) = session(window) else {
            return;
        };
        if let Ok(mut state) = session.lock() {
            state.close();
        }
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
                            let route = key_route(
                                key,
                                held(VK_CONTROL),
                                held(VK_SHIFT),
                                held(VK_MENU),
                                held(VK_LWIN) || held(VK_RWIN),
                                session.lock().is_ok_and(|state| state.open),
                            );
                            match route {
                                KeyRoute::Handle(action) => {
                                    args.SetHandled(true)?;
                                    args.PhysicalKeyStatus(&mut physical)?;
                                    if !physical.WasKeyDown.as_bool()
                                        || matches!(action, FindAction::Next | FindAction::Previous)
                                    {
                                        let _ = send.try_send(action);
                                    }
                                }
                                KeyRoute::PageWithoutBrowserShortcut => {
                                    // Let the page receive F3 without reopening the browser's Find bar.
                                    if let Ok(event) =
                                        args.cast::<ICoreWebView2AcceleratorKeyPressedEventArgs2>()
                                    {
                                        event.SetIsBrowserAcceleratorKeyEnabled(false)?;
                                    }
                                }
                                KeyRoute::Page => {}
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
                    support.available.store(true, Ordering::Relaxed);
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

    pub fn close(window: &WebviewWindow) {
        let Some(session) = session(window) else {
            return;
        };
        let needs_stop = session.lock().is_ok_and(|mut state| state.close());
        if needs_stop
            && window
                .with_webview(|view| {
                    if windows_find(&view)
                        .and_then(|find| unsafe { find.Stop() })
                        .is_err()
                    {
                        log::warn!("Could not close Find in conversation.");
                    }
                })
                .is_err()
        {
            log::warn!("Could not access the Messages webview to close Find in conversation.");
        }
    }

    fn perform(window: &WebviewWindow, action: FindAction) {
        if !crate::hello::allows_window_mode(window) {
            return;
        }
        if action == FindAction::Close {
            close(window);
            return;
        }
        let Some(session) = session(window) else {
            return;
        };
        if action != FindAction::Open && !session.lock().is_ok_and(|state| state.open) {
            return;
        }

        if window
            .with_webview(move |view| {
                let result = windows_find(&view).and_then(|find| unsafe {
                    match action {
                        FindAction::Open => start(&view, &find, &session),
                        FindAction::Next => find.FindNext(),
                        FindAction::Previous => find.FindPrevious(),
                        FindAction::Close => Ok(()),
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

    fn start(
        view: &PlatformWebview,
        find: &ICoreWebView2Find,
        session: &Arc<Mutex<Session>>,
    ) -> windows::core::Result<()> {
        // WebView2 opens its default bar for an empty term. It owns the user's input.
        let options = unsafe {
            let options = view
                .environment()
                .cast::<ICoreWebView2Environment15>()?
                .CreateFindOptions()?;
            options.SetFindTerm(w!(""))?;
            options
        };
        let Ok(start_id) = session.lock().map(|mut state| state.start()) else {
            return Ok(());
        };
        let current = Arc::clone(session);
        let completed = FindStartCompletedHandler::create(Box::new(move |status| {
            if let Ok(mut state) = current.lock() {
                state.complete(start_id, status.is_ok());
            }
            if status.is_err() {
                log::warn!("WebView2 could not start Find in conversation.");
            }
            Ok(())
        }));
        let result = unsafe { find.Start(&options, &completed) };
        if let Ok(mut state) = session.lock() {
            if result.is_ok() {
                // An empty search can display the bar before reporting completion.
                state.accepted(start_id);
            } else {
                state.complete(start_id, false);
            }
        }
        result
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn routes_find_shortcuts_only_when_open() {
            for open in [false, true] {
                assert_eq!(
                    key_route(F, true, false, false, false, open),
                    KeyRoute::Handle(FindAction::Open)
                );
            }
            assert_eq!(
                key_route(F3, false, false, false, false, true),
                KeyRoute::Handle(FindAction::Next)
            );
            assert_eq!(
                key_route(F3, false, true, false, false, true),
                KeyRoute::Handle(FindAction::Previous)
            );
            assert_eq!(
                key_route(ESCAPE, false, false, false, false, true),
                KeyRoute::Handle(FindAction::Close)
            );
            assert_eq!(
                key_route(ESCAPE, false, false, false, false, false),
                KeyRoute::Page
            );
            for shift in [false, true] {
                assert_eq!(
                    key_route(F3, false, shift, false, false, false),
                    KeyRoute::PageWithoutBrowserShortcut
                );
            }
        }

        #[test]
        fn tracks_successful_starts_and_ignores_completion_after_close() {
            let mut session = Session::default();
            let failed = session.start();
            assert!(!session.open);
            session.complete(failed, false);
            assert!(!session.open);

            let successful = session.start();
            session.accepted(successful);
            assert!(session.open);
            session.complete(successful, true);
            assert!(session.open);
            assert!(session.close());
            assert!(!session.open);
            assert!(!session.close());

            let stale = session.start();
            assert!(session.close());
            session.complete(stale, true);
            assert!(!session.open);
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
                for open in [false, true] {
                    assert_eq!(
                        key_route(key, control, shift, alt, system, open),
                        KeyRoute::Page
                    );
                }
            }
        }
    }
}
