use std::{
    fs::File,
    io::BufReader,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::{Deserialize, Serialize};
use tauri::{
    LogicalSize, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, Theme, WebviewWindow,
    WindowEvent, window::Color,
};
use tauri_plugin_window_state::AppHandleExt;

use crate::{accounts::Account, settings::SettingsStore};

pub const MIN_WIDTH: f64 = 480.0;
pub const MIN_HEIGHT: f64 = 600.0;
const COMPACT_WIDTH: f64 = 420.0;
const COMPACT_HEIGHT: f64 = 680.0;

type ScreenRect = PhysicalRect<i32, u32>;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl Bounds {
    fn read(window: &WebviewWindow) -> tauri::Result<Self> {
        let position = window.outer_position()?;
        let size = window.inner_size()?;
        Ok(Self {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        })
    }

    fn rect(self) -> ScreenRect {
        ScreenRect {
            position: PhysicalPosition::new(self.x, self.y),
            size: PhysicalSize::new(self.width, self.height),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct NormalLayout {
    bounds: Bounds,
    maximized: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct WindowPreferences {
    pub compact: bool,
    pub keep_on_top: bool,
    normal_layout: Option<NormalLayout>,
    compact_bounds: Option<Bounds>,
}

impl WindowPreferences {
    pub fn is_on_top(self) -> bool {
        self.compact || self.keep_on_top
    }
}

// A change to the window can deliver move or resize events synchronously.
#[derive(Default)]
pub struct NormalState([Mutex<Option<NormalLayout>>; 2], [AtomicBool; 2]);

#[derive(Deserialize)]
struct LegacyLayout {
    x: i32,
    y: i32,
    prev_x: i32,
    prev_y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

impl From<LegacyLayout> for NormalLayout {
    fn from(saved: LegacyLayout) -> Self {
        let (x, y) = if saved.maximized {
            (saved.prev_x, saved.prev_y)
        } else {
            (saved.x, saved.y)
        };
        Self {
            bounds: Bounds {
                x,
                y,
                width: saved.width,
                height: saved.height,
            },
            maximized: saved.maximized,
        }
    }
}

pub fn prepare(window: &WebviewWindow) {
    let Some(account) = Account::from_label(window.label()) else {
        return;
    };
    let preferences = window
        .try_state::<SettingsStore>()
        .map(|settings| settings.window_preferences(account))
        .unwrap_or_default();
    let normal = preferences.normal_layout.or_else(|| legacy_layout(window));
    let restored = restore_normal(window, normal, false);
    let bounds = match restored {
        Ok(bounds) => Some(bounds),
        Err(_) => {
            log::warn!("Could not restore the saved window placement.");
            normal.map(|layout| layout.bounds)
        }
    };
    let app = window.app_handle().clone();
    if let Some(state) = app.try_state::<NormalState>() {
        let maximized = normal.is_some_and(|layout| layout.maximized);
        state.1[account.index()].store(!preferences.compact && maximized, Ordering::Relaxed);
        if let Ok(mut saved) = state.0[account.index()].try_lock() {
            *saved = bounds.map(|bounds| NormalLayout { bounds, maximized });
        }
    }

    if preferences.compact {
        if apply_compact(window, preferences.compact_bounds).is_err() {
            log::warn!("Could not restore the compact window.");
        }
    } else if window.set_always_on_top(preferences.keep_on_top).is_err() {
        log::warn!("Could not restore Keep on top.");
    }

    if let Ok(theme) = window.theme() {
        set_background(window, theme);
    }
    let label = window.label().to_owned();
    window.on_window_event(move |event| {
        if let Some(window) = app.get_webview_window(&label) {
            match event {
                WindowEvent::ThemeChanged(theme) => set_background(&window, *theme),
                WindowEvent::Moved(_) | WindowEvent::Resized(_) => remember_normal(&window),
                WindowEvent::CloseRequested { .. } => save(&window),
                _ => {}
            }
        }
    });
}

pub fn restore_initial_maximized(window: &WebviewWindow) -> tauri::Result<()> {
    if window.is_visible()?
        && let Some(account) = Account::from_label(window.label())
        && let Some(state) = window.try_state::<NormalState>()
        && state.1[account.index()].swap(false, Ordering::Relaxed)
    {
        window.maximize()?;
    }
    Ok(())
}

pub fn toggle_compact(window: &WebviewWindow) -> tauri::Result<bool> {
    let Some(account) = Account::from_label(window.label()) else {
        return Ok(false);
    };
    if !crate::hello::allows_window_mode(window) {
        return Ok(false);
    }
    let settings = window
        .try_state::<SettingsStore>()
        .ok_or_else(|| std::io::Error::other("Settings are unavailable."))?;
    let mut preferences = settings.window_preferences(account);
    let normal = window
        .try_state::<NormalState>()
        .ok_or_else(|| std::io::Error::other("Window placement is unavailable."))?;
    let mut normal = normal.0[account.index()]
        .try_lock()
        .map_err(|_| std::io::Error::other("The window placement is changing."))?;

    if preferences.compact {
        let compact_bounds = Bounds::read(window)?;
        let restored = restore_normal(window, preferences.normal_layout, true).and_then(|bounds| {
            window.set_always_on_top(preferences.keep_on_top)?;
            Ok(bounds)
        });
        match restored {
            Ok(bounds) => {
                *normal = Some(NormalLayout {
                    bounds,
                    maximized: preferences
                        .normal_layout
                        .is_some_and(|layout| layout.maximized),
                });
            }
            Err(error) => {
                if apply_compact(window, Some(compact_bounds)).is_err() {
                    log::warn!("Could not recover the compact window.");
                }
                return Err(error);
            }
        }
        preferences.compact_bounds = None;
    } else {
        let layout = capture_normal(window, *normal, preferences.normal_layout)?;
        if let Err(error) = apply_compact(window, None) {
            if restore_normal(window, layout, true)
                .and_then(|_| window.set_always_on_top(preferences.keep_on_top))
                .is_err()
            {
                log::warn!("Could not recover the normal window.");
            }
            return Err(error);
        }
        preferences.normal_layout = layout;
    }

    preferences.compact = !preferences.compact;
    settings.set_window_preferences(account, preferences);
    crate::thumbbar::refresh(window.app_handle());
    Ok(true)
}

pub fn toggle_on_top(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(account) = Account::from_label(window.label()) else {
        return Ok(());
    };
    if !crate::hello::allows_window_mode(window) {
        return Ok(());
    }
    let settings = window
        .try_state::<SettingsStore>()
        .ok_or_else(|| std::io::Error::other("Settings are unavailable."))?;
    let mut preferences = settings.window_preferences(account);
    if !preferences.compact {
        let keep_on_top = !preferences.keep_on_top;
        window.set_always_on_top(keep_on_top)?;
        preferences.keep_on_top = keep_on_top;
        settings.set_window_preferences(account, preferences);
    }
    Ok(())
}

fn remember_normal(window: &WebviewWindow) {
    if let (Some(settings), Some(normal), Some(account)) = (
        window.try_state::<SettingsStore>(),
        window.try_state::<NormalState>(),
        Account::from_label(window.label()),
    ) && let Ok(mut normal) = normal.0[account.index()].try_lock()
        && !settings.window_preferences(account).compact
        && let Ok(layout) = capture_normal(window, *normal, None)
    {
        *normal = layout;
    }
}

pub fn save(window: &WebviewWindow) {
    let (Some(settings), Some(normal), Some(account)) = (
        window.try_state::<SettingsStore>(),
        window.try_state::<NormalState>(),
        Account::from_label(window.label()),
    ) else {
        return;
    };
    let Ok(normal) = normal.0[account.index()].try_lock() else {
        return;
    };
    let mut preferences = settings.window_preferences(account);
    if preferences.compact {
        if matches!(window.is_minimized(), Ok(false)) && matches!(window.is_maximized(), Ok(false))
        {
            preferences.compact_bounds = Bounds::read(window).ok().or(preferences.compact_bounds);
        }
    } else if let Ok(layout) = capture_normal(window, *normal, preferences.normal_layout) {
        preferences.normal_layout = layout;
    }
    settings.set_window_preferences(account, preferences);
}

fn capture_normal(
    window: &WebviewWindow,
    remembered: Option<NormalLayout>,
    saved: Option<NormalLayout>,
) -> tauri::Result<Option<NormalLayout>> {
    if window.is_minimized()? {
        return Ok(remembered.or(saved));
    }
    if window.is_visible()? && window.is_maximized()? {
        return Ok(remembered.or(saved).map(|layout| NormalLayout {
            maximized: true,
            ..layout
        }));
    }
    Ok(Some(NormalLayout {
        bounds: Bounds::read(window)?,
        maximized: false,
    }))
}

fn set_background(window: &WebviewWindow, theme: Theme) {
    let color = if theme == Theme::Dark {
        Color(0x20, 0x21, 0x24, 0xff)
    } else {
        Color(0xff, 0xff, 0xff, 0xff)
    };
    if window.set_background_color(Some(color)).is_err() {
        log::warn!("Could not update the window background.");
    }
}

fn legacy_layout(window: &WebviewWindow) -> Option<NormalLayout> {
    let app = window.app_handle();
    if crate::storage::is_portable(app) {
        return None;
    }
    let path = crate::storage::settings_dir(app).ok()?.join(app.filename());
    let file = File::open(path).ok()?;
    let mut layouts: std::collections::HashMap<String, LegacyLayout> =
        serde_json::from_reader(BufReader::new(file)).ok()?;
    Some(layouts.remove(window.label())?.into())
}

fn restore_normal(
    window: &WebviewWindow,
    layout: Option<NormalLayout>,
    allow_maximized: bool,
) -> tauri::Result<Bounds> {
    if window.is_maximized()? {
        window.unmaximize()?;
    }
    window.set_min_size(Some(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT)))?;
    if let Some(layout) = layout {
        let rect = layout.bounds.rect();
        if is_on_screen(window, rect)? {
            window.set_position(rect.position)?;
            window.set_size(rect.size)?;
        } else {
            window.set_size(rect.size)?;
            if let Some(primary) = window.primary_monitor()? {
                let area = primary.work_area();
                let size = window.outer_size()?;
                let center = |start: i32, available: u32, used: u32| {
                    start.saturating_add((available.saturating_sub(used) / 2) as i32)
                };
                window.set_position(PhysicalPosition::new(
                    center(area.position.x, area.size.width, size.width),
                    center(area.position.y, area.size.height, size.height),
                ))?;
            }
        }
    }
    let bounds = Bounds::read(window)?;
    if allow_maximized && layout.is_some_and(|layout| layout.maximized) && window.is_visible()? {
        window.maximize()?;
    }
    Ok(bounds)
}

fn apply_compact(window: &WebviewWindow, saved: Option<Bounds>) -> tauri::Result<()> {
    let monitor = window
        .current_monitor()?
        .or(window.primary_monitor()?)
        .ok_or_else(|| std::io::Error::other("No work area for the compact window."))?;
    if window.is_visible()? && window.is_maximized()? {
        window.unmaximize()?;
    }
    if window.is_visible()? && window.is_minimized()? {
        window.unminimize()?;
    }
    window.set_min_size(None::<LogicalSize<f64>>)?;
    if let Some(saved) = saved.filter(|saved| saved.width > 0 && saved.height > 0)
        && is_on_screen(window, saved.rect())?
    {
        window.set_position(saved.rect().position)?;
        window.set_size(saved.rect().size)?;
    } else {
        let target = compact_rect(*monitor.work_area(), monitor.scale_factor());
        let inner = window.inner_size()?;
        let outer = window.outer_size()?;
        window.set_size(PhysicalSize::new(
            target
                .size
                .width
                .saturating_sub(outer.width.saturating_sub(inner.width))
                .max(1),
            target
                .size
                .height
                .saturating_sub(outer.height.saturating_sub(inner.height))
                .max(1),
        ))?;
        window.set_position(target.position)?;
    }
    window.set_always_on_top(true)
}

fn compact_rect(area: ScreenRect, scale: f64) -> ScreenRect {
    let width = (COMPACT_WIDTH * scale).round() as u32;
    let height = (COMPACT_HEIGHT * scale).round() as u32;
    let size = PhysicalSize::new(width.min(area.size.width), height.min(area.size.height));
    ScreenRect {
        position: PhysicalPosition::new(
            area.position
                .x
                .saturating_add((area.size.width - size.width) as i32),
            area.position
                .y
                .saturating_add((area.size.height - size.height) as i32),
        ),
        size,
    }
}

fn is_on_screen(window: &WebviewWindow, bounds: ScreenRect) -> tauri::Result<bool> {
    Ok(window
        .available_monitors()?
        .iter()
        .any(|display| overlaps(bounds, *display.work_area())))
}

fn overlaps(a: ScreenRect, b: ScreenRect) -> bool {
    let axis = |start_a: i32, length_a: u32, start_b: i32, length_b: u32| {
        let (a, b) = (i64::from(start_a), i64::from(start_b));
        length_a > 0 && length_b > 0 && a < b + i64::from(length_b) && b < a + i64::from(length_a)
    };
    axis(a.position.x, a.size.width, b.position.x, b.size.width)
        && axis(a.position.y, a.size.height, b.position.y, b.size.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, width: u32, height: u32) -> ScreenRect {
        ScreenRect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        }
    }

    #[test]
    fn anchors_to_the_monitor_work_area_at_each_scale() {
        for (work, scale, expected) in [
            (rect(0, 0, 1920, 1040), 1.0, rect(1500, 360, 420, 680)),
            (rect(48, 0, 1872, 1080), 1.0, rect(1500, 400, 420, 680)),
            (rect(0, 48, 1920, 1032), 1.0, rect(1500, 400, 420, 680)),
            (rect(-2560, 0, 2560, 1360), 1.5, rect(-630, 340, 630, 1020)),
            (rect(48, 60, 300, 450), 2.0, rect(48, 60, 300, 450)),
        ] {
            let actual = compact_rect(work, scale);
            assert_eq!(
                (actual.position, actual.size),
                (expected.position, expected.size)
            );
        }
    }

    #[test]
    fn detects_saved_positions_on_other_displays_or_off_screen() {
        let primary = rect(0, 0, 1920, 1040);
        let secondary = rect(-1920, 0, 1920, 1080);
        let detached = rect(-1600, 100, 1100, 720);
        assert!(overlaps(detached, secondary));
        assert!(!overlaps(detached, primary));
        assert!(overlaps(rect(-50, 50, 500, 500), primary));
        assert!(!overlaps(rect(1920, 100, 500, 500), primary));
        assert!(!overlaps(rect(100, 1040, 500, 500), primary));
        assert!(!overlaps(rect(10, 10, 0, 500), primary));
    }

    #[test]
    fn reads_the_normal_position_of_a_maximized_legacy_window() {
        let layout = NormalLayout::from(LegacyLayout {
            x: 0,
            y: 0,
            prev_x: -1500,
            prev_y: 100,
            width: 1100,
            height: 720,
            maximized: true,
        });
        assert!(layout.maximized);
        assert_eq!(
            layout.bounds.rect().position,
            PhysicalPosition::new(-1500, 100)
        );
    }
}
