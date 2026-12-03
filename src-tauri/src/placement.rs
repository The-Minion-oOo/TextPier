use std::{fs::File, io::BufReader};

use serde::Deserialize;
use tauri::{
    Manager, PhysicalPosition, PhysicalRect, PhysicalSize, Theme, WebviewWindow, WindowEvent,
    window::{Color, Monitor},
};
use tauri_plugin_window_state::{AppHandleExt, StateFlags, WindowExt};

pub const SAVED_STATE: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED);

type ScreenRect = PhysicalRect<i32, u32>;

// The window-state plugin owns this file and restores its state. Read the
// saved normal bounds to choose a fallback when that display is gone.
#[derive(Deserialize)]
struct SavedBounds {
    x: i32,
    y: i32,
    prev_x: i32,
    prev_y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

impl SavedBounds {
    fn bounds(&self) -> ScreenRect {
        let (x, y) = if self.maximized {
            (self.prev_x, self.prev_y)
        } else {
            (self.x, self.y)
        };
        ScreenRect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(self.width, self.height),
        }
    }
}

pub fn prepare(window: &WebviewWindow) {
    if restore(window).is_err() {
        log::warn!("Could not restore the saved window placement.");
    }

    if let Ok(theme) = window.theme() {
        set_background(window, theme);
    }
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    window.on_window_event(move |event| {
        if let WindowEvent::ThemeChanged(theme) = event
            && let Some(window) = app.get_webview_window(&label)
        {
            set_background(&window, *theme);
        }
    });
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

fn restore(window: &WebviewWindow) -> tauri::Result<()> {
    if let Some(saved) = saved_bounds(window) {
        let monitors = window.available_monitors()?;
        if !monitors
            .iter()
            .any(|display| overlaps(saved, *display.work_area()))
            && let Some(primary) = window.primary_monitor()?
        {
            window.restore_state(StateFlags::SIZE)?;
            center_on_primary(window, &primary)?;
            return window.restore_state(StateFlags::MAXIMIZED);
        }
    }

    window.restore_state(SAVED_STATE)
}

fn saved_bounds(window: &WebviewWindow) -> Option<ScreenRect> {
    let app = window.app_handle();
    let path = app.path().app_config_dir().ok()?.join(app.filename());
    let file = File::open(path).ok()?;
    let mut states: std::collections::HashMap<String, SavedBounds> =
        serde_json::from_reader(BufReader::new(file)).ok()?;
    Some(states.remove(window.label())?.bounds())
}

fn center_on_primary(window: &WebviewWindow, primary: &Monitor) -> tauri::Result<()> {
    let area = primary.work_area();
    let size = window.outer_size()?;
    let centered_axis = |start: i32, available: u32, used: u32| {
        start.saturating_add((available.saturating_sub(used) / 2) as i32)
    };
    window.set_position(PhysicalPosition::new(
        centered_axis(area.position.x, area.size.width, size.width),
        centered_axis(area.position.y, area.size.height, size.height),
    ))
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
    fn uses_the_normal_position_of_a_maximized_window() {
        let state = SavedBounds {
            x: 0,
            y: 0,
            prev_x: -1500,
            prev_y: 100,
            width: 1100,
            height: 720,
            maximized: true,
        };
        assert_eq!(state.bounds().position, PhysicalPosition::new(-1500, 100));
    }
}
