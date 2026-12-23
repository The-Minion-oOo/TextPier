use std::{ops::Range, sync::LazyLock};

use regex::Regex;

const KEYWORD_BEFORE: usize = 120;
const KEYWORD_AFTER: usize = 60;
const SENTENCE_END: [char; 9] = ['.', '!', '?', ';', '\n', '。', '！', '？', '；'];

static KEYWORDS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(include_str!("../locales/code-keywords.txt")).ok());
static NUMBER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"[0-9]+(?:(?:[ .,\-]| *[:/] *)[0-9]+)*").ok());
// A date or time can follow a code after a single space.
static BEFORE_DATE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?x)^(?P<code>.+?)
        (?:\x20(?:
            [0-9]{1,4}[./\-][0-9]{1,2}[./\-][0-9]{1,4}
            |[0-9]{1,2}/[0-9]{1,4}
            |[0-9]{1,2}\x20*:\x20*[0-9]{2}(?:\x20*:\x20*[0-9]{2})?
        ))+$",
    )
    .ok()
});
// A reminder can point to a verification field without providing its code.
static REMINDER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)^verification\s+reminder\b").ok());
static NON_CODE_PREFIX: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)(?:\p{Sc}|\+|\([0-9]{2,4}\)|
        \b(?:order|tracking|invoice|reference|ref\.?|phone|tel|call|pedido|commande|bestellung|rastreamento|ordine)
        (?:\x20(?:number|id|no\.?|nº|nr\.?))?)[\p{Zs}:\x23\-]*$",
    )
    .ok()
});

#[derive(Debug, Default)]
pub struct Codes(Vec<String>);

#[cfg(any(windows, test))]
impl Codes {
    // Two different codes leave the choice to the reader.
    pub fn copyable(&self) -> Option<&str> {
        match self.0.as_slice() {
            [code] => Some(code),
            _ => None,
        }
    }

    pub fn mask(&self, body: &str) -> String {
        let Some(number) = NUMBER.as_ref().filter(|_| !self.0.is_empty()) else {
            return body.to_owned();
        };
        let normalized: String = body.chars().map(normalize_digit).collect();
        let hidden: Vec<Range<usize>> = number
            .find_iter(&normalized)
            .flat_map(|token| {
                codes_in(token.as_str())
                    .into_iter()
                    .filter(|(_, code)| self.0.contains(code))
                    .map(move |(range, _)| token.start() + range.start..token.start() + range.end)
            })
            .collect();
        // Normalizing preserves character order but can change UTF-8 byte offsets.
        body.chars()
            .zip(normalized.char_indices())
            .map(|(original, (offset, digit))| {
                if digit.is_ascii_digit() && hidden.iter().any(|range| range.contains(&offset)) {
                    '•'
                } else {
                    original
                }
            })
            .collect()
    }
}

pub fn find_codes(body: &str) -> Codes {
    let mut codes = Codes::default();
    let (Some(keywords), Some(reminder), Some(number), Some(non_code_prefix)) = (
        KEYWORDS.as_ref(),
        REMINDER.as_ref(),
        NUMBER.as_ref(),
        NON_CODE_PREFIX.as_ref(),
    ) else {
        return codes;
    };
    let normalized: String = body.chars().map(normalize_digit).collect();
    for token in number.find_iter(&normalized) {
        let (before, rest) = normalized.split_at(token.start());
        let after = &rest[token.len()..];
        let candidates = codes_in(token.as_str());
        if candidates.is_empty() {
            continue;
        }
        // Text can touch a date or time that follows the code, as in 10:30am.
        let ends_with_code = candidates
            .last()
            .is_some_and(|(range, _)| range.end == token.len());
        if before.ends_with(|ch: char| ch.is_ascii_alphanumeric())
            || (ends_with_code && after.starts_with(|ch: char| ch.is_ascii_alphanumeric()))
            || after.trim_start().starts_with(['%', '％'])
            || non_code_prefix.is_match(before)
        {
            continue;
        }
        let before = before.rsplit(SENTENCE_END).next().unwrap_or_default();
        let after = after.split(SENTENCE_END).next().unwrap_or_default();
        let keyword_before = keywords.find_iter(before).any(|keyword| {
            within_limit(&before[keyword.end()..], KEYWORD_BEFORE)
                && !reminder.is_match(&before[keyword.start()..])
        });
        let keyword_after = keywords.find_iter(after).any(|keyword| {
            within_limit(&after[..keyword.start()], KEYWORD_AFTER)
                && !reminder.is_match(&after[keyword.start()..])
        });
        if !keyword_before && !keyword_after {
            continue;
        }
        for (_, code) in candidates {
            if !codes.0.contains(&code) {
                codes.0.push(code);
            }
        }
    }
    // Two years are more likely a period than a choice of codes.
    if codes.0.len() > 1 && codes.0.iter().all(|code| is_year(code)) {
        codes.0.clear();
    }
    codes
}

// Return each likely code in a number with its position.
fn codes_in(token: &str) -> Vec<(Range<usize>, String)> {
    if ends_with_month_or_day_and_year(token) {
        return Vec::new();
    }
    if let Some(code) = code_digits(token) {
        return vec![(0..token.len(), code)];
    }
    let before_date = BEFORE_DATE
        .as_ref()
        .and_then(|pattern| pattern.captures(token))
        .and_then(|parts| parts.name("code"))
        .map(|code| code.as_str());
    if let Some(number) = before_date
        && let Some(code) = code_digits(number)
    {
        // A year can also come before a time.
        return if is_year(&code) || ends_with_month_or_day_and_year(number) {
            Vec::new()
        } else {
            vec![(0..number.len(), code)]
        };
    }
    let mut start = 0;
    let mut codes = Vec::new();
    for part in before_date.unwrap_or(token).split(' ') {
        // Phone and card numbers use shorter groups.
        if !(6..=8).contains(&part.len()) || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return Vec::new();
        }
        codes.push((start..start + part.len(), part.to_owned()));
        start += part.len() + 1;
    }
    codes
}

fn ends_with_month_or_day_and_year(number: &str) -> bool {
    number
        .rsplit_once([' ', '-'])
        .is_some_and(|(start, year)| start.len() <= 2 && is_year(year))
}

fn is_year(digits: &str) -> bool {
    digits.len() == 4 && (digits.starts_with("19") || digits.starts_with("20"))
}

fn within_limit(gap: &str, limit: usize) -> bool {
    gap.chars().nth(limit).is_none()
}

fn normalize_digit(ch: char) -> char {
    match ch {
        '０'..='９' => char::from(b'0' + (ch as u32 - '０' as u32) as u8),
        '०'..='९' => char::from(b'0' + (ch as u32 - '०' as u32) as u8),
        '：' => ':',
        '／' => '/',
        '，' => ',',
        '．' => '.',
        '－' => '-',
        '＋' => '+',
        '\u{a0}' | '\u{202f}' => ' ',
        _ => ch,
    }
}

fn code_digits(token: &str) -> Option<String> {
    if let Some((left, right)) = token.split_once([' ', '-']) {
        if left.len() < 2 || right.len() < 2 || !right.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        if token.contains('-')
            && (matches!((left.len(), right.len()), (3, 4)) || looks_like_date(left, right))
        {
            return None;
        }
    }
    if token
        .bytes()
        .any(|byte| !byte.is_ascii_digit() && !matches!(byte, b' ' | b'-'))
    {
        return None;
    }
    let digits: String = token.chars().filter(char::is_ascii_digit).collect();
    (4..=8).contains(&digits.len()).then_some(digits)
}

fn looks_like_date(left: &str, right: &str) -> bool {
    let (Ok(left_number), Ok(right_number)) = (left.parse::<u16>(), right.parse::<u16>()) else {
        return false;
    };
    match (left.len(), right.len()) {
        (4, 2) => (1900..=2099).contains(&left_number) && (1..=12).contains(&right_number),
        (2, 2) => {
            ((1..=12).contains(&left_number) && (1..=31).contains(&right_number))
                || ((1..=31).contains(&left_number) && (1..=12).contains(&right_number))
        }
        _ => false,
    }
}

#[cfg(test)]
pub(crate) const LONG_EXAMPLE: &str =
    "Your one-time passcode to verify your Example Air mobile number is: 482915 Example Air";

#[cfg(test)]
mod tests {
    use super::{LONG_EXAMPLE, find_codes};

    fn find_one_time_code(body: &str) -> Option<String> {
        find_codes(body).copyable().map(str::to_owned)
    }

    #[test]
    fn finds_a_code_before_a_date_or_time() {
        for (text, masked) in [
            (
                "Your OTP is 482915 10/12/2026",
                "Your OTP is •••••• 10/12/2026",
            ),
            (
                "Your OTP is 482915 2026-12-10 14:30",
                "Your OTP is •••••• 2026-12-10 14:30",
            ),
            ("Your code: 482-915 14:30:05", "Your code: •••-••• 14:30:05"),
            (
                "Your code: 482 915 10.12.2026",
                "Your code: ••• ••• 10.12.2026",
            ),
            ("Your OTP is 482915 10:30am", "Your OTP is •••••• 10:30am"),
            (
                "Your OTP is 482915 2026-12-10T14:30",
                "Your OTP is •••••• 2026-12-10T14:30",
            ),
        ] {
            let codes = find_codes(text);
            assert_eq!(codes.copyable(), Some("482915"), "{text}");
            assert_eq!(codes.mask(text), masked);
        }
        let expiry = "Your code 482915 expires Dec 5, 2026 14:30";
        assert_eq!(find_codes(expiry).copyable(), Some("482915"));
    }

    #[test]
    fn phone_numbers_and_dates_leave_the_copy_button() {
        for rest in [
            ", if this was not you call us on 01632 960123",
            ", for help message 98765 43210",
            ", questions 1300 123456",
            " is valid till Dec 05 2026 14:30",
            " is valid till Dec 05 2026",
        ] {
            let text = format!("Your verification code 482915{rest}");
            let codes = find_codes(&text);
            assert_eq!(codes.copyable(), Some("482915"), "{text}");
            assert_eq!(codes.mask(&text), text.replace("482915", "••••••"));
        }
        let years = "Please verify the 2024 and 2025 totals";
        assert_eq!(find_codes(years).mask(years), years);
    }

    #[test]
    fn masks_every_likely_code_when_none_can_be_copied() {
        for (text, masked) in [
            ("Use code 123456 or 654321", "Use code •••••• or ••••••"),
            ("Use code 123456 654321", "Use code •••••• ••••••"),
            (
                "Use code 123456. A second code is 654321.",
                "Use code ••••••. A second code is ••••••.",
            ),
        ] {
            let codes = find_codes(text);
            assert_eq!(codes.copyable(), None);
            assert_eq!(codes.mask(text), masked);
        }
        for text in ["Call 911", "Order 123456 is ready", "Code on 2026-12-05"] {
            assert_eq!(find_codes(text).mask(text), text);
        }
    }

    #[test]
    fn masks_each_copy_of_the_code_and_preserves_surrounding_text() {
        let body = "認証コード：４８２－９１５。\nCode: ४८२९१५. Ref: 819274.";
        assert_eq!(
            find_codes(body).mask(body),
            "認証コード：•••－•••。\nCode: ••••••. Ref: 819274."
        );
    }

    #[test]
    fn recognizes_notification_codes_in_all_nine_languages() {
        for (text, expected) in [
            ("Your bank security code is 248613.", "248613"),
            ("G-514270 is your Google verification code.", "514270"),
            ("Microsoft: use 9051234 as your sign-in code.", "9051234"),
            ("Your Apple ID Code is: 1357. Don't share it.", "1357"),
            ("Delivery PIN: 4206.", "4206"),
            ("Tu código de verificación es 281620.", "281620"),
            ("Votre code de vérification : 284016.", "284016"),
            ("Dein Bestätigungscode lautet 825914.", "825914"),
            ("Seu código de acesso é 230881.", "230881"),
            ("Codice di verifica: 153804.", "153804"),
            ("確認コードは１２３４５６です。", "123456"),
            ("验证码为258014，请勿分享。", "258014"),
            ("आपका सत्यापन कोड १२३४५६ है।", "123456"),
            ("OTP: 123 456", "123456"),
            ("One-time code: 123-456", "123456"),
            ("Enter code 841263. Your code is 841263.", "841263"),
        ] {
            assert_eq!(
                find_one_time_code(text).as_deref(),
                Some(expected),
                "{text}"
            );
        }
    }

    #[test]
    fn recognizes_codes_with_more_space_around_the_keyword() {
        for text in [
            LONG_EXAMPLE,
            "482915 is the number to use as your passcode for Example Air.",
            "Your verification reminder includes a passcode for your Example Air account: 482915",
            "Call (202) 555-0147 or +1 202 555-0148 if you did not request your passcode: 482915",
        ] {
            assert_eq!(find_one_time_code(text).as_deref(), Some("482915"));
        }

        for gap in [40, 80, 120] {
            let filler = "é".repeat(gap - 2);
            let text = format!("Your passcode {filler} 482915 Example Air");
            assert_eq!(find_one_time_code(&text).as_deref(), Some("482915"));
        }
        let filler = "é".repeat(58);
        let text = format!("482915 {filler} passcode for Example Air");
        assert_eq!(find_one_time_code(&text).as_deref(), Some("482915"));
    }

    #[test]
    fn rejects_keywords_outside_the_matching_sentence_or_distance() {
        let before = "a".repeat(119);
        let after = "a".repeat(59);
        for text in [
            format!("Your passcode {before} 482915"),
            format!("482915 {after} passcode"),
            "Your passcode is in your account. Example Air 482915".into(),
            "Example Air 482915。Use your passcode to sign in.".into(),
        ] {
            assert_eq!(find_one_time_code(&text), None);
        }
    }

    #[test]
    fn rejects_ambiguous_codes_and_unrelated_numbers() {
        for text in [
            "Call 911",
            "Order 123456 is ready",
            "Zip code AB123456",
            "Use code 123456 or 654321",
            "Use code 123456. A second code is 654321.",
            "Use code 123456 654321",
            "Verification code: 123456789",
            "Verification code: 12/2026",
            "Code on 2026-12-05",
            "Verification code: 2026-12",
            "Verification code: 12-05",
            "The code expires at 12:3456",
            "Verification code: 123456 / 89",
            "Code: $ 123456",
            "Code: 123.456",
            "Code: 123,456",
            "Code: 123456 %",
            "Code: +12345678",
            "Code: (555) 1234567",
            "Code: 555-1234",
            "Confirm the code on order number 123456",
            "For verification, use tracking ID: 123456",
            "The code is in the app. Call 5551234",
            "A verification reminder says to search for the field on the page: 123456",
            "Your passcode is on the account page if you need to confirm changes to order number 123456",
            "For verification during delivery, please check tracking ID: 123456 before 12:30",
            "For verification of the bank transfer, check the amount $1250.00 and reference number 123456",
            "Your security code is in your account; Example Air has reference 482915",
            "Your passcode is in your account or you can call (202) 555-0147 or +1 202 555-0148",
        ] {
            assert_eq!(find_one_time_code(text), None, "{text}");
        }
    }
}
