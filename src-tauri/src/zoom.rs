use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::settings::SettingsStore;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum Preset {
    #[serde(rename = "90")]
    Percent90,
    #[default]
    #[serde(rename = "100")]
    Percent100,
    #[serde(rename = "110")]
    Percent110,
    #[serde(rename = "125")]
    Percent125,
    #[serde(rename = "150")]
    Percent150,
}

impl Preset {
    pub const ALL: [Self; 5] = [
        Self::Percent90,
        Self::Percent100,
        Self::Percent110,
        Self::Percent125,
        Self::Percent150,
    ];

    pub fn percent(self) -> u16 {
        match self {
            Self::Percent90 => 90,
            Self::Percent100 => 100,
            Self::Percent110 => 110,
            Self::Percent125 => 125,
            Self::Percent150 => 150,
        }
    }

    fn factor(self) -> f64 {
        f64::from(self.percent()) / 100.0
    }

    #[cfg(any(windows, test))]
    pub fn from_factor(factor: f64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|preset| (preset.factor() - factor).abs() < 0.005)
    }
}

pub fn saved(app: &AppHandle) -> Preset {
    app.try_state::<SettingsStore>()
        .map(|settings| settings.text_size())
        .unwrap_or_default()
}

pub fn apply_saved(window: &WebviewWindow) {
    apply(window, saved(window.app_handle()));
}

pub fn apply(window: &WebviewWindow, preset: Preset) -> bool {
    if window.set_zoom(preset.factor()).is_ok() {
        true
    } else {
        log::warn!("Could not change the webview text size.");
        false
    }
}

#[cfg(test)]
mod tests {
    use super::Preset;

    #[test]
    fn matches_the_five_text_sizes_and_leaves_other_zoom_unselected() {
        assert_eq!(Preset::default(), Preset::Percent100);
        for (preset, factor) in Preset::ALL.into_iter().zip([0.9, 1.0, 1.1, 1.25, 1.5]) {
            assert_eq!(preset.factor(), factor);
            assert_eq!(Preset::from_factor(factor), Some(preset));
            assert_eq!(Preset::from_factor(factor + f64::EPSILON), Some(preset));
        }
        assert_eq!(Preset::from_factor(1.75), None);
        assert_eq!(Preset::from_factor(f64::NAN), None);
    }
}
