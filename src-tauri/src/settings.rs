use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::{
    accounts::Account,
    hello::Mode as HelloMode,
    mutes::{self, Entry as MuteEntry},
    notify::Sound,
    placement::WindowPreferences,
    quiet::{self, Pause},
    shortcut::HotkeyPreset,
    zoom,
};

const READ_RETRIES: u32 = 5;
const READ_DELAY: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default)]
pub struct QuietPreferences {
    pub quiet_hours: Option<quiet::Hours>,
    pub paused_until: Option<i64>,
    pub pause_kind: Option<Pause>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub show_message_previews: bool,
    pub tray_hint_shown: bool,
    pub hotkey: Option<HotkeyPreset>,
    pub automatic_update_checks: bool,
    pub last_update_check: Option<u64>,
    pub last_release_version: Option<String>,
    pub mica_title_bar: bool,
    pub hide_on_lock: bool,
    pub hello_lock: HelloMode,
    pub second_enabled: bool,
    second_window: WindowPreferences,
    pub text_size: zoom::Preset,
    pub notification_sound: Sound,
    pub flash_taskbar: bool,
    paired: bool,
    second_paired: bool,
    portable_warning_shown: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    muted_senders: BTreeMap<String, MuteEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mute_salt: Option<[u8; 32]>,
    #[serde(flatten)]
    pub quiet: QuietPreferences,
    #[serde(flatten)]
    pub window: WindowPreferences,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_message_previews: true,
            tray_hint_shown: false,
            hotkey: Some(HotkeyPreset::default()),
            automatic_update_checks: true,
            last_update_check: None,
            last_release_version: None,
            mica_title_bar: true,
            hide_on_lock: true,
            hello_lock: HelloMode::Off,
            second_enabled: false,
            second_window: WindowPreferences::default(),
            text_size: zoom::Preset::default(),
            notification_sound: Sound::default(),
            flash_taskbar: false,
            paired: false,
            second_paired: false,
            portable_warning_shown: false,
            muted_senders: BTreeMap::new(),
            mute_salt: None,
            quiet: QuietPreferences::default(),
            window: WindowPreferences::default(),
        }
    }
}

type Fields = serde_json::Map<String, serde_json::Value>;

// Keep unknown values verbatim and refuse to collapse duplicate keys in a damaged file.
fn recovery_fields(json: &str) -> serde_json::Result<BTreeMap<String, &RawValue>> {
    use serde::de::{Deserializer, Error, MapAccess, Visitor};
    struct UniqueFields;
    impl<'de> Visitor<'de> for UniqueFields {
        type Value = BTreeMap<String, &'de RawValue>;

        fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str("an object with unique fields")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut fields = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if fields.insert(key, value).is_some() {
                    return Err(M::Error::custom("Duplicate field"));
                }
            }
            Ok(fields)
        }
    }
    let mut reader = serde_json::Deserializer::from_str(json);
    let fields = reader.deserialize_map(UniqueFields)?;
    reader.end()?;
    Ok(fields)
}

fn save_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("Settings directory is missing."))?;
    fs::create_dir_all(directory)?;
    let mut temp = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer_pretty(temp.as_file_mut(), value).map_err(io::Error::other)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadProblem {
    Recovered,
    Unreadable,
}

impl LoadProblem {
    pub fn message(self) -> &'static str {
        match self {
            Self::Recovered => "settings_recovered",
            Self::Unreadable => "settings_unreadable",
        }
    }
}

fn read_file(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut attempts = 0;
    loop {
        match fs::read(path) {
            Ok(bytes) => return Ok(Some(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) if attempts == READ_RETRIES => return Err(error),
            // Another program may hold the file for a moment at sign-in.
            Err(_) => std::thread::sleep(READ_DELAY),
        }
        attempts += 1;
    }
}

fn parse_fields(fields: Fields) -> serde_json::Result<Settings> {
    serde_json::from_value(serde_json::Value::Object(fields))
}

fn parses_alone(key: &str, value: &serde_json::Value) -> bool {
    parse_fields(Fields::from_iter([(key.to_owned(), value.clone())])).is_ok()
}

impl Settings {
    // Keep messages locked and hidden when the saved choice is unknown.
    fn protected() -> Self {
        Self {
            show_message_previews: false,
            hello_lock: HelloMode::Startup,
            ..Self::default()
        }
    }

    fn load(path: &Path) -> (Self, Option<LoadProblem>) {
        let bytes = match read_file(path) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return (Self::default(), None),
            Err(_) => {
                log::warn!("Could not read settings. Using protected defaults.");
                return (Self::protected(), Some(LoadProblem::Unreadable));
            }
        };
        let Ok(mut fields) = serde_json::from_slice::<Fields>(&bytes) else {
            log::warn!("Could not parse settings. Using protected defaults.");
            return (Self::protected(), Some(LoadProblem::Recovered));
        };
        if !fields.contains_key("hotkey")
            && fields
                .get("hotkey_enabled")
                .and_then(serde_json::Value::as_bool)
                == Some(false)
        {
            fields.insert("hotkey".into(), serde_json::Value::Null);
        }
        match parse_fields(fields.clone()) {
            Ok(settings) => (settings, None),
            Err(_) => {
                log::warn!("Could not load every setting. Keeping the valid ones.");
                (Self::recover(fields), Some(LoadProblem::Recovered))
            }
        }
    }

    fn recover(mut fields: Fields) -> Self {
        if let Some(serde_json::Value::Object(mutes)) = fields.get_mut("muted_senders") {
            mutes.retain(|tag, entry| {
                parses_alone("muted_senders", &serde_json::json!({ (tag): entry }))
            });
        }
        let saved = fields.len();
        let lock_saved = fields.contains_key("hello_lock");
        let previews_saved = fields.contains_key("show_message_previews");
        fields.retain(|key, value| parses_alone(key, value));
        log::warn!("Unreadable settings reset: {}.", saved - fields.len());
        let lock_lost = lock_saved && !fields.contains_key("hello_lock");
        let previews_lost = previews_saved && !fields.contains_key("show_message_previews");
        let Ok(mut settings) = parse_fields(fields) else {
            return Self::protected();
        };
        if lock_lost {
            settings.hello_lock = HelloMode::Startup;
        }
        if lock_lost || previews_lost {
            settings.show_message_previews = false;
        }
        settings
    }

    fn save(&self, path: &Path) -> io::Result<()> {
        save_json(path, self)
    }

    fn is_tag_muted(&self, tag: &str, now: i64) -> bool {
        self.muted_senders
            .get(tag)
            .is_some_and(|entry| entry.end().is_active(now))
    }

    fn prune_mutes(&mut self, now: i64) -> bool {
        let previous = self.muted_senders.len();
        self.muted_senders
            .retain(|tag, entry| mutes::valid_tag(tag) && !entry.end().has_passed(now));
        self.muted_senders.len() != previous
    }
}

pub struct SettingsStore {
    path: PathBuf,
    problem: Option<LoadProblem>,
    unsaved: AtomicBool,
    current: Mutex<Settings>,
    #[cfg(windows)]
    new_mute_salt: bool,
}

impl SettingsStore {
    pub fn open(directory: PathBuf) -> Self {
        let path = directory.join("settings.json");
        let (mut settings, mut problem) = Settings::load(&path);
        // Copy the original first, so a failed save cannot lose it.
        if problem == Some(LoadProblem::Recovered)
            && fs::copy(&path, directory.join("settings.json.bad")).is_err()
        {
            log::warn!("Could not keep a copy of the previous settings. Changes won't be saved.");
            settings = Settings::protected();
            problem = Some(LoadProblem::Unreadable);
        }
        let can_save = problem != Some(LoadProblem::Unreadable);
        let was_unsalted = settings.mute_salt.is_none();
        if settings.mute_salt.is_none() {
            let mut salt = [0; 32];
            if getrandom::fill(&mut salt).is_ok() {
                settings.muted_senders =
                    mutes::rekey(std::mem::take(&mut settings.muted_senders), &salt);
                settings.mute_salt = Some(salt);
            } else {
                log::warn!("Could not initialize notification tags.");
            }
        }
        let new_mute_salt = was_unsalted && settings.mute_salt.is_some();
        let unsaved =
            can_save && (new_mute_salt || problem.is_some()) && settings.save(&path).is_err();
        if unsaved {
            log::warn!("Could not save initial settings.");
        }
        Self {
            path,
            problem,
            unsaved: AtomicBool::new(unsaved),
            #[cfg(windows)]
            new_mute_salt,
            current: Mutex::new(settings),
        }
    }

    pub fn problem(&self) -> Option<LoadProblem> {
        self.problem
    }

    #[cfg(windows)]
    pub fn new_mute_salt(&self) -> bool {
        self.new_mute_salt
    }

    pub fn sender_tag(&self, account: Account, sender: &str) -> Option<String> {
        let settings = self.current.lock().ok()?;
        mutes::sender_tag(settings.mute_salt.as_ref()?, account, sender)
    }

    pub fn show_message_previews(&self) -> bool {
        self.current
            .lock()
            .is_ok_and(|settings| settings.show_message_previews && !settings.hello_lock.enabled())
    }

    pub fn hello_lock(&self) -> HelloMode {
        self.current
            .lock()
            .map(|settings| settings.hello_lock)
            .unwrap_or_default()
    }

    pub fn set_hello_lock(&self, mode: HelloMode) {
        if let Ok(mut settings) = self.current.lock() {
            settings.hello_lock = mode;
            self.persist(&settings);
        }
    }

    pub fn set_message_previews(&self, enabled: bool) {
        if let Ok(mut settings) = self.current.lock() {
            settings.show_message_previews = enabled;
            self.persist(&settings);
        }
    }

    #[cfg(any(windows, test))]
    pub fn mute_sender(&self, tag: String, entry: MuteEntry, now: i64) {
        if entry.end().is_active(now)
            && let Ok(mut settings) = self.current.lock()
            && mutes::valid_tag(&tag)
        {
            settings.prune_mutes(now);
            settings.muted_senders.insert(tag, entry);
            self.persist(&settings);
        }
    }

    pub fn is_conversation_muted(&self, account: Account, title: &str, now: i64) -> bool {
        self.current.lock().is_ok_and(|settings| {
            settings.mute_salt.as_ref().is_some_and(|salt| {
                [
                    mutes::sender_tag(salt, account, title),
                    mutes::short_title_tag(salt, account, title),
                ]
                .into_iter()
                .flatten()
                .any(|tag| settings.is_tag_muted(&tag, now))
            })
        })
    }

    #[cfg(test)]
    fn is_sender_muted(&self, tag: &str, now: i64) -> bool {
        self.current
            .lock()
            .is_ok_and(|settings| settings.is_tag_muted(tag, now))
    }

    #[cfg(any(windows, test))]
    pub fn prune_mutes(&self, now: i64) -> bool {
        let Ok(mut settings) = self.current.lock() else {
            return false;
        };
        let changed = settings.prune_mutes(now);
        if changed {
            self.persist(&settings);
        }
        changed
    }

    pub fn muted_conversations(&self, now: i64) -> BTreeMap<String, MuteEntry> {
        let Ok(mut settings) = self.current.lock() else {
            return BTreeMap::new();
        };
        if settings.prune_mutes(now) {
            self.persist(&settings);
        }
        // Include mutes saved with a wrong clock, so Settings can remove them.
        settings.muted_senders.clone()
    }

    pub fn unmute_sender(&self, tag: &str) {
        if let Ok(mut settings) = self.current.lock()
            && settings.muted_senders.remove(tag).is_some()
        {
            self.persist(&settings);
        }
    }

    pub fn has_recovery_copy(&self) -> bool {
        self.path
            .with_extension("json.bad")
            .try_exists()
            .unwrap_or(true)
    }

    pub fn clear_recovered_second_mutes(&self) -> io::Result<()> {
        let path = self.path.with_extension("json.bad");
        let metadata = fs::symlink_metadata(&path)?;
        if !metadata.is_file() || crate::accounts::is_redirected(&metadata) {
            return Err(io::Error::other("Invalid recovery file."));
        }
        let json = fs::read_to_string(&path)?;
        let mut fields = recovery_fields(&json)?;
        let Some(entries) = fields.remove("muted_senders") else {
            return Ok(());
        };
        let mut mutes = recovery_fields(entries.get())?;
        let before = mutes.len();
        let mut unknown = false;
        mutes.retain(|_, entry| {
            if entry.get().parse::<i64>().is_ok() {
                return true;
            }
            let account = recovery_fields(entry.get()).ok().and_then(|fields| {
                serde_json::from_str::<Account>(fields.get("account")?.get()).ok()
            });
            unknown |= account.is_none();
            account != Some(Account::Second)
        });
        if before != mutes.len() {
            let remaining = serde_json::value::to_raw_value(&mutes)?;
            fields.insert("muted_senders".into(), &remaining);
            save_json(&path, &fields)?;
        }
        if unknown {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }

    pub fn forget_second(&self) -> io::Result<()> {
        if self.problem == Some(LoadProblem::Unreadable) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut current = self.current.lock().map_err(|_| io::ErrorKind::Other)?;
        let mut next = current.clone();
        next.second_enabled = false;
        next.second_paired = false;
        next.muted_senders.retain(|_, entry| {
            matches!(
                entry,
                MuteEntry::Conversation {
                    account: Account::Main,
                    ..
                }
            )
        });
        // Don't remove the profile if the old account would return on restart.
        next.save(&self.path)?;
        *current = next;
        self.unsaved.store(false, Ordering::Relaxed);
        Ok(())
    }

    pub fn unmute_all(&self) {
        if let Ok(mut settings) = self.current.lock()
            && !settings.muted_senders.is_empty()
        {
            settings.muted_senders.clear();
            self.persist(&settings);
        }
    }

    pub fn hotkey(&self) -> Option<HotkeyPreset> {
        self.current
            .lock()
            .ok()
            .and_then(|settings| settings.hotkey)
    }

    pub fn text_size(&self) -> zoom::Preset {
        self.current
            .lock()
            .map(|settings| settings.text_size)
            .unwrap_or_default()
    }

    pub fn set_text_size(&self, preset: zoom::Preset) {
        if let Ok(mut settings) = self.current.lock() {
            settings.text_size = preset;
            self.persist(&settings);
        }
    }

    pub fn notification_sound(&self) -> Sound {
        self.current
            .lock()
            .map(|settings| settings.notification_sound)
            .unwrap_or_default()
    }

    pub fn set_notification_sound(&self, sound: Sound) {
        if let Ok(mut settings) = self.current.lock() {
            settings.notification_sound = sound;
            self.persist(&settings);
        }
    }

    pub fn flash_taskbar(&self) -> bool {
        self.current
            .lock()
            .is_ok_and(|settings| settings.flash_taskbar)
    }

    pub fn set_flash_taskbar(&self, enabled: bool) {
        if let Ok(mut settings) = self.current.lock() {
            settings.flash_taskbar = enabled;
            self.persist(&settings);
        }
    }

    #[cfg(any(windows, test))]
    pub fn is_paired(&self, account: Account) -> bool {
        self.current.lock().is_ok_and(|settings| match account {
            Account::Main => settings.paired,
            Account::Second => settings.second_paired,
        })
    }

    pub fn set_paired(&self, account: Account, paired: bool) {
        if let Ok(mut settings) = self.current.lock() {
            let saved = match account {
                Account::Main => &mut settings.paired,
                Account::Second => &mut settings.second_paired,
            };
            if std::mem::replace(saved, paired) != paired {
                self.persist(&settings);
            }
        }
    }

    pub fn take_portable_warning(&self) -> bool {
        let Ok(mut settings) = self.current.lock() else {
            return false;
        };
        if settings.portable_warning_shown {
            return false;
        }
        settings.portable_warning_shown = true;
        self.persist(&settings);
        true
    }

    pub fn set_hotkey(&self, hotkey: Option<HotkeyPreset>) {
        if let Ok(mut settings) = self.current.lock() {
            settings.hotkey = hotkey;
            self.persist(&settings);
        }
    }

    pub fn update_preferences(&self) -> (bool, Option<u64>) {
        self.current
            .lock()
            .map(|settings| (settings.automatic_update_checks, settings.last_update_check))
            .unwrap_or_default()
    }

    pub fn quiet_preferences(&self) -> QuietPreferences {
        self.current
            .lock()
            .map(|settings| settings.quiet)
            .unwrap_or_default()
    }

    pub fn window_preferences(&self, account: Account) -> WindowPreferences {
        self.current
            .lock()
            .map(|settings| match account {
                Account::Main => settings.window,
                Account::Second => settings.second_window,
            })
            .unwrap_or_default()
    }

    pub fn second_enabled(&self) -> bool {
        self.current
            .lock()
            .is_ok_and(|settings| settings.second_enabled)
    }

    pub fn set_second_enabled(&self, enabled: bool) {
        if let Ok(mut settings) = self.current.lock() {
            settings.second_enabled = enabled;
            self.persist(&settings);
        }
    }

    pub fn mica_title_bar(&self) -> bool {
        self.current
            .lock()
            .is_ok_and(|settings| settings.mica_title_bar)
    }

    pub fn set_mica_title_bar(&self, enabled: bool) {
        if let Ok(mut settings) = self.current.lock() {
            settings.mica_title_bar = enabled;
            self.persist(&settings);
        }
    }

    pub fn hide_on_lock(&self) -> bool {
        self.current
            .lock()
            .map(|settings| settings.hide_on_lock)
            .unwrap_or(true)
    }

    pub fn set_hide_on_lock(&self, enabled: bool) {
        if let Ok(mut settings) = self.current.lock() {
            settings.hide_on_lock = enabled;
            self.persist(&settings);
        }
    }

    pub fn set_window_preferences(&self, account: Account, preferences: WindowPreferences) {
        if let Ok(mut settings) = self.current.lock() {
            match account {
                Account::Main => settings.window = preferences,
                Account::Second => settings.second_window = preferences,
            }
            self.persist(&settings);
        }
    }

    pub fn set_quiet_hours(&self, quiet_hours: Option<quiet::Hours>) {
        if let Ok(mut settings) = self.current.lock() {
            settings.quiet.quiet_hours = quiet_hours;
            self.persist(&settings);
        }
    }

    pub fn toggle_pause(&self, now: i64, kind: Pause, end: i64) {
        self.change_pause(now, Some(kind), end);
    }

    #[cfg(any(windows, test))]
    pub fn toggle_active_pause(&self, now: i64, hour_end: i64) {
        self.change_pause(now, None, hour_end);
    }

    fn change_pause(&self, now: i64, requested: Option<Pause>, end: i64) {
        if let Ok(mut settings) = self.current.lock() {
            let pause = &mut settings.quiet;
            if requested.is_none_or(|kind| pause.pause_kind == Some(kind))
                && quiet::active_pause(now, pause.paused_until).is_some()
            {
                pause.paused_until = None;
                pause.pause_kind = None;
            } else {
                pause.paused_until = Some(end);
                pause.pause_kind = Some(requested.unwrap_or(Pause::Hour));
            }
            self.persist(&settings);
        }
    }

    pub fn resume(&self) {
        if let Ok(mut settings) = self.current.lock() {
            settings.quiet.paused_until = None;
            settings.quiet.pause_kind = None;
            self.persist(&settings);
        }
    }

    pub fn pause(&self, kind: Pause, end: i64) {
        if let Ok(mut settings) = self.current.lock() {
            settings.quiet.paused_until = Some(end);
            settings.quiet.pause_kind = Some(kind);
            self.persist(&settings);
        }
    }

    pub fn set_automatic_update_checks(&self, enabled: bool) {
        if let Ok(mut settings) = self.current.lock() {
            settings.automatic_update_checks = enabled;
            self.persist(&settings);
        }
    }

    pub fn record_update_check(&self, timestamp: u64) {
        if let Ok(mut settings) = self.current.lock() {
            settings.last_update_check = Some(timestamp);
            self.persist(&settings);
        }
    }

    pub fn last_release_version(&self) -> Option<String> {
        self.current
            .lock()
            .ok()
            .and_then(|settings| settings.last_release_version.clone())
    }

    pub fn record_release_version(&self, version: String) {
        if let Ok(mut settings) = self.current.lock()
            && settings.last_release_version.as_ref() != Some(&version)
        {
            settings.last_release_version = Some(version);
            self.persist(&settings);
        }
    }

    pub fn take_tray_hint(&self) -> bool {
        let Ok(mut settings) = self.current.lock() else {
            return false;
        };
        if settings.tray_hint_shown {
            return false;
        }

        settings.tray_hint_shown = true;
        self.persist(&settings);
        true
    }

    pub fn unsaved(&self) -> bool {
        self.unsaved.load(Ordering::Relaxed)
    }

    pub fn retry_save(&self) {
        // Always write the latest choices, even if another control changed since the error.
        if let Ok(settings) = self.current.lock()
            && self.unsaved()
        {
            self.persist(&settings);
        }
    }

    fn persist(&self, settings: &Settings) {
        // Leave a file that TextPier could not read or copy as it is.
        if self.problem == Some(LoadProblem::Unreadable) {
            return;
        }
        let failed = settings.save(&self.path).is_err();
        self.unsaved.store(failed, Ordering::Relaxed);
        if failed {
            log::warn!("Could not save settings.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn retry_saves_privacy_choices_after_windows_releases_the_file() -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::open(dir.path().into());
        let before = fs::read(&store.path)?;
        let hold = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&store.path)?;
        store.set_message_previews(false);
        assert!(store.unsaved());
        assert!(!store.show_message_previews());
        store.set_hello_lock(HelloMode::EveryOpen);
        store.set_automatic_update_checks(false);
        store.retry_save();
        assert!(store.unsaved());
        assert_eq!(store.hello_lock(), HelloMode::EveryOpen);
        assert_eq!(fs::read(&store.path)?, before);
        drop(hold);
        store.retry_save();
        assert!(!store.unsaved());
        let reopened = SettingsStore::open(dir.path().into());
        assert_eq!(reopened.hello_lock(), HelloMode::EveryOpen);
        assert!(!reopened.update_preferences().0);
        reopened.set_hello_lock(HelloMode::Off);
        assert!(!reopened.show_message_previews());
        Ok(())
    }

    #[test]
    fn a_later_write_saves_all_changes_after_a_directory_error() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config");
        let store = SettingsStore::open(path.clone());
        let previous = dir.path().join("previous");
        fs::rename(&path, &previous)?;
        fs::write(&path, "occupied")?;
        store.set_message_previews(false);
        assert!(store.unsaved());
        assert_eq!(fs::read_to_string(&path)?, "occupied");
        fs::remove_file(&path)?;
        fs::rename(previous, &path)?;
        store.set_flash_taskbar(true);
        assert!(!store.unsaved());
        let reopened = SettingsStore::open(path);
        assert!(!reopened.show_message_previews());
        assert!(reopened.flash_taskbar());
        Ok(())
    }

    #[test]
    fn remembers_each_pairing_and_shows_the_portable_warning_once() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::open(dir.path().into());
        assert!(!store.flash_taskbar());
        assert!(!store.is_paired(Account::Main));
        assert!(store.take_portable_warning());
        store.set_paired(Account::Second, true);
        let reopened = SettingsStore::open(dir.path().into());
        assert!(!reopened.is_paired(Account::Main));
        assert!(reopened.is_paired(Account::Second));
        assert!(!reopened.take_portable_warning());
        Ok(())
    }

    #[test]
    fn preserves_each_window_preferences_between_launches() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::open(dir.path().into());
        assert!(!store.second_enabled());
        let mut main = WindowPreferences::default();
        main.compact = true;
        let mut second = WindowPreferences::default();
        second.keep_on_top = true;
        store.set_window_preferences(Account::Main, main);
        store.set_window_preferences(Account::Second, second);
        store.set_second_enabled(true);
        let reopened = SettingsStore::open(dir.path().into());
        assert!(reopened.second_enabled());
        assert_eq!(reopened.window_preferences(Account::Main), main);
        assert_eq!(reopened.window_preferences(Account::Second), second);
        Ok(())
    }

    #[test]
    fn missing_file_uses_defaults() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let (settings, problem) = Settings::load(&directory.path().join("settings.json"));
        assert_eq!(problem, None);
        assert!(settings.show_message_previews);
        assert!(!settings.tray_hint_shown);
        assert_eq!(settings.hotkey, Some(HotkeyPreset::default()));
        assert!(settings.automatic_update_checks);
        assert!(settings.mica_title_bar);
        assert!(settings.hide_on_lock);
        assert_eq!(settings.notification_sound, Sound::WindowsDefault);
        assert!(settings.last_update_check.is_none());
        Ok(())
    }

    #[test]
    fn hello_suppresses_previews_without_changing_the_saved_preview_choice() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::open(dir.path().into());
        assert_eq!(store.hello_lock(), HelloMode::Off);
        assert!(store.show_message_previews());
        store.set_hello_lock(HelloMode::AwayFive);
        let store = SettingsStore::open(dir.path().into());
        assert_eq!(store.hello_lock(), HelloMode::AwayFive);
        assert!(!store.show_message_previews());
        store.set_hello_lock(HelloMode::Off);
        assert!(store.show_message_previews());
        Ok(())
    }

    #[test]
    fn saves_settings_and_replaces_the_previous_file() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let store = SettingsStore::open(directory.path().to_path_buf());
        store.set_message_previews(false);
        store.set_hotkey(Some(HotkeyPreset::CtrlAltM));
        store.set_automatic_update_checks(false);
        store.set_mica_title_bar(false);
        store.set_hide_on_lock(false);
        store.set_text_size(zoom::Preset::Percent125);
        store.set_notification_sound(Sound::Message);
        store.record_update_check(123);
        store.record_release_version("0.3.5".into());
        assert!(store.take_tray_hint());
        assert!(!store.take_tray_hint());

        let reopened = SettingsStore::open(directory.path().to_path_buf());
        assert!(!reopened.show_message_previews());
        assert_eq!(reopened.hotkey(), Some(HotkeyPreset::CtrlAltM));
        assert_eq!(reopened.update_preferences(), (false, Some(123)));
        assert_eq!(reopened.last_release_version().as_deref(), Some("0.3.5"));
        assert!(!reopened.mica_title_bar());
        assert!(!reopened.hide_on_lock());
        assert_eq!(reopened.text_size(), zoom::Preset::Percent125);
        assert_eq!(reopened.notification_sound(), Sound::Message);
        assert!(!reopened.take_tray_hint());
        assert_eq!(fs::read_dir(directory.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn damaged_files_start_locked_and_keep_a_copy() -> io::Result<()> {
        for damaged in ["", "{", "[]", r#"{"hello_lock":"away_five","text_size""#] {
            let directory = tempfile::tempdir()?;
            let path = directory.path().join("settings.json");
            let copy = directory.path().join("settings.json.bad");
            fs::write(&path, damaged)?;
            fs::write(&copy, "older")?;
            let store = SettingsStore::open(directory.path().into());
            assert_eq!(store.problem(), Some(LoadProblem::Recovered));
            assert_eq!(store.hello_lock(), HelloMode::Startup);
            assert_eq!(fs::read_to_string(&copy)?, damaged);
            store.set_hello_lock(HelloMode::Off);
            assert!(!store.show_message_previews());

            let reopened = SettingsStore::open(directory.path().into());
            assert_eq!(reopened.problem(), None);
            assert_eq!(reopened.hello_lock(), HelloMode::Off);
        }
        Ok(())
    }

    #[test]
    fn one_unknown_value_keeps_the_other_settings() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        let tag = "0123456789abcdef";
        let salt = [0_u8; 32];
        let saved = serde_json::json!({
            "hello_lock": "away_five",
            "show_message_previews": true,
            "hide_on_lock": false,
            "text_size": "from_a_newer_version",
            "quiet_hours": [22, 7],
            "keep_on_top": true,
            "mute_salt": salt,
            "muted_senders": {
                (tag): {"account": "main", "title": "Example", "end": "always"},
                "fedcba9876543210": {"account": "main", "title": "Other", "end": "later"},
            },
        });
        fs::write(&path, saved.to_string())?;
        for problem in [Some(LoadProblem::Recovered), None] {
            let store = SettingsStore::open(directory.path().into());
            assert_eq!(store.problem(), problem);
            assert_eq!(store.hello_lock(), HelloMode::AwayFive);
            assert!(!store.hide_on_lock());
            assert_eq!(store.text_size(), zoom::Preset::default());
            assert_eq!(store.quiet_preferences().quiet_hours, Some((22, 7)));
            assert!(store.window_preferences(Account::Main).keep_on_top);
            assert!(store.is_sender_muted(tag, 100));
            assert_eq!(store.muted_conversations(100).len(), 1);
        }
        let copy = fs::read_to_string(directory.path().join("settings.json.bad"))?;
        assert_eq!(copy, saved.to_string());
        Ok(())
    }

    #[test]
    fn unknown_privacy_choices_use_the_protected_value() -> io::Result<()> {
        for (json, lock, previews) in [
            (
                r#"{"hello_lock":"face","show_message_previews":true}"#,
                HelloMode::Startup,
                false,
            ),
            (
                r#"{"hello_lock":"every_open","show_message_previews":"some"}"#,
                HelloMode::EveryOpen,
                false,
            ),
            (r#"{"text_size":"giant"}"#, HelloMode::Off, true),
        ] {
            let directory = tempfile::tempdir()?;
            let path = directory.path().join("settings.json");
            fs::write(&path, json)?;
            let (settings, problem) = Settings::load(&path);
            assert_eq!(problem, Some(LoadProblem::Recovered));
            assert_eq!(settings.hello_lock, lock);
            assert_eq!(settings.show_message_previews, previews);
        }
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn a_file_held_by_another_program_is_left_unchanged() -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;

        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        let saved = r#"{"hello_lock":"every_open"}"#;
        fs::write(&path, saved)?;
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)?;
        let store = SettingsStore::open(directory.path().into());
        assert_eq!(store.problem(), Some(LoadProblem::Unreadable));
        assert_eq!(store.hello_lock(), HelloMode::Startup);
        assert!(!store.show_message_previews());
        drop(held);
        assert!(store.forget_second().is_err());
        store.set_hello_lock(HelloMode::Off);
        store.retry_save();
        assert!(!store.unsaved());
        assert_eq!(fs::read_to_string(&path)?, saved);

        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)?;
        let release = std::thread::spawn(move || {
            std::thread::sleep(READ_DELAY);
            drop(held);
        });
        let store = SettingsStore::open(directory.path().into());
        assert!(release.join().is_ok());
        assert_eq!(store.problem(), None);
        assert_eq!(store.hello_lock(), HelloMode::EveryOpen);
        Ok(())
    }

    #[test]
    fn a_failed_copy_uses_protected_settings_and_keeps_the_original() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        let saved = r#"{"hello_lock":"off","text_size":"giant"}"#;
        fs::write(&path, saved)?;
        fs::create_dir(directory.path().join("settings.json.bad"))?;
        let store = SettingsStore::open(directory.path().into());
        assert_eq!(store.problem(), Some(LoadProblem::Unreadable));
        assert_eq!(store.hello_lock(), HelloMode::Startup);
        assert!(!store.show_message_previews());
        store.set_hide_on_lock(false);
        assert_eq!(fs::read_to_string(&path)?, saved);
        Ok(())
    }

    #[test]
    fn a_timed_mute_survives_a_clock_that_is_briefly_wrong() -> io::Result<()> {
        use crate::mutes::End;
        let directory = tempfile::tempdir()?;
        let store = SettingsStore::open(directory.path().into());
        let now = 1_800_000_000;
        let tag = store
            .sender_tag(Account::Main, "Example")
            .expect("salt should be available");
        let entry = MuteEntry::new(Account::Main, "Example", End::At(now + 28_800))
            .ok_or_else(|| io::Error::other("Expected a mute entry."))?;
        store.mute_sender(tag, entry, now);
        assert!(!store.prune_mutes(1_000));
        assert!(!store.is_conversation_muted(Account::Main, "Example", 1_000));
        assert_eq!(store.muted_conversations(1_000).len(), 1);
        assert!(store.is_conversation_muted(Account::Main, "Example", now));
        assert_eq!(store.muted_conversations(now).len(), 1);
        assert!(store.prune_mutes(now + 28_800));
        Ok(())
    }

    #[test]
    fn long_titles_with_the_same_start_have_separate_mutes() -> io::Result<()> {
        use crate::mutes::End;
        let directory = tempfile::tempdir()?;
        let store = SettingsStore::open(directory.path().into());
        let start = "Example group ".repeat(10);
        let (first, second) = (format!("{start}one"), format!("{start}two"));
        let entry = |title: &str| {
            MuteEntry::new(Account::Main, title, End::Always)
                .ok_or_else(|| io::Error::other("Expected a mute entry."))
        };
        let tag = store
            .sender_tag(Account::Main, &first)
            .expect("salt should be available");
        store.mute_sender(tag, entry(&first)?, 100);
        assert!(store.is_conversation_muted(Account::Main, &first, 100));
        assert!(!store.is_conversation_muted(Account::Main, &second, 100));

        // Mutes saved before full titles were used still cover the shortened title.
        let short = crate::bridge::clean_text(&second, 64, false);
        let old = store
            .sender_tag(Account::Main, &short)
            .expect("salt should be available");
        store.mute_sender(old, entry(&second)?, 100);
        assert!(store.is_conversation_muted(Account::Main, &second, 100));
        Ok(())
    }

    #[test]
    fn migrates_the_legacy_toggle_and_preserves_an_explicit_choice() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        for (json, expected) in [
            (r#"{"hotkey_enabled":false}"#, None),
            (r#"{"hotkey_enabled":true}"#, Some(HotkeyPreset::default())),
            (r#"{"hotkey":null,"hotkey_enabled":true}"#, None),
            (
                r#"{"hotkey":"alt_shift_m","hotkey_enabled":false}"#,
                Some(HotkeyPreset::AltShiftM),
            ),
        ] {
            fs::write(&path, json)?;
            assert_eq!(Settings::load(&path).0.hotkey, expected);
        }
        let store = SettingsStore::open(directory.path().to_path_buf());
        store.set_hotkey(None);
        let saved = fs::read_to_string(&path)?;
        assert!(!saved.contains("hotkey_enabled"));
        assert_eq!(Settings::load(&path).0.hotkey, None);
        Ok(())
    }

    #[test]
    fn keeps_quiet_hours_and_toggles_the_saved_pause_after_relaunch() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let store = SettingsStore::open(directory.path().to_path_buf());
        store.set_quiet_hours(Some((22, 7)));
        store.toggle_pause(100, Pause::Hour, 3_700);
        let reopened = SettingsStore::open(directory.path().to_path_buf());
        assert_eq!(
            reopened.quiet_preferences(),
            QuietPreferences {
                quiet_hours: Some((22, 7)),
                paused_until: Some(3_700),
                pause_kind: Some(Pause::Hour),
            }
        );
        reopened.toggle_pause(150, Pause::Hour, 3_750);
        assert_eq!(reopened.quiet_preferences().paused_until, None);
        reopened.toggle_pause(200, Pause::Tomorrow, 8_000);
        reopened.toggle_pause(8_000, Pause::Tomorrow, 16_000);
        assert_eq!(reopened.quiet_preferences().paused_until, Some(16_000));
        Ok(())
    }

    #[test]
    fn preview_button_resumes_any_pause_and_preserves_the_daily_schedule() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let store = SettingsStore::open(directory.path().into());
        store.set_quiet_hours(Some((22, 7)));
        store.pause(Pause::Tomorrow, 8_000);
        store.toggle_active_pause(200, 3_800);
        assert_eq!(
            store.quiet_preferences(),
            QuietPreferences {
                quiet_hours: Some((22, 7)),
                paused_until: None,
                pause_kind: None,
            }
        );
        store.toggle_active_pause(8_000, 11_600);
        assert_eq!(store.quiet_preferences().pause_kind, Some(Pause::Hour));
        assert_eq!(store.quiet_preferences().paused_until, Some(11_600));
        store.toggle_active_pause(11_600, 15_200);
        assert_eq!(store.quiet_preferences().paused_until, Some(15_200));
        let schedule = store.quiet_preferences().quiet_hours;
        for _ in 0..2 {
            store.resume();
            assert_eq!(
                store.quiet_preferences(),
                QuietPreferences {
                    quiet_hours: schedule,
                    ..QuietPreferences::default()
                }
            );
        }
        Ok(())
    }

    #[test]
    fn ignores_unknown_fields_and_supplies_missing_fields() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        fs::write(
            &path,
            r#"{"show_message_previews":false,"future_setting":true}"#,
        )?;
        assert_eq!(
            Settings::load(&path),
            (
                Settings {
                    show_message_previews: false,
                    ..Settings::default()
                },
                None
            )
        );
        Ok(())
    }

    #[test]
    fn loads_saved_quiet_hours_and_sender_mute_expiry() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        let tag = "0123456789abcdef";
        let end = 1_772_952_600;
        let salt = [0_u8; 32];
        let saved = serde_json::json!({
            "quiet_hours": [22, 7],
            "pause_kind": "tomorrow",
            "paused_until": end,
            "mute_salt": salt,
            "muted_senders": {
                (tag): {"account": "main", "title": "Example", "end": {"at": end}}
            }
        });
        fs::write(&path, saved.to_string())?;
        let store = SettingsStore::open(directory.path().into());

        assert_eq!(
            store.quiet_preferences(),
            QuietPreferences {
                quiet_hours: Some((22, 7)),
                paused_until: Some(end),
                pause_kind: Some(Pause::Tomorrow),
            }
        );
        assert_eq!(
            quiet::active_pause(end - 1, store.quiet_preferences().paused_until)
                .map(jiff::Timestamp::as_second),
            Some(end)
        );
        assert!(quiet::active_pause(end, store.quiet_preferences().paused_until).is_none());
        assert!(store.is_sender_muted(tag, end - 1));
        assert!(!store.is_sender_muted(tag, end));

        store.set_message_previews(false);
        let written: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
        for field in ["quiet_hours", "pause_kind", "paused_until", "muted_senders"] {
            assert_eq!(written[field], saved[field]);
        }
        Ok(())
    }

    #[test]
    fn migrates_v040_mutes_and_prunes_expired_entries_from_disk() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        fs::write(
            &path,
            r#"{"muted_senders":{
            "0123456789abcdef":3700,
            "fedcba9876543210":{"account":"main","title":"Example","end":{"at":3700}}
        }}"#,
        )?;
        let store = SettingsStore::open(directory.path().into());
        let tag = store
            .sender_tag(Account::Main, "Example")
            .expect("salt should be available");
        assert_ne!(tag, "fedcba9876543210");
        assert!(store.is_sender_muted(&tag, 3_699));
        assert_eq!(store.muted_conversations(3_699).len(), 1);
        assert!(!store.is_sender_muted("0123456789abcdef", 3_699));
        assert!(!store.is_sender_muted(&tag, 3_700));
        assert!(store.prune_mutes(3_700));
        assert!(store.muted_conversations(3_700).is_empty());
        assert!(Settings::load(&path).0.muted_senders.is_empty());
        Ok(())
    }

    #[test]
    fn saves_clean_sender_and_unmutes_only_the_selected_tag() -> io::Result<()> {
        use crate::mutes::End;
        let directory = tempfile::tempdir()?;
        let store = SettingsStore::open(directory.path().into());
        let title = format!("Example\n{}", "á".repeat(80));
        let tag = store
            .sender_tag(Account::Main, &title)
            .expect("salt should be available");
        let other = store
            .sender_tag(Account::Main, "Another")
            .expect("salt should be available");
        let entry = MuteEntry::new(Account::Main, &title, End::Always)
            .ok_or_else(|| io::Error::other("Expected a mute entry."))?;
        let another = MuteEntry::new(Account::Main, "Another", End::At(3_700))
            .ok_or_else(|| io::Error::other("Expected a mute entry."))?;
        store.mute_sender(tag.clone(), entry, 100);
        store.mute_sender(other.clone(), another, 100);
        let reopened = SettingsStore::open(directory.path().into());
        assert_eq!(
            reopened.sender_tag(Account::Main, &title),
            Some(tag.clone())
        );
        assert_eq!(
            reopened.muted_conversations(100).get(&tag),
            Some(&MuteEntry::Conversation {
                account: Account::Main,
                title: format!("Example{}…", "á".repeat(56)),
                end: End::Always,
            })
        );
        assert!(reopened.is_sender_muted(&tag, i64::MAX));
        reopened.unmute_sender(&other);
        assert!(reopened.is_sender_muted(&tag, 100));
        assert!(!reopened.is_sender_muted(&other, 100));
        reopened.unmute_all();
        assert!(
            SettingsStore::open(directory.path().into())
                .muted_conversations(100)
                .is_empty()
        );
        Ok(())
    }

    #[test]
    #[cfg(windows)]
    fn failed_removal_keeps_the_second_account_until_settings_can_be_saved() -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::open(dir.path().into());
        store.set_second_enabled(true);
        store.set_paired(Account::Second, true);
        let before = fs::read(&store.path)?;
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&store.path)?;
        assert!(store.forget_second().is_err());
        assert!(store.second_enabled() && store.is_paired(Account::Second));
        assert_eq!(fs::read(&store.path)?, before);
        drop(held);
        store.forget_second()?;
        let reopened = SettingsStore::open(dir.path().into());
        assert!(!reopened.second_enabled());
        assert!(!reopened.is_paired(Account::Second));
        Ok(())
    }

    #[test]
    fn removing_second_mutes_preserves_other_recovery_data() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        let backup = dir.path().join("settings.json.bad");
        let store = SettingsStore::open(dir.path().into());
        assert!(!store.has_recovery_copy());
        for (account, title) in [(Account::Main, "First"), (Account::Second, "Second sender")] {
            let tag = store
                .sender_tag(account, title)
                .ok_or(io::ErrorKind::InvalidData)?;
            let entry = MuteEntry::new(account, title, mutes::End::Always)
                .ok_or(io::ErrorKind::InvalidData)?;
            store.mute_sender(tag, entry, 100);
        }
        let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        data["text_size"] = serde_json::json!("invalid");
        data["future"] = serde_json::json!({"keep": 42});
        fs::write(&path, data.to_string())?;
        let recovered = SettingsStore::open(dir.path().into());
        assert!(recovered.has_recovery_copy());
        recovered.forget_second()?;
        assert!(!fs::read_to_string(&path)?.contains("Second sender"));
        assert_eq!(fs::read_to_string(&backup)?, data.to_string());
        recovered.clear_recovered_second_mutes()?;
        let tag = store
            .sender_tag(Account::Second, "Second sender")
            .ok_or(io::ErrorKind::InvalidData)?;
        data["muted_senders"]
            .as_object_mut()
            .ok_or(io::ErrorKind::InvalidData)?
            .remove(&tag);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(&backup)?)?,
            data
        );
        Ok(())
    }

    #[test]
    fn leaves_unreadable_recovery_data_in_place() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let backup = dir.path().join("settings.json.bad");
        let store = SettingsStore::open(dir.path().into());
        for damaged in [
            "{",
            r#"{"muted_senders":false}"#,
            r#"{"future":1,"future":2,"muted_senders":{"tag":{"account":"second"}}}"#,
            r#"{"muted_senders":{},"muted_senders":{"tag":{"account":"second"}}}"#,
            r#"{"muted_senders":{"tag":{"account":"second"},"tag":{"account":"main"}}}"#,
            r#"{"muted_senders":{"tag":{"account":"second","account":"main"}}}"#,
            r#"{"muted_senders":{"old":{"title":"Unknown"}}}"#,
        ] {
            fs::write(&backup, damaged)?;
            assert!(store.clear_recovered_second_mutes().is_err());
            assert_eq!(fs::read_to_string(&backup)?, damaged);
        }
        Ok(())
    }

    #[test]
    fn removing_the_second_account_keeps_main_mutes() -> io::Result<()> {
        use crate::mutes::End;
        let directory = tempfile::tempdir()?;
        let store = SettingsStore::open(directory.path().into());
        for account in Account::ALL {
            let title = "Example";
            let tag = store
                .sender_tag(account, title)
                .expect("salt should be available");
            let entry = MuteEntry::new(account, title, End::Always)
                .ok_or_else(|| io::Error::other("Expected a mute entry."))?;
            store.mute_sender(tag, entry, 100);
        }
        store.forget_second()?;
        let reopened = SettingsStore::open(directory.path().into());
        assert_eq!(reopened.muted_conversations(100).len(), 1);
        assert!(
            reopened.is_sender_muted(
                &reopened
                    .sender_tag(Account::Main, "Example")
                    .expect("salt should be available"),
                100,
            )
        );
        Ok(())
    }
}
