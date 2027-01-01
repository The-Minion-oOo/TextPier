use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::{bridge, locale::Locale, placement, settings::SettingsStore, tray};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Account {
    #[default]
    Main,
    Second,
}

impl Account {
    pub const ALL: [Self; 2] = [Self::Main, Self::Second];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Second => "second",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Main => 0,
            Self::Second => 1,
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|account| account.label() == label)
    }

    pub fn window(self, app: &AppHandle) -> Option<WebviewWindow> {
        app.get_webview_window(self.label())
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Self::Main => "",
            Self::Second => " (2)",
        }
    }

    pub fn profile(self, root: &Path) -> PathBuf {
        match self {
            Self::Main => root.to_owned(),
            Self::Second => root.join("profiles").join(self.label()),
        }
    }
}

#[derive(Default)]
pub struct Active(AtomicBool);

pub fn mark_active(app: &AppHandle, account: Account) {
    if let Some(active) = app.try_state::<Active>() {
        active
            .0
            .store(account == Account::Second, Ordering::Relaxed);
    }
}

pub fn active(app: &AppHandle) -> Account {
    if Account::Second.window(app).is_some()
        && app
            .try_state::<Active>()
            .is_some_and(|active| active.0.load(Ordering::Relaxed))
    {
        Account::Second
    } else {
        Account::Main
    }
}

pub fn second_enabled(app: &AppHandle) -> bool {
    app.try_state::<SettingsStore>()
        .is_some_and(|settings| settings.second_enabled())
}

static SECOND_CHANGE: Mutex<()> = Mutex::new(());

pub fn set_second(app: &AppHandle, enabled: bool, show: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Ok(_change) = SECOND_CHANGE.try_lock() else {
            return;
        };
        let succeeded = if enabled {
            open_second(&app, show).is_ok()
        } else {
            close_second(&app).is_ok()
        };
        if !succeeded {
            log::warn!("Could not change the second account window.");
            if enabled && show {
                let locale = Locale::current();
                rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Warning)
                    .set_title(locale.text("second_account"))
                    .set_description(locale.text("open_second_failed"))
                    .show();
            }
        }
    });
}

fn open_second(app: &AppHandle, show: bool) -> Result<(), Box<dyn std::error::Error>> {
    let Some(settings) = app.try_state::<SettingsStore>() else {
        return Ok(());
    };
    if Account::Second.window(app).is_none() {
        #[cfg(windows)]
        if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_some() {
            return Err(io::Error::other("A shared WebView2 profile override is active.").into());
        }
        let root = crate::storage::profile_dir(app)?;
        validate_second_profile(&root)?;
        crate::hello::reset_second(app);
        let window = crate::create_messages_window(app, Account::Second)?;
        // WebView2 creation stays off the GUI thread. Native window setup goes back to it.
        let handle = app.clone();
        let (complete, ready) = std::sync::mpsc::sync_channel(1);
        app.run_on_main_thread(move || {
            crate::hello::reset_second(&handle);
            let prepared = crate::prepare_messages_window(&window);
            if prepared.is_ok() {
                tray::watch_window(&window);
                bridge::refresh_badges(&handle);
            } else {
                let _ = window.destroy();
            }
            let _ = complete.send(prepared);
        })?;
        ready.recv()??;
    }
    settings.set_second_enabled(true);
    refresh_controls(app);
    if show {
        crate::focus_account(app, Account::Second);
    }
    Ok(())
}

fn close_second(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = Account::Second.window(app) {
        placement::save(&window);
        window.destroy()?;
        for _ in 0..24 {
            if Account::Second.window(app).is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(125));
        }
        if Account::Second.window(app).is_some() {
            return Err(io::Error::other("The second account window is still closing.").into());
        }
    }
    if let Some(settings) = app.try_state::<SettingsStore>() {
        settings.set_second_enabled(false);
    }
    mark_active(app, Account::Main);
    crate::hello::reset_second(app);
    #[cfg(windows)]
    crate::unread_fallback::reset(app, Account::Second);
    tray::set_unread(app, Account::Second, 0);
    refresh_controls(app);
    Ok(())
}

fn refresh_controls(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        #[cfg(windows)]
        crate::jump_list::refresh(&handle.config().identifier, second_enabled(&handle));
        tray::refresh_tooltip(&handle);
        crate::settings_window::refresh(&handle);
    });
}

pub fn has_second_profile(app: &AppHandle) -> bool {
    crate::storage::profile_dir(app).is_ok_and(|root| Account::Second.profile(&root).is_dir())
}

pub fn remove_second(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Ok(_change) = SECOND_CHANGE.try_lock() else {
            return;
        };
        let Some(settings) = app.get_webview_window(crate::settings_window::WINDOW) else {
            return;
        };
        let locale = Locale::current();
        let Some(store) = app.try_state::<SettingsStore>() else {
            return;
        };
        let include_backup = store.has_recovery_copy();
        let mut confirmation = locale.text("remove_second_confirm").to_owned();
        if include_backup {
            confirmation.push_str("\n\n");
            confirmation.push_str(locale.text("remove_second_backup"));
        }
        if rfd::MessageDialog::new()
            .set_parent(&settings)
            .set_title(locale.text("remove_second"))
            .set_description(confirmation)
            .set_buttons(rfd::MessageButtons::OkCancel)
            .show()
            != rfd::MessageDialogResult::Ok
        {
            return;
        }
        let result = prepare_removal(&app)
            .map_err(|_| "remove_second_failed")
            .and_then(|root| {
                finish_removal(&store, include_backup, || {
                    remove_closed_profile(&root)?;
                    #[cfg(windows)]
                    crate::notify::clear_second_history(&app);
                    Ok(())
                })
            });
        if let Err(message) = result {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(locale.text("remove_second"))
                .set_description(locale.text(message))
                .show();
        }
        refresh_controls(&app);
    });
}

fn prepare_removal(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if !crate::hello::settings_access_allowed(app) {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied).into());
    }
    let root = crate::storage::profile_dir(app)?;
    validate_second_profile(&root)?;
    close_second(app)?;
    Ok(root)
}

fn finish_removal(
    settings: &SettingsStore,
    include_backup: bool,
    remove_profile: impl FnOnce() -> io::Result<()>,
) -> Result<(), &'static str> {
    settings
        .forget_second()
        .map_err(|_| "remove_second_failed")?;
    remove_profile().map_err(|_| "remove_second_partial")?;
    if include_backup {
        settings
            .clear_recovered_second_mutes()
            .map_err(|_| "remove_second_backup_failed")?;
    }
    Ok(())
}

fn remove_closed_profile(root: &Path) -> io::Result<()> {
    // Give the closed WebView2 controller time to release its files.
    for _ in 0..12 {
        if remove_second_profile(root).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    remove_second_profile(root)
}

fn validate_second_profile(root: &Path) -> io::Result<()> {
    for path in [root.join("profiles"), Account::Second.profile(root)] {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if !metadata.is_dir() || is_redirected(&metadata) {
            return Err(io::Error::other("The second profile path is redirected."));
        }
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn is_redirected(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    metadata.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(windows))]
pub(crate) fn is_redirected(metadata: &fs::Metadata) -> bool {
    metadata.is_symlink()
}

fn remove_second_profile(root: &Path) -> io::Result<()> {
    validate_second_profile(root)?;
    match fs::remove_dir_all(Account::Second.profile(root)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_a_busy_profile_from_a_failed_backup_cleanup() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::open(dir.path().into());
        store.set_paired(Account::Second, true);
        let backup = dir.path().join("settings.json.bad");
        fs::write(&backup, "{")?;
        let busy = || Err(io::ErrorKind::PermissionDenied.into());
        assert_eq!(
            finish_removal(&store, true, busy),
            Err("remove_second_partial")
        );
        assert!(!store.is_paired(Account::Second));
        assert_eq!(
            finish_removal(&store, true, || Ok(())),
            Err("remove_second_backup_failed")
        );
        assert_eq!(fs::read_to_string(backup)?, "{");
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn skips_profile_removal_if_windows_blocks_the_settings_write() -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::open(dir.path().into());
        store.set_second_enabled(true);
        store.set_paired(Account::Second, true);
        let _held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(dir.path().join("settings.json"))?;
        store.set_second_enabled(false);
        assert_eq!(
            finish_removal(&store, false, || panic!("Profile must stay intact")),
            Err("remove_second_failed")
        );
        assert!(store.is_paired(Account::Second));
        assert!(store.unsaved());
        Ok(())
    }

    #[test]
    fn removes_only_the_second_profile() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let primary = Account::Main.profile(dir.path());
        let second = Account::Second.profile(dir.path());
        fs::create_dir_all(&second)?;
        fs::write(primary.join("main-data"), b"main")?;
        fs::write(second.join("second-data"), b"second")?;
        remove_second_profile(dir.path())?;
        assert!(!second.exists());
        assert_eq!(fs::read(primary.join("main-data"))?, b"main");
        remove_second_profile(dir.path())
    }

    #[test]
    fn refuses_to_treat_a_file_as_a_profile_directory() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let profiles = dir.path().join("profiles");
        fs::write(&profiles, b"leave this in place")?;
        assert!(remove_second_profile(dir.path()).is_err());
        assert_eq!(fs::read(profiles)?, b"leave this in place");
        Ok(())
    }
}
