mod feed;
mod privacy;
mod source;

use chrono::{DateTime, Utc};
use std::{fs::{self, File, OpenOptions}, io::{self, Read, Write}, os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt}, path::{Path, PathBuf}, time::{Duration, Instant}};

struct Options { replies: bool, once: bool, out: PathBuf, sessions: PathBuf, hosts: Option<PathBuf>, since: i64, salt: PathBuf, claude: PathBuf, codex: PathBuf, own_emails: PathBuf }
fn options() -> Result<Options, &'static str> {
    let home = std::env::var_os("HOME").map(PathBuf::from).ok_or("HOME is unavailable")?;
    parse(std::env::args().skip(1), &home)
}
fn parse(mut args: impl Iterator<Item = String>, home: &Path) -> Result<Options, &'static str> {
    let mut opts = Options { replies: true, once: false, out: PathBuf::new(), sessions: home.join(".omp/agent/sessions"), hosts: None, since: Utc::now().timestamp_millis(), salt: home.join(".local/state/hive-feed/salt"), claude: home.join(".claude/projects"), codex: home.join(".codex/sessions"), own_emails: home.join(".local/state/aienos-hive/own-emails.txt") };
    while let Some(arg) = args.next() {
        if arg == "--once" { opts.once = true; continue; }
        if arg == "--hold-replies" { opts.replies = false; continue; }
        if arg == "--help" { println!("hive-feed [--once] [--hold-replies] --out PATH [--sessions DIR] [--claude DIR] [--codex DIR] [--own-emails PATH] [--hosts-file PATH] [--since RFC3339] [--salt PATH]\nDefault: poll every second. Conversation starts at startup unless --since is supplied. Agents, their states and their final replies are published (--hold-replies stops replies); human messages never. One filter screens every published string by the shape of each token after Unicode normalization: emails, long digit runs, letter-digit mixes and internal capitals are withheld. The operator's own addresses, one per line in --own-emails (a missing file lists none), publish as written. Keep --salt private. No raw transcript, arguments or source errors are logged."); std::process::exit(0); }
        let value = args.next().ok_or("missing option value")?;
        match arg.as_str() {
            "--out" => opts.out = value.into(), "--sessions" => opts.sessions = value.into(), "--hosts-file" => opts.hosts = Some(value.into()), "--salt" => opts.salt = value.into(),
            "--claude" => opts.claude = value.into(), "--codex" => opts.codex = value.into(), "--own-emails" => opts.own_emails = value.into(),
            "--since" => opts.since = DateTime::parse_from_rfc3339(&value).map_err(|_| "invalid --since timestamp")?.timestamp_millis(),
            _ => return Err("unknown option"),
        }
    }
    if opts.out.as_os_str().is_empty() { return Err("--out is required"); }
    if opts.out == opts.salt { return Err("output and private salt must be separate"); }
    Ok(opts)
}
fn salt(path: &Path) -> io::Result<Vec<u8>> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) { fs::create_dir_all(parent)?; }
    match OpenOptions::new().write(true).create_new(true).mode(0o600).open(path) {
        Ok(mut f) => { let mut bytes = [0u8;32]; File::open("/dev/urandom")?.read_exact(&mut bytes)?; f.write_all(&bytes)?; f.sync_all()?; Ok(bytes.to_vec()) },
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let meta = fs::symlink_metadata(path)?;
            if !meta.is_file() || meta.permissions().mode() & 0o077 != 0 || meta.nlink() != 1 { return Err(io::Error::other("unsafe private salt")); }
            let bytes = fs::read(path)?;
            if bytes.len() != 32 { return Err(io::Error::other("invalid private salt")); }
            Ok(bytes)
        }, Err(e) => Err(e),
    }
}
/// The operator's own email addresses, one per line; `#` starts a comment line.
/// A missing file lists none, so every address is withheld.
fn own_emails(path: &Path) -> io::Result<Vec<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_owned).collect()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}
fn publish(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) { fs::create_dir_all(parent)?; }
    let tmp = path.with_extension(format!("hive-{}.tmp",std::process::id()));
    let mut f = OpenOptions::new().write(true).create_new(true).mode(0o644).open(&tmp)?;
    // Ephemeral feed: runtime atomicity only, no crash durability; fsync stalls the 1 s cadence.
    let result = f.write_all(bytes).and_then(|_| fs::rename(&tmp,path));
    if result.is_err() { let _ = fs::remove_file(&tmp); }
    result
}
fn run() -> Result<(), &'static str> {
    let opts = options()?;
    let key = salt(&opts.salt).map_err(|_| "private salt unavailable or unsafe")?;
    let own = own_emails(&opts.own_emails).map_err(|_| "own email list unreadable")?;
    if own.is_empty() { eprintln!("hive-feed: the own email list is missing or empty, so every address is withheld"); }
    privacy::set_own_emails(own)?;
    let mut collector = feed::Collector::new(key,opts.since).with_replies(opts.replies);
    if opts.hosts.is_none() {
        collector = collector.with_transcripts(source::Transcript::Claude, opts.claude).with_transcripts(source::Transcript::Codex, opts.codex);
    }
    loop {
        let start = Instant::now();
        let snapshot = collector.poll(&opts.sessions,opts.hosts.as_deref(),Utc::now().timestamp_millis());
        let bytes = serde_json::to_vec(&snapshot).map_err(|_| "snapshot encoding failed")?;
        if publish(&opts.out,&bytes).is_err() { if opts.once { return Err("snapshot publication failed"); } eprintln!("hive-feed: snapshot publication failed"); }
        if opts.once { return Ok(()); }
        std::thread::sleep(Duration::from_secs(1).saturating_sub(start.elapsed()));
    }
}
fn main() { if let Err(error) = run() { eprintln!("hive-feed: {error}"); std::process::exit(1); } }

#[cfg(test)]
mod config_tests {
    use super::*;
    #[test]
    fn missing_own_email_list_lists_none() {
        let file = std::env::temp_dir().join(format!("hive-missing-own-emails-{}", std::process::id()));
        assert!(!file.exists());
        assert!(own_emails(&file).unwrap().is_empty());
    }
    #[test]
    fn own_email_list_skips_blanks_and_comments() {
        let file = std::env::temp_dir().join(format!("hive-own-emails-{}", std::process::id()));
        fs::write(&file, "# mine\n\n  owner@example.org  \n").unwrap();
        let result = own_emails(&file);
        fs::remove_file(&file).unwrap();
        assert_eq!(result.unwrap(), vec!["owner@example.org".to_owned()]);
    }
    #[test]
    fn unreadable_own_email_list_is_refused() {
        let dir = std::env::temp_dir().join(format!("hive-own-emails-dir-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let result = own_emails(&dir);
        fs::remove_dir(&dir).unwrap();
        assert!(result.is_err());
    }
    fn args(list: &[&str]) -> impl Iterator<Item = String> { list.iter().map(|a| a.to_string()).collect::<Vec<_>>().into_iter() }
    #[test]
    fn replies_are_on_unless_held() {
        let home = Path::new("/home/test");
        let opts = parse(args(&["--out", "/tmp/live.json"]), home).unwrap();
        assert!(opts.replies);
        assert_eq!(opts.own_emails, home.join(".local/state/aienos-hive/own-emails.txt"));
        assert!(!parse(args(&["--hold-replies", "--out", "/tmp/live.json"]), home).unwrap().replies);
        assert_eq!(parse(args(&["--own-emails", "/tmp/o.txt", "--out", "/tmp/l.json"]), home).unwrap().own_emails, PathBuf::from("/tmp/o.txt"));
        assert!(parse(args(&["--replies"]), home).is_err());
        assert!(parse(args(&[]), home).is_err());
    }
}
