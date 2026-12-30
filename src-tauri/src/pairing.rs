//! Notice when a paired window goes back to the pairing page.
//!
//! This reads the window's address only. It never looks at the page.

use std::time::Duration;

// A paired window can pass through the pairing page while Messages loads.
#[cfg(windows)]
const SETTLE: Duration = Duration::from_secs(20);
const QUIET_RETRY: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Default)]
pub struct Watch {
    paired: Option<bool>,
    change: u64,
}

impl Watch {
    // Return a number for each new answer, so a later one cancels it.
    fn observe(&mut self, paired: Option<bool>) -> Option<u64> {
        if self.paired == paired {
            return None;
        }
        self.paired = paired;
        self.change += 1;
        paired.map(|_| self.change)
    }

    fn settled(&self, change: u64) -> Option<bool> {
        self.paired.filter(|_| self.change == change)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Remember,
    Forget,
    Notify,
    RetryAfter(Duration),
    Nothing,
}

fn next_step(was_paired: bool, paired: bool, in_view: bool, quiet: bool) -> Step {
    match (was_paired, paired) {
        (false, true) => Step::Remember,
        (true, false) if in_view => Step::Forget,
        (true, false) if quiet => Step::RetryAfter(QUIET_RETRY),
        (true, false) => Step::Notify,
        _ => Step::Nothing,
    }
}

#[cfg(windows)]
pub use native::{Watches, install};

#[cfg(windows)]
mod native {
    use std::{sync::Mutex, time::Duration};

    use tauri::{AppHandle, Manager, Url, WebviewWindow};
    use webview2_com::{SourceChangedEventHandler, take_pwstr};
    use windows::core::PWSTR;

    use super::{SETTLE, Step, Watch, next_step};
    use crate::{
        accounts::Account,
        locale::{APP_NAME, Locale},
        nav, notify,
        settings::SettingsStore,
        tray,
    };

    pub type Watches = Mutex<[Watch; 2]>;

    fn with_watch<T>(
        app: &AppHandle,
        account: Account,
        read: impl FnOnce(&mut Watch) -> T,
    ) -> Option<T> {
        let watches = app.try_state::<Watches>()?;
        let mut watches = watches.lock().ok()?;
        Some(read(&mut watches[account.index()]))
    }

    pub fn install(window: &WebviewWindow) {
        let Some(account) = Account::from_label(window.label()) else {
            return;
        };
        let app = window.app_handle().clone();
        with_watch(&app, account, |watch| watch.observe(None));
        let access = window.with_webview(move |view| {
            let handler = SourceChangedEventHandler::create(Box::new(move |webview, _| {
                let Some(webview) = webview else {
                    return Ok(());
                };
                let mut address = PWSTR::null();
                // WebView2 supplies the address on its owning thread.
                let address = unsafe {
                    webview.Source(&mut address)?;
                    take_pwstr(address)
                };
                let paired = Url::parse(&address)
                    .ok()
                    .and_then(|url| nav::shows_paired(&url));
                if let Some(Some(change)) = with_watch(&app, account, |watch| watch.observe(paired))
                {
                    check_later(&app, account, change, SETTLE);
                }
                Ok(())
            }));
            let mut token = Default::default();
            // WebView2 keeps the handler until the webview closes.
            let added = unsafe {
                view.controller()
                    .CoreWebView2()
                    .and_then(|webview| webview.add_SourceChanged(&handler, &mut token))
            };
            if added.is_err() {
                log::warn!("Could not watch for a lost pairing.");
            }
        });
        if access.is_err() {
            log::warn!("Could not watch for a lost pairing.");
        }
    }

    fn check_later(app: &AppHandle, account: Account, change: u64, delay: Duration) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(delay).await;
            let handle = app.clone();
            if app
                .run_on_main_thread(move || check(&handle, account, change))
                .is_err()
            {
                log::warn!("Could not schedule a pairing check.");
            }
        });
    }

    fn check(app: &AppHandle, account: Account, change: u64) {
        let (Some(window), Some(settings)) =
            (account.window(app), app.try_state::<SettingsStore>())
        else {
            return;
        };
        let Some(Some(paired)) = with_watch(app, account, |watch| watch.settled(change)) else {
            return;
        };
        let in_view = matches!(tray::is_visible_and_focused(&window), Ok(true));
        match next_step(
            settings.is_paired(account),
            paired,
            in_view,
            notify::is_quiet(&settings),
        ) {
            Step::Remember => settings.set_paired(account, true),
            Step::Forget => settings.set_paired(account, false),
            Step::Notify => {
                // Keep the saved state after a failure, so the next launch tries again.
                if notify::show(
                    app,
                    account,
                    Some("pairing".into()),
                    APP_NAME,
                    Locale::current().text("pairing_lost"),
                    Default::default(),
                    false,
                ) {
                    settings.set_paired(account, false);
                }
            }
            Step::RetryAfter(delay) => check_later(app, account, change, delay),
            Step::Nothing => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_address_cancels_an_earlier_answer() {
        let mut watch = Watch::default();
        assert_eq!(watch.observe(None), None);
        let welcome = watch.observe(Some(false)).unwrap_or_default();
        assert_eq!(watch.settled(welcome), Some(false));
        let conversation = watch.observe(Some(true)).unwrap_or_default();
        assert_eq!(watch.settled(welcome), None);
        // Opening another conversation keeps the first check.
        assert_eq!(watch.observe(Some(true)), None);
        assert_eq!(watch.settled(conversation), Some(true));
        assert_eq!(watch.observe(None), None);
        assert_eq!(watch.settled(conversation), None);
    }

    #[test]
    fn notifies_once_for_a_pairing_lost_out_of_view() {
        assert_eq!(next_step(false, false, false, false), Step::Nothing);
        assert_eq!(next_step(false, true, false, false), Step::Remember);
        assert_eq!(next_step(true, true, false, false), Step::Nothing);
        assert_eq!(next_step(true, false, false, false), Step::Notify);
        assert_eq!(next_step(true, false, true, false), Step::Forget);
        assert_eq!(next_step(true, false, true, true), Step::Forget);
        assert_eq!(
            next_step(true, false, false, true),
            Step::RetryAfter(QUIET_RETRY)
        );
    }
}
