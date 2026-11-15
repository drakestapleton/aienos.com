//! Unicode format characters (Cf) are removed, then tokens are split on the original text's Unicode White_Space and each token is normalized with NFKC, so a space that normalization creates stays inside the token; ASCII sentence punctuation (`. , ; : ! ?`), brackets, and quotes are trimmed from its edges and written back; a token that contains `@` or a numeric character is withheld unless it is a run of fewer than six numeric characters and no letters (`94043`, `(415)`), or ASCII letters with at most one hyphen and exactly one trailing numeric character (`hunter2`, `OAuth2`, `UTF-8`), or a hyphenated name of words and single digits totaling at most five, or one word followed by a number of two to five digits (`gpt-6-astra`, `claude-opus-5-5`, `COVID-19`, `UTF-16`, `ISO-8601`), or a density suffix of one or two digits, a lowercase `x`, a dot and letters whose local part would itself be kept (`icon@2x.png`, `image@2x.png`, `jane@2x.com`), or an address on the operator allowlist (`Owner@Example.org`), or a whole-token credential of equal-length letter strings whose password repeats a letter (`user:pass@10.1.2.3`; a scheme wrapper does not keep a userinfo the bare form withholds); any other token is split at `@`, `:`, `/` and `\` and each part is judged by this same rule, so an address, a phone, or a key after a colon or in a URL tail is withheld on its own; any other `@` with a non-empty side, after ASCII quotes are removed, is an address and needs no well-formed domain, and any other numeric character, including groups joined by a non-alphanumeric separator when six or more are present (`415.555.0199`, `2024-11-15`), is withheld, and a token with neither `@` nor a numeric character is kept.
//!
//! Written limits, each with a test. These are consequences of that sentence, not further rules:
//! - a token with no `@` and no numeric character is kept, including a letter-only password (`letmein`) and a base64 spelling with no digit (`dXNlcjpwYXNz`, `aHVudGVyMg==`);
//! - letters plus one trailing digit are a version (`hunter2`, `OAuth2`, `IPv6`, `UTF-8`);
//! - a hyphenated name of words and single digits, at most five numeric characters, is kept (`gpt-6-astra`, `claude-opus-5-5`), and so is one word followed by a number of two to five digits (`COVID-19`, `UTF-16`, `Win-11`, `ISO-8601`, `rfc-1918`); a letter prefix does not keep a phone, an SSN, a card, or a key;
//! - a density suffix of one or two digits and a lowercase `x` is kept only when its local part would itself be kept (`icon@2x.png`, `jane@2x.com`);
//! - fewer than six digits, with no letters, are kept (`94043`, `10000`, `4041`, `2024`, `1600`, `(415)`);
//! - a secret split by spaces stays (`4242 4242 4242 4242`, `+1 415 555 0199`);
//! - brackets and quotes around a kept token stay (`(COVID-19)`, `(UTF-16)`);
//! - a digit glued to letters stays withheld (`gpt-4o`, `python3.12`, `Qwen3.6-35B-A3B-FP8`); a shape that kept them would also keep `pass-w0rd`;
//! - `user:pass@10.1.2.3` stays; a scheme wrapper, a letter hostname, and any other password do not;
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
    /// A digit segment must be one character, so `COVID-19` is withheld.
    SingleDigitHyphen,
    /// A density suffix may contain any run of digits.
    WideDensity,
    /// Leave Unicode format characters in place.
    KeepFormat,
    /// Any single-colon `label:label@ipv4` is a credential.
    LooseCredential,
    /// A colon anywhere and an IPv4 after the last `@` keeps the whole token.
    LooseTail,
    /// The one-word number may be six digits, so `call-415555` is kept.
    WordNumberSix,
    /// A density suffix may use a capital `X`.
    DensityCapitalX,
    /// An all-letter hostname counts as IPv4.
    LetterHost,
}

pub fn set_own_emails(addresses: Vec<String>) -> Result<(), &'static str> {
    let set = addresses.into_iter().map(|a| a.trim().to_ascii_lowercase()).filter(|a| !a.is_empty()).collect();
    OWN_EMAILS.set(set).map_err(|_| "own email list already initialized")
}

pub fn redact(input: &str, own: &HashSet<String>) -> String {
    apply(input, own, Mutant::None)
}

fn apply(input: &str, own: &HashSet<String>, mutant: Mutant) -> String {
    let source = if mutant == Mutant::SplitInside || mutant == Mutant::KeepFormat { input.to_owned() } else { strip_format(input) };
    if mutant == Mutant::SplitNormalized {
        let text: String = source.nfkc().collect();
        return split_tokens(&text, own, Mutant::None);
    }
    split_tokens(&source, own, mutant)
}

fn strip_format(input: &str) -> String {
    if !input.chars().any(is_format) { return input.to_owned(); }
    input.chars().filter(|c| !is_format(*c)).collect()
}

fn is_format(c: char) -> bool {
    let cp = c as u32;
    let ranges = format_ranges();
    let i = ranges.partition_point(|r| r.1 < cp);
    i < ranges.len() && ranges[i].0 <= cp
}

fn format_ranges() -> &'static [(u32, u32)] {
    static RANGES: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    RANGES.get_or_init(|| {
        let mut ranges = Vec::new();
        for line in include_str!("../data/DerivedGeneralCategory.txt").lines() {
            let body = line.split('#').next().unwrap_or("").trim();
            if body.is_empty() { continue; }
            let mut fields = body.split(';');
            let Some(range) = fields.next() else { continue; };
            let Some(cat) = fields.next() else { continue; };
            if cat.trim() != "Cf" { continue; }
            let range = range.trim();
            let (start, end) = match range.split_once("..") {
                Some((a, b)) => (u32::from_str_radix(a, 16).unwrap(), u32::from_str_radix(b, 16).unwrap()),
                None => { let v = u32::from_str_radix(range, 16).unwrap(); (v, v) }
            };
            ranges.push((start, end));
        }
        ranges
    })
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
    if core.is_empty() { out.push_str(token); return; }
    if mutant != Mutant::NoAllowlist && allowed(core, own, mutant) { out.push_str(token); return; }
    if has_sep(core) {
        out.push_str(prefix);
        out.push_str(&render_parts(core, mutant));
        out.push_str(suffix);
        return;
    }
    match decide_flat(core, mutant) {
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
        if !edge_mark(c) { start = i; break; }
        start = token.len();
    }
    if start == token.len() { return ("", token, ""); }
    let mut end = token.len();
    for (i, c) in token.char_indices().rev() {
        if !edge_mark(c) { break; }
        end = i;
    }
    if end < start { end = start; }
    (&token[..start], &token[start..end], &token[end..])
}

fn edge_mark(c: char) -> bool {
    matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | '"' | '\'')
}

fn decide_flat(core: &str, mutant: Mutant) -> Option<&'static str> {
    if core.is_empty() { return None; }
    if mutant != Mutant::NoAllowlist && (short_number(core) || version(core) || hyphen_name(core, mutant)) { return None; }
    if core.chars().any(digit) { return Some(SECRET); }
    None
}

fn allowed(token: &str, own: &HashSet<String>, mutant: Mutant) -> bool {
    short_number(token) || version(token) || hyphen_name(token, mutant) || density(token, mutant) || owned(token, own) || credential(token, mutant)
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
    let mut letter_segs = 0usize;
    let mut digit_lens = Vec::new();
    for seg in token.split('-') {
        if seg.is_empty() { return false; }
        if seg.chars().all(|c| c.is_ascii_digit()) {
            digit_lens.push(seg.len());
        } else if seg.chars().all(|c| c.is_ascii_alphabetic()) {
            letter_segs += 1;
        } else {
            return false;
        }
    }
    if letter_segs == 0 { return false; }
    if mutant == Mutant::NoHyphenCap { return digit_lens.iter().all(|n| *n <= 5); }
    let digits: usize = digit_lens.iter().sum();
    let trailing_number = token.split('-').next_back().is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()));
    let word_cap = if mutant == Mutant::WordNumberSix { 6 } else { 5 };
    if mutant != Mutant::SingleDigitHyphen && letter_segs == 1 && digit_lens.len() == 1 && trailing_number && (2..=word_cap).contains(&digits) {
        return true;
    }
    digit_lens.iter().all(|n| *n == 1) && digits <= 5
}

fn density(token: &str, mutant: Mutant) -> bool {
    let Some((local, rest)) = token.split_once('@') else { return false; };
    if local.is_empty() || local.contains('@') { return false; }
    let Some((name, ext)) = rest.split_once('.') else { return false; };
    if ext.len() < 2 || ext.contains('.') || !ext.chars().all(|c| c.is_ascii_alphabetic()) { return false; }
    let mut chars = name.chars();
    let Some(last) = chars.next_back() else { return false; };
    if last != 'x' && !(mutant == Mutant::DensityCapitalX && last == 'X') { return false; }
    let mut digits = 0;
    for c in chars {
        if !digit(c) { return false; }
        digits += 1;
    }
    let bound = if mutant == Mutant::WideDensity { 1..=usize::MAX } else { 1..=2 };
    if !bound.contains(&digits) { return false; }
    if local.chars().any(has_sep_char) { return false; }
    mutant == Mutant::DensityIgnoresLocal || decide_flat(local, mutant).is_none()
}

fn unquote(token: &str) -> String {
    token.chars().filter(|c| *c != '"' && *c != '\'').collect()
}

fn owned(token: &str, own: &HashSet<String>) -> bool {
    let bare = unquote(token);
    own.iter().any(|a| a.eq_ignore_ascii_case(&bare))
}

fn credential(token: &str, mutant: Mutant) -> bool {
    if mutant == Mutant::LooseTail && token.contains("://") && loose_user_at_ip(token, mutant) { return true; }
    bare_user_pass(token, mutant)
}

/// The accepted letter-only leak: `user:pass@ipv4`, not `https:jane@ipv4` or `acct:jane@ipv4`.
fn bare_user_pass(token: &str, mutant: Mutant) -> bool {
    if token.contains('/') || token.contains('\\') { return false; }
    let Some((user, rest)) = token.split_once(':') else { return false; };
    if rest.contains(':') { return false; }
    let Some((pass, host)) = rest.split_once('@') else { return false; };
    if user.is_empty() || pass.is_empty() || host.contains('@') || !ipv4(host, mutant) { return false; }
    if mutant == Mutant::LooseCredential || mutant == Mutant::SchemeColon { return true; }
    user.chars().all(|c| c.is_ascii_alphabetic())
        && pass.chars().all(|c| c.is_ascii_alphabetic())
        && user.len() == pass.len()
        && repeats_letter(pass)
}

fn repeats_letter(s: &str) -> bool {
    let mut prev = '\0';
    for c in s.chars() {
        if c == prev { return true; }
        prev = c;
    }
    false
}

fn loose_user_at_ip(token: &str, mutant: Mutant) -> bool {
    let Some((left, right)) = token.rsplit_once('@') else { return false; };
    if !left.contains(':') { return false; }
    let host = right.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    ipv4(host, mutant)
}

fn ipv4(host: &str, mutant: Mutant) -> bool {
    if mutant == Mutant::LetterHost && !host.is_empty() && host.chars().all(|c| c.is_ascii_alphabetic()) { return true; }
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| (1..=3).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit()))
}

fn has_sep(token: &str) -> bool { token.chars().any(has_sep_char) }

fn has_sep_char(c: char) -> bool { matches!(c, '@' | ':' | '/' | '\\') }

fn render_parts(token: &str, mutant: Mutant) -> String {
    let parts = split_parts(token);
    let flags = email_flags(&parts);
    let mut out = String::new();
    let mut i = 0;
    while i < parts.len() {
        if flags[i] {
            while i < parts.len() && flags[i] { i += 1; }
            out.push_str(EMAIL);
            let sep = parts[i - 1].1;
            if sep != '\0' { out.push(sep); }
        } else {
            let (text, sep) = &parts[i];
            if !text.is_empty() {
                match decide_flat(text, mutant) {
                    Some(mark) => out.push_str(mark),
                    None => out.push_str(text),
                }
            }
            if *sep != '\0' { out.push(*sep); }
            i += 1;
        }
    }
    out
}

fn split_parts(token: &str) -> Vec<(String, char)> {
    let mut parts = Vec::new();
    let mut part = String::new();
    for c in token.chars() {
        if has_sep_char(c) {
            parts.push((std::mem::take(&mut part), c));
        } else {
            part.push(c);
        }
    }
    parts.push((part, '\0'));
    parts
}

fn email_flags(parts: &[(String, char)]) -> Vec<bool> {
    let mut flags = vec![false; parts.len()];
    for i in 0..parts.len() {
        let before = if i == 0 { '\0' } else { parts[i - 1].1 };
        if before == '@' || parts[i].1 == '@' { flags[i] = true; }
    }
    for i in (0..parts.len()).rev() {
        if !flags[i] { continue; }
        let mut j = i;
        while j > 0 && parts[j - 1].1 == ':' && !parts[j - 1].0.is_empty() {
            flags[j - 1] = true;
            j -= 1;
        }
    }
    flags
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
            ("https://example.com/cb?sig=hunter2xyz&x=1".to_owned(), format!("https://example.com/{SECRET}")),
            ("https://example.com/cb?sig=Zx9Qw3Er7Ty1Ui5O".to_owned(), format!("https://example.com/{SECRET}")),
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
            (Mutant::SingleDigitHyphen, "COVID-19", "COVID-19".to_owned(), SECRET.to_owned()),
            (Mutant::WideDensity, "jane@4155550199x.com", EMAIL.to_owned(), "jane@4155550199x.com".to_owned()),
            (Mutant::KeepFormat, "icon@2\u{200B}x.png", "icon@2x.png".to_owned(), EMAIL.to_owned()),
            (Mutant::LooseCredential, "https:jane@8.8.8.8", EMAIL.to_owned(), "https:jane@8.8.8.8".to_owned()),
            (Mutant::LooseTail, "https://example.com/mailto:jane@10.1.2.3", "https://example.com/[email withheld]".to_owned(), "https://example.com/mailto:jane@10.1.2.3".to_owned()),
            (Mutant::WordNumberSix, "call-415555", SECRET.to_owned(), "call-415555".to_owned()),
            (Mutant::DensityCapitalX, "icon@2X.png", EMAIL.to_owned(), "icon@2X.png".to_owned()),
            (Mutant::LetterHost, "user:pass@localhost", EMAIL.to_owned(), "user:pass@localhost".to_owned()),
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
        for keep in ["COVID-19", "UTF-16", "Win-11", "ISO-8601", "rfc-1918"] {
            assert_eq!(clean(keep), keep, "{keep}");
        }
    }

    #[test]
    fn a_density_suffix_does_not_keep_a_local_part_the_rule_withholds() {
        for leak in ["4155550199@2x.com", "user:s3cr3t@2x.com", "sk-live-abc123@2x.com"] {
            assert_eq!(clean(leak), EMAIL, "{leak}");
        }
        assert_eq!(clean("https://user:s3cr3t@2x.com"), format!("https://{EMAIL}"));
        for leak in ["jane@4155550199x.com", "a@123456x.com", "hunter2@4155550199x.com", "jane@4242424242424242x.com"] {
            assert_eq!(clean(leak), EMAIL, "{leak}");
            assert!(!clean(leak).contains("415") && !clean(leak).contains("4242") && !clean(leak).contains("123456"), "{leak}");
        }
        assert_eq!(clean("icon@2x.png"), "icon@2x.png");
        assert_eq!(clean("image@2x.png"), "image@2x.png");
        assert_eq!(clean("jane@2x.com"), "jane@2x.com");
        assert_eq!(clean("icon@2X.png"), EMAIL);
    }

    #[test]
    fn a_scheme_colon_is_not_userinfo() {
        assert_eq!(clean("mailto:jane@10.1.2.3"), EMAIL);
        assert_eq!(clean("https://jane@8.8.8.8"), format!("https://{EMAIL}"));
        assert_eq!(clean("https://jane@10.1.2.3"), format!("https://{EMAIL}"));
        assert_eq!(clean("https://admin:s3cr3t@10.0.0.8/v1"), format!("https://{EMAIL}/v1"));
        assert_eq!(clean("user:pass@10.1.2.3"), "user:pass@10.1.2.3");
        assert_eq!(clean("postgres://app:s3cr3t@127.0.0.1:5432/app"), format!("postgres://{EMAIL}:5432/app"));
        assert!(!clean("postgres://app:s3cr3t@localhost:5432/app").contains("s3cr3t"));
        assert_eq!(clean("user:pass@localhost"), EMAIL);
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
        assert_eq!(clean("\"jane.doe\"@example.com"), format!("\"{EMAIL}"));
        assert_eq!(clean("jane@example\u{3002}com"), EMAIL);
        assert_eq!(clean("jane\u{FF20}example\u{FF61}com"), EMAIL);
        assert_eq!(clean("(415) 555-0199"), format!("(415) {SECRET}"));
        assert_eq!(clean("(415)555-0199"), format!("({SECRET}"));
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
        assert_eq!(clean("icon@2\u{200B}x.png"), "icon@2x.png");
    }

    #[test]
    fn a_scheme_colon_or_a_url_tail_does_not_keep_an_address() {
        for leak in [
            "https:jane@8.8.8.8",
            "HTTPS:jane@8.8.8.8",
            "acct:jane@127.0.0.1",
            "sip:jane@127.0.0.1",
            "sips:jane@127.0.0.1",
            "xmpp:jane@127.0.0.1",
            "smtp:jane@127.0.0.1",
            "imap:jane@127.0.0.1",
            "ftp:jane@127.0.0.1",
            "ssh:jane@127.0.0.1",
            "git:jane@127.0.0.1",
            "redis:jane@127.0.0.1",
            "mysql:jane@127.0.0.1",
            "ldap:jane@127.0.0.1",
            "postgres:jane@127.0.0.1",
            "mailto::jane@10.1.2.3",
            "mailto:x:jane@10.1.2.3",
            "mailto:jane:doe@10.1.2.3",
            "urn:mailto:jane@10.1.2.3",
            "<mailto:jane@10.1.2.3",
            "xmailto:jane@10.1.2.3",
            "mail\u{200B}to:jane@10.1.2.3",
            "https:\u{200B}//jane@8.8.8.8",
            "https://example.com/mailto:jane@10.1.2.3",
            "https://example.com/x:jane@10.1.2.3",
            "https://admin:s3cr3t@10.0.0.8/jane@10.1.2.3",
            "https://admin:s3cr3t@10.0.0.8/415-555-0199",
            "https://admin:s3cr3t@10.0.0.8/4155550199",
            "user:pass@jane@10.1.2.3",
            "https://admin:s3cr3t@jane@10.0.0.8",
            "acct:jane@8.8.8.8",
            "smtp:jane@10.1.2.3",
        ] {
            let out = clean(leak);
            assert!(!out.contains("jane") && !out.contains("s3cr3t") && !out.contains("415"), "{leak} -> {out}");
            assert!(out.contains(EMAIL) || out.contains(SECRET), "{leak} -> {out}");
        }
        assert_eq!(clean("http:/jane@8.8.8.8"), format!("http:/{EMAIL}"));
        assert_eq!(clean("https:\\\\jane@8.8.8.8"), format!("https:\\\\{EMAIL}"));
        assert_eq!(clean("https://example.com/mailto:jane@10.1.2.3"), format!("https://example.com/{EMAIL}"));
        assert_eq!(clean("https://admin:s3cr3t@10.0.0.8/415-555-0199"), format!("https://{EMAIL}/{SECRET}"));
        assert_eq!(clean("https://admin:s3cr3t@10.0.0.8/v1"), format!("https://{EMAIL}/v1"));
        assert_eq!(clean("user:pass@10.1.2.3"), "user:pass@10.1.2.3");
        assert_eq!(clean("postgres://app:s3cr3t@127.0.0.1:5432/app"), format!("postgres://{EMAIL}:5432/app"));
    }

    #[test]
    fn a_scheme_wrapper_withholds_a_userinfo_the_bare_form_withholds() {
        let userinfos = [
            "admin:s3cr3t",
            "app:s3cr3t",
            "dbadmin:Pr0d-DB_Passw0rd",
            "deploy:AKIAIOSFODNN7EXAMPLE",
            "api:<JWT>",
            "api:eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig",
            "bot:ghp_1234567890abcdefABCDEF1234",
            "bot:xoxb-123456789012-abcdefghijklmnopqrstuvwx",
            "user:pass",
            "jane:doe",
            "ab:aa",
        ];
        let hosts = ["10.0.0.8", "127.0.0.1", "10.1.2.3", "8.8.8.8", "localhost"];
        let schemes = ["https", "postgres", "http"];
        let tails = ["v1", "app", "repo"];
        for u in userinfos {
            let pass = u.split_once(':').map(|(_, p)| p).unwrap_or("");
            for host in hosts {
                let bare = format!("{u}@{host}");
                if clean(&bare) == bare { continue; }
                for scheme in schemes {
                    for tail in tails {
                        let wrapped = format!("{scheme}://{u}@{host}/{tail}");
                        let out = clean(&wrapped);
                        assert_ne!(out, wrapped, "{wrapped}");
                        assert!(out.contains(EMAIL) || out.contains(SECRET), "{wrapped} -> {out}");
                        if pass.len() >= 4 { assert!(!out.contains(pass), "{wrapped} -> {out}"); }
                    }
                }
            }
        }
        assert_eq!(clean("https://admin:s3cr3t@10.0.0.8/v1"), format!("https://{EMAIL}/v1"));
        assert_eq!(clean("postgres://app:s3cr3t@127.0.0.1:5432/app"), format!("postgres://{EMAIL}:5432/app"));
        assert_eq!(clean("https://dbadmin:Pr0d-DB_Passw0rd@10.0.0.8/v1"), format!("https://{EMAIL}/v1"));
        assert_eq!(clean("https://deploy:AKIAIOSFODNN7EXAMPLE@10.0.0.8/v1"), format!("https://{EMAIL}/v1"));
        assert_eq!(clean("https://api:<JWT>@10.0.0.8/v1"), format!("https://{EMAIL}/v1"));
        assert_eq!(clean("https://bot:ghp_1234567890abcdefABCDEF1234@10.1.2.3/repo"), format!("https://{EMAIL}/repo"));
        assert_eq!(clean("https://bot:xoxb-123456789012-abcdefghijklmnopqrstuvwx@10.1.2.3/v1"), format!("https://{EMAIL}/v1"));
    }

    #[test]
    fn brackets_and_quotes_stay_around_a_kept_token() {
        for keep in ["(COVID-19)", "(UTF-16)", "\"COVID-19\""] {
            assert_eq!(clean(keep), keep, "{keep}");
        }
        assert_eq!(clean("gpt-4o"), SECRET);
        assert_eq!(clean("python3.12"), SECRET);
        assert_eq!(clean("Qwen3.6-35B-A3B-FP8"), SECRET);
        assert_eq!(clean("pass-w0rd"), SECRET);
        assert_eq!(clean("s3cr3t"), SECRET);
        assert_eq!(clean("v1.2.3"), SECRET);
        assert_eq!(clean("call-415555"), SECRET);
        assert_eq!(clean("icon@2X.png"), EMAIL);
    }

    #[test]
    fn cut_does_not_split_a_marker() {
        assert_eq!(cut(&format!("ab {SECRET} cd"), 6), "ab");
        assert_eq!(public_text("  hello  ", 180).as_deref(), Some("hello"));
        assert_eq!(public_text("   ", 180), None);
    }
}
