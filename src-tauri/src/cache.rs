use std::sync::{
    Once,
    atomic::{AtomicBool, Ordering},
};

use tauri::{AppHandle, Manager, Url, WebviewWindow};
use webview2_com::{
    ClearBrowsingDataCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_BROWSING_DATA_KINDS, COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE,
        COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE, ICoreWebView2_13, ICoreWebView2Profile2,
    },
};
use windows::core::Interface;

use crate::{MESSAGES_URL, accounts::Account, hello, locale::Locale, settings_window};

const CACHE_KINDS: COREWEBVIEW2_BROWSING_DATA_KINDS = COREWEBVIEW2_BROWSING_DATA_KINDS(
    COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0
        | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE.0,
);

struct Pending(&'static AtomicBool);

impl Pending {
    fn begin(account: Account) -> Option<Self> {
        static IN_FLIGHT: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
        let pending = &IN_FLIGHT[account.index()];
        pending
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Self(pending))
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub fn confirm(app: &AppHandle, account: Account) {
    let (Some(settings), Some(window), Some(pending)) = (
        app.get_webview_window(settings_window::WINDOW),
        account.window(app),
        Pending::begin(account),
    ) else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let locale = Locale::current();
        let choice = rfd::AsyncMessageDialog::new()
            .set_parent(&settings)
            .set_title(locale.text("clear_cache_reload"))
            .set_description(locale.text("clear_cache_confirm"))
            .set_buttons(rfd::MessageButtons::OkCancel)
            .show()
            .await;
        if choice == rfd::MessageDialogResult::Ok {
            let handle = settings.app_handle().clone();
            let request = handle.clone();
            if handle
                .run_on_main_thread(move || {
                    if hello::settings_access_allowed(&request) && is_current(&window, account) {
                        clear(&window, account, pending);
                    }
                })
                .is_err()
            {
                failed(&handle);
            }
        }
    });
}

fn is_current(window: &WebviewWindow, account: Account) -> bool {
    window.hwnd().is_ok_and(|original| {
        account
            .window(window.app_handle())
            .and_then(|window| window.hwnd().ok())
            == Some(original)
    })
}

fn clear(window: &WebviewWindow, account: Account, pending: Pending) {
    let target = window.clone();
    if window
        .with_webview(move |view| {
            let handle = target.app_handle().clone();
            let completed = ClearBrowsingDataCompletedHandler::create(Box::new(move |status| {
                let handle = target.app_handle().clone();
                let failed_to_schedule = handle
                    .run_on_main_thread(move || {
                        let _pending = pending;
                        if is_current(&target, account)
                            && (status.is_err()
                                || Url::parse(MESSAGES_URL)
                                    .ok()
                                    .is_none_or(|url| target.navigate(url).is_err()))
                        {
                            failed(target.app_handle());
                        }
                    })
                    .is_err();
                if failed_to_schedule {
                    failed(&handle);
                }
                Ok(())
            }));
            // Tauri supplies the controller on its owning thread. Only this window's profile is used.
            let started = unsafe {
                view.controller()
                    .CoreWebView2()
                    .and_then(|webview| webview.cast::<ICoreWebView2_13>())
                    .and_then(|webview| webview.Profile())
                    .and_then(|profile| profile.cast::<ICoreWebView2Profile2>())
                    .and_then(|profile| profile.ClearBrowsingData(CACHE_KINDS, &completed))
            };
            if started.is_err() {
                failed(&handle);
            }
        })
        .is_err()
    {
        failed(window.app_handle());
    }
}

fn failed(app: &AppHandle) {
    static FAILED: Once = Once::new();
    FAILED.call_once(|| log::warn!("Could not clear the WebView2 cache and reload Messages."));
    let parent = app.get_webview_window(settings_window::WINDOW);
    tauri::async_runtime::spawn(async move {
        let locale = Locale::current();
        let mut dialog = rfd::AsyncMessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(locale.text("clear_cache_reload"))
            .set_description(locale.text("clear_cache_failed"));
        if let Some(parent) = parent {
            dialog = dialog.set_parent(&parent);
        }
        dialog.show().await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clears_exactly_the_two_cache_kinds() {
        assert_eq!(CACHE_KINDS.0, (1 << 4) | (1 << 8));
        assert_eq!(
            CACHE_KINDS,
            COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE
                | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE
        );
    }

    #[test]
    fn each_account_has_one_independent_cache_operation() {
        let main = Pending::begin(Account::Main);
        assert!(main.is_some());
        assert!(Pending::begin(Account::Main).is_none());
        assert!(Pending::begin(Account::Second).is_some());
        drop(main);
        assert!(Pending::begin(Account::Main).is_some());
    }
}
