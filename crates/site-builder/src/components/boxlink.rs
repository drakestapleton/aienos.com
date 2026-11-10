//! Every box on the site is a link to its evidence on the forge.
//!
//! A box is any card-like element: a machine card, a speed row, a receipt
//! card, a status row, a research card, a ladder step, a hub card, a /now/
//! card, queue row or timeline entry. Each one carries exactly one
//! `a.box-link` in its footer, reading "Evidence on the forge" with an arrow.
//! The CSS stretches that anchor over the whole box (`.box-link::after`
//! with `inset: 0`), so the whole box is the click target while inline
//! links inside the box stay above it and keep working. There are no
//! nested anchors anywhere.
//!
//! When a box has no evidence of its own on the forge, it links to the source
//! file in aienos.com that holds its text and says "Source on the forge"
//! instead, so the footer never claims evidence it does not have.
//!
//! `BOX_CLASSES` is the list of classes the build treats as boxes. A new
//! component must add its card class here to be checked; `check_boxes`
//! fails the build if any box on any generated page lacks its link.

use maud::{html, Markup};

/// The classes that make an element a box. Every element carrying one of
/// these on a generated page must contain an `a.box-link` to the forge.
pub const BOX_CLASSES: &[&str] = &[
    "mx-card",
    "mx-row",
    "glow-box",
    "lineage-card",
    "lineage-role",
    "status-row",
    "live-row",
    "receipt",
    "rs-card",
    "rs-step",
    "rs-impl-item",
    "hub-card",
    "narr-card",
    "blog-card",
    "now-card",
    "now-queue-row",
    "now-tl",
    "now-usage",
    "om-part",
    "om-layer",
    "om-receipt",
    "om-gap",
    "om-bar-row",
    "om-beyond",
    "cp-hop",
    "cp-card",
    "cp-row",
    "dash-card",
];

/// Where the box link points.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    /// A receipt, run, pull request, commit or file that is the evidence.
    Evidence,
    /// The source file of this site that holds the box's text. Honest when
    /// no evidence exists on the forge yet.
    Source,
}

pub const SITE_REPO_BLOB: &str = "https://interplane.io/drakestapleton/aienos.com/blob/main/";

/// The blob URL of a file in this repository, for boxes that have no
/// evidence of their own.
pub fn source_href(path: &str) -> String {
    format!("{SITE_REPO_BLOB}{path}")
}

/// The tree URL of a folder in this repository (a paper's folder).
pub fn source_dir_href(path: &str) -> String {
    format!("{FORGE}aienos.com/tree/main/{path}")
}

/// The footer affordance, which the CSS stretches over the whole box.
pub fn foot(href: &str, target: Target) -> Markup {
    let label = match target {
        Target::Evidence => "Evidence on the forge",
        Target::Source => "Source on the forge",
    };
    foot_labelled(href, label, target)
}

/// The same with a custom label, for boxes whose evidence has a better
/// name ("Ledger line on GitHub").
pub const FORGE: &str = "https://interplane.io/drakestapleton/";

pub fn project_href(href: &str) -> String {
    let Some(tail) = href.strip_prefix("https://github.com/aien-dev/") else { return href.to_owned() };
    let (repo, rest) = tail.split_once('/').map_or((tail, ""), |(repo, rest)| (repo, rest));
    let repo = match repo {
        "omega" => "omega-mv", "aien-architecture" => "aien-architecture-mv",
        "aien-sovereign-core" => "aien-sovereign-core-mv", "aien-protocols" => "aien-protocols-mv",
        "benchmarks" => "benchmarks-mv", "physics" => "physics-mv", other => other,
    };
    let suffix = if rest.starts_with("pull/") || rest == "pulls" { "patches" }
        else if rest.starts_with("issues/") { "issues" }
        else if rest.starts_with("releases/") { "releases" } else { rest };
    format!("{FORGE}{repo}{}{}", if suffix.is_empty() { "" } else { "/" }, suffix)
}

/// Project only owned hyperlink attributes. Every other byte of a retained body is preserved.
/// This independent oracle lets whole-body checks retain their strength after navigation moves.
pub fn project_markup(source: &str) -> String {
    let mut result = source.to_owned();
    for quote in ['"', '\''] {
        let marker = format!("href={quote}https://github.com/aien-dev/");
        let mut output = String::new();
        let mut remaining = result.as_str();
        while let Some(start) = remaining.find(&marker) {
            let url_start = start + 6;
            let Some(end) = remaining[url_start..].find(quote).map(|n| url_start + n) else { break };
            output.push_str(&remaining[..url_start]);
            output.push_str(&project_href(&remaining[url_start..end]));
            remaining = &remaining[end..];
        }
        output.push_str(remaining);
        result = output;
    }
    result
}

pub fn foot_labelled(href: &str, label: &str, target: Target) -> Markup {
    let href = project_href(href);
    debug_assert!(href.starts_with(FORGE), "box link must point at Interplane: {href}");
    let label = label.replace("GitHub", "Interplane");
    let class = match target {
        Target::Evidence => "box-link",
        Target::Source => "box-link box-link-source",
    };
    html! {
        a class=(class) href=(href) target="_blank" rel="noopener noreferrer" {
            (label) " " span class="box-arrow" aria-hidden="true" { "\u{2197}" }
        }
        (crate::forge::receipt_code(&href))
    }
}

/// Read the value of the first `class="..."` attribute in `tag`.
fn class_value(tag: &str) -> Option<&str> {
    let i = tag.find("class=\"")? + 7;
    let rest = &tag[i..];
    let j = rest.find('"')?;
    Some(&rest[..j])
}

fn href_value(tag: &str) -> Option<&str> {
    let i = tag.find("href=\"")? + 6;
    let rest = &tag[i..];
    let j = rest.find('"')?;
    Some(&rest[..j])
}

/// Counts the boxes on a rendered page and checks that every one of them
/// contains an `a.box-link` whose href is on the forge. A box's region runs
/// from its opening tag to the next box's opening tag (boxes do not nest),
/// so a box whose link is missing, or whose link points anywhere but
/// the forge, is reported with the first words of its tag.
pub fn check_boxes(page: &str) -> Result<usize, String> {
    // Every opening tag, with its position.
    let mut tags: Vec<(usize, &str)> = Vec::new();
    let mut i = 0;
    while let Some(off) = page[i..].find('<') {
        let start = i + off;
        let Some(len) = page[start..].find('>') else { break };
        let tag = &page[start..start + len + 1];
        if !tag.starts_with("</") && !tag.starts_with("<!") {
            tags.push((start, tag));
        }
        i = start + len + 1;
    }
    let is_box = |tag: &str| {
        class_value(tag)
            .map(|c| c.split_whitespace().any(|t| BOX_CLASSES.contains(&t)))
            .unwrap_or(false)
    };
    let box_starts: Vec<usize> = (0..tags.len()).filter(|&k| is_box(tags[k].1)).collect();
    let mut problems = Vec::new();
    for (n, &k) in box_starts.iter().enumerate() {
        let end = box_starts.get(n + 1).copied().unwrap_or(tags.len());
        let has = |tag: &str, want: &str| class_value(tag).map(|c| c.split_whitespace().any(|t| t == want)).unwrap_or(false);
        // A box naming a repository with no Radicle copy says so (class box-none) instead of linking.
        let link = tags[k + 1..end]
            .iter()
            .find(|(_, tag)| (tag.starts_with("<a ") && has(tag, "box-link")) || has(tag, "box-none"));
        if link.is_some_and(|(_, tag)| !tag.starts_with("<a ")) {
            continue;
        }
        match link.map(|(_, tag)| href_value(tag)) {
            Some(Some(h)) if h.starts_with(FORGE) || radicle_tree(h) => {}
            Some(other) => problems.push(format!("box {} has a box-link off the forge: {other:?}", short(tags[k].1))),
            None => problems.push(format!("box without an Interplane link: {}", short(tags[k].1))),
        }
    }
    if problems.is_empty() {
        Ok(box_starts.len())
    } else {
        Err(problems.join("\n"))
    }
}

/// A rosa radicle.network repository page, bare or at a `/tree/` path: the
/// home of a public repository that the forge does not serve.
fn radicle_tree(h: &str) -> bool {
    let Some(rest) = h.strip_prefix(crate::forge::RADNET).and_then(|r| r.strip_prefix("/rad:z")) else { return false };
    let (id, path) = rest.split_once('/').map_or((rest, None), |(id, p)| (id, Some(p)));
    !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_alphanumeric())
        && path.is_none_or(|p| p.strip_prefix("tree/").is_some_and(|t| !t.is_empty()))
}

fn short(tag: &str) -> &str {
    let n = tag.char_indices().nth(90).map(|(i, _)| i).unwrap_or(tag.len());
    &tag[..n]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foot_projects_source_reference_to_interplane() {
        let s = foot("https://github.com/aien-dev/omega-mv/pull/88", Target::Evidence).into_string();
        assert!(s.starts_with("<a class=\"box-link\" href=\"https://interplane.io/drakestapleton/omega-mv/patches\""));
        assert!(s.contains("Evidence on the forge"));
        assert!(s.contains('\u{2197}'));
        assert_eq!(s.matches("<a ").count(), 1);
        assert!(s.ends_with("</a>"), "a patch page names no commit, so no receipt code: {s}");
        let c = foot("https://interplane.io/drakestapleton/omega-mv/commit/1b75aa81bd6f", Target::Evidence).into_string();
        assert!(c.ends_with("</a> <code>rad:z6do9WDBhuSnvopDkgFdFr1yWA62 1b75aa81bd6f</code>"), "{c}");
        let src = foot(&source_href("crates/site-builder/src/components/status.rs"), Target::Source).into_string();
        assert!(src.contains("box-link-source") && src.contains("Source on the forge"));
        assert!(src.contains("https://interplane.io/drakestapleton/aienos.com/blob/main/crates/site-builder/src/components/status.rs"));
    }

    #[test]
    fn check_counts_linked_boxes() {
        let page = r#"<div class="x"><article class="mx-card" id="a"><h3>A</h3><a href="/x">in</a><a class="box-link" href="https://interplane.io/drakestapleton/x">Evidence</a></article><li class="hub-card"><a class="box-link box-link-source" href="https://interplane.io/drakestapleton/aienos.com/blob/main/f.rs">Source</a></li></div>"#;
        assert_eq!(check_boxes(page), Ok(2));
        assert_eq!(check_boxes("<p>no boxes</p>"), Ok(0));
    }

    #[test]
    fn check_rejects_a_box_without_a_link() {
        let page = r#"<article class="mx-card"><a href="https://interplane.io/drakestapleton/x">plain</a></article><article class="rs-card"><a class="box-link" href="https://interplane.io/drakestapleton/y">ok</a></article>"#;
        let err = check_boxes(page).unwrap_err();
        assert!(err.contains("box without an Interplane link"), "{err}");
        assert!(err.contains("mx-card"), "{err}");
        assert!(!err.contains("rs-card"), "{err}");
    }

    #[test]
    fn check_rejects_a_link_off_the_forge() {
        let page = r#"<li class="now-tl"><a class="box-link" href="/now/">here</a></li>"#;
        let err = check_boxes(page).unwrap_err();
        assert!(err.contains("off the forge"), "{err}");
        let page = r#"<li class="now-tl"><a class="box-link">no href</a></li>"#;
        assert!(check_boxes(page).is_err());
    }

    #[test]
    fn check_accepts_only_tree_paths_after_a_radicle_id() {
        let ok = r#"<li class="now-tl"><a class="box-link" href="https://radicle.network/nodes/rosa.radicle.network/rad:z6do9WDBhuSnvopDkgFdFr1yWA62/tree/main/src">t</a></li>"#;
        assert_eq!(check_boxes(ok), Ok(1));
        let bare = r#"<li class="now-tl"><a class="box-link" href="https://radicle.network/nodes/rosa.radicle.network/rad:z6do9WDBhuSnvopDkgFdFr1yWA62">r</a></li>"#;
        assert_eq!(check_boxes(bare), Ok(1));
        for bad in ["/blob/main/src", "/", "/commits"] {
            let page = format!(r#"<li class="now-tl"><a class="box-link" href="https://radicle.network/nodes/rosa.radicle.network/rad:z6do9WDBhuSnvopDkgFdFr1yWA62{bad}">b</a></li>"#);
            assert!(check_boxes(&page).unwrap_err().contains("off the forge"), "{bad} is not a tree path");
        }
    }

    #[test]
    fn a_link_in_the_next_box_does_not_count_for_this_one() {
        let page = r#"<div class="glow-box"></div><div class="glow-box"><a class="box-link" href="https://interplane.io/drakestapleton/z">z</a></div>"#;
        assert!(check_boxes(page).is_err());
    }
}

#[cfg(test)]
mod navigation_projection_tests {
    use super::project_markup;
    #[test]
    fn retained_body_changes_only_owned_href_bytes() {
        let source = "<a href=\"https://github.com/aien-dev/omega/blob/abc/source.om\">Source</a><pre>https://github.com/aien-dev/omega\nret add a b</pre>";
        let projected = project_markup(source);
        assert_eq!(projected, source.replacen("href=\"https://github.com/aien-dev/omega/", "href=\"https://interplane.io/drakestapleton/omega-mv/", 1));
        assert_eq!(project_markup("<a href='/omega/'>Omega</a>"), "<a href='/omega/'>Omega</a>");
        assert!(projected.contains("ret add a b"));
    }
}
