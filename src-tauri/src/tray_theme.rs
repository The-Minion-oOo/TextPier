use std::sync::Mutex;

use tauri::{AppHandle, Manager, WebviewWindow, image::Image};

#[cfg(windows)]
pub use windows::{refresh_thumbbars, uninstall};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayTheme {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Appearance {
    theme: TrayTheme,
    unread: bool,
}

const ICON_SIZE: usize = 32;
const DOT_CENTER: usize = 26;
const DOT_RADIUS: usize = 4;
const RING_RADIUS: usize = DOT_RADIUS + 1;
const RED: [u8; 4] = [199, 30, 55, 255];

impl TrayTheme {
    fn from_registry(value: Option<u32>) -> Self {
        match value {
            Some(1) => Self::Light,
            _ => Self::Dark,
        }
    }

    #[cfg(windows)]
    pub fn current() -> Self {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};

        let value = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|key| key.get_value("SystemUsesLightTheme"))
            .ok();
        Self::from_registry(value)
    }

    #[cfg(not(windows))]
    pub fn current() -> Self {
        Self::from_registry(None)
    }

    pub fn icon(self, unread: bool) -> tauri::Result<Image<'static>> {
        let png = match self {
            Self::Light => include_bytes!("../icons/tray-light/32x32.png").as_slice(),
            Self::Dark => include_bytes!("../icons/tray-dark/32x32.png").as_slice(),
        };
        let icon = Image::from_bytes(png)?;
        if !unread {
            return Ok(icon);
        }
        let ring = match self {
            Self::Light => [15, 20, 24, 255],
            Self::Dark => [244, 245, 246, 255],
        };
        let pixels = unread_icon(icon.rgba(), ring);
        Ok(Image::new_owned(pixels, icon.width(), icon.height()))
    }
}

fn unread_icon(base: &[u8], ring: [u8; 4]) -> Vec<u8> {
    let mut pixels = base.to_vec();
    let (texels, _) = pixels.as_chunks_mut::<4>();
    for (index, pixel) in texels.iter_mut().take(ICON_SIZE * ICON_SIZE).enumerate() {
        let dx = (index % ICON_SIZE).abs_diff(DOT_CENTER);
        let dy = (index / ICON_SIZE).abs_diff(DOT_CENTER);
        let distance = dx * dx + dy * dy;
        if distance <= RING_RADIUS * RING_RADIUS {
            *pixel = if distance <= DOT_RADIUS * DOT_RADIUS {
                RED
            } else {
                ring
            };
        }
    }
    pixels
}

pub fn install(window: &WebviewWindow, id: &'static str, theme: TrayTheme) {
    let app = window.app_handle();
    app.manage(Mutex::new(Appearance {
        theme,
        unread: false,
    }));
    #[cfg(windows)]
    if !windows::install(window, id) {
        log::warn!("Could not listen for taskbar theme changes.");
    }

    let handle = app.clone();
    if cfg!(windows)
        && std::thread::Builder::new()
            .name("tray-theme".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    if queue_refresh(&handle, id).is_err() {
                        break;
                    }
                }
            })
            .is_err()
    {
        log::warn!("Could not check for taskbar theme changes in the background.");
    }
}

pub fn watch_secondary(window: &WebviewWindow, id: &'static str) {
    #[cfg(windows)]
    if !windows::install(window, id) {
        log::warn!("Could not listen for second window changes.");
    }
    #[cfg(not(windows))]
    let _ = (window, id);
}

pub fn queue_refresh(app: &AppHandle, id: &'static str) -> tauri::Result<()> {
    let handle = app.clone();
    app.run_on_main_thread(move || refresh(&handle, id))
}

pub fn refresh(app: &AppHandle, id: &str) {
    let Some(applied) = app.try_state::<Mutex<Appearance>>() else {
        return;
    };
    let Ok(mut applied) = applied.lock() else {
        return;
    };
    let current = Appearance {
        theme: TrayTheme::current(),
        unread: crate::tray::has_unread(app),
    };
    if current != *applied
        && let Some(tray) = app.tray_by_id(id)
    {
        match current
            .theme
            .icon(current.unread)
            .and_then(|icon| tray.set_icon(Some(icon)))
        {
            Ok(()) => *applied = current,
            Err(_) => log::warn!("Could not update the tray icon."),
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::rc::Rc;

    use tauri::{AppHandle, Manager, WebviewWindow};
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::RemoteDesktop::{
            NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
            WTSUnRegisterSessionNotification,
        },
        UI::{
            Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                SC_MINIMIZE, SIZE_MINIMIZED, WM_COMMAND, WM_DPICHANGED, WM_NCDESTROY,
                WM_SETTINGCHANGE, WM_SHOWWINDOW, WM_SIZE, WM_SYSCOMMAND, WM_WTSSESSION_CHANGE,
                WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
            },
        },
    };

    use crate::{accounts::Account, hello, settings::SettingsStore, thumbbar};

    const SUBCLASS_ID: usize = 1;

    struct Listener {
        app: AppHandle,
        account: Account,
        tray_id: &'static str,
        session_registered: bool,
        thumbbar: Rc<thumbbar::Native>,
    }

    pub fn install(window: &WebviewWindow, tray_id: &'static str) -> bool {
        let (Ok(hwnd), Some(account)) = (window.hwnd(), Account::from_label(window.label())) else {
            return false;
        };
        // Subscribe only to the Windows session that owns this window.
        let session_registered = account == Account::Main
            && unsafe { WTSRegisterSessionNotification(hwnd.0, NOTIFY_FOR_THIS_SESSION) } != 0;
        if account == Account::Main && !session_registered {
            log::warn!("Could not register for Windows session changes.");
        }
        thumbbar::button_created_message();
        let listener = Box::into_raw(Box::new(Listener {
            app: window.app_handle().clone(),
            account,
            tray_id,
            session_registered,
            thumbbar: Rc::new(thumbbar::Native::default()),
        }));
        // Setup runs on the window's thread. The subclass owns this pointer on success.
        if unsafe { SetWindowSubclass(hwnd.0, Some(on_message), SUBCLASS_ID, listener as usize) }
            == 0
        {
            // The subclass did not take ownership.
            drop(unsafe { Box::from_raw(listener) });
            if session_registered {
                let _ = unsafe { WTSUnRegisterSessionNotification(hwnd.0) };
            }
            return false;
        }
        true
    }

    pub fn uninstall(window: &WebviewWindow) {
        let Ok(hwnd) = window.hwnd() else { return };
        let mut data = 0;
        // The exit event runs on the same thread that installed the subclass.
        if unsafe { GetWindowSubclass(hwnd.0, Some(on_message), SUBCLASS_ID, &mut data) } != 0 {
            remove(hwnd.0, SUBCLASS_ID, data);
        }
    }

    fn remove(hwnd: HWND, id: usize, data: usize) {
        // After successful removal, the subclass can no longer use its reference data.
        if unsafe { RemoveWindowSubclass(hwnd, Some(on_message), id) } != 0 {
            let listener = unsafe { Box::from_raw(data as *mut Listener) };
            if listener.session_registered {
                let _ = unsafe { WTSUnRegisterSessionNotification(hwnd) };
            }
        }
    }

    pub fn refresh_thumbbars(app: &AppHandle) {
        for account in Account::ALL {
            let Some(hwnd) = account.window(app).and_then(|window| window.hwnd().ok()) else {
                continue;
            };
            let mut data = 0;
            // Refreshes run on the thread that owns the subclass and its reference data.
            if unsafe { GetWindowSubclass(hwnd.0, Some(on_message), SUBCLASS_ID, &mut data) } != 0 {
                let native = Rc::clone(unsafe { &(*(data as *const Listener)).thumbbar });
                native.refresh(app, account, hwnd);
            }
        }
    }

    fn should_hide_on_session_change(event: WPARAM, enabled: bool) -> bool {
        enabled && event == WTS_SESSION_LOCK as WPARAM
    }

    unsafe extern "system" fn on_message(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        id: usize,
        data: usize,
    ) -> LRESULT {
        if message == WM_NCDESTROY {
            remove(hwnd, id, data);
        } else if message == thumbbar::button_created_message() && message != 0 {
            let listener = unsafe { &*(data as *const Listener) };
            let native = Rc::clone(&listener.thumbbar);
            let app = listener.app.clone();
            native.taskbar_created(
                &app,
                listener.account,
                windows::Win32::Foundation::HWND(hwnd),
            );
        } else if message == WM_COMMAND
            && let Some(click) = thumbbar::clicked(wparam)
        {
            let listener = unsafe { &*(data as *const Listener) };
            let app = listener.app.clone();
            let account = listener.account;
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || thumbbar::run(&handle, account, click));
            return 0;
        } else if message == WM_SYSCOMMAND && (wparam & 0xfff0) == SC_MINIMIZE as WPARAM {
            // A hidden window cannot be restored without going through the lock.
            let listener = unsafe { &*(data as *const Listener) };
            let app = &listener.app;
            if app
                .try_state::<SettingsStore>()
                .is_some_and(|settings| settings.hello_lock().enabled())
                && let Some(window) = listener.account.window(app)
                && window.hide().is_ok()
            {
                hello::observe_hidden(&window);
                return 0;
            }
        } else if message == WM_SHOWWINDOW && wparam == 0 {
            let listener = unsafe { &*(data as *const Listener) };
            if let Some(window) = listener.account.window(&listener.app) {
                crate::find::close(&window);
            }
        } else if message == WM_SIZE && wparam == SIZE_MINIMIZED as WPARAM {
            let listener = unsafe { &*(data as *const Listener) };
            let app = &listener.app;
            if let Some(window) = listener.account.window(app) {
                crate::find::close(&window);
                if app
                    .try_state::<SettingsStore>()
                    .is_some_and(|settings| settings.hello_lock().enabled())
                {
                    hello::observe_hidden(&window);
                    let _ = app.run_on_main_thread(move || {
                        // A quick restore must not leave a locked window on screen.
                        if (matches!(window.is_minimized(), Ok(true)) || hello::is_locked(&window))
                            && window.hide().is_ok()
                        {
                            hello::observe_hidden(&window);
                        }
                    });
                }
            }
        } else if message == WM_WTSSESSION_CHANGE {
            // The window thread retains the subclass data until removal.
            let listener = unsafe { &*(data as *const Listener) };
            let app = listener.app.clone();
            if listener.session_registered
                && (wparam == WTS_SESSION_LOCK as WPARAM || wparam == WTS_SESSION_UNLOCK as WPARAM)
            {
                hello::session_changed(&app, wparam == WTS_SESSION_LOCK as WPARAM);
            }
            let enabled = app
                .try_state::<SettingsStore>()
                .is_some_and(|settings| settings.hide_on_lock());
            if listener.session_registered && should_hide_on_session_change(wparam, enabled) {
                for window in Account::ALL
                    .into_iter()
                    .filter_map(|account| account.window(&app))
                {
                    if window.hide().is_ok() {
                        hello::observe_hidden(&window);
                    } else {
                        log::warn!("Could not hide a window when Windows locked.");
                    }
                }
            }
        } else if message == WM_DPICHANGED
            || (message == WM_SETTINGCHANGE && unsafe { is_color_change(lparam) })
        {
            // The subclass keeps this data valid until removal on the window thread.
            let listener = unsafe { &*(data as *const Listener) };
            let app = listener.app.clone();
            let tray_id = listener.tray_id;
            let account = listener.account;
            // Let Tao update the window's app theme before reading it for the title bar.
            let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                super::refresh(&handle, tray_id);
                refresh_thumbbars(&handle);
                if let Some(window) = account.window(&handle) {
                    crate::window_frame::apply(&window);
                }
            });
            return result;
        }
        // Forward the message so Windows and the webview can also handle it.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }

    unsafe fn is_color_change(lparam: LPARAM) -> bool {
        let name = lparam as *const u16;
        !name.is_null()
            && "ImmersiveColorSet\0"
                .encode_utf16()
                .enumerate()
                // WM_SETTINGCHANGE supplies a null-terminated string. Stop at the first mismatch.
                .all(|(index, unit)| unsafe { name.add(index).read() == unit })
    }

    #[cfg(test)]
    mod tests {
        use super::{is_color_change, should_hide_on_session_change};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            WTS_SESSION_LOCK, WTS_SESSION_LOGOFF, WTS_SESSION_UNLOCK,
        };

        #[test]
        fn recognizes_only_the_color_setting() {
            assert!(!unsafe { is_color_change(0) });
            for name in [
                "ImmersiveColorSet",
                "ImmersiveColorSetExtra",
                "Immersive",
                "Policy",
                "",
            ] {
                let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
                assert_eq!(
                    unsafe { is_color_change(wide.as_ptr() as isize) },
                    name == "ImmersiveColorSet"
                );
            }
        }

        #[test]
        fn hides_on_lock_only_when_enabled() {
            assert!(should_hide_on_session_change(
                WTS_SESSION_LOCK as usize,
                true
            ));
            assert!(!should_hide_on_session_change(
                WTS_SESSION_LOCK as usize,
                false
            ));
            assert!(!should_hide_on_session_change(
                WTS_SESSION_UNLOCK as usize,
                true
            ));
            assert!(!should_hide_on_session_change(
                WTS_SESSION_LOGOFF as usize,
                true
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DOT_CENTER, DOT_RADIUS, ICON_SIZE, RED, RING_RADIUS, TrayTheme};

    #[test]
    fn uses_light_only_when_windows_reports_one() {
        assert_eq!(TrayTheme::from_registry(Some(1)), TrayTheme::Light);
        for value in [Some(0), None, Some(2), Some(u32::MAX)] {
            assert_eq!(TrayTheme::from_registry(value), TrayTheme::Dark);
        }
    }

    #[test]
    fn loads_distinct_icons_for_both_themes() -> tauri::Result<()> {
        let light = TrayTheme::Light.icon(false)?;
        let dark = TrayTheme::Dark.icon(false)?;
        assert_eq!((light.width(), light.height()), (32, 32));
        assert_eq!((dark.width(), dark.height()), (32, 32));
        assert_ne!(light.rgba(), dark.rgba());
        Ok(())
    }

    #[test]
    fn paints_a_bottom_right_dot_and_ring_without_changing_the_corners() -> tauri::Result<()> {
        let offset = |x, y| (y * ICON_SIZE + x) * 4;
        for (theme, ring) in [
            (TrayTheme::Light, [15, 20, 24, 255]),
            (TrayTheme::Dark, [244, 245, 246, 255]),
        ] {
            let plain = theme.icon(false)?;
            let marked = theme.icon(true)?;
            let center = offset(DOT_CENTER, DOT_CENTER);
            let inside = offset(DOT_CENTER + DOT_RADIUS, DOT_CENTER);
            let outer = offset(DOT_CENTER + RING_RADIUS, DOT_CENTER);
            assert_eq!(&marked.rgba()[center..center + 4], &RED);
            assert_eq!(&marked.rgba()[inside..inside + 4], &RED);
            assert_eq!(&marked.rgba()[outer..outer + 4], &ring);
            for (x, y) in [(0, 0), (31, 0), (0, 31), (31, 31)] {
                let i = offset(x, y);
                assert_eq!(marked.rgba()[i + 3], 0);
                assert_eq!(marked.rgba()[i + 3], plain.rgba()[i + 3]);
            }
            assert_eq!(
                &marked.rgba()[..offset(0, 21)],
                &plain.rgba()[..offset(0, 21)]
            );
        }
        Ok(())
    }
}
