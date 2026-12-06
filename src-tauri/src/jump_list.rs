use std::ffi::OsStr;

use tauri::{AppHandle, Manager};

use crate::{
    MAIN_WINDOW, accounts, focus_existing_window, placement, quiet, settings::SettingsStore, tray,
    update,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Open,
    OpenSecond,
    Compact,
    PauseHour,
    CheckUpdates,
    Quit,
}

impl Task {
    const ALL: [Self; 6] = [
        Self::Open,
        Self::OpenSecond,
        Self::Compact,
        Self::PauseHour,
        Self::CheckUpdates,
        Self::Quit,
    ];

    fn argument(self) -> &'static str {
        match self {
            Self::Open => "--jump=open",
            Self::OpenSecond => "--jump=open-second",
            Self::Compact => "--jump=compact",
            Self::PauseHour => "--jump=pause-hour",
            Self::CheckUpdates => "--jump=check-updates",
            Self::Quit => "--jump=quit",
        }
    }

    #[cfg(windows)]
    fn label(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::OpenSecond => "open_second",
            Self::Compact => "compact",
            Self::PauseHour => "pause_hour",
            Self::CheckUpdates => "check_updates",
            Self::Quit => "quit",
        }
    }

    pub fn run(self, app: &AppHandle) {
        match self {
            Self::Open => focus_existing_window(app),
            Self::OpenSecond => {
                if accounts::second_enabled(app) {
                    accounts::set_second(app, true, true);
                }
            }
            Self::Compact => {
                if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                    match placement::toggle_compact(&window) {
                        Ok(true) => focus_existing_window(app),
                        Ok(false) => {}
                        Err(_) => log::warn!("Could not change compact mode from the taskbar."),
                    }
                }
            }
            Self::PauseHour => {
                let now = chrono::Local::now();
                if let (Some(settings), Some(end)) = (
                    app.try_state::<SettingsStore>(),
                    quiet::pause_end(&now, quiet::Pause::Hour),
                ) {
                    settings.pause(quiet::Pause::Hour, end);
                    tray::pause_changed(app);
                }
            }
            Self::CheckUpdates => update::check(app, update::CheckMode::Manual),
            Self::Quit => app.exit(0),
        }
    }
}

#[cfg(any(windows, test))]
fn visible_tasks(second: bool) -> impl Iterator<Item = Task> {
    Task::ALL
        .into_iter()
        .filter(move |task| *task != Task::OpenSecond || second)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    Normal,
    Hidden,
    Task(Task),
    Ignore,
}

pub fn launch(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Launch {
    let mut args = args.into_iter();
    let Some(arg) = args.next() else {
        return Launch::Normal;
    };
    if args.next().is_some() {
        return Launch::Ignore;
    }
    let arg = arg.as_ref();
    if arg == crate::START_HIDDEN {
        return Launch::Hidden;
    }
    Task::ALL
        .into_iter()
        .find(|task| arg == task.argument())
        .map_or(Launch::Ignore, Launch::Task)
}

#[cfg(windows)]
mod windows_tasks {
    use std::path::Path;

    use windows::{
        Win32::{
            Storage::EnhancedStorage::PKEY_Title,
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize, StructuredStorage::PROPVARIANT,
            },
            UI::Shell::{
                Common::{IObjectArray, IObjectCollection},
                DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
                PropertiesSystem::{IPropertyStore, PSCoerceToCanonicalValue},
                SetCurrentProcessExplicitAppUserModelID, ShellLink,
            },
        },
        core::{HSTRING, Interface, PCWSTR},
    };

    use crate::locale::Locale;

    use super::Task;

    pub fn assign_app_id(id: &str) {
        if cfg!(debug_assertions) {
            return;
        }
        let id = HSTRING::from(id);
        // The identifier matches the shortcuts created by both installers.
        if unsafe { SetCurrentProcessExplicitAppUserModelID(PCWSTR(id.as_ptr())) }.is_err() {
            log::warn!("Could not set the Windows taskbar application ID.");
        }
    }

    pub fn refresh(id: &str, second: bool) {
        if cfg!(debug_assertions) {
            return;
        }
        let result = std::env::current_exe()
            .is_ok_and(|exe| publish(id, &exe, Locale::current(), second).is_ok());
        if !result {
            log::warn!("Could not refresh the Windows taskbar tasks.");
        }
    }

    struct Apartment;

    impl Apartment {
        fn open() -> windows::core::Result<Self> {
            // A successful initialization must be balanced on this thread.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
            Ok(Self)
        }
    }

    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    fn publish(id: &str, exe: &Path, locale: Locale, second: bool) -> windows::core::Result<()> {
        let _apartment = Apartment::open()?;
        let id = HSTRING::from(id);
        let path = HSTRING::from(exe.as_os_str());
        // COM objects and the strings they use stay on the initialized thread.
        unsafe {
            let list: ICustomDestinationList =
                CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
            let tasks: IObjectCollection =
                CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
            for task in super::visible_tasks(second) {
                let link = task_link(&path, task, locale)?;
                tasks.AddObject(&link)?;
            }
            let tasks: IObjectArray = tasks.cast()?;
            list.SetAppID(PCWSTR(id.as_ptr()))?;
            let mut slots = 0;
            let _: IObjectArray = list.BeginList(&mut slots)?;
            let result = list.AddUserTasks(&tasks).and_then(|()| list.CommitList());
            if result.is_err() {
                let _ = list.AbortList();
            }
            result
        }
    }

    fn task_link(path: &HSTRING, task: Task, locale: Locale) -> windows::core::Result<IShellLinkW> {
        let argument = HSTRING::from(task.argument());
        let mut title = PROPVARIANT::from(locale.text(task.label()));
        // The target and argument stay separate in the Shell link. The property
        // store uses the canonical string type for the task's display title.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(PCWSTR(path.as_ptr()))?;
            link.SetArguments(PCWSTR(argument.as_ptr()))?;
            let properties: IPropertyStore = link.cast()?;
            PSCoerceToCanonicalValue(&PKEY_Title, &mut title)?;
            properties.SetValue(&PKEY_Title, &title)?;
            properties.Commit()?;
            Ok(link)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::System::Com::StructuredStorage::PropVariantToString;

        #[test]
        fn creates_localized_links_to_the_running_exe() -> windows::core::Result<()> {
            let _apartment = Apartment::open()?;
            let executable = std::env::current_exe()?;
            let expected_path: Vec<_> = executable.as_os_str().encode_wide().collect();
            let exe = HSTRING::from(executable.as_os_str());
            for task in Task::ALL {
                let locale = Locale::German;
                let link = task_link(&exe, task, locale)?;
                let mut arguments = [0_u16; 64];
                let mut path = [0_u16; 32_768];
                let mut title = [0_u16; 128];
                // These buffers belong to this thread and outlive the COM calls.
                unsafe {
                    link.GetArguments(&mut arguments)?;
                    link.GetPath(&mut path, std::ptr::null_mut(), 0)?;
                    let properties: IPropertyStore = link.cast()?;
                    PropVariantToString(&properties.GetValue(&PKEY_Title)?, &mut title)?;
                }
                let arguments = String::from_utf16_lossy(
                    arguments
                        .split(|&unit| unit == 0)
                        .next()
                        .unwrap_or_default(),
                );
                assert_eq!(arguments, task.argument());
                let path = path.split(|&unit| unit == 0).next().unwrap_or_default();
                assert!(
                    path == expected_path,
                    "Task should launch the current executable"
                );
                let title = title.split(|&unit| unit == 0).next().unwrap_or_default();
                assert_eq!(String::from_utf16_lossy(title), locale.text(task.label()));
            }
            Ok(())
        }
    }
}

#[cfg(windows)]
pub use windows_tasks::{assign_app_id, refresh};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_second_account_task_only_while_enabled() {
        assert!(!visible_tasks(false).any(|task| task == Task::OpenSecond));
        assert!(visible_tasks(true).any(|task| task == Task::OpenSecond));
    }

    #[test]
    fn accepts_only_single_known_tasks_and_the_normal_launch_modes() {
        for task in Task::ALL {
            assert_eq!(launch([task.argument()]), Launch::Task(task));
        }
        assert_eq!(launch(std::iter::empty::<&str>()), Launch::Normal);
        assert_eq!(launch([crate::START_HIDDEN]), Launch::Hidden);
        for args in [
            vec!["--jump=unknown"],
            vec!["--jump", "quit"],
            vec!["--jump=QUIT"],
            vec!["--jump=open --jump=quit"],
            vec!["--jump=open", "--jump=quit"],
            vec!["--jump=quit", crate::START_HIDDEN],
            vec!["--other"],
        ] {
            assert_eq!(launch(args), Launch::Ignore);
        }
    }
}
