use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rfd::{AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel};
use semver::Version;
use tauri::http::header::USER_AGENT;
use tauri::{AppHandle, Manager, Url, async_runtime::Mutex};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{bridge::clean_text, locale::Locale, open_in_browser, settings::SettingsStore};

const CHECK_INTERVAL: u64 = 24 * 60 * 60;
pub const RELEASES: &str = "https://github.com/The-Minion-oOo/TextPier/releases";
const MAX_NOTE_LINES: usize = 8;
const MAX_NOTE_CHARS: usize = 600;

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
                // A check time in the future means the clock was wrong when it was saved.
                last.is_none_or(|last| last > now || now - last >= CHECK_INTERVAL)
            }))
}

fn is_newer(current: &Version, release: &Version) -> bool {
    release.cmp_precedence(current).is_gt()
}

fn is_release_installer(version: &str, url: &Url, architecture: &str) -> bool {
    let bundle_arch = match architecture {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => return false,
    };
    url.as_str()
        == format!("{RELEASES}/download/v{version}/TextPier_{version}_{bundle_arch}-setup.exe")
}

fn dialog_notes(notes: Option<&str>) -> Option<String> {
    let mut lines = Vec::new();
    let mut used = 0;
    let mut truncated = false;
    for raw_line in notes?.lines() {
        let line = clean_text(raw_line, MAX_NOTE_CHARS + 1, false);
        let content = line.strip_prefix('•').unwrap_or(&line).trim();
        if content.is_empty()
            || Url::parse(content)
                .is_ok_and(|url| url.has_host() || !content.chars().any(char::is_whitespace))
            || content.split_once("://").is_some_and(|(scheme, _)| {
                scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
            })
        {
            continue;
        }
        let needed = line.chars().count() + usize::from(!lines.is_empty());
        if lines.len() == MAX_NOTE_LINES || used + needed > MAX_NOTE_CHARS {
            truncated = true;
            break;
        }
        used += needed;
        lines.push(line);
    }
    if truncated {
        if lines.len() == MAX_NOTE_LINES || used + 2 > MAX_NOTE_CHARS {
            lines.pop();
        }
        if !lines.is_empty() {
            lines.push("…".into());
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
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
    let locale = Locale::current();
    let exiting = app.clone();
    let result = async {
        app.updater_builder()
            .header(USER_AGENT, format!("TextPier/{current}"))?
            .timeout(Duration::from_secs(20))
            .version_comparator(|current, release| is_newer(&current, &release.version))
            // The updater ends the process without the app's own exit event.
            .on_before_exit(move || {
                #[cfg(windows)]
                crate::code_clipboard::clear_on_exit(&exiting);
                exiting.cleanup_before_exit();
            })
            .build()?
            .check()
            .await
    }
    .await;
    match result {
        Ok(Some(update))
            if is_release_installer(
                &update.version,
                &update.download_url,
                std::env::consts::ARCH,
            ) =>
        {
            record_release_version(app, update.version.clone());
            offer_install(app, update).await;
        }
        Ok(None) => {
            let current = current.to_string();
            record_release_version(app, current.clone());
            if mode == CheckMode::Manual {
                show_message(
                    MessageLevel::Info,
                    locale.format("up_to_date", &[("version", &current)]),
                )
                .await;
            }
        }
        _ => {
            log::warn!("Could not check GitHub for TextPier updates.");
            if mode == CheckMode::Manual {
                show_message(MessageLevel::Warning, locale.text("update_check_failed")).await;
            }
        }
    }
}

fn record_release_version(app: &AppHandle, version: String) {
    if let Some(settings) = app.try_state::<SettingsStore>() {
        settings.record_release_version(version);
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || crate::settings_window::refresh(&handle));
}

async fn offer_install(app: &AppHandle, update: Update) {
    let locale = Locale::current();
    let install_action = install_action(crate::storage::is_portable(app));
    let mut description = locale.format(
        "version_available",
        &[
            ("version", &update.version),
            ("current", &update.current_version.to_string()),
        ],
    );
    if let Some(notes) = dialog_notes(update.body.as_deref()) {
        description.push_str("\n\n");
        description.push_str(locale.text("whats_new"));
        description.push('\n');
        description.push_str(&notes);
    }
    description.push_str("\n\n");
    description.push_str(locale.text(match install_action {
        InstallAction::Download => "update_question",
        InstallAction::OpenRelease => "portable_update_question",
    }));

    loop {
        match show_update_offer(locale, &description).await {
            UpdateChoice::ReleaseNotes => {
                open_release_page(app, &update.version);
            }
            UpdateChoice::Install => {
                if install_action == InstallAction::OpenRelease {
                    open_release_page(app, &update.version);
                    return;
                }
                break;
            }
            UpdateChoice::Later => return,
        }
    }

    match update.download_and_install(|_, _| {}, || {}).await {
        // Windows hands off to the NSIS installer, which relaunches TextPier.
        Ok(()) => app.restart(),
        Err(_) => {
            log::warn!("Could not install the TextPier update.");
            show_message(MessageLevel::Error, locale.text("update_install_failed")).await;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UpdateChoice {
    Later,
    Install,
    ReleaseNotes,
}

async fn show_update_offer(locale: Locale, description: &str) -> UpdateChoice {
    let title = locale.text("update_title");
    let later = locale.text("later");
    let install = locale.text("install");
    let release_notes = locale.text("release_notes");

    #[cfg(windows)]
    {
        let content = description.to_owned();
        if let Ok(Some(choice)) = tauri::async_runtime::spawn_blocking(move || {
            show_windows_update_offer(title, &content, [later, install, release_notes])
        })
        .await
        {
            return choice;
        }
        log::warn!("Could not show the update dialog with the TextPier icon.");
    }

    match AsyncMessageDialog::new()
        .set_title(title)
        .set_description(description)
        .set_buttons(MessageButtons::YesNoCancelCustom(
            later.into(),
            install.into(),
            release_notes.into(),
        ))
        .show()
        .await
    {
        MessageDialogResult::Custom(label) if label == install => UpdateChoice::Install,
        MessageDialogResult::Custom(label) if label == release_notes => UpdateChoice::ReleaseNotes,
        _ => UpdateChoice::Later,
    }
}

#[cfg(windows)]
fn show_windows_update_offer(
    title: &str,
    description: &str,
    labels: [&str; 3],
) -> Option<UpdateChoice> {
    use std::{mem::size_of, ptr};
    use tauri::utils::platform::WINDOWS_APP_ICON_RESOURCE_ID;
    use windows_sys::Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::Controls::{
            TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TDF_ALLOW_DIALOG_CANCELLATION,
            TDF_SIZE_TO_CONTENT, TaskDialogIndirect,
        },
    };

    const LATER: i32 = 1000;
    const INSTALL: i32 = 1001;
    const RELEASE_NOTES: i32 = 1002;

    // A null name returns the executable module that contains the bundled icon.
    let module = unsafe { GetModuleHandleW(ptr::null()) };
    if module.is_null() {
        return None;
    }

    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide(title);
    let description = wide(description);
    let labels = labels.map(wide);
    let buttons: [TASKDIALOG_BUTTON; 3] = std::array::from_fn(|index| TASKDIALOG_BUTTON {
        nButtonID: [LATER, INSTALL, RELEASE_NOTES][index],
        pszButtonText: labels[index].as_ptr(),
    });
    let dialog = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hInstance: module,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT,
        pszWindowTitle: title.as_ptr(),
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: ptr::without_provenance(usize::from(WINDOWS_APP_ICON_RESOURCE_ID)),
        },
        pszContent: description.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: LATER,
        ..Default::default()
    };
    let mut selected = 0;
    // The strings and buttons stay alive until the modal dialog returns.
    let result =
        unsafe { TaskDialogIndirect(&dialog, &mut selected, ptr::null_mut(), ptr::null_mut()) };
    (result == 0).then_some(match selected {
        INSTALL => UpdateChoice::Install,
        RELEASE_NOTES => UpdateChoice::ReleaseNotes,
        _ => UpdateChoice::Later,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InstallAction {
    Download,
    OpenRelease,
}

fn install_action(portable: bool) -> InstallAction {
    if portable {
        InstallAction::OpenRelease
    } else {
        InstallAction::Download
    }
}

fn open_release_page(app: &AppHandle, version: &str) {
    if let Ok(url) = Url::parse(&format!("{RELEASES}/tag/v{version}")) {
        open_in_browser(app, &url);
    }
}

async fn show_message(level: MessageLevel, description: impl Into<String>) {
    let locale = Locale::current();
    AsyncMessageDialog::new()
        .set_title(locale.text("update_title"))
        .set_level(level)
        .set_description(description)
        .set_buttons(MessageButtons::OkCustom(locale.text("close").into()))
        .show()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_updates_open_the_release_page() {
        assert_eq!(install_action(true), InstallAction::OpenRelease);
        assert_eq!(install_action(false), InstallAction::Download);
    }

    #[test]
    fn shows_plain_text_release_bullets() {
        let notes = "• Keep your pairing.\r\n• Fix a layout issue.";
        assert_eq!(
            dialog_notes(Some(notes)).as_deref(),
            Some("• Keep your pairing.\n• Fix a layout issue."),
        );
    }

    #[test]
    fn omits_missing_notes_and_links() {
        for notes in [
            None,
            Some(" \n\t"),
            Some("https://github.com/example/project/releases/tag/v1.0.0"),
            Some("• https://example.com/release"),
            Some("•"),
            Some("HTTPS://"),
            Some("\u{0}\u{200b}\u{2069}"),
        ] {
            assert_eq!(dialog_notes(notes), None);
        }
    }

    #[test]
    fn removes_control_and_direction_characters() {
        let notes = "• Keep\u{0} this.\r\n\n• \u{2066}No\u{200b} hidden\u{202e} text.\u{feff}";
        assert_eq!(
            dialog_notes(Some(notes)).as_deref(),
            Some("• Keep this.\n• No hidden text."),
        );
    }

    #[test]
    fn shortens_notes_only_between_lines() {
        let first = "é".repeat(598);
        let notes = format!("{first}\n• Next change.");
        assert_eq!(dialog_notes(Some(&notes)), Some(format!("{first}\n…")));
        assert_eq!(dialog_notes(Some(&"x".repeat(601))), None);
        let full = "界".repeat(600);
        assert_eq!(dialog_notes(Some(&full)).as_deref(), Some(full.as_str()));
    }

    #[test]
    fn reserves_one_line_for_the_ellipsis_when_there_are_nine_changes() {
        let lines: Vec<_> = (1..=9).map(|index| format!("• Change {index}")).collect();
        let eight = lines[..8].join("\n");
        assert_eq!(dialog_notes(Some(&eight)), Some(eight));
        assert_eq!(
            dialog_notes(Some(&lines.join("\n"))),
            Some(format!("{}\n…", lines[..7].join("\n"))),
        );
    }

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
        assert!(should_check(automatic, true, Some(100), Some(99)));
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
        assert!(is_release_installer("0.2.1", &installer, "x86_64"));
        assert!(!is_release_installer("0.2.1", &installer, "aarch64"));
        assert!(!is_release_installer("0.2.2", &installer, "x86_64"));
        let arm64 = Url::parse(&format!(
            "{RELEASES}/download/v0.2.1/TextPier_0.2.1_arm64-setup.exe"
        ))?;
        assert!(is_release_installer("0.2.1", &arm64, "aarch64"));
        assert!(!is_release_installer("0.2.1", &arm64, "x86_64"));
        assert!(!is_release_installer("0.2.1", &arm64, "riscv64"));
        let mut lookalike = installer;
        lookalike.set_host(Some("github.com.example"))?;
        assert!(!is_release_installer("0.2.1", &lookalike, "x86_64"));
        Ok(())
    }
}
