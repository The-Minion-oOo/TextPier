use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{accounts::Account, quiet};

const SHORT_TITLE: usize = 64;
const FULL_TITLE: usize = 1_000;

#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Duration {
    Hour,
    EightHours,
    Tomorrow,
    Always,
}

#[cfg(any(windows, test))]
impl Duration {
    pub const CHOICES: [(&str, &str, Self); 4] = [
        ("hour", "mute_one_hour", Self::Hour),
        ("eight-hours", "mute_eight_hours", Self::EightHours),
        ("tomorrow", "mute_tomorrow", Self::Tomorrow),
        ("always", "mute_always", Self::Always),
    ];

    pub fn from_choice(key: &str) -> Option<Self> {
        Self::CHOICES
            .iter()
            .find(|&&(id, _, _)| id == key)
            .map(|&(_, _, value)| value)
    }

    pub fn end(self, now: &jiff::ZonedDateTime) -> Option<End> {
        match self {
            Self::Hour => quiet::unix_seconds(now.timestamp())
                .checked_add(3_600)
                .map(End::At),
            Self::EightHours => quiet::unix_seconds(now.timestamp())
                .checked_add(28_800)
                .map(End::At),
            Self::Tomorrow => quiet::tomorrow_at_eight(now).map(End::At),
            Self::Always => Some(End::Always),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    At(i64),
    Always,
}

impl End {
    pub fn has_passed(self, now: i64) -> bool {
        match self {
            Self::At(end) => end <= now || Timestamp::from_second(end).is_err(),
            Self::Always => false,
        }
    }

    pub fn is_active(self, now: i64) -> bool {
        match self {
            Self::At(end) => {
                quiet::is_active_until(now, end) && Timestamp::from_second(end).is_ok()
            }
            Self::Always => true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Entry {
    Conversation {
        account: Account,
        title: String,
        end: End,
    },
    Legacy(i64),
}

impl Entry {
    #[cfg(any(windows, test))]
    pub fn new(account: Account, title: &str, end: End) -> Option<Self> {
        let title = crate::bridge::clean_text(title, SHORT_TITLE, false);
        (!title.is_empty()).then_some(Self::Conversation {
            account,
            title,
            end,
        })
    }

    pub fn end(&self) -> End {
        match *self {
            Self::Conversation { end, .. } => end,
            Self::Legacy(end) => End::At(end),
        }
    }

    // The entry keeps the short title, which matches the full title up to 64 characters.
    fn tag(&self, salt: &[u8; 32]) -> Option<String> {
        let Self::Conversation { account, title, .. } = self else {
            return None;
        };
        sender_tag(salt, *account, title)
    }
}

pub fn sender_tag(salt: &[u8; 32], account: Account, sender: &str) -> Option<String> {
    title_tag(salt, account, sender, FULL_TITLE)
}

// Find mutes that were saved with the short title only.
pub fn short_title_tag(salt: &[u8; 32], account: Account, sender: &str) -> Option<String> {
    title_tag(salt, account, sender, SHORT_TITLE)
}

fn title_tag(salt: &[u8; 32], account: Account, sender: &str, limit: usize) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;

    let sender = crate::bridge::clean_text(sender, limit, false);
    if sender.is_empty() {
        return None;
    }
    let mut hash = Sha256::new();
    hash.update(salt);
    hash.update([account.index() as u8]);
    hash.update(sender.as_bytes());
    // Use the 16-character tag limit supported by the desktop toast API.
    let mut tag = String::with_capacity(16);
    for byte in hash.finalize().iter().take(8) {
        let _ = write!(&mut tag, "{byte:02x}");
    }
    Some(tag)
}

pub fn rekey(entries: BTreeMap<String, Entry>, salt: &[u8; 32]) -> BTreeMap<String, Entry> {
    let mut rekeyed: BTreeMap<String, Entry> = BTreeMap::new();
    for entry in entries.into_values() {
        if let Some(tag) = entry.tag(salt) {
            let keep = rekeyed
                .get(&tag)
                .is_none_or(|saved| match (saved.end(), entry.end()) {
                    (End::Always, _) => false,
                    (_, End::Always) => true,
                    (End::At(old), End::At(new)) => new > old,
                });
            if keep {
                rekeyed.insert(tag, entry);
            }
        }
    }
    rekeyed
}

pub fn valid_tag(value: &str) -> bool {
    value.len() == 16 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(windows)]
pub fn start_cleanup(app: &tauri::AppHandle) {
    use tauri::Manager;

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if app
                .try_state::<crate::settings::SettingsStore>()
                .is_some_and(|settings| settings.prune_mutes(quiet::unix_seconds(Timestamp::now())))
            {
                let handle = app.clone();
                if app
                    .run_on_main_thread(move || crate::settings_window::refresh(&handle))
                    .is_err()
                {
                    break;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use jiff::ZonedDateTime;

    use super::*;

    #[test]
    fn tomorrow_uses_the_new_offset_after_the_clocks_change() -> Result<(), jiff::Error> {
        let before = "2026-03-07T23:00:00-05:00[America/New_York]".parse::<ZonedDateTime>()?;
        let tomorrow = "2026-03-08T08:00:00-04:00[America/New_York]".parse::<ZonedDateTime>()?;
        assert_eq!(
            Duration::Tomorrow.end(&before),
            Some(End::At(tomorrow.timestamp().as_second()))
        );
        Ok(())
    }

    #[test]
    fn fixed_choices_use_elapsed_hours_or_the_next_local_morning() -> Result<(), jiff::Error> {
        let before_midnight = "2026-12-31T23:30:00+01:00[+01:00]".parse::<ZonedDateTime>()?;
        for (choice, end) in [
            (Duration::Hour, "2027-01-01T00:30:00+01:00"),
            (Duration::EightHours, "2027-01-01T07:30:00+01:00"),
            (Duration::Tomorrow, "2027-01-01T08:00:00+01:00"),
        ] {
            let expected = end.parse::<Timestamp>()?.as_second();
            assert_eq!(choice.end(&before_midnight), Some(End::At(expected)));
        }
        let before_change =
            "2026-03-08T01:30:00-05:00[America/New_York]".parse::<ZonedDateTime>()?;
        for (choice, end) in [
            (Duration::Hour, "2026-03-08T03:30:00-04:00"),
            (Duration::EightHours, "2026-03-08T10:30:00-04:00"),
        ] {
            let expected = end.parse::<Timestamp>()?.as_second();
            assert_eq!(choice.end(&before_change), Some(End::At(expected)));
        }
        assert_eq!(Duration::Always.end(&before_midnight), Some(End::Always));
        assert_eq!(Duration::Always.end(&before_change), Some(End::Always));
        for (key, _, choice) in Duration::CHOICES {
            assert_eq!(Duration::from_choice(key), Some(choice));
        }
        assert_eq!(Duration::from_choice("86 hours"), None);
        Ok(())
    }
}
