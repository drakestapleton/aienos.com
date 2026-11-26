//! Seeded Omega owns the Sovereign Intelligence 1.0 page structure and browser client.
use maud::{html, Markup, PreEscaped};
pub const TITLE: &str = "Sovereign Intelligence 1.0 | AienOS";
pub const DESCRIPTION: &str = "Sovereign Intelligence 1.0, built on AienOS: 408 bytes to silicon, Omega NG + Lean 4 verification, 1-command installer, and live GB10 receipts.";
pub const URL: &str = "https://www.aienos.com/1.0/";
pub const PAGE: &str = include_str!("../../../../om/alpha-page/main.html");
pub fn render_alpha_page() -> Markup { html! { (PreEscaped(PAGE)) } }
pub fn render_alpha_entry() -> Markup {
    html! {
        a href="/1.0/" style="display:block;padding:24px;text-align:center;background:var(--bg-surface);border-bottom:1px solid var(--accent-green);color:var(--text-primary);" {
            strong style="color:var(--accent-green);font-family:var(--font-mono);" { "SOVEREIGN INTELLIGENCE 1.0 · LIVE" }
            " · Built on AienOS. Read the 1.0 architecture, Lean 4 proofs, and receipts. "
            span style="text-decoration:underline;text-underline-offset:4px;" { "Get the 1.0 installer →" }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn alpha_generated_artifacts_match_hashes() {
        for (bytes, receipt) in [
            (PAGE.as_bytes(), include_str!("../../../../om/alpha-page/main.html.sha256")),
            (include_bytes!("../../../../public/js/alpha.js").as_slice(), include_str!("../../../../om/alpha-page/alpha.js.sha256")),
            (include_bytes!("../../../../public/alpha/wizard.om").as_slice(), include_str!("../../../../om/alpha-page/wizard.om.sha256")),
        ] {
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), receipt.split_whitespace().next().expect("digest"));
        }
    }
    #[test]
    fn alpha_preserves_install_and_evidence_boundaries() {
        for text in ["git clone https://interplane.io/drakestapleton/sovereign-intelligence &amp;&amp; cd sovereign-intelligence &amp;&amp; sh install-si-1.0.sh", "SOVEREIGN INTELLIGENCE 1.0", "PHYSICAL_SILICON=NOT_RUN", "GB10", "Omega NG", "Lean 4", "id=\"alpha-motion\""] {
            assert!(PAGE.contains(text), "missing {text}");
        }
        for banned in ["curl -fsSL", "| sh", "href=\"/install.sh\"", "alpha-20261026.2"] {
            assert!(!PAGE.contains(banned), "/1.0/ must not carry stale alpha or remote-pipe install commands: {banned}");
        }
        let css = include_str!("../../../../public/assets/alpha.css");
        assert!(css.contains("prefers-reduced-motion:no-preference"));
        assert!(css.contains("[data-motion=\"on\"]"));
        assert!(!css.contains("http"));
    }
}
