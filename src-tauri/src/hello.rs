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
                locked: matches!(mode, Mode::Startup | Mode::EveryOpen),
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
            if self.attempt != Some(attempt) {
                return false;
            }
            self.attempt = None;
            if !verified || self.session_locked {
                return false;
            }
            self.verified_at = Some(now);
            self.hidden_since = None;
            self.locked = false;
            true
        }

        pub fn session_changed(&mut self, locked: bool) {
            self.session_locked = locked;
            if locked {
                self.attempt = None;
            }
        }

        #[cfg(windows)]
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
                hidden.observe(now + limit - Duration::from_secs(1), true, Duration::ZERO);
                assert!(!hidden.locked);
                assert_eq!(
                    hidden.open(now + limit, true, Duration::ZERO),
                    Open::Verify(1)
                );
                idle.observe(now, false, Duration::ZERO);
                idle.observe(now + limit, false, limit);
                assert!(idle.locked);
                assert_eq!(
                    idle.open(now + limit, true, Duration::ZERO),
                    Open::Verify(1)
                );
                assert!(idle.complete(1, true, now + limit));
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
    check_open, observe_hidden, open_settings, option, reset_second, select, session_changed,
    settings_session_unlocked, start,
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
pub fn open_settings(app: &AppHandle) {
    crate::settings_window::open(app);
}

#[cfg(not(windows))]
pub fn settings_session_unlocked(_: &AppHandle) -> bool {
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
        Settings,
    }

    struct Runtime {
        gates: [Gate; 2],
        availability: Status,
        session_locked: bool,
        waiting_for_availability: Option<Destination>,
        verifying: Option<(Account, u64)>,
    }

    impl Runtime {
        fn mode(&self) -> Mode {
            self.gates[Account::Main.index()].mode
        }

        fn set_mode(&mut self, mode: Mode) {
            let now = Instant::now();
            for gate in &mut self.gates {
                gate.set_mode(mode, now);
            }
            self.verifying = None;
        }

        fn has_locked_window(&self, second_exists: bool) -> bool {
            self.gates[Account::Main.index()].locked
                || (second_exists && self.gates[Account::Second.index()].locked)
        }
    }

    pub fn start(window: &WebviewWindow) {
        let app = window.app_handle();
        let Some(settings) = app.try_state::<SettingsStore>() else {
            return;
        };
        let mode = settings.hello_lock();
        let now = Instant::now();
        app.manage(Mutex::new(Runtime {
            gates: [Gate::new(mode, now), Gate::new(mode, now)],
            availability: Status::Checking,
            session_locked: false,
            waiting_for_availability: None,
            verifying: None,
        }));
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
            runtime.set_mode(Mode::Off);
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
            Some(Destination::Settings) => open_settings(app),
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
        let Ok(mut runtime) = state.lock() else {
            return;
        };
        if !matches!(runtime.availability, Status::Ready)
            || runtime.has_locked_window(Account::Second.window(app).is_some())
            || runtime.mode() == mode
        {
            return;
        }
        let was_enabled = runtime.mode().enabled();
        settings.set_hello_lock(mode);
        runtime.set_mode(mode);
        drop(runtime);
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
        ) && let Ok(mut runtime) = state.lock()
        {
            runtime.gates[account.index()].observe(Instant::now(), true, idle());
        }
    }

    pub fn reset_second(app: &AppHandle) {
        if let Some(state) = app.try_state::<Mutex<Runtime>>()
            && let Ok(mut runtime) = state.lock()
        {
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
            let locked = state.lock().is_ok_and(|mut runtime| {
                let gate = &mut runtime.gates[account.index()];
                gate.observe(now, is_hidden, idle);
                gate.locked
            });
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
                runtime.waiting_for_availability = None;
                runtime.verifying = None;
            }
        }
        if locked && let Some(window) = app.get_webview_window(crate::settings_window::WINDOW) {
            let _ = window.close();
        }
    }

    pub fn settings_session_unlocked(app: &AppHandle) -> bool {
        app.try_state::<Mutex<Runtime>>()
            .is_none_or(|state| state.lock().is_ok_and(|runtime| !runtime.session_locked))
    }

    pub fn open_settings(app: &AppHandle) {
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
            runtime.waiting_for_availability = Some(Destination::Settings);
            return;
        }
        if runtime.verifying.is_some() {
            return;
        }
        let owner = if runtime.gates[Account::Main.index()].locked {
            Some((Account::Main, main))
        } else {
            second
                .filter(|_| runtime.gates[Account::Second.index()].locked)
                .map(|window| (Account::Second, window))
        };
        if let Some((account, window)) = owner {
            drop(runtime);
            if let Some(settings) = app.get_webview_window(crate::settings_window::WINDOW) {
                let _ = settings.close();
            }
            check_destination(&window, account, Destination::Settings);
        } else {
            drop(runtime);
            crate::settings_window::open(app);
        }
    }

    pub fn check_open(window: &WebviewWindow) {
        if let Some(account) = Account::from_label(window.label()) {
            check_destination(window, account, Destination::Messages(account));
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
        let action = runtime.gates[account.index()].open(Instant::now(), is_hidden, idle());
        if let Open::Verify(attempt) = action {
            runtime.verifying = Some((account, attempt));
        }
        drop(runtime);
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
            && state.lock().is_ok_and(|mut runtime| {
                if runtime.verifying != Some((account, attempt)) {
                    return false;
                }
                runtime.verifying = None;
                runtime.gates[account.index()].complete(attempt, verified, Instant::now())
            })
        {
            show_destination(window, destination);
            crate::settings_window::refresh(window.app_handle());
        }
    }

    fn show_destination(window: &WebviewWindow, destination: Destination) {
        match destination {
            Destination::Messages(_) => crate::show_messages_window(window),
            Destination::Settings => crate::settings_window::open(window.app_handle()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{UserConsentVerifierAvailability as Availability, keep_lock_configured};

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
