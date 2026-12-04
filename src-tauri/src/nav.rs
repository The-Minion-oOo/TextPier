use std::collections::VecDeque;
use std::time::{Duration, Instant};

use tauri::Url;

const MESSAGES_HOST: &str = "messages.google.com";
const SIGN_IN_RETURN_LIMIT: usize = 3;
const SIGN_IN_RETURN_WINDOW: Duration = Duration::from_secs(60);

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

pub fn is_messages_origin(url: &Url) -> bool {
    url.scheme() == "https" && url.host_str() == Some(MESSAGES_HOST) && url.port().is_none()
}

pub fn is_allowed_in_app(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some_and(|host| {
            matches!(
                host,
                MESSAGES_HOST
                    | "accounts.google.com"
                    | "accounts.youtube.com"
                    | "consent.google.com"
            ) || host.ends_with(".accounts.google.com")
        })
}

pub fn is_post_sign_in_page(url: &Url) -> bool {
    if url.scheme() != "https" {
        return false;
    }

    match url.host_str() {
        Some("gds.google.com" | "myaccount.google.com") => true,
        Some("www.google.com") => url.path().starts_with("/accounts/"),
        Some(host) => host.strip_prefix("accounts.google.").is_some_and(|suffix| {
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
        }),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn recognizes_google_sign_in_follow_ups() -> Result<(), Box<dyn std::error::Error>> {
        for address in [
            "https://gds.google.com/",
            "https://myaccount.google.com/security",
            "https://www.google.com/accounts/SetSID",
            "https://accounts.google.de/",
            "https://accounts.google.cat/",
            "https://accounts.google.co.in/",
            "https://accounts.google.com.au/",
            "https://ACCOUNTS.GOOGLE.CO.UK/",
        ] {
            let url = Url::parse(address)?;
            assert!(is_post_sign_in_page(&url), "{address}");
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
            "http://accounts.google.co.in/",
        ] {
            assert!(!is_post_sign_in_page(&Url::parse(address)?), "{address}");
        }
        Ok(())
    }
}
