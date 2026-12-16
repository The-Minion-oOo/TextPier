use serde::{Deserialize, Serialize};
use tauri::{AppHandle, WebviewWindow};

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

#[derive(Clone, Copy)]
pub enum Status {
    Checking,
    Unavailable,
    Locked,
    Ready,
}

#[cfg(any(windows, test))]
mod gate {
    use std::time::{Duration, Instant};

    use super::Mode;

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
        hidden_since: Option<Instant>,
        verified_at: Option<Instant>,
        attempt: Option<u64>,
        next_attempt: u64,
    }

    impl Gate {
        pub fn new(mode: Mode, now: Instant) -> Self {
            Self {
                mode,
                locked: mode.enabled(),
                session_locked: false,
                hidden_since: Some(now),
                verified_at: None,
                attempt: None,
                next_attempt: 0,
            }
        }

        pub fn set_mode(&mut self, mode: Mode, now: Instant) {
            self.mode = mode;
            self.locked = mode == Mode::EveryOpen && self.hidden_since.is_some();
            self.attempt = None;
            self.verified_at = mode.enabled().then_some(now);
            self.hidden_since = self.hidden_since.map(|_| now);
        }

        pub fn observe(&mut self, now: Instant, hidden: bool, idle: Duration) {
            if hidden {
                self.hidden_since.get_or_insert(now);
                self.locked |= self.mode == Mode::EveryOpen;
            } else {
                self.hidden_since = None;
            }
            if let Some(limit) = self.mode.away_limit() {
                let hidden_for = self
                    .hidden_since
                    .map_or(Duration::ZERO, |since| now - since);
                let idle = self.verified_at.map_or(idle, |since| idle.min(now - since));
                self.locked |= hidden_for >= limit || idle >= limit;
            }
        }

        pub fn open(&mut self, now: Instant, hidden: bool, idle: Duration) -> Open {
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

        pub fn complete(&mut self, attempt: u64, verified: bool, now: Instant) -> bool {
            if !self.finish_attempt(attempt, verified) {
                return false;
            }
            self.verified_at = Some(now);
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

        pub fn session_changed(&mut self, locked: bool) {
            self.session_locked = locked;
            if locked {
                self.attempt = None;
            }
        }

        pub fn allows_window_mode(&self, visible: bool) -> bool {
            visible && !self.locked && !self.session_locked && self.attempt.is_none()
        }

        pub fn reset_window(&mut self, now: Instant) {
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

        #[test]
        fn new_and_recreated_windows_verify_in_every_enabled_mode() {
            let now = Instant::now();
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
            let now = Instant::now();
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
            let now = Instant::now();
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
            let now = Instant::now();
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
        fn choosing_off_after_unlock_leaves_future_opens_ungated() {
            let now = Instant::now();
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
    allows_window_mode, check_find, check_open, observe_hidden, open_settings, option,
    reset_second, select, session_changed, settings_access_allowed, start, toggle_second_account,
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
pub fn open_settings(app: &AppHandle) {
    crate::settings_window::open(app);
}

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
pub fn option(_: &AppHandle) -> Status {
    Status::Unavailable
}

#[cfg(not(windows))]
pub fn select(_: &AppHandle, _: Mode) {}

#[cfg(windows)]
mod native {
    use std::{
        sync::Mutex,
        time::{Duration, Instant},
    };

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
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };

    use super::{
        AppHandle, Mode, Status, WebviewWindow,
        gate::{Gate, Open},
    };
    use crate::{
        accounts::Account, code_clipboard, locale::Locale, notify, settings::SettingsStore,
    };

    #[derive(Clone, Copy)]
    enum Destination {
        Messages(Account),
        Find(Account),
        Settings,
        ToggleSecond,
    }

    struct Runtime {
        gates: [Gate; 2],
        availability: Status,
        session_locked: bool,
        settings_allowed: bool,
        waiting_for_availability: Option<Destination>,
        verifying: Option<(Account, u64)>,
    }

    impl Runtime {
        fn new(mode: Mode, now: Instant) -> Self {
            Self {
                gates: [Gate::new(mode, now), Gate::new(mode, now)],
                availability: Status::Checking,
                session_locked: false,
                settings_allowed: false,
                waiting_for_availability: None,
                verifying: None,
            }
        }

        fn mode(&self) -> Mode {
            self.gates[Account::Main.index()].mode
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
                !was_locked && gate.locked && std::mem::take(&mut self.settings_allowed);
            (result, close_settings)
        }

        fn set_mode(&mut self, mode: Mode, second_exists: bool) -> bool {
            let now = Instant::now();
            let (_, close_main) = self.change_gate(Account::Main, |gate| gate.set_mode(mode, now));
            let close_second = if second_exists {
                self.change_gate(Account::Second, |gate| gate.set_mode(mode, now))
                    .1
            } else {
                self.gates[Account::Second.index()].set_mode(mode, now);
                false
            };
            self.verifying = None;
            close_main || close_second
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
                    gate.complete(attempt, verified, Instant::now())
                }
                Destination::Settings => {
                    // The Settings check leaves each account's next open protected.
                    self.settings_allowed = gate.finish_attempt(attempt, verified);
                    self.settings_allowed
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
        app.manage(Mutex::new(Runtime::new(mode, Instant::now())));
        if mode.enabled() {
            notify::clear_history(app);
        }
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

    async fn is_available() -> bool {
        let build = crate::window_frame::windows_build();
        if build != 0 && build < 22_000 {
            return false;
        }
        match UserConsentVerifier::CheckAvailabilityAsync() {
            Ok(check) => keep_lock_configured(check.await.ok()),
            Err(_) => keep_lock_configured(None),
        }
    }

    fn keep_lock_configured(availability: Option<UserConsentVerifierAvailability>) -> bool {
        // A busy device or a failed status check must leave a saved lock in place.
        !matches!(
            availability,
            Some(
                UserConsentVerifierAvailability::NotConfiguredForUser
                    | UserConsentVerifierAvailability::DeviceNotPresent
                    | UserConsentVerifierAvailability::DisabledByPolicy
            )
        )
    }

    fn apply_availability(app: &AppHandle, available: bool) {
        let (Some(state), Some(settings)) = (
            app.try_state::<Mutex<Runtime>>(),
            app.try_state::<SettingsStore>(),
        ) else {
            return;
        };
        let Ok(mut runtime) = state.lock() else {
            return;
        };
        runtime.availability = if available {
            Status::Ready
        } else {
            Status::Unavailable
        };
        let waiting = std::mem::take(&mut runtime.waiting_for_availability);
        let fell_back = !available && runtime.mode().enabled();
        if fell_back {
            settings.set_hello_lock(Mode::Off);
            runtime.set_mode(Mode::Off, Account::Second.window(app).is_some());
        }
        drop(runtime);
        if fell_back {
            let locale = Locale::current();
            tauri::async_runtime::spawn(async move {
                rfd::AsyncMessageDialog::new()
                    .set_title(locale.text("hello_title"))
                    .set_description(locale.text("hello_turned_off"))
                    .show()
                    .await;
            });
        }
        match waiting {
            Some(Destination::Messages(account)) => crate::focus_account(app, account),
            Some(Destination::Find(account)) => {
                if let Some(window) = account.window(app) {
                    check_find(&window);
                }
            }
            Some(Destination::Settings) => open_settings(app),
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
        }
        if mode.enabled() && !was_enabled {
            notify::clear_history(app);
            code_clipboard::clear_on_exit(app);
        }
    }

    fn hidden(window: &WebviewWindow) -> bool {
        !matches!(window.is_visible(), Ok(true)) || !matches!(window.is_minimized(), Ok(false))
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
                .change_gate(account, |gate| gate.observe(Instant::now(), true, idle()))
                .1
        }) {
            crate::settings_window::close(window.app_handle());
        }
    }

    pub fn reset_second(app: &AppHandle) {
        let second_exists = Account::Second.window(app).is_some();
        let close_settings = app.try_state::<Mutex<Runtime>>().is_some_and(|state| {
            state.lock().is_ok_and(|mut runtime| {
                runtime.gates[Account::Second.index()].reset_window(Instant::now());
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
                    && std::mem::take(&mut runtime.settings_allowed)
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
        let now = Instant::now();
        let idle = idle();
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
                runtime.settings_allowed = false;
                runtime.waiting_for_availability = None;
                runtime.verifying = None;
            }
        }
        if locked {
            crate::settings_window::close(app);
        }
    }

    pub fn settings_access_allowed(app: &AppHandle) -> bool {
        hide_when_away(app);
        app.try_state::<Mutex<Runtime>>().is_some_and(|state| {
            state
                .lock()
                .is_ok_and(|runtime| runtime.settings_allowed && !runtime.session_locked)
        })
    }

    pub fn open_settings(app: &AppHandle) {
        authorize_local_action(app, Destination::Settings);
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
        if runtime.mode().enabled() && matches!(runtime.availability, Status::Checking) {
            runtime.waiting_for_availability = Some(destination);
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
        if matches!(destination, Destination::Settings) {
            runtime.settings_allowed = owner.is_none();
        }
        drop(runtime);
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
        if runtime.mode().enabled() && matches!(runtime.availability, Status::Checking) {
            runtime.waiting_for_availability = Some(destination);
            return;
        }
        if runtime.verifying.is_some() {
            return;
        }
        let is_hidden = hidden(window);
        let (action, close_settings) =
            runtime.change_gate(account, |gate| gate.open(Instant::now(), is_hidden, idle()));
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
            Destination::Settings => crate::settings_window::open(window.app_handle()),
            Destination::ToggleSecond => {
                let app = window.app_handle();
                crate::accounts::set_second(app, !crate::accounts::second_enabled(app), true);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{UserConsentVerifierAvailability as Availability, keep_lock_configured};

        #[test]
        fn revokes_settings_when_either_account_newly_locks() {
            use super::{Account, Duration, Instant, Mode, Runtime};

            let now = Instant::now();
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
                runtime.settings_allowed = true;

                let (_, close) = runtime.change_gate(account, |gate| {
                    gate.observe(now + delay + Duration::from_secs(1), hidden, idle);
                });
                assert!(close);
                assert!(!runtime.settings_allowed);
            }
        }

        #[test]
        fn successful_settings_verification_leaves_messages_gated() {
            use super::{Account, Destination, Duration, Instant, Mode, Open, Runtime};

            let now = Instant::now();
            let mut runtime = Runtime::new(Mode::EveryOpen, now);
            let (Open::Verify(attempt), _) =
                runtime.change_gate(Account::Main, |gate| gate.open(now, true, Duration::ZERO))
            else {
                panic!("The hidden account should ask for verification.");
            };
            runtime.verifying = Some((Account::Main, attempt));
            assert!(runtime.finish(Account::Main, attempt, true, Destination::Settings));
            assert!(runtime.settings_allowed);
            assert!(runtime.gates[Account::Main.index()].locked);
        }

        #[test]
        fn turns_off_the_saved_lock_only_for_definite_unavailability() {
            for status in [
                Availability::NotConfiguredForUser,
                Availability::DeviceNotPresent,
                Availability::DisabledByPolicy,
            ] {
                assert!(!keep_lock_configured(Some(status)));
            }
            assert!(keep_lock_configured(Some(Availability::Available)));
            assert!(keep_lock_configured(Some(Availability::DeviceBusy)));
            assert!(keep_lock_configured(None));
        }
    }
}
