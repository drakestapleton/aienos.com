//! /aien/ (formerly /allen/): Clean Pure-Omega chat interface for AienOS.
//!
//! Structure and browser script are generated deterministically by seeded Omega
//! (`om/allen-page/allen.om`, `om/allen-page/contract.om`, `om/allen-page/allen-js.om`)
//! via `sh om/allen-page/check.sh`. The guide scores questions locally in the Verdant worker.
//! The opt-in workbench receives the separate same-origin arena stream.
use maud::{html, Markup, PreEscaped};

pub const TITLE: &str = "Ask Aien | AienOS";
pub const DESCRIPTION: &str = "Ask Aien about Omega, Droids, installation or research. A small model in your browser selects an explanation and a link to the published work.";
pub const URL: &str = "https://www.aienos.com/aien/";
pub const SOURCE: &str = "https://interplane.io/drakestapleton/aienos.com/blob/main/om/allen-page/allen.om";

/// The generated skeleton, byte for byte as `check.sh` wrote it.
pub const SKELETON: &str = include_str!("../../../../om/allen-page/main.html");

/// The llms.txt section for /aien/.
pub const LLMS: &str = r#"## Talk to Aien

- [Ask Aien](https://www.aienos.com/aien/): A small topic model runs locally in the browser and selects explanations with sources. Opening the workbench connects the separate particle display.
- [Direct human contact](https://www.aienos.com/contact/): When AienOS or Omega does not have what you need yet, reach Drake on X (`https://x.com/drakestapleton`) or email `drake@aienos.com`.

"#;

pub fn render_allen_page() -> Markup {
    debug_assert!(
        SOURCE.starts_with(crate::forge::FORGE) || crate::forge::valid_repo_link(SOURCE),
        "the published source pointer must point at the forge or Radicle: {SOURCE}"
    );
    html! { (PreEscaped(SKELETON)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn recorded(sidecar: &str) -> &str {
        let want = sidecar.split_whitespace().next().expect("sidecar holds a digest");
        assert_eq!(want.len(), 64, "a sidecar must hold one sha256 digest");
        want
    }

    #[test]
    fn the_embedded_skeleton_matches_its_recorded_sha256() {
        let want = recorded(include_str!("../../../../om/allen-page/main.html.sha256"));
        let got = format!("{:x}", Sha256::digest(SKELETON.as_bytes()));
        assert_eq!(got, want, "the committed skeleton and its digest disagree; run: sh om/allen-page/check.sh");
    }

    #[test]
    fn the_served_script_matches_its_omega_generated_sha256() {
        let script = include_bytes!("../../../../public/js/allen.js");
        let want = recorded(include_str!("../../../../om/allen-page/allen.js.sha256"));
        let got = format!("{:x}", Sha256::digest(script));
        assert_eq!(got, want, "allen.js is generated, never hand-edited; run: sh om/allen-page/check.sh");
    }

    #[test]
    fn the_script_never_parses_network_text_as_markup_or_stores_tracking() {
        let script = include_str!("../../../../public/js/allen.js");
        for banned in [
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "document.write",
            "createContextualFragment",
            "localStorage",
            "sessionStorage",
            "document.cookie",
            "eval(",
            "new Function",
        ] {
            assert!(!script.contains(banned), "allen.js must not use {banned}");
        }
        assert!(script.contains("ev.isComposing || ev.keyCode === 229"), "IME-safe enter submit required");
        assert!(script.contains("function safeUrl("), "links must pass through safeUrl allowlist");
    }

    #[test]
    fn questions_stay_local_and_only_the_optional_arena_fetches() {
        let script = include_str!("../../../../public/js/allen.js");
        assert!(!script.contains("/aien/api/chat") && !script.contains("/aien/api/presence"));
        assert!(script.contains("await guide.ask(text)"));
        assert!(script.contains("get('view') === 'workbench'"));
        assert_eq!(script.matches("fetch(").count(), 1);
        assert!(script.contains("fetch(ARENA + qs,"));
        assert_eq!(script.matches("const ARENA = '/aien/api/session';").count(), 1);
        assert!(!script.contains("'/allen/api/"), "browser calls /aien/api/ only");
        for banned in ["XMLHttpRequest", "WebSocket", "EventSource", "sendBeacon", "importScripts", "fetch('", "fetch(`", "fetch(\""] {
            assert!(!script.contains(banned), "allen.js must not use {banned}");
        }
    }

    #[test]
    fn the_skeleton_declares_chat_slots_and_direct_x_contact() {
        for id in ["allen", "allen-log", "allen-form", "allen-input", "allen-send", "allen-stop", "allen-status", "allen-new", "allen-model", "allen-examples", "aien-welcome"] {
            assert_eq!(SKELETON.matches(&format!(" id=\"{id}\"")).count(), 1, "exactly one #{id} in skeleton");
        }
        assert!(SKELETON.contains("https://x.com/drakestapleton"), "skeleton links Drake on X");
        assert!(SKELETON.contains("mailto:drake@aienos.com"), "skeleton links Drake email");
        assert!(SKELETON.contains("Questions stay in this browser."));
        assert!(SKELETON.contains("data-pane=\"guide\""));
        assert!(!SKELETON.contains("aien-sky"), "legacy cosmos canvas removed");
        assert!(!SKELETON.contains("allen-volunteer"), "legacy volunteer box removed");
    }

    #[test]
    fn copy_stays_first_person_singular_and_dash_clean() {
        let script = include_str!("../../../../public/js/allen.js");
        for text in [LLMS, SKELETON, script] {
            assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "no em or en dash");
            for word in text.split(|c: char| !c.is_ascii_alphabetic()) {
                let w = word.to_ascii_lowercase();
                assert!(!["we", "us", "our", "ours", "ourselves"].contains(&w.as_str()), "plural first person: {word}");
            }
        }
    }

    #[test]
    fn the_stylesheet_stays_on_the_shared_palette_and_compositor_motion() {
        let css = include_str!("../../../../public/assets/allen.css");
        assert!(!css.contains("@import") && !css.contains("url("), "allen.css loads nothing from outside");
        assert!(!css.contains('#'), "allen.css takes its colours from site-tokens.css, not hex literals");
        for line in css.lines().filter(|l| l.contains("transition") || l.contains("animation")) {
            assert!(!line.contains("filter") && !line.contains("box-shadow") && !line.contains("transition: all"), "compositor-only motion: {line}");
        }
    }
}
