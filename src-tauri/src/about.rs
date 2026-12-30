use std::sync::LazyLock;

use semver::Version;
use tauri::AppHandle;

use crate::{bridge::clean_text, locale::Locale};

pub type Details = Vec<(&'static str, String)>;

pub fn open_logs(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let dir = crate::storage::log_dir(&app)?;
            std::fs::create_dir_all(&dir)?;
            tauri_plugin_opener::open_path(&dir, None::<&str>)?;
            Ok(())
        })();
        if result.is_err() {
            log::warn!("Could not open the log folder.");
        }
    });
}

// These stay the same while TextPier runs. Settings asks for the details often.
static SYSTEM: LazyLock<[String; 4]> = LazyLock::new(|| {
    let unknown = Locale::current().text("about_unavailable");
    let (edition, display, build) = windows_details(unknown);
    let webview = tauri::webview_version()
        .map_or_else(|_| unknown.into(), |value| clean_text(&value, 48, false));
    [edition, display, build, webview]
});

pub fn details(app: &AppHandle, locale: Locale) -> Details {
    let unknown = locale.text("about_unavailable");
    let [edition, display, build, webview] = SYSTEM.clone();
    [
        ("about_app_version", app.package_info().version.to_string()),
        ("about_windows_edition", edition),
        ("about_windows_version", display),
        ("about_windows_build", build),
        ("about_architecture", architecture().into()),
        ("about_webview_version", webview),
        (
            "about_memory",
            crate::memory::private_working_set()
                .map_or_else(|| unknown.into(), crate::memory::megabytes),
        ),
    ]
    .into_iter()
    .map(|(label, value)| (locale.text(label), value))
    .collect()
}

pub fn plain_details(details: &Details) -> String {
    details
        .iter()
        .map(|(label, value)| format!("{label}: {value}"))
        .collect::<Vec<_>>()
        .join("\r\n")
}

pub fn update_status(
    locale: Locale,
    current: &Version,
    latest: Option<&str>,
) -> (String, &'static str) {
    match latest
        .filter(|latest| latest.len() <= 64)
        .and_then(|latest| Version::parse(latest).ok())
    {
        Some(version) if version.cmp_precedence(current).is_gt() => (
            locale.format(
                "about_update_available",
                &[("version", &version.to_string())],
            ),
            locale.text("install"),
        ),
        Some(_) => (
            locale.text("about_up_to_date").into(),
            locale.text("about_check_now"),
        ),
        None => (
            locale.text("about_not_checked").into(),
            locale.text("about_check_now"),
        ),
    }
}

#[cfg(windows)]
fn windows_details(unknown: &str) -> (String, String, String) {
    use winreg::{
        RegKey,
        enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY},
    };

    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        KEY_READ | KEY_WOW64_64KEY,
    ) else {
        return (unknown.into(), unknown.into(), unknown.into());
    };
    let edition = key
        .get_value::<String, _>("EditionID")
        .map_or_else(|_| unknown.into(), |value| clean_text(&value, 48, false));
    let display = key
        .get_value::<String, _>("DisplayVersion")
        .or_else(|_| key.get_value("ReleaseId"))
        .map_or_else(|_| unknown.into(), |value| clean_text(&value, 32, false));
    let build = key
        .get_value::<String, _>("CurrentBuildNumber")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .map_or_else(
            || unknown.into(),
            |build| {
                key.get_value::<u32, _>("UBR").map_or_else(
                    |_| build.to_string(),
                    |revision| format!("{build}.{revision}"),
                )
            },
        );
    (edition, display, build)
}

#[cfg(not(windows))]
fn windows_details(unknown: &str) -> (String, String, String) {
    (unknown.into(), unknown.into(), unknown.into())
}

#[cfg(windows)]
fn architecture() -> &'static str {
    use windows_sys::Win32::System::SystemInformation::{
        GetNativeSystemInfo, PROCESSOR_ARCHITECTURE_AMD64, PROCESSOR_ARCHITECTURE_ARM64,
        PROCESSOR_ARCHITECTURE_INTEL, SYSTEM_INFO,
    };

    let mut info = SYSTEM_INFO::default();
    // Windows initializes the system information structure before it is read.
    unsafe { GetNativeSystemInfo(&mut info) };
    match unsafe { info.Anonymous.Anonymous.wProcessorArchitecture } {
        PROCESSOR_ARCHITECTURE_ARM64 => "ARM64",
        PROCESSOR_ARCHITECTURE_AMD64 => "x64",
        PROCESSOR_ARCHITECTURE_INTEL => "x86",
        _ => std::env::consts::ARCH,
    }
}

#[cfg(not(windows))]
fn architecture() -> &'static str {
    std::env::consts::ARCH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_last_successful_check_against_the_installed_version() -> Result<(), semver::Error> {
        let current = Version::parse("0.3.5")?;
        let locale = Locale::English;
        for latest in [None, Some("invalid")] {
            assert_eq!(
                update_status(locale, &current, latest),
                ("Not checked yet".into(), "Check now")
            );
        }
        assert_eq!(
            update_status(locale, &current, Some("0.3.5")),
            ("Up to date".into(), "Check now")
        );
        assert_eq!(
            update_status(locale, &current, Some("0.4.0")),
            ("Version 0.4.0 is available".into(), "Install")
        );
        Ok(())
    }

    #[test]
    fn copies_each_displayed_detail_on_its_own_line() {
        let details = vec![("Version", "1.2.3".into()), ("Memory", "9 MB".into())];
        assert_eq!(plain_details(&details), "Version: 1.2.3\r\nMemory: 9 MB");
    }
}
