//! /cudaplusplus/: CUDA++, the GPU half of Omega, as its own open source
//! project (aien-dev/CUDApp, Apache-2.0 WITH LLVM-exception).
//!
//! The page renders, from `data/cudaplusplus.json`: what CUDA++ is and what
//! it is for; the path from a program to the chip, each hop lit by whose
//! code runs there (mine with a receipt, mine in part, mine being built,
//! firmware as shipped); how I built the path; developer workflows;
//! and installation and rollback down to the experimental kernel driver.
//!
//! The data file is checked at build time: an unknown status word, a PASS
//! without a receipt under evidence/, an IN PROGRESS row without its ledger
//! id, a box that does not link to GitHub, a link to a file on a branch
//! that is not pinned to a full commit, or an em or en dash all fail the
//! build and the tests.

use std::sync::OnceLock;

use maud::{html, Markup};
use serde::Deserialize;

use super::boxlink::{foot_labelled, Target};

pub const TITLE: &str = "CUDA++ | AienOS";
pub const DESCRIPTION: &str = "CUDA++ is the GPU half of Omega, plus scheduling and data movement, on DGX Spark GB10. Its execution path, receipts, developer workflow and installation status.";
pub const URL: &str = "https://www.aienos.com/cudaplusplus/";

/// The data file, compiled in and published as /cudaplusplus.json.
pub const RAW: &str = include_str!("../../data/cudaplusplus.json");

/// Status words a hop or row may carry.
pub const STATUSES: [&str; 4] = ["PASS", "PARTIAL", "IN PROGRESS", "AS SHIPPED"];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub source: Source,
    pub claim: String,
    pub claim_rest: Vec<String>,
    pub purpose_title: String,
    pub purpose: String,
    pub purpose_link: String,
    pub source_note: String,
    pub audit_link: String,
    pub hops: Vec<Hop>,
    pub how_lead: String,
    pub steps: Vec<Card>,
    pub did_not: Vec<String>,
    pub did_not_box: String,
    pub pain_lead: String,
    pub pains: Vec<Row>,
    pub swap_lead: String,
    pub swaps: Vec<Row>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub repo: String,
    pub readme: String,
    pub how: String,
    pub how_branch: String,
    pub how_commit: String,
    pub main_commit: String,
    pub omega_doc: String,
    pub omega_branch: String,
    pub omega_commit: String,
    pub checked: String,
    pub ledger: String,
    pub visibility: String,
    pub owner_ledger: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hop {
    pub step: String,
    pub cuda: String,
    pub ours: String,
    pub status: String,
    pub note: String,
    #[serde(default)]
    pub ledger: Option<String>,
    pub links: Vec<(String, String)>,
    #[serde(rename = "box")]
    pub box_: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub title: String,
    pub text: String,
    pub links: Vec<(String, String)>,
    #[serde(rename = "box")]
    pub box_: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub title: String,
    pub text: String,
    pub status: String,
    #[serde(default)]
    pub ledger: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub receipt: Option<String>,
    pub links: Vec<(String, String)>,
    #[serde(rename = "box")]
    pub box_: String,
}

/// Expands a short link from the data file into a full address.
/// `cp:` / `cp/:` a file / folder on CUDA++ main; `cp@:` a CUDA++ file at a
/// full commit; `om@:` an omega file at a full commit; `ax@:` an aienux file
/// at a full commit; `sc@/:` an aien-sovereign-core folder at a full commit;
/// `s:` a file of this site on main. A link starting with `/` or `#` stays
/// on this site. Files on branches are always pinned to a full commit.
pub fn expand(link: &str) -> Result<String, String> {
    const MAP: [(&str, &str, bool); 7] = [
        ("cp/:", "https://interplane.io/drakestapleton/CUDApp/tree/main/", false),
        ("cp@:", "https://interplane.io/drakestapleton/CUDApp/blob/", true),
        ("cp:", "https://interplane.io/drakestapleton/CUDApp/blob/main/", false),
        ("om@:", "https://interplane.io/drakestapleton/omega-mv/blob/", true),
        ("ax@:", "https://interplane.io/drakestapleton/aienux/blob/", true),
        ("sc@/:", "https://interplane.io/drakestapleton/aien-sovereign-core-mv/tree/", true),
        ("s:", "https://interplane.io/drakestapleton/aienos.com/blob/main/", false),
    ];
    if link.starts_with('/') || link.starts_with('#') {
        return Ok(link.to_string());
    }
    for (prefix, base, pinned) in MAP {
        if let Some(rest) = link.strip_prefix(prefix) {
            if rest.is_empty() || rest.contains("..") || rest.contains(' ') {
                return Err(format!("bad link {link:?}"));
            }
            if pinned {
                let sha = rest.split('/').next().unwrap_or("");
                if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) || !rest[40..].starts_with('/') {
                    return Err(format!("a file on a branch must be pinned to a full commit: {link:?}"));
                }
            }
            return Ok(format!("{base}{rest}"));
        }
    }
    Err(format!("unknown link form {link:?}"))
}

fn gh(link: &str) -> String {
    let h = expand(link).unwrap_or_else(|e| panic!("data/cudaplusplus.json: {e}"));
    assert!(h.starts_with(super::boxlink::FORGE), "data/cudaplusplus.json: box link must be on the forge: {link}");
    h
}

pub fn parse(raw: &str) -> Result<Data, String> {
    serde_json::from_str(raw).map_err(|e| format!("data/cudaplusplus.json does not parse: {e}"))
}

fn check_status(what: &str, status: &str, ledger: &Option<String>, receipt: Option<&str>) -> Result<(), String> {
    if !STATUSES.contains(&status) {
        return Err(format!("{what}: unknown status {status:?}"));
    }
    if status == "IN PROGRESS" {
        match ledger {
            Some(l) if l.starts_with('L') && l[1..].bytes().all(|b| b.is_ascii_digit()) && l.len() > 1 => {}
            _ => return Err(format!("{what}: IN PROGRESS needs its ledger id")),
        }
    }
    if status == "PASS" {
        match receipt {
            Some(r) if r.contains("evidence/") => {}
            _ => return Err(format!("{what}: PASS needs a receipt under evidence/")),
        }
    }
    Ok(())
}

pub fn validate(d: &Data) -> Result<(), String> {
    if RAW.contains('\u{2014}') || RAW.contains('\u{2013}') {
        return Err("data/cudaplusplus.json has an em or en dash".into());
    }
    let mut boxes: Vec<&str> = vec![&d.source.readme, &d.source.how, &d.source.omega_doc, &d.purpose_link, &d.audit_link, &d.did_not_box];
    let mut links: Vec<&str> = Vec::new();
    if d.hops.len() < 8 {
        return Err(format!("the path has {} hops; it runs from the program to the firmware (8)", d.hops.len()));
    }
    for h in &d.hops {
        check_status(&h.step, &h.status, &h.ledger, Some(&h.box_))?;
        boxes.push(&h.box_);
        links.extend(h.links.iter().map(|l| l.1.as_str()));
    }
    for c in &d.steps {
        boxes.push(&c.box_);
        links.extend(c.links.iter().map(|l| l.1.as_str()));
    }
    for r in d.pains.iter().chain(d.swaps.iter()) {
        if r.status == "AS SHIPPED" || r.status == "PARTIAL" {
            return Err(format!("{}: a pain or swap row is PASS or IN PROGRESS", r.title));
        }
        check_status(&r.title, &r.status, &r.ledger, r.receipt.as_deref())?;
        if r.status == "PASS" && r.command.is_none() {
            return Err(format!("{}: a fixed row shows the command that proves it", r.title));
        }
        boxes.push(&r.box_);
        if let Some(rc) = &r.receipt {
            boxes.push(rc);
        }
        links.extend(r.links.iter().map(|l| l.1.as_str()));
    }
    for b in boxes {
        let h = expand(b)?;
        if !h.starts_with(super::boxlink::FORGE) {
            return Err(format!("box link off the forge: {b}"));
        }
    }
    for l in links {
        expand(l)?;
    }
    if d.source.visibility != "private" && d.source.visibility != "public" {
        return Err("source.visibility is private or public".into());
    }
    Ok(())
}

pub fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        let d = parse(RAW).unwrap_or_else(|e| panic!("{e}"));
        validate(&d).unwrap_or_else(|e| panic!("data/cudaplusplus.json: {e}"));
        d
    })
}

fn status_class(s: &str) -> &'static str {
    match s {
        "PASS" => "cp-pass",
        "PARTIAL" => "cp-partial",
        "IN PROGRESS" => "cp-building",
        _ => "cp-nvidia",
    }
}

fn status_word(s: &str, ledger: &Option<String>) -> String {
    match (s, ledger) {
        ("IN PROGRESS", Some(l)) => format!("IN PROGRESS \u{00B7} {l}"),
        ("AS SHIPPED", _) => "AS SHIPPED".to_string(),
        _ => s.to_string(),
    }
}

fn inline_links(links: &[(String, String)]) -> Markup {
    html! {
        @if !links.is_empty() {
            ul class="om-links" {
                @for (label, link) in links {
                    @let h = expand(link).unwrap_or_else(|e| panic!("{e}"));
                    li {
                        @if h.starts_with("https://") {
                            a href=(h) target="_blank" rel="noopener noreferrer" { (label) }
                        } @else {
                            a href=(h) { (label) }
                        }
                    }
                }
            }
        }
    }
}

/// A receipt in evidence/ is evidence; anything else is the source that
/// holds the text.
fn box_foot(link: &str) -> Markup {
    let h = gh(link);
    if link.contains("evidence/") {
        foot_labelled(&h, "Receipt on the forge", Target::Evidence)
    } else {
        foot_labelled(&h, "Source on the forge", Target::Source)
    }
}

fn ext(href: &str, text: &str) -> Markup {
    html! { a href=(href) target="_blank" rel="noopener noreferrer" { (text) } }
}

/// Splits a note into plain text and `https://` links. A trailing period,
/// comma, semicolon, colon or closing parenthesis stays outside the link.
fn link_spans(note: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut rest = note;
    while let Some(start) = rest.find("https://") {
        if start > 0 {
            out.push((false, &rest[..start]));
        }
        let after = &rest[start..];
        let bytes = after.as_bytes();
        let mut end = "https://".len();
        while end < bytes.len() && !bytes[end].is_ascii_whitespace() && !matches!(bytes[end], b'<' | b'>' | b'"' | b'\'') {
            end += 1;
        }
        let mut href_end = end;
        while href_end > "https://".len() && matches!(bytes[href_end - 1], b'.' | b',' | b';' | b':' | b')') {
            href_end -= 1;
        }
        out.push((true, &after[..href_end]));
        rest = &after[href_end..];
    }
    if !rest.is_empty() {
        out.push((false, rest));
    }
    out
}

fn linked_note(note: &str) -> Markup {
    html! {
        @for (is_link, text) in link_spans(note) {
            @if is_link {
                (ext(text, text))
            } @else {
                (text)
            }
        }
    }
}

fn rows(list: &[Row]) -> Markup {
    html! {
        div class="cp-rows" {
            @for r in list {
                article class=(format!("cp-row {}", status_class(&r.status))) {
                    div class="cp-row-head" {
                        h3 class="cp-row-title" { (r.title) }
                        span class="cp-pill" { (status_word(&r.status, &r.ledger)) }
                    }
                    p { (r.text) }
                    @if let Some(c) = &r.command {
                        pre class="cp-cmd" { code { (c) } }
                    }
                    (inline_links(&r.links))
                    @match &r.receipt {
                        Some(rc) => { (box_foot(rc)) }
                        None => { (box_foot(&r.box_)) }
                    }
                }
            }
        }
    }
}

pub fn render_cudaplusplus_page() -> Markup {
    let d = data();
    let ours = d.hops.iter().filter(|h| h.status == "PASS").count();
    let building = d.hops.iter().filter(|h| h.status == "IN PROGRESS").count();
    html! {
        div class="om-page cp-page" {
            header class="om-hero" {
                div class="container" {
                    p class="om-kicker" { "CUDA++ \u{00B7} open source, Apache-2.0 with the LLVM exception" }
                    h1 class="om-title" { (d.claim) }
                    @for p in &d.claim_rest {
                        p class="om-lead" { (p) }
                    }
                    div class="om-verdicts" {
                        div class="om-verdict om-verdict-true" {
                            p class="om-verdict-k" { "What it is for" }
                            p class="om-verdict-s" { (d.purpose_title) }
                            p class="cp-purpose" { (d.purpose) }
                            a class="om-verdict-a" href=(gh(&d.purpose_link)) target="_blank" rel="noopener noreferrer" { "Omega docs/OMEGA.md" }
                        }
                        div class="om-verdict om-verdict-not" {
                            p class="om-verdict-k" { "The repository" }
                            p class="om-verdict-s mono" { (ext(&d.source.repo, "aien-dev/CUDApp")) }
                            p class="cp-purpose" { (linked_note(&d.source_note)) }
                            a class="om-verdict-a" href=(gh(&d.audit_link)) target="_blank" rel="noopener noreferrer" { "The audit, docs/AUDIT.md" }
                        }
                    }
                    p class="om-source" {
                        "Written from the CUDA++ "
                        (ext(&gh(&d.source.readme), "README"))
                        " (main at " span class="mono" { (d.source.main_commit) } "), "
                        (ext(&gh(&d.source.how), "docs/HOW_WE_DID_IT.md"))
                        " (branch " span class="mono" { (d.source.how_branch) } " at " span class="mono" { (d.source.how_commit) } ") and Omega's "
                        (ext(&gh(&d.source.omega_doc), "docs/OMEGA.md"))
                        " (branch " span class="mono" { (d.source.omega_branch) } " at " span class="mono" { (d.source.omega_commit) } "), checked " (d.source.checked) ". "
                        "Ledger item " a href=(format!("/now/#{}", d.source.ledger)) { (d.source.ledger) } " tracks this page; "
                        a href=(format!("/now/#{}", d.source.owner_ledger)) { (d.source.owner_ledger) } " owns the repository. "
                        "Work that is not done shows as in progress with its ledger id. The rest of Omega: "
                        a class="omega-link" href="/omega/" { "What Omega is" } ". Data file: "
                        a href="/cudaplusplus.json" { "/cudaplusplus.json" } "."
                    }
                    nav class="om-toc" aria-label="On this page" {
                        a href="#path" { "From your program to the chip" }
                        a href="#how" { "How I did it" }
                        a href="#pain-points" { "Developer workflow" }
                        a href="#swap" { "Installation and rollback" }
                    }
                }
            }

            section id="path" class="om-section" {
                div class="container" {
                    p class="om-kicker" { "1 \u{00B7} From your program to the chip" }
                    h2 class="om-h2" { "The CUDA++ execution path" }
                    p class="om-sub" {
                        "Each step a GPU program goes through, top to bottom, with the work at that layer. The line on the left shows its state: green with a receipt, blue in part, amber being built, grey firmware as shipped. Today "
                        span class="mono" { (ours) } " steps are mine with a receipt and " span class="mono" { (building) } " is being built."
                    }
                    ol class="cp-path" {
                        @for h in &d.hops {
                            li class=(format!("cp-hop {}", status_class(&h.status))) {
                                span class="cp-node" aria-hidden="true" {}
                                div class="cp-hop-body" {
                                    p class="cp-step" { (h.step) }
                                    p class="cp-cuda" { span class="cp-lane" { "Layer" } " " (h.cuda) }
                                    p class="cp-ours" { span class="cp-lane cp-lane-ours" { "Implementation" } " " (h.ours) }
                                    (inline_links(&h.links))
                                }
                                div class="cp-hop-status" {
                                    span class="cp-pill" { (status_word(&h.status, &h.ledger)) }
                                    @if !h.note.is_empty() { span class="cp-note" { (h.note) } }
                                }
                                (box_foot(&h.box_))
                            }
                        }
                    }
                }
            }

            section id="how" class="om-section" {
                div class="container" {
                    p class="om-kicker" { "2 \u{00B7} How I did it" }
                    h2 class="om-h2" { "How I built the path" }
                    p class="om-sub" { (d.how_lead) }
                    div class="cp-steps" {
                        @for c in &d.steps {
                            article class="cp-card" {
                                h3 class="om-gap-title" { (c.title) }
                                p { (c.text) }
                                (inline_links(&c.links))
                                (box_foot(&c.box_))
                            }
                        }
                    }
                    article class="cp-card cp-didnot" {
                        h3 class="om-gap-title" { "Source and hardware boundaries" }
                        ul class="cp-list" {
                            @for t in &d.did_not { li { (t) } }
                        }
                        (box_foot(&d.did_not_box))
                    }
                }
            }

            section id="pain-points" class="om-section" {
                div class="container" {
                    p class="om-kicker" { "3 \u{00B7} Developer workflow" }
                    h2 class="om-h2" { "Each workflow, its status and the command that shows it" }
                    p class="om-sub" { (d.pain_lead) }
                    (rows(&d.pains))
                }
            }

            section id="swap" class="om-section" {
                div class="container" {
                    p class="om-kicker" { "4 \u{00B7} Installation and rollback" }
                    h2 class="om-h2" { "Down to the kernel driver" }
                    p class="om-sub" { (d.swap_lead) }
                    (rows(&d.swaps))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::boxlink::check_boxes;

    #[test]
    fn data_parses_and_validates() {
        let d = parse(RAW).unwrap();
        validate(&d).unwrap();
        assert!(d.claim.starts_with("CUDA++ is the GPU half of Omega"));
        assert_eq!(d.steps.len(), 4);
    }

    #[test]
    fn repository_is_public() {
        let d = data();
        assert_eq!(d.source.visibility, "public");
        assert_eq!(d.source.repo, "https://interplane.io/drakestapleton/CUDApp");
        let note = d.source_note.to_ascii_lowercase();
        assert!(!note.contains("private"), "{}", d.source_note);
        assert!(!note.contains("safety audit"), "{}", d.source_note);
        assert!(d.source_note.contains("https://interplane.io/drakestapleton/CUDApp"));
        assert!(d.source_note.contains("https://interplane.io/drakestapleton/CUDApp/blob/main/docs/AUDIT.md"));
        assert!(!RAW.contains("private_note"));
        let s = render_cudaplusplus_page().into_string();
        assert!(s.contains("<a href=\"https://interplane.io/drakestapleton/CUDApp\" target=\"_blank\" rel=\"noopener noreferrer\">https://interplane.io/drakestapleton/CUDApp</a>."));
        assert!(s.contains("<a href=\"https://interplane.io/drakestapleton/CUDApp/blob/main/docs/AUDIT.md\" target=\"_blank\" rel=\"noopener noreferrer\">https://interplane.io/drakestapleton/CUDApp/blob/main/docs/AUDIT.md</a>"));
        assert!(s.contains("Apache-2.0 with the LLVM exception"));
        assert!(!s.contains("with LLVM exception"));
        assert!(!s.contains("private until"));
        assert!(!s.contains("CUDAplusplus"));
        assert!(!s.contains("AGPL"));
    }

    #[test]
    fn page_names_it_with_the_plus_signs() {
        let s = render_cudaplusplus_page().into_string();
        assert!(s.contains("<h1 class=\"om-title\">CUDA++ is the GPU half of Omega, plus the motor.</h1>"));
        assert_eq!(s.matches("<h1").count(), 1);
        assert!(s.contains("Useful work on a machine I own."));
        for id in ["path", "how", "pain-points", "swap"] {
            assert!(s.contains(&format!("id=\"{id}\"")), "{id}");
        }
    }

    #[test]
    fn every_box_links_to_the_forge() {
        let s = render_cudaplusplus_page().into_string();
        let n = check_boxes(&s).unwrap();
        let d = data();
        assert_eq!(n, d.hops.len() + d.steps.len() + 1 + d.pains.len() + d.swaps.len());
        assert!(s.contains("https://interplane.io/drakestapleton/CUDApp/blob/62ea5a214d46f36e88cb7b892cecebf1f3e8a172/docs/HOW_WE_DID_IT.md"));
        assert!(!s.contains("github.com"));
    }

    #[test]
    fn pending_work_is_never_shown_as_done() {
        let d = data();
        let s = render_cudaplusplus_page().into_string();
        for r in d.pains.iter().chain(d.swaps.iter()) {
            if r.status == "IN PROGRESS" {
                assert!(s.contains(&format!("IN PROGRESS \u{00B7} {}", r.ledger.as_ref().unwrap())));
            }
        }
        let driver = d.hops.iter().find(|h| h.step == "Kernel driver").unwrap();
        assert_eq!(driver.status, "IN PROGRESS");
        assert_eq!(driver.ledger.as_deref(), Some("L332"));
    }

    #[test]
    fn refusals() {
        let d = parse(&RAW.replacen("\"status\": \"PARTIAL\"", "\"status\": \"ALMOST\"", 1)).unwrap();
        assert!(validate(&d).unwrap_err().contains("unknown status"));
        let mut d = parse(RAW).unwrap();
        d.pains[0].status = "PASS".into();
        assert!(validate(&d).unwrap_err().contains("PASS needs a receipt"));
        let mut d = parse(RAW).unwrap();
        d.swaps[0].ledger = None;
        assert!(validate(&d).unwrap_err().contains("ledger id"));
        let mut d = parse(RAW).unwrap();
        d.pains[0].status = "PASS".into();
        d.pains[0].receipt = Some("cp/:evidence/X".into());
        assert!(validate(&d).unwrap_err().contains("command"));
        let mut d = parse(RAW).unwrap();
        d.pains[0].status = "AS SHIPPED".into();
        assert!(validate(&d).unwrap_err().contains("a pain or swap row"));
        let mut d = parse(RAW).unwrap();
        d.pains[0].status = "NVIDIA".into();
        assert!(validate(&d).unwrap_err().contains("unknown status"));
        assert!(expand("cp@:docs/how-we-did-it/docs/HOW_WE_DID_IT.md").unwrap_err().contains("pinned"));
        assert!(expand("om@:89aad7c/docs/OMEGA.md").is_err());
        assert!(expand("x:foo").is_err());
        assert!(expand("cp:../x").is_err());
    }

    #[test]
    fn no_dashes_and_plain_words() {
        let s = render_cudaplusplus_page().into_string();
        assert!(!s.contains('\u{2014}') && !s.contains('\u{2013}'));
        let lower = s.to_ascii_lowercase();
        for w in ["revolutionary", "blazing", "cutting-edge", "seamless", "world-class", "powerful", "aienix", "game-chang"] {
            assert!(!lower.contains(w), "{w}");
        }
        assert!(!s.contains("cudaplusplus is") && !s.contains("CUDA plus plus"));
    }

    /// Words the receipts do not support (Linear P-DRA-20, items 1 to 14).
    const BANNED: [&str; 7] = ["drop-in", "binary-compatible", "first ever", "replaced cuda", "faster than cuda", "no nvidia software", "works on any nvidia gpu"];
    const QUALIFIER: &str = "Hardware scope: GB10 only. The NVIDIA open kernel module 580.173.02 and NVIDIA-signed firmware remain in the path.";
    /// The retired 35B model's speeds; each one carries its date and the words "retired model".
    const RETIRED_35B: [&str; 4] = ["48.31", "135.1", "22.46", "57.10"];

    fn strings<'a>(v: &'a serde_json::Value, out: &mut Vec<&'a str>) {
        match v {
            serde_json::Value::String(s) => out.push(s),
            serde_json::Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
            serde_json::Value::Object(o) => o.values().for_each(|x| strings(x, out)),
            _ => {}
        }
    }

    /// Every claim in `texts` that breaks the public-claims rule.
    fn claim_violations(name: &str, texts: &[&str]) -> Vec<String> {
        let mut bad = Vec::new();
        for t in texts {
            let lower = t.to_ascii_lowercase();
            for w in BANNED {
                if lower.contains(w) {
                    bad.push(format!("{name}: {w:?} in {t:?}"));
                }
            }
            for n in RETIRED_35B {
                if t.contains(n) && !(t.contains("2026-10-21") && t.contains("retired model")) {
                    bad.push(format!("{name}: {n} without 2026-10-21 and \"retired model\" in {t:?}"));
                }
            }
        }
        bad
    }

    #[test]
    fn public_claims_match_the_receipts() {
        let files = [
            ("data/cudaplusplus.json", RAW),
            ("data/omega.json", crate::components::omega::RAW),
            ("data/models.json", include_str!("../../data/models.json")),
            ("data/machines.json", include_str!("../../data/machines.json")),
        ];
        let mut bad = Vec::new();
        for (name, raw) in files {
            let v: serde_json::Value = serde_json::from_str(raw).unwrap();
            let mut texts = Vec::new();
            strings(&v, &mut texts);
            bad.extend(claim_violations(name, &texts));
        }
        let seo: Vec<&str> = crate::seo::PAGES.iter().map(|p| p.what).collect();
        bad.extend(claim_violations("seo::PAGES", &seo));
        for p in crate::seo::PAGES {
            bad.extend(crate::components::voice::refresh_claims(p.what).into_iter().map(|b| format!("seo::PAGES {}: {b}", p.path)));
        }
        for d in crate::seo::DATA_FILES {
            bad.extend(crate::components::voice::refresh_claims(d.cadence).into_iter().map(|b| format!("seo::DATA_FILES {}: {b}", d.path)));
            if d.cadence.eq_ignore_ascii_case("hourly") {
                bad.push(format!("seo::DATA_FILES {}: cadence \"hourly\"", d.path));
            }
        }
        for (name, raw) in [("om/site/pages.json", include_str!("../../../../om/site/pages.json")), ("om/site/data-files.json", include_str!("../../../../om/site/data-files.json")), ("public/data/agent-repos.json", include_str!("../../../../public/data/agent-repos.json"))] {
            bad.extend(crate::components::voice::refresh_claims(raw).into_iter().map(|b| format!("{name}: {b}")));
            if raw.contains("\"cadence\": \"hourly\"") {
                bad.push(format!("{name}: cadence \"hourly\""));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
        for (name, page) in [("/cudaplusplus/", render_cudaplusplus_page().into_string()), ("/omega/", crate::components::omega::render_omega_page().into_string())] {
            assert!(page.contains(QUALIFIER), "{name} lacks the hardware-scope qualifier");
            assert!(claim_violations(name, &[&page]).is_empty(), "{name}: {:#?}", claim_violations(name, &[&page]));
        }
        let swap = &data().swaps[0].text;
        assert!(swap.contains("planned user-space compatibility entry point") && swap.contains("L401"), "{swap}");
        // /now/: ledger rows stay byte-identical; a withdrawn phrase must carry the note.
        let at = crate::components::now::parse_utc("2026-11-07T18:00Z").unwrap();
        let page = crate::components::now::render_ledger(NOW_SAMPLE, at);
        assert!(crate::components::now::unannotated_withdrawn(&page).is_empty(), "{:#?}", crate::components::now::unannotated_withdrawn(&page));
        assert!(page.matches(crate::components::now::WITHDRAWN_NOTE).count() >= 4, "every row holding a withdrawn phrase carries the note");
        let clean = crate::components::now::render_ledger(&NOW_SAMPLE.lines().filter(|l| !l.starts_with("N00") || l.starts_with("N005")).collect::<Vec<_>>().join("\n"), at);
        assert!(!clean.contains(crate::components::now::WITHDRAWN_NOTE), "a clean row carries no withdrawal note");
        let ledger = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public/data/now.tsv");
        if let Ok(tsv) = std::fs::read_to_string(&ledger) {
            let page = crate::components::now::render_ledger(&tsv, at);
            let bad = crate::components::now::unannotated_withdrawn(&page);
            assert!(bad.is_empty(), "{} : {bad:#?}", ledger.display());
        }
    }

    /// Ledger rows holding withdrawn phrases in the item, the note and done-when,
    /// as an open current card (N001), a folded old row (N002, N003), a settled
    /// line (N004) and one clean row (N005).
    const NOW_SAMPLE: &str = "id\topened_utc\towner\tstatus\titem\tdone_when\tevidence\tupdated_utc\n\
N001\t2026-11-07T17:00Z\tdesk\topen\tShip a drop-in libcuda.so.1\tshim answers\t\t2026-11-07T17:30Z\n\
N002\t2026-11-01T10:00Z\tdesk\topen\tResearch: kernel census\tFirst ever real run lands\t\t2026-11-01T10:00Z\n\
N003\t2026-11-01T10:00Z\tdesk\topen\tResearch: encoder\treceipt filed\tstarted | it replaced CUDA here\t2026-11-01T11:00Z\n\
N004\t2026-11-07T16:00Z\tdesk\tdone\tAgent: speed table\ttable merged\tmerged, Faster than CUDA on one kernel\t2026-11-07T17:00Z\n\
N005\t2026-11-07T16:00Z\tdesk\topen\tAgent: plain row\tdone\tnothing to withdraw\t2026-11-07T17:00Z\n";

    #[test]
    fn public_claims_rule_refuses_planted_claims() {
        for planted in ["A drop-in CUDA.", "It is Binary-Compatible.", "The first ever run.", "It replaced CUDA.", "Faster than CUDA.", "With no NVIDIA software.", "It works on any NVIDIA GPU."] {
            assert_eq!(claim_violations("planted", &[planted]).len(), 1, "{planted}");
        }
        assert_eq!(claim_violations("planted", &["48.31 tokens a second"]).len(), 1);
        assert_eq!(claim_violations("planted", &["57.10 in total (2026-10-21)"]).len(), 1);
        assert!(claim_violations("planted", &["135.1 tokens a second (2026-10-21, retired model)"]).is_empty());
    }

    #[test]
    fn now_rule_refuses_a_withdrawn_phrase_without_its_note() {
        let at = crate::components::now::parse_utc("2026-11-07T18:00Z").unwrap();
        let page = crate::components::now::render_ledger(NOW_SAMPLE, at);
        let stripped = page.replace(crate::components::now::WITHDRAWN_NOTE, "");
        assert!(crate::components::now::unannotated_withdrawn(&stripped).len() >= 4, "the rule must refuse rows whose note was removed");
        let planted = "<li class=\"now-queue-row now-row\" id=\"X1\"><span class=\"now-queue-item\">It works on any NVIDIA GPU</span></li>";
        assert_eq!(crate::components::now::unannotated_withdrawn(planted).len(), 1);
        let note = crate::components::now::WITHDRAWN_NOTE;
        let txt = crate::components::now::unannotated_withdrawn_text;
        assert_eq!(txt("- L401swap: drop-in libcuda.so.1\n\n- L402next row").len(), 1, "a markdown row without the note is refused");
        assert!(txt(&format!("- L401swap: drop-in libcuda.so.1{note}agent x\n\n- L402next row")).is_empty());
        assert_eq!(txt(&format!("- L401swap: drop-in libcuda\n\n- L402next{note}")).len(), 1, "the next row's note does not cover this one");
        assert_eq!(txt(&format!("L212Drake\n\n### A first ever run\n\n[Ledger line 213 on the forge](x){note}")).len(), 1, "a card note must come before its ledger link");
        let full = format!("# Sovereign Intelligence\n\n---\n\n# Now\n\nSource: https://www.aienos.com/now/\nPublished: x.\n\n- L401drop-in{note}\n\n---\n\n# Paper\n\nSource: https://www.aienos.com/research/cuda-paper/\n\nIt is not a drop-in implementation.\n");
        let now = crate::components::now::llms_now_section(&full).expect("llms-full has a /now/ section");
        assert!(txt(now).is_empty() && !now.contains("Paper"), "the DOI negation is outside the /now/ section");
        assert_eq!(txt(&full.replace(note, "")).len(), 2, "without the section cut the rule sees both, so the cut is load-bearing");
    }
}
