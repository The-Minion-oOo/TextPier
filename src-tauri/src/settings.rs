use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub show_message_previews: bool,
    pub tray_hint_shown: bool,
    pub hotkey_enabled: bool,
    pub automatic_update_checks: bool,
    pub last_update_check: Option<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_message_previews: true,
            tray_hint_shown: false,
            hotkey_enabled: true,
            automatic_update_checks: true,
            last_update_check: None,
        }
    }
}

impl Settings {
    fn load(path: &Path) -> Self {
        match File::open(path).and_then(|file| {
            serde_json::from_reader(io::BufReader::new(file)).map_err(io::Error::other)
        }) {
            Ok(settings) => settings,
            Err(_) => {
                log::warn!("Could not load settings. Using defaults.");
                Self::default()
            }
        }
    }

    fn save(&self, path: &Path) -> io::Result<()> {
        let directory = path
            .parent()
            .ok_or_else(|| io::Error::other("Settings directory is missing."))?;
        fs::create_dir_all(directory)?;

        let mut temp = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer_pretty(temp.as_file_mut(), self).map_err(io::Error::other)?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|error| error.error)?;
        Ok(())
    }
}

pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsStore {
    pub fn open(directory: PathBuf) -> Self {
        let path = directory.join("settings.json");
        let current = Mutex::new(Settings::load(&path));
        Self { path, current }
    }

    pub fn show_message_previews(&self) -> bool {
        self.current
            .lock()
            .is_ok_and(|settings| settings.show_message_previews)
    }

    pub fn set_message_previews(&self, enabled: bool) {
        if let Ok(mut settings) = self.current.lock() {
            settings.show_message_previews = enabled;
            self.persist(&settings);
        }
    }

    pub fn hotkey_enabled(&self) -> bool {
        self.current
            .lock()
            .is_ok_and(|settings| settings.hotkey_enabled)
    }

    pub fn set_hotkey_enabled(&self, enabled: bool) {
        if let Ok(mut settings) = self.current.lock() {
            settings.hotkey_enabled = enabled;
            self.persist(&settings);
        }
    }

    pub fn update_preferences(&self) -> (bool, Option<u64>) {
        self.current
            .lock()
            .map(|settings| (settings.automatic_update_checks, settings.last_update_check))
            .unwrap_or_default()
    }

    pub fn set_automatic_update_checks(&self, enabled: bool) {
        if let Ok(mut settings) = self.current.lock() {
            settings.automatic_update_checks = enabled;
            self.persist(&settings);
        }
    }

    pub fn record_update_check(&self, timestamp: u64) {
        if let Ok(mut settings) = self.current.lock() {
            settings.last_update_check = Some(timestamp);
            self.persist(&settings);
        }
    }

    pub fn take_tray_hint(&self) -> bool {
        let Ok(mut settings) = self.current.lock() else {
            return false;
        };
        if settings.tray_hint_shown {
            return false;
        }

        settings.tray_hint_shown = true;
        self.persist(&settings);
        true
    }

    fn persist(&self, settings: &Settings) {
        if settings.save(&self.path).is_err() {
            log::warn!("Could not save settings.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_uses_defaults() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let settings = Settings::load(&directory.path().join("settings.json"));
        assert!(settings.show_message_previews);
        assert!(!settings.tray_hint_shown);
        assert!(settings.hotkey_enabled);
        assert!(settings.automatic_update_checks);
        assert!(settings.last_update_check.is_none());
        Ok(())
    }

    #[test]
    fn saves_settings_and_replaces_the_previous_file() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let store = SettingsStore::open(directory.path().to_path_buf());
        store.set_message_previews(false);
        store.set_hotkey_enabled(false);
        store.set_automatic_update_checks(false);
        store.record_update_check(123);
        assert!(store.take_tray_hint());
        assert!(!store.take_tray_hint());

        let reopened = SettingsStore::open(directory.path().to_path_buf());
        assert!(!reopened.show_message_previews());
        assert!(!reopened.hotkey_enabled());
        assert_eq!(reopened.update_preferences(), (false, Some(123)));
        assert!(!reopened.take_tray_hint());
        assert_eq!(fs::read_dir(directory.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn corrupt_file_uses_defaults() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        fs::write(&path, "{")?;
        assert_eq!(Settings::load(&path), Settings::default());
        Ok(())
    }

    #[test]
    fn ignores_unknown_fields_and_supplies_missing_fields() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        fs::write(
            &path,
            r#"{"show_message_previews":false,"future_setting":true}"#,
        )?;
        assert_eq!(
            Settings::load(&path),
            Settings {
                show_message_previews: false,
                ..Settings::default()
            }
        );
        Ok(())
    }
}
