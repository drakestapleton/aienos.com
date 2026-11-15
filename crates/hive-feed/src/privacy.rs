//! After NFKC, folding every non-ASCII character that is not a decimal digit through the Unicode confusables table, stripping zero-width characters before and after that fold, stripping nonspacing marks after the fold, and setting aside a trailing run of dots, a token (a run of letters of any script, Unicode decimal digits, and `_` `-` `@` `.` `+`) is withheld when it is an email address (a local part, `@`, and a dotted domain whose labels are letters, decimal digits, or hyphens and whose last label is at least two letters) and that address is not on the operator allowlist, or six or more decimal digits with optional hyphens and an optional leading `+`, or a hyphen-segment that mixes an ASCII letter with a decimal digit or holds six or more decimal digits unless the whole token is ASCII letters with at most one hyphen and exactly one trailing decimal digit, or a word of twelve or more characters with an internal capital; a token that contains `@` but is not an email is kept, including a density suffix of decimal digits, `x`, a dot and letters such as `image@2x.png` and `jane@2x.com`, and every other token is kept, with a set-aside dot run written back after a withheld token.
//!
//! Written limits, each with a test. These are consequences of that sentence, not further rules:
//! - a plain word is kept, including a letter-only password (`letmein`, `correct horse battery staple`);
//! - letters plus one trailing digit are a version (`OAuth2`, `IPv6`, `UTF-8`) and are kept, so `hunter2` is kept too;
//! - a hyphenated name whose segments are words or a short number is kept (`gpt-6-astra`, `claude-opus-5-5`, `UTF-8`);
//! - a digit run shorter than six is kept (`94043`, `10000`, `4041`, `2024`, `1600`);
//! - a 64-character hex private key and a sha256 digest are the same shape, so the digest is withheld;
//! - an address glued to `@2x.png` is not an email and is kept;
//! - a date written `2024-11-15` is eight digits and is withheld;
//! - `noreply@` addresses are withheld unless they are on the operator's own list.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, OnceLock};
use unicode_normalization::char::canonical_combining_class;
use unicode_normalization::UnicodeNormalization;

pub const SECRET: &str = "[secret withheld]";
pub const EMAIL: &str = "[email withheld]";

static OWN_EMAILS: OnceLock<HashSet<String>> = OnceLock::new();

/// Which branch of `withhold` to turn off. Production passes `None`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mutant {
    None,
    NoNfkc,
    NoZw,
    NoConfusable,
    NoDigits,
    NoHyphenFold,
    NoInnerDigit,
    NoVersionKeep,
    NoMixed,
    NoEmail,
    EmailOwnsNothing,
    AtIsEmail,
    AsciiDigitsOnly,
    NoDigitDomain,
    NoDensityKeep,
    NoDotRun,
    NoPostFoldStrip,
    AsciiLettersOnly,
    NoLeadingPlus,
}

pub fn set_own_emails(addresses: Vec<String>) -> Result<(), &'static str> {
    let set = addresses.into_iter().map(|a| a.trim().to_ascii_lowercase()).filter(|a| !a.is_empty()).collect();
    OWN_EMAILS.set(set).map_err(|_| "own email list already initialized")
}

pub fn redact(input: &str, own: &HashSet<String>) -> String {
    apply(input, own, Mutant::None)
}

fn apply(input: &str, own: &HashSet<String>, mutant: Mutant) -> String {
    let text = normalize(input, mutant);
    let mut out = String::with_capacity(text.len());
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        if !token_char(chars[i].1) {
            out.push(chars[i].1);
            i += 1;
            continue;
        }
        let start = chars[i].0;
        i += 1;
        while i < chars.len() && token_char(chars[i].1) { i += 1; }
        let end = if i < chars.len() { chars[i].0 } else { text.len() };
        let token = &text[start..end];
        let (core, tail) = peel_dot(token, mutant);
        match withhold(core, own, mutant) {
            Some(mark) => { out.push_str(mark); out.push_str(tail); }
            None => out.push_str(token),
        }
    }
    out
}

fn token_char(c: char) -> bool {
    c.is_alphabetic() || is_decimal_digit(c) || matches!(c, '_' | '-' | '@' | '.' | '+')
}

fn peel_dot(token: &str, mutant: Mutant) -> (&str, &str) {
    if mutant == Mutant::NoDotRun {
        return match token.strip_suffix('.') {
            Some(rest) if !rest.is_empty() && !rest.ends_with('.') => (rest, "."),
            _ => (token, ""),
        };
    }
    let core = token.trim_end_matches('.');
    if core.is_empty() { (token, "") } else { (core, &token[core.len()..]) }
}

fn normalize(input: &str, mutant: Mutant) -> String {
    let nfkc: String = if mutant == Mutant::NoNfkc { input.to_owned() } else { input.nfkc().collect() };
    let stripped = strip_zero_width(&nfkc, mutant);
    if mutant == Mutant::NoConfusable { return stripped; }
    let mut folded = String::with_capacity(stripped.len());
    for c in stripped.chars() {
        // Decimal digits stay digits. The table maps some of them to letters
        // (Arabic-Indic 1 → l), which would hide a digit run.
        if c.is_ascii() || is_decimal_digit(c) { folded.push(c); }
        else if let Some(rep) = confusables().get(&c) { folded.push_str(rep); }
        else { folded.push(c); }
    }
    // The fold inserts nonspacing marks (ø → o + U+0338). Strip those, and
    // zero-width characters again, after the fold.
    if mutant == Mutant::NoPostFoldStrip { return folded; }
    folded.chars().filter(|&c| !nonspacing(c) && (mutant == Mutant::NoZw || !zero_width(c))).collect()
}

fn strip_zero_width(input: &str, mutant: Mutant) -> String {
    if mutant == Mutant::NoZw { input.to_owned() } else { input.chars().filter(|&c| !zero_width(c)).collect() }
}

/// A mark with a non-zero canonical combining class. Unicode 18 via `unicode-normalization`.
fn nonspacing(c: char) -> bool {
    canonical_combining_class(c) != 0
}

/// Unicode Security Mechanisms UTS #39 confusables, version 18.0.0 (2026-08-06).
/// sha256 6ed3ee967c9dfdf6677d563c9985182fbc50a2efb7d6059cd57b2e2ce18f5b92
fn confusables() -> &'static HashMap<char, String> {
    static TABLE: LazyLock<HashMap<char, String>> = LazyLock::new(|| {
        let mut map = HashMap::new();
        for line in include_str!("../data/confusables.txt").lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') { continue; }
            let Some((src, dst)) = parse_confusable(line) else {
                panic!("confusables line did not parse: {line}");
            };
            map.insert(src, dst);
        }
        if map.len() != 6712 {
            panic!("confusables map length is {}, expected 6712", map.len());
        }
        map
    });
    &TABLE
}

fn parse_confusable(line: &str) -> Option<(char, String)> {
    let data = line.split('#').next()?.trim();
    if data.is_empty() { return None; }
    let mut fields = data.split(';');
    let src = char::from_u32(u32::from_str_radix(fields.next()?.trim(), 16).ok()?)?;
    let mut dst = String::new();
    for piece in fields.next()?.split_whitespace() {
        dst.push(char::from_u32(u32::from_str_radix(piece, 16).ok()?)?);
    }
    if dst.is_empty() { None } else { Some((src, dst)) }
}

/// Unicode 18.0.0 decimal digits (DerivedNumericType Decimal), the same version as confusables.txt.
fn is_decimal_digit(c: char) -> bool {
    matches!(c,
        '\u{0030}'..='\u{0039}' | '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}' | '\u{07C0}'..='\u{07C9}'
        | '\u{0966}'..='\u{096F}' | '\u{09E6}'..='\u{09EF}' | '\u{0A66}'..='\u{0A6F}' | '\u{0AE6}'..='\u{0AEF}'
        | '\u{0B66}'..='\u{0B6F}' | '\u{0BE6}'..='\u{0BEF}' | '\u{0C66}'..='\u{0C6F}' | '\u{0CE6}'..='\u{0CEF}'
        | '\u{0D66}'..='\u{0D6F}' | '\u{0DE6}'..='\u{0DEF}' | '\u{0E50}'..='\u{0E59}' | '\u{0ED0}'..='\u{0ED9}'
        | '\u{0F20}'..='\u{0F29}' | '\u{1040}'..='\u{1049}' | '\u{1090}'..='\u{1099}' | '\u{17E0}'..='\u{17E9}'
        | '\u{1810}'..='\u{1819}' | '\u{1946}'..='\u{194F}' | '\u{19D0}'..='\u{19D9}' | '\u{1A80}'..='\u{1A89}'
        | '\u{1A90}'..='\u{1A99}' | '\u{1B50}'..='\u{1B59}' | '\u{1BB0}'..='\u{1BB9}' | '\u{1C40}'..='\u{1C49}'
        | '\u{1C50}'..='\u{1C59}' | '\u{A620}'..='\u{A629}' | '\u{A8D0}'..='\u{A8D9}' | '\u{A900}'..='\u{A909}'
        | '\u{A9D0}'..='\u{A9D9}' | '\u{A9F0}'..='\u{A9F9}' | '\u{AA50}'..='\u{AA59}' | '\u{ABF0}'..='\u{ABF9}'
        | '\u{FF10}'..='\u{FF19}' | '\u{104A0}'..='\u{104A9}' | '\u{10D30}'..='\u{10D39}' | '\u{10D40}'..='\u{10D49}'
        | '\u{11066}'..='\u{1106F}' | '\u{110F0}'..='\u{110F9}' | '\u{11136}'..='\u{1113F}' | '\u{111D0}'..='\u{111D9}'
        | '\u{112F0}'..='\u{112F9}' | '\u{11450}'..='\u{11459}' | '\u{114D0}'..='\u{114D9}' | '\u{11650}'..='\u{11659}'
        | '\u{116C0}'..='\u{116C9}' | '\u{116D0}'..='\u{116E3}' | '\u{11730}'..='\u{11739}' | '\u{118E0}'..='\u{118E9}'
        | '\u{11950}'..='\u{11959}' | '\u{11BF0}'..='\u{11BF9}' | '\u{11C50}'..='\u{11C59}' | '\u{11D50}'..='\u{11D59}'
        | '\u{11DA0}'..='\u{11DA9}' | '\u{11DE0}'..='\u{11DE9}' | '\u{11F50}'..='\u{11F59}' | '\u{16130}'..='\u{16139}'
        | '\u{16A60}'..='\u{16A69}' | '\u{16AC0}'..='\u{16AC9}' | '\u{16B50}'..='\u{16B59}' | '\u{16D70}'..='\u{16D79}'
        | '\u{1CCF0}'..='\u{1CCF9}' | '\u{1D7CE}'..='\u{1D7FF}' | '\u{1E140}'..='\u{1E149}' | '\u{1E2F0}'..='\u{1E2F9}'
        | '\u{1E4F0}'..='\u{1E4F9}' | '\u{1E5F1}'..='\u{1E5FA}' | '\u{1E950}'..='\u{1E959}' | '\u{1FBF0}'..='\u{1FBF9}'
    )
}

fn is_digit(c: char, mutant: Mutant) -> bool {
    if c.is_ascii_digit() { return true; }
    mutant != Mutant::AsciiDigitsOnly && is_decimal_digit(c)
}

fn zero_width(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{180B}'..='\u{180F}'
        | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{200E}' | '\u{200F}' | '\u{202A}' | '\u{202B}' | '\u{202C}'
        | '\u{202D}' | '\u{202E}' | '\u{2060}' | '\u{2061}' | '\u{2062}' | '\u{2063}' | '\u{2064}'
        | '\u{2066}' | '\u{2067}' | '\u{2068}' | '\u{2069}' | '\u{206A}' | '\u{206B}' | '\u{206C}'
        | '\u{206D}' | '\u{206E}' | '\u{206F}' | '\u{FEFF}' | '\u{3164}' | '\u{FFA0}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{E0000}'..='\u{E007F}' | '\u{E0100}'..='\u{E01EF}'
    )
}

/// The one rule. `token` is already normalized and has no trailing dot run.
fn withhold(token: &str, own: &HashSet<String>, mutant: Mutant) -> Option<&'static str> {
    if token.is_empty() { return None; }
    if email_shape(token, mutant) {
        if mutant == Mutant::NoEmail { return None; }
        let key = token.to_ascii_lowercase();
        if mutant != Mutant::EmailOwnsNothing && own.iter().any(|a| a.eq_ignore_ascii_case(&key)) { return None; }
        return Some(EMAIL);
    }
    // `image@2x.png` is an @ token that is not an address. Kept.
    if token.contains('@') {
        if mutant == Mutant::AtIsEmail { return Some(EMAIL); }
        return None;
    }
    if mutant != Mutant::NoVersionKeep && version_digit(token, mutant) { return None; }
    if mutant != Mutant::NoDigits && digit_run(token, mutant) { return Some(SECRET); }
    if mutant != Mutant::NoInnerDigit && segment_mix(token, mutant) { return Some(SECRET); }
    if mutant != Mutant::NoMixed && internal_capital(token) { return Some(SECRET); }
    None
}

fn density_suffix(token: &str) -> bool {
    let Some((local, domain)) = token.split_once('@') else { return false; };
    if local.is_empty() { return false; }
    let Some((name, ext)) = domain.split_once('.') else { return false; };
    if ext.len() < 2 || ext.contains('.') || !ext.chars().all(|c| c.is_ascii_alphabetic()) { return false; }
    let mut chars = name.chars();
    let Some(last) = chars.next_back() else { return false; };
    if last != 'x' && last != 'X' { return false; }
    let mut digits = 0;
    for c in chars {
        if !is_decimal_digit(c) { return false; }
        digits += 1;
    }
    digits >= 1
}

fn email_shape(token: &str, mutant: Mutant) -> bool {
    if density_suffix(token) && mutant != Mutant::NoDensityKeep { return false; }
    let Some((local, domain)) = token.split_once('@') else { return false; };
    if local.is_empty() || domain.is_empty() || local.contains('@') || !domain.contains('.') { return false; }
    if !local.chars().all(|c| local_char(c, mutant)) { return false; }
    let mut last = "";
    let mut count = 0;
    for label in domain.split('.') {
        if label.is_empty() || label.starts_with('-') || label.ends_with('-') { return false; }
        let digit_ok = mutant != Mutant::NoDigitDomain;
        if !label.chars().all(|c| email_letter(c, mutant) || c == '-' || (digit_ok && is_decimal_digit(c))) { return false; }
        last = label;
        count += 1;
    }
    count >= 2 && last.chars().count() >= 2 && last.chars().all(|c| email_letter(c, mutant))
}

fn email_letter(c: char, mutant: Mutant) -> bool {
    if mutant == Mutant::AsciiLettersOnly { c.is_ascii_alphabetic() } else { c.is_alphabetic() }
}

fn local_char(c: char, mutant: Mutant) -> bool {
    if mutant == Mutant::AsciiLettersOnly && c.is_alphabetic() && !c.is_ascii_alphabetic() { return false; }
    c.is_alphanumeric() || matches!(c, '+' | '.' | '_' | '-')
}

fn version_digit(token: &str, mutant: Mutant) -> bool {
    let mut chars: Vec<char> = token.chars().collect();
    let Some(last) = chars.pop() else { return false; };
    if chars.is_empty() || !is_digit(last, mutant) { return false; }
    if chars.iter().any(|c| is_digit(*c, mutant)) { return false; }
    let hyphens = chars.iter().filter(|c| **c == '-').count();
    hyphens <= 1 && chars.iter().all(|c| c.is_ascii_alphabetic() || *c == '-')
}

fn digit_run(token: &str, mutant: Mutant) -> bool {
    if mutant == Mutant::NoDigits { return false; }
    let token = if mutant == Mutant::NoLeadingPlus { token } else { token.strip_prefix('+').unwrap_or(token) };
    if token.is_empty() { return false; }
    let digit_or_hyphen = |c: char| is_digit(c, mutant) || c == '-';
    if token.chars().all(digit_or_hyphen) {
        if token.contains('-') && mutant == Mutant::NoHyphenFold { return false; }
        return token.chars().filter(|c| is_digit(*c, mutant)).count() >= 6;
    }
    if mutant == Mutant::NoHyphenFold { return false; }
    token.split('-').any(|seg| {
        let n = seg.chars().filter(|c| is_digit(*c, mutant)).count();
        n >= 6 && seg.chars().all(|c| is_digit(c, mutant))
    })
}

fn segment_mix(token: &str, mutant: Mutant) -> bool {
    token.split('-').any(|seg| {
        let digits = seg.chars().filter(|c| is_digit(*c, mutant)).count();
        let letters = seg.chars().filter(|c| c.is_ascii_alphabetic()).count();
        letters > 0 && digits > 0
    })
}

fn internal_capital(token: &str) -> bool {
    if token.chars().count() < 12 { return false; }
    let mut saw_lower = false;
    for c in token.chars() {
        if c.is_ascii_lowercase() { saw_lower = true; }
        else if c.is_ascii_uppercase() && saw_lower { return true; }
    }
    false
}

/// The publishable form of `input`, cut to `limit` characters, or None when nothing is left.
pub fn public_text(input: &str, limit: usize) -> Option<String> {
    static EMPTY: LazyLock<HashSet<String>> = LazyLock::new(HashSet::new);
    let own = OWN_EMAILS.get().unwrap_or(&EMPTY);
    let clean: String = input.chars().filter(|&c| !c.is_control() || matches!(c, '\n' | '\r' | '\t')).collect();
    let text = redact(&clean, own);
    let text = text.trim();
    if text.is_empty() { None } else { Some(cut(text, limit)) }
}

/// `text` cut to `limit` characters, never inside a marker.
pub fn cut(text: &str, limit: usize) -> String {
    let Some((mut byte, _)) = text.char_indices().nth(limit) else { return text.to_owned(); };
    for marker in [SECRET, EMAIL] {
        if let Some((i, _)) = text.match_indices(marker).find(|&(i, _)| i < byte && byte < i + marker.len()) { byte = i; }
    }
    text[..byte].trim_end().to_owned()
}

pub fn label(input: &str, fallback: &str) -> String { public_text(input, 180).unwrap_or_else(|| fallback.to_owned()) }

#[cfg(test)]
mod tests {
    use super::*;

    fn own() -> HashSet<String> { ["owner@example.org".to_owned()].into_iter().collect() }
    fn clean(s: &str) -> String { redact(s, &own()) }
    fn gone(input: &str, secret: &str) {
        let out = clean(input);
        assert!(!out.contains(secret), "{input} -> {out}");
        assert!(out.contains(SECRET) || out.contains(EMAIL), "{input} -> {out}");
    }

    #[test]
    fn shape_withholds_the_review_cases() {
        let hex = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";
        let pairs = vec![
            ("the password is p4ssw0rd".to_owned(), format!("the password is {SECRET}")),
            ("password=s3cr3t".to_owned(), format!("password={SECRET}")),
            ("the token is t0k3n".to_owned(), format!("the token is {SECRET}")),
            ("pass: 123456".to_owned(), format!("pass: {SECRET}")),
            ("token: 123-456".to_owned(), format!("token: {SECRET}")),
            ("the password is 415-555-0199".to_owned(), format!("the password is {SECRET}")),
            ("the k\u{0435}y is Hunter2xyz".to_owned(), format!("the key is {SECRET}")),
            ("\u{FF50}\u{FF41}\u{FF53}\u{FF53}\u{FF57}\u{FF4F}\u{FF52}\u{FF44}: Hunter2xyz".to_owned(), format!("password: {SECRET}")),
            ("passwo\u{0300}rd: Hunter2xyz".to_owned(), format!("passw\u{00F2}rd: {SECRET}")),
            ("the password is Hunter\u{FF12}xyz".to_owned(), format!("the password is {SECRET}")),
            ("I reset the password. Hunter2xyz is the new one.".to_owned(), format!("I reset the password. {SECRET} is the new one.")),
            ("The password is below.\n\nHunter2xyz".to_owned(), format!("The password is below.\n\n{SECRET}")),
            (format!("The private key is ready. {hex}"), format!("The private key is ready. {SECRET}")),
            ("sk-proj-abcDEF\n1234567890abcdEF".to_owned(), format!("{SECRET}\n{SECRET}")),
            ("sk-proj-abcDEF 1234567890abcdEF".to_owned(), format!("{SECRET} {SECRET}")),
            ("use SK-PROJ-ABCDEF1234567890ABCDEF1234567890 now".to_owned(), format!("use {SECRET} now")),
            ("use akiaiosfodnn7example in the client".to_owned(), format!("use {SECRET} in the client")),
            ("use xai-abcdefghijklmnopqrstuvwxyz0123456789 now".to_owned(), format!("use {SECRET} now")),
            ("eyJhbGciOiJIUzI1NiJ9.\neyJzdWIiOiIxMjM0In0.\nSflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV".to_owned(), format!("{SECRET}.\n{SECRET}.\n{SECRET}")),
            ("https://example.com/cb?sig=hunter2xyz&x=1".to_owned(), format!("https://example.com/cb?sig={SECRET}&x=1")),
            ("https://example.com/cb?sig=Zx9Qw3Er7Ty1Ui5O".to_owned(), format!("https://example.com/cb?sig={SECRET}")),
            ("dXNlcjpwYXNz".to_owned(), SECRET.to_owned()),
            ("planted sk-ant-api03-FAKEplantedKEY0123456789 in the reply".to_owned(), format!("planted {SECRET} in the reply")),
        ];
        for (input, expect) in pairs {
            assert_eq!(clean(&input), expect, "{input}");
        }
    }

    #[test]
    fn shape_keeps_ordinary_prose() {
        for keep in [
            "The zip code is 94043.",
            "The error code is 4041.",
            "The key insight from 2024 still holds.",
            "Seed 10000 rows and continue.",
            "Auth: the client is JavaScript.",
            "Auth: login flow now uses sessions",
            "The code uses UTF-8, IPv6 and OAuth2, and the cache key changed in 2024.",
            "The key is \"version 2 of the plan\".",
            "I fixed the auth bug in \"module 2\" today.",
            "image@2x.png",
            "Use file icon@2x.png in the build.",
            "The site code is at 1600 Amphitheatre Parkway, Mountain View, CA 94043.",
            "primary key: id",
            "the password is letmein",
            "the password is correct horse battery staple",
            "the password is hunter2",
            "gpt-6-astra",
            "claude-opus-5-5",
        ] {
            assert_eq!(clean(keep), keep, "{keep}");
        }
    }

    #[test]
    fn a_sha256_digest_is_the_same_shape_as_a_hex_key_and_is_withheld() {
        // Conflict, called out in the module comment: the suite used to require this
        // digest to stay, and a bare 64-hex private key must be withheld. Same shape.
        let line = "commit 657e670086659a07d6e5ce28a407831174be5c02 sha256 9dbb932f967946df731375159545401d011c6c051fbed4c8d1b83c6bb4fbd0dd";
        let out = clean(line);
        assert!(!out.contains("9dbb932f967946df731375159545401d011c6c051fbed4c8d1b83c6bb4fbd0dd"), "{out}");
        assert!(!out.contains("657e670086659a07d6e5ce28a407831174be5c02"), "{out}");
        assert!(out.starts_with("commit "), "{out}");
    }

    #[test]
    fn other_peoples_emails_are_withheld_and_the_operators_are_kept() {
        assert_eq!(clean("I wrote to someone@example.net and copied Owner@Example.org."), format!("I wrote to {EMAIL} and copied Owner@Example.org."));
        assert_eq!(redact("mail owner@example.org", &HashSet::new()), format!("mail {EMAIL}"));
        assert_eq!(clean("image@2x.png"), "image@2x.png");
    }

    #[test]
    fn a_date_and_a_split_digit_run_show_the_limits() {
        assert_eq!(clean("shipped on 2024-11-15"), format!("shipped on {SECRET}"));
        assert_eq!(clean("123\u{200B}456"), SECRET);
        gone("\u{0455}3\u{0441}\u{0445}3\u{0430}", "\u{0455}");
    }

    #[test]
    fn mutants_each_fail_one_case() {
        let own = own();
        let hex = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";
        let cases = [
            (Mutant::NoDigits, "pass: 123456", format!("pass: {SECRET}"), "pass: 123456".to_owned()),
            (Mutant::NoHyphenFold, "token: 123-456", format!("token: {SECRET}"), "token: 123-456".to_owned()),
            (Mutant::NoInnerDigit, "the password is p4ssw0rd", format!("the password is {SECRET}"), "the password is p4ssw0rd".to_owned()),
            (Mutant::NoVersionKeep, "Auth uses OAuth2.", "Auth uses OAuth2.".to_owned(), format!("Auth uses {SECRET}.")),
            (Mutant::NoMixed, "dXNlcjpwYXNz", SECRET.to_owned(), "dXNlcjpwYXNz".to_owned()),
            (Mutant::NoEmail, "mail someone@example.net", format!("mail {EMAIL}"), "mail someone@example.net".to_owned()),
            (Mutant::EmailOwnsNothing, "Owner@Example.org", "Owner@Example.org".to_owned(), EMAIL.to_owned()),
            (Mutant::AtIsEmail, "image@2x.png", "image@2x.png".to_owned(), EMAIL.to_owned()),
            (Mutant::NoNfkc, "Hunter\u{00B2}xyz", SECRET.to_owned(), "Hunter\u{14BE}xyz".to_owned()),
            (Mutant::NoZw, "123\u{200B}456", SECRET.to_owned(), "123\u{200B}456".to_owned()),
            (Mutant::NoConfusable, "passw\u{0417}rd", SECRET.to_owned(), "passw\u{0417}rd".to_owned()),
            (Mutant::AsciiDigitsOnly, "\u{0661}\u{0662}\u{0663}\u{0664}\u{0665}\u{0666}", SECRET.to_owned(), "\u{0661}\u{0662}\u{0663}\u{0664}\u{0665}\u{0666}".to_owned()),
            (Mutant::NoDigitDomain, "jane@o2.co.uk", EMAIL.to_owned(), "jane@o2.co.uk".to_owned()),
            (Mutant::NoDensityKeep, "image@2x.png", "image@2x.png".to_owned(), EMAIL.to_owned()),
            (Mutant::NoDotRun, "jane@o2.co.uk...", format!("{EMAIL}..."), "jane@o2.co.uk...".to_owned()),
            (Mutant::NoPostFoldStrip, "user@ex\u{00F8}mple.com", EMAIL.to_owned(), "user@exo\u{0338}mple.com".to_owned()),
            (Mutant::AsciiLettersOnly, "jos\u{00E9}@example.com", EMAIL.to_owned(), "jos\u{00E9}@example.com".to_owned()),
            (Mutant::NoLeadingPlus, "+14155550199", SECRET.to_owned(), "+14155550199".to_owned()),
        ];
        for (mutant, input, real, broken) in cases {
            assert_eq!(apply(input, &own, Mutant::None), real, "rule {input}");
            assert_eq!(apply(input, &own, mutant), broken, "mutant {input}");
            assert_ne!(real, broken, "mutant did not change {input}");
        }
        // The same inner-digit branch is what withholds a bare hex key.
        assert_eq!(apply(hex, &own, Mutant::None), SECRET);
        assert_eq!(apply(hex, &own, Mutant::NoInnerDigit), hex);
        let leet = "s\u{0663}cr\u{0663}t";
        assert_eq!(apply(leet, &own, Mutant::None), SECRET);
        assert_eq!(apply(leet, &own, Mutant::AsciiDigitsOnly), leet);
        let spoof = "someone@ex\u{0417}mple.com";
        assert_eq!(apply(spoof, &own, Mutant::None), EMAIL);
        assert_eq!(apply(spoof, &own, Mutant::NoConfusable), EMAIL);
        assert_eq!(apply("123\u{E0100}456", &own, Mutant::NoZw), "123\u{E0100}456");
    }

    #[test]
    fn digit_domains_are_emails_and_density_suffixes_are_not() {
        for addr in [
            "jane@o2.co.uk",
            "alerts@s3.amazonaws.com",
            "bot@ec2-1-2-3-4.compute.amazonaws.com",
            "user@mail2.example.com",
            "noreply@s3.amazonaws.com",
            "noreply@o2.co.uk",
        ] {
            assert_eq!(clean(addr), EMAIL, "{addr}");
        }
        assert_eq!(clean("icon@2x.png"), "icon@2x.png");
        assert_eq!(clean("image@2x.png"), "image@2x.png");
        assert_eq!(clean("jane@2x.com"), "jane@2x.com");
        assert_eq!(clean("Owner@Example.org"), "Owner@Example.org");
    }

    #[test]
    fn a_trailing_dot_run_does_not_hide_an_address() {
        assert_eq!(clean("jane@o2.co.uk..."), format!("{EMAIL}..."));
        assert_eq!(clean("See jane@o2.co.uk... thanks"), format!("See {EMAIL}... thanks"));
        assert_eq!(clean("someone@example.net\u{2026}"), format!("{EMAIL}..."));
        assert_eq!(clean("The zip code is 94043."), "The zip code is 94043.");
    }

    #[test]
    fn zero_width_and_fold_marks_do_not_split_a_secret() {
        assert_eq!(clean("123\u{E0100}456"), SECRET);
        assert_eq!(clean("123\u{180B}456"), SECRET);
        assert_eq!(clean("someone@exam\u{E0100}ple.com"), EMAIL);
        assert_eq!(clean("user@ex\u{00F8}mple.com"), EMAIL);
        assert_eq!(clean("info@k\u{00F8}benhavn.dk"), EMAIL);
        assert_eq!(clean("123\u{00F8}456"), SECRET);
    }

    #[test]
    fn any_letter_is_part_of_an_email_and_a_leading_plus_is_a_digit() {
        assert_eq!(clean("jos\u{00E9}@example.com"), EMAIL);
        assert_eq!(clean("user@ex\u{00E1}mple.com"), EMAIL);
        assert_eq!(clean("+14155550199"), SECRET);
        assert_eq!(clean("+1-415-555-0199"), SECRET);
    }

    #[test]
    fn confusables_map_holds_6712_entries() {
        assert_eq!(confusables().len(), 6712);
    }

    #[test]
    fn unicode_digits_and_confusable_letters_are_withheld() {
        assert_eq!(clean("\u{0661}\u{0662}\u{0663}\u{0664}\u{0665}\u{0666}"), SECRET);
        assert_eq!(clean("s\u{0663}cr\u{0663}t"), SECRET);
        assert_eq!(clean("passw\u{0417}rd"), SECRET);
        assert_eq!(clean("someone@ex\u{0417}mple.com"), EMAIL);
    }

    #[test]
    fn cut_does_not_split_a_marker() {
        assert_eq!(cut(&format!("ab {SECRET} cd"), 6), "ab");
        assert_eq!(public_text("  hello  ", 180).as_deref(), Some("hello"));
        assert_eq!(public_text("   ", 180), None);
    }
}
