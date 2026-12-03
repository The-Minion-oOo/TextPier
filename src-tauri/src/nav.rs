use tauri::Url;

pub fn is_allowed_in_app(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some_and(|host| {
            matches!(
                host,
                "messages.google.com"
                    | "accounts.google.com"
                    | "accounts.youtube.com"
                    | "consent.google.com"
            ) || host.ends_with(".accounts.google.com")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
