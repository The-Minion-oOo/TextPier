use std::sync::Mutex;

use tauri::{AppHandle, Manager, image::Image};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayTheme {
    Light,
    Dark,
}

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

    pub fn icon(self) -> tauri::Result<Image<'static>> {
        let png = match self {
            Self::Light => include_bytes!("../icons/tray-light/32x32.png").as_slice(),
            Self::Dark => include_bytes!("../icons/tray-dark/32x32.png").as_slice(),
        };
        Image::from_bytes(png)
    }
}

pub fn install(app: &AppHandle, id: &'static str, theme: TrayTheme) {
    app.manage(Mutex::new(theme));
    let handle = app.clone();
    if cfg!(windows)
        && std::thread::Builder::new()
            .name("tray-theme".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(120));
                    let app = handle.clone();
                    if handle
                        .run_on_main_thread(move || refresh(&app, id))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .is_err()
    {
        log::warn!("Could not check for taskbar theme changes in the background.");
    }
}

pub fn refresh(app: &AppHandle, id: &str) {
    let Some(applied) = app.try_state::<Mutex<TrayTheme>>() else {
        return;
    };
    let Ok(mut applied) = applied.lock() else {
        return;
    };
    let current = TrayTheme::current();
    if current != *applied
        && let Some(tray) = app.tray_by_id(id)
    {
        match current.icon().and_then(|icon| tray.set_icon(Some(icon))) {
            Ok(()) => *applied = current,
            Err(error) => log::warn!("Could not update the tray icon: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TrayTheme;

    #[test]
    fn uses_light_only_when_windows_reports_one() {
        assert_eq!(TrayTheme::from_registry(Some(1)), TrayTheme::Light);
        for value in [Some(0), None, Some(2), Some(u32::MAX)] {
            assert_eq!(TrayTheme::from_registry(value), TrayTheme::Dark);
        }
    }

    #[test]
    fn loads_distinct_icons_for_both_themes() -> tauri::Result<()> {
        let light = TrayTheme::Light.icon()?;
        let dark = TrayTheme::Dark.icon()?;
        assert_eq!((light.width(), light.height()), (32, 32));
        assert_eq!((dark.width(), dark.height()), (32, 32));
        assert_ne!(light.rgba(), dark.rgba());
        Ok(())
    }
}
