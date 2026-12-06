use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use tauri::{AppHandle, Manager, WebviewWindow};

use crate::{MAIN_WINDOW, bridge, notify, settings::SettingsStore};

const DELAY: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct UnreadFallback {
    count: Option<u32>,
    pending: Option<Rise>,
    recent_page_toast: Option<Instant>,
}

struct Rise {
    at: Instant,
    increase: u32,
}

#[derive(Debug, PartialEq, Eq)]
enum Change {
    Unchanged,
    ScheduleToast,
    ClearHistory,
}

impl UnreadFallback {
    fn observe(&mut self, count: u32, now: Instant, eligible: bool) -> Change {
        let previous = self.count.replace(count);
        if count == 0 && previous.is_some_and(|previous| previous > 0) {
            self.cancel();
            return Change::ClearHistory;
        }
        if !eligible || previous.is_some_and(|previous| count < previous) {
            self.cancel();
            return Change::Unchanged;
        }
        let Some(previous) = previous.filter(|&previous| count > previous) else {
            return Change::Unchanged;
        };
        if self
            .recent_page_toast
            .take()
            .is_some_and(|shown| now.saturating_duration_since(shown) <= DELAY)
        {
            return Change::Unchanged;
        }
        let increase = count - previous;
        if let Some(pending) = &mut self.pending {
            pending.increase += increase;
            return Change::Unchanged;
        }
        self.pending = Some(Rise { at: now, increase });
        Change::ScheduleToast
    }

    fn page_toast(&mut self, now: Instant) {
        // A page toast can reach Rust before or after the debounced title change.
        self.recent_page_toast = self.pending.take().is_none().then_some(now);
    }

    fn cancel(&mut self) {
        self.pending = None;
        self.recent_page_toast = None;
    }

    fn due(&mut self, now: Instant, eligible: bool) -> Option<u32> {
        if !eligible {
            self.cancel();
            return None;
        }
        if now.saturating_duration_since(self.pending.as_ref()?.at) < DELAY {
            return None;
        }
        self.pending.take().map(|pending| pending.increase)
    }
}

fn with_state<T>(app: &AppHandle, update: impl FnOnce(&mut UnreadFallback) -> T) -> Option<T> {
    let state = app.try_state::<Mutex<UnreadFallback>>()?;
    let mut state = state.lock().ok()?;
    Some(update(&mut state))
}

fn eligible(window: &WebviewWindow) -> bool {
    window
        .try_state::<SettingsStore>()
        .is_some_and(|settings| bridge::allows_notification(window, &settings))
}

pub fn observe(window: &WebviewWindow, count: u32) {
    let app = window.app_handle();
    let can_notify = eligible(window);
    match with_state(app, |state| {
        state.observe(count, Instant::now(), can_notify)
    }) {
        Some(Change::ClearHistory) => notify::clear_history(app),
        Some(Change::ScheduleToast) => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(DELAY).await;
                let handle = app.clone();
                if app.run_on_main_thread(move || send_due(&handle)).is_err() {
                    log::warn!("Could not schedule an unread notification.");
                }
            });
        }
        Some(Change::Unchanged) | None => {}
    }
}

fn send_due(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    let now = Instant::now();
    let can_notify = bridge::from_messages(&window) && eligible(&window);
    if let Some(Some(increase)) = with_state(app, |state| state.due(now, can_notify))
        && bridge::take_notification_slot(app, now)
    {
        notify::show_unread(app, increase);
    }
}

pub fn record_page_toast(app: &AppHandle, now: Instant) {
    with_state(app, |state| state.page_toast(now));
}

pub fn cancel(app: &AppHandle) {
    with_state(app, UnreadFallback::cancel);
}

pub fn reset(app: &AppHandle) {
    with_state(app, |state| *state = UnreadFallback::default());
}

#[cfg(test)]
mod tests {
    use super::{Change::*, DELAY, UnreadFallback};
    use std::time::{Duration, Instant};

    #[test]
    fn waits_for_an_uncovered_rise_and_combines_increases() {
        let mut fallback = UnreadFallback::default();
        let start = Instant::now();
        assert_eq!(fallback.observe(4, start, true), Unchanged);
        assert_eq!(fallback.observe(5, start, true), ScheduleToast);
        assert_eq!(
            fallback.observe(7, start + Duration::from_secs(1), true),
            Unchanged
        );
        assert_eq!(fallback.due(start + Duration::from_secs(2), true), None);
        assert_eq!(fallback.due(start + DELAY, true), Some(3));
        assert_eq!(fallback.due(start + DELAY, true), None);
    }

    #[test]
    fn suppresses_a_rise_covered_by_a_page_toast_in_either_order() {
        let mut fallback = UnreadFallback::default();
        let start = Instant::now();
        assert_eq!(fallback.observe(4, start, true), Unchanged);
        assert_eq!(fallback.observe(5, start, true), ScheduleToast);
        fallback.page_toast(start + Duration::from_secs(1));
        assert_eq!(fallback.due(start + DELAY, true), None);

        let later = start + DELAY;
        fallback.page_toast(later);
        assert_eq!(
            fallback.observe(6, later + Duration::from_secs(1), true),
            Unchanged
        );
        assert_eq!(fallback.due(later + DELAY, true), None);

        let another = later + DELAY;
        assert_eq!(fallback.observe(7, another, true), ScheduleToast);
        assert_eq!(fallback.due(another + DELAY, true), Some(1));
    }

    #[test]
    fn a_muted_page_notification_covers_its_rise_without_hiding_the_next_rise() {
        let mut fallback = UnreadFallback::default();
        let start = Instant::now();
        assert_eq!(fallback.observe(0, start, true), Unchanged);
        fallback.page_toast(start);
        assert_eq!(fallback.observe(1, start, true), Unchanged);
        assert_eq!(fallback.due(start + DELAY, true), None);

        let later = start + DELAY * 2;
        assert_eq!(fallback.observe(2, later, true), ScheduleToast);
        assert_eq!(fallback.due(later + DELAY, true), Some(1));
    }

    #[test]
    fn cancels_on_a_decrease() {
        let mut fallback = UnreadFallback::default();
        let start = Instant::now();
        assert_eq!(fallback.observe(3, start, true), Unchanged);
        assert_eq!(fallback.observe(4, start, true), ScheduleToast);
        assert_eq!(
            fallback.observe(2, start + Duration::from_secs(1), true),
            Unchanged
        );
        assert_eq!(fallback.due(start + DELAY, true), None);
    }

    #[test]
    fn clears_history_only_when_a_positive_count_reaches_zero() {
        let mut fallback = UnreadFallback::default();
        let start = Instant::now();
        assert_eq!(fallback.observe(0, start, true), Unchanged);
        assert_eq!(fallback.observe(1, start, true), ScheduleToast);
        assert_eq!(fallback.observe(2, start, true), Unchanged);
        // Clearing still applies when the window is focused or quiet time is active.
        assert_eq!(fallback.observe(0, start, false), ClearHistory);
        assert_eq!(fallback.observe(0, start, true), Unchanged);
        assert_eq!(fallback.due(start + DELAY, true), None);
    }

    #[test]
    fn respects_focus_and_quiet_time_at_the_rise_and_at_delivery() {
        let mut fallback = UnreadFallback::default();
        let start = Instant::now();
        assert_eq!(fallback.observe(0, start, true), Unchanged);
        // A rise while focused is not scheduled.
        assert_eq!(fallback.observe(1, start, false), Unchanged);
        assert_eq!(fallback.observe(2, start, true), ScheduleToast);
        // Quiet time can begin while a rise is waiting.
        assert_eq!(fallback.due(start + DELAY, false), None);
        assert_eq!(fallback.due(start + DELAY, true), None);
        // Focusing the window also cancels a pending toast if it is hidden again.
        assert_eq!(fallback.observe(3, start + DELAY, true), ScheduleToast);
        fallback.cancel();
        assert_eq!(fallback.due(start + DELAY * 2, true), None);
    }
}
