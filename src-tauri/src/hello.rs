use serde::{Deserialize, Serialize};
use tauri::{AppHandle, WebviewWindow};

#[cfg(not(windows))]
use crate::settings_window::Page;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Off,
    Startup,
    AwayFive,
    AwayFifteen,
    EveryOpen,
}

impl Mode {
    pub const CHOICES: [(&str, &str, Self); 5] = [
        ("hello-off", "off", Self::Off),
        ("hello-startup", "hello_startup", Self::Startup),
        ("hello-away-five", "hello_away_five", Self::AwayFive),
        (
            "hello-away-fifteen",
            "hello_away_fifteen",
            Self::AwayFifteen,
        ),
        ("hello-every-open", "hello_every_open", Self::EveryOpen),
    ];

    pub fn enabled(self) -> bool {
        self != Self::Off
    }

    #[cfg(any(windows, test))]
    fn away_limit(self) -> Option<std::time::Duration> {
        match self {
            Self::AwayFive => Some(std::time::Duration::from_secs(300)),
            Self::AwayFifteen => Some(std::time::Duration::from_secs(900)),
            _ => None,
        }
    }
}

// Time since Windows started, including time asleep.
#[cfg(any(windows, test))]
type Moment = std::time::Duration;

#[derive(Clone, Copy)]
pub enum Status {
    Checking,
    Unavailable,
    Locked,
    Ready,
}

#[cfg(any(windows, test))]
mod gate {
    use std::time::Duration;

    use super::{Mode, Moment};

    #[derive(Debug, Eq, PartialEq)]
    pub enum Open {
        Show,
        Wait,
        Verify(u64),
    }

    pub struct Gate {
        pub mode: Mode,
        pub locked: bool,
        session_locked: bool,
        hidden_since: Option<Moment>,
        verified_at: Option<Moment>,
        observed_at: Moment,
        attempt: Option<u64>,
        next_attempt: u64,
    }

    impl Gate {
        pub fn new(mode: Mode, now: Moment) -> Self {
            Self {
                mode,
                locked: mode.enabled(),
                session_locked: false,
                hidden_since: Some(now),
                verified_at: None,
                observed_at: now,
                attempt: None,
                next_attempt: 0,
            }
        }

        pub fn set_mode(&mut self, mode: Mode, now: Moment) {
            self.mode = mode;
            self.observed_at = now;
            self.locked = mode == Mode::EveryOpen && self.hidden_since.is_some();
            self.attempt = None;
            self.verified_at = mode.enabled().then_some(now);
            self.hidden_since = self.hidden_since.map(|_| now);
        }

        pub fn observe(&mut self, now: Moment, hidden: bool, idle: Duration) {
            let unobserved = now.saturating_sub(self.observed_at);
            self.observed_at = now;
            if hidden {
                self.hidden_since.get_or_insert(now);
                self.locked |= self.mode == Mode::EveryOpen;
            } else {
                self.hidden_since = None;
            }
            if let Some(limit) = self.mode.away_limit() {
                let hidden_for = self
                    .hidden_since
                    .map_or(Duration::ZERO, |since| now.saturating_sub(since));
                let idle = self
                    .verified_at
                    .map_or(idle, |since| idle.min(now.saturating_sub(since)));
                // The input that wakes the PC resets the idle time from before sleep.
                self.locked |= hidden_for >= limit || idle >= limit || unobserved >= limit;
            }
        }

        pub fn open(&mut self, now: Moment, hidden: bool, idle: Duration) -> Open {
            self.observe(now, hidden, idle);
            if self.session_locked || self.attempt.is_some() {
                return Open::Wait;
            }
            if !self.locked {
                self.hidden_since = None;
                return Open::Show;
            }
            self.next_attempt += 1;
            self.attempt = Some(self.next_attempt);
            Open::Verify(self.next_attempt)
        }

        pub fn complete(&mut self, attempt: u64, verified: bool, now: Moment) -> bool {
            if !self.finish_attempt(attempt, verified) {
                return false;
            }
            self.verified_at = Some(now);
            self.observed_at = now;
            self.hidden_since = None;
            self.locked = false;
            true
        }

        pub fn finish_attempt(&mut self, attempt: u64, verified: bool) -> bool {
            if self.attempt != Some(attempt) {
                return false;
            }
            self.attempt = None;
            verified && !self.session_locked
        }

        pub fn lock(&mut self) {
            self.locked |= self.mode.enabled();
            self.attempt = None;
        }

        pub fn session_changed(&mut self, locked: bool) {
            self.session_locked = locked;
            if locked {
                self.attempt = None;
            }
        }

        pub fn allows_window_mode(&self, visible: bool) -> bool {
            visible && !self.locked && !self.session_locked && self.attempt.is_none()
        }

        pub fn reset_window(&mut self, now: Moment) {
            *self = Self {
                next_attempt: self.next_attempt,
                session_locked: self.session_locked,
                ..Self::new(self.mode, now)
            };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const NOW: Moment = Moment::from_secs(10_000);

        #[test]
        fn new_and_recreated_windows_verify_in_every_enabled_mode() {
            let now = NOW;
            for (_, _, mode) in Mode::CHOICES {
                let mut gate = Gate::new(mode, now);
                assert_eq!(gate.allows_window_mode(true), !mode.enabled());
                assert!(!gate.allows_window_mode(false));
                if mode.enabled() {
                    assert_eq!(gate.open(now, true, Duration::ZERO), Open::Verify(1));
                    assert!(gate.complete(1, true, now));
                    assert!(gate.allows_window_mode(true));
                    gate.reset_window(now);
                    assert_eq!(gate.open(now, true, Duration::ZERO), Open::Verify(2));
                } else {
                    gate.reset_window(now);
                    assert_eq!(gate.open(now, true, Duration::ZERO), Open::Show);
                }
            }
        }

        #[test]
        fn startup_waits_for_success_and_retries_after_cancel() {
            let now = NOW;
            let mut gate = Gate::new(Mode::Startup, now);
            assert_eq!(gate.open(now, true, Duration::ZERO), Open::Verify(1));
            assert_eq!(gate.open(now, true, Duration::ZERO), Open::Wait);
            assert!(!gate.complete(1, false, now));
            assert_eq!(gate.open(now, true, Duration::ZERO), Open::Verify(2));
            assert!(!gate.complete(1, true, now));
            assert!(gate.complete(2, true, now));
            assert_eq!(gate.open(now, true, Duration::ZERO), Open::Show);
        }

        #[test]
        fn away_modes_lock_at_either_threshold() {
            let now = NOW;
            for (mode, secs) in [(Mode::AwayFive, 300), (Mode::AwayFifteen, 900)] {
                let limit = Duration::from_secs(secs);
                let mut hidden = Gate::new(mode, now);
                let mut idle = Gate::new(mode, now);
                assert_eq!(hidden.open(now, true, Duration::ZERO), Open::Verify(1));
                assert!(hidden.complete(1, true, now));
                hidden.observe(now, true, Duration::ZERO);
                hidden.observe(now + limit - Duration::from_secs(1), true, Duration::ZERO);
                assert!(!hidden.locked);
                assert_eq!(
                    hidden.open(now + limit, true, Duration::ZERO),
                    Open::Verify(2)
                );
                assert_eq!(idle.open(now, true, Duration::ZERO), Open::Verify(1));
                assert!(idle.complete(1, true, now));
                idle.observe(now, false, Duration::ZERO);
                idle.observe(now + limit, false, limit);
                assert!(idle.locked);
                assert_eq!(
                    idle.open(now + limit, true, Duration::ZERO),
                    Open::Verify(2)
                );
                assert!(idle.complete(2, true, now + limit));
                idle.observe(now + limit, false, limit);
                assert!(!idle.locked);
            }
        }

        #[test]
        fn every_open_locks_when_hidden_and_ignores_a_stale_windows_result() {
            let now = NOW;
            let mut gate = Gate::new(Mode::EveryOpen, now);
            assert_eq!(gate.open(now, true, Duration::ZERO), Open::Verify(1));
            gate.session_changed(true);
            assert_eq!(gate.open(now, true, Duration::ZERO), Open::Wait);
            gate.session_changed(false);
            assert!(!gate.complete(1, true, now));
            assert_eq!(gate.open(now, true, Duration::ZERO), Open::Verify(2));
            assert!(gate.complete(2, true, now));
            assert_eq!(gate.open(now, false, Duration::ZERO), Open::Show);
            assert_eq!(gate.open(now, true, Duration::ZERO), Open::Verify(3));
        }

        #[test]
        fn away_modes_lock_after_a_gap_that_hides_the_idle_time() {
            let now = NOW;
            for (mode, secs) in [(Mode::AwayFive, 300), (Mode::AwayFifteen, 900)] {
                let limit = Duration::from_secs(secs);
                let mut gate = Gate::new(mode, now);
                assert_eq!(gate.open(now, true, Duration::ZERO), Open::Verify(1));
                assert!(gate.complete(1, true, now));
                gate.observe(now, false, Duration::ZERO);
                let before = now + limit - Duration::from_secs(1);
                gate.observe(before, false, Duration::ZERO);
                assert!(!gate.locked);
                gate.observe(before + limit, false, Duration::ZERO);
                assert!(gate.locked);
            }
            let mut startup = Gate::new(Mode::Startup, now);
            assert_eq!(startup.open(now, true, Duration::ZERO), Open::Verify(1));
            assert!(startup.complete(1, true, now));
            startup.observe(now + Duration::from_secs(3_600), false, Duration::ZERO);
            assert!(!startup.locked);
        }

        #[test]
        fn locking_now_asks_again_and_ignores_the_open_prompt() {
            for (_, _, mode) in Mode::CHOICES {
                let mut gate = Gate::new(mode, NOW);
                if let Open::Verify(attempt) = gate.open(NOW, true, Duration::ZERO) {
                    assert!(gate.complete(attempt, true, NOW));
                }
                assert!(!gate.locked);
                gate.lock();
                assert_eq!(gate.locked, mode.enabled());
                if let Open::Verify(attempt) = gate.open(NOW, true, Duration::ZERO) {
                    gate.lock();
                    assert!(!gate.complete(attempt, true, NOW));
                    assert!(gate.locked);
                }
            }
        }

        #[test]
        fn choosing_off_after_unlock_leaves_future_opens_ungated() {
            let now = NOW;
            let mut gate = Gate::new(Mode::Off, now);
            assert_eq!(gate.open(now, true, Duration::from_secs(900)), Open::Show);
            gate.observe(now, false, Duration::ZERO);
            gate.set_mode(Mode::EveryOpen, now);
            assert_eq!(gate.open(now, true, Duration::ZERO), Open::Verify(1));
            assert!(gate.complete(1, true, now));
            gate.set_mode(Mode::Off, now);
            assert_eq!(gate.open(now, true, Duration::from_secs(900)), Open::Show);
        }
    }
}

#[cfg(windows)]
pub use native::{
    allows_window_mode, check_find, check_open, is_locked, lock_now, observe_hidden, open_settings,
    option, reset_second, select, session_changed, settings_access_allowed, settings_closed, start,
    toggle_second_account,
};

#[cfg(not(windows))]
pub fn start(_: &WebviewWindow) {}

#[cfg(not(windows))]
pub fn observe_hidden(_: &WebviewWindow) {}

#[cfg(not(windows))]
pub fn reset_second(_: &AppHandle) {}

#[cfg(not(windows))]
pub fn check_open(window: &WebviewWindow) {
    crate::show_messages_window(window);
}

#[cfg(not(windows))]
pub fn check_find(_: &WebviewWindow) {}

#[cfg(not(windows))]
pub fn open_settings(app: &AppHandle, page: Page) {
    crate::settings_window::open(app, page);
}

#[cfg(not(windows))]
pub fn lock_now(_: &AppHandle) {}

#[cfg(not(windows))]
pub fn toggle_second_account(app: &AppHandle) {
    crate::accounts::set_second(app, !crate::accounts::second_enabled(app), true);
}

#[cfg(not(windows))]
pub fn allows_window_mode(window: &WebviewWindow) -> bool {
    matches!(window.is_visible(), Ok(true)) && matches!(window.is_minimized(), Ok(false))
}

#[cfg(not(windows))]
pub fn settings_access_allowed(_: &AppHandle) -> bool {
    true
}

#[cfg(not(windows))]
pub fn settings_closed(_: &AppHandle) {}

#[cfg(not(windows))]
pub fn option(_: &AppHandle) -> Status {
    Status::Unavailable
}

#[cfg(not(windows))]
pub fn select(_: &AppHandle, _: Mode) {}

#[cfg(windows)]
mod native {
    use std::{sync::Mutex, time::Duration};

    use tauri::Manager;
    use windows::{
        Security::Credentials::UI::{
            UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
        },
        Win32::{Foundation::HWND, System::WinRT::IUserConsentVerifierInterop},
        core::{HSTRING, factory},
    };
    use windows_future::IAsyncOperation;
    use windows_sys::Win32::{
        System::SystemInformation::{GetTickCount, GetTickCount64},
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };

    use super::{
        AppHandle, Mode, Moment, Status, WebviewWindow,
        gate::{Gate, Open},
    };
    use crate::{
        accounts::Account, code_clipboard, locale::Locale, notify, settings::SettingsStore,
        settings_window::Page,
    };

    #[derive(Clone, Copy)]
    enum Destination {
        Messages(Account),
        Find(Account),
        Settings(Page),
        ToggleSecond,
    }

    struct Runtime {
        gates: [Gate; 2],
        availability: Status,
        session_locked: bool,
        settings_allowed_at: Option<Moment>,
        away_checked_at: Moment,
        waiting_for_availability: Option<Destination>,
        verifying: Option<(Account, u64)>,
    }

    impl Runtime {
        fn new(mode: Mode, now: Moment) -> Self {
            Self {
                gates: [Gate::new(mode, now), Gate::new(mode, now)],
                availability: Status::Checking,
                session_locked: false,
                settings_allowed_at: None,
                away_checked_at: now,
                waiting_for_availability: None,
                verifying: None,
            }
        }

        fn mode(&self) -> Mode {
            self.gates[Account::Main.index()].mode
        }

        fn wait_for_hello(&mut self, destination: Destination) -> bool {
            if !self.mode().enabled() || matches!(self.availability, Status::Ready) {
                return false;
            }
            self.waiting_for_availability = Some(destination);
            true
        }

        fn begin_recheck(&mut self) -> bool {
            if !matches!(self.availability, Status::Unavailable) {
                return false;
            }
            self.availability = Status::Checking;
            true
        }

        fn recheck_for_settings(&mut self, destination: Destination) -> bool {
            matches!(destination, Destination::Settings(_))
                && !self.mode().enabled()
                && self.begin_recheck()
        }

        fn availability_result(&mut self, available: bool) -> Result<Option<Destination>, ()> {
            self.availability = if available {
                Status::Ready
            } else {
                Status::Unavailable
            };
            let waiting = self.waiting_for_availability.take();
            if !available && waiting.is_some() && self.mode().enabled() {
                // A failed check consumes this open. Only a new request can try again.
                return Err(());
            }
            Ok(waiting)
        }

        fn change_gate<T>(
            &mut self,
            account: Account,
            change: impl FnOnce(&mut Gate) -> T,
        ) -> (T, bool) {
            let gate = &mut self.gates[account.index()];
            let was_locked = gate.locked;
            let result = change(gate);
            let close_settings =
                !was_locked && gate.locked && self.settings_allowed_at.take().is_some();
            (result, close_settings)
        }

        fn allow_settings(&mut self, allowed: bool, now: Moment) {
            self.settings_allowed_at = allowed.then_some(now);
            self.away_checked_at = now;
        }

        // An account that is already locked cannot close Settings by locking again.
        fn expire_settings(&mut self, now: Moment, idle: Duration) -> bool {
            let unchecked = now.saturating_sub(self.away_checked_at);
            self.away_checked_at = now;
            let expired = self
                .settings_allowed_at
                .zip(self.mode().away_limit())
                .is_some_and(|(allowed_at, limit)| {
                    unchecked >= limit || idle.min(now.saturating_sub(allowed_at)) >= limit
                });
            if expired {
                self.settings_allowed_at = None;
            }
            expired
        }

        fn set_mode(&mut self, mode: Mode, second_exists: bool) -> bool {
            let now = uptime();
            self.away_checked_at = now;
            let (_, close_main) = self.change_gate(Account::Main, |gate| gate.set_mode(mode, now));
            let close_second = if second_exists {
                self.change_gate(Account::Second, |gate| gate.set_mode(mode, now))
                    .1
            } else {
                // The next second account window starts locked in every enabled mode.
                let gate = &mut self.gates[Account::Second.index()];
                gate.mode = mode;
                gate.reset_window(now);
                false
            };
            self.verifying = None;
            close_main || close_second
        }

        // Return whether the lock is on.
        fn lock_all(&mut self) -> bool {
            if !self.mode().enabled() {
                return false;
            }
            for gate in &mut self.gates {
                gate.lock();
            }
            self.settings_allowed_at = None;
            self.waiting_for_availability = None;
            self.verifying = None;
            true
        }

        fn has_locked_window(&self, second_exists: bool) -> bool {
            self.gates[Account::Main.index()].locked
                || (second_exists && self.gates[Account::Second.index()].locked)
        }

        fn finish(
            &mut self,
            account: Account,
            attempt: u64,
            verified: bool,
            destination: Destination,
        ) -> bool {
            if self.verifying != Some((account, attempt)) {
                return false;
            }
            self.verifying = None;
            let gate = &mut self.gates[account.index()];
            match destination {
                Destination::Messages(_) | Destination::Find(_) => {
                    gate.complete(attempt, verified, uptime())
                }
                Destination::Settings(_) => {
                    // The Settings check leaves each account's next open protected.
                    let allowed = gate.finish_attempt(attempt, verified);
                    self.allow_settings(allowed, uptime());
                    allowed
                }
                Destination::ToggleSecond => gate.finish_attempt(attempt, verified),
            }
        }
    }

    pub fn start(window: &WebviewWindow) {
        let app = window.app_handle();
        let Some(settings) = app.try_state::<SettingsStore>() else {
            return;
        };
        let mode = settings.hello_lock();
        app.manage(Mutex::new(Runtime::new(mode, uptime())));
        if mode.enabled() {
            notify::clear_history(app);
        }
        check_availability(app);
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            let mut timer = tokio::time::interval(Duration::from_secs(1));
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                timer.tick().await;
                let Some(state) = handle.try_state::<Mutex<Runtime>>() else {
                    break;
                };
                let timed = state
                    .lock()
                    .is_ok_and(|runtime| runtime.mode().away_limit().is_some());
                if timed {
                    let app = handle.clone();
                    if handle
                        .run_on_main_thread(move || hide_when_away(&app))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        });
    }

    fn check_availability(app: &AppHandle) {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            let available = is_available().await;
            let app = handle.clone();
            if handle
                .run_on_main_thread(move || apply_availability(&app, available))
                .is_err()
            {
                log::warn!("Could not apply Windows Hello availability.");
            }
        });
    }

    async fn is_available() -> bool {
        let build = crate::window_frame::windows_build();
        if build != 0 && build < 22_000 {
            return false;
        }
        let Ok(check) = UserConsentVerifier::CheckAvailabilityAsync() else {
            return false;
        };
        check.await == Ok(UserConsentVerifierAvailability::Available)
    }

    fn apply_availability(app: &AppHandle, available: bool) {
        let Some(state) = app.try_state::<Mutex<Runtime>>() else {
            return;
        };
        let Ok(mut runtime) = state.lock() else {
            return;
        };
        let waiting = runtime.availability_result(available);
        drop(runtime);
        let Ok(waiting) = waiting else {
            let locale = Locale::current();
            tauri::async_runtime::spawn(async move {
                rfd::AsyncMessageDialog::new()
                    .set_title(locale.text("hello_title"))
                    .set_description(locale.text("hello_retry"))
                    .show()
                    .await;
            });
            return;
        };
        match waiting {
            Some(Destination::Messages(account)) => crate::focus_account(app, account),
            Some(Destination::Find(account)) => {
                if let Some(window) = account.window(app) {
                    check_find(&window);
                }
            }
            Some(Destination::Settings(page)) => open_settings(app, page),
            Some(Destination::ToggleSecond) => toggle_second_account(app),
            None => {}
        }
        crate::settings_window::refresh(app);
    }

    pub fn option(app: &AppHandle) -> Status {
        hide_when_away(app);
        let Some(state) = app.try_state::<Mutex<Runtime>>() else {
            return Status::Unavailable;
        };
        let second_exists = Account::Second.window(app).is_some();
        state
            .lock()
            .map_or(Status::Unavailable, |runtime| match runtime.availability {
                Status::Ready if runtime.has_locked_window(second_exists) => Status::Locked,
                status => status,
            })
    }

    pub fn select(app: &AppHandle, mode: Mode) {
        hide_when_away(app);
        let (Some(state), Some(settings)) = (
            app.try_state::<Mutex<Runtime>>(),
            app.try_state::<SettingsStore>(),
        ) else {
            return;
        };
        let second_exists = Account::Second.window(app).is_some();
        let Ok(mut runtime) = state.lock() else {
            return;
        };
        if !matches!(runtime.availability, Status::Ready)
            || runtime.has_locked_window(second_exists)
            || runtime.mode() == mode
        {
            return;
        }
        let was_enabled = runtime.mode().enabled();
        settings.set_hello_lock(mode);
        let close_settings = runtime.set_mode(mode, second_exists);
        drop(runtime);
        if close_settings {
            crate::settings_window::close(app);
            // Every open can close Settings before it can show the save warning.
            if settings.unsaved() {
                tauri::async_runtime::spawn(async {
                    rfd::AsyncMessageDialog::new()
                        .set_level(rfd::MessageLevel::Warning)
                        .set_title(Locale::current().text("settings_title"))
                        .set_description(Locale::current().text("settings_unsaved"))
                        .show()
                        .await;
                });
            }
        }
        if mode.enabled() && !was_enabled {
            notify::clear_history(app);
            code_clipboard::clear_on_exit(app);
        }
    }

    fn hidden(window: &WebviewWindow) -> bool {
        !matches!(window.is_visible(), Ok(true)) || !matches!(window.is_minimized(), Ok(false))
    }

    fn uptime() -> Moment {
        // Windows includes sleep and hibernation in this count.
        Duration::from_millis(unsafe { GetTickCount64() })
    }

    fn idle() -> Duration {
        let mut input = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // Both inputs to the subtraction are 32-bit Windows tick counts.
        if unsafe { GetLastInputInfo(&mut input) } == 0 {
            return Duration::ZERO;
        }
        Duration::from_millis(u64::from(
            unsafe { GetTickCount() }.wrapping_sub(input.dwTime),
        ))
    }

    pub fn observe_hidden(window: &WebviewWindow) {
        if let (Some(state), Some(account)) = (
            window.try_state::<Mutex<Runtime>>(),
            Account::from_label(window.label()),
        ) && state.lock().is_ok_and(|mut runtime| {
            runtime
                .change_gate(account, |gate| gate.observe(uptime(), true, idle()))
                .1
        }) {
            crate::settings_window::close(window.app_handle());
        }
    }

    pub fn reset_second(app: &AppHandle) {
        let second_exists = Account::Second.window(app).is_some();
        let close_settings = app.try_state::<Mutex<Runtime>>().is_some_and(|state| {
            state.lock().is_ok_and(|mut runtime| {
                runtime.gates[Account::Second.index()].reset_window(uptime());
                if runtime
                    .verifying
                    .is_some_and(|(account, _)| account == Account::Second)
                {
                    runtime.verifying = None;
                }
                if matches!(
                    runtime.waiting_for_availability,
                    Some(Destination::Messages(Account::Second))
                ) {
                    runtime.waiting_for_availability = None;
                }
                second_exists
                    && runtime.gates[Account::Second.index()].locked
                    && runtime.settings_allowed_at.take().is_some()
            })
        });
        if close_settings {
            crate::settings_window::close(app);
        }
    }

    fn hide_when_away(app: &AppHandle) {
        let Some(state) = app.try_state::<Mutex<Runtime>>() else {
            return;
        };
        let now = uptime();
        let idle = idle();
        if state
            .lock()
            .is_ok_and(|mut runtime| runtime.expire_settings(now, idle))
        {
            crate::settings_window::close(app);
        }
        for account in Account::ALL {
            let Some(window) = account.window(app) else {
                continue;
            };
            let is_hidden = hidden(&window);
            let Ok((locked, close_settings)) = state.lock().map(|mut runtime| {
                runtime.change_gate(account, |gate| {
                    gate.observe(now, is_hidden, idle);
                    gate.locked
                })
            }) else {
                continue;
            };
            if close_settings {
                crate::settings_window::close(app);
            }
            if locked && !is_hidden && window.hide().is_ok() {
                observe_hidden(&window);
            }
        }
    }

    pub fn session_changed(app: &AppHandle, locked: bool) {
        if let Some(state) = app.try_state::<Mutex<Runtime>>()
            && let Ok(mut runtime) = state.lock()
        {
            runtime.session_locked = locked;
            let block_open = locked && runtime.mode().enabled();
            for gate in &mut runtime.gates {
                gate.session_changed(block_open);
            }
            if locked {
                runtime.settings_allowed_at = None;
                runtime.waiting_for_availability = None;
                runtime.verifying = None;
            }
        }
        if locked {
            crate::settings_window::close(app);
        }
    }

    pub fn lock_now(app: &AppHandle) {
        let Some(state) = app.try_state::<Mutex<Runtime>>() else {
            return;
        };
        if !state.lock().is_ok_and(|mut runtime| runtime.lock_all()) {
            return;
        }
        crate::settings_window::close(app);
        for window in Account::ALL
            .into_iter()
            .filter_map(|account| account.window(app))
        {
            if window.hide().is_err() {
                log::warn!("Could not hide a locked window.");
            }
            observe_hidden(&window);
        }
    }

    pub fn settings_access_allowed(app: &AppHandle) -> bool {
        hide_when_away(app);
        app.try_state::<Mutex<Runtime>>().is_some_and(|state| {
            state.lock().is_ok_and(|runtime| {
                runtime.settings_allowed_at.is_some() && !runtime.session_locked
            })
        })
    }

    pub fn settings_closed(app: &AppHandle) {
        if let Some(state) = app.try_state::<Mutex<Runtime>>()
            && let Ok(mut runtime) = state.lock()
        {
            runtime.settings_allowed_at = None;
        }
    }

    pub fn is_locked(window: &WebviewWindow) -> bool {
        let (Some(account), Some(state)) = (
            Account::from_label(window.label()),
            window.try_state::<Mutex<Runtime>>(),
        ) else {
            return true;
        };
        state
            .lock()
            .map_or(true, |runtime| runtime.gates[account.index()].locked)
    }

    pub fn open_settings(app: &AppHandle, page: Page) {
        authorize_local_action(app, Destination::Settings(page));
    }

    pub fn toggle_second_account(app: &AppHandle) {
        authorize_local_action(app, Destination::ToggleSecond);
    }

    pub fn allows_window_mode(window: &WebviewWindow) -> bool {
        hide_when_away(window.app_handle());
        let visible = !hidden(window);
        let (Some(account), Some(state)) = (
            Account::from_label(window.label()),
            window.try_state::<Mutex<Runtime>>(),
        ) else {
            return false;
        };
        state.lock().is_ok_and(|runtime| {
            !runtime.session_locked && runtime.gates[account.index()].allows_window_mode(visible)
        })
    }

    fn authorize_local_action(app: &AppHandle, destination: Destination) {
        hide_when_away(app);
        let Some(state) = app.try_state::<Mutex<Runtime>>() else {
            return;
        };
        let Some(main) = Account::Main.window(app) else {
            return;
        };
        let second = Account::Second.window(app);
        let Ok(mut runtime) = state.lock() else {
            return;
        };
        if runtime.session_locked {
            return;
        }
        if runtime.verifying.is_some() {
            return;
        }
        let owner = if runtime.gates[Account::Main.index()].locked {
            Some((Account::Main, main.clone()))
        } else {
            second
                .filter(|_| runtime.gates[Account::Second.index()].locked)
                .map(|window| (Account::Second, window))
        };
        if matches!(destination, Destination::Settings(_)) {
            runtime.allow_settings(owner.is_none(), uptime());
        }
        // A busy verifier at launch must not disable the lock selector for the session.
        let retry = runtime.recheck_for_settings(destination);
        drop(runtime);
        if retry {
            check_availability(app);
        }
        if let Some((account, window)) = owner {
            crate::settings_window::close(app);
            check_destination(&window, account, destination);
        } else {
            show_destination(&main, destination);
        }
    }

    pub fn check_open(window: &WebviewWindow) {
        if let Some(account) = Account::from_label(window.label()) {
            check_destination(window, account, Destination::Messages(account));
        }
    }

    pub fn check_find(window: &WebviewWindow) {
        if let Some(account) = Account::from_label(window.label()) {
            check_destination(window, account, Destination::Find(account));
        }
    }

    fn check_destination(window: &WebviewWindow, account: Account, destination: Destination) {
        let Some(state) = window.try_state::<Mutex<Runtime>>() else {
            return;
        };
        let Ok(mut runtime) = state.lock() else {
            return;
        };
        if runtime.session_locked {
            return;
        }
        if runtime.wait_for_hello(destination) {
            if runtime.begin_recheck() {
                drop(runtime);
                check_availability(window.app_handle());
            }
            return;
        }
        if runtime.verifying.is_some() {
            return;
        }
        let is_hidden = hidden(window);
        let (action, close_settings) =
            runtime.change_gate(account, |gate| gate.open(uptime(), is_hidden, idle()));
        if let Open::Verify(attempt) = action {
            runtime.verifying = Some((account, attempt));
        }
        drop(runtime);
        if close_settings {
            crate::settings_window::close(window.app_handle());
        }
        match action {
            Open::Show => show_destination(window, destination),
            Open::Wait => {}
            Open::Verify(attempt) => {
                if !matches!(window.is_visible(), Ok(false)) && window.hide().is_err() {
                    finish(window, account, attempt, false, destination);
                    return;
                }
                let operation = window
                    .hwnd()
                    .ok()
                    .and_then(|hwnd| request(HWND(hwnd.0)).ok());
                if let Some(operation) = operation {
                    let window = window.clone();
                    let app = window.app_handle().clone();
                    tauri::async_runtime::spawn(async move {
                        let verified =
                            operation.await == Ok(UserConsentVerificationResult::Verified);
                        if app
                            .run_on_main_thread(move || {
                                finish(&window, account, attempt, verified, destination)
                            })
                            .is_err()
                        {
                            log::warn!("Could not finish the Windows Hello check.");
                        }
                    });
                } else {
                    log::warn!("Could not open Windows Hello.");
                    finish(window, account, attempt, false, destination);
                }
            }
        }
    }

    fn request(
        hwnd: HWND,
    ) -> windows::core::Result<IAsyncOperation<UserConsentVerificationResult>> {
        let verifier = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
        let message = HSTRING::from(Locale::current().text("hello_unlock"));
        // The account window owns the system dialog and stays hidden during verification.
        unsafe { verifier.RequestVerificationForWindowAsync(hwnd, &message) }
    }

    fn finish(
        window: &WebviewWindow,
        account: Account,
        attempt: u64,
        verified: bool,
        destination: Destination,
    ) {
        if let Some(state) = window.try_state::<Mutex<Runtime>>()
            && state
                .lock()
                .is_ok_and(|mut runtime| runtime.finish(account, attempt, verified, destination))
        {
            show_destination(window, destination);
            crate::settings_window::refresh(window.app_handle());
        }
    }

    fn show_destination(window: &WebviewWindow, destination: Destination) {
        match destination {
            Destination::Messages(_) => crate::show_messages_window(window),
            Destination::Find(_) => {
                crate::show_messages_window(window);
                crate::find::open(window);
            }
            Destination::Settings(page) => {
                crate::settings_window::open(window.app_handle(), page);
            }
            Destination::ToggleSecond => {
                let app = window.app_handle();
                crate::accounts::set_second(app, !crate::accounts::second_enabled(app), true);
            }
        }
    }

    #[cfg(test)]
    mod tests {

        #[test]
        fn revokes_settings_when_either_account_newly_locks() {
            use super::{Account, Duration, Mode, Runtime, uptime};

            let now = uptime();
            let delay = Duration::from_secs(300);
            for (account, mode, hidden, idle) in [
                (Account::Main, Mode::EveryOpen, true, Duration::ZERO),
                (Account::Second, Mode::EveryOpen, true, Duration::ZERO),
                (Account::Main, Mode::AwayFive, true, Duration::ZERO),
                (Account::Second, Mode::AwayFive, false, delay),
            ] {
                let mut runtime = Runtime::new(Mode::Off, now);
                for gate in &mut runtime.gates {
                    gate.observe(now, false, Duration::ZERO);
                }
                assert!(!runtime.set_mode(mode, true));
                if hidden && mode == Mode::AwayFive {
                    assert!(
                        !runtime
                            .change_gate(account, |gate| gate.observe(now, true, idle))
                            .1
                    );
                }
                runtime.allow_settings(true, now);

                let (_, close) = runtime.change_gate(account, |gate| {
                    gate.observe(now + delay + Duration::from_secs(1), hidden, idle);
                });
                assert!(close);
                assert!(runtime.settings_allowed_at.is_none());
            }
        }

        #[test]
        fn away_modes_close_settings_while_the_account_stays_locked() {
            use super::{Account, Duration, Mode, Moment, Runtime};

            let start = Moment::from_secs(10_000);
            let second = Duration::from_secs(1);
            for (mode, limit) in [(Mode::AwayFive, 300), (Mode::AwayFifteen, 900)] {
                let limit = Duration::from_secs(limit);
                let mut runtime = Runtime::new(mode, start);
                assert!(runtime.gates[Account::Main.index()].locked);
                runtime.allow_settings(true, start);
                // Idle time from before the check does not count.
                assert!(!runtime.expire_settings(start, limit));
                assert!(!runtime.expire_settings(start + limit - second, limit));
                assert!(runtime.settings_allowed_at.is_some());
                assert!(runtime.expire_settings(start + limit, limit));
                assert!(runtime.settings_allowed_at.is_none());

                runtime.allow_settings(true, start);
                assert!(runtime.expire_settings(start + limit, Duration::ZERO));
            }
            let mut runtime = Runtime::new(Mode::EveryOpen, start);
            runtime.allow_settings(true, start);
            let later = Duration::from_secs(3_600);
            assert!(!runtime.expire_settings(start + later, later));
        }

        #[test]
        fn a_mode_change_locks_the_next_second_account_window() {
            use super::{Account, Mode, Runtime, uptime};

            for (_, _, mode) in Mode::CHOICES {
                let mut runtime = Runtime::new(Mode::Off, uptime());
                runtime.set_mode(mode, false);
                let gate = &runtime.gates[Account::Second.index()];
                assert_eq!(gate.locked, mode.enabled());
                assert_eq!(gate.mode, mode);
            }
        }

        #[test]
        fn successful_settings_verification_leaves_messages_gated() {
            use super::{Account, Destination, Duration, Mode, Open, Page, Runtime, uptime};

            let now = uptime();
            let mut runtime = Runtime::new(Mode::EveryOpen, now);
            let (Open::Verify(attempt), _) =
                runtime.change_gate(Account::Main, |gate| gate.open(now, true, Duration::ZERO))
            else {
                panic!("The hidden account should ask for verification.");
            };
            runtime.verifying = Some((Account::Main, attempt));
            assert!(runtime.finish(
                Account::Main,
                attempt,
                true,
                Destination::Settings(Page::About)
            ));
            assert!(runtime.settings_allowed_at.is_some());
            assert!(runtime.gates[Account::Main.index()].locked);
        }

        #[test]
        fn owner_can_recover_after_damage_without_hello_or_enabling_previews() -> std::io::Result<()>
        {
            use super::{Account, Destination, Mode, Runtime, SettingsStore, uptime};
            use std::fs;
            let dir = tempfile::tempdir()?;
            let path = dir.path().join("settings.json");
            fs::write(&path, "{")?;
            let store = SettingsStore::open(dir.path().into());
            let mut runtime = Runtime::new(store.hello_lock(), uptime());
            assert!(runtime.wait_for_hello(Destination::Messages(Account::Main)));
            assert!(runtime.availability_result(false).is_err());
            assert_eq!(runtime.mode(), Mode::Startup);
            assert!(!store.show_message_previews());
            drop(store);

            // The owner edits the recovered preferences with TextPier closed.
            let mut saved: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
            saved["hello_lock"] = serde_json::json!("off");
            saved["show_message_previews"] = serde_json::json!(false);
            fs::write(&path, saved.to_string())?;
            let reopened = SettingsStore::open(dir.path().into());
            assert_eq!(reopened.hello_lock(), Mode::Off);
            assert!(!reopened.show_message_previews());
            assert_eq!(
                fs::read_to_string(dir.path().join("settings.json.bad"))?,
                "{"
            );
            Ok(())
        }

        #[test]
        fn settings_can_retry_a_busy_verifier_without_enabling_the_lock() {
            use super::{Destination, Mode, Page, Runtime, Status, uptime};
            let mut runtime = Runtime::new(Mode::Off, uptime());
            assert!(matches!(runtime.availability_result(false), Ok(None)));
            assert!(!runtime.wait_for_hello(Destination::Settings(Page::Overview)));
            assert!(!runtime.recheck_for_settings(Destination::ToggleSecond));
            assert!(runtime.recheck_for_settings(Destination::Settings(Page::Overview)));
            assert!(!runtime.recheck_for_settings(Destination::Settings(Page::About)));
            assert!(matches!(runtime.availability_result(true), Ok(None)));
            assert!(matches!(runtime.availability, Status::Ready));
            assert!(!runtime.recheck_for_settings(Destination::Settings(Page::About)));
            assert_eq!(runtime.mode(), Mode::Off);
        }

        #[test]
        fn unavailable_hello_drops_pending_opens_and_retry_still_requires_verification() {
            use super::{Account, Destination, Duration, Mode, Open, Page, Runtime, uptime};
            let now = uptime();
            for (_, _, mode) in Mode::CHOICES {
                let mut runtime = Runtime::new(mode, now);
                for destination in [
                    Destination::Messages(Account::Main),
                    Destination::Find(Account::Second),
                    Destination::Settings(Page::Overview),
                    Destination::ToggleSecond,
                ] {
                    assert_eq!(runtime.wait_for_hello(destination), mode.enabled());
                    assert_eq!(runtime.availability_result(false).is_err(), mode.enabled());
                    assert!(runtime.waiting_for_availability.is_none());
                    assert!(runtime.settings_allowed_at.is_none());
                    assert!(
                        runtime
                            .gates
                            .iter()
                            .all(|g| g.mode == mode && g.locked == mode.enabled())
                    );
                }
                if mode.enabled() {
                    assert!(runtime.wait_for_hello(Destination::Messages(Account::Main)));
                    assert!(matches!(
                        runtime.availability_result(true),
                        Ok(Some(Destination::Messages(Account::Main)))
                    ));
                    assert_eq!(
                        runtime.gates[0].open(now, true, Duration::ZERO),
                        Open::Verify(1)
                    );
                }
            }
        }
    }
}
