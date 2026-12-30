use std::collections::VecDeque;
use std::time::{Duration, Instant};

use tauri::Url;

const MESSAGES_HOST: &str = "messages.google.com";
const SIGN_IN_RETURN_LIMIT: usize = 3;
const SIGN_IN_RETURN_WINDOW: Duration = Duration::from_secs(60);
const EXTERNAL_LINK_LIMIT: usize = 5;
const EXTERNAL_LINK_WINDOW: Duration = Duration::from_secs(10);

fn is_readable(address: &str) -> bool {
    Url::parse(address).is_ok()
}

// Tauri allows a navigation without calling the app when it cannot parse the address.
// Browsers accept some of those addresses, so cancel them before they load.
#[cfg(windows)]
pub fn block_unreadable(window: &tauri::WebviewWindow) -> std::io::Result<()> {
    use webview2_com::{NavigationStartingEventHandler, take_pwstr};
    use windows::core::PWSTR;

    let (send, registered) = std::sync::mpsc::sync_channel(1);
    let access = window.with_webview(move |view| {
        let handler = NavigationStartingEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let mut address = PWSTR::null();
            // WebView2 supplies the event arguments on its owning thread.
            unsafe {
                if args.Uri(&mut address).is_err() || !is_readable(&take_pwstr(address)) {
                    args.SetCancel(true)?;
                }
            }
            Ok(())
        }));
        let mut token = Default::default();
        // WebView2 calls this after Tauri's handler and keeps it until the webview closes.
        let result = unsafe {
            view.controller()
                .CoreWebView2()
                .and_then(|webview| webview.add_NavigationStarting(&handler, &mut token))
        };
        let _ = send.send(result.is_ok());
    });
    if access.is_ok() && matches!(registered.recv_timeout(Duration::from_secs(10)), Ok(true)) {
        return Ok(());
    }
    log::warn!("Could not protect a window from unreadable addresses.");
    Err(std::io::Error::other(
        "The navigation check is unavailable.",
    ))
}

#[derive(Debug, PartialEq, Eq)]
pub enum SignInFollowUp {
    ReturnToMessages,
    OpenInBrowser,
    Ignore,
}

#[derive(Default)]
pub struct SignInReturns {
    returned_at: VecDeque<Instant>,
    opened_browser: bool,
}

impl SignInReturns {
    pub fn next(&mut self, now: Instant) -> SignInFollowUp {
        while self.returned_at.front().is_some_and(|&returned| {
            now.saturating_duration_since(returned) >= SIGN_IN_RETURN_WINDOW
        }) {
            self.returned_at.pop_front();
        }

        if self.returned_at.len() < SIGN_IN_RETURN_LIMIT {
            self.returned_at.push_back(now);
            self.opened_browser = false;
            SignInFollowUp::ReturnToMessages
        } else if self.opened_browser {
            SignInFollowUp::Ignore
        } else {
            self.opened_browser = true;
            SignInFollowUp::OpenInBrowser
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ExternalLink {
    Open,
    DropAndLog,
    Drop,
}

#[derive(Default)]
pub struct ExternalLinks {
    opened_at: VecDeque<Instant>,
    reported: bool,
}

impl ExternalLinks {
    pub fn next(&mut self, now: Instant) -> ExternalLink {
        while self
            .opened_at
            .front()
            .is_some_and(|&opened| now.saturating_duration_since(opened) >= EXTERNAL_LINK_WINDOW)
        {
            self.opened_at.pop_front();
        }

        if self.opened_at.len() < EXTERNAL_LINK_LIMIT {
            self.opened_at.push_back(now);
            self.reported = false;
            ExternalLink::Open
        } else if self.reported {
            ExternalLink::Drop
        } else {
            self.reported = true;
            ExternalLink::DropAndLog
        }
    }
}

pub fn is_messages_origin(url: &Url) -> bool {
    url.scheme() == "https" && url.host_str() == Some(MESSAGES_HOST) && url.port().is_none()
}

// Tell a paired window from one that shows the pairing page. Other pages give no answer.
#[cfg(any(windows, test))]
pub fn shows_paired(url: &Url) -> Option<bool> {
    if !is_messages_origin(url) {
        return None;
    }
    let mut parts = url.path().split('/').skip(1);
    if parts.next() != Some("web") {
        return None;
    }
    let mut page = parts.next()?;
    if page == "u" {
        // Google adds a number here for each signed-in account.
        page = parts.nth(1)?;
    }
    match page {
        "conversations" => Some(true),
        // A paired window may pass through the authentication page while it reconnects.
        "welcome" => Some(false),
        _ => None,
    }
}

pub fn is_google_sign_in(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|host| {
            matches!(host, "accounts.google.com" | "accounts.youtube.com")
                || host.ends_with(".accounts.google.com")
        })
}

pub fn is_allowed_in_app(url: &Url) -> bool {
    is_messages_origin(url)
        || is_google_sign_in(url)
        || (url.scheme() == "https"
            && url.port().is_none()
            && url.host_str() == Some("consent.google.com"))
}

pub fn should_return_after_sign_in(url: &Url, from_google_sign_in: bool) -> bool {
    from_google_sign_in && is_post_sign_in_page(url)
}

pub fn is_post_sign_in_page(url: &Url) -> bool {
    if url.scheme() != "https" || url.port().is_some() {
        return false;
    }

    match url.host_str() {
        Some("gds.google.com" | "myaccount.google.com") => true,
        Some("www.google.com") => url.path().starts_with("/accounts/"),
        Some(host) => {
            host.strip_prefix("accounts.google.")
                .is_some_and(is_country_suffix)
                || (url.path().starts_with("/accounts/")
                    && host
                        .strip_prefix("www.google.")
                        .is_some_and(is_country_suffix))
        }
        None => false,
    }
}

fn is_country_suffix(suffix: &str) -> bool {
    match suffix.split_once('.') {
        Some(("co" | "com", country)) => {
            country.len() == 2 && country.bytes().all(|byte| byte.is_ascii_alphabetic())
        }
        Some(_) => false,
        None => {
            suffix != "com"
                && (2..=3).contains(&suffix.len())
                && suffix.bytes().all(|byte| byte.is_ascii_alphabetic())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_addresses_that_skip_the_allowlist() {
        for address in [
            "https://xn--a.example/",
            "https://xn--zz--zz.example/",
            "https://",
            "",
        ] {
            assert!(!is_readable(address), "{address}");
        }
        // These keep their usual allowlist checks.
        for address in [
            "https://messages.google.com/web",
            "https://accounts.google.com/",
            "https://example.com/",
            "https://xn--ls8h.example/",
            "about:blank",
        ] {
            assert!(is_readable(address), "{address}");
        }
    }

    #[test]
    fn returns_to_messages_three_times_before_opening_the_browser_once() {
        let start = Instant::now();
        let mut returns = SignInReturns::default();
        for seconds in [0, 10, 20] {
            assert_eq!(
                returns.next(start + Duration::from_secs(seconds)),
                SignInFollowUp::ReturnToMessages
            );
        }
        assert_eq!(
            returns.next(start + Duration::from_secs(30)),
            SignInFollowUp::OpenInBrowser
        );
        assert_eq!(
            returns.next(start + Duration::from_secs(40)),
            SignInFollowUp::Ignore
        );
    }

    #[test]
    fn resumes_returning_when_the_oldest_return_reaches_sixty_seconds() {
        let start = Instant::now();
        let mut returns = SignInReturns::default();
        for seconds in [0, 20, 40] {
            assert_eq!(
                returns.next(start + Duration::from_secs(seconds)),
                SignInFollowUp::ReturnToMessages
            );
        }
        assert_eq!(
            returns.next(start + Duration::from_secs(59)),
            SignInFollowUp::OpenInBrowser
        );
        assert_eq!(
            returns.next(start + Duration::from_secs(60)),
            SignInFollowUp::ReturnToMessages
        );
    }

    #[test]
    fn limits_browser_opens_to_five_per_ten_seconds() {
        let start = Instant::now();
        let mut links = ExternalLinks::default();
        for _ in 0..5 {
            assert_eq!(links.next(start), ExternalLink::Open);
        }
        assert_eq!(
            links.next(start + Duration::from_secs(9)),
            ExternalLink::DropAndLog
        );
        assert_eq!(
            links.next(start + Duration::from_secs(9)),
            ExternalLink::Drop
        );
        assert_eq!(
            links.next(start + Duration::from_secs(10)),
            ExternalLink::Open
        );
    }

    #[test]
    fn follows_up_only_from_google_sign_in() -> Result<(), Box<dyn std::error::Error>> {
        let follow_up = Url::parse("https://myaccount.google.com/security")?;
        for address in [
            "https://accounts.google.com/",
            "https://signin.accounts.google.com/",
            "https://accounts.youtube.com/",
        ] {
            assert!(should_return_after_sign_in(
                &follow_up,
                is_google_sign_in(&Url::parse(address)?)
            ));
        }
        for address in [
            "https://messages.google.com/web",
            "https://consent.google.com/",
            "https://accounts.google.com:444/",
            "https://accounts.google.com.evil.example/",
            "http://accounts.google.com/",
        ] {
            assert!(!should_return_after_sign_in(
                &follow_up,
                is_google_sign_in(&Url::parse(address)?)
            ));
        }
        assert!(!should_return_after_sign_in(
            &Url::parse("https://support.google.com/")?,
            true
        ));
        Ok(())
    }

    #[test]
    fn restricts_page_commands_to_the_messages_origin() -> Result<(), Box<dyn std::error::Error>> {
        assert!(is_messages_origin(&Url::parse(
            "https://messages.google.com/web"
        )?));
        for address in [
            "http://messages.google.com/web",
            "https://messages.google.com:444/web",
            "https://accounts.google.com/",
            "https://messages.google.com.evil.example/",
            "https://foo.messages.google.com/",
        ] {
            assert!(!is_messages_origin(&Url::parse(address)?), "{address}");
        }
        Ok(())
    }

    #[test]
    fn allows_messages_and_google_sign_in() -> Result<(), Box<dyn std::error::Error>> {
        for address in [
            "https://messages.google.com/web",
            "https://accounts.google.com/ServiceLogin",
            "https://accounts.youtube.com/",
            "https://consent.google.com/",
            "https://signin.accounts.google.com/",
            "https://ACCOUNTS.GOOGLE.COM/",
        ] {
            assert!(is_allowed_in_app(&Url::parse(address)?), "{address}");
        }
        Ok(())
    }

    #[test]
    fn rejects_other_hosts_and_lookalikes() -> Result<(), Box<dyn std::error::Error>> {
        for address in [
            "https://messages.google.com.evil.example/",
            "https://accounts.google.com.evil.example/",
            "https://evilgoogle.com/",
            "https://fakeaccounts.google.com/",
            "https://messages.google.com@evil.example/",
            "https://support.google.com/",
            "https://google.com/",
            "https://foo.messages.google.com/",
            "https://foo.accounts.youtube.com/",
        ] {
            assert!(!is_allowed_in_app(&Url::parse(address)?), "{address}");
        }
        Ok(())
    }

    #[test]
    fn rejects_non_https_urls() -> Result<(), Box<dyn std::error::Error>> {
        for address in [
            "http://messages.google.com/web",
            "http://accounts.google.com/",
            "about:blank",
            "mailto:example.invalid",
            "file:///example",
        ] {
            assert!(!is_allowed_in_app(&Url::parse(address)?), "{address}");
        }
        Ok(())
    }

    #[test]
    fn rejects_non_default_ports_on_in_app_hosts() -> Result<(), Box<dyn std::error::Error>> {
        for address in [
            "https://messages.google.com:444/web",
            "https://accounts.google.com:444/",
            "https://signin.accounts.google.com:444/",
            "https://accounts.youtube.com:444/",
            "https://consent.google.com:444/",
        ] {
            assert!(!is_allowed_in_app(&Url::parse(address)?), "{address}");
        }
        Ok(())
    }

    #[test]
    fn recognizes_google_sign_in_follow_ups() -> Result<(), Box<dyn std::error::Error>> {
        for address in [
            "https://gds.google.com/",
            "https://myaccount.google.com/security",
            "https://www.google.com/accounts/SetSID",
            "https://www.google.co.uk/accounts/SetSID",
            "https://www.google.de/accounts/x",
            "https://www.google.com.au/accounts/x",
            "https://accounts.google.de/",
            "https://accounts.google.cat/",
            "https://accounts.google.co.in/",
            "https://accounts.google.com.au/",
            "https://ACCOUNTS.GOOGLE.CO.UK/",
        ] {
            let url = Url::parse(address)?;
            assert!(should_return_after_sign_in(&url, true), "{address}");
            assert!(!should_return_after_sign_in(&url, false), "{address}");
            assert!(!is_allowed_in_app(&url), "{address}");
        }
        Ok(())
    }

    #[test]
    fn excludes_regular_google_pages_and_follow_up_lookalikes()
    -> Result<(), Box<dyn std::error::Error>> {
        for address in [
            "https://messages.google.com/web",
            "https://accounts.google.com/ServiceLogin",
            "https://signin.accounts.google.com/",
            "https://accounts.youtube.com/",
            "https://consent.google.com/",
            "https://support.google.com/",
            "https://policies.google.com/",
            "https://www.google.com/search",
            "https://www.google.com/accounts",
            "https://www.google.com/accounts-other/",
            "https://www.google.co.uk/search",
            "https://www.google.co.uk/accounts",
            "https://www.google.co.uk.evil.example/accounts/x",
            "https://www.google-co.uk/accounts/x",
            "https://www.google.com.a1/accounts/x",
            "https://www.google.de:444/accounts/x",
            "https://accounts.google.co.in:444/",
            "https://myaccount.google.com:444/",
            "https://accounts.google.co.evil.example/",
            "https://accounts.google.co.uk.evil.example/",
            "https://accounts-google.com/",
            "https://accounts.google.io:@evil.example/",
            "https://gds.google.com.evil.example/",
            "https://myaccount.google.com.evil.example/",
            "https://accounts.google.co.abc/",
            "https://accounts.google.com.a1/",
            "https://accounts.google.a1/",
            "http://gds.google.com/",
            "http://myaccount.google.com/",
            "http://www.google.com/accounts/SetSID",
            "http://www.google.de/accounts/x",
            "http://accounts.google.co.in/",
        ] {
            assert!(!is_post_sign_in_page(&Url::parse(address)?), "{address}");
        }
        Ok(())
    }

    #[test]
    fn tells_a_paired_window_from_the_pairing_page() -> Result<(), Box<dyn std::error::Error>> {
        for (address, paired) in [
            ("https://messages.google.com/web/conversations", Some(true)),
            (
                "https://messages.google.com/web/conversations/12?x=1",
                Some(true),
            ),
            (
                "https://messages.google.com/web/u/1/conversations",
                Some(true),
            ),
            ("https://messages.google.com/web/welcome", Some(false)),
            ("https://messages.google.com/web/authentication", None),
            ("https://messages.google.com/web/u/0/welcome", Some(false)),
            ("https://messages.google.com/web", None),
            ("https://messages.google.com/web/u", None),
            ("https://messages.google.com/welcome", None),
            ("https://accounts.google.com/web/welcome", None),
            ("http://messages.google.com/web/welcome", None),
        ] {
            assert_eq!(shows_paired(&Url::parse(address)?), paired, "{address}");
        }
        Ok(())
    }
}
