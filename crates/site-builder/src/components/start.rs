//! /start/ : the shortest route through the project for a new reader.
//!
//! The page does not restate status figures. It links to the canonical
//! implementation list, the evidence record and the release record, and it
//! names the boundary between AienOS, the author's personal record and
//! Interplane.

use maud::{html, Markup};

use super::narrative::SLOGAN;

pub const TITLE: &str = "Start here | AienOS";
pub const DESCRIPTION: &str = "The shortest route through AienOS: what it is, what exists today, how to check the evidence, how to reproduce or contribute, and where the author and Interplane fit.";
pub const URL: &str = "https://www.aienos.com/start/";

pub fn render_start_page() -> Markup {
    html! {
        article class="narr-page" {
            div class="narr-column" {
                header class="narr-header" {
                    p class="narr-kicker" { "New to AienOS" }
                    h1 class="narr-title" { "Start here" }
                    p class="narr-standfirst" {
                        "Sovereign Intelligence, built on AienOS, is in alpha testing. AienOS is its experimental OS layer. This page is the shortest route from what exists today to its evidence and how to take part."
                    }
                    p class="narr-standfirst" {
                        "Want to try it on your own computer? "
                        a href="/quickstart/" { "The quickstart" }
                        " takes a blank Linux computer to its first answer in five copy and paste steps."
                    }
                    p class="narr-standfirst" {
                        "Here to learn to build with AI? "
                        a href="/learn/" { "Start with a practical working method" }
                        ", then visit "
                        a href="/hive/" { "Hive" }
                        " to watch me work with my coding agents, the wins and the retries both, because that is what building really looks like."
                    }
                }

                section class="narr-section" id="what" {
                    h2 { "1. What it is" }
                    p {
                        "In Aien the AI suggests, the program explains, and a check confirms the result, so you can see exactly why it works. Omega, the language of intelligence, makes human intent, agent structure, proofs, and machine execution explicit and checkable. The Turing measures what was learned, and Cortex keeps the evidence for the next search."
                    }
                    p { (SLOGAN) }
                    p {
                        "The full argument is on "
                        a href="/machine/" { "The Machine" }
                        "."
                    }
                }

                section class="narr-section" id="today" {
                    h2 { "2. What exists today" }
                    p {
                        "The canonical list is the \"What exists today\" section of The Machine. It is rendered from the research status record and it separates built work from open questions. The same list sits beside every experiment on the research status page."
                    }
                    p {
                        a href="/machine/#today" { "What exists today" }
                        " and "
                        a href="/research/status/#implementation" { "the implementation list beside every experiment" }
                        "."
                    }
                    p {
                        "Sovereign Intelligence 1.0 release state: 5-topology pure-Omega stack, Omega NG + Lean 4 verification, and live GB10 receipts at "
                        a href="/v1/" { "/v1/" }
                        ". The canonical layer record remains "
                        a href="/status.json" { "status.json" }
                        "."
                    }
                }

                section class="narr-section" id="evidence" {
                    h2 { "3. Check the evidence" }
                    p {
                        "Every claim is meant to end at a public receipt. Start with the evidence hub, then the experiments, then the interactive Turing guide if you want to feel the measurement rather than read it."
                    }
                    ul {
                        li {
                            a href="/evidence/" { "Evidence" }
                            ": what counts, which source wins when two disagree, and where the receipts live."
                        }
                        li {
                            a href="/experiments/" { "Experiments" }
                            ": the research ladder, failures included."
                        }
                        li {
                            a href="/research/status/" { "Research status" }
                            ": every experiment with its verdict, receipt and limits."
                        }
                        li {
                            a href="/turing/" { "The Turing" }
                            ": an interactive field guide with games and live calculations."
                        }
                    }
                }

                section class="narr-section" id="reproduce" {
                    h2 { "4. Reproduce or contribute" }
                    p {
                        "The site is built by the Rust builder in this repository. "
                        a href="/AGENTS.md" { "AGENTS.md" }
                        " carries the installation, configuration and usage commands. The source, issues and public record are at "
                        a href="https://interplane.io/drakestapleton/aienos.com" { "aien-dev/aienos.com" }
                        "."
                    }
                    p {
                        "To put your own coding agent to work on any Aien repository, start at "
                        a href="/agents/" { "Agents" }
                        ": the rules my agents follow and each repository's own instructions."
                    }
                    p {
                        "For .om coding work, "
                        a href="/agents/#omega-operator" { "install and operate the Omega Harness agent skills" }
                        ". These guide an existing agent through source checks and evidence, but do not install the AienOS runtime or grant hardware access."
                    }
                    p {
                        "The experimental installer targets Linux arm64 and NVIDIA GB10 only; read its limits on the alpha page. To reproduce a result, follow the receipt on its evidence card. To reproduce the site, build it from the repository."
                    }
                }

                section class="narr-section" id="boundaries" {
                    h2 { "5. Who and what is around it" }
                    p {
                        "I am M. Drake Stapleton, and I build AienOS. My "
                        a href="/engineer/" { "About the engineer" }
                        " section is the record of the person, not the project."
                    }
                    p {
                        a href="https://interplane.io/" { "Interplane" }
                        " is an open interoperability protocol between a model and the program that runs it. A model expresses intent; the runtime keeps authority. It is not AienOS, not the operating system, and not the model."
                    }
                }

                p class="narr-more" {
                    a href="/machine/" { "Next: The Machine" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> String {
        render_start_page().into_string()
    }

    #[test]
    fn links_the_canonical_surfaces() {
        let s = page();
        for needle in [
            "href=\"/machine/#today\"",
            "href=\"/research/status/#implementation\"",
            "href=\"/evidence/\"",
            "href=\"/experiments/\"",
            "href=\"/turing/\"",
            "href=\"/AGENTS.md\"",
            "href=\"/status.json\"",
            "href=\"https://interplane.io/drakestapleton/aienos.com\"",
        ] {
            assert!(s.contains(needle), "start page is missing {needle}");
        }
    }

    #[test]
    fn names_the_cross_project_boundaries() {
        let s = page();
        assert!(s.contains("href=\"/engineer/\""), "author link missing");
        assert!(s.contains("not the project"), "author boundary missing");
        assert!(s.contains("https://interplane.io/"), "Interplane link missing");
        assert!(s.contains("not AienOS"), "Interplane boundary missing");
    }

    #[test]
    fn has_no_em_or_en_dash() {
        let s = page();
        assert!(!s.contains('\u{2014}') && !s.contains('\u{2013}'), "start page must not use em or en dashes");
    }
}
