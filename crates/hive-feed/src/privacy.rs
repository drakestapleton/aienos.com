//! The one publication filter for every string the feed publishes.
//!
//! Drake, 2026-11-14: "everything I am doing is public. So I really have nothing
//! to hide." Agent replies are public. This filter is the single safety net: it
//! redacts passwords, API keys, private keys, tokens and other people's email
//! addresses, and nothing else. Redaction replaces the secret in place; the rest
//! of the text is published as written. Paths, hosts, addresses, repository names
//! and quoted text are not filtered.
//!
//! The whole input is redacted before it is cut to the display bound, so a secret
//! that crosses the bound cannot leak a prefix.
use regex::{Captures, Regex};
use std::collections::HashSet;
use std::sync::{LazyLock, OnceLock};

pub const SECRET: &str = "[secret withheld]";
pub const EMAIL: &str = "[email withheld]";
/// Internal stand-ins while rules run, so a later rule never re-reads a marker
/// as a value. Control characters are removed from the input first, so these
/// cannot occur in it.
const S: &str = "\u{1}S\u{1}";
const E: &str = "\u{1}E\u{1}";

/// A secret label: password, api key, token and their compound names
/// (DB_PASSWORD, github-token, client_secret, "api key", ...).
const NAME: &str = r"(?:[a-z0-9]+[_-])*(?:[a-z0-9]*password|[a-z0-9]*passwd|passphrase|pass|pwd|pw|secret|api[_ -]?key|apikey|private[_ -]?key|access[_ -]?key|secret[_ -]?key|signing[_ -]?key|licen[cs]e[_ -]?key|master[_ -]?key|encryption[_ -]?key|deploy[_ -]?key|webhook[_ -]?secret|access[_ -]?token|auth[_ -]?token|refresh[_ -]?token|id[_-]?token|bearer[_-]?token|token|client[_ -]?secret|session[_-]?(?:key|token|secret)|credentials?|cookie)(?:[_-][a-z0-9]+)*";
/// A value: a quoted string to its closing quote, or one unquoted run.
const VALUE: &str = r#"(?:"([^"\n\x01]*)"|'([^'\n\x01]*)'|`([^`\n\x01]*)`|([^\s"'`\x01]+))"#;

/// Lower-case words that follow "password:" or "the password is" in prose.
/// Any other value after `:` or `is` is withheld; after `=` every value is.
const PROSE: &[&str] = &["required", "set", "needed", "missing", "empty", "invalid", "wrong", "incorrect", "expired", "below", "above", "here", "there", "the", "a", "an", "not", "still", "now", "in", "on", "stored", "rotated", "see", "ok", "fine", "same", "different", "unknown", "gone", "changed", "valid", "available", "unavailable", "configured", "also", "only", "too", "of", "for", "used", "saved", "hidden", "withheld", "redacted", "none", "null", "unset", "removed", "revoked", "correct", "accepted", "rejected", "ignored", "optional", "present", "absent", "out", "managed", "handled", "generated", "kept", "never", "always", "what", "which", "where", "how", "that", "this", "it", "your", "my", "our", "their", "his", "her", "being"];
/// Label suffixes that name a quantity, not a secret (token_count, max_token).
const COUNTS: &[&str] = &["count", "counts", "limit", "limits", "usage", "budget", "len", "length", "size", "type", "kind", "name", "names", "file", "path", "url", "ttl", "expiry", "expires"];

struct Rules { private_key: Regex, prefixed: Regex, jwt: Regex, webhook: Regex, auth_header: Regex, assignment: Regex, flag: Regex, userinfo: Regex, query: Regex, long_token: Regex, email: Regex }
static RULES: LazyLock<Rules> = LazyLock::new(|| Rules {
    // PEM, OpenSSH and PGP private key blocks, body included. An unterminated
    // block is withheld to the end of the text.
    private_key: Regex::new(r"(?s)-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----.*?(?:-----END (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----|\z)|PuTTY-User-Key-File-\d+:.*?(?:Private-MAC:[ \t]*\S+|\z)").unwrap(),
    // Keys and tokens whose issuer gives them a fixed prefix.
    prefixed: Regex::new(r"\b(?:sk-[A-Za-z0-9_-]{6,}|sk_(?:live|test)_[A-Za-z0-9]{8,}|rk_(?:live|test)_[A-Za-z0-9]{8,}|gh[pousr]_[A-Za-z0-9]{8,}|github_pat_[A-Za-z0-9_]{8,}|glpat-[A-Za-z0-9_-]{8,}|xox[abposr]-[A-Za-z0-9-]{8,}|xapp-[A-Za-z0-9-]{8,}|(?:AKIA|ASIA)[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{30,}|hf_[A-Za-z0-9]{20,}|npm_[A-Za-z0-9]{20,}|pypi-[A-Za-z0-9_-]{20,}|tskey-[A-Za-z0-9-]{8,}|dop_v1_[a-f0-9]{20,}|SG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}|AGE-SECRET-KEY-1[0-9A-Z]{20,})").unwrap(),
    // JSON web tokens: three base64url parts, the first a JSON object.
    jwt: Regex::new(r"\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*").unwrap(),
    // Webhook URLs carry their secret in the path.
    webhook: Regex::new(r"(?i)\b(https://(?:hooks\.slack\.com/services|(?:discord|discordapp)\.com/api/webhooks)/)[^\s<>]+").unwrap(),
    // Authorization: Bearer <token> / Basic <base64>.
    auth_header: Regex::new(r"(?i)\b(bearer|basic|authorization:\s*token)(\s+)([A-Za-z0-9._~+/=-]{6,})").unwrap(),
    // name = value, name: value, "name": "value", the name is value.
    assignment: Regex::new(&format!(r#"(?i)\b({NAME})(["']?\s*(?:=>|:|=|\bis\b)\s*){VALUE}"#)).unwrap(),
    // --password value, --api-key=value.
    flag: Regex::new(&format!(r"(?i)(--{NAME})(=|\s+){VALUE}")).unwrap(),
    // scheme://user:password@host
    userinfo: Regex::new(r"(?i)\b([a-z][a-z0-9+.-]*://[^\s/@:]*:)([^\s/]+)(@)").unwrap(),
    // ?token=..., &api_key=..., &sig=... (whole name segments only: not author or keyword).
    query: Regex::new(r"(?i)([?&](?:[a-z0-9]+[_-])*(?:token|key|apikey|secret|password|passwd|signature|sig|auth|credential)s?(?:[_-][a-z0-9]+)*=)([^&\s#]+)").unwrap(),
    // Candidates for unlabeled keys; screened by `random_looking`.
    long_token: Regex::new(r"[A-Za-z0-9_+/=-]{32,}").unwrap(),
    email: Regex::new(r"(?i)[\p{L}\p{N}._%+-]+@[\p{L}\p{N}-]+(?:\.[\p{L}\p{N}-]+)*\.\p{L}{2,}").unwrap(),
});

static OWN_EMAILS: OnceLock<HashSet<String>> = OnceLock::new();

/// Install the operator's own addresses once at startup. They are published as
/// written; every other address is withheld.
pub fn set_own_emails(addresses: Vec<String>) -> Result<(), &'static str> {
    let set = addresses.into_iter().map(|a| a.trim().to_ascii_lowercase()).filter(|a| !a.is_empty()).collect();
    OWN_EMAILS.set(set).map_err(|_| "own email list already initialized")
}

/// An unlabeled string that looks like a generated key: upper case, lower case
/// and digits mixed with high character entropy. Lower-case hex (commit and
/// file digests, which this project publishes as evidence) and ordinary
/// identifiers are left alone.
fn random_looking(s: &str) -> bool {
    // Subresource-integrity digests are published evidence.
    if ["sha256-", "sha384-", "sha512-"].iter().any(|p| s.starts_with(p)) { return false; }
    // A path is published as written unless one of its parts looks like a key.
    if s.contains('/') && !s.starts_with("//") {
        return s.split('/').any(|part| part.len() >= 20 && mixed(part) && entropy(part) > 3.9);
    }
    // CamelCase words and numbers (TestVerifyHive2026Feed) are identifiers.
    if CAMEL.is_match(s) { return false; }
    mixed(s) && entropy(s) > 4.0
}
static CAMEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[A-Z][a-z]{2,}|[0-9]+|[_-])+$").unwrap());
fn mixed(s: &str) -> bool { let b = s.as_bytes(); b.iter().any(u8::is_ascii_uppercase) && b.iter().any(u8::is_ascii_lowercase) && b.iter().any(u8::is_ascii_digit) }
fn entropy(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut counts = [0usize; 128];
    for &c in b { counts[(c & 127) as usize] += 1; }
    let n = b.len() as f64;
    counts.iter().filter(|&&k| k > 0).map(|&k| { let p = k as f64 / n; -p * p.log2() }).sum()
}

/// The captured value of an assignment or flag: (quote, text).
fn value<'a>(c: &'a Captures<'_>, first: usize) -> (&'static str, &'a str) {
    if let Some(v) = c.get(first) { ("\"", v.as_str()) } else if let Some(v) = c.get(first + 1) { ("'", v.as_str()) } else if let Some(v) = c.get(first + 2) { ("`", v.as_str()) } else { ("", c.get(first + 3).map_or("", |v| v.as_str())) }
}

/// Redact secrets and other people's email addresses from `input`.
pub fn redact(input: &str, own: &HashSet<String>) -> String {
    let r = &*RULES;
    let text = r.private_key.replace_all(input, S);
    let text = r.prefixed.replace_all(&text, |c: &Captures<'_>| {
        // sk-learning is a word; issued keys carry digits.
        if c[0].starts_with("sk-") && !c[0].bytes().any(|b| b.is_ascii_digit()) { c[0].to_owned() } else { S.to_owned() }
    });
    let text = r.jwt.replace_all(&text, S);
    let text = r.webhook.replace_all(&text, |c: &Captures<'_>| format!("{}{S}", &c[1]));
    let text = r.userinfo.replace_all(&text, |c: &Captures<'_>| format!("{}{S}{}", &c[1], &c[3]));
    let text = r.query.replace_all(&text, |c: &Captures<'_>| format!("{}{S}", &c[1]));
    let text = r.flag.replace_all(&text, |c: &Captures<'_>| {
        let (q, v) = value(c, 3);
        if q.is_empty() && v.starts_with("--") { return c[0].to_owned(); }
        format!("{}{}{q}{S}{q}", &c[1], &c[2])
    });
    let text = r.auth_header.replace_all(&text, |c: &Captures<'_>| {
        // "bearer tokens", "Basic configuration" are prose; credentials are not plain words.
        if c[3].bytes().all(|b| b.is_ascii_alphabetic()) && (c[3].bytes().all(|b| b.is_ascii_lowercase()) || c[3][1..].bytes().all(|b| b.is_ascii_lowercase())) { return c[0].to_owned(); }
        // A Basic credential is base64 (no '-', '.', '_' or '~'): "basic 2026-11-14" is prose.
        if c[1].eq_ignore_ascii_case("basic") && c[3].bytes().any(|b| matches!(b, b'-' | b'.' | b'_' | b'~')) { return c[0].to_owned(); }
        format!("{}{}{S}", &c[1], &c[2])
    });
    let text = r.assignment.replace_all(&text, |c: &Captures<'_>| {
        let name = c[1].to_ascii_lowercase();
        let separator = &c[2];
        let (q, v) = value(c, 3);
        // "pass", "pw", "pwd" and "cookie" are ordinary words ("tests pass: 33/33",
        // "pwd: /home/x"); only NAME=value makes them labels.
        if matches!(name.as_str(), "pass" | "pw" | "pwd" | "cookie") && !separator.contains('=') { return c[0].to_owned(); }
        // Quantities, not secrets: token_count, max_token (whole segments only).
        let segments: Vec<&str> = name.split(['_', '-', ' ']).filter(|s| !s.is_empty()).collect();
        if segments.last().is_some_and(|l| COUNTS.contains(l)) || segments.first().is_some_and(|f| matches!(*f, "max" | "min")) { return c[0].to_owned(); }
        // An unquoted prose word after `:` or `is` ("the password is required").
        if q.is_empty() && !separator.contains('=') && PROSE.contains(&v.to_ascii_lowercase().trim_end_matches(['.', ',', ';', ':', '!', '?'])) { return c[0].to_owned(); }
        // A short number after a token label is a count ("token: 400").
        if q.is_empty() && !separator.contains('=') && name.contains("token") && !v.is_empty() && v.len() <= 6 && v.bytes().all(|b| b.is_ascii_digit()) { return c[0].to_owned(); }
        format!("{}{separator}{q}{S}{q}", &c[1])
    });
    let text = r.long_token.replace_all(&text, |c: &Captures<'_>| if random_looking(&c[0]) { S.to_owned() } else { c[0].to_owned() });
    let text = r.email.replace_all(&text, |c: &Captures<'_>| {
        let address = c[0].to_lowercase();
        // SSH and git targets on private or forge hosts are hosts, not people's mail.
        let (user, domain) = address.split_once('@').unwrap_or(("", ""));
        let host = user == "git" || [".local", ".internal", ".lan", ".home", ".ts.net"].iter().any(|t| domain.ends_with(t));
        if host || own.contains(&address) { c[0].to_owned() } else { E.to_owned() }
    });
    text.replace(S, SECRET).replace(E, EMAIL)
}

/// Invisible formatting characters (zero-width space and joiners, bidi
/// controls, word joiner, byte-order mark) that could split a key so the
/// rules above miss it. Dropping them changes nothing a reader sees.
fn invisible(c: char) -> bool {
    matches!(c, '\u{034F}' | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{00AD}')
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
    if text.is_empty() { None } else { Some(text.chars().take(limit).collect()) }
}

pub fn label(input: &str, fallback: &str) -> String { public_text(input, 180).unwrap_or_else(|| fallback.to_owned()) }

#[cfg(test)]
mod tests {
    use super::*;
    fn own() -> HashSet<String> { ["owner@example.org".to_owned()].into_iter().collect() }
    fn clean(s: &str) -> String { redact(s, &own()) }

    #[test] fn passwords_are_redacted_and_the_text_around_them_kept() {
        for (input, gone) in [
            ("I set password=hunter22 on the test box.", "hunter22"),
            ("DB_PASSWORD: Tr0ub4dor&3 is in the env file", "Tr0ub4dor&3"),
            ("{\"password\": \"s3cr3t-pass\"}", "s3cr3t-pass"),
            ("the root password is Qx7-v9!m2", "Qx7-v9!m2"),
            ("mysql --password hunter22 -h db", "hunter22"),
            ("connect to postgres://app:pa55w0rd@db.example.net/app", "pa55w0rd"),
            ("passphrase = correct horse", "correct"),
        ] {
            let out = clean(input);
            assert!(!out.contains(gone), "{gone} leaked: {out}");
            assert!(out.contains(SECRET), "{out}");
        }
        assert_eq!(clean("I set password=hunter22 on the test box."), format!("I set password={SECRET} on the test box."));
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
            ("export OPENAI_API_KEY=whatever-it-is", "whatever-it-is"),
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
            "the password is required; token: see below; Bearer of bad news",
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
        assert_eq!(out, format!("token {SECRET}").chars().take(limit).collect::<String>());
    }

    #[test] fn review_1_leaks_are_closed() {
        for (input, expect) in [
            ("{\"password\": \"letmein\"}", format!("{{\"password\": \"{SECRET}\"}}")),
            ("password: letmein", format!("password: {SECRET}")),
            ("the password is correcthorsebatterystaple", format!("the password is {SECRET}")),
            ("{\"password\": \"correct horse battery\"}", format!("{{\"password\": \"{SECRET}\"}}")),
            ("DB_PASSWORD=\"correct horse\" next", format!("DB_PASSWORD=\"{SECRET}\" next")),
            ("mysql --password \"correct horse\" -h db", format!("mysql --password \"{SECRET}\" -h db")),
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
    }

    #[test] fn review_1_over_filtering_is_gone() {
        for keep in [
            "Use bearer tokens for auth; Basic Configuration done",
            "https://example.com/?author=drake&design=blue&keyword=rust",
            "token_count: 1234, max_token=400, session_id=abc-123, token: 400",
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
            "ssh drakestapleton@spark-b87b.local and git@interplane.io:drake/repo",
            "Released basic 2026-11-14 build; the secret is out; Cookie: chocolate chip",
            "token: 400 and token_count=12",
        ] {
            assert_eq!(clean(keep), keep, "changed");
        }
    }

    #[test] fn control_characters_are_dropped_not_the_reply() {
        assert_eq!(public_text("ok\u{1b}[31m red\u{0} done\n", 4000).as_deref(), Some("ok[31m red done"));
        assert!(public_text("   ", 4000).is_none());
    }
}
