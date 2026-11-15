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

/// A secret label: password, api key, token and their compound names
/// (DB_PASSWORD, github-token, client_secret, ...).
const NAME: &str = r"(?:[a-z0-9]+[_-])*(?:password|passwd|passphrase|pwd|secret|api[_-]?key|apikey|private[_-]?key|access[_-]?key|secret[_-]?key|signing[_-]?key|access[_-]?token|auth[_-]?token|refresh[_-]?token|id[_-]?token|bearer[_-]?token|token|client[_-]?secret|session[_-]?(?:key|token|secret|id)|credentials?|cookie)(?:[_-][a-z0-9]+)*";

struct Rules { private_key: Regex, prefixed: Regex, jwt: Regex, auth_header: Regex, assignment: Regex, flag: Regex, userinfo: Regex, query: Regex, long_token: Regex, email: Regex }
static RULES: LazyLock<Rules> = LazyLock::new(|| Rules {
    // PEM, OpenSSH and PGP private key blocks, body included. An unterminated
    // block is withheld to the end of the text.
    private_key: Regex::new(r"(?s)-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----.*?(?:-----END (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----|\z)").unwrap(),
    // Keys and tokens whose issuer gives them a fixed prefix.
    prefixed: Regex::new(r"\b(?:sk-[A-Za-z0-9_-]{6,}|sk_(?:live|test)_[A-Za-z0-9]{8,}|rk_(?:live|test)_[A-Za-z0-9]{8,}|gh[pousr]_[A-Za-z0-9]{8,}|github_pat_[A-Za-z0-9_]{8,}|glpat-[A-Za-z0-9_-]{8,}|xox[abposr]-[A-Za-z0-9-]{8,}|xapp-[A-Za-z0-9-]{8,}|(?:AKIA|ASIA)[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{30,}|hf_[A-Za-z0-9]{20,}|npm_[A-Za-z0-9]{20,}|pypi-[A-Za-z0-9_-]{20,}|tskey-[A-Za-z0-9-]{8,}|dop_v1_[a-f0-9]{20,}|SG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,})").unwrap(),
    // JSON web tokens: three base64url parts, the first a JSON object.
    jwt: Regex::new(r"\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*").unwrap(),
    // Authorization: Bearer <token> / Basic <base64>.
    auth_header: Regex::new(r"(?i)\b(bearer|basic)(\s+)([A-Za-z0-9._~+/=-]{6,})").unwrap(),
    // name = value, name: value, "name": "value", the name is value.
    assignment: Regex::new(&format!(r#"(?i)\b({NAME})(["']?\s*(?::|=|\bis\b)\s*)(["']?)([^\s"'`,;)\]}}]+)"#)).unwrap(),
    // --password value, --api-key=value.
    flag: Regex::new(&format!(r"(?i)(--{NAME})(=|\s+)([^\s`]+)")).unwrap(),
    // scheme://user:password@host
    userinfo: Regex::new(r"(?i)\b([a-z][a-z0-9+.-]*://[^\s/@:]+:)([^\s/@]+)(@)").unwrap(),
    // ?token=..., &api_key=..., &sig=...
    query: Regex::new(r"(?i)([?&](?:[a-z0-9_-]*(?:token|key|secret|password|passwd|signature|sig|auth|credential)[a-z0-9_-]*)=)([^&\s#]+)").unwrap(),
    // Candidates for unlabeled keys; screened by `random_looking`.
    long_token: Regex::new(r"[A-Za-z0-9_+/=-]{32,}").unwrap(),
    email: Regex::new(r"(?i)\b[a-z0-9._%+-]+@[a-z0-9-]+(?:\.[a-z0-9-]+)*\.[a-z]{2,}\b").unwrap(),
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
/// file digests) and ordinary identifiers are left alone.
fn random_looking(s: &str) -> bool {
    let b = s.as_bytes();
    if !(b.iter().any(u8::is_ascii_uppercase) && b.iter().any(u8::is_ascii_lowercase) && b.iter().any(u8::is_ascii_digit)) { return false; }
    let mut counts = [0usize; 128];
    for &c in b { counts[c as usize] += 1; }
    let n = b.len() as f64;
    let entropy: f64 = counts.iter().filter(|&&k| k > 0).map(|&k| { let p = k as f64 / n; -p * p.log2() }).sum();
    entropy > 4.0
}

/// A value after `name:` or `the name is` that is a plain lower-case word
/// ("the password is required", "token: see below") is prose, not a secret.
/// After `=` every value is withheld.
fn prose_word(separator: &str, value: &str) -> bool {
    !separator.contains('=') && value.bytes().all(|c| c.is_ascii_lowercase())
}

/// Redact secrets and other people's email addresses from `input`.
pub fn redact(input: &str, own: &HashSet<String>) -> String {
    let r = &*RULES;
    let text = r.private_key.replace_all(input, SECRET);
    let text = r.prefixed.replace_all(&text, SECRET);
    let text = r.jwt.replace_all(&text, SECRET);
    let text = r.userinfo.replace_all(&text, |c: &Captures<'_>| format!("{}{SECRET}{}", &c[1], &c[3]));
    let text = r.query.replace_all(&text, |c: &Captures<'_>| format!("{}{SECRET}", &c[1]));
    let text = r.flag.replace_all(&text, |c: &Captures<'_>| if c[3].starts_with("--") || c[3] == *SECRET { c[0].to_owned() } else { format!("{}{}{SECRET}", &c[1], &c[2]) });
    let text = r.auth_header.replace_all(&text, |c: &Captures<'_>| {
        let value = &c[3];
        // "basic configuration" is prose; a Basic credential is base64.
        if c[1].eq_ignore_ascii_case("basic") && value.bytes().all(|b| b.is_ascii_lowercase()) { return c[0].to_owned(); }
        format!("{}{}{SECRET}", &c[1], &c[2])
    });
    let text = r.assignment.replace_all(&text, |c: &Captures<'_>| {
        let value = &c[4];
        if value.starts_with('[') || prose_word(&c[2], value) { return c[0].to_owned(); }
        format!("{}{}{}{SECRET}", &c[1], &c[2], &c[3])
    });
    let text = r.long_token.replace_all(&text, |c: &Captures<'_>| if random_looking(&c[0]) { SECRET.to_owned() } else { c[0].to_owned() });
    let text = r.email.replace_all(&text, |c: &Captures<'_>| if own.contains(&c[0].to_ascii_lowercase()) { c[0].to_owned() } else { EMAIL.to_owned() });
    text.into_owned()
}

/// The publishable form of `input`, cut to `limit` characters, or None when
/// nothing is left. Control characters other than line breaks and tabs are
/// dropped so the published text stays plain text.
pub fn public_text(input: &str, limit: usize) -> Option<String> {
    static EMPTY: LazyLock<HashSet<String>> = LazyLock::new(HashSet::new);
    let own = OWN_EMAILS.get().unwrap_or(&EMPTY);
    let clean: String = input.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t')).collect();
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
        let prefix = "a".repeat(10);
        let input = format!("{prefix} password=hunter22hunter22");
        let out = public_text(&input, 20).unwrap();
        assert!(!out.contains("hunter"), "{out}");
        let long = format!("{} ghp_FAKE0123456789abcdefFAKE0123456789", "ordinary text ".repeat(500));
        let out = public_text(&long, 100000).unwrap();
        assert!(!out.contains("ghp_") && out.ends_with(SECRET));
    }

    #[test] fn control_characters_are_dropped_not_the_reply() {
        assert_eq!(public_text("ok\u{1b}[31m red\u{0} done\n", 4000).as_deref(), Some("ok[31m red done"));
        assert!(public_text("   ", 4000).is_none());
    }
}
