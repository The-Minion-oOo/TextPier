#[cfg(windows)]
pub use windows::{apply, supports_mica, windows_build};

#[cfg(not(windows))]
pub fn supports_mica() -> bool {
    false
}

#[cfg(not(windows))]
pub fn apply(_window: &tauri::WebviewWindow) {}

#[cfg(windows)]
mod windows {
    use std::sync::{LazyLock, Once};

    use tauri::{Manager, Theme, WebviewWindow};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DwmSetWindowAttribute,
    };
    use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

    use crate::settings::SettingsStore;

    const WINDOWS_11_22H2: u32 = 22_621;

    static BUILD: LazyLock<u32> = LazyLock::new(|| {
        let build = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber"))
            .ok()
            .and_then(|value| value.parse().ok());
        if build.is_none() {
            log::warn!("Could not determine Windows title bar support.");
        }
        build.unwrap_or_default()
    });

    fn backdrop(build: u32, mica: bool) -> Option<i32> {
        (build >= WINDOWS_11_22H2).then_some(if mica { DWMSBT_MAINWINDOW } else { DWMSBT_NONE })
    }

    pub fn supports_mica() -> bool {
        backdrop(*BUILD, true).is_some()
    }

    pub fn windows_build() -> u32 {
        *BUILD
    }

    pub fn apply(window: &WebviewWindow) {
        static FAILED: Once = Once::new();

        let mica = window
            .try_state::<SettingsStore>()
            .is_none_or(|settings| settings.mica_title_bar());
        let Some(backdrop) = backdrop(*BUILD, mica) else {
            return;
        };
        let (Ok(hwnd), Ok(theme)) = (window.hwnd(), window.theme()) else {
            FAILED.call_once(|| log::warn!("Could not read the native window frame."));
            return;
        };
        let dark = i32::from(theme == Theme::Dark);
        let size = size_of::<i32>() as u32;
        // Both attributes take a 32-bit value. The window and its webview stay opaque.
        let result = unsafe {
            let theme_result = DwmSetWindowAttribute(
                hwnd.0,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&raw const dark).cast(),
                size,
            );
            if theme_result < 0 {
                theme_result
            } else {
                DwmSetWindowAttribute(
                    hwnd.0,
                    DWMWA_SYSTEMBACKDROP_TYPE as u32,
                    (&raw const backdrop).cast(),
                    size,
                )
            }
        };
        if result < 0 {
            FAILED.call_once(|| log::warn!("Could not update the native title bar: {result:#x}"));
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn chooses_mica_only_on_supported_windows_builds() {
            for build in [0, 19_045, 22_000, 22_620] {
                assert_eq!(backdrop(build, true), None);
                assert_eq!(backdrop(build, false), None);
            }
            for build in [22_621, 26_100, u32::MAX] {
                assert_eq!(backdrop(build, true), Some(DWMSBT_MAINWINDOW));
                assert_eq!(backdrop(build, false), Some(DWMSBT_NONE));
            }
        }
    }
}
