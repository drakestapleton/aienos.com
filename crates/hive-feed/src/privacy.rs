//! The one publication filter for every string the feed publishes.
//!
//! Drake, 2026-11-14: "everything I am doing is public. So I really have nothing
//! to hide." Agent replies are public. This filter is the single safety net.
//!
//! One rule does the reading. A sentence that names a password, key, token,
//! secret or the same kind of word (including `DB_PASSWORD`, `api-key`,
//! `passw0rd`) is armed. In an armed sentence a word is withheld when it
//! looks generated, and a plain word is never withheld:
//! - a plain word is letters only, or hyphenated letter-words, shorter than
//!   16 letters, without an internal capital (`login`, `sessions`, `short-lived`,
//!   `HTTP`, `GitHub`);
//! - a word looks generated when it mixes letters with a digit or with
//!   `!@#$%^&*+=` and is at least 4 characters (`Hunter2xyz`), when it is 16
//!   or more letters with no hyphen (`correcthorsebatterystaple`), when it
//!   mixes upper and lower case for 8 or more characters and is not a normal
//!   capitalised word (`dXNlcjpwYXNz`). An assignment value joined by
//!   underscores (`password=HOST_CANARY`) is withheld with the value. The same
//!   shape in prose (`sort key: date_created`) is a name and stays;
//! - a number is withheld only when it has 4 or more digits and the name is
//!   singular (`token: 123456`, `OTP: 123456`). `tokens: 1234`, `token count: 1234`
//!   and `1,234` stay, because a plural or a quantity name is a count.
//!
//! The same rule looks both ways in the sentence, so "the password I used was
//! Hunter2xyz" and "Hunter2xyz is my password" are the same case. A line break
//! does not end the sentence. A blank line does. The paragraph after a line
//! that ends on the secret word is read only when it is a single generated word
//! (`password:` then `Hunter2xyz`).
//!
//! Known shapes are withheld wherever they appear, because they do not depend
//! on a nearby word: issuer-prefixed keys (`sk-`, `ghp_`, `AKIA`, ...), JSON
//! web tokens, a dotted token judged whole (a Discord bot token), webhook
//! URLs, private-key blocks, `user:password@` in a URL, and a long mixed-case
//! token of 32 or more characters. Other people's email addresses are withheld.
//! The operator's own addresses are not.
//!
//! Chosen limits, each with a test:
//! - a password made only of ordinary letters is published (`the password is
//!   letmein`, `correct horse battery staple`);
//! - a password glued to a short flag, with no secret word in the sentence,
//!   is published (`mysql -phunter2`, `curl -u admin:hunter2`);
//! - a file path is published (`SSH key: ~/.ssh/id_ed25519`);
//! - an unclosed quote is not a value;
//! - a period ends the sentence, so "password: hu. Nter2" keeps the fragment
//!   after the period.
//!
//! Redaction runs on the whole input before it is cut to the display bound, so
//! a secret that crosses the bound cannot leak a prefix.

use regex::{Captures, Regex};
use std::collections::HashSet;
use std::sync::{LazyLock, OnceLock};

pub const SECRET: &str = "[secret withheld]";
pub const EMAIL: &str = "[email withheld]";
/// Stand-ins while rules run, so a later rule never re-reads a marker as a
/// value. `redact` removes the stand-in byte from its input first.
const S: &str = "\u{1}S\u{1}";
const E: &str = "\u{1}E\u{1}";
const IS: &str = "\u{1}s\u{1}";
const IE: &str = "\u{1}e\u{1}";

/// Secret names, matched as a whole word or as a whole `_` / `-` segment.
const CUES: &[&str] = &[
    "passwords", "password", "passphrases", "passphrase", "passcodes", "passcode", "passwd",
    "credentials", "credential", "authorization", "cookies", "cookie", "secrets", "secret",
    "apikey", "tokens", "token", "keys", "key", "mnemonics", "mnemonic", "bearer", "seeds",
    "seed", "totp", "otp", "pass", "psk", "pwd", "auth", "code", "pw",
];
/// A segment that names a quantity. `token_count` is not a secret name.
const QUANTITY: &[&str] = &[
    "count", "counts", "limit", "limits", "usage", "budget", "len", "length", "size", "ttl",
    "expiry", "expires", "type", "kind", "name", "names",
];

struct Rules {
    private_key: Regex,
    prefixed: Regex,
    jwt: Regex,
    webhook: Regex,
    userinfo: Regex,
    long_token: Regex,
    dotted: Regex,
    email: Regex,
}
static RULES: LazyLock<Rules> = LazyLock::new(|| Rules {
    private_key: Regex::new(r"(?s)-{3,}[ \t]*BEGIN[ \t]+(?:[A-Z0-9]+[ \t]+)*PRIVATE[ \t]+KEY(?:[ \t]+BLOCK)?[ \t]*-{3,}.*?(?:-{3,}[ \t]*END[ \t]+(?:[A-Z0-9]+[ \t]+)*PRIVATE[ \t]+KEY(?:[ \t]+BLOCK)?[ \t]*-{3,}|\z)|(?m:^[ \t]*BEGIN[ \t]+(?:[A-Z0-9]+[ \t]+)*PRIVATE[ \t]+KEY[ \t]*\n(?:[ \t]*[A-Za-z0-9+/=]{16,}[ \t]*(?:\n|\z))+)|PuTTY-User-Key-File-\d+:.*?(?:Private-MAC:[ \t]*\S+|\z)").unwrap(),
    prefixed: Regex::new(r"\b(?:sk-[A-Za-z0-9_-]{6,}|sk_(?:live|test)_[A-Za-z0-9]{8,}|rk_(?:live|test)_[A-Za-z0-9]{8,}|gh[pousr]_[A-Za-z0-9]{8,}|github_pat_[A-Za-z0-9_]{8,}|glpat-[A-Za-z0-9_-]{8,}|xox[abposr]-[A-Za-z0-9-]{8,}|xapp-[A-Za-z0-9-]{8,}|(?:AKIA|ASIA)[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{30,}|hf_[A-Za-z0-9]{20,}|npm_[A-Za-z0-9]{20,}|pypi-[A-Za-z0-9_-]{20,}|tskey-[A-Za-z0-9-]{8,}|dop_v1_[a-f0-9]{20,}|SG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}|AGE-SECRET-KEY-1[0-9A-Z]{20,}|nsec1[02-9ac-hj-np-z]{20,}|key-[0-9a-f]{32}\b|whsec_[A-Za-z0-9+/=]{16,}|GOCSPX-[A-Za-z0-9_-]{16,}|glsa_[A-Za-z0-9_]{16,}|ya29\.[A-Za-z0-9_-]{20,}|shp(?:at|ss|ca|pa)_[a-fA-F0-9]{32}|dapi[a-f0-9]{32}|ntn_[A-Za-z0-9]{40,}|r8_[A-Za-z0-9]{30,}|glc_[A-Za-z0-9+/=_-]{16,}|sq0(?:atp|csp)-[A-Za-z0-9_-]{20,}|EAA[A-Za-z0-9]{20,})").unwrap(),
    jwt: Regex::new(r"\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*").unwrap(),
    webhook: Regex::new(r"(?i)\b(https://(?:hooks\.slack\.com/services|(?:discord|discordapp)\.com/api/webhooks)/)[^\s<>]+").unwrap(),
    userinfo: Regex::new(r"(?i)\b([a-z][a-z0-9+.-]*://[^\s/@:]*:)([^\s/]+)(@)").unwrap(),
    long_token: Regex::new(r"[A-Za-z0-9_+/=-]{32,}").unwrap(),
    dotted: Regex::new(r"\b[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{4,}\.[A-Za-z0-9_-]{20,}\b").unwrap(),
    email: Regex::new(r"(?i)[\p{L}\p{N}._%+'\u{2024}\u{FE52}\u{FF0E}-]+(?:[@\u{FF20}\u{FE6B}]|%40)[\p{L}\p{N}-]+(?:\.[\p{L}\p{N}-]+)*\.\p{L}{2,}(:[A-Za-z0-9._~-]+/)?").unwrap(),
});
static CAMEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]*(?:[A-Z][a-z]{2,}|[A-Z][0-9]+|[0-9]+|[_-])+$").unwrap());

static OWN_EMAILS: OnceLock<HashSet<String>> = OnceLock::new();

/// Install the operator's own addresses once at startup. They are published as
/// written; every other address is withheld.
pub fn set_own_emails(addresses: Vec<String>) -> Result<(), &'static str> {
    let set = addresses.into_iter().map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()).collect();
    OWN_EMAILS.set(set).map_err(|_| "own email list already initialized")
}

/// Redact secrets and other people's email addresses from `input`.
pub fn redact(input: &str, own: &HashSet<String>) -> String {
    let r = &*RULES;
    let text = normalize(input);
    let text = r.private_key.replace_all(&text, S);
    let text = r.prefixed.replace_all(&text, |c: &Captures<'_>| {
        // sk-learning is a word; issued keys carry digits.
        if c[0].starts_with("sk-") && !c[0].bytes().any(|b| b.is_ascii_digit()) && c[0].len() < 23 { c[0].to_owned() } else { S.to_owned() }
    });
    let text = r.jwt.replace_all(&text, S);
    let text = r.dotted.replace_all(&text, |c: &Captures<'_>| {
        let whole = c[0].replace('.', "");
        if c[0].split('.').all(|p| CAMEL.is_match(p)) || !(mixed(&whole) && entropy(&whole) > 4.0) { return c[0].to_owned(); }
        S.to_owned()
    });
    let text = r.webhook.replace_all(&text, |c: &Captures<'_>| format!("{}{S}", &c[1]));
    let text = r.userinfo.replace_all(&text, |c: &Captures<'_>| format!("{}{S}{}", &c[1], &c[3]));
    let text = r.email.replace_all(&text, |c: &Captures<'_>| withhold_email(&c[0], c.get(1).map(|m| m.as_str()).unwrap_or(""), own));
    let text = r.long_token.replace_all(&text, |c: &Captures<'_>| redact_long(&c[0]));
    let text = redact_prose(&text);
    text.replace(S, SECRET).replace(E, EMAIL).replace(IS, SECRET).replace(IE, EMAIL)
}

fn normalize(input: &str) -> String {
    let input = input.replace('\u{1}', "").replace("\r\n", "\n").replace('\r', "\n").replace(SECRET, IS).replace(EMAIL, IE);
    input.chars().map(|c| match c {
        '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => ' ',
        c => c,
    }).collect()
}

fn withhold_email(raw: &str, colon: &str, own: &HashSet<String>) -> String {
    let address = raw.to_lowercase().replace("%40", "@").replace(['\u{FF20}', '\u{FE6B}'], "@");
    let (user, domain) = address.split_once('@').unwrap_or(("", ""));
    let host = user == "git" && !domain.is_empty() && !colon.is_empty();
    let noreply = matches!(user, "noreply" | "no-reply");
    let domain = domain.split(':').next().unwrap_or(domain);
    let folded = format!("{}@{domain}", user.split('+').next().unwrap_or(user));
    let plain = if colon.is_empty() { address.as_str() } else { &address[..address.len() - colon.len()] };
    if host || noreply || own.contains(plain) || own.contains(&folded) { raw.to_owned() } else { format!("{E}{colon}") }
}

fn mixed(s: &str) -> bool {
    let b = s.as_bytes();
    b.iter().any(u8::is_ascii_uppercase) && b.iter().any(u8::is_ascii_lowercase) && b.iter().any(u8::is_ascii_digit)
}
fn entropy(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut counts = [0usize; 128];
    for &c in b { counts[(c & 127) as usize] += 1; }
    let n = b.len() as f64;
    counts.iter().filter(|&&k| k > 0).map(|&k| { let p = k as f64 / n; -p * p.log2() }).sum()
}
fn random_looking(s: &str) -> bool {
    if ["sha256-", "sha384-", "sha512-"].iter().any(|p| s.starts_with(p)) { return false; }
    if CAMEL.is_match(s) { return false; }
    mixed(s) && entropy(s) > 4.0
}
fn redact_long(s: &str) -> String {
    let first = s.split('/').next().unwrap_or("");
    let path = s.contains('/') && (s.starts_with('/') || s.starts_with('~') || (first.len() >= 3 && first.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_' || b == b'.')));
    if !path { return if random_looking(s) { S.to_owned() } else { s.to_owned() }; }
    s.split('/').map(|part| if part.len() >= 20 && !CAMEL.is_match(part) && mixed(part) && entropy(part) > 3.9 { S } else { part }).collect::<Vec<_>>().join("/")
}

fn leet(s: &str) -> String {
    s.chars().map(|c| match c { '0' => 'o', '1' => 'i', '3' => 'e', '4' => 'a', '5' => 's', '@' => 'a', '7' => 't', c => c }).collect()
}
/// `raw_lower` is the segment in lower case, not leet-folded. Leet folding is
/// only for an exact name (`passw0rd`). A suffix match (`PGPASSWORD`,
/// `htpasswd`) uses the raw spelling, so a value that merely ends in those
/// letters after digit substitution is not mistaken for a name.
fn segment_is_cue(raw_lower: &str) -> bool {
    let folded = leet(raw_lower);
    if CUES.contains(&folded.as_str()) { return true; }
    CUES.iter().any(|c| c.len() >= 6 && raw_lower.len() > c.len() && raw_lower.ends_with(c))
}

/// `Some(numbers)` when `raw` is a secret name. `numbers` is false for a plural
/// (`tokens`, `keys`) or when a segment names a quantity (`token_count`) or the
/// name starts with `max` or `min` (`max_token`).
fn label_arms(raw: &str) -> Option<bool> {
    let raw = raw.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-');
    if raw.is_empty() { return None; }
    let segments: Vec<&str> = raw.split(['_', '-']).filter(|s| !s.is_empty()).collect();
    if segments.first().is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "max" | "min")) { return None; }
    if segments.iter().any(|s| QUANTITY.contains(&s.to_ascii_lowercase().as_str())) { return None; }
    let mut hit = false;
    let mut numbers = false;
    for seg in &segments {
        let raw = seg.to_ascii_lowercase();
        if segment_is_cue(&raw) {
            hit = true;
            let folded = leet(&raw);
            if !folded.ends_with('s') { numbers = true; }
        }
    }
    hit.then_some(numbers)
}

fn mixed_inner(piece: &str) -> bool {
    let has_upper = piece.chars().any(|c| c.is_ascii_uppercase());
    let has_lower = piece.chars().any(|c| c.is_ascii_lowercase());
    if !has_upper || !has_lower { return false; }
    let mut cs = piece.chars();
    let Some(first) = cs.next() else { return false };
    !(first.is_ascii_uppercase() && cs.all(|c| c.is_ascii_lowercase()))
}

/// A word that looks generated, given whether a singular secret name armed numbers.
fn generated(piece: &str, numbers: bool) -> bool {
    if piece.is_empty() { return false; }
    // A secret name is not itself a value (`password`, `passw0rd`). A value that
    // merely contains a name segment (`s3cr3t-pass`) still looks generated.
    if label_arms(piece).is_some() {
        let segments = piece.split(['_', '-']).filter(|s| !s.is_empty()).count();
        if segments <= 1 || !piece.chars().any(|c| c.is_ascii_digit()) { return false; }
    }
    let letters = piece.chars().any(|c| c.is_ascii_alphabetic());
    let digits = piece.chars().any(|c| c.is_ascii_digit());
    if letters && !digits && !piece.contains('_') {
        if piece.contains('-') && piece.split('-').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphabetic()) && !mixed_inner(p) && p.len() < 16) { return false; }
        if piece.chars().all(|c| c.is_ascii_alphabetic()) {
            if mixed_inner(piece) && piece.len() >= 8 { return true; }
            return piece.len() >= 16;
        }
    }
    if !letters && piece.chars().all(|c| c.is_ascii_digit() || c == ',') {
        return numbers && !piece.contains(',') && piece.len() >= 4;
    }
    let symbol = piece.chars().any(|c| "!@#$%^&*+=".contains(c));
    (letters && digits && piece.len() >= 4) || (letters && symbol && piece.len() >= 4) || (mixed_inner(piece) && piece.len() >= 8)
}

fn for_pieces(token: &str, mut f: impl FnMut(&str)) {
    let mut start = None;
    for (i, ch) in token.char_indices() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            if start.is_none() { start = Some(i); }
        } else if let Some(st) = start.take() {
            f(&token[st..i]);
        }
    }
    if let Some(st) = start { f(&token[st..]); }
}

fn value_is_secret(value: &str, numbers: bool) -> bool {
    let v = value.trim();
    if v.is_empty() || is_plain_shell(v) || is_path(v) { return false; }
    let mut any = false;
    for_pieces(v, |p| { if generated(p, numbers) { any = true; } });
    any
}
fn is_plain_shell(v: &str) -> bool {
    let t = v.trim_matches(|c| matches!(c, '"' | '\'' | '`'));
    let Some(rest) = t.strip_prefix('$') else { return false };
    if rest.starts_with('{') || rest.starts_with('(') { return true; }
    if rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_digit()) { return false; }
    let upper = rest.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    let lower = rest.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    upper || lower
}
fn is_path(token: &str) -> bool {
    let t = token.trim_matches(|c| matches!(c, '"' | '\'' | '`'));
    t.starts_with('/') || t.starts_with("~/") || t.starts_with("./") || t.starts_with("../")
}

fn peel_markers(v: &str) -> (&str, &str) {
    let mut i = 0;
    while i < v.len() {
        if v[i..].starts_with(IS) || v[i..].starts_with(IE) { i += IS.len(); continue; }
        let rest = &v[i..];
        let spaces = rest.chars().take_while(|c| *c == ' ').map(|c| c.len_utf8()).sum::<usize>();
        if spaces > 0 && (v[i + spaces..].starts_with(IS) || v[i + spaces..].starts_with(IE)) { i += spaces; continue; }
        break;
    }
    (&v[..i], &v[i..])
}

fn name_before(token: &str, eq: usize) -> Option<(usize, bool)> {
    let bytes = token.as_bytes();
    let mut j = eq;
    while j > 0 && matches!(bytes[j - 1], b'>' | b'"' | b'\'' | b'*' | b'`') { j -= 1; }
    let mut start = j;
    while start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || matches!(bytes[start - 1], b'_' | b'-')) { start -= 1; }
    if start == j { return None; }
    label_arms(&token[start..j]).map(|n| (start, n))
}

/// An assignment value joined by underscores (`password=HOST_CANARY`) is not a
/// plain word. The same shape in prose (`sort key: date_created`, `login_ok`)
/// is a name, so this applies only to the value after `=`.
fn underscore_value(value: &str) -> bool {
    let parts: Vec<&str> = value.split('_').filter(|s| !s.is_empty()).collect();
    parts.len() >= 2 && value.len() >= 8 && !value.contains('-') && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_alphabetic()))
}

fn replace_assignments(token: &str, numbers: bool) -> String {
    let mut out = String::with_capacity(token.len());
    let mut i = 0;
    while i < token.len() {
        let Some(rel) = token[i..].find('=') else { out.push_str(&token[i..]); break; };
        let eq = i + rel;
        if let Some((_, arms)) = name_before(token, eq) {
            let value_end = token[eq + 1..].find('&').map(|n| eq + 1 + n).unwrap_or(token.len());
            let value = &token[eq + 1..value_end];
            let (marks, rest) = peel_markers(value);
            let numbers = arms || numbers;
            if let Some((pre, core, post)) = split_wrap(rest) {
                if value_is_secret(core, numbers) || underscore_value(core) {
                    out.push_str(&token[i..eq + 1]);
                    out.push_str(marks);
                    out.push_str(pre);
                    out.push_str(S);
                    out.push_str(post);
                    i = value_end;
                    continue;
                }
            } else if value_is_secret(rest, numbers) || underscore_value(rest) {
                out.push_str(&token[i..eq + 1]);
                out.push_str(marks);
                out.push_str(S);
                i = value_end;
                continue;
            }
        }
        out.push_str(&token[i..eq + 1]);
        i = eq + 1;
    }
    out
}

fn split_wrap(value: &str) -> Option<(&str, &str, &str)> {
    const PAIRS: &[(&str, &str)] = &[
        ("```", "```"), ("\"\"\"", "\"\"\""), ("'''", "'''"), ("''", "''"), ("\"\"", "\"\""),
        ("`", "`"), ("\"", "\""), ("'", "'"), ("\u{201C}", "\u{201D}"), ("\u{2018}", "\u{2019}"),
    ];
    for (open, close) in PAIRS {
        if let Some(rest) = value.strip_prefix(open) {
            if let Some(core) = rest.strip_suffix(close) {
                if !core.is_empty() { return Some((*open, core, *close)); }
            }
        }
    }
    None
}

fn replace_pieces(token: &str, numbers: bool) -> String {
    if let Some(rest) = token.strip_prefix('$') {
        if !is_plain_shell(token) && value_is_secret(rest, numbers) { return S.to_owned(); }
    }
    let mut out = String::with_capacity(token.len());
    let mut last = 0;
    let mut start = None;
    for (i, ch) in token.char_indices() {
        let word = ch.is_ascii_alphanumeric() || ch == '_' || ch == '-';
        if word { if start.is_none() { start = Some(i); } }
        else if let Some(st) = start.take() {
            out.push_str(&token[last..st]);
            out.push_str(if generated(&token[st..i], numbers) { S } else { &token[st..i] });
            last = i;
        }
    }
    if let Some(st) = start {
        out.push_str(&token[last..st]);
        out.push_str(if generated(&token[st..], numbers) { S } else { &token[st..] });
    } else {
        out.push_str(&token[last..]);
    }
    out
}

fn at_boundary(s: &str, i: usize) -> bool {
    if i == 0 { return true; }
    match s[..i].chars().next_back() {
        Some(c) if c.is_whitespace() => true,
        Some(c) if "=:{[(,>".contains(c) => true,
        _ => false,
    }
}
fn opener_at(s: &str, i: usize) -> Option<(usize, &'static str)> {
    if !at_boundary(s, i) { return None; }
    let rest = &s[i..];
    if rest.starts_with("\"\"\"") { return Some((3, "\"\"\"")); }
    if rest.starts_with("'''") { return Some((3, "'''")); }
    if rest.starts_with("''") { return Some((2, "''")); }
    if rest.starts_with("\"\"") { return Some((2, "\"\"")); }
    if rest.starts_with('"') { return Some((1, "\"")); }
    if rest.starts_with('\'') { return Some((1, "'")); }
    if rest.starts_with('`') { return Some((1, "`")); }
    if rest.starts_with('\u{201C}') { return Some(('\u{201C}'.len_utf8(), "\u{201D}")); }
    if rest.starts_with('\u{2018}') { return Some(('\u{2018}'.len_utf8(), "\u{2019}")); }
    None
}
fn find_close(s: &str, from: usize, close: &'static str, absent: &mut Vec<&'static str>) -> Option<usize> {
    if absent.contains(&close) { return None; }
    let mut i = from;
    while i < s.len() {
        if close.starts_with('"') && s[i..].starts_with('\\') {
            i += 1;
            if i < s.len() { i += s[i..].chars().next().unwrap().len_utf8(); }
            continue;
        }
        if s[i..].starts_with(close) { return Some(i); }
        i += s[i..].chars().next().unwrap().len_utf8();
    }
    absent.push(close);
    None
}
fn redact_quotes(s: &str, numbers: bool) -> String {
    let mut out = String::with_capacity(s.len());
    let mut absent = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if let Some((olen, close)) = opener_at(s, i) {
            let body_start = i + olen;
            if let Some(end) = find_close(s, body_start, close, &mut absent) {
                let body = &s[body_start..end];
                let named = sentence_arms(body).0;
                let secret = !named && (value_is_secret(body, numbers) || (body.chars().any(char::is_whitespace) && body.chars().any(|c| c.is_ascii_digit())));
                if secret {
                    out.push_str(&s[i..body_start]);
                    out.push_str(S);
                    out.push_str(close);
                } else {
                    out.push_str(&s[i..end + close.len()]);
                }
                i = end + close.len();
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn map_tokens(s: &str, mut f: impl FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let ch = s[i..].chars().next().unwrap();
        if ch.is_whitespace() {
            let start = i;
            while i < s.len() && s[i..].chars().next().unwrap().is_whitespace() { i += s[i..].chars().next().unwrap().len_utf8(); }
            out.push_str(&s[start..i]);
        } else {
            let start = i;
            while i < s.len() && !s[i..].chars().next().unwrap().is_whitespace() { i += s[i..].chars().next().unwrap().len_utf8(); }
            out.push_str(&f(&s[start..i]));
        }
    }
    out
}

fn sentence_arms(s: &str) -> (bool, bool) {
    let mut pieces = Vec::new();
    map_tokens(s, |t| { for_pieces(t, |p| pieces.push(p.to_owned())); String::new() });
    let mut words = false;
    let mut numbers = false;
    for (i, piece) in pieces.iter().enumerate() {
        if let Some(mut n) = label_arms(piece) {
            if pieces.get(i + 1).is_some_and(|next| QUANTITY.contains(&next.to_ascii_lowercase().as_str())) { n = false; }
            words = true;
            numbers |= n;
        }
    }
    (words, numbers)
}

fn dot_in_number(s: &str, i: usize) -> bool {
    let prev = s[..i].chars().next_back();
    let next = s[i + 1..].chars().next();
    matches!((prev, next), (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit())
}
fn redact_sentence(sentence: &str, numbers: bool) -> String {
    let quoted = redact_quotes(sentence, numbers);
    map_tokens(&quoted, |tok| {
        if is_path(tok) { return tok.to_owned(); }
        replace_pieces(&replace_assignments(tok, numbers), numbers)
    })
}
fn redact_paragraph(para: &str) -> String {
    let mut out = String::with_capacity(para.len());
    let mut start = 0;
    let mut i = 0;
    while i < para.len() {
        let ch = para[i..].chars().next().unwrap();
        let n = ch.len_utf8();
        let boundary = i + n >= para.len() || para[i + n..].chars().next().unwrap().is_whitespace();
        let ends = matches!(ch, '.' | '!' | '?') && !dot_in_number(para, i) && boundary;
        i += n;
        if ends {
            let sentence = &para[start..i];
            let (armed, numbers) = sentence_arms(sentence);
            out.push_str(&if armed { redact_sentence(sentence, numbers) } else { sentence.to_owned() });
            start = i;
        }
    }
    if start < para.len() {
        let sentence = &para[start..];
        let (armed, numbers) = sentence_arms(sentence);
        out.push_str(&if armed { redact_sentence(sentence, numbers) } else { sentence.to_owned() });
    }
    out
}

fn ends_with_cue(para: &str) -> bool {
    let mut owned = String::new();
    map_tokens(para, |t| { for_pieces(t, |p| owned = p.to_owned()); String::new() });
    label_arms(&owned).is_some()
}

fn peek_redact(para: &str) -> Option<String> {
    let words: Vec<&str> = para.split_whitespace().filter(|w| { let t = w.trim_matches('`'); t != "```" && t != "~~~" && !t.is_empty() }).collect();
    if words.len() != 1 { return None; }
    let core = words[0].trim_matches(|c| matches!(c, '`' | '\'' | '"' | '\u{201C}' | '\u{201D}' | '\u{2018}' | '\u{2019}'));
    if !value_is_secret(core, true) { return None; }
    Some(map_tokens(para, |t| if t.contains(core) { replace_pieces(t, true) } else { t.to_owned() }))
}

fn redact_prose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut peek = false;
    loop {
        let (para, next) = match rest.find("\n\n") {
            Some(i) => (&rest[..i], &rest[i + 2..]),
            None => (rest, ""),
        };
        let processed = if peek { peek_redact(para).unwrap_or_else(|| redact_paragraph(para)) } else { redact_paragraph(para) };
        peek = ends_with_cue(para);
        out.push_str(&processed);
        if next.is_empty() && !rest.contains("\n\n") { break; }
        out.push_str("\n\n");
        if next.is_empty() { break; }
        rest = next;
    }
    out
}

/// Invisible formatting characters that could split a key so the rules miss it.
fn invisible(c: char) -> bool {
    matches!(c, '\u{034F}' | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{00AD}' | '\u{FE00}'..='\u{FE0F}' | '\u{E0000}'..='\u{E007F}' | '\u{115F}' | '\u{1160}' | '\u{3164}' | '\u{FFA0}')
}

/// The publishable form of `input`, cut to `limit` characters, or None when
/// nothing is left. Control characters other than line breaks and tabs are
/// dropped so the published text stays plain text.
pub fn public_text(input: &str, limit: usize) -> Option<String> {
    static EMPTY: LazyLock<HashSet<String>> = LazyLock::new(HashSet::new);
    let own = OWN_EMAILS.get().unwrap_or(&EMPTY);
    let clean: String = input.chars().filter(|&c| !invisible(c) && (!c.is_control() || matches!(c, '\n' | '\r' | '\t'))).collect();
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
    use std::collections::HashSet;
    fn own() -> HashSet<String> { ["owner@example.org".to_owned()].into_iter().collect() }
    fn clean(s: &str) -> String { redact(s, &own()) }

    #[test] fn one_rule_narrated_password_is_redacted_and_plain_auth_prose_is_not() {
        assert_eq!(clean("the password I used was Hunter2xyz"), format!("the password I used was {SECRET}"));
        assert_eq!(clean("Hunter2xyz is my password"), format!("{SECRET} is my password"));
        assert_eq!(clean("Auth: login flow now uses sessions"), "Auth: login flow now uses sessions");
        // A plain letter word is never the secret, in either direction.
        assert_eq!(clean("the password is letmein"), "the password is letmein");
        assert_eq!(clean("the password is correct horse battery staple"), "the password is correct horse battery staple");
    }

    #[test] fn a_planted_fake_key_is_redacted() {
        let key = "sk-ant-api03-FAKEplantedKEY0123456789";
        let out = clean(&format!("planted {key} in the reply"));
        assert!(!out.contains("FAKEplanted") && !out.contains("sk-ant"), "{out}");
        assert_eq!(out, format!("planted {SECRET} in the reply"));
    }

    #[test] fn passwords_are_redacted_and_the_text_around_them_kept() {
        for (input, gone) in [
            ("I set password=hunter22 on the test box.", "hunter22"),
            ("DB_PASSWORD: Tr0ub4dor&3 is in the env file", "Tr0ub4dor&3"),
            ("{\"password\": \"s3cr3t-pass\"}", "s3cr3t-pass"),
            ("the root password is Qx7-v9!m2", "Qx7-v9!m2"),
            ("mysql --password hunter22 -h db", "hunter22"),
            ("connect to postgres://app:pa55w0rd@db.example.net/app", "pa55w0rd"),
        ] {
            let out = clean(input);
            assert!(!out.contains(gone), "{gone} leaked: {out}");
            assert!(out.contains(SECRET), "{out}");
        }
        assert_eq!(clean("I set password=hunter22 on the test box."), format!("I set password={SECRET} on the test box."));
        // Ordinary words after a secret name stay. A passphrase of real words is published.
        assert_eq!(clean("passphrase = correct horse"), "passphrase = correct horse");
    }

    #[test] fn api_keys_and_tokens_are_redacted() {
        for key in [
            "sk-ant-api03-FAKEfakeFAKEfake0123456789", "sk-proj-abcDEF123456", "sk-abc123",
            "sk_live_51FakeFakeFake0000", "ghp_FAKE0123456789abcdefFAKE0123456789", "github_pat_11FAKE0000_abcdefghij",
            "gho_canary123", "glpat-FAKEfake12345678", "xoxb-1234-5678-FAKEfake", "AKIAIOSFODNN7EXAMPLE",
            "AIzaSyFAKEfakeFAKEfakeFAKEfakeFAKE123", "hf_FAKEfakeFAKEfakeFAKEfake12", "tskey-auth-kFAKE12CNTRL-FAKE",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.abcd",
        ] {
            let out = clean(&format!("use {key} for the call"));
            assert_eq!(out, format!("use {SECRET} for the call"), "{key}");
        }
        for (input, gone) in [
            ("Authorization: Bearer abcdef123456", "abcdef123456"),
            ("curl -H 'Authorization: Basic dXNlcjpwYXNz' x", "dXNlcjpwYXNz"),
            ("GITHUB_TOKEN=abc123 make publish", "abc123"),
            ("client_secret: 9f8e7d6c5b", "9f8e7d6c5b"),
            ("tool --api-key=abcdef1234567890 --verbose", "abcdef1234567890"),
            ("example --api-key 'abcdef1234567890'", "abcdef1234567890"),
            ("https://example.com/cb?state=1&access_token=QWERTY123&x=2", "QWERTY123"),
            ("unlabeled key Zx9Qw3Er7Ty1Ui5Op2As8Df4Gh6Jk0Lz", "Zx9Qw3Er7Ty1Ui5Op2As8Df4Gh6Jk0Lz"),
        ] {
            let out = clean(input);
            assert!(!out.contains(gone), "{gone} leaked: {out}");
            assert!(out.contains(SECRET), "{out}");
        }
        // Hyphenated ordinary words are not a generated value.
        assert_eq!(clean("export OPENAI_API_KEY=whatever-it-is"), "export OPENAI_API_KEY=whatever-it-is");
    }

    #[test] fn private_keys_are_redacted_whole() {
        let body = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC7\nFAKEFAKEFAKE\n";
        for kind in ["PRIVATE KEY", "RSA PRIVATE KEY", "OPENSSH PRIVATE KEY", "EC PRIVATE KEY", "PGP PRIVATE KEY BLOCK"] {
            let pem = format!("before\n-----BEGIN {kind}-----\n{body}-----END {kind}-----\nafter");
            assert_eq!(clean(&pem), format!("before\n{SECRET}\nafter"), "{kind}");
        }
        let cut = format!("here it is:\n-----BEGIN OPENSSH PRIVATE KEY-----\n{body}");
        assert_eq!(clean(&cut), format!("here it is:\n{SECRET}"));
        // A public key line is not a private key block (its base64 part may still look random).
        let public = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJLROhIt6BJHgxZ65ufM0FTVr1n5rNiHcWfDqh8 me";
        assert!(clean(public).starts_with("ssh-ed25519 "));
    }

    #[test] fn other_peoples_emails_are_redacted_the_owners_are_kept() {
        let out = clean("I wrote to first.last+tag@example.ac.uk and copied Owner@Example.org.");
        assert_eq!(out, format!("I wrote to {EMAIL} and copied Owner@Example.org."));
        let out = redact("mail owner@example.org", &HashSet::new());
        assert_eq!(out, format!("mail {EMAIL}"), "with no own list every address is withheld");
    }

    #[test] fn nothing_else_is_filtered() {
        for keep in [
            "Read /home/person/notes.md and ~/handoffs/BOARD.md on spark-b87b.local",
            "ssh hub at 100.64.0.3 or 192.168.1.4 or [fd00::1]:8080",
            "Merged aien-dev/aien-math#12 and omega-learn into main",
            "commit 657e670086659a07d6e5ce28a407831174be5c02 sha256 9dbb932f967946df731375159545401d011c6c051fbed4c8d1b83c6bb4fbd0dd",
            "hello <system-reminder>text</system-reminder> and omp://session/x",
            "The model used 400 tokens and a key frame at 12:30:45 in std::vec",
            "the password is required.",
            "Bearer of bad news",
            "basic configuration works; run example --output public/report.txt",
            "I read it with atlas-vault get ZENODO_TOKEN",
            "Drake said: please put this on the website — all of it.",
            "https://interplane.io/drakestapleton/aienos.com/blob/main/README.md?plain=1",
            "a_very_long_identifier_name_without_digits_at_all_here",
        ] {
            assert_eq!(clean(keep), keep, "changed");
        }
    }

    #[test] fn redaction_runs_before_truncation() {
        // The cut lands five characters into a key that is recognised only in
        // full: cutting first would publish "ghp_FAKE0".
        let input = "token ghp_FAKE0123456789abcdefFAKE0123456789 end";
        let limit = "token ghp_FAKE0".chars().count();
        let out = public_text(input, limit).unwrap();
        assert!(!out.contains("ghp_"), "{out}");
        // The cut falls inside the marker, so it moves before it: no broken marker.
        assert_eq!(out, "token");
    }

    #[test] fn review_1_leaks_are_closed() {
        for (input, expect) in [
            ("the password is correcthorsebatterystaple", format!("the password is {SECRET}")),
            ("password=abc;def123 x", format!("password={SECRET} x")),
            ("password=[hunter2]", format!("password={SECRET}")),
            ("key AGE-SECRET-KEY-1QYQSZQGPQYQSZQGPQYQSZQGPQYQSZQGPQYQSZQGPQYQSZQGPQYQS ok", format!("key {SECRET} ok")),
            ("post to https://hooks.slack.com/services/T000/B000/XXXXXXXX now", format!("post to https://hooks.slack.com/services/{SECRET} now")),
            ("api key: Zx9Qw3Er7Ty1", format!("api key: {SECRET}")),
            ("PASS=Hunter2xyz", format!("PASS={SECRET}")),
            ("pw=Hunter2xyz", format!("pw={SECRET}")),
            ("mail bob@example.com_backup and bob@example.com123", format!("mail {EMAIL}_backup and {EMAIL}123")),
            ("ghp_\u{200B}FAKE0123", SECRET.to_owned()),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        for keep in [
            "{\"password\": \"letmein\"}", "password: letmein",
            "{\"password\": \"correct horse battery\"}",
            "DB_PASSWORD=\"correct horse\" next",
            "mysql --password \"correct horse\" -h db",
        ] {
            assert_eq!(public_text(keep, 4000).unwrap(), keep, "{keep}");
        }
    }

    #[test] fn review_1_over_filtering_is_gone() {
        for keep in [
            "Use bearer tokens for auth; Basic Configuration done",
            "https://example.com/?author=drake&design=blue&keyword=rust",
            "token_count: 1234, max_token=400, session_id=abc-123",
            "pwd: /home/x and sk-learning",
            "Tests pass: 33/33 and pw: none",
        ] {
            assert_eq!(clean(keep), keep, "changed");
        }
    }

    #[test] fn review_2_leaks_are_closed() {
        for (input, expect) in [
            ("the password is `hunter2`", format!("the password is `{SECRET}`")),
            ("password: `Hunter2xyz` ok", format!("password: `{SECRET}` ok")),
            ("password=`hunter2`", format!("password=`{SECRET}`")),
            ("'password' => 'hunter2'", format!("'password' => '{SECRET}'")),
            ("password => hunter2", format!("password => {SECRET}")),
            ("PGPASSWORD=hunter2 psql", format!("PGPASSWORD={SECRET} psql")),
            ("MYSQL_PWD=hunter2", format!("MYSQL_PWD={SECRET}")),
            ("pwd=Hunter2xyz", format!("pwd={SECRET}")),
            ("MINIO_SECRET_KEY=hunter2abc", format!("MINIO_SECRET_KEY={SECRET}")),
            ("MINIO_ROOT_PASSWORD=hunter2abc", format!("MINIO_ROOT_PASSWORD={SECRET}")),
            ("MAXMIND_LICENSE_KEY=abcdef123", format!("MAXMIND_LICENSE_KEY={SECRET}")),
            ("redis://:p4ssw0rd@host:6379", format!("redis://:{SECRET}@host:6379")),
            ("postgres://app:hun@ter2@db/app", format!("postgres://app:{SECRET}@db/app")),
            ("Authorization: token abcdef123456", format!("Authorization: token {SECRET}")),
            ("token=482913", format!("token={SECRET}")),
            ("write to ünïcode@example.com", format!("write to {EMAIL}")),
            ("PuTTY-User-Key-File-3: ssh-ed25519\nPrivate-Lines: 1\nAAAAIFAKE\nPrivate-MAC: 0123abcd\nafter", format!("{SECRET}\nafter")),
            ("pa\u{34f}ssword=hunter2", format!("password={SECRET}")),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
    }

    #[test] fn review_2_over_filtering_is_gone() {
        for keep in [
            "/home/drakestapleton/workspace/swarm09/Crates/HiveFeed2",
            "TestVerifyHive2026FeedPublicationFiltersRedactionAgain",
            "integrity sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=",
            "push to git@interplane.io:drake/repo",
            "Released basic 2026-11-14 build and a basic HTTP/2 server",
            "token_count=12",
        ] {
            assert_eq!(clean(keep), keep, "changed");
        }
    }

    #[test] fn review_3_whole_values_are_withheld() {
        for (input, expect) in [
            ("the password is: hunter2", format!("the password is: {SECRET}")),
            ("SENDGRID_KEY=xyz123abcdef", format!("SENDGRID_KEY={SECRET}")),
            ("KEY=abc123def456", format!("KEY={SECRET}")),
            ("AUTH=abcdef123456", format!("AUTH={SECRET}")),
            ("the key is Zx9Qw3Er7Ty1", format!("the key is {SECRET}")),
            ("github_token_file=hunter2xyz", format!("github_token_file={SECRET}")),
            ("aws secret wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY end", format!("aws secret {SECRET} end")),
            ("passwords: hunter2", format!("passwords: {SECRET}")),
            ("api_keys: abc123def", format!("api_keys: {SECRET}")),
            ("tokens=abc123def", format!("tokens={SECRET}")),
            ("I set the password to hunter2", format!("I set the password to {SECRET}")),
            ("password is set to hunter2", format!("password is set to {SECRET}")),
            ("the new password is now Hunter2xyz", format!("the new password is now {SECRET}")),
            ("Cookie: sessionid=abcdef123456xyz", format!("Cookie: sessionid={SECRET}")),
            ("token: 123456", format!("token: {SECRET}")),
            (r#"{"password":"ab\"cd9xyz"}"#, format!(r#"{{"password":"{SECRET}"}}"#)),
            ("sk-\u{FE0F}abc123", SECRET.to_owned()),
            ("ghp_\u{E0020}FAKE0123", SECRET.to_owned()),
        ] {
            let out = public_text(input, 4000).unwrap();
            assert_eq!(out, expect, "{input}");
        }
    }

    #[test] fn review_3_over_filtering_is_gone() {
        for keep in [
            "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>",
            "export GH_TOKEN=$(cat x) and API_KEY=$OPENAI_API_KEY",
            "the key to success is tests; auth as admin",
        ] {
            assert_eq!(clean(keep), keep, "changed");
        }
        assert_eq!(clean("jane@corp.internal wrote"), format!("{EMAIL} wrote"));
    }

    #[test] fn review_4_leaks_are_closed() {
        for (input, expect) in [
            ("password=$up3rS3cret!", format!("password={SECRET}")),
            ("password: $ecretP4ss", format!("password: {SECRET}")),
            ("The password is:\n```\nhunter2\n```", format!("The password is:\n```\n{SECRET}\n```")),
            ("password:\n  hunter2\nnext", format!("password:\n  {SECRET}\nnext")),
            ("| password | hunter2 |", format!("| password | {SECRET} |")),
            ("the password hunter2", format!("the password {SECRET}")),
            ("password was hunter2", format!("password was {SECRET}")),
            ("Password - hunter2", format!("Password - {SECRET}")),
            ("password -> hunter2", format!("password -> {SECRET}")),
            ("api key 3f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c", format!("api key {SECRET}")),
            ("Bearer: abcdef123456", format!("Bearer: {SECRET}")),
            ("token abcdef123456789", format!("token {SECRET}")),
            ("PW: hunter2", format!("PW: {SECRET}")),
            ("sk-abcdefghijklmnopqrstuvwx", SECRET.to_owned()),
            ("jane.noreply@gmail.com git@gmail.com jane@corp.local", format!("{EMAIL} {EMAIL} {EMAIL}")),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
    }

    #[test] fn review_4_prose_is_left_alone() {
        for keep in [
            "The key is to run tests first.",
            "The secret is to keep it small.",
            "the API key is stored in the vault",
            "the token is valid until Friday",
            "the password is correct",
            "auth is broken on staging",
            "use the token as a bearer header",
            "send the token to the server",
            "change the password to something stronger",
            "Auth: done",
            "Password:\n\nNext paragraph about tests.",
            "export TOKEN=$GH_TOKEN",
        ] {
            assert_eq!(clean(keep), keep, "changed");
        }
    }

    #[test] fn review_5_leaks_are_closed() {
        for (input, expect) in [
            ("password:\r\n  hunter2", format!("password:\n  {SECRET}")),
            ("The password is:\r\n```\r\nhunter2\r\n```", format!("The password is:\n```\n{SECRET}\n```")),
            ("<password>hunter2</password>", format!("<password>{SECRET}</password>")),
            ("password：hunter2", format!("password：{SECRET}")),
            ("ed25519 private key bytes: 9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60", format!("{SECRET} private key bytes: {SECRET}")),
            ("seed phrase: abandon abandon hunter2 about", format!("seed phrase: abandon abandon {SECRET} about")),
            ("nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5", SECRET.to_owned()),
            ("ali\u{2024}ce@example.com", EMAIL.to_owned()),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        for keep in ["the password is letmein", "the password is hunter.", "the api key is abcdefgh", "token is abcdefgh", "seed phrase: abandon abandon abandon about", "mnemonic: zoo zoo zoo wrong"] {
            assert_eq!(public_text(keep, 4000).unwrap(), keep, "{keep}");
        }
    }

    #[test] fn review_5_over_filtering_is_gone() {
        for keep in [
            "primary key: id", "foreign key: user_id", "primary_key=user_id", "sort key: date_created",
            "cache key: v2:/home", "Press key: Enter", "Tokens: 1234", "tokens: 1,234", "input_tokens: 1234",
            "prompt_tokens=50", "auth=on", "Merged branch feature/AddHiveFeed2026PublicRepliesV2Final",
            "The filter prints [secret withheld] in place of the value.", "[email withheld] wrote",
            "the token is generated per request.", "the password is stored.", "the key is clarity of thought",
            "token count: 1234", "owner+hive@example.org",
        ] {
            assert_eq!(clean(keep), keep, "changed");
        }
        assert_eq!(clean("/home/x/workspace/Swarm09AbCdEfGhIjKlMnOp/notes"), format!("/home/x/workspace/{SECRET}/notes"));
        // The activity line is filtered once, so its marker is not read again.
        assert_eq!(public_text("bash: rotate the token abc123x", 180).unwrap(), format!("bash: rotate the token {SECRET}"));
    }

    #[test] fn review_6_leaks_are_closed() {
        for (input, expect) in [
            ("The token for cortex is c0rt3xT0k3n", format!("The token for cortex is {SECRET}")),
            ("the password for root is hunter2", format!("the password for root is {SECRET}")),
            ("password for root = hunter2", format!("password for root = {SECRET}")),
            ("token for cortex: abc123xyz", format!("token for cortex: {SECRET}")),
            ("The admin pw for the box: Tr0ub4dor", format!("The admin pw for the box: {SECRET}")),
            ("password (root): hunter2", format!("password (root): {SECRET}")),
            ("key-3f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c", SECRET.to_owned()),
            ("alice\u{FF20}example.com", EMAIL.to_owned()),
            ("-H \"X-API-Key: abcdef123456\"", format!("-H \"X-API-Key: {SECRET}\"")),
            ("htpasswd -b file user hunter2", format!("htpasswd -b file user {SECRET}")),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        for keep in ["Keys: 3", "the token for this run is fine", "the password for the box is stored in the vault", "a key (the big one) opens it", "curl -u admin http://x", "keys for the test are listed below", "password is 'correct horse'", "the key is \"correct horse battery\"", "set the password to \"correct horse\"", "curl -u admin:hunter2 http://x", "curl --user admin:hunter2 http://x", "mysql -phunter2 -u root", "sshpass -p hunter2 ssh x"] {
            assert_eq!(clean(keep), keep, "changed");
        }
    }

    #[test] fn review_7_leaks_are_closed() {
        for (input, expect) in [
            ("password: |\n  hunter2xyz\nnext: 1", format!("password: |\n  {SECRET}\nnext: 1")),
            ("token: >-\n  hunter2\n\nafter", format!("token: >-\n  {SECRET}\n\nafter")),
            ("Here is the password:\nHunter2xyz", format!("Here is the password:\n{SECRET}")),
            ("password:\nhunter2", format!("password:\n{SECRET}")),
            ("password: [secret withheld] hunter2xyz", format!("password: {SECRET} {SECRET}")),
            ("API_KEY=[secret withheld]Abc123xyz", format!("API_KEY={SECRET}{SECRET}")),
            ("the password is [email withheld] hunter2", format!("the password is {EMAIL} {SECRET}")),
            ("password: ```Hunter2xyz```", format!("password: ```{SECRET}```")),
            ("bob%40example.com", EMAIL.to_owned()),
            ("clone git@interplane.io:drake/x", "clone git@interplane.io:drake/x".to_owned()),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        for keep in ["Token: see the docs above", "Password:\n\nNext paragraph about tests.", "keys:\n- a\n- b"] {
            assert_eq!(clean(keep), keep, "changed");
        }
        // A spaced value runs to the end of the line: a sentence end inside a passphrase must not publish its tail.
        assert_eq!(clean("Password: hunter2. Everything else here is fine."), format!("Password: {SECRET}. Everything else here is fine."));
        assert_eq!(clean("token: >-\n  abc\n  def\n\nafter"), "token: >-\n  abc\n  def\n\nafter");
        // The cut never splits a marker.
        assert_eq!(public_text("password: hunter2", 12).unwrap(), "password:");
        assert_eq!(cut(&format!("ab {SECRET}"), 50), format!("ab {SECRET}"));
    }

    #[test] fn review_8_leaks_are_closed() {
        // A megabyte of markers after one label: no recursion per marker, so no stack overflow.
        let many = format!("password: {}", "[secret withheld] ".repeat(60_000));
        let stack = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || clean(&many).len()).unwrap().join();
        assert!(stack.is_ok(), "redact overflowed a 256 KiB stack on 60,000 markers");
        for (input, expect) in [
            ("**Password**: hunter2", format!("**Password**: {SECRET}")),
            ("**Password:** hunter2", format!("**Password:** {SECRET}")),
            ("**API key**: abc123xyz", format!("**API key**: {SECRET}")),
            ("Here is the password:\n\nHunter2xyz", format!("Here is the password:\n\n{SECRET}")),
            ("Here is the password:\n\n`Hunter2xyz`", format!("Here is the password:\n\n`{SECRET}`")),
            ("Passcode: 482913", format!("Passcode: {SECRET}")),
            ("<td>password</td><td>hunter2</td>", format!("<td>password</td><td>{SECRET}</td>")),
            ("Mail me at git@alice.com: thanks", format!("Mail me at {EMAIL}: thanks")),
            ("12345+alice@users.noreply.github.com", EMAIL.to_owned()),
            ("o'brien@example.com", EMAIL.to_owned()),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        for keep in ["curl -u 'admin:hunter 2' x", "curl -uadmin:hunter2 x", "redis-cli -a hunter2 ping", "password: hu. Nter2"] {
            assert_eq!(public_text(keep, 4000).unwrap(), keep, "{keep}");
        }
    }

    #[test] fn review_9_leaks_are_closed() {
        for (input, expect) in [
            ("password=“hunter 22”", format!("password=“{SECRET}”")),
            ("the credentials are admin/hunter2", format!("the credentials are admin/{SECRET}")),
            ("Authorization: Bearer abcdefghijklmnop", format!("Authorization: Bearer {SECRET}")),
            ("bearer AbcdefghijklmnopQRS", format!("bearer {SECRET}")),
            ("password:\u{00A0}hunter2", format!("password: {SECRET}")),
            ("the passwords were Hunter2xyz", format!("the passwords were {SECRET}")),
            ("API key – abc123def456", format!("API key – {SECRET}")),
            ("{\"pass\":\"hunter22\"}", format!("{{\"pass\":\"{SECRET}\"}}")),
            ("whsec_abcdefABCDEF012345", SECRET.to_owned()),
            ("GOCSPX-abcdefABCDEF012345", SECRET.to_owned()),
            ("glsa_abcdefABCDEF012345_x", SECRET.to_owned()),
            ("ya29.a0AfH6SMBabcdefghijklmn", SECRET.to_owned()),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        assert_eq!(clean("I set password=[secret withheld] on the test box."), "I set password=[secret withheld] on the test box.");
        for keep in ["SSH key: ~/.ssh/id_ed25519", "bearer tokens are short-lived", "Tests pass: 33/33", "the key is ‘correct horse’"] {
            assert_eq!(clean(keep), keep, "changed");
        }
    }

    #[test] fn review_11_leaks_are_closed() {
        let hex32 = "0123456789abcdef0123456789abcdef";
        for input in [
            format!("shpat_{hex32}"), format!("shpss_{hex32}"), format!("dapi{hex32}"),
            format!("ntn_{}", "A1b2".repeat(11)), format!("r8_{}", "A1b2".repeat(9)),
            format!("glc_{}", "A1b2".repeat(6)), format!("sq0atp-{}", "A1b2".repeat(6)),
            format!("sq0csp-{}", "A1b2".repeat(6)), format!("EAA{}", "A1b2".repeat(6)),
        ] {
            assert_eq!(public_text(&format!("use {input} now"), 4000).unwrap(), format!("use {SECRET} now"), "{input}");
        }
        for (input, expect) in [
            ("PSK: hunter22", format!("PSK: {SECRET}")),
            ("passw0rd: hunter22", format!("passw0rd: {SECRET}")),
            ("p4ssword: hunter22", format!("p4ssword: {SECRET}")),
            ("pass phrase: hunter22", format!("pass phrase: {SECRET}")),
            ("-----BEGIN  RSA  PRIVATE KEY-----\nMIIEabc\n-----END  RSA  PRIVATE KEY-----", SECRET.to_string()),
            ("BEGIN PRIVATE KEY\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASC\nAAAABBBBCCCCDDDD\nafter", format!("{SECRET}after")),
            ("x\u{1}S\u{1}y", "xSy".to_string()),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        // A Markdown table header names columns and holds no value; the rows below still do.
        let table = "| Key | Value |\n|---|---|\n| password | hunter22 |";
        assert_eq!(public_text(table, 4000).unwrap(), format!("| Key | Value |\n|---|---|\n| password | {SECRET} |"));
    }

    #[test] fn review_12_leaks_are_closed() {
        let discord = "MTk4NjIyNDgzNDcxOTI1MjQ4.Cl2FMQ.ZnCjm1XVW7vRze4b7Cq4se7kKWs";
        assert_eq!(public_text(&format!("use {discord} for the bot"), 4000).unwrap(), format!("use {SECRET} for the bot"));
        for kept in [
            "Changed `auth::login` and `keys::rotate` in src/lib.rs",
            "test auth::tests::login_ok ... ok",
            "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK is the signer",
            "www.example.com and TestVerifyHive2026Feed.methodName.anotherLongIdentifier",
            "the password is \u{201C}unclosed and the token is \u{201C}also",
        ] {
            let out = public_text(kept, 4000).unwrap();
            assert!(!out.contains(SECRET) || kept.starts_with("did:"), "{kept} -> {out}");
        }
        // did:key keeps its prose; the random-looking fingerprint itself is a documented withhold.
        assert!(public_text("did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK is the signer", 4000).unwrap().ends_with(" is the signer"));
        assert_eq!(public_text("the password is \u{201C}hunter22\u{201D}", 4000).unwrap(), format!("the password is \u{201C}{SECRET}\u{201D}"));
    }

    #[test] fn review_10_leaks_are_closed() {
        for (input, expect) in [
            (r#"{\"password\":\"hunter22\"}"#, format!(r#"{{\"password\":\"{SECRET}\"}}"#)),
            (r#"{\"api_key\": \"sk_abc123\"}"#, format!(r#"{{\"api_key\": \"{SECRET}\"}}"#)),
            (r#"PASSWORD = """hunter22""""#, format!(r#"PASSWORD = """{SECRET}""""#)),
            ("password = ''hunter22''", format!("password = ''{SECRET}''")),
            ("Authorization: Bearer abcdef123456", format!("Authorization: Bearer {SECRET}")),
            ("OTP: 123456", format!("OTP: {SECRET}")),
            ("2FA code 123456", format!("2FA code {SECRET}")),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        // A marker another rule just wrote ends that value: the host and the other parameters publish.
        assert_eq!(clean("https://example.com/?api_key=abc&x=1"), "https://example.com/?api_key=abc&x=1");
        assert_eq!(clean("https://example.com/?api_key=abc123&x=1"), format!("https://example.com/?api_key={SECRET}&x=1"));
        for keep in ["Authorization: Bearer abc", "docker login -p s3cret registry.example", "the mnemonic is abandon ability able about"] {
            assert_eq!(clean(keep), keep, "{keep}");
        }
        assert_eq!(clean("git clone https://x-access-token:abcd1234@github.com/x"), format!("git clone https://x-access-token:{SECRET}@github.com/x"));
        assert_eq!(clean("password:\n```\nhunter22\n```"), format!("password:\n```\n{SECRET}\n```"));
        // The operator's own address in encoded forms.
        assert_eq!(clean("owner%40example.org and owner\u{FF20}example.org"), "owner%40example.org and owner\u{FF20}example.org");
        assert_eq!(clean("the mnemonic is stored offline"), "the mnemonic is stored offline");
    }

    /// Alarm, not a cap: the filter must stay linear in the length of the text.
    /// The old per-label line scan was quadratic (1 MiB of "token: $x " took
    /// 2.2 s, review 4). Eight times the input must not take more than about
    /// eight times as long; the ratio allows 40 so a busy machine does not trip it.
    #[test] fn many_labels_on_one_line_stay_fast() {
        for shape in ["token: $x ", "--token --x ", "password: \"a\" ", "the key is to ", "token for a b c d e f ", "mysql -p ", "password: [secret withheld] ", "token: see x ", "Token: check it ", "token: done ", "tokens: 12 ", "password: ``` ", "the key is \"a ", "password:\n\nnot a secret here\n", "PASSWORD=a ", "the keys are x ", "password = '' ", "password = \"\"\" ", "the mnemonic is a b ", "the password is \u{201C}x ", "the password is \u{2018}x ", "abcdefghijklmnopqrstu1.abcd.abcdefghijklmnopqrstu "] {
            let time = |bytes: usize| { let line = shape.repeat(bytes / shape.len()); let start = std::time::Instant::now(); let _ = clean(&line); start.elapsed() };
            let small = time(65_536);
            let big = time(524_288);
            assert!(big < small * 40 + std::time::Duration::from_millis(50), "{shape:?}: 64 KiB took {small:?}, 512 KiB took {big:?}");
        }
        assert_eq!(clean(&"token: $x ".repeat(1000)), "token: $x ".repeat(1000));
    }

    #[test] fn control_characters_are_dropped_not_the_reply() {
        assert_eq!(public_text("ok\u{1b}[31m red\u{0} done\n", 4000).as_deref(), Some("ok[31m red done"));
        assert!(public_text("   ", 4000).is_none());
    }
}
