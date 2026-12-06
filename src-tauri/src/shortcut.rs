use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{
    Code, Error, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

use crate::{
    locale::{APP_NAME, Locale},
    notify,
    settings::SettingsStore,
    tray,
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyPreset {
    #[default]
    CtrlAltShiftM,
    CtrlAltM,
    CtrlShiftSpace,
    AltShiftM,
    CtrlAltT,
}

impl HotkeyPreset {
    #[cfg(test)]
    const ALL: [Self; 5] = [
        Self::CtrlAltShiftM,
        Self::CtrlAltM,
        Self::CtrlShiftSpace,
        Self::AltShiftM,
        Self::CtrlAltT,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::CtrlAltShiftM => "Ctrl+Alt+Shift+M",
            Self::CtrlAltM => "Ctrl+Alt+M",
            Self::CtrlShiftSpace => "Ctrl+Shift+Space",
            Self::AltShiftM => "Alt+Shift+M",
            Self::CtrlAltT => "Ctrl+Alt+T",
        }
    }

    pub fn display(self, locale: Locale) -> String {
        self.label()
            .split('+')
            .map(|key| match key {
                "Ctrl" => locale.text("key_ctrl"),
                "Shift" => locale.text("key_shift"),
                "Space" => locale.text("key_space"),
                _ => key,
            })
            .collect::<Vec<_>>()
            .join("+")
    }

    fn shortcut(self) -> Shortcut {
        use Modifiers as Key;

        let (modifiers, code) = match self {
            Self::CtrlAltShiftM => (Key::CONTROL | Key::ALT | Key::SHIFT, Code::KeyM),
            Self::CtrlAltM => (Key::CONTROL | Key::ALT, Code::KeyM),
            Self::CtrlShiftSpace => (Key::CONTROL | Key::SHIFT, Code::Space),
            Self::AltShiftM => (Key::ALT | Key::SHIFT, Code::KeyM),
            Self::CtrlAltT => (Key::CONTROL | Key::ALT, Code::KeyT),
        };
        Shortcut::new(Some(modifiers), code)
    }
}

pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let handle = app.clone();
            let shortcut = *shortcut;
            if app
                .run_on_main_thread(move || handle_press(&handle, shortcut))
                .is_err()
            {
                log::warn!("Could not schedule the global shortcut action.");
            }
        })
        .build()
}

fn handle_press(app: &AppHandle, shortcut: Shortcut) {
    if active(app).is_some_and(|preset| preset.shortcut() == shortcut) {
        tray::toggle_main_window(app);
    }
}

pub fn restore(app: &AppHandle) {
    if let Some(preset) = app
        .try_state::<SettingsStore>()
        .and_then(|settings| settings.hotkey())
        && let Err(error) = app.global_shortcut().register(preset.shortcut())
    {
        let message = registration_failure(preset, &error, None);
        notify::show(
            app,
            crate::accounts::Account::Main,
            None,
            APP_NAME,
            &message,
            None,
            false,
        );
    }
}

pub fn active(app: &AppHandle) -> Option<HotkeyPreset> {
    app.try_state::<SettingsStore>()
        .and_then(|settings| settings.hotkey())
        .filter(|preset| app.global_shortcut().is_registered(preset.shortcut()))
}

pub fn select(app: &AppHandle, next: Option<HotkeyPreset>) {
    let Some(settings) = app.try_state::<SettingsStore>() else {
        return;
    };
    let manager = app.global_shortcut();
    match change_registration(active(app), next, |preset, register| {
        if register {
            manager.register(preset.shortcut())
        } else {
            manager.unregister(preset.shortcut())
        }
    }) {
        Ok(()) => settings.set_hotkey(next),
        Err(ChangeFailure::Remove(error)) => {
            log::warn!("Could not remove the previous global shortcut: {error}");
            show_change_failure(Locale::current().text("shortcut_change_failed").into());
        }
        Err(ChangeFailure::Add {
            preset,
            error,
            recovery,
        }) => {
            if let Some(error) = recovery {
                log::warn!("Could not restore the previous global shortcut: {error}");
            }
            show_change_failure(registration_failure(preset, &error, active(app)));
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ChangeFailure<E> {
    Remove(E),
    Add {
        preset: HotkeyPreset,
        error: E,
        recovery: Option<E>,
    },
}

fn change_registration<E>(
    current: Option<HotkeyPreset>,
    next: Option<HotkeyPreset>,
    mut apply: impl FnMut(HotkeyPreset, bool) -> Result<(), E>,
) -> Result<(), ChangeFailure<E>> {
    if current == next {
        return Ok(());
    }
    if let Some(current) = current {
        apply(current, false).map_err(ChangeFailure::Remove)?;
    }
    if let Some(preset) = next
        && let Err(error) = apply(preset, true)
    {
        let recovery = current.and_then(|old| apply(old, true).err());
        return Err(ChangeFailure::Add {
            preset,
            error,
            recovery,
        });
    }
    Ok(())
}

fn registration_failure(
    preset: HotkeyPreset,
    error: &Error,
    current: Option<HotkeyPreset>,
) -> String {
    let label = preset.label();
    log::warn!("Could not register the {label} global shortcut: {error}");
    let locale = Locale::current();
    let key = if matches!(error, Error::GlobalHotkey(reason) if reason.starts_with("HotKey already registered:"))
    {
        "shortcut_in_use"
    } else {
        "shortcut_register_failed"
    };
    let reason = locale.format(key, &[("shortcut", &preset.display(locale))]);
    let result = match current {
        Some(current) => locale.format("shortcut_kept", &[("shortcut", &current.display(locale))]),
        None => locale.text("shortcut_now_off").into(),
    };
    format!("{reason} {result}")
}

fn show_change_failure(message: String) {
    tauri::async_runtime::spawn(async move {
        let locale = Locale::current();
        rfd::AsyncMessageDialog::new()
            .set_title(locale.text("shortcut_title"))
            .set_level(rfd::MessageLevel::Warning)
            .set_description(message)
            .set_buttons(rfd::MessageButtons::OkCustom(locale.text("close").into()))
            .show()
            .await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_each_preset_to_the_labelled_key_combination() -> Result<(), Box<dyn std::error::Error>>
    {
        for preset in HotkeyPreset::ALL {
            assert_eq!(preset.shortcut(), preset.label().parse::<Shortcut>()?);
        }
        assert_eq!(HotkeyPreset::default().label(), "Ctrl+Alt+Shift+M");
        Ok(())
    }

    #[test]
    fn rolls_back_to_the_previous_registration_on_a_collision() {
        let old = HotkeyPreset::CtrlAltShiftM;
        let new = HotkeyPreset::CtrlAltM;
        let mut commands = Vec::new();
        let result = change_registration(Some(old), Some(new), |preset, register| {
            commands.push((preset, register));
            if preset == new { Err("in use") } else { Ok(()) }
        });
        assert_eq!(commands, [(old, false), (new, true), (old, true)]);
        assert_eq!(
            result,
            Err(ChangeFailure::Add {
                preset: new,
                error: "in use",
                recovery: None
            })
        );
    }

    #[test]
    fn leaves_the_old_registration_alone_when_removal_fails() {
        let old = HotkeyPreset::CtrlShiftSpace;
        let mut commands = Vec::new();
        let result = change_registration(
            Some(old),
            Some(HotkeyPreset::AltShiftM),
            |preset, register| {
                commands.push((preset, register));
                Err("could not remove")
            },
        );
        assert_eq!(commands, [(old, false)]);
        assert_eq!(result, Err(ChangeFailure::Remove("could not remove")));
    }

    #[test]
    fn turns_off_by_unregistering_without_replacing_the_shortcut() {
        let old = HotkeyPreset::CtrlAltT;
        let mut commands = Vec::new();
        let result = change_registration(Some(old), None, |preset, register| {
            commands.push((preset, register));
            Ok::<_, ()>(())
        });
        assert_eq!(commands, [(old, false)]);
        assert_eq!(result, Ok(()));
    }
}
