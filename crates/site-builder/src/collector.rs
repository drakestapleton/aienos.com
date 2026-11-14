//! Project progress for /progress/. `progress` reads every public project repository from the
//! local Radicle storage and writes `public/data/project-progress.json` (schemaVersion 2), the
//! file `public/js/project-progress.js` draws.
//!
//! The repositories are the public repository table (`data/public-repos.md`, the forge table).
//! Every figure comes from a public record: Git objects at each repository's canonical default
//! branch in the Radicle storage, its Radicle patches (read with `rad cob`), and the GitHub-era
//! pull request and Actions record up to 2026-10-01 (`scripts/progress/github-era.json`), which
//! Radicle does not carry and which is kept exactly as it was collected. Nothing here estimates
//! or fills in a number, and nothing here uses the network. A snapshot that does not reconcile
//! is refused before it is written, so a failed refresh leaves the last good file in place.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

/// Every named project repository on the public Radicle table: the project name the page shows
/// (and the Core and Sites groups match on), then its name in that table and on the forge. Some
/// still carry the `-mv` suffix of the GitHub retired-name block; when a name changes, that is a
/// one-line edit here. Other repositories in the table that match the name rule are read as
/// well, under their Radicle name.
pub const REPOS: &[(&str, &str)] = &[
    ("aien-sovereign-core", "aien-sovereign-core-mv"),
    ("aienux", "aienux"),
    ("omega", "omega-mv"),
    ("physics", "physics-mv"),
    ("aien-protocols", "aien-protocols-mv"),
    ("aien-architecture", "aien-architecture-mv"),
    ("benchmarks", "benchmarks-mv"),
    ("aegis-runtime", "aegis-runtime-mv"),
    ("spark-rsi", "spark-rsi-mv"),
    ("aienos.com", "aienos.com"),
    (".github", ".github"),
    ("interplane", "interplane-mv"),
    ("synapse", "synapse"),
    ("interplane.io", "interplane.io"),
];
/// The public Radicle table: `| repo | rad:RID | default branch |`.
const TABLE: &str = include_str!("../../../data/public-repos.md");
/// Local-only repositories: never read, whatever a table says.
const NEVER_READ: &[&str] = &["omega-pearl", "aien-crypto"];
const NEVER_READ_RID_PREFIX: &str = "z2ft64";
/// The GitHub-era pull request and Actions record (see the module notes).
const GITHUB_ERA: &str = include_str!("../../../scripts/progress/github-era.json");
const PATCH_TYPE: &str = "xyz.radicle.patch";
pub const TIMEZONE: &str = "America/Chicago";

const EXTENSIONS: &[(&str, &str)] = &[
    (".rs", "Rust"), (".c", "C"), (".h", "C"), (".inc", "C"), (".mojo", "Mojo"), (".py", "Python"),
    (".sh", "Shell"), (".bash", "Shell"), (".js", "Web"), (".mjs", "Web"), (".cjs", "Web"), (".jsx", "Web"),
    (".ts", "Web"), (".tsx", "Web"), (".html", "Web"), (".css", "Web"), (".S", "Assembly"), (".s", "Assembly"),
    (".asm", "Assembly"), (".cu", "CUDA"), (".cuh", "CUDA"), (".cc", "C++"), (".cpp", "C++"), (".hpp", "C++"),
    (".zig", "Zig"),
];
/// A path with any of these directory names (any case) is not measured.
const EXCLUDED_DIRS: &[&str] = &[
    "vendor", "vendored", "third_party", "third-party", "node_modules", "target", "dist", "build", "generated",
    "evidence", "receipts", "artifacts", "data", "results", "fixtures",
];
/// `aienux` is the kernel. A repository named `aienos` is still read as its own
/// Core project. ADR 0045 retired aien-dev/aienix: it is not the core tree.
/// Sovereign Intelligence (aien-dev/sovereign-intelligence) is the whole system,
/// and AienOS is only the operating-system layer.
const CORE_NAMES: &[&str] = &["aien-sovereign-core", "aienux", "aienos", "omega", "physics", "forge", "atlas", "aien-protocols", "aien-architecture", "benchmarks"];
const SITE_NAMES: &[&str] = &["aienos.com", "drakestapleton.com", "interplane.io", ".github", "aien-dev"];

/// A repository the collector reads.
#[derive(Debug)]
struct Target {
    /// The project name the page shows.
    name: String,
    /// Its name in the public Radicle table and on the forge.
    repo: String,
    /// Its Radicle ID, without `rad:`.
    rid: &'static str,
    /// The default branch the table records.
    branch: String,
}

fn valid_branch(b: &str) -> bool {
    !b.is_empty() && !b.contains("..") && b.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'/'))
}

/// The readable rows of a public table, `(repo, rid, default branch)`: every three-cell
/// `| repo | rad:RID | branch |` row whose RID is the one the forge table holds for that repo.
/// A row marked PRIVATE or WITHDRAWN and the local-only repositories are dropped.
fn table_rows(table: &str) -> Vec<(String, &'static str, String)> {
    table
        .lines()
        .filter_map(|l| {
            let cells: Vec<&str> = l.trim().strip_prefix('|')?.strip_suffix('|')?.split('|').map(str::trim).collect();
            let [repo, rid, branch] = cells[..] else { return None };
            if cells.iter().any(|c| c.contains("PRIVATE") || c.contains("WITHDRAWN")) || NEVER_READ.contains(&repo) {
                return None;
            }
            let known = crate::forge::rid(repo)?;
            let ok = rid.strip_prefix("rad:") == Some(known)
                && !known.starts_with(NEVER_READ_RID_PREFIX)
                && valid_repo_name(repo)
                && valid_branch(branch);
            ok.then(|| (repo.to_string(), known, branch.to_string()))
        })
        .collect()
}

/// Pick the repositories to read from the public table rows. A repository in REPOS is read
/// under its project name. Any other repository that matches the name rule is read under its
/// Radicle name, unless a REPOS entry was found under that project name. Returns the targets
/// in table order and the REPOS entries the table does not hold.
fn select_targets(rows: &[(String, &'static str, String)]) -> (Vec<Target>, Vec<String>) {
    let mapped = |repo: &str| REPOS.iter().find(|(_, r)| *r == repo).map(|(p, _)| *p);
    let found: HashSet<&str> = rows.iter().filter_map(|(repo, _, _)| mapped(repo)).collect();
    let mut targets = Vec::new();
    for (repo, rid, branch) in rows {
        let name = match mapped(repo) {
            Some(project) => project.to_string(),
            None if project_named(repo) && !found.contains(repo.as_str()) => repo.clone(),
            None => continue,
        };
        targets.push(Target { name, repo: repo.clone(), rid: *rid, branch: branch.clone() });
    }
    let missing = REPOS.iter().filter(|(p, _)| !found.contains(p)).map(|(p, r)| format!("{r} ({p})")).collect();
    (targets, missing)
}

/// The group the page files a repository under, by project name.
fn group_of(name: &str, archived: bool) -> &'static str {
    if archived {
        "Archived"
    } else if CORE_NAMES.contains(&name) {
        "Core"
    } else if SITE_NAMES.contains(&name) {
        "Sites"
    } else {
        "Experimental"
    }
}

/// The name rule for automatically discovered project repositories.
fn project_named(name: &str) -> bool {
    let word = |w: &str| name == w || name.starts_with(&format!("{w}-"));
    name.starts_with("aien-")
        || name.starts_with("aienos")
        || ["aegis-", "spark-", "cortex-", "crumb-"].iter().any(|p| name.starts_with(p))
        || ["omega", "forge", "physics", "atlas"].iter().any(|w| word(w))
}

// ---------------------------------------------------------------------------------------------
// Time. No time crate: civil dates from day numbers, and the US daylight saving rules for
// America/Chicago written out (UTC-6 standard, UTC-5 daylight).
// ---------------------------------------------------------------------------------------------

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    days_from_civil(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1) - days_from_civil(y, m, 1)
}

/// 0 = Sunday. 1970-01-01 was a Thursday.
fn weekday(days: i64) -> i64 {
    (days + 4).rem_euclid(7)
}

fn nth_sunday(y: i64, m: i64, n: i64) -> i64 {
    let first = days_from_civil(y, m, 1);
    first + (7 - weekday(first)) % 7 + 7 * (n - 1)
}

fn last_sunday(y: i64, m: i64) -> i64 {
    let last = days_from_civil(y, m, 1) + days_in_month(y, m) - 1;
    last - weekday(last)
}

/// UTC offset of America/Chicago, in seconds, at a UTC instant. Daylight time starts at
/// 02:00 standard (08:00 UTC) and ends at 02:00 daylight (07:00 UTC).
/// 2007 onward: second Sunday of March to first Sunday of November (Energy Policy Act 2005).
/// 1987 to 2006: first Sunday of April to last Sunday of October.
/// 1967 to 1986: last Sunday of April to last Sunday of October (the 1974 and 1975 emergency
/// dates are not modelled). Before 1967: standard time only. Measured history starts in 2026.
pub fn chicago_offset(unix_secs: i64) -> i64 {
    let (y, _, _) = civil_from_days(unix_secs.div_euclid(86_400));
    let (start, end) = if y >= 2007 {
        (nth_sunday(y, 3, 2), nth_sunday(y, 11, 1))
    } else if y >= 1987 {
        (nth_sunday(y, 4, 1), last_sunday(y, 10))
    } else if y >= 1967 {
        (last_sunday(y, 4), last_sunday(y, 10))
    } else {
        return -6 * 3600;
    };
    let (start, end) = (start * 86_400 + 8 * 3600, end * 86_400 + 7 * 3600);
    if unix_secs >= start && unix_secs < end { -5 * 3600 } else { -6 * 3600 }
}

fn ymd(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The America/Chicago calendar day of a UTC instant given in milliseconds.
pub fn day_ms(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    ymd((secs + chicago_offset(secs)).div_euclid(86_400))
}

/// Milliseconds since the epoch for `YYYY-MM-DD` (midnight UTC) or
/// `YYYY-MM-DDTHH:MM:SS[.fraction](Z|+HH:MM|-HH:MM)`. A time without a zone is refused.
pub fn parse_time_ms(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |from: usize, to: usize| -> Option<i64> {
        let part = b.get(from..to)?;
        if part.iter().all(u8::is_ascii_digit) { std::str::from_utf8(part).ok()?.parse().ok() } else { None }
    };
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    if b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') || !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    let date_ms = days_from_civil(y, m, d) * 86_400_000;
    if b.len() == 10 {
        return Some(date_ms);
    }
    if b.get(10) != Some(&b'T') || b.get(13) != Some(&b':') || b.get(16) != Some(&b':') {
        return None;
    }
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    let mut rest = &s[19..];
    let mut millis = 0;
    if let Some(frac) = rest.strip_prefix('.') {
        let digits = frac.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let first3: String = frac[..digits].chars().chain("00".chars()).take(3).collect();
        millis = first3.parse::<i64>().ok()?;
        rest = &frac[digits..];
    }
    let offset_secs = match rest {
        "Z" | "z" => 0,
        _ => {
            let rb = rest.as_bytes();
            if rb.len() != 6 || rb[3] != b':' || !(rb[0] == b'+' || rb[0] == b'-') {
                return None;
            }
            let oh: i64 = rest[1..3].parse().ok()?;
            let om: i64 = rest[4..6].parse().ok()?;
            if !rest[1..3].bytes().chain(rest[4..6].bytes()).all(|c| c.is_ascii_digit()) || oh > 23 || om > 59 {
                return None;
            }
            (oh * 3600 + om * 60) * if rb[0] == b'-' { -1 } else { 1 }
        }
    };
    Some(date_ms + ((hh * 3600 + mm * 60 + ss) - offset_secs) * 1000 + millis)
}

/// `2026-10-16T17:04:05.123Z`, the shape JavaScript's `toISOString` writes.
pub fn iso_ms(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let rem = secs.rem_euclid(86_400);
    format!(
        "{}T{:02}:{:02}:{:02}.{:03}Z",
        ymd(secs.div_euclid(86_400)),
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60,
        ms.rem_euclid(1000)
    )
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------------------------
// Measurement boundaries.
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Source,
    Test,
    Docs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub kind: Kind,
    pub lang: &'static str,
}

/// Node's `path.posix.extname`: from the last dot of the last component, unless that dot opens
/// the name (`.bashrc`) or the name is `..`.
fn extname(file: &str) -> &str {
    let base = file.rsplit('/').next().unwrap_or(file);
    match base.rfind('.') {
        Some(0) | None => "",
        Some(_) if base == ".." => "",
        Some(i) => &base[i..],
    }
}

fn excluded(file: &str) -> bool {
    file.split('/').any(|part| EXCLUDED_DIRS.iter().any(|d| part.eq_ignore_ascii_case(d)))
}

/// Test footprint by file-path naming: a `test`/`tests` directory or name, `test_*`, `*_test(s)`,
/// or `*.test.*` / `*.spec.*` (any case).
fn test_path(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    if lower.contains(".test.") || lower.contains(".spec.") {
        return true;
    }
    lower.split('/').any(|part| {
        part.char_indices()
            .filter(|(_, c)| *c == '.')
            .map(|(i, _)| i)
            .chain(std::iter::once(part.len()))
            .any(|cut| {
                let p = &part[..cut];
                p == "test" || p == "tests" || p.starts_with("test_") || p.ends_with("_test") || p.ends_with("_tests")
            })
    })
}

pub fn classify(file: &str, mode: &str) -> Option<Spec> {
    if mode == "120000" || excluded(file) {
        return None;
    }
    let ext = extname(file);
    if let Some((_, lang)) = EXTENSIONS.iter().find(|(e, _)| *e == ext) {
        return Some(Spec { kind: if test_path(file) { Kind::Test } else { Kind::Source }, lang });
    }
    let lower = ext.to_ascii_lowercase();
    if [".md", ".rst", ".txt"].contains(&lower.as_str()) && !["LICENSE", "NOTICE", "COPYING"].iter().any(|w| file.contains(w)) {
        return Some(Spec { kind: Kind::Docs, lang: "Docs" });
    }
    None
}

/// Physical lines: newline count, plus one for an unterminated last line. A blob with a NUL
/// byte is binary and counts zero.
pub fn physical_lines(bytes: &[u8]) -> u64 {
    if bytes.contains(&0) {
        return 0;
    }
    let lines = bytes.iter().filter(|b| **b == b'\n').count() as u64;
    lines + u64::from(bytes.last().is_some_and(|b| *b != b'\n'))
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub oid: String,
    pub kind: Kind,
    pub lang: &'static str,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Size {
    pub source: u64,
    pub test: u64,
    pub docs: u64,
    pub files: u64,
    pub testfiles: u64,
    pub docfiles: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    pub size: Size,
    pub langs: BTreeMap<String, u64>,
}

impl Counts {
    fn add(&mut self, other: &Counts) {
        let (a, b) = (&mut self.size, &other.size);
        a.source += b.source;
        a.test += b.test;
        a.docs += b.docs;
        a.files += b.files;
        a.testfiles += b.testfiles;
        a.docfiles += b.docfiles;
        for (lang, n) in &other.langs {
            *self.langs.entry(lang.clone()).or_insert(0) += n;
        }
    }
}

/// Sum a tree's measured blobs. `seen` is shared across every repository of one snapshot, so
/// a blob with identical content in two repositories (or twice in one) is counted once.
pub fn count_entries(entries: &[Entry], blob_lines: &HashMap<String, u64>, seen: &mut HashSet<String>) -> Result<Counts, String> {
    let mut c = Counts::default();
    for e in entries {
        if !seen.insert(e.oid.clone()) {
            continue;
        }
        let lines = *blob_lines.get(&e.oid).ok_or("Invalid blob line count")?;
        match e.kind {
            Kind::Source => c.size.source += lines,
            Kind::Test => c.size.test += lines,
            Kind::Docs => c.size.docs += lines,
        }
        if e.kind == Kind::Docs {
            c.size.docfiles += 1;
        } else {
            c.size.files += 1;
            if e.kind == Kind::Test {
                c.size.testfiles += 1;
            }
            *c.langs.entry(e.lang.to_string()).or_insert(0) += lines;
        }
    }
    Ok(c)
}

// ---------------------------------------------------------------------------------------------
// Snapshot validation: refuse before writing.
// ---------------------------------------------------------------------------------------------

const REQUIRED: &[&str] = &["source", "test", "docs", "loc", "files", "testfiles", "docfiles", "repos", "commits", "prs", "merged", "ci"];

/// JavaScript's `Number.isSafeInteger(x) && x >= 0`.
fn safe_count(v: Option<&Value>) -> Option<u64> {
    let v = v?;
    if let Some(n) = v.as_u64() {
        return (n < (1u64 << 53)).then_some(n);
    }
    let f = v.as_f64()?;
    (f >= 0.0 && f.fract() == 0.0 && f <= ((1u64 << 53) - 1) as f64).then_some(f as u64)
}

fn is_day(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

/// `rad:` and a base58 Radicle ID, as the page's RID pattern.
fn valid_rid(rid: &str) -> bool {
    rid.strip_prefix("rad:z")
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() && !matches!(c, b'0' | b'O' | b'I' | b'l')))
}

/// An event or activity link: plain text (""), or a page on the forge, as the page's SOURCE_URL.
fn valid_source_link(url: &str) -> bool {
    url.is_empty()
        || url.strip_prefix(crate::forge::FORGE).and_then(|r| r.strip_prefix('/')).is_some_and(|path| {
            path.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'/'))
                && path.split('/').all(|seg| !seg.is_empty() && !seg.chars().all(|c| c == '.'))
        })
}

pub fn validate_snapshot(data: &Value) -> Result<(), String> {
    let series = data.get("series").and_then(Value::as_array).filter(|a| !a.is_empty());
    let repos = data.get("repos").and_then(Value::as_array).filter(|a| !a.is_empty());
    let asof_ok = data.get("asof").and_then(Value::as_str).and_then(parse_time_ms).is_some();
    let (Some(series), Some(repos), true) = (series, repos, asof_ok) else {
        return Err("Empty or invalid snapshot".into());
    };
    let mut prev = String::new();
    for row in series {
        let date = row.get("date").and_then(Value::as_str).unwrap_or("");
        if !is_day(date) || date <= prev.as_str() {
            return Err("Unordered snapshot dates".into());
        }
        prev = date.to_string();
        let mut m = HashMap::new();
        for key in REQUIRED {
            let n = safe_count(row.get(*key)).ok_or_else(|| format!("Missing or invalid metric: {key}"))?;
            m.insert(*key, n);
        }
        if m["loc"] != m["source"] + m["test"] || m["merged"] > m["prs"] || m["testfiles"] > m["files"] {
            return Err("Snapshot totals do not reconcile".into());
        }
        let langs = row.get("langs").and_then(Value::as_object).ok_or("Language total mismatch")?;
        let total: f64 = langs.values().map(|v| v.as_f64().unwrap_or(f64::NAN)).sum();
        if total != m["loc"] as f64 {
            return Err("Language total mismatch".into());
        }
    }
    let latest = series.last().expect("non-empty");
    let summary = data.get("summary").ok_or("Summary differs from the latest snapshot: source")?;
    for key in REQUIRED {
        if summary.get(*key) != latest.get(*key) {
            return Err(format!("Summary differs from the latest snapshot: {key}"));
        }
    }
    let names: HashSet<&str> = repos.iter().filter_map(|r| r.get("name").and_then(Value::as_str)).collect();
    if names.len() != repos.len() {
        return Err("Duplicate repositories".into());
    }
    let sum = |key: &str| -> f64 { repos.iter().map(|r| r.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)).sum() };
    let summary_n = |key: &str| summary.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
    if summary_n("prs") != sum("prCount") {
        return Err("PR totals do not reconcile".into());
    }
    if summary_n("ci") != sum("ciCount") {
        return Err("CI totals do not reconcile".into());
    }
    let conclusions: f64 = data
        .get("ciConclusions")
        .and_then(Value::as_object)
        .map(|o| o.values().map(|v| v.as_f64().unwrap_or(f64::NAN)).sum())
        .unwrap_or(f64::NAN);
    if summary_n("ci") != conclusions {
        return Err("CI conclusions do not reconcile".into());
    }
    for repo in repos {
        let head = repo.get("head").and_then(Value::as_str).unwrap_or("");
        if head.len() != 40 || !head.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
            return Err("Missing pinned head".into());
        }
        // Snapshots written before 2026-10-17 carry no link, and a repository with no Radicle
        // copy carries none; a link that is present must be a forge or Radicle repository page.
        if let Some(url) = repo.get("url") {
            if !url.as_str().is_some_and(crate::forge::valid_repo_link) {
                return Err("Invalid repository link".into());
            }
        }
        if let Some(rid) = repo.get("rid") {
            if !rid.as_str().is_some_and(valid_rid) {
                return Err("Invalid Radicle ID".into());
            }
        }
        // A recorded-only row has no Radicle copy, so it carries no link and no Radicle ID.
        if let Some(day) = repo.get("recorded") {
            if !day.as_str().is_some_and(is_day) || repo.get("url").is_some() || repo.get("rid").is_some() {
                return Err("Invalid recorded repository".into());
            }
        }
    }
    // The page refuses a dataset with any other link; refuse it here first.
    for list in ["events", "activity"] {
        for item in data.get(list).and_then(Value::as_array).into_iter().flatten() {
            if !item.get("url").and_then(Value::as_str).is_some_and(valid_source_link) {
                return Err(format!("Invalid {list} link"));
            }
            if let Some(rid) = item.get("rid") {
                if !rid.as_str().is_some_and(valid_rid) {
                    return Err(format!("Invalid {list} Radicle ID"));
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Git: the Radicle storage and the objects inside it.
// ---------------------------------------------------------------------------------------------

fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .arg(format!("--git-dir={}", dir.display()))
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {} failed in {}: {}", args.join(" "), dir.display(), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout)
}

#[derive(Debug, Clone)]
struct Commit {
    sha: String,
    ts: i64,
    date: String,
}

fn commits_at(dir: &Path, head: &str, first_parent: bool) -> Result<Vec<Commit>, String> {
    let mut args = vec!["log"];
    if first_parent {
        args.push("--first-parent");
    }
    args.extend(["--format=%H%x09%ct", head]);
    let text = String::from_utf8(git(dir, &args)?).map_err(|_| "git log is not UTF-8")?;
    text.lines()
        .filter(|l| !l.is_empty())
        .map(|line| {
            let (sha, ts) = line.split_once('\t').ok_or("Malformed git log line")?;
            let ts: i64 = ts.parse().map_err(|_| "Malformed git log time")?;
            Ok(Commit { sha: sha.to_string(), ts, date: day_ms(ts * 1000) })
        })
        .collect()
}

/// Parse `git cat-file --batch` output for `oids`, in order, storing each blob's line count.
pub fn read_blob_batch<R: BufRead>(mut out: R, oids: &[String], cache: &mut HashMap<String, u64>) -> Result<(), String> {
    let mut header = Vec::new();
    let mut body = Vec::new();
    for oid in oids {
        header.clear();
        out.read_until(b'\n', &mut header).map_err(|e| e.to_string())?;
        if header.last() != Some(&b'\n') {
            return Err("Truncated Git blob batch".into());
        }
        let text = String::from_utf8_lossy(&header[..header.len() - 1]).to_string();
        let parts: Vec<&str> = text.split(' ').collect();
        let size = parts.get(2).and_then(|s| s.parse::<usize>().ok());
        let (Some(size), true) = (size, parts.len() == 3 && parts[0] == oid && parts[1] == "blob") else {
            return Err("Malformed Git blob batch".into());
        };
        body.resize(size + 1, 0);
        out.read_exact(&mut body).map_err(|_| "Malformed Git blob batch")?;
        cache.insert(oid.clone(), physical_lines(&body[..size]));
    }
    Ok(())
}

fn cat_blobs(dir: &Path, oids: &[String], cache: &mut HashMap<String, u64>) -> Result<(), String> {
    let mut child = Command::new("git")
        .arg(format!("--git-dir={}", dir.display()))
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run git: {e}"))?;
    let mut stdin = child.stdin.take().expect("piped");
    let input: String = oids.iter().map(|o| format!("{o}\n")).collect();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let parsed = read_blob_batch(BufReader::with_capacity(1 << 20, child.stdout.take().expect("piped")), oids, cache);
    let wrote = writer.join().map_err(|_| "git cat-file writer panicked")?;
    let status = child.wait().map_err(|e| e.to_string())?;
    parsed?;
    wrote.map_err(|e| format!("git cat-file input: {e}"))?;
    if !status.success() {
        return Err(format!("git cat-file failed in {}", dir.display()));
    }
    Ok(())
}

/// Measured blobs of one tree. Trees are cached per repository and commit, blob line counts
/// per object id (identical content has an identical id in every repository).
fn read_entries(
    repo: &Repo,
    head: &str,
    blobs: &mut HashMap<String, u64>,
    trees: &mut HashMap<String, Rc<Vec<Entry>>>,
) -> Result<Rc<Vec<Entry>>, String> {
    let key = format!("{}:{}", repo.name, head);
    if let Some(t) = trees.get(&key) {
        return Ok(t.clone());
    }
    let listing = git(&repo.dir, &["ls-tree", "-r", "-z", head])?;
    let mut entries = Vec::new();
    for row in listing.split(|b| *b == 0) {
        if row.is_empty() {
            continue;
        }
        let row = String::from_utf8_lossy(row);
        let (meta, file) = row.split_once('\t').ok_or("Malformed git ls-tree row")?;
        let mut it = meta.split(' ');
        let (mode, kind, oid) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
        if kind == "blob" {
            if let Some(spec) = classify(file, mode) {
                entries.push(Entry { oid: oid.to_string(), kind: spec.kind, lang: spec.lang });
            }
        }
    }
    let mut missing: Vec<String> = Vec::new();
    let mut queued = HashSet::new();
    for e in &entries {
        if !blobs.contains_key(&e.oid) && queued.insert(e.oid.clone()) {
            missing.push(e.oid.clone());
        }
    }
    if !missing.is_empty() {
        cat_blobs(&repo.dir, &missing, blobs)?;
    }
    let entries = Rc::new(entries);
    trees.insert(key, entries.clone());
    Ok(entries)
}

// ---------------------------------------------------------------------------------------------
// Radicle: the storage, identities and patches, read locally through `rad`.
// ---------------------------------------------------------------------------------------------

/// The Radicle storage, where `rad` finds it: `$RAD_HOME/storage`, else `~/.radicle/storage`.
fn storage_dir() -> Result<PathBuf, String> {
    if let Some(home) = std::env::var_os("RAD_HOME") {
        return Ok(PathBuf::from(home).join("storage"));
    }
    let home = std::env::var_os("HOME").ok_or("Neither RAD_HOME nor HOME is set")?;
    Ok(PathBuf::from(home).join(".radicle/storage"))
}

fn rad(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("rad")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run rad: {e}"))?;
    if !out.status.success() {
        return Err(format!("rad {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout)
}

fn is_oid(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// The merge of a merged patch.
#[derive(Debug, Clone, PartialEq)]
struct Merge {
    ms: i64,
    day: String,
    commit: String,
}

/// A Radicle patch, as `rad cob show --format json` prints it.
#[derive(Debug, Clone, PartialEq)]
struct Patch {
    id: String,
    title: Value,
    /// draft, open, archived or merged.
    status: String,
    created_ms: i64,
    created_day: String,
    merge: Option<Merge>,
}

/// Parse one patch. A patch's ID is the ID of its root revision, and it was opened at that
/// revision's time. A merged patch was merged when the commit its state names was merged (the
/// earliest such merge when several delegates merged it).
fn parse_patch(id: &str, v: &Value) -> Result<Patch, String> {
    let bad = |what: &str| format!("Patch {id}: {what}");
    if !is_oid(id) {
        return Err(bad("invalid ID"));
    }
    let created_ms = v
        .get("revisions")
        .and_then(|r| r.get(id))
        .and_then(|r| r.get("timestamp"))
        .and_then(Value::as_i64)
        .filter(|t| *t > 0)
        .ok_or_else(|| bad("no root revision"))?;
    let status = v.pointer("/state/status").and_then(Value::as_str).ok_or_else(|| bad("no state"))?.to_string();
    if !matches!(status.as_str(), "draft" | "open" | "archived" | "merged") {
        return Err(bad("unknown state"));
    }
    let merge = if status == "merged" {
        let commit = v.pointer("/state/commit").and_then(Value::as_str).filter(|c| is_oid(c)).ok_or_else(|| bad("merged without a commit"))?;
        let ms = v
            .get("merges")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(_, m)| m.get("commit").and_then(Value::as_str) == Some(commit))
            .filter_map(|(_, m)| m.get("timestamp").and_then(Value::as_i64))
            .filter(|t| *t > 0)
            .min()
            .ok_or_else(|| bad("merged without a merge record"))?;
        Some(Merge { ms, day: day_ms(ms), commit: commit.to_string() })
    } else {
        None
    };
    Ok(Patch { id: id.to_string(), title: v.get("title").cloned().unwrap_or(Value::Null), status, created_ms, created_day: day_ms(created_ms), merge })
}

/// Every patch of a repository, read from the local storage.
fn read_patches(rid: &str) -> Result<Vec<Patch>, String> {
    let repo = format!("rad:{rid}");
    let list = String::from_utf8(rad(&["cob", "list", "--repo", &repo, "--type", PATCH_TYPE])?).map_err(|_| "rad cob list is not UTF-8")?;
    let ids: Vec<&str> = list.split_whitespace().collect();
    let mut patches = Vec::with_capacity(ids.len());
    for chunk in ids.chunks(64) {
        let mut args = vec!["cob", "show", "--repo", repo.as_str(), "--type", PATCH_TYPE, "--format", "json"];
        for id in chunk {
            args.extend(["--object", id]);
        }
        let text = String::from_utf8(rad(&args)?).map_err(|_| "rad cob show is not UTF-8")?;
        let rows: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        if rows.len() != chunk.len() {
            return Err(format!("rad cob show printed {} of {} patches of {repo}", rows.len(), chunk.len()));
        }
        // One JSON object per line, in the order asked; parse_patch checks each against its ID.
        for (id, row) in chunk.iter().zip(rows) {
            let v: Value = serde_json::from_str(row).map_err(|e| format!("rad cob show sent bad JSON for {id}: {e}"))?;
            patches.push(parse_patch(id, &v)?);
        }
    }
    Ok(patches)
}

// ---------------------------------------------------------------------------------------------
// The GitHub-era record.
// ---------------------------------------------------------------------------------------------

/// The pull request and Actions figures GitHub held up to the move, as collected then.
struct GithubEra {
    /// Its last day; Radicle patches count only after it.
    last: String,
    /// Per day: prs, merged, ci, ciDaily.
    days: BTreeMap<String, [u64; 4]>,
    ci_conclusions: BTreeMap<String, u64>,
    /// Repository rows as collected then.
    repos: Vec<Value>,
    activity: Vec<Activity>,
}

impl GithubEra {
    fn day(&self, date: &str) -> Result<[u64; 4], String> {
        match self.days.get(date) {
            Some(d) => Ok(*d),
            None if self.days.keys().next().is_some_and(|first| date < first.as_str()) => Ok([0; 4]),
            None => Err(format!("The GitHub-era record has no day {date}")),
        }
    }

    fn row(&self, name: &str) -> Option<&Value> {
        self.repos.iter().find(|r| r.get("name").and_then(Value::as_str) == Some(name))
    }
}

/// Read the record and check that it reconciles with itself.
fn github_era(text: &str) -> Result<GithubEra, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("The GitHub-era record is not JSON: {e}"))?;
    let last = s(&v, "last").filter(|d| is_day(d)).ok_or("The GitHub-era record has no last day")?;
    let mut days = BTreeMap::new();
    for row in v.get("series").and_then(Value::as_array).ok_or("The GitHub-era record has no series")? {
        let date = s(row, "date").filter(|d| is_day(d) && *d <= last).ok_or("Invalid GitHub-era day")?;
        let n = |k: &str| safe_count(row.get(k)).ok_or_else(|| format!("Invalid GitHub-era {k} on {date}"));
        let day = [n("prs")?, n("merged")?, n("ci")?, n("ciDaily")?];
        if day[1] > day[0] || days.insert(date.clone(), day).is_some() {
            return Err(format!("Invalid GitHub-era day {date}"));
        }
    }
    let end = *days.get(&last).ok_or("The GitHub-era record lacks its last day")?;
    let ci_conclusions: BTreeMap<String, u64> =
        serde_json::from_value(v.get("ciConclusions").cloned().unwrap_or(Value::Null)).map_err(|_| "Invalid GitHub-era CI conclusions")?;
    let repos = v.get("repos").and_then(Value::as_array).cloned().ok_or("The GitHub-era record has no repositories")?;
    let sum = |k: &str| repos.iter().map(|r| safe_count(r.get(k))).sum::<Option<u64>>();
    if sum("prCount") != Some(end[0]) || sum("mergedCount") != Some(end[1]) || sum("ciCount") != Some(end[2]) || ci_conclusions.values().sum::<u64>() != end[2] {
        return Err("The GitHub-era record does not reconcile".into());
    }
    let activity = serde_json::from_value(v.get("activity").cloned().unwrap_or_else(|| Value::Array(vec![])))
        .map_err(|e| format!("Invalid GitHub-era activity: {e}"))?;
    Ok(GithubEra { last, days, ci_conclusions, repos, activity })
}

// ---------------------------------------------------------------------------------------------
// Collection.
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Repo {
    name: String,
    repo: String,
    rid: &'static str,
    dir: PathBuf,
    head: String,
    branch: String,
    commits: Vec<Commit>,
    fp: Vec<Commit>,
    patches: Vec<Patch>,
    group: &'static str,
    first: String,
    last: String,
}

#[derive(Serialize)]
struct Row {
    date: String,
    #[serde(flatten)]
    size: Size,
    langs: BTreeMap<String, u64>,
    loc: u64,
    repos: u64,
    commits: u64,
    daily: u64,
    prs: u64,
    merged: u64,
    ci: u64,
    #[serde(rename = "ciDaily")]
    ci_daily: u64,
}

#[derive(Serialize)]
struct Summary {
    #[serde(flatten)]
    size: Size,
    loc: u64,
    repos: u64,
    commits: u64,
    daily: u64,
    prs: u64,
    merged: u64,
    ci: u64,
    #[serde(rename = "ciDaily")]
    ci_daily: u64,
    active: u64,
    archived: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PublicRepo {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rid: Option<String>,
    /// For a GitHub-era repository that is not on the public Radicle table: the last day of the
    /// GitHub record its figures come from. Such a row is carried as recorded and not measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recorded: Option<String>,
    head: String,
    branch: String,
    first: String,
    last: String,
    archived: bool,
    group: String,
    size: Size,
    langs: BTreeMap<String, u64>,
    revisions: u64,
    pr_count: u64,
    merged_count: u64,
    ci_count: u64,
}

#[derive(Serialize, Deserialize)]
struct Activity {
    repo: String,
    title: Value,
    number: Value,
    url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rid: Option<String>,
    state: String,
    date: String,
    timestamp: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    schema_version: u32,
    asof: String,
    timezone: &'static str,
    first: String,
    last: String,
    series: Vec<Row>,
    summary: Summary,
    ci_conclusions: BTreeMap<String, u64>,
    repos: Vec<PublicRepo>,
    events: Value,
    activity: Vec<Activity>,
    source_policy: String,
    commit_policy: String,
}

pub struct Options {
    /// The dataset to replace; its curated events are kept.
    pub output: PathBuf,
    /// Measurement cutoff (RFC 3339). Default: the moment the history has been read.
    pub asof: Option<String>,
}

pub struct Report {
    pub repos: usize,
    pub loc: u64,
    pub commits: u64,
    pub prs: u64,
    pub patches: u64,
    pub ci: u64,
    pub asof: String,
}

fn s(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

/// Run `f` over `items` with at most `limit` at a time, keeping order. Stops taking new items
/// after the first failure and returns that failure.
fn limited<T: Sync, R: Send>(items: &[T], limit: usize, f: impl Fn(&T) -> Result<R, String> + Sync) -> Result<Vec<R>, String> {
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let results: Vec<Mutex<Option<Result<R, String>>>> = items.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..limit.min(items.len()) {
            scope.spawn(|| loop {
                if failed.load(Ordering::Relaxed) {
                    break;
                }
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= items.len() {
                    break;
                }
                let r = f(&items[i]);
                if r.is_err() {
                    failed.store(true, Ordering::Relaxed);
                }
                *results[i].lock().expect("unpoisoned") = Some(r);
            });
        }
    });
    let mut out = Vec::with_capacity(items.len());
    for r in results {
        match r.into_inner().expect("unpoisoned") {
            Some(Ok(v)) => out.push(v),
            Some(Err(e)) => return Err(e),
            None => {}
        }
    }
    if out.len() != items.len() {
        return Err("Repository collection stopped early".into());
    }
    Ok(out)
}

fn valid_repo_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

/// Normal Git history cannot place a commit after the moment it was measured.
fn refuse_future(name: &str, commits: &[Commit], cutoff: i64) -> Result<(), String> {
    if commits.iter().any(|c| c.ts.saturating_mul(1000) > cutoff) {
        return Err(format!("Pinned repository contains a future-dated commit: {name}"));
    }
    Ok(())
}

/// Read one repository from the storage: the canonical default branch (Radicle keeps it at the
/// delegates' branch), its history, and its patches.
fn collect_repo(target: &Target, storage: &Path, cutoff: i64) -> Result<Repo, String> {
    let Target { name, repo, rid, branch } = target;
    if !valid_repo_name(name) || !valid_repo_name(repo) || !valid_branch(branch) {
        return Err("Invalid repository identity".into());
    }
    let payload: Value = serde_json::from_slice(&rad(&["inspect", &format!("rad:{rid}"), "--payload"])?)
        .map_err(|e| format!("rad inspect sent bad JSON for {repo}: {e}"))?;
    let declared = payload.pointer("/xyz.radicle.project/defaultBranch").and_then(Value::as_str);
    if declared != Some(branch.as_str()) {
        return Err(format!("{repo}: the identity names default branch {declared:?}, the public table {branch}"));
    }
    let dir = storage.join(rid);
    let head = String::from_utf8_lossy(&git(&dir, &["rev-parse", "--verify", &format!("refs/heads/{branch}^{{commit}}")])?).trim().to_string();
    if !is_oid(&head) {
        return Err(format!("{repo}: no canonical {branch} in {}", dir.display()));
    }
    let commits = commits_at(&dir, &head, false)?;
    let fp = commits_at(&dir, &head, true)?;
    refuse_future(name, &commits, cutoff)?;
    let patches = read_patches(rid)?;
    let first = commits.iter().map(|c| c.date.as_str()).fold("9999-12-31", |a, b| if b < a { b } else { a }).to_string();
    let last = commits.iter().map(|c| c.date.as_str()).fold("0000-01-01", |a, b| if b > a { b } else { a }).to_string();
    Ok(Repo {
        name: name.clone(),
        repo: repo.clone(),
        rid: *rid,
        dir,
        head,
        branch: branch.clone(),
        commits,
        fp,
        patches,
        group: group_of(name, false),
        first,
        last,
    })
}

/// The row of a GitHub-era repository that is not on the public Radicle table: its recorded
/// figures, archived flag and group exactly as collected, marked with the record's last day.
/// It has no forge link or Radicle ID, since it has no Radicle copy.
fn carried_row(row: &Value, last: &str) -> Result<PublicRepo, String> {
    let mut carried: PublicRepo =
        serde_json::from_value(row.clone()).map_err(|e| format!("Invalid GitHub-era repository {:?}: {e}", row.get("name")))?;
    carried.url = None;
    carried.rid = None;
    carried.recorded = Some(last.to_string());
    Ok(carried)
}

/// Where the rules of this file are stated for readers of the dataset.
fn policies(era: &GithubEra) -> (String, String) {
    let last = &era.last;
    let source = format!(
        "Physical lines including blanks/comments in listed source extensions at each repository's pinned canonical default branch in the Radicle storage. \
         The repositories are the public repository table (data/public-repos.md) under their project names; private, withdrawn and local-only repositories are never read. \
         Excludes evidence, receipts, data, results, fixture directories, generated/build/vendor trees and symlinks. \
         Exact matching blobs deduplicated across repositories at each snapshot; similar migrated copies may remain. \
         Test footprint uses file-path naming, not executed test count. \
         Rows with a recorded day are GitHub-era repositories that are not on the public Radicle table: their figures, archived flag and group are the last GitHub collection ({last}), carried unchanged; they are not measured now and not part of the daily series."
    );
    let commit = format!(
        "Unique commit SHAs reachable from each pinned default branch, including merge commits. \
         Daily timestamps use committer date, America/Chicago. Snapshots use first-parent state at each day end. \
         Pre-import/unrecorded work cannot be reconstructed. \
         Pull requests: up to {last}, the GitHub pull request record exactly as collected then (it includes repositories no longer read); \
         after {last}, the Radicle patches of the repositories read, in every state, a merged patch counted on its merge day and linked to its merge commit on the forge. \
         CI: the GitHub Actions record up to {last}, exactly as collected then. Radicle keeps no CI record, so no runs are counted after {last}."
    );
    (source, commit)
}

pub fn collect(opts: &Options) -> Result<Report, String> {
    let mut cutoff = match &opts.asof {
        Some(a) => parse_time_ms(a).ok_or("Invalid measurement cutoff")?,
        None => i64::MAX,
    };
    let existing: Value = serde_json::from_str(
        &std::fs::read_to_string(&opts.output).map_err(|e| format!("cannot read the existing {}: {e}", opts.output.display()))?,
    )
    .map_err(|e| format!("{} is not JSON: {e}", opts.output.display()))?;
    let mut era = github_era(GITHUB_ERA)?;
    let era_activity = std::mem::take(&mut era.activity);
    let (source_policy, commit_policy) = policies(&era);
    let storage = storage_dir()?;

    let (targets, missing) = select_targets(&table_rows(TABLE));
    for m in &missing {
        eprintln!("Warning: a named project repository is not on the public Radicle table, skipping: {m}");
    }
    let started = std::time::Instant::now();
    let repos = limited(&targets, 4, |target| collect_repo(target, &storage, cutoff))?;
    println!("  [PROGRESS] read {} repositories (git history, patches) from {} in {:.2?}", repos.len(), storage.display(), started.elapsed());

    let asof = match &opts.asof {
        Some(a) => a.clone(),
        None => {
            let a = iso_ms(now_ms());
            cutoff = parse_time_ms(&a).ok_or("Invalid measurement cutoff")?;
            a
        }
    };
    for r in &repos {
        refuse_future(&r.name, &r.commits, cutoff)?;
    }
    let first = repos.iter().map(|r| r.first.as_str()).fold("9999-12-31", |a, b| if b < a { b } else { a }).to_string();
    let last = day_ms(cutoff);
    let first_days = parse_time_ms(&first).ok_or("Invalid first day")?.div_euclid(86_400_000);
    let last_days = parse_time_ms(&last).ok_or("Invalid last day")?.div_euclid(86_400_000);
    if last_days - first_days + 1 > 10_000 {
        return Err("Unexpected historical range".into());
    }
    let dates: Vec<String> = (first_days..=last_days).map(ymd).collect();

    let mut blobs: HashMap<String, u64> = HashMap::new();
    let mut trees: HashMap<String, Rc<Vec<Entry>>> = HashMap::new();
    // Distinct commit SHAs across every repository, by Chicago day.
    let mut commit_days: HashMap<&str, &str> = HashMap::new();
    for r in &repos {
        for c in &r.commits {
            commit_days.insert(&c.sha, &c.date);
        }
    }
    let mut commit_dates: Vec<&str> = commit_days.into_values().collect();
    commit_dates.sort_unstable();
    // Patches count after the GitHub-era record ends, merges up to the cutoff.
    let counted = |p: &Patch| p.created_day > era.last && p.created_ms <= cutoff;
    let merge_of = |p: &Patch| p.merge.as_ref().filter(|m| m.ms <= cutoff).map(|m| m.day.clone());
    let all_patches: Vec<&Patch> = repos.iter().flat_map(|r| r.patches.iter()).filter(|p| counted(p)).collect();
    let end = era.day(&era.last)?;

    let mut series = Vec::with_capacity(dates.len());
    for date in &dates {
        let mut seen = HashSet::new();
        let mut total = Counts::default();
        let mut number = 0;
        for r in &repos {
            let Some(candidate) = r.fp.iter().find(|c| c.date.as_str() <= date.as_str()) else { continue };
            number += 1;
            let entries = read_entries(r, &candidate.sha, &mut blobs, &mut trees)?;
            total.add(&count_entries(&entries, &blobs, &mut seen)?);
        }
        let upto = commit_dates.partition_point(|d| *d <= date.as_str());
        let before = commit_dates.partition_point(|d| *d < date.as_str());
        let [prs, merged, ci, ci_daily] = if *date <= era.last {
            era.day(date)?
        } else {
            let opened = all_patches.iter().filter(|p| p.created_day <= *date).count() as u64;
            let landed = all_patches.iter().filter(|p| merge_of(p).is_some_and(|d| d <= *date)).count() as u64;
            [end[0] + opened, end[1] + landed, end[2], 0]
        };
        series.push(Row {
            date: date.clone(),
            loc: total.size.source + total.size.test,
            size: total.size,
            langs: total.langs,
            repos: number,
            commits: upto as u64,
            daily: (upto - before) as u64,
            prs,
            merged,
            ci,
            ci_daily,
        });
    }
    println!("  [PROGRESS] measured {} daily snapshots in {:.2?}", series.len(), started.elapsed());

    let mut public_repos = Vec::with_capacity(repos.len() + era.repos.len());
    for r in &repos {
        let entries = read_entries(r, &r.head, &mut blobs, &mut trees)?;
        let counts = count_entries(&entries, &blobs, &mut HashSet::new())?;
        let before = |k: &str| era.row(&r.name).and_then(|row| safe_count(row.get(k))).unwrap_or(0);
        let mine: Vec<&Patch> = r.patches.iter().filter(|p| counted(p)).collect();
        public_repos.push(PublicRepo {
            name: r.name.clone(),
            url: crate::forge::repo_url(&r.repo),
            rid: Some(format!("rad:{}", r.rid)),
            recorded: None,
            head: r.head.clone(),
            branch: r.branch.clone(),
            first: r.first.clone(),
            last: r.last.clone(),
            archived: false,
            group: r.group.to_string(),
            size: counts.size,
            langs: counts.langs,
            revisions: r.commits.len() as u64,
            pr_count: before("prCount") + mine.len() as u64,
            merged_count: before("mergedCount") + mine.iter().filter(|p| merge_of(p).is_some()).count() as u64,
            ci_count: before("ciCount"),
        });
    }
    // A GitHub-era repository that is not read any more keeps its recorded row.
    for row in &era.repos {
        let name = s(row, "name").ok_or("A GitHub-era repository has no name")?;
        if !repos.iter().any(|r| r.name == name) {
            public_repos.push(carried_row(row, &era.last)?);
        }
    }
    public_repos.sort_by_key(|r| std::cmp::Reverse(r.size.source + r.size.test));

    let latest = series.last().ok_or("Empty or invalid snapshot")?;
    let active = public_repos.iter().filter(|r| !r.archived).count() as u64;
    let summary = Summary {
        size: latest.size.clone(),
        loc: latest.loc,
        repos: latest.repos,
        commits: latest.commits,
        daily: latest.daily,
        prs: latest.prs,
        merged: latest.merged,
        ci: latest.ci,
        ci_daily: latest.ci_daily,
        active,
        archived: public_repos.len() as u64 - active,
    };

    let mut activity: Vec<(i64, Activity)> = Vec::new();
    for a in era_activity {
        let ms = parse_time_ms(&a.timestamp).ok_or_else(|| format!("Invalid timestamp: {}", a.timestamp))?;
        activity.push((ms, a));
    }
    for r in &repos {
        for p in r.patches.iter().filter(|p| counted(p)) {
            let (state, ms, url, rid) = match (&p.merge, p.status.as_str()) {
                (Some(m), _) if m.ms <= cutoff => {
                    let repo_url = crate::forge::repo_url(&r.repo).ok_or("A read repository is not on the forge")?;
                    ("Merged", m.ms, format!("{repo_url}/commit/{}", m.commit), Some(format!("rad:{}", r.rid)))
                }
                (_, "open") => ("Open", p.created_ms, String::new(), None),
                (_, "draft") => ("Draft", p.created_ms, String::new(), None),
                _ => continue,
            };
            let activity_row = Activity {
                repo: r.name.clone(),
                title: p.title.clone(),
                number: Value::from(&p.id[..7]),
                url,
                rid,
                state: state.to_string(),
                date: day_ms(ms),
                timestamp: iso_ms(ms),
            };
            activity.push((ms, activity_row));
        }
    }
    activity.sort_by_key(|a| std::cmp::Reverse(a.0));
    let activity: Vec<Activity> = activity.into_iter().take(12).map(|(_, a)| a).collect();

    let events = existing.get("events").filter(|e| truthy(e)).cloned().unwrap_or_else(|| Value::Array(vec![]));
    let snapshot = Snapshot {
        schema_version: 2,
        asof: asof.clone(),
        timezone: TIMEZONE,
        first,
        last,
        series,
        summary,
        ci_conclusions: era.ci_conclusions.clone(),
        repos: public_repos,
        events,
        activity,
        source_policy,
        commit_policy,
    };
    let value = serde_json::to_value(&snapshot).map_err(|e| e.to_string())?;
    validate_snapshot(&value)?;

    if let Some(parent) = opts.output.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let tmp = PathBuf::from(format!("{}.tmp", opts.output.display()));
    let text = serde_json::to_string(&snapshot).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &opts.output).map_err(|e| format!("cannot replace {}: {e}", opts.output.display()))?;
    Ok(Report {
        repos: repos.len(),
        loc: snapshot.summary.loc,
        commits: snapshot.summary.commits,
        prs: snapshot.summary.prs,
        patches: all_patches.len() as u64,
        ci: snapshot.summary.ci,
        asof,
    })
}

/// JavaScript truthiness for a JSON value (`existing.events || []`).
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(file: &str) -> Option<Kind> {
        classify(file, "100644").map(|s| s.kind)
    }

    #[test]
    fn measurement_boundaries_keep_named_tests_and_exclude_evidence_third_party_and_symlinks() {
        assert_eq!(kind("src/runtime/main.c"), Some(Kind::Source));
        assert_eq!(kind("tests/compiler/check.inc"), Some(Kind::Test));
        assert_eq!(kind("src/lib.rs"), Some(Kind::Source));
        for p in ["vendor/d3.js", "public/vendor/d3.js", "evidence/old.c", "tests/fixtures/sample.rs", "data/generated.c"] {
            assert_eq!(classify(p, "100644"), None, "{p}");
        }
        assert_eq!(classify("alias.c", "120000"), None);
        assert_eq!(classify("scripts/collect-progress.mjs", "100644").map(|s| s.lang), Some("Web"));
    }

    #[test]
    fn test_path_and_extension_rules_match_the_former_regular_expressions() {
        for p in ["src/foo_test.rs", "src/test_foo.py", "Tests/x.c", "a/test.c", "a/tests.rs", "web/app.spec.ts", "web/App.TEST.js", "x/unit_tests/y.rs", "x/my_tests.c"] {
            assert_eq!(kind(p), Some(Kind::Test), "{p}");
        }
        for p in ["src/testing.rs", "src/contest.rs", "src/latest/x.rs", "src/attest_x.c"] {
            assert_eq!(kind(p), Some(Kind::Source), "{p}");
        }
        assert_eq!(classify("Build/x.c", "100644"), None);
        assert_eq!(classify("README.md", "100644").map(|s| s.lang), Some("Docs"));
        assert_eq!(classify("docs/Notes.TXT", "100644").map(|s| s.kind), Some(Kind::Docs));
        assert_eq!(classify("LICENSE.md", "100644"), None);
        assert_eq!(classify("third-party/NOTICE.txt", "100644"), None);
        assert_eq!(classify(".bashrc", "100644"), None);
        assert_eq!(classify("boot/start.S", "100644").map(|s| s.lang), Some("Assembly"));
        assert_eq!(classify("photo.PNG", "100644"), None);
        assert_eq!(extname("a/..x"), ".x");
        assert_eq!(extname(".."), "");
        assert_eq!(extname("a/b.tar.gz"), ".gz");
    }

    #[test]
    fn physical_lines_handle_empty_unterminated_and_binary_blobs() {
        assert_eq!(physical_lines(b""), 0);
        assert_eq!(physical_lines(b"x"), 1);
        assert_eq!(physical_lines(b"x\n"), 1);
        assert_eq!(physical_lines(b"x\n\n"), 2);
        assert_eq!(physical_lines(&[65, 0, 10]), 0);
    }

    #[test]
    fn the_shared_blob_set_prevents_double_counting_migrated_files_across_repositories() {
        let lines: HashMap<String, u64> = [("shared".to_string(), 10), ("test".to_string(), 5)].into_iter().collect();
        let entry = |oid: &str, kind, lang| Entry { oid: oid.into(), kind, lang };
        let mut seen = HashSet::new();
        let a = count_entries(&[entry("shared", Kind::Source, "C")], &lines, &mut seen).unwrap();
        let b = count_entries(&[entry("shared", Kind::Source, "C"), entry("test", Kind::Test, "Rust")], &lines, &mut seen).unwrap();
        assert_eq!(a.size.source + b.size.source, 10);
        assert_eq!(b.size.test, 5);
        assert_eq!(b.size.files, 1);
        assert!(count_entries(&[entry("missing", Kind::Test, "C")], &lines, &mut HashSet::new()).is_err());
    }

    /// The America/Chicago calendar day of an RFC 3339 timestamp.
    fn day(timestamp: &str) -> Result<String, String> {
        parse_time_ms(timestamp).map(day_ms).ok_or_else(|| format!("Invalid timestamp: {timestamp}"))
    }

    #[test]
    fn daily_boundaries_use_chicago_rather_than_utc_including_daylight_saving_time() {
        assert_eq!(day("2026-10-01T03:00:00Z").unwrap(), "2026-09-30");
        assert_eq!(day("2026-12-01T05:30:00Z").unwrap(), "2026-11-30");
        // The switches themselves: 2026-03-08 08:00 UTC and 2026-11-01 07:00 UTC.
        let at = |t: &str| chicago_offset(parse_time_ms(t).unwrap() / 1000) / 3600;
        assert_eq!(at("2026-03-08T07:59:59Z"), -6);
        assert_eq!(at("2026-03-08T08:00:00Z"), -5);
        assert_eq!(at("2026-11-01T06:59:59Z"), -5);
        assert_eq!(at("2026-11-01T07:00:00Z"), -6);
        assert_eq!(at("2027-03-14T08:00:00Z"), -5);
        assert_eq!(at("2006-04-02T08:00:00Z"), -5);
        assert_eq!(at("2006-10-29T07:00:00Z"), -6);
        assert_eq!(day("2026-10-01T05:00:00Z").unwrap(), "2026-10-01");
        assert_eq!(day("2026-12-01T06:00:00Z").unwrap(), "2026-12-01");
    }

    #[test]
    fn timestamps_parse_and_print_like_javascript() {
        assert_eq!(parse_time_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_time_ms("2026-10-01T19:37:24.600923+00:00"), parse_time_ms("2026-10-01T19:37:24.600Z"));
        assert_eq!(parse_time_ms("2026-10-01T14:37:24-05:00"), parse_time_ms("2026-10-01T19:37:24Z"));
        assert_eq!(parse_time_ms("2026-10-16"), parse_time_ms("2026-10-16T00:00:00Z"));
        for bad in ["", "main", "2026-02-30T00:00:00Z", "2026-10-01T19:37:24", "2026-10-01T25:00:00Z"] {
            assert_eq!(parse_time_ms(bad), None, "{bad}");
        }
        let t = parse_time_ms("2026-10-16T17:04:05.123Z").unwrap();
        assert_eq!(iso_ms(t), "2026-10-16T17:04:05.123Z");
        assert_eq!(ymd(days_from_civil(2024, 2, 29)), "2024-02-29");
    }

    #[test]
    fn blob_batches_are_read_in_order_and_malformed_batches_refused() {
        let oids = vec!["a".to_string(), "b".to_string()];
        let mut cache = HashMap::new();
        read_blob_batch(&b"a blob 4\nx\ny\n\nb blob 0\n\n"[..], &oids, &mut cache).unwrap();
        assert_eq!(cache["a"], 2);
        assert_eq!(cache["b"], 0);
        assert!(read_blob_batch(&b"a missing\n"[..], &oids, &mut HashMap::new()).is_err());
        assert!(read_blob_batch(&b"a blob 9\nshort"[..], &oids, &mut HashMap::new()).is_err());
        assert!(read_blob_batch(&b"b blob 0\n\n"[..], &oids, &mut HashMap::new()).is_err());
    }

    #[test]
    fn repository_names_follow_the_project_rule() {
        for n in ["aien-edge", "aienos", "aienos.com", "omega", "omega-mv", "spark-hive", "crumb-spec", "atlas"] {
            assert!(project_named(n), "{n}");
        }
        for n in ["omegaman", "aien", "forgery", "physicsx", "cortex", "sparky"] {
            assert!(!project_named(n), "{n}");
        }
    }

    fn find<'a>(targets: &'a [Target], name: &str) -> &'a Target {
        targets.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("{name} not selected"))
    }

    fn row(repo: &str, rid: &'static str) -> (String, &'static str, String) {
        (repo.to_string(), rid, "main".to_string())
    }

    #[test]
    fn the_public_radicle_table_maps_to_project_names() {
        let rows = table_rows(TABLE);
        let (targets, missing) = select_targets(&rows);
        assert!(missing.is_empty(), "missing: {missing:?}");
        // Every named repository is read from its Radicle copy under its project name.
        for (project, repo) in REPOS {
            let t = find(&targets, project);
            assert_eq!(t.repo, *repo);
            assert_eq!(Some(t.rid), crate::forge::rid(repo), "{project}");
            assert_eq!(t.branch, "main");
        }
        assert_eq!(find(&targets, "omega").rid, "z6do9WDBhuSnvopDkgFdFr1yWA62");
        for core in ["aien-sovereign-core", "aienux", "omega", "physics", "aien-protocols", "aien-architecture", "benchmarks"] {
            assert_eq!(group_of(core, false), "Core", "{core}");
        }
        assert_eq!(group_of("aienos.com", false), "Sites");
        // The name rule finds the other project repositories of the table and nothing else.
        let mut names: Vec<&str> = targets.iter().map(|t| t.name.as_str()).collect();
        names.sort_unstable();
        let mut expected: Vec<&str> = REPOS.iter().map(|(p, _)| *p).collect();
        expected.extend(["aien-receipts", "aien-rig", "aien-train", "omega-blas", "omega-bridge", "omega-gpu-driver", "omega-harness", "omega-mcp", "omega-mission"]);
        expected.sort_unstable();
        assert_eq!(names, expected);
        for skipped in ["aien", "aienix", "CUDApp", "cuda-crack", "gpu-head-to-head", "interplane-forge", "sovereign-intelligence"] {
            assert!(rows.iter().any(|(r, _, _)| r == skipped), "{skipped} is in the table");
            assert!(targets.iter().all(|t| t.repo != skipped), "{skipped} is read");
        }
    }

    #[test]
    fn private_withdrawn_unknown_and_local_only_rows_are_never_read() {
        let table = "\
| repo | RID | default branch |
|---|---|---|
| aienux | rad:z2Q6ob2gL6Qo5oUMpyehukayVF7mN | main |
| omega-mv | rad:z6do9WDBhuSnvopDkgFdFr1yWA62 | main | PRIVATE |
| physics-mv | rad:z49She8eifZpLd2aiSvk2pph3DMUo | WITHDRAWN |
| aien-protocols-mv PRIVATE | rad:zzxgxYRc5tw6VwYXkQNLC2hqKkfb | main |
| benchmarks-mv | rad:z6do9WDBhuSnvopDkgFdFr1yWA62 | main |
| omega-pearl | rad:z2ft64aaaaaaaaaaaaaaaaaaaaaa | main |
| aien-crypto | rad:z2ft64bbbbbbbbbbbbbbbbbbbbbb | main |
| aien-unknown | rad:z3iwnx2pktbGhnfBpJSsaFcTmKgHU | main |
| aienos.com | rad:z3iwnx2pktbGhnfBpJSsaFcTmKgHU | ../x |
";
        let rows = table_rows(table);
        assert_eq!(rows, vec![row("aienux", "z2Q6ob2gL6Qo5oUMpyehukayVF7mN")]);
        let (targets, _) = select_targets(&rows);
        assert_eq!(targets.len(), 1);
        // The compiled table holds no row that is not public.
        assert!(table_rows(TABLE).iter().all(|(r, rid, _)| !NEVER_READ.contains(&r.as_str()) && !rid.starts_with(NEVER_READ_RID_PREFIX)));
    }

    #[test]
    fn a_mapped_name_is_read_once_and_aienos_is_its_own_project() {
        // A repository literally named omega next to omega-mv: the map wins, omega is read once.
        let rows = [row("omega", "zOmega"), row("omega-mv", "z6do9WDBhuSnvopDkgFdFr1yWA62")];
        let (targets, _) = select_targets(&rows);
        assert_eq!(targets.iter().filter(|t| t.name == "omega").count(), 1);
        assert_eq!(find(&targets, "omega").repo, "omega-mv");
        // A repository named aienos is its own Core project beside the kernel; ADR 0045 retired
        // aienix, and no snapshot treats either as the whole system.
        let rows = [row("aienux", "z2Q6ob2gL6Qo5oUMpyehukayVF7mN"), row("aienos", "zAienos")];
        let (targets, _) = select_targets(&rows);
        assert_eq!((find(&targets, "aienux").repo.as_str(), find(&targets, "aienos").repo.as_str()), ("aienux", "aienos"));
        assert_eq!((group_of("aienux", false), group_of("aienos", false)), ("Core", "Core"));
        // A snapshot carrying both projects passes; the same rows under one name are refused.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public/data/project-progress.json");
        let mut data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let repos = data["repos"].as_array_mut().unwrap();
        let mut entry = repos.iter().find(|r| r["name"] == "aienux").expect("committed data names the kernel aienux").clone();
        entry["name"] = Value::from("aienos");
        entry.as_object_mut().unwrap().remove("url");
        entry["prCount"] = Value::from(0);
        entry["ciCount"] = Value::from(0);
        repos.push(entry);
        validate_snapshot(&data).unwrap();
        for r in data["repos"].as_array_mut().unwrap().iter_mut().filter(|r| r["name"] == "aienux") {
            r["name"] = Value::from("aienos");
        }
        assert_eq!(validate_snapshot(&data), Err("Duplicate repositories".into()));
    }

    /// A merged patch as `rad cob show --format json` printed it (omega-mv, 2026-11-10).
    const MERGED: &str = r#"{"title":"omc-train-4: training chain on main 2239dccd","author":{"id":"did:key:z6MkfZDue1TbaNFi3ZzcD9uiTeduPLC52ucdFVuLKZwexxhK"},"state":{"status":"merged","revision":"f5c457f479e0835f4224a2868644b5a11bba124e","commit":"12bdb787b5d4507f3d219d7a958fc05e2f620e20"},"target":"delegates","labels":[],"merges":{"z6MkfZDue1TbaNFi3ZzcD9uiTeduPLC52ucdFVuLKZwexxhK":{"revision":"f5c457f479e0835f4224a2868644b5a11bba124e","commit":"12bdb787b5d4507f3d219d7a958fc05e2f620e20","timestamp":1794306153000}},"revisions":{"f5c457f479e0835f4224a2868644b5a11bba124e":{"id":"f5c457f479e0835f4224a2868644b5a11bba124e","author":{"id":"did:key:z6MkfZDue1TbaNFi3ZzcD9uiTeduPLC52ucdFVuLKZwexxhK"},"description":[],"base":"2239dccd89631aa9e0d79cb5d60d15ead6d16820","oid":"12bdb787b5d4507f3d219d7a958fc05e2f620e20","discussion":{"comments":{},"timeline":[]},"reviews":{},"timestamp":1794306148000,"resolves":[],"reactions":[]}},"assignees":[],"timeline":["f5c457f479e0835f4224a2868644b5a11bba124e"],"reviews":{}}"#;
    const MERGED_ID: &str = "f5c457f479e0835f4224a2868644b5a11bba124e";

    #[test]
    fn patches_parse_from_rad_cob_show() {
        let v: Value = serde_json::from_str(MERGED).unwrap();
        let p = parse_patch(MERGED_ID, &v).unwrap();
        assert_eq!((p.status.as_str(), p.created_ms, p.created_day.as_str()), ("merged", 1794306148000, "2026-11-10"));
        assert_eq!(p.title, Value::from("omc-train-4: training chain on main 2239dccd"));
        assert_eq!(
            p.merge,
            Some(Merge { ms: 1794306153000, day: "2026-11-10".into(), commit: "12bdb787b5d4507f3d219d7a958fc05e2f620e20".into() })
        );
        // An open patch has no merge; the state decides, not leftover merge records.
        let mut open = v.clone();
        open["state"] = serde_json::json!({ "status": "open" });
        assert_eq!(parse_patch(MERGED_ID, &open).unwrap().merge, None);
        // Malformed records are refused rather than counted.
        let refused: Vec<fn(&mut Value)> = vec![
            |v| v["state"]["status"] = Value::from("closed"),
            |v| v["merges"] = serde_json::json!({}),
            |v| v["state"]["commit"] = Value::from("main"),
            |v| v["merges"]["z6MkfZDue1TbaNFi3ZzcD9uiTeduPLC52ucdFVuLKZwexxhK"]["commit"] = Value::from("0000000000000000000000000000000000000000"),
            |v| v["revisions"] = serde_json::json!({}),
            |v| {
                v.as_object_mut().unwrap().remove("state");
            },
        ];
        for corrupt in refused {
            let mut copy = v.clone();
            corrupt(&mut copy);
            assert!(parse_patch(MERGED_ID, &copy).is_err(), "{copy}");
        }
        // Another patch's record under this ID is refused: the root revision must be its own.
        assert!(parse_patch("05f5a8bcbcd69f69c703bbf6e3edc620ae20cd7b", &v).is_err());
        assert!(parse_patch("F5C457F479E0835F4224A2868644B5A11BBA124E", &v).is_err());
    }

    #[test]
    fn the_github_era_record_is_kept_exactly_and_reconciles() {
        let era = github_era(GITHUB_ERA).unwrap();
        assert_eq!(era.last, "2026-10-01");
        // The figures of public/data/project-progress.json at ec4df656 (collected 2026-10-01).
        assert_eq!(era.day("2026-10-01").unwrap(), [901, 852, 2328, 1080]);
        assert_eq!(era.day("2026-09-18").unwrap()[0], 130);
        assert_eq!(era.day("2026-01-01").unwrap(), [0; 4]);
        assert_eq!(era.ci_conclusions.values().sum::<u64>(), 2328);
        assert_eq!((era.repos.len(), era.activity.len()), (29, 12));
        assert!(era.day("2026-10-02").is_err());
        // An edited record no longer reconciles and is refused.
        let mut edited: Value = serde_json::from_str(GITHUB_ERA).unwrap();
        edited["repos"][0]["prCount"] = Value::from(edited["repos"][0]["prCount"].as_u64().unwrap() + 1);
        assert!(github_era(&edited.to_string()).is_err());
        let mut edited: Value = serde_json::from_str(GITHUB_ERA).unwrap();
        edited["ciConclusions"]["success"] = Value::from(0);
        assert!(github_era(&edited.to_string()).is_err());
    }

    #[test]
    fn github_era_rows_are_carried_as_recorded() {
        let era = github_era(GITHUB_ERA).unwrap();
        let carried = |name: &str| carried_row(era.row(name).unwrap(), &era.last).unwrap();
        // Not archived on GitHub, so not published as archived.
        let site = carried("drakestapleton.com");
        assert_eq!((site.archived, site.group.as_str(), site.recorded.as_deref()), (false, "Sites", Some("2026-10-01")));
        assert_eq!((site.url.as_deref(), site.rid.as_deref(), site.pr_count, site.ci_count), (None, None, 44, 133));
        assert_eq!((carried("atlas").archived, carried("atlas").group.as_str()), (false, "Core"));
        assert_eq!((carried("spark-hive").archived, carried("spark-hive").group.as_str()), (true, "Archived"));
        // Every recorded row keeps the recorded flag and group.
        for row in &era.repos {
            let c = carried_row(row, &era.last).unwrap();
            assert_eq!(Some(c.archived), row["archived"].as_bool());
            assert_eq!(Some(c.group.as_str()), row["group"].as_str());
        }
        // A recorded-only row with a link, a Radicle ID or a bad day is refused.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public/data/project-progress.json");
        let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let i = data["repos"].as_array().unwrap().iter().position(|r| r.get("recorded").is_some()).expect("committed data carries recorded rows");
        let with = |key: &str, v: Value| {
            let mut d = data.clone();
            d["repos"][i][key] = v;
            validate_snapshot(&d)
        };
        assert!(with("recorded", Value::from("2026-10-01")).is_ok());
        assert!(with("recorded", Value::from("Oct 1")).is_err());
        assert!(with("url", Value::from("https://interplane.io/drakestapleton/atlas")).is_err());
        assert!(with("rid", Value::from("rad:z6do9WDBhuSnvopDkgFdFr1yWA62")).is_err());
    }

    #[test]
    fn future_dated_commits_are_refused() {
        let cutoff = parse_time_ms("2026-11-10T12:00:00Z").unwrap();
        let at = |ts: i64| Commit { sha: "a".repeat(40), ts, date: day_ms(ts * 1000) };
        assert!(refuse_future("omega", &[at(cutoff / 1000 - 60), at(cutoff / 1000)], cutoff).is_ok());
        assert_eq!(
            refuse_future("omega", &[at(cutoff / 1000 - 60), at(cutoff / 1000 + 1)], cutoff),
            Err("Pinned repository contains a future-dated commit: omega".into())
        );
    }

    #[test]
    fn activity_and_event_links_must_be_forge_links_or_plain_text() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public/data/project-progress.json");
        let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        validate_snapshot(&data).unwrap();
        let with = |list: &str, url: Value, rid: Option<&str>| {
            let mut d = data.clone();
            d[list][0]["url"] = url;
            match rid {
                Some(r) => d[list][0]["rid"] = Value::from(r),
                None => {
                    d[list][0].as_object_mut().unwrap().remove("rid");
                }
            }
            validate_snapshot(&d)
        };
        for list in ["activity", "events"] {
            assert!(with(list, Value::from(""), None).is_ok());
            assert!(with(list, Value::from("https://interplane.io/drakestapleton/omega-mv/commit/12bdb787b5d4"), Some("rad:z6do9WDBhuSnvopDkgFdFr1yWA62")).is_ok());
            for bad in [
                "https://github.com/aien-dev/omega/pull/1",
                "https://interplane.io/drakestapleton/",
                "https://interplane.io/drakestapleton/../x",
                "https://interplane.io/drakestapleton/omega-mv/commit/1?x=<b>",
                "javascript:alert(1)",
            ] {
                assert!(with(list, Value::from(bad), None).is_err(), "{list} {bad}");
            }
            assert!(with(list, Value::from(3), None).is_err());
            assert!(with(list, Value::from(""), Some("rad:0OIl")).is_err());
        }
        let mut d = data.clone();
        d["repos"][0]["rid"] = Value::from("z6do9WDBhuSnvopDkgFdFr1yWA62");
        assert_eq!(validate_snapshot(&d), Err("Invalid Radicle ID".into()));
    }

    #[test]
    fn repository_links_must_be_forge_or_radicle_addresses() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public/data/project-progress.json");
        let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let with = |url: Value| {
            let mut d = data.clone();
            d["repos"][0]["url"] = url;
            validate_snapshot(&d)
        };
        assert!(with(Value::from("https://interplane.io/drakestapleton/omega-mv")).is_ok());
        assert!(with(Value::from("https://interplane.io/drakestapleton/.github")).is_ok());
        assert!(with(Value::from("https://radicle.network/nodes/rosa.radicle.network/rad:z3iwnx2pktbGhnfBpJSsaFcTmKgHU")).is_ok());
        for bad in [
            "https://example.com/aien-dev/omega",
            "https://interplane.io/drakestapleton",
            "https://interplane.io/drakestapleton/..",
            "https://interplane.io/drakestapleton/omega-mv/tree/x",
            "https://github.com/aien-dev/omega",
            "https://github.com/aien-dev/omega/tree/x",
            "https://github.com/../..",
            "https://radicle.network/nodes/rosa.radicle.network/rad:",
            "javascript:alert(1)",
        ] {
            assert!(with(Value::from(bad)).is_err(), "{bad}");
        }
        assert!(with(Value::from(3)).is_err());
    }

    #[test]
    fn incomplete_and_inconsistent_observations_are_refused_before_publication() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public/data/project-progress.json");
        let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        validate_snapshot(&data).unwrap();
        let corruptions: Vec<fn(&mut Value)> = vec![
            |d| {
                let row = d["series"].as_array_mut().unwrap().last_mut().unwrap();
                row["loc"] = Value::from(row["loc"].as_u64().unwrap() + 1);
            },
            |d| d["summary"]["ci"] = Value::from(d["summary"]["ci"].as_u64().unwrap() + 1),
            |d| d["repos"][0]["head"] = Value::from("main"),
            |d| d["series"] = Value::Array(vec![]),
            |d| {
                d["series"][0].as_object_mut().unwrap().remove("testfiles");
            },
        ];
        for corrupt in corruptions {
            let mut copy = data.clone();
            corrupt(&mut copy);
            assert!(validate_snapshot(&copy).is_err());
        }
    }
}
