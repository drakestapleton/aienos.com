//! The one publication filter for every string the feed publishes.
//!
//! Drake, 2026-11-14: "everything I am doing is public. So I really have nothing
//! to hide." Agent replies are public. This filter is the single safety net: it
//! redacts passwords, API keys, private keys, tokens and other people's email
//! addresses, and nothing else. Redaction replaces the secret in place; the rest
//! of the text is published as written. Paths, hosts, repository names and quoted
//! text are not filtered, except a part that looks like a generated key (below).
//!
//! The whole input is redacted before it is cut to the display bound, so a secret
//! that crosses the bound cannot leak a prefix.
//!
//! How a value is found:
//! - Issuer-prefixed keys (sk-, ghp_, AKIA, ...), JSON web tokens, webhook URLs,
//!   dotted base64url tokens judged whole (a Discord bot token),
//!   private key blocks, `Bearer`/`Basic` credentials, `user:password@` in URLs,
//!   secret query parameters, `--password value` flags and command-line
//!   credentials (`curl -u user:pass`, `mysql -pPASS`, `sshpass -p`, `htpasswd -b`,
//!   `redis-cli -a`)
//!   are withheld wherever they appear.
//! - After a structured label (`password:`, `KEY=value`, `=>`, `is:`, a table
//!   cell, `<password>`, `<td>password</td><td>`, Markdown `**Password**:`) the
//!   whole value is withheld: a quoted value to its
//!   closing quote, a fenced or indented block on the next line, a table cell,
//!   otherwise the rest of the line; a tight `NAME=value` stops at the first
//!   space (`PGPASSWORD=x psql`). Typographic quotes count as quotes.
//!   A label word in a path (`auth::login`) or after another colon
//!   (`did:key:...`) is not a label.
//! - After a narrated label ("the key is", "set the password to", "token abc1")
//!   only the next word is withheld, when it reads as a secret, or when it is a
//!   lone non-English-looking lower-case word that ends the clause after is, was
//!   or to ("the password is letmein."), or a quoted value after is, was or to.
//!   A qualifier between label and separator ("the token for cortex is",
//!   "password (root):", "pw for the box:") is skipped, up to six words.
//! - A long mixed-case run with high entropy is withheld as an unlabeled key; in
//!   a path or branch name only the part that looks like a key is withheld.
//! - Email addresses (also `%40` and full-width at signs) are withheld except
//!   the operator's own list (plus-tags folded), `git@host:owner/repo` SSH
//!   targets and `noreply@`/`no-reply@` addresses. A GitHub noreply address
//!   names a person's account and is withheld unless it is on the own list.
//! - After a structured label the value may sit on the next line: a fenced or
//!   indented block, a YAML block scalar (`|`, `>`), or one word alone that
//!   reads as a secret (blank lines between are skipped). A marker already in
//!   the text does not hide a value written after it.
//!
//! Known limits, each chosen: unlabeled lower-case hex is published, because
//! commit and file digests are published evidence; a lower-case password in the
//! middle of a sentence ("the password is hunter for root") or after a bare
//! space ("use key abcdefgh") is published; labels are English only; other SSH
//! targets (`ubuntu@host.example`) are withheld as addresses; full-width
//! letters (`ｐａｓｓｗｏｒｄ`) and `PIN:` are not read ("pin: 3" is a GPIO pin);
//! an all-letter `Bearer` value and `$name` after a label are read as prose and
//! a shell variable; a base64 value with `/` whose first part is lower case is
//! judged part by part like a path; `pass:` needs `=`
//! because "PASS: test_x" is test output; a label followed by a comma or
//! semicolon ("my password, hunter2") is not read; a spaced value after a
//! structured label is withheld to the end of the line, prose included
//! ("Fixed the token: issue in auth.rs", "auth: middleware rewritten",
//! "Credentials: stored in the keychain", "Keys: id, name, email",
//! "I added a password: required check"); an identifier with a digit or an
//! underscore after a narrated label is withheld ("Use the key cache_v2"); `noreply@` and `no-reply@`
//! addresses publish, because they are not a person; `0x` plus 64 hex is
//! published, because transaction hashes have that shape; an unlabeled
//! random string shorter than 32 characters, and unlabeled base64 (a Basic
//! credential without its header), publish, because they cannot be told from
//! identifiers; an unquoted
//! multi-word value after a tight `NAME=` publishes from its second word,
//! because `PGPASSWORD=x psql` is a command line; a bare `key:` or
//! `secret:` value is withheld even when it is prose ("key: value"), and a
//! random-looking identifier or base64 text can be withheld.
use regex::{Captures, Regex};
use std::collections::HashSet;
use std::sync::{LazyLock, OnceLock};

pub const SECRET: &str = "[secret withheld]";
pub const EMAIL: &str = "[email withheld]";
/// Internal stand-ins while rules run, so a later rule never re-reads a marker
/// as a value. `redact` removes the stand-in byte from its input first, so
/// these cannot be forged.
const S: &str = "\u{1}S\u{1}";
const E: &str = "\u{1}E\u{1}";
/// Stand-ins for markers that were already in the input. Only these are looked
/// past by the label rule; a marker another rule just wrote ends its value.
const IS: &str = "\u{1}s\u{1}";
const IE: &str = "\u{1}e\u{1}";

/// A secret label: password, api key, token and their compound names
/// (DB_PASSWORD, github-token, client_secret, "api key", ...).
const NAME: &str = r"(?:[a-z0-9]+[_-])*(?:[a-z0-9]*passwords?|[a-z0-9]*passwd|passphrases?|pass[ ]phrases?|passcodes?|p[a4@]ssw[o0]rds?|psk|pass|pwd|pw|secrets?|keys?|auth|api[_ -]?key|apikey|private[_ -]?key|access[_ -]?key|secret[_ -]?key|signing[_ -]?key|licen[cs]e[_ -]?key|master[_ -]?key|encryption[_ -]?key|deploy[_ -]?key|webhook[_ -]?secret|access[_ -]?token|auth[_ -]?token|refresh[_ -]?token|id[_-]?token|bearer[_-]?token|tokens?|client[_ -]?secret|session[_-]?(?:key|token|secret)|credentials?|cookie|seed[_ -]?phrases?|mnemonics?|recovery[_ -]?(?:phrases?|codes?|keys?)|backup[_ -]?codes?|otp|totp|2fa[_ -]?codes?|mfa[_ -]?codes?|verification[_ -]?codes?)(?:[_-][a-z0-9]+)*";
/// A value: a quoted string to its closing quote, or one unquoted run.
const VALUE: &str = r#"(?:"((?:[^"\\\n\x01]|\\.)*)"|'([^'\n\x01]*)'|`([^`\n\x01]*)`|([^\s"'`\x01]+))"#;

/// A label followed only by one of these status words is prose ("the password
/// is required."), so nothing is withheld. Any other value is withheld whole.
const STATUS: &[&str] = &["required", "set", "needed", "missing", "empty", "invalid", "wrong", "incorrect", "expired", "unset", "none", "null", "rotated", "revoked", "changed", "below", "above", "here", "done", "pending", "broken", "ok", "fixed", "working", "enabled", "disabled", "true", "false", "yes", "no", "on", "off", "n/a"];
/// Label suffixes that name a quantity, not a secret (token_count, max_token).
const COUNTS: &[&str] = &["count", "counts", "limit", "limits", "usage", "budget", "len", "length", "size", "type", "kind", "name", "names", "ttl", "expiry", "expires"];
/// A key or token named by one of these words is a database, keyboard or
/// model-usage term, not a secret ("primary key: id", "input_tokens: 1234").
const NOT_SECRET: &[&str] = &["primary", "foreign", "sort", "cache", "cached", "partition", "composite", "unique", "map", "dict", "hash", "lookup", "row", "index", "press", "hot", "shortcut", "keyboard", "modifier", "input", "output", "prompt", "completion", "total", "context", "reasoning", "max", "min"];
/// After "is", "was" or "to", a lone lower-case word that ends the clause
/// is withheld as a password ("the password is letmein.") unless it is one of
/// these prose words or carries an English word ending (see `prose_word`).
const PROSE: &[&str] = &["the", "a", "an", "to", "in", "on", "at", "of", "for", "from", "by", "with", "into", "not", "now", "still", "also", "only", "just", "what", "that", "this", "these", "those", "there", "here", "my", "your", "our", "their", "his", "her", "its", "it", "them", "they", "you", "one", "two", "all", "both", "each", "any", "some", "like", "about", "more", "less", "very", "too", "so", "how", "why", "where", "when", "which", "who", "then", "than", "fine", "good", "bad", "safe", "unsafe", "secure", "insecure", "valid", "correct", "right", "gone", "back", "out", "new", "old", "long", "short", "same", "simple", "easy", "hard", "weak", "strong", "stale", "fresh", "live", "real", "fake", "random", "public", "private", "secret", "known", "unknown", "shown", "hidden", "visible", "lost", "blank", "local", "global", "static", "dynamic", "optional", "mandatory", "ready", "free", "open", "closed", "active", "inactive", "current", "default", "plain", "clear", "kept", "held", "read", "written", "given", "taken", "made", "sent", "left", "found", "built", "bound", "stolen", "frozen", "chosen", "seen", "put", "okay", "great", "nice", "perfect", "key", "case", "obvious", "simple", "unique", "secure", "different", "important", "crucial", "necessary", "useless", "useful"];
/// "private key bytes: <hex>": these words after a label hand on to a value.
const CHAIN: &[&str] = &["bytes", "material", "value", "hex", "string", "data", "contents", "text", "bits", "words"];

struct Rules { private_key: Regex, prefixed: Regex, jwt: Regex, webhook: Regex, auth_header: Regex, cli: Regex, cli_quoted: Regex, html_cell: Regex, xml: Regex, label: Regex, flag: Regex, userinfo: Regex, query: Regex, long_token: Regex, dotted: Regex, email: Regex }
static RULES: LazyLock<Rules> = LazyLock::new(|| Rules {
    // PEM, OpenSSH and PGP private key blocks, body included. An unterminated
    // block is withheld to the end of the text.
    private_key: Regex::new(r"(?s)-{3,}[ \t]*BEGIN[ \t]+(?:[A-Z0-9]+[ \t]+)*PRIVATE[ \t]+KEY(?:[ \t]+BLOCK)?[ \t]*-{3,}.*?(?:-{3,}[ \t]*END[ \t]+(?:[A-Z0-9]+[ \t]+)*PRIVATE[ \t]+KEY(?:[ \t]+BLOCK)?[ \t]*-{3,}|\z)|(?m:^[ \t]*BEGIN[ \t]+(?:[A-Z0-9]+[ \t]+)*PRIVATE[ \t]+KEY[ \t]*\n(?:[ \t]*[A-Za-z0-9+/=]{16,}[ \t]*(?:\n|\z))+)|PuTTY-User-Key-File-\d+:.*?(?:Private-MAC:[ \t]*\S+|\z)").unwrap(),
    // Keys and tokens whose issuer gives them a fixed prefix.
    prefixed: Regex::new(r"\b(?:sk-[A-Za-z0-9_-]{6,}|sk_(?:live|test)_[A-Za-z0-9]{8,}|rk_(?:live|test)_[A-Za-z0-9]{8,}|gh[pousr]_[A-Za-z0-9]{8,}|github_pat_[A-Za-z0-9_]{8,}|glpat-[A-Za-z0-9_-]{8,}|xox[abposr]-[A-Za-z0-9-]{8,}|xapp-[A-Za-z0-9-]{8,}|(?:AKIA|ASIA)[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{30,}|hf_[A-Za-z0-9]{20,}|npm_[A-Za-z0-9]{20,}|pypi-[A-Za-z0-9_-]{20,}|tskey-[A-Za-z0-9-]{8,}|dop_v1_[a-f0-9]{20,}|SG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}|AGE-SECRET-KEY-1[0-9A-Z]{20,}|nsec1[02-9ac-hj-np-z]{20,}|key-[0-9a-f]{32}\b|whsec_[A-Za-z0-9+/=]{16,}|GOCSPX-[A-Za-z0-9_-]{16,}|glsa_[A-Za-z0-9_]{16,}|ya29\.[A-Za-z0-9_-]{20,}|shp(?:at|ss|ca|pa)_[a-fA-F0-9]{32}|dapi[a-f0-9]{32}|ntn_[A-Za-z0-9]{40,}|r8_[A-Za-z0-9]{30,}|glc_[A-Za-z0-9+/=_-]{16,}|sq0(?:atp|csp)-[A-Za-z0-9_-]{20,}|EAA[A-Za-z0-9]{20,})").unwrap(),
    // JSON web tokens: three base64url parts, the first a JSON object.
    jwt: Regex::new(r"\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*").unwrap(),
    // Webhook URLs carry their secret in the path.
    webhook: Regex::new(r"(?i)\b(https://(?:hooks\.slack\.com/services|(?:discord|discordapp)\.com/api/webhooks)/)[^\s<>]+").unwrap(),
    // Authorization: Bearer <token> / Basic <base64>.
    auth_header: Regex::new(r"(?i)\b(authorization:[ \t]*(?:bearer|basic|token)|bearer:?|basic:?)(\s+)([A-Za-z0-9._~+/=-]{3,})").unwrap(),
    // Credentials on a command line without a --password flag: curl -u user:pass,
    // mysql -pPASS, sshpass -p PASS, htpasswd -b file user PASS.
    cli_quoted: Regex::new(r#"((?:^|\s)(?:-u|--user)(?:=|[ \t]*)["'][^"'\s:\x01]+:)([^"'\n\x01]+)"#).unwrap(),
    cli: Regex::new(r#"(?i)((?:^|\s)(?:-u|--user)(?:=|[ \t]*)[^\s:"'\x01]+:)([^\s"'\x01]+)|(\bredis-cli\b[^\n]*?[ \t]-a[ \t]+)([^\s\x01-][^\s\x01]*)|(\bdocker\b[^\n]*?\blogin\b[^\n]*?[ \t]-p[ \t]+)([^\s\x01-][^\s\x01]*)|(\bmysql\w*\b[^\n]*?[ \t]-p)([^\s\x01-][^\s\x01]*)|(\bsshpass\b[^\n]*?[ \t]-p[ \t]*)([^\s\x01-][^\s\x01]*)|(\bhtpasswd\b[^\n]*?[ \t]-[a-z]*b[a-z]*[ \t]+\S+[ \t]+\S+[ \t]+)([^\s\x01]+)"#).unwrap(),
    // <td>password</td><td>value</td>
    html_cell: Regex::new(&format!(r"(?i)(<t[dh][^>\n]*>[ \t]*{NAME}[ \t]*</t[dh]>[ \t]*<t[dh][^>\n]*>)([^<\n\x01]+)")).unwrap(),
    // <password>value</password> (settings.xml, app.config).
    xml: Regex::new(&format!(r"(?i)(<{NAME}>)([^<\n\x01]+)(</)")).unwrap(),
    // name = value, name: value, "name": "value", the name is value.
    // A label and its separator; `label_value` decides where the value ends.
    label: Regex::new(&format!(r#"(?i)\b({NAME})((?:\*\*|__|\*|_)?\\?["']?[ \t]*(?:=>|->|:|：|=|\||[ \t][-–—][ \t]|\b(?:is|was|are|were)\b(?:[ \t]+(?:now|still|set[ \t]+to|changed[ \t]+to))?[ \t]*:?|\b(?:set[ \t]+)?to\b|\bas\b|[ \t])(?:\*\*|__)?[ \t]*)"#)).unwrap(),
    // --password value, --api-key=value.
    flag: Regex::new(&format!(r"(?i)(--{NAME})(=|\s+){VALUE}")).unwrap(),
    // scheme://user:password@host
    userinfo: Regex::new(r"(?i)\b([a-z][a-z0-9+.-]*://[^\s/@:]*:)([^\s/]+)(@)").unwrap(),
    // ?token=..., &api_key=..., &sig=... (whole name segments only: not author or keyword).
    query: Regex::new(r"(?i)([?&](?:[a-z0-9]+[_-])*(?:token|key|apikey|secret|password|passwd|signature|sig|auth|credential)s?(?:[_-][a-z0-9]+)*=)([^&\s#]+)").unwrap(),
    // Candidates for unlabeled keys; screened by `random_looking`.
    long_token: Regex::new(r"[A-Za-z0-9_+/=-]{32,}").unwrap(),
    dotted: Regex::new(r"\b[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{4,}\.[A-Za-z0-9_-]{20,}\b").unwrap(),
    email: Regex::new(r"(?i)[\p{L}\p{N}._%+'\u{2024}\u{FE52}\u{FF0E}-]+(?:[@\u{FF20}\u{FE6B}]|%40)[\p{L}\p{N}-]+(?:\.[\p{L}\p{N}-]+)*\.\p{L}{2,}(:[A-Za-z0-9._~-]+/)?").unwrap(),
});

static OWN_EMAILS: OnceLock<HashSet<String>> = OnceLock::new();

/// Install the operator's own addresses once at startup. They are published as
/// written; every other address is withheld.
pub fn set_own_emails(addresses: Vec<String>) -> Result<(), &'static str> {
    let set = addresses.into_iter().map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()).collect();
    OWN_EMAILS.set(set).map_err(|_| "own email list already initialized")
}

/// An unlabeled string that looks like a generated key: upper case, lower case
/// and digits mixed with high character entropy. Lower-case hex (commit and
/// file digests, which this project publishes as evidence) and ordinary
/// identifiers are left alone.
fn random_looking(s: &str) -> bool {
    // Subresource-integrity digests are published evidence.
    if ["sha256-", "sha384-", "sha512-"].iter().any(|p| s.starts_with(p)) { return false; }
    // CamelCase words and numbers (TestVerifyHive2026Feed) are identifiers.
    if CAMEL.is_match(s) { return false; }
    mixed(s) && entropy(s) > 4.0
}
static CAMEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]*(?:[A-Z][a-z]{2,}|[A-Z][0-9]+|[0-9]+|[_-])+$").unwrap());
/// A path or branch name (`/home/x/...`, `feature/AddThing`) is judged part by
/// part, so only a part that looks like a key is withheld.
fn redact_token(s: &str) -> String {
    let first = s.split('/').next().unwrap_or("");
    let path = s.contains('/') && (s.starts_with('/') || s.starts_with('~') || (first.len() >= 3 && first.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_' || b == b'.')));
    if !path { return if random_looking(s) { S.to_owned() } else { s.to_owned() }; }
    s.split('/').map(|part| if part.len() >= 20 && !CAMEL.is_match(part) && mixed(part) && entropy(part) > 3.9 { S } else { part }).collect::<Vec<_>>().join("/")
}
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
    // One line break form, so "value on the next line" rules see CRLF text too;
    // markers already in the text stay as written and are never read as values.
    let input = input.replace('\u{1}', "").replace("\r\n", "\n").replace('\r', "\n").replace(SECRET, IS).replace(EMAIL, IE);
    // No-break and other wide spaces read as a space, so a value after one is still seen.
    let input: String = input.chars().map(|c| if matches!(c, '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}') { ' ' } else { c }).collect();
    let text = r.private_key.replace_all(&input, S);
    let text = r.prefixed.replace_all(&text, |c: &Captures<'_>| {
        // sk-learning is a word; issued keys carry digits.
        if c[0].starts_with("sk-") && !c[0].bytes().any(|b| b.is_ascii_digit()) && c[0].len() < 23 { c[0].to_owned() } else { S.to_owned() }
    });
    let text = r.jwt.replace_all(&text, S);
    // part.part.part base64url tokens (a Discord bot token): judged whole, since each part is short.
    let text = r.dotted.replace_all(&text, |c: &Captures<'_>| {
        let whole = c[0].replace('.', "");
        if c[0].split('.').all(|p| CAMEL.is_match(p)) || !(mixed(&whole) && entropy(&whole) > 4.0) { return c[0].to_owned(); }
        S.to_owned()
    });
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
        // After an explicit "Authorization:" header there is no prose reading.
        let header = c[1].to_ascii_lowercase().starts_with("authorization");
        if !header && c[3].len() < 6 { return c[0].to_owned(); }
        if !header && c[3].len() < 16 && c[3].bytes().all(|b| b.is_ascii_alphabetic()) && (c[3].bytes().all(|b| b.is_ascii_lowercase()) || c[3][1..].bytes().all(|b| b.is_ascii_lowercase())) { return c[0].to_owned(); }
        // A Basic credential is base64 (no '-', '.', '_' or '~'): "basic 2026-11-14" is prose.
        if !header && c[1].eq_ignore_ascii_case("basic") && (c[3].len() < 8 || c[3].bytes().any(|b| matches!(b, b'-' | b'.' | b'_' | b'~'))) { return c[0].to_owned(); }
        format!("{}{}{S}", &c[1], &c[2])
    });
    let text = r.cli_quoted.replace_all(&text, |c: &Captures<'_>| format!("{}{S}", &c[1]));
    let text = r.cli.replace_all(&text, |c: &Captures<'_>| {
        let lead = (1..=11).step_by(2).find_map(|i| c.get(i)).map_or("", |m| m.as_str());
        format!("{lead}{S}")
    });
    let text = r.xml.replace_all(&text, |c: &Captures<'_>| format!("{}{S}{}", &c[1], &c[3]));
    let text = r.html_cell.replace_all(&text, |c: &Captures<'_>| format!("{}{S}", &c[1]));
    let text = redact_labels(&r.label, &text);
    let text = r.long_token.replace_all(&text, |c: &Captures<'_>| redact_token(&c[0]));
    let text = r.email.replace_all(&text, |c: &Captures<'_>| {
        let address = c[0].to_lowercase().replace("%40", "@").replace(['\u{FF20}', '\u{FE6B}'], "@");
        // A git SSH target (git@host:path) is a host, not someone's mailbox.
        let (user, domain) = address.split_once('@').unwrap_or(("", ""));
        let host = user == "git" && !domain.is_empty() && c.get(1).is_some();
        // A vendor no-reply address (Co-Authored-By trailers) is not a person.
        // A GitHub noreply address names a person's account, so it needs the own list.
        let noreply = matches!(user, "noreply" | "no-reply");
        // The operator's plus-addresses (drake+x@) are the operator's too.
        let domain = domain.split(':').next().unwrap_or(domain);
        let folded = format!("{}@{domain}", user.split('+').next().unwrap_or(user));
        let colon = c.get(1).map_or("", |m| m.as_str());
        let plain = c.get(1).map_or(address.as_str(), |m| &address[..address.len() - m.len()]);
        if host || noreply || own.contains(plain) || own.contains(&folded) { c[0].to_owned() } else { format!("{E}{colon}") }
    });
    text.replace(S, SECRET).replace(E, EMAIL).replace(IS, SECRET).replace(IE, EMAIL)
}

/// Withhold the value after each secret label. Line ends are found once per
/// line, so the work stays linear in the length of the text.
fn redact_labels(label: &Regex, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut line_end = 0;
    for c in label.captures_iter(text) {
        let m = c.get(0).expect("whole match");
        if m.start() < at { continue; }
        // "auth::login", "keys::rotate" (a path separator) and "did:key:z6Mk" (an identifier) are not labels.
        if (c[2].trim() == ":" && text[m.end()..].starts_with(':')) || text[..m.start()].strip_suffix(':').is_some_and(|b| b.ends_with(|ch: char| ch.is_ascii_alphanumeric())) { continue; }
        if m.end() > line_end || line_end == 0 { line_end = text[m.end()..].find('\n').map_or(text.len(), |n| m.end() + n); }
        // "primary key", "press key": the word before the label names its kind.
        let before = text[..m.start()].trim_end_matches([' ', '\t']);
        let joined = before.len() < m.start();
        let prev = if joined { before.rsplit(|ch: char| !ch.is_alphanumeric()).next().unwrap_or("").to_ascii_lowercase() } else { String::new() };
        let Some((start, end)) = label_value(&c[1].to_ascii_lowercase(), &prev, &c[2], &text[m.end()..], line_end - m.end()) else { continue; };
        out.push_str(&text[at..m.end() + start]);
        out.push_str(S);
        at = m.end() + end;
    }
    out.push_str(&text[at..]);
    out
}

/// A word that reads as a secret rather than prose: it has a digit, a symbol
/// inside it, a capital after its first letter, or twelve or more letters.
fn secret_like(word: &str) -> bool {
    let w = word.trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
    // Hyphenated lower-case words ("short-lived", "well-known") are English.
    if w.split('-').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase())) { return w.split('-').any(|part| part.len() >= 12); }
    !w.is_empty() && (w.bytes().any(|b| b.is_ascii_digit()) || w.bytes().any(|b| !b.is_ascii_alphanumeric() && b < 128) || w.chars().skip(1).any(char::is_uppercase) || w.chars().count() >= 12)
}

/// A lone lower-case word that is not an English prose word: "letmein",
/// "hunter", "abcdefgh". Common words and English word endings are prose.
fn bare_password(word: &str) -> bool {
    let w = word.trim_end_matches(['.', ',', ';', '!', '?', ')']);
    let n = w.len();
    (4..=11).contains(&n) && w.bytes().all(|b| b.is_ascii_lowercase()) && !PROSE.contains(&w) && !STATUS.contains(&w)
        && !["ed", "ing", "ly", "ble", "ful", "ive", "ous", "al", "ent", "ant", "ary", "ory", "ion", "ness", "ment", "less", "ic", "ate", "ure", "ise", "ize"].iter().any(|e| w.ends_with(e))
}

/// After "label <qualifier>", find the separator within the next few words
/// ("for root is", "for the box:", "(root):", "for root =") and judge the value
/// after it as if it followed the label directly.
fn qualified(name: &str, prev: &str, rest: &str, line_end: usize) -> Option<(usize, usize)> {
    let line = &rest[..line_end];
    let mut at = 0;
    for _ in 0..6 {
        let skip = line[at..].len() - line[at..].trim_start().len();
        let start = at + skip;
        if start >= line.len() { return None; }
        let end = line[start..].find(char::is_whitespace).map_or(line.len(), |n| start + n);
        let word = &line[start..end];
        let lower = word.to_ascii_lowercase();
        let sep = if word == "=" || word == ":" || word == "=>" { Some(word) } else if matches!(lower.as_str(), "is" | "was") { Some("is") } else if word.len() > 1 && (word.ends_with(':') || word.ends_with("):")) { Some(":") } else { None };
        if let Some(sep) = sep {
            let after = &line[end..];
            let lead = after.len() - after.trim_start_matches([' ', '\t']).len();
            let from = end + lead;
            let separator = format!("{sep} ");
            return label_value(name, prev, &separator, &rest[from..], line_end - from).map(|(a, b)| (from + a, from + b));
        }
        at = end;
    }
    None
}

/// A shell or template reference, not a value: $NAME, ${...}, $(...).
fn reference(word: &str) -> bool {
    let Some(tail) = word.strip_prefix('$') else { return false; };
    // $GH_TOKEN, $x and $home are variable names; $ecretP4ss reads as a password.
    let upper = tail.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    let lower = tail.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    tail.starts_with('{') || tail.starts_with('(') || (!tail.is_empty() && !tail.starts_with(|c: char| c.is_ascii_digit()) && (upper || lower))
}

/// The byte span of the value in `rest` after label `name` and `separator`
/// (`line_end` is the offset of the end of the line in `rest`), or None when
/// nothing after this label is a secret.
///
/// Structured labels (`password:`, `KEY=value`, `| token | value |`, `=>`)
/// withhold the whole value: a quoted value to its closing quote, a fenced
/// block on the next lines, a table cell to its bar, otherwise the rest of the
/// line (a tight `NAME=value` stops at whitespace). Narrated labels ("the key
/// is ...", "set the password to ...", "token abc123") withhold the next word
/// only when it reads as a secret, so prose stays as written.
fn label_value(name: &str, prev: &str, separator: &str, rest: &str, line_end: usize) -> Option<(usize, usize)> {
    let sep = separator.trim().trim_matches(['"', '\'', '*', '_', '\\']).trim().to_ascii_lowercase().replace('：', ":");
    let tight = !separator.chars().any(char::is_whitespace) && sep.starts_with('=');
    let narrated = sep.is_empty() || (["is", "was", "are", "were"].iter().any(|v| sep.starts_with(v)) && !sep.ends_with(':')) || sep.ends_with("to") || sep == "as" || matches!(sep.as_str(), "-" | "–" | "—" | "->");
    // "pass" needs '=' ("Tests pass: 33/33"), except as a quoted JSON key ({"pass": "x"}).
    if matches!(name, "pass" | "pwd") && !sep.starts_with('=') && !separator.starts_with(['"', '\'']) { return None; }
    // Command names, not labels: htpasswd, chpasswd, passwd (their arguments have their own rule).
    if sep.is_empty() && matches!(name, "passwd" | "htpasswd" | "chpasswd" | "smbpasswd" | "mkpasswd" | "gpasswd" | "keepassxc") { return None; }
    // Quantities, not secrets: token_count, max_token (whole segments only).
    let segments: Vec<&str> = name.split(['_', '-', ' ']).filter(|s| !s.is_empty()).collect();
    if segments.last().is_some_and(|l| COUNTS.contains(l)) || segments.first().is_some_and(|f| matches!(*f, "max" | "min")) { return None; }
    let keyish = segments.last().is_some_and(|l| matches!(*l, "key" | "keys" | "token" | "tokens"));
    if keyish && (NOT_SECRET.contains(&prev) || (segments.len() > 1 && segments.first().is_some_and(|f| NOT_SECRET.contains(f)))) { return None; }
    if rest.is_empty() { return None; }
    // The value starts on a later line: a fenced block, or an indented line (YAML).
    if line_end == 0 {
        let next = &rest[1..];
        let next_end = next.find('\n').unwrap_or(next.len());
        let fence = next[..next_end].trim_start();
        if !sep.is_empty() && !narrated && (fence.starts_with("```") || fence.starts_with("~~~")) {
            let marker = &fence[..3];
            let body = 1 + next_end + 1;
            if body >= rest.len() { return None; }
            let close = rest[body..].find(marker).map_or(rest.len(), |n| body + n);
            let close = if close > body && rest[..close].ends_with('\n') { close - 1 } else { close };
            return (close > body).then_some((body, close));
        }
        if !sep.is_empty() && !narrated && next[..next_end].starts_with([' ', '\t']) && !next[..next_end].trim().is_empty() {
            let indent = next[..next_end].len() - next[..next_end].trim_start().len();
            return Some((1 + indent, 1 + next_end));
        }
        // "Here is the password:\n\nHunter2xyz": one word or `code span` alone on the
        // first non-blank line that reads as a secret.
        if sep.is_empty() || narrated { return None; }
        let blank = rest.len() - rest.trim_start_matches(['\n', ' ', '\t']).len();
        let blank = rest[..blank].rfind('\n').map_or(0, |n| n + 1);
        let line = &rest[blank..];
        let line = &line[..line.find('\n').unwrap_or(line.len())];
        let alone = line.trim();
        let word = alone.trim_matches('`');
        if !word.is_empty() && !word.contains(char::is_whitespace) && (secret_like(word) || bare_password(word)) {
            let lead = line.len() - line.trim_start().len() + (alone.len() - alone.trim_start_matches('`').len());
            return Some((blank + lead, blank + lead + word.len()));
        }
        return None;
    }
    let first = rest.chars().next()?;
    // A marker already in the text ("password: [secret withheld] hunter2"): judge what follows it.
    // A loop, not recursion per marker: the depth stays one however many markers follow.
    let mut skip = 0;
    while let Some(after) = rest[skip..].strip_prefix(IS).or_else(|| rest[skip..].strip_prefix(IE)) {
        skip = rest.len() - after.trim_start_matches([' ', '\t']).len();
        // "password=[secret withheld] on the box": a tight value ends at the marker.
        if skip >= line_end || (tight && after.starts_with([' ', '\t'])) { return None; }
    }
    if skip > 0 { return label_value(name, prev, separator, &rest[skip..], line_end - skip).map(|(a, b)| (skip + a, skip + b)); }
    if first == '\u{1}' { return None; }
    // Escaped JSON (\"password\":\"x\"), triple quotes ("""x""") and doubled quotes (''x''):
    // the value runs to the same opener.
    if !narrated {
        for opener in ["\\\"", "\\'", "\"\"\"", "'''", "\"\"", "''"] {
            if rest[..line_end].starts_with(opener) && !rest[opener.len()..line_end].starts_with(['"', '\'']) {
                let body = opener.len();
                if let Some(n) = rest[body..line_end].find(opener).filter(|&n| n > 0) { return Some((body, body + n)); }
                if opener.len() == 3 {
                    // A multi-line triple-quoted value: to its closing quotes.
                    let close = rest[body..].find(opener).map_or(rest.len(), |n| body + n);
                    return (close > body).then_some((body, close));
                }
            }
        }
    }
    // A quoted value, to its closing quote (backslash escapes honoured), or to the end of the line.
    if matches!(first, '"' | '\'' | '`' | '“' | '‘') && !narrated {
        let close_quote = match first { '“' => '”', '‘' => '’', q => q };
        let open = first.len_utf8();
        if rest[..line_end].starts_with("```") {
            // Inline ```value``` on the label line; a fence opener alone is not a value.
            return rest[3..line_end].find("```").filter(|&n| n > 0).map(|n| (3, 3 + n));
        }
        let mut escaped = false;
        for (i, ch) in rest[open..line_end].char_indices() {
            if escaped { escaped = false; continue; }
            if ch == '\\' && first != '`' { escaped = true; continue; }
            if ch == close_quote { return (i > 0).then_some((open, open + i)); }
        }
        return (line_end > open).then_some((open, line_end));
    }
    let word_end = rest[..line_end].find(char::is_whitespace).unwrap_or(line_end);
    let word = &rest[..word_end];
    if reference(word.trim_matches(['"', '\'', '`'])) { return None; }
    if narrated {
        // A quoted or plain word that reads as a secret; prose is left alone.
        let bare = word.trim_matches(['"', '\'', '`']);
        // "the token for cortex is X", "password (root): X", "pw for the box: X":
        // a qualifier after the label; the separator that follows it decides.
        if sep.is_empty() && (matches!(bare.to_ascii_lowercase().as_str(), "for" | "of" | "on" | "at" | "in") || bare.starts_with('(')) {
            return qualified(name, prev, rest, line_end);
        }
        // "the password is 'correct horse'": a quoted value after is, was or to, to its closing quote.
        let verb = ["is", "was", "are", "were"].iter().any(|v| sep.starts_with(v)) || sep.ends_with("to");
        if verb && matches!(first, '"' | '\'' | '`' | '“' | '‘') && !rest[..line_end].starts_with("```") {
            let close_quote = match first { '“' => '”', '‘' => '’', q => q };
            let open = first.len_utf8();
            // The search ends at the next opening quote too, so a line of unclosed quotes stays linear.
            let stop = rest[open..line_end].find([close_quote, first]);
            if let Some(close) = stop.filter(|&n| n > 0 && rest[open + n..].starts_with(close_quote)) { return Some((open, open + close)); }
        }
        // "private key bytes: <value>": the value after the hand-on word is withheld whole.
        if bare.strip_suffix(':').is_some_and(|w| CHAIN.contains(&w.to_ascii_lowercase().as_str())) {
            let after = &rest[word_end..line_end];
            let lead = after.len() - after.trim_start().len();
            let value = after.trim();
            if value.is_empty() || (value.len() <= 12 && STATUS.contains(&value.to_ascii_lowercase().as_str())) { return None; }
            return Some((word_end + lead, word_end + lead + value.len()));
        }
        // A seed phrase is many plain words: after a narrated seed label the rest of the line is the phrase.
        if (name.contains("mnemonic") || name.contains("seed") || name.contains("recovery")) && !PROSE.contains(&bare) && !STATUS.contains(&bare) && !["ed", "ing", "ly"].iter().any(|e| bare.ends_with(e)) && bare.bytes().all(|b| b.is_ascii_lowercase()) {
            let value = rest[..line_end].trim_end();
            if value.contains(' ') { return Some((0, value.len())); }
        }
        // Not after "as": "log in as admin" names a role.
        let clause_end = bare.ends_with(['.', ',', ';', '!', '?', ')']) || rest[word_end..line_end].trim().is_empty();
        if !secret_like(bare) && !(verb && clause_end && bare_password(bare)) { return None; }
        let lead = word.len() - word.trim_start_matches(['"', '\'', '`']).len();
        let body = bare.trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
        return Some((lead, lead + body.len()));
    }
    if sep == "|" {
        // A header row ("| Key | Value |" over "|---|---|") names columns; it holds no value.
        let below = rest[line_end..].strip_prefix('\n').unwrap_or("");
        let below = below[..below.find('\n').unwrap_or(below.len())].trim();
        if below.starts_with('|') && below.contains("---") && below.bytes().all(|b| matches!(b, b'|' | b'-' | b':' | b' ' | b'\t')) { return None; }
        let cell = rest[..line_end].find('|').unwrap_or(line_end);
        let value = rest[..cell].trim_end();
        return (!value.is_empty()).then_some((0, value.len()));
    }
    // A YAML block scalar ("password: |" then indented lines): the block is the value.
    if !tight && matches!(rest[..line_end].trim(), "|" | "|-" | "|+" | ">" | ">-" | ">+") {
        let (mut pos, mut start, mut end) = (line_end, None, line_end);
        while rest[pos..].starts_with('\n') {
            let line_start = pos + 1;
            let line_stop = rest[line_start..].find('\n').map_or(rest.len(), |n| line_start + n);
            let line = &rest[line_start..line_stop];
            if !line.trim().is_empty() {
                if !line.starts_with([' ', '\t']) { break; }
                start.get_or_insert(line_start + line.len() - line.trim_start().len());
                end = line_start + line.trim_end().len();
            }
            pos = line_stop;
        }
        return start.map(|first| (first, end));
    }
    let end = if tight { word_end } else { line_end };
    let value = rest[..end].trim_end();
    if value.is_empty() { return None; }
    // "SSH key: ~/.ssh/id_ed25519" names a key file, not its contents.
    if (value.starts_with("~/") || value.starts_with('/')) && !value.contains(char::is_whitespace) && keyish { return None; }
    // "Token: see the docs above" points somewhere; it is not a value. Only the
    // first word is read, so a None here costs no scan of the line.
    if !tight && value.split_once(' ').is_some_and(|(w, _)| matches!(w.to_ascii_lowercase().as_str(), "see" | "check" | "ask" | "read" | "look" | "refer")) { return None; }
    // A status word is prose; "auth=on" is a switch, not a credential.
    if (!tight || name == "auth") && value.len() <= 12 && STATUS.contains(&value.trim_end_matches(['.', ',', ';', ':', '!', '?']).to_ascii_lowercase().as_str()) { return None; }
    // "tokens: 1234" and "keys: 3" are counts.
    if matches!(segments.last(), Some(&"tokens") | Some(&"keys")) && value.bytes().all(|b| b.is_ascii_digit() || b == b',') { return None; }
    // -H "X-API-Key: abc": the closing quote of a surrounding argument is not part of the value.
    let value = match value.chars().last() { Some(q @ ('"' | '\'')) if value.matches(q).count() % 2 == 1 && value.len() > 1 => &value[..value.len() - 1], _ => value };
    Some((0, value.len()))
}

/// Invisible formatting characters (zero-width space and joiners, bidi
/// controls, word joiner, byte-order mark) that could split a key so the
/// rules above miss it. Dropping them changes nothing a reader sees.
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

/// `text` cut to `limit` characters, never inside a marker: a cut that would
/// split `[secret withheld]` falls before it.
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

    #[test] fn passwords_are_redacted_and_the_text_around_them_kept() {
        for (input, gone) in [
            ("I set password=hunter22 on the test box.", "hunter22"),
            ("DB_PASSWORD: Tr0ub4dor&3 is in the env file", "Tr0ub4dor&3"),
            ("{\"password\": \"s3cr3t-pass\"}", "s3cr3t-pass"),
            ("the root password is Qx7-v9!m2", "Qx7-v9!m2"),
            ("mysql --password hunter22 -h db", "hunter22"),
            ("connect to postgres://app:pa55w0rd@db.example.net/app", "pa55w0rd"),
            ("passphrase = correct horse", "horse"),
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
            ("Password: correct horse battery staple", format!("Password: {SECRET}")),
            ("passphrase = correct horse battery staple", format!("passphrase = {SECRET}")),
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
            ("Cookie: sessionid=abcdef123456xyz", format!("Cookie: {SECRET}")),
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
            ("the password is letmein", format!("the password is {SECRET}")),
            ("the password is hunter.", format!("the password is {SECRET}.")),
            ("the api key is abcdefgh", format!("the api key is {SECRET}")),
            ("token is abcdefgh", format!("token is {SECRET}")),
            ("<password>hunter2</password>", format!("<password>{SECRET}</password>")),
            ("password：hunter2", format!("password：{SECRET}")),
            ("ed25519 private key bytes: 9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60", format!("ed25519 private key bytes: {SECRET}")),
            ("seed phrase: abandon abandon abandon about", format!("seed phrase: {SECRET}")),
            ("mnemonic: zoo zoo zoo wrong", format!("mnemonic: {SECRET}")),
            ("nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5", SECRET.to_owned()),
            ("ali\u{2024}ce@example.com", EMAIL.to_owned()),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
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
            ("password is 'correct horse'", format!("password is '{SECRET}'")),
            ("the key is \"correct horse battery\"", format!("the key is \"{SECRET}\"")),
            ("set the password to \"correct horse\"", format!("set the password to \"{SECRET}\"")),
            ("curl -u admin:hunter2 http://x", format!("curl -u admin:{SECRET} http://x")),
            ("curl --user admin:hunter2 http://x", format!("curl --user admin:{SECRET} http://x")),
            ("mysql -phunter2 -u root", format!("mysql -p{SECRET} -u root")),
            ("sshpass -p hunter2 ssh x", format!("sshpass -p {SECRET} ssh x")),
            ("htpasswd -b file user hunter2", format!("htpasswd -b file user {SECRET}")),
            ("key-3f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c", SECRET.to_owned()),
            ("alice\u{FF20}example.com", EMAIL.to_owned()),
            ("-H \"X-API-Key: abcdef123456\"", format!("-H \"X-API-Key: {SECRET}\"")),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        for keep in ["Keys: 3", "the token for this run is fine", "the password for the box is stored in the vault", "a key (the big one) opens it", "curl -u admin http://x", "keys for the test are listed below"] {
            assert_eq!(clean(keep), keep, "changed");
        }
    }

    #[test] fn review_7_leaks_are_closed() {
        for (input, expect) in [
            ("password: |\n  hunter2xyz\nnext: 1", format!("password: |\n  {SECRET}\nnext: 1")),
            ("token: >-\n  abc\n  def\n\nafter", format!("token: >-\n  {SECRET}\n\nafter")),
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
        assert_eq!(clean("Password: hunter2. Everything else here is fine."), format!("Password: {SECRET}"));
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
            ("curl -u 'admin:hunter 2' x", format!("curl -u 'admin:{SECRET}' x")),
            ("curl -uadmin:hunter2 x", format!("curl -uadmin:{SECRET} x")),
            ("redis-cli -a hunter2 ping", format!("redis-cli -a {SECRET} ping")),
            ("Passcode: 482913", format!("Passcode: {SECRET}")),
            ("<td>password</td><td>hunter2</td>", format!("<td>password</td><td>{SECRET}</td>")),
            ("password: hu. Nter2", format!("password: {SECRET}")),
            ("Mail me at git@alice.com: thanks", format!("Mail me at {EMAIL}: thanks")),
            ("12345+alice@users.noreply.github.com", EMAIL.to_owned()),
            ("o'brien@example.com", EMAIL.to_owned()),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
    }

    #[test] fn review_9_leaks_are_closed() {
        for (input, expect) in [
            ("password=“hunter 22”", format!("password=“{SECRET}”")),
            ("the key is ‘correct horse’", format!("the key is ‘{SECRET}’")),
            ("Authorization: Bearer abcdefghijklmnop", format!("Authorization: Bearer {SECRET}")),
            ("bearer AbcdefghijklmnopQRS", format!("bearer {SECRET}")),
            ("password:\u{00A0}hunter2", format!("password: {SECRET}")),
            ("the credentials are admin/hunter2", format!("the credentials are {SECRET}")),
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
        for keep in ["SSH key: ~/.ssh/id_ed25519", "bearer tokens are short-lived", "Tests pass: 33/33"] {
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
            ("Authorization: Bearer abc", format!("Authorization: Bearer {SECRET}")),
            ("docker login -p s3cret registry.example", format!("docker login -p {SECRET} registry.example")),
            ("the mnemonic is abandon ability able about", format!("the mnemonic is {SECRET}")),
            ("OTP: 123456", format!("OTP: {SECRET}")),
            ("2FA code 123456", format!("2FA code {SECRET}")),
        ] {
            assert_eq!(public_text(input, 4000).unwrap(), expect, "{input}");
        }
        // A marker another rule just wrote ends that value: the host and the other parameters publish.
        assert_eq!(clean("https://example.com/?api_key=abc&x=1"), format!("https://example.com/?api_key={SECRET}&x=1"));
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
