//! Tokens are split on the original text's Unicode White_Space, then each token is normalized with NFKC, so a space that normalization creates stays inside the token; ASCII sentence punctuation (`. , ; : ! ?`) is trimmed from its edges and written back; a token that contains `@` or a numeric character is withheld unless it is a run of fewer than six numeric characters and no letters (`94043`, `(415)`), or ASCII letters with at most one hyphen and exactly one trailing numeric character (`hunter2`, `OAuth2`, `UTF-8`), or a hyphenated name whose segments are words or a single digit and which has at most five numeric characters (`gpt-6-astra`, `claude-opus-5-5`), or a density suffix of digits, `x`, a dot and letters whose local part would itself be kept (`icon@2x.png`, `image@2x.png`, `jane@2x.com`), or an address on the operator allowlist (`Owner@Example.org`), or userinfo at an IPv4 address whose colon sits after `//` or in a token with no scheme (`user:pass@10.1.2.3`, `https://admin:s3cr3t@10.0.0.8/v1`; an opaque scheme such as `mailto` is a scheme); any other `@` with a non-empty side, after ASCII quotes are removed, is an address and needs no well-formed domain, and any other numeric character, including groups joined by a non-alphanumeric separator when six or more are present (`415.555.0199`, `2024-11-15`), is withheld, and a token with neither `@` nor a numeric character is kept.
//!
//! Written limits, each with a test. These are consequences of that sentence, not further rules:
//! - a token with no `@` and no numeric character is kept, including a letter-only password (`letmein`) and a base64 spelling with no digit (`dXNlcjpwYXNz`, `aHVudGVyMg==`);
//! - letters plus one trailing digit are a version (`hunter2`, `OAuth2`, `IPv6`, `UTF-8`);
//! - a hyphenated name of words and single digits, at most five numeric characters, is kept (`gpt-6-astra`, `claude-opus-5-5`); a letter prefix does not keep a phone, an SSN, a card, or a key;
//! - a density suffix is kept only when its local part would itself be kept (`icon@2x.png`, `jane@2x.com`);
//! - fewer than six digits, with no letters, are kept (`94043`, `10000`, `4041`, `2024`, `1600`, `(415)`);
//! - a secret split by spaces stays (`4242 4242 4242 4242`, `+1 415 555 0199`);
//! - `user:pass@10.1.2.3` and the same shape inside a URL stay; a scheme colon (`mailto:`, `https://jane@`) does not;
//! - `v1.2.3`, `x86_64`, `sha256`, a dotted or hyphenated phone, ZIP+4, and a hex digest are withheld;
//! - a lookalike that is not numeric and not `@` stays (`passwЗrd`), because this rule has no character list.

use std::collections::HashSet;
use std::sync::{LazyLock, OnceLock};
use unicode_normalization::UnicodeNormalization;

pub const SECRET: &str = "[secret withheld]";
pub const EMAIL: &str = "[email withheld]";

static OWN_EMAILS: OnceLock<HashSet<String>> = OnceLock::new();

/// Which branch of the rule to turn off. Production passes `None`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mutant {
    None,
    NoNfkc,
    SplitInside,
    NoAllowlist,
    /// NFKC the whole string before splitting, so a space created by normalization splits a token.
    SplitNormalized,
    /// A hyphenated name may contain digit segments of up to five digits, with no total cap.
    NoHyphenCap,
    /// A density suffix ignores whether its local part would be withheld.
    DensityIgnoresLocal,
    /// Any colon before `@` counts as userinfo, including a scheme colon.
    SchemeColon,
}

pub fn set_own_emails(addresses: Vec<String>) -> Result<(), &'static str> {
    let set = addresses.into_iter().map(|a| a.trim().to_ascii_lowercase()).filter(|a| !a.is_empty()).collect();
    OWN_EMAILS.set(set).map_err(|_| "own email list already initialized")
}

pub fn redact(input: &str, own: &HashSet<String>) -> String {
    apply(input, own, Mutant::None)
}

fn apply(input: &str, own: &HashSet<String>, mutant: Mutant) -> String {
    if mutant == Mutant::SplitNormalized {
        let text: String = input.nfkc().collect();
        return split_tokens(&text, own, Mutant::None);
    }
    split_tokens(input, own, mutant)
}

/// Boundaries are the original characters. NFKC then runs on the whole token, so a
/// space created inside one character's expansion stays inside it, and marks still compose.
fn split_tokens(input: &str, own: &HashSet<String>, mutant: Mutant) -> String {
    let mut out = String::new();
    let mut token = String::new();
    for c in input.chars() {
        if boundary(c, mutant) {
            judge_raw(&token, own, mutant, &mut out);
            token.clear();
            if mutant == Mutant::NoNfkc { out.push(c); } else { out.extend(c.nfkc()); }
        } else {
            token.push(c);
        }
    }
    judge_raw(&token, own, mutant, &mut out);
    out
}

fn judge_raw(raw: &str, own: &HashSet<String>, mutant: Mutant, out: &mut String) {
    if raw.is_empty() { return; }
    if mutant == Mutant::NoNfkc {
        judge_token(raw, own, mutant, out);
        return;
    }
    let normalized: String = raw.nfkc().collect();
    judge_token(&normalized, own, mutant, out);
}

/// Unicode White_Space, from `char::is_whitespace`. `SplitInside` also breaks on
/// anything outside letters, digits, and the ASCII marks a kept shape uses, which
/// is how a format character or a mark used to publish the two halves.
fn boundary(c: char, mutant: Mutant) -> bool {
    if c.is_whitespace() { return true; }
    if mutant != Mutant::SplitInside { return false; }
    !(c.is_alphanumeric() || matches!(c, '@' | '.' | '-' | '_' | '+' | ':' | '/' | '\'' | '"'))
}

fn judge_token(token: &str, own: &HashSet<String>, mutant: Mutant, out: &mut String) {
    if token.is_empty() { return; }
    let (prefix, core, suffix) = trim_edge(token);
    match decide(core, own, mutant) {
        Some(mark) => {
            out.push_str(prefix);
            out.push_str(mark);
            out.push_str(suffix);
        }
        None => out.push_str(token),
    }
}

fn trim_edge(token: &str) -> (&str, &str, &str) {
    let mut chars = token.char_indices();
    let mut start = 0;
    for (i, c) in chars.by_ref() {
        if !sentence_punct(c) { start = i; break; }
        start = token.len();
    }
    if start == token.len() { return ("", token, ""); }
    let mut end = token.len();
    for (i, c) in token.char_indices().rev() {
        if !sentence_punct(c) { break; }
        end = i;
    }
    if end < start { end = start; }
    (&token[..start], &token[start..end], &token[end..])
}

fn sentence_punct(c: char) -> bool {
    matches!(c, '.' | ',' | ';' | ':' | '!' | '?')
}

fn decide(core: &str, own: &HashSet<String>, mutant: Mutant) -> Option<&'static str> {
    if core.is_empty() { return None; }
    if mutant != Mutant::NoAllowlist && allowed(core, own, mutant) { return None; }
    if address(core) { return Some(EMAIL); }
    if core.chars().any(digit) { return Some(SECRET); }
    None
}

fn allowed(token: &str, own: &HashSet<String>, mutant: Mutant) -> bool {
    short_number(token) || version(token) || hyphen_name(token, mutant) || density(token, own, mutant) || owned(token, own) || user_pass_at_ip(token, mutant)
}

/// `is_numeric` is the Unicode number categories. `to_digit` is ASCII only, so an Nd
/// such as U+0661 would otherwise not count. NFKC has already folded compatibility digits.
fn digit(c: char) -> bool { c.is_numeric() }

fn short_number(token: &str) -> bool {
    let digits = token.chars().filter(|c| digit(*c)).count();
    (1..6).contains(&digits) && token.chars().all(|c| !c.is_alphabetic())
}

fn version(token: &str) -> bool {
    let mut chars: Vec<char> = token.chars().collect();
    let Some(last) = chars.pop() else { return false; };
    if chars.is_empty() || !digit(last) { return false; }
    if chars.iter().any(|c| digit(*c)) { return false; }
    let hyphens = chars.iter().filter(|c| **c == '-').count();
    hyphens <= 1 && chars.iter().all(|c| c.is_ascii_alphabetic() || *c == '-')
}

fn hyphen_name(token: &str, mutant: Mutant) -> bool {
    if !token.contains('-') { return false; }
    if !token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return false; }
    let mut letter = false;
    let mut digits = 0usize;
    for seg in token.split('-') {
        if seg.is_empty() { return false; }
        if seg.chars().all(|c| c.is_ascii_digit()) {
            if mutant == Mutant::NoHyphenCap {
                if seg.len() > 5 { return false; }
            } else if seg.len() != 1 {
                return false;
            }
            digits += seg.len();
        } else if seg.chars().all(|c| c.is_ascii_alphabetic()) {
            letter = true;
        } else {
            return false;
        }
    }
    letter && (mutant == Mutant::NoHyphenCap || digits <= 5)
}

fn density(token: &str, own: &HashSet<String>, mutant: Mutant) -> bool {
    let Some((local, rest)) = token.split_once('@') else { return false; };
    if local.is_empty() || local.contains('@') { return false; }
    let Some((name, ext)) = rest.split_once('.') else { return false; };
    if ext.len() < 2 || ext.contains('.') || !ext.chars().all(|c| c.is_ascii_alphabetic()) { return false; }
    let mut chars = name.chars();
    let Some(last) = chars.next_back() else { return false; };
    if last != 'x' && last != 'X' { return false; }
    let mut digits = 0;
    for c in chars {
        if !digit(c) { return false; }
        digits += 1;
    }
    if digits < 1 { return false; }
    // `local` has no `@`, so this does not come back through `density`.
    mutant == Mutant::DensityIgnoresLocal || decide(local, own, mutant).is_none()
}

fn unquote(token: &str) -> String {
    token.chars().filter(|c| *c != '"' && *c != '\'').collect()
}

fn owned(token: &str, own: &HashSet<String>) -> bool {
    let bare = unquote(token);
    own.iter().any(|a| a.eq_ignore_ascii_case(&bare))
}

fn user_pass_at_ip(token: &str, mutant: Mutant) -> bool {
    let Some((left, right)) = token.rsplit_once('@') else { return false; };
    if !userinfo_colon(left, mutant) { return false; }
    let host = right.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| (1..=3).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit()))
}

/// The colon counts when it is inside userinfo: after `//`, or anywhere in the
/// pre-`@` text when that text has no scheme. An opaque scheme (`mailto:jane`)
/// is a scheme with no authority, so its colon is not userinfo. `user` is not
/// one of those schemes, so `user:pass@10.1.2.3` stays.
fn userinfo_colon(left: &str, mutant: Mutant) -> bool {
    if mutant == Mutant::SchemeColon { return left.contains(':'); }
    if let Some((_, authority)) = left.split_once("://") { return authority.contains(':'); }
    if let Some((scheme, rest)) = left.split_once(':') {
        if opaque_scheme(scheme) { return rest.contains(':'); }
    }
    left.contains(':')
}

fn opaque_scheme(scheme: &str) -> bool {
    matches!(
        scheme.to_ascii_lowercase().as_str(),
        "mailto" | "news" | "nntp" | "tel" | "sms" | "urn" | "data" | "cid" | "mid"
    )
}

fn address(token: &str) -> bool {
    let bare = unquote(token);
    match bare.split_once('@') {
        Some((left, right)) => !left.is_empty() || !right.is_empty(),
        None => false,
    }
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
    use sha2::{Digest, Sha256};
    use unicode_normalization::UnicodeNormalization;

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
            ("password=s3cr3t".to_owned(), SECRET.to_owned()),
            ("the token is t0k3n".to_owned(), format!("the token is {SECRET}")),
            ("pass: 123456".to_owned(), format!("pass: {SECRET}")),
            ("token: 123-456".to_owned(), format!("token: {SECRET}")),
            ("the password is 415-555-0199".to_owned(), format!("the password is {SECRET}")),
            ("the k\u{0435}y is Hunter2xyz".to_owned(), format!("the k\u{0435}y is {SECRET}")),
            ("\u{FF50}\u{FF41}\u{FF53}\u{FF53}\u{FF57}\u{FF4F}\u{FF52}\u{FF44}: Hunter2xyz".to_owned(), format!("password: {SECRET}")),
            ("passwo\u{0300}rd: Hunter2xyz".to_owned(), format!("passw\u{00F2}rd: {SECRET}")),
            ("the password is Hunter\u{FF12}xyz".to_owned(), format!("the password is {SECRET}")),
            ("I reset the password. Hunter2xyz is the new one.".to_owned(), format!("I reset the password. {SECRET} is the new one.")),
            ("The password is below.\n\nHunter2xyz".to_owned(), format!("The password is below.\n\n{SECRET}")),
            (format!("The private key is ready. {hex}"), format!("The private key is ready. {SECRET}")),
            ("sk-proj-abcDEF\n1234567890abcdEF".to_owned(), format!("sk-proj-abcDEF\n{SECRET}")),
            ("sk-proj-abcDEF 1234567890abcdEF".to_owned(), format!("sk-proj-abcDEF {SECRET}")),
            ("use SK-PROJ-ABCDEF1234567890ABCDEF1234567890 now".to_owned(), format!("use {SECRET} now")),
            ("use akiaiosfodnn7example in the client".to_owned(), format!("use {SECRET} in the client")),
            ("use xai-abcdefghijklmnopqrstuvwxyz0123456789 now".to_owned(), format!("use {SECRET} now")),
            ("eyJhbGciOiJIUzI1NiJ9.\neyJzdWIiOiIxMjM0In0.\nSflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV".to_owned(), format!("{SECRET}.\n{SECRET}.\n{SECRET}")),
            ("https://example.com/cb?sig=hunter2xyz&x=1".to_owned(), SECRET.to_owned()),
            ("https://example.com/cb?sig=Zx9Qw3Er7Ty1Ui5O".to_owned(), SECRET.to_owned()),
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
            "dXNlcjpwYXNz",
            "aHVudGVyMg==",
            "4242 4242 4242 4242",
            "+1 415 555 0199",
            "user:pass@10.1.2.3",
            "https://admin:s3cr3t@10.0.0.8/v1",
            "postgres://app:s3cr3t@127.0.0.1:5432/app",
            "passw\u{0417}rd",
            "jane@2x.com",
        ] {
            assert_eq!(clean(keep), keep, "{keep}");
        }
    }

    #[test]
    fn a_sha256_digest_is_the_same_shape_as_a_hex_key_and_is_withheld() {
        let line = "commit 657e670086659a07d6e5ce28a407831174be5c02 sha256 9dbb932f967946df731375159545401d011c6c051fbed4c8d1b83c6bb4fbd0dd";
        let out = clean(line);
        assert!(!out.contains("9dbb932f967946df731375159545401d011c6c051fbed4c8d1b83c6bb4fbd0dd"), "{out}");
        assert!(!out.contains("657e670086659a07d6e5ce28a407831174be5c02"), "{out}");
        assert!(!out.contains("sha256"), "{out}");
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
        assert_eq!(clean("v1.2.3"), SECRET);
        assert_eq!(clean("x86_64"), SECRET);
        assert_eq!(clean("sha256"), SECRET);
        gone("\u{0455}3\u{0441}\u{0445}3\u{0430}", "\u{0455}");
    }

    #[test]
    fn mutants_each_fail_one_case() {
        let own = own();
        let cases = [
            (Mutant::SplitInside, "123\u{17B5}456", SECRET.to_owned(), "123\u{17B5}456".to_owned()),
            (Mutant::NoAllowlist, "icon@2x.png", "icon@2x.png".to_owned(), EMAIL.to_owned()),
            (Mutant::NoNfkc, "jane\u{FF20}example.com", EMAIL.to_owned(), "jane\u{FF20}example.com".to_owned()),
            (Mutant::SplitNormalized, "123\u{00A8}456", SECRET.to_owned(), "123 \u{0308}456".to_owned()),
            (Mutant::NoHyphenCap, "call-415-555-0199", SECRET.to_owned(), "call-415-555-0199".to_owned()),
            (Mutant::DensityIgnoresLocal, "4155550199@2x.com", EMAIL.to_owned(), "4155550199@2x.com".to_owned()),
            (Mutant::SchemeColon, "mailto:jane@10.1.2.3", EMAIL.to_owned(), "mailto:jane@10.1.2.3".to_owned()),
        ];
        for (mutant, input, real, broken) in cases {
            assert_eq!(apply(input, &own, Mutant::None), real, "rule {input}");
            assert_eq!(apply(input, &own, mutant), broken, "mutant {input}");
            assert_ne!(real, broken, "mutant did not change {input}");
        }
    }

    #[test]
    fn a_space_created_by_nfkc_does_not_split_the_token() {
        assert_eq!(clean("415\u{00A8}555\u{00A8}0199"), SECRET);
        assert_eq!(clean("jane@2x.co\u{00A8}.uk"), EMAIL);
        assert_eq!(clean("123\u{00A8}456"), SECRET);
        assert_eq!(clean("someone@exam\u{00A8}ple.com"), EMAIL);
        let mut splitters = 0u32;
        for cp in 0..=0x10FFFF {
            let Some(c) = char::from_u32(cp) else { continue; };
            if c.is_whitespace() { continue; }
            let norm: String = c.nfkc().collect();
            if !norm.chars().any(char::is_whitespace) { continue; }
            splitters += 1;
            assert_eq!(clean(&format!("123{c}456")), SECRET, "U+{cp:04X}");
            assert_eq!(clean(&format!("someone@exam{c}ple.com")), EMAIL, "U+{cp:04X}");
        }
        assert!(splitters > 0, "no non-whitespace character expands to a space");
    }

    #[test]
    fn a_letter_prefix_does_not_keep_a_long_digit_run() {
        for leak in [
            "call-415-555-0199",
            "x-415-555-0199",
            "call-1-800-555-0199",
            "ssn-123-45-6789",
            "zip-94043-1234",
            "card-4242-4242-4242-4242",
            "sk-ant-api-03-FAKEplantedKEY",
            "sk-live-abc-123",
        ] {
            assert_eq!(clean(leak), SECRET, "{leak}");
        }
        assert_eq!(clean("gpt-6-astra"), "gpt-6-astra");
        assert_eq!(clean("claude-opus-5-5"), "claude-opus-5-5");
    }

    #[test]
    fn a_density_suffix_does_not_keep_a_local_part_the_rule_withholds() {
        for leak in ["4155550199@2x.com", "user:s3cr3t@2x.com", "sk-live-abc123@2x.com", "https://user:s3cr3t@2x.com"] {
            assert_eq!(clean(leak), EMAIL, "{leak}");
        }
        assert_eq!(clean("icon@2x.png"), "icon@2x.png");
        assert_eq!(clean("image@2x.png"), "image@2x.png");
        assert_eq!(clean("jane@2x.com"), "jane@2x.com");
    }

    #[test]
    fn a_scheme_colon_is_not_userinfo() {
        assert_eq!(clean("mailto:jane@10.1.2.3"), EMAIL);
        assert_eq!(clean("https://jane@8.8.8.8"), EMAIL);
        assert_eq!(clean("https://jane@10.1.2.3"), EMAIL);
        assert_eq!(clean("https://admin:s3cr3t@10.0.0.8/v1"), "https://admin:s3cr3t@10.0.0.8/v1");
        assert_eq!(clean("user:pass@10.1.2.3"), "user:pass@10.1.2.3");
        assert_eq!(clean("postgres://app:s3cr3t@127.0.0.1:5432/app"), "postgres://app:s3cr3t@127.0.0.1:5432/app");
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
    fn unicode_digits_and_confusable_letters_are_withheld() {
        assert_eq!(clean("\u{0661}\u{0662}\u{0663}\u{0664}\u{0665}\u{0666}"), SECRET);
        assert_eq!(clean("s\u{0663}cr\u{0663}t"), SECRET);
        assert_eq!(clean("passw\u{0417}rd"), "passw\u{0417}rd");
        assert_eq!(clean("someone@ex\u{0417}mple.com"), EMAIL);
    }

    #[test]
    fn round3_dots_marks_letters_and_a_leading_plus() {
        assert_eq!(clean("jane@o2.co.uk..."), format!("{EMAIL}..."));
        assert_eq!(clean("See jane@o2.co.uk... thanks"), format!("See {EMAIL}... thanks"));
        assert_eq!(clean("someone@example.net\u{2026}"), format!("{EMAIL}..."));
        assert_eq!(clean("The zip code is 94043."), "The zip code is 94043.");
        assert_eq!(clean("123\u{E0100}456"), SECRET);
        assert_eq!(clean("123\u{180B}456"), SECRET);
        assert_eq!(clean("someone@exam\u{E0100}ple.com"), EMAIL);
        assert_eq!(clean("user@ex\u{00F8}mple.com"), EMAIL);
        assert_eq!(clean("info@k\u{00F8}benhavn.dk"), EMAIL);
        assert_eq!(clean("123\u{00F8}456"), SECRET);
        assert_eq!(clean("jos\u{00E9}@example.com"), EMAIL);
        assert_eq!(clean("user@ex\u{00E1}mple.com"), EMAIL);
        assert_eq!(clean("+14155550199"), SECRET);
        assert_eq!(clean("+1-415-555-0199"), SECRET);
        assert_eq!(clean("415-555-0199"), SECRET);
    }

    #[test]
    fn round4_marks_phones_dots_quotes_and_ideographic_stops() {
        assert_eq!(clean("123\u{17B5}456"), SECRET);
        assert_eq!(clean("someone@exam\u{17B5}ple.com"), EMAIL);
        assert_eq!(clean("123\u{FFF9}456"), SECRET);
        assert_eq!(clean("someone@exam\u{1D173}ple.com"), EMAIL);
        assert_eq!(clean("someone@exam\u{20DD}ple.com"), EMAIL);
        assert_eq!(clean("someone@exam\u{070F}ple.com"), EMAIL);
        assert_eq!(clean("415.555.0199"), SECRET);
        assert_eq!(clean("+1.415.555.0199"), SECRET);
        assert_eq!(clean("415\u{2024}555\u{2024}0199"), SECRET);
        assert_eq!(clean("jane@example..com"), EMAIL);
        assert_eq!(clean("jane@ex..ample.com"), EMAIL);
        assert_eq!(clean("jane@.example.com"), EMAIL);
        assert_eq!(clean("jane@o2.co.uk...thanks"), EMAIL);
        assert_eq!(clean("someone@example.net\u{2026}thanks"), EMAIL);
        assert_eq!(clean("See jane@o2.co.uk...thanks"), format!("See {EMAIL}"));
        assert_eq!(clean("\"jane.doe\"@example.com"), EMAIL);
        assert_eq!(clean("jane@example\u{3002}com"), EMAIL);
        assert_eq!(clean("jane\u{FF20}example\u{FF61}com"), EMAIL);
        assert_eq!(clean("(415) 555-0199"), format!("(415) {SECRET}"));
        assert_eq!(clean("(415)555-0199"), SECRET);
        assert_eq!(clean("icon@2x.png"), "icon@2x.png");
        assert_eq!(clean("jane@2x.com"), "jane@2x.com");
        assert_eq!(clean("user:pass@10.1.2.3"), "user:pass@10.1.2.3");
    }

    #[test]
    fn every_format_character_and_combining_mark_stays_inside_the_token() {
        let mut format = Vec::new();
        let mut marks = Vec::new();
        for line in include_str!("../data/DerivedGeneralCategory.txt").lines() {
            let body = line.split('#').next().unwrap_or("").trim();
            if body.is_empty() { continue; }
            let mut fields = body.split(';');
            let Some(range) = fields.next() else { continue; };
            let Some(cat) = fields.next() else { continue; };
            let cat = cat.trim();
            let keep = match cat {
                "Cf" => &mut format,
                "Mn" | "Mc" | "Me" => &mut marks,
                _ => continue,
            };
            let range = range.trim();
            let (start, end) = match range.split_once("..") {
                Some((a, b)) => (u32::from_str_radix(a, 16).unwrap(), u32::from_str_radix(b, 16).unwrap()),
                None => { let v = u32::from_str_radix(range, 16).unwrap(); (v, v) }
            };
            for cp in start..=end {
                if let Some(c) = char::from_u32(cp) { keep.push(c); }
            }
        }
        let digest = Sha256::digest(include_bytes!("../data/DerivedGeneralCategory.txt"));
        let sha = "d6b151d2d40ee9b1876d26f417980f45ffae47b6055ccf7203cb31f07a030f94";
        assert_eq!(format!("{digest:x}"), sha);
        assert_eq!(format.len(), 170, "Cf count pinned to DerivedGeneralCategory.txt sha {sha}");
        assert_eq!(marks.len(), 2580, "mark count pinned to DerivedGeneralCategory.txt sha {sha}");
        for c in format.iter().chain(marks.iter()) {
            let mail = format!("someone@exam{c}ple.com");
            assert_eq!(clean(&mail), EMAIL, "U+{:04X} mail", u32::from(*c));
            let digits = format!("123{c}456");
            assert_eq!(clean(&digits), SECRET, "U+{:04X} digits", u32::from(*c));
        }
        assert_eq!(clean("icon@2x.png"), "icon@2x.png");
        assert_eq!(clean("jane@2x.com"), "jane@2x.com");
        assert_eq!(clean("Owner@Example.org"), "Owner@Example.org");
    }

    #[test]
    fn cut_does_not_split_a_marker() {
        assert_eq!(cut(&format!("ab {SECRET} cd"), 6), "ab");
        assert_eq!(public_text("  hello  ", 180).as_deref(), Some("hello"));
        assert_eq!(public_text("   ", 180), None);
    }
}
