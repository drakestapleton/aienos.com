//! After NFKC, confusable folding and stripping zero-width characters, each token is withheld when its own shape is an email address, six or more digits with optional hyphens, a hyphen-segment that mixes a letter with a digit or holds six or more digits (unless the whole token is letters plus one trailing version digit), or a word of twelve or more characters with an internal capital, and it is kept when it is not one of those shapes.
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

use std::collections::HashSet;
use std::sync::{LazyLock, OnceLock};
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
        let (core, tail) = peel_dot(token);
        match withhold(core, own, mutant) {
            Some(mark) => { out.push_str(mark); out.push_str(tail); }
            None => out.push_str(token),
        }
    }
    out
}

fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '@' | '.' | '+')
}

fn peel_dot(token: &str) -> (&str, &str) {
    match token.strip_suffix('.') {
        Some(rest) if !rest.is_empty() && !rest.ends_with('.') => (rest, "."),
        _ => (token, ""),
    }
}

fn normalize(input: &str, mutant: Mutant) -> String {
    let nfkc: String = if mutant == Mutant::NoNfkc { input.to_owned() } else { input.nfkc().collect() };
    let stripped: String = nfkc.chars().filter(|&c| mutant == Mutant::NoZw || !zero_width(c)).collect();
    if mutant == Mutant::NoConfusable { stripped } else { stripped.chars().map(fold_confusable).collect() }
}

fn zero_width(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{180E}' | '\u{200B}'
        | '\u{200C}' | '\u{200D}' | '\u{200E}' | '\u{200F}' | '\u{202A}' | '\u{202B}' | '\u{202C}'
        | '\u{202D}' | '\u{202E}' | '\u{2060}' | '\u{2061}' | '\u{2062}' | '\u{2063}' | '\u{2064}'
        | '\u{2066}' | '\u{2067}' | '\u{2068}' | '\u{2069}' | '\u{206A}' | '\u{206B}' | '\u{206C}'
        | '\u{206D}' | '\u{206E}' | '\u{206F}' | '\u{FEFF}' | '\u{3164}' | '\u{FFA0}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{E0000}'..='\u{E007F}'
    )
}

fn fold_confusable(c: char) -> char {
    match c {
        '\u{0430}' => 'a', '\u{0410}' => 'A',
        '\u{0435}' => 'e', '\u{0415}' => 'E',
        '\u{043E}' => 'o', '\u{041E}' => 'O',
        '\u{0440}' => 'p', '\u{0420}' => 'P',
        '\u{0441}' => 'c', '\u{0421}' => 'C',
        '\u{0445}' => 'x', '\u{0425}' => 'X',
        '\u{0455}' => 's', '\u{0405}' => 'S',
        '\u{0456}' => 'i', '\u{0406}' => 'I',
        '\u{04BB}' => 'h', '\u{04BA}' => 'H',
        '\u{0458}' => 'j',
        '\u{0443}' => 'y', '\u{0423}' => 'Y',
        '\u{043A}' => 'k', '\u{041A}' => 'K',
        '\u{043C}' => 'm', '\u{041C}' => 'M',
        '\u{0391}' => 'A', '\u{03B1}' => 'a',
        '\u{0392}' => 'B', '\u{03B2}' => 'b',
        '\u{0395}' => 'E', '\u{03B5}' => 'e',
        '\u{0397}' => 'H', '\u{03B7}' => 'h',
        '\u{0399}' => 'I', '\u{03B9}' => 'i',
        '\u{039A}' => 'K', '\u{03BA}' => 'k',
        '\u{039C}' => 'M', '\u{03BC}' => 'm',
        '\u{039D}' => 'N', '\u{03BD}' => 'v',
        '\u{039F}' => 'O', '\u{03BF}' => 'o',
        '\u{03A1}' => 'P', '\u{03C1}' => 'p',
        '\u{03A4}' => 'T', '\u{03C4}' => 't',
        '\u{03A5}' => 'Y', '\u{03C5}' => 'u',
        '\u{03A7}' => 'X', '\u{03C7}' => 'x',
        '\u{0396}' => 'Z',
        other => other,
    }
}

/// The one rule. `token` is already normalized and has no trailing sentence dot.
fn withhold(token: &str, own: &HashSet<String>, mutant: Mutant) -> Option<&'static str> {
    if token.is_empty() { return None; }
    if email_shape(token) {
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
    if mutant != Mutant::NoVersionKeep && version_digit(token) { return None; }
    if mutant != Mutant::NoDigits && digit_run(token, mutant) { return Some(SECRET); }
    if mutant != Mutant::NoInnerDigit && segment_mix(token) { return Some(SECRET); }
    if mutant != Mutant::NoMixed && internal_capital(token) { return Some(SECRET); }
    None
}

fn email_shape(token: &str) -> bool {
    let Some((local, domain)) = token.split_once('@') else { return false; };
    if local.is_empty() || domain.is_empty() || local.contains('@') || !domain.contains('.') { return false; }
    if !local.chars().all(|c| c.is_alphanumeric() || matches!(c, '+' | '.' | '_' | '-')) { return false; }
    let mut last = "";
    let mut count = 0;
    for label in domain.split('.') {
        if label.is_empty() || label.starts_with('-') || label.ends_with('-') { return false; }
        if !label.chars().all(|c| c.is_ascii_alphabetic() || c == '-') { return false; }
        last = label;
        count += 1;
    }
    count >= 2 && last.len() >= 2
}

fn version_digit(token: &str) -> bool {
    let bytes = token.as_bytes();
    if bytes.len() < 2 || !bytes[bytes.len() - 1].is_ascii_digit() { return false; }
    if token.chars().filter(|c| c.is_ascii_digit()).count() != 1 { return false; }
    let body = &bytes[..bytes.len() - 1];
    let hyphens = body.iter().filter(|c| **c == b'-').count();
    hyphens <= 1 && body.iter().all(|c| c.is_ascii_alphabetic() || *c == b'-')
}

fn digit_run(token: &str, mutant: Mutant) -> bool {
    if mutant == Mutant::NoDigits { return false; }
    let digits_and_hyphens = token.chars().all(|c| c.is_ascii_digit() || c == '-');
    if digits_and_hyphens {
        if token.contains('-') && mutant == Mutant::NoHyphenFold { return false; }
        return token.chars().filter(|c| c.is_ascii_digit()).count() >= 6;
    }
    if mutant == Mutant::NoHyphenFold { return false; }
    token.split('-').any(|seg| seg.len() >= 6 && seg.chars().all(|c| c.is_ascii_digit()))
}

fn segment_mix(token: &str) -> bool {
    token.split('-').any(|seg| {
        let digits = seg.chars().filter(|c| c.is_ascii_digit()).count();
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
            (Mutant::NoNfkc, "Hunter\u{FF12}xyz", SECRET.to_owned(), "Hunter\u{FF12}xyz".to_owned()),
            (Mutant::NoZw, "123\u{200B}456", SECRET.to_owned(), "123\u{200B}456".to_owned()),
            (Mutant::NoConfusable, "\u{0455}3\u{0441}\u{0445}3\u{0430}", SECRET.to_owned(), "\u{0455}3\u{0441}\u{0445}3\u{0430}".to_owned()),
        ];
        for (mutant, input, real, broken) in cases {
            assert_eq!(apply(input, &own, Mutant::None), real, "rule {input}");
            assert_eq!(apply(input, &own, mutant), broken, "mutant {input}");
            assert_ne!(real, broken, "mutant did not change {input}");
        }
        // The same inner-digit branch is what withholds a bare hex key.
        assert_eq!(apply(hex, &own, Mutant::None), SECRET);
        assert_eq!(apply(hex, &own, Mutant::NoInnerDigit), hex);
    }

    #[test]
    fn cut_does_not_split_a_marker() {
        assert_eq!(cut(&format!("ab {SECRET} cd"), 6), "ab");
        assert_eq!(public_text("  hello  ", 180).as_deref(), Some("hello"));
        assert_eq!(public_text("   ", 180), None);
    }
}
