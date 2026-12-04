use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rfd::{AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel};
use semver::Version;
use tauri::http::header::USER_AGENT;
use tauri::{AppHandle, Manager, Url, async_runtime::Mutex};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{open_in_browser, settings::SettingsStore};

const CHECK_INTERVAL: u64 = 24 * 60 * 60;
const RELEASES: &str = "https://github.com/The-Minion-oOo/TextPier/releases";
const INSTALL: &str = "Install";
const LATER: &str = "Later";
const WHATS_NEW: &str = "What's new";

#[derive(Default)]
pub struct CheckState {
    active: Mutex<()>,
    manual: Mutex<()>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CheckMode {
    Automatic,
    Manual,
}

fn should_check(mode: CheckMode, enabled: bool, last: Option<u64>, now: Option<u64>) -> bool {
    mode == CheckMode::Manual
        || (enabled
            && now.is_some_and(|now| {
                last.is_none_or(|last| now.saturating_sub(last) >= CHECK_INTERVAL)
            }))
}

fn is_newer(current: &Version, release: &Version) -> bool {
    release.cmp_precedence(current).is_gt()
}

fn is_release_installer(version: &str, url: &Url) -> bool {
    url.as_str() == format!("{RELEASES}/download/v{version}/TextPier_{version}_x64-setup.exe")
}

pub fn check(app: &AppHandle, mode: CheckMode) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let (Some(state), Some(settings)) = (
            app.try_state::<CheckState>(),
            app.try_state::<SettingsStore>(),
        ) else {
            return;
        };
        let (_manual, _active) = match mode {
            CheckMode::Manual => {
                let Ok(manual) = state.manual.try_lock() else {
                    return;
                };
                (Some(manual), state.active.lock().await)
            }
            CheckMode::Automatic => {
                let Ok(active) = state.active.try_lock() else {
                    return;
                };
                (None, active)
            }
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|elapsed| elapsed.as_secs());
        let (enabled, last) = settings.update_preferences();
        if !should_check(mode, enabled, last, now) {
            return;
        }
        if let Some(now) = now {
            settings.record_update_check(now);
        }
        check_release(&app, mode).await;
    });
}

async fn check_release(app: &AppHandle, mode: CheckMode) {
    let current = &app.package_info().version;
    let result = async {
        app.updater_builder()
            .header(USER_AGENT, format!("TextPier/{current}"))?
            .timeout(Duration::from_secs(20))
            .version_comparator(|current, release| is_newer(&current, &release.version))
            .build()?
            .check()
            .await
    }
    .await;
    match result {
        Ok(Some(update)) if is_release_installer(&update.version, &update.download_url) => {
            offer_install(app, update).await;
        }
        Ok(None) if mode == CheckMode::Manual => {
            show_message(
                MessageLevel::Info,
                format!("TextPier {current} is up to date."),
            )
            .await;
        }
        Ok(None) => {}
        _ => {
            log::warn!("Could not check GitHub for TextPier updates.");
            if mode == CheckMode::Manual {
                show_message(
                    MessageLevel::Warning,
                    "Could not check for TextPier updates. Try again later.",
                )
                .await;
            }
        }
    }
}

async fn offer_install(app: &AppHandle, update: Update) {
    loop {
        let choice = AsyncMessageDialog::new()
            .set_title("TextPier update")
            .set_description(format!(
                "TextPier {} is available. You have {}. Install it now? TextPier will restart.",
                update.version, update.current_version
            ))
            .set_buttons(MessageButtons::YesNoCancelCustom(
                LATER.into(),
                INSTALL.into(),
                WHATS_NEW.into(),
            ))
            .show()
            .await;
        match choice {
            MessageDialogResult::Custom(ref label) if label == WHATS_NEW => {
                if let Ok(url) = Url::parse(&format!("{RELEASES}/tag/v{}", update.version)) {
                    open_in_browser(app, &url);
                }
            }
            MessageDialogResult::Custom(ref label) if label == INSTALL => break,
            _ => return,
        }
    }

    match update.download_and_install(|_, _| {}, || {}).await {
        // Windows hands off to the NSIS installer, which relaunches TextPier.
        Ok(()) => app.restart(),
        Err(_) => {
            log::warn!("Could not install the TextPier update.");
            show_message(
                MessageLevel::Error,
                "Could not install the TextPier update. Try again later.",
            )
            .await;
        }
    }
}

async fn show_message(level: MessageLevel, description: impl Into<String>) {
    AsyncMessageDialog::new()
        .set_title("TextPier update")
        .set_level(level)
        .set_description(description)
        .show()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_checks_ignore_the_automatic_setting_and_schedule() {
        assert!(should_check(CheckMode::Manual, false, Some(100), Some(101)));
        assert!(should_check(CheckMode::Manual, false, None, None));
    }

    #[test]
    fn automatic_checks_require_the_setting_and_a_day_since_the_last_check() {
        let automatic = CheckMode::Automatic;
        assert!(!should_check(automatic, false, None, Some(100)));
        assert!(!should_check(automatic, true, None, None));
        assert!(should_check(automatic, true, None, Some(100)));
        assert!(!should_check(automatic, true, Some(100), Some(99)));
        assert!(!should_check(
            automatic,
            true,
            Some(100),
            Some(100 + CHECK_INTERVAL - 1),
        ));
        assert!(should_check(
            automatic,
            true,
            Some(100),
            Some(100 + CHECK_INTERVAL),
        ));
    }

    #[test]
    fn offers_only_newer_versions() -> Result<(), semver::Error> {
        let current = Version::new(0, 2, 0);
        assert!(!is_newer(&current, &current));
        assert!(!is_newer(&current, &Version::new(0, 1, 10)));
        assert!(!is_newer(&current, &Version::parse("0.2.0+build")?));
        assert!(is_newer(&current, &Version::new(0, 10, 0)));
        Ok(())
    }

    #[test]
    fn accepts_only_the_projects_setup_asset_for_the_reported_release()
    -> Result<(), Box<dyn std::error::Error>> {
        let installer = Url::parse(&format!(
            "{RELEASES}/download/v0.2.1/TextPier_0.2.1_x64-setup.exe"
        ))?;
        assert!(is_release_installer("0.2.1", &installer));
        assert!(!is_release_installer("0.2.2", &installer));
        let mut lookalike = installer;
        lookalike.set_host(Some("github.com.example"))?;
        assert!(!is_release_installer("0.2.1", &lookalike));
        Ok(())
    }
}
