#[cfg(windows)]
pub use windows::{apply, apply_tinted, supports_mica, windows_build};

#[cfg(not(windows))]
pub fn supports_mica() -> bool {
    false
}

#[cfg(not(windows))]
pub fn apply(_window: &tauri::WebviewWindow) {}

#[cfg(not(windows))]
pub fn apply_tinted(_window: &tauri::WebviewWindow) {}

#[cfg(windows)]
mod windows {
    use std::sync::{LazyLock, Once};

    use tauri::{Manager, Theme, WebviewWindow};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT,
        DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
    };
    use windows_sys::Win32::UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
    };
    use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

    use crate::settings::SettingsStore;

    const WINDOWS_11: u32 = 22_000;
    const WINDOWS_11_22H2: u32 = 22_621;
    // Title bar colors as 0x00BBGGRR. They match --caption in settings.css.
    const LIGHT_CAPTION: u32 = 0x00F6_E3D5;
    const DARK_CAPTION: u32 = 0x0048_2A1D;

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

    fn high_contrast() -> bool {
        let mut info = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        // Windows writes the flags to a structure of the size given.
        let read = unsafe {
            SystemParametersInfoW(SPI_GETHIGHCONTRAST, info.cbSize, (&raw mut info).cast(), 0)
        };
        read != 0 && info.dwFlags & HCF_HIGHCONTRASTON != 0
    }

    fn caption(theme: Theme, high_contrast: bool) -> u32 {
        match theme {
            _ if high_contrast => DWMWA_COLOR_DEFAULT,
            Theme::Dark => DARK_CAPTION,
            _ => LIGHT_CAPTION,
        }
    }

    /// Matches the title bar to the Settings page. Windows 10 keeps its own color.
    pub fn apply_tinted(window: &WebviewWindow) {
        apply(window);
        if *BUILD < WINDOWS_11 {
            return;
        }
        let (Ok(hwnd), Ok(theme)) = (window.hwnd(), window.theme()) else {
            return;
        };
        let color = caption(theme, high_contrast());
        // The attribute takes one 32-bit color.
        let result = unsafe {
            DwmSetWindowAttribute(
                hwnd.0,
                DWMWA_CAPTION_COLOR as u32,
                (&raw const color).cast(),
                size_of::<u32>() as u32,
            )
        };
        if result < 0 {
            log::warn!("Could not color the Settings title bar: {result:#x}");
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn high_contrast_keeps_the_windows_title_bar_color() {
            assert_eq!(caption(Theme::Light, false), LIGHT_CAPTION);
            assert_eq!(caption(Theme::Dark, false), DARK_CAPTION);
            for theme in [Theme::Light, Theme::Dark] {
                assert_eq!(caption(theme, true), DWMWA_COLOR_DEFAULT);
            }
        }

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
