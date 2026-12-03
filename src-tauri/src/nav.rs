use tauri::Url;

const MESSAGES_HOST: &str = "messages.google.com";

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
