use std::{collections::BTreeMap, sync::LazyLock};

pub const APP_NAME: &str = "TextPier";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Locale {
    English,
    Spanish,
    French,
    German,
    BrazilianPortuguese,
    Italian,
    Japanese,
    SimplifiedChinese,
    Hindi,
}

const SOURCES: [&str; 9] = [
    include_str!("../locales/en.json"),
    include_str!("../locales/es.json"),
    include_str!("../locales/fr.json"),
    include_str!("../locales/de.json"),
    include_str!("../locales/pt-BR.json"),
    include_str!("../locales/it.json"),
    include_str!("../locales/ja.json"),
    include_str!("../locales/zh-Hans.json"),
    include_str!("../locales/hi.json"),
];

type Catalog = BTreeMap<String, String>;
static CATALOGS: LazyLock<[Catalog; SOURCES.len()]> = LazyLock::new(|| {
    SOURCES.map(|source| {
        serde_json::from_str(source).unwrap_or_else(|error| {
            log::warn!("Could not load a translation catalog: {error}");
            Catalog::new()
        })
    })
});

impl Locale {
    pub fn current() -> Self {
        static DISPLAY: LazyLock<Locale> = LazyLock::new(|| {
            #[cfg(debug_assertions)]
            if let Ok(value) = std::env::var("TEXTPIER_TEST_LOCALE") {
                return Locale::from_tag(&value).unwrap_or(Locale::English);
            }
            display_locale().unwrap_or(Locale::English)
        });
        *DISPLAY
    }

    fn from_tag(tag: &str) -> Option<Self> {
        let tag = tag.to_ascii_lowercase();
        let mut parts = tag.split('-');
        match parts.next()? {
            "en" => Some(Self::English),
            "es" => Some(Self::Spanish),
            "fr" => Some(Self::French),
            "de" => Some(Self::German),
            "pt" => Some(Self::BrazilianPortuguese),
            "it" => Some(Self::Italian),
            "ja" => Some(Self::Japanese),
            "hi" => Some(Self::Hindi),
            "zh" if matches!(parts.next(), None | Some("hans" | "cn" | "sg")) => {
                Some(Self::SimplifiedChinese)
            }
            _ => None,
        }
    }

    pub fn text(self, key: &'static str) -> &'static str {
        CATALOGS[self as usize]
            .get(key)
            .or_else(|| CATALOGS[Self::English as usize].get(key))
            .map_or(key, String::as_str)
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::German => "de",
            Self::BrazilianPortuguese => "pt-BR",
            Self::Italian => "it",
            Self::Japanese => "ja",
            Self::SimplifiedChinese => "zh-Hans",
            Self::Hindi => "hi",
        }
    }

    pub fn format(self, key: &'static str, args: &[(&str, &str)]) -> String {
        let mut result = String::new();
        for part in self.text(key).split_inclusive('}') {
            if let Some((prefix, name)) =
                part.strip_suffix('}').and_then(|part| part.split_once('{'))
                && let Some((_, value)) = args.iter().find(|(key, _)| *key == name)
            {
                result.push_str(prefix);
                result.push_str(value);
            } else {
                result.push_str(part);
            }
        }
        result
    }
}

#[cfg(windows)]
fn display_locale() -> Option<Locale> {
    use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

    let mut count = 0;
    let mut length = 0;
    // A null buffer asks Windows for the required UTF-16 buffer length.
    if unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            std::ptr::null_mut(),
            &mut length,
        )
    } == 0
        || length == 0
    {
        return None;
    }
    let mut buffer = vec![0; length as usize];
    // Windows receives the allocated length and writes null-delimited language names.
    if unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            buffer.as_mut_ptr(),
            &mut length,
        )
    } == 0
    {
        return None;
    }
    buffer
        .split(|&unit| unit == 0)
        .take_while(|tag| !tag.is_empty())
        .find_map(|tag| Locale::from_tag(&String::from_utf16_lossy(tag)))
}

#[cfg(not(windows))]
fn display_locale() -> Option<Locale> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(text: &str) -> Vec<&str> {
        let mut names = Vec::new();
        for part in text.split_inclusive('}') {
            if let Some(part) = part.strip_suffix('}') {
                assert!(
                    part.matches('{').count() == 1,
                    "Invalid placeholder in {text}"
                );
                if let Some((_, name)) = part.split_once('{') {
                    assert!(!name.is_empty() && name.bytes().all(|byte| byte.is_ascii_lowercase()));
                    names.push(name);
                }
            } else {
                assert!(!part.contains('{'), "Unclosed placeholder in {text}");
            }
        }
        names.sort_unstable();
        names
    }

    #[test]
    fn catalogs_have_matching_keys_and_placeholders() -> serde_json::Result<()> {
        let english: Catalog = serde_json::from_str(SOURCES[0])?;
        for source in &SOURCES[1..] {
            let catalog: Catalog = serde_json::from_str(source)?;
            assert!(
                english.keys().eq(catalog.keys()),
                "Catalog keys differ from English"
            );
            for (key, text) in &catalog {
                assert!(!text.trim().is_empty(), "Missing text for {key}");
                assert_eq!(placeholders(text), placeholders(&english[key]), "{key}");
            }
        }
        Ok(())
    }

    #[test]
    fn matches_regions_and_keeps_traditional_chinese_on_fallback() {
        assert_eq!(Locale::from_tag("es-MX"), Some(Locale::Spanish));
        assert_eq!(Locale::from_tag("pt-BR"), Some(Locale::BrazilianPortuguese));
        assert_eq!(
            Locale::from_tag("zh-Hans-CN"),
            Some(Locale::SimplifiedChinese)
        );
        assert_eq!(Locale::from_tag("zh-Hant-TW"), None);
        assert_eq!(Locale::from_tag("zh-TW"), None);
        assert_eq!(Locale::from_tag("pl-PL"), None);
    }

    #[test]
    fn formats_values_without_expanding_placeholders_in_them() {
        assert_eq!(
            Locale::English.format(
                "version_available",
                &[("version", "{current}"), ("current", "0.2.2")]
            ),
            "TextPier {current} is available. You have 0.2.2."
        );
    }
}
