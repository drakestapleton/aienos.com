//! The one table of forge repositories and their Radicle IDs.
//!
//! Source: `data/radicle-rids.md` (the public table of RIDS.md). Every row is a
//! repository served by the forge at `FORGE/<repo>`; nothing else is.

use maud::{html, Markup};
use std::sync::LazyLock;

pub const FORGE: &str = "https://interplane.io/drakestapleton";
pub const RADNET: &str = "https://radicle.network/nodes/rosa.radicle.network";

const TABLE: &str = include_str!("../../../data/radicle-rids.md");

static ROWS: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
    TABLE
        .lines()
        .filter_map(|l| {
            let mut cells = l.strip_prefix('|')?.split('|').map(str::trim);
            let (repo, rid) = (cells.next()?, cells.next()?.strip_prefix("rad:")?);
            (rid.starts_with('z') && !repo.is_empty()).then_some((repo, rid))
        })
        .collect()
});

/// Radicle ID (without `rad:`) of a forge repository.
pub fn rid(repo: &str) -> Option<&'static str> {
    ROWS.iter().find(|(r, _)| *r == repo).map(|(_, id)| *id)
}

/// Forge page of a repository, when it is on the forge.
pub fn repo_url(repo: &str) -> Option<String> {
    rid(repo).map(|_| format!("{FORGE}/{repo}"))
}

/// A repository link is valid only as a forge repo page or a rosa radicle.network repo.
pub fn valid_repo_link(url: &str) -> bool {
    if let Some(seg) = url.strip_prefix(FORGE).and_then(|r| r.strip_prefix('/')) {
        return !seg.is_empty()
            && !seg.chars().all(|c| c == '.')
            && seg.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    }
    if let Some(id) = url.strip_prefix(RADNET).and_then(|r| r.strip_prefix("/rad:z")) {
        return !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric());
    }
    false
}

/// `(rid, sha)` for a forge href pinned to a commit: `FORGE/<repo>/(commit|blob|tree)/<7-40 hex>...`.
pub fn receipt(href: &str) -> Option<(&'static str, &str)> {
    let rest = href.strip_prefix(FORGE)?.strip_prefix('/')?;
    let mut parts = rest.splitn(4, '/');
    let (repo, kind, sha) = (parts.next()?, parts.next()?, parts.next()?);
    let sha = sha.split(['#', '?']).next()?;
    let hex = (7..=40).contains(&sha.len()) && sha.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
    (matches!(kind, "commit" | "blob" | "tree") && hex).then_some(())?;
    Some((rid(repo)?, sha))
}

/// The plain-text receipt that follows `</a>` for a commit-pinned forge href, else nothing.
pub fn receipt_code(href: &str) -> Markup {
    html! {
        @if let Some((rid, sha)) = receipt(href) {
            " " code { "rad:" (rid) " " (sha) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_holds_the_forge_repos() {
        assert_eq!(rid("aienos.com"), Some("z3iwnx2pktbGhnfBpJSsaFcTmKgHU"));
        assert_eq!(rid(".github"), Some("z36odegYfUoEoX8xwjJ4so68jb1W3"));
        assert_eq!(rid("omega"), None);
        assert_eq!(repo_url("omega-mv").as_deref(), Some("https://interplane.io/drakestapleton/omega-mv"));
    }

    #[test]
    fn receipts_only_for_pinned_forge_hrefs() {
        let h = format!("{FORGE}/omega-mv/commit/abc1234");
        assert_eq!(receipt(&h), Some(("z6do9WDBhuSnvopDkgFdFr1yWA62", "abc1234")));
        assert_eq!(receipt_code(&h).into_string(), " <code>rad:z6do9WDBhuSnvopDkgFdFr1yWA62 abc1234</code>");
        assert_eq!(receipt(&format!("{FORGE}/omega-mv/blob/main/x.md")), None);
        assert_eq!(receipt("https://github.com/aien-dev/omega-mv/commit/abc1234"), None);
    }

    #[test]
    fn repo_link_rule() {
        assert!(valid_repo_link(&format!("{FORGE}/aienux")));
        assert!(valid_repo_link(&format!("{RADNET}/rad:z3iwnx2pktbGhnfBpJSsaFcTmKgHU")));
        for bad in [FORGE, "https://interplane.io/drakestapleton/..", "https://github.com/aien-dev/omega", "javascript:alert(1)"] {
            assert!(!valid_repo_link(bad), "{bad}");
        }
    }
}
