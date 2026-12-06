use std::sync::LazyLock;

use regex::Regex;

const NEARBY: usize = 36;
const SENTENCE_END: [char; 9] = ['.', '!', '?', ';', '\n', '。', '！', '？', '；'];

static KEYWORDS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(include_str!("../locales/code-keywords.txt")).ok());
static NUMBER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"[0-9]+(?:(?:[ .,\-]| *[:/] *)[0-9]+)*").ok());
static NON_CODE_PREFIX: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)(?:\p{Sc}|\+|\([0-9]{2,4}\)|
        \b(?:order|tracking|invoice|phone|tel|call|pedido|commande|bestellung|rastreamento|ordine)
        (?:\x20(?:number|id|no\.?|nº|nr\.?))?)[\p{Zs}:\x23\-]*$",
    )
    .ok()
});

pub fn find_one_time_code(body: &str) -> Option<String> {
    let keywords = KEYWORDS.as_ref()?;
    let number = NUMBER.as_ref()?;
    let non_code_prefix = NON_CODE_PREFIX.as_ref()?;
    let normalized: String = body.chars().map(normalize_digit).collect();
    let mut code = None;
    for token in number.find_iter(&normalized) {
        let (before, rest) = normalized.split_at(token.start());
        let after = &rest[token.len()..];
        let Some(candidate) = code_digits(token.as_str()) else {
            continue;
        };
        if before.ends_with(|ch: char| ch.is_ascii_alphanumeric())
            || after.starts_with(|ch: char| ch.is_ascii_alphanumeric())
            || after.trim_start().starts_with(['%', '％'])
            || non_code_prefix.is_match(before)
        {
            continue;
        }
        let before = before.rsplit(SENTENCE_END).next().unwrap_or_default();
        let after = after.split(SENTENCE_END).next().unwrap_or_default();
        let start = before
            .char_indices()
            .rev()
            .nth(NEARBY - 1)
            .map_or(0, |(index, _)| index);
        let end = after
            .char_indices()
            .nth(NEARBY)
            .map_or(after.len(), |(index, _)| index);
        if !keywords.is_match(&before[start..]) && !keywords.is_match(&after[..end]) {
            continue;
        }
        if code.as_ref().is_some_and(|previous| previous != &candidate) {
            return None;
        }
        code = Some(candidate);
    }
    code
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
mod tests {
    use super::find_one_time_code;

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
        ] {
            assert_eq!(find_one_time_code(text), None, "{text}");
        }
    }
}
