use std::{
    fs, io,
    path::{Path, PathBuf},
};

use tauri::{AppHandle, Manager};

#[derive(Debug, Default)]
pub struct Storage {
    portable: Option<PathBuf>,
}

impl Storage {
    pub fn detect(exe: &Path) -> io::Result<Self> {
        let Some(parent) = exe.parent() else {
            return Ok(Self::default());
        };
        match fs::metadata(parent.join("portable.txt")) {
            Ok(marker) if marker.is_file() => Ok(Self {
                portable: Some(parent.join("data")),
            }),
            Ok(_) => Ok(Self::default()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub fn portable_log_dir(&self) -> Option<PathBuf> {
        self.portable_root().map(|root| root.join("logs"))
    }

    pub fn portable_root(&self) -> Option<&Path> {
        self.portable.as_deref()
    }
}

pub fn is_portable(app: &AppHandle) -> bool {
    app.try_state::<Storage>()
        .is_some_and(|storage| storage.portable_root().is_some())
}

pub fn settings_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    resolve(app, || app.path().app_config_dir())
}

pub fn log_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    app.try_state::<Storage>()
        .and_then(|storage| storage.portable_log_dir())
        .map_or_else(|| app.path().app_log_dir(), Ok)
}

pub fn profile_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    resolve(app, || app.path().app_local_data_dir())
}

pub fn local_window_profile(app: &AppHandle, window: &str) -> tauri::Result<PathBuf> {
    Ok(profile_dir(app)?.join(local_window_folder(window)))
}

/// Deletes the browser profile of the separate About window in v0.5.8 and earlier.
pub fn remove_old_about_profile(app: &AppHandle) {
    let Ok(folder) = local_window_profile(app, "about") else {
        return;
    };
    tauri::async_runtime::spawn_blocking(move || match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            log::warn!("Could not delete the previous About window's profile.");
        }
        _ => {}
    });
}

fn local_window_folder(window: &str) -> String {
    format!("{window}-webview")
}

fn resolve(
    app: &AppHandle,
    installed: impl FnOnce() -> tauri::Result<PathBuf>,
) -> tauri::Result<PathBuf> {
    if let Some(root) = app
        .try_state::<Storage>()
        .and_then(|storage| storage.portable.clone())
    {
        Ok(root)
    } else {
        installed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_marker_beside_the_executable_and_a_relative_data_folder() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let install = directory.path().join("TextPier with spaces");
        fs::create_dir(&install)?;
        let exe = install.join("textpier.exe");
        fs::write(directory.path().join("portable.txt"), [])?;
        assert!(Storage::detect(&exe)?.portable_root().is_none());
        let marker = install.join("portable.txt");
        fs::create_dir(&marker)?;
        assert!(Storage::detect(&exe)?.portable_root().is_none());
        fs::remove_dir(&marker)?;
        fs::write(marker, [])?;
        assert_eq!(
            Storage::detect(&exe)?.portable_root(),
            Some(install.join("data").as_path())
        );
        let data = install.join("data");
        assert_eq!(
            data.join(local_window_folder(crate::settings_window::WINDOW)),
            data.join("settings-webview")
        );
        assert_eq!(
            data.join(local_window_folder("about")),
            data.join("about-webview")
        );
        assert_eq!(
            Storage::detect(&exe)?.portable_log_dir(),
            Some(install.join("data").join("logs"))
        );
        assert!(Storage::default().portable_log_dir().is_none());
        Ok(())
    }
}
