//! /owned/ : "Intelligence should be owned", Drake Stapleton's manifesto.
//!
//! A position page, listed under Philosophy. It argues a stance, so it
//! carries no status words. Every figure in it resolves to a receipt on
//! the forge, and the receipts section says which of them are not on main yet.

use maud::{html, Markup};

use super::boxlink::{foot, source_href, Target};

pub const TITLE: &str = "Intelligence on hardware I own | AienOS";
pub const DESCRIPTION: &str = "Drake Stapleton on keeping the code, data and receipts on hardware he owns, with the recorded limits of the work.";
pub const URL: &str = "https://www.aienos.com/owned/";

/// This file, for a box whose text has no other home on the forge.
const THIS_FILE: &str = "crates/site-builder/src/components/owned.rs";

/// The one sentence the page is built around.
pub const THESIS: &str = "I build Sovereign Intelligence so I can keep the code, the data, and the record of what the machine has done. AienOS is its operating-system layer.";

/// Phrase the build checks for, so the thesis cannot be edited away.
pub const SIGNATURE_LINE: &str = "Drake Stapleton";

struct Receipt {
    title: &'static str,
    says: &'static str,
    /// Forge link, or "" when the record has no Radicle copy (shown as `plain`).
    href: &'static str,
    plain: &'static str,
    /// True when the evidence is on a branch that is not merged to main.
    on_branch: bool,
}

const RECEIPTS: &[Receipt] = &[
    Receipt {
        title: "The licence",
        says: "Omega, CUDApp, Omega Bridge, aien-crypto and physics-mv use Apache-2.0 WITH LLVM-exception. The exception lets anyone ship compiled kernels and binaries under terms they choose; the compiler source itself keeps Apache-2.0 attribution and NOTICE terms. interplane-mv and benchmarks-mv stay plain Apache-2.0.",
        href: "https://interplane.io/drakestapleton/aien-sovereign-core-mv/blob/main/LICENSE",
        plain: "",
        on_branch: false,
    },
    Receipt {
        title: "A 27 billion parameter model on my own engine",
        says: "Qwen3.8-27B in 8-bit form, served by my own server on my own GPU kernels, on one DGX Spark. Measured on the chip alone, not end to end: 7.63 tokens a second of GPU time per token against an arithmetic memory ceiling of 10.15 for this machine and this model, which is 75.17 percent of the ceiling (calc:ce5d974e). Slower than I want. Retired on 2026-11-06, and nothing serves it now.",
        href: "https://interplane.io/drakestapleton/aien-sovereign-core-mv/tree/qwen38/serve-fast/evidence/qwen38-serve-fast-20261019",
        plain: "",
        on_branch: true,
    },
    Receipt {
        title: "The ceiling that number is judged against",
        says: "How the 10.15 tokens a second limit was worked out from the machine's memory speed and the size of the model. Arithmetic, not a measurement.",
        href: "https://interplane.io/drakestapleton/aien-sovereign-core-mv/blob/alpha/ceiling-and-model/docs/qwen38/CEILING.md",
        plain: "",
        on_branch: true,
    },
    Receipt {
        title: "An operating system on a 2017 iMac",
        says: "The AienOS kernel, aienux, boots on an ordinary desktop computer, bare metal.",
        href: "https://interplane.io/drakestapleton/aienux/tree/main/evidence/imac_kernel1_2026-10-17",
        plain: "",
        on_branch: false,
    },
    Receipt {
        title: "Hardware runs on a Raspberry Pi 5",
        says: "The AienOS kernel, aienux, running on a small, inexpensive board, with a receipt for each run.",
        href: "https://interplane.io/drakestapleton/aienux/tree/main/evidence/pi5_hardware_runs_2026-10-13",
        plain: "",
        on_branch: false,
    },
    Receipt {
        title: "The first outside-style install test failed",
        says: "A fresh user account followed the written guide for running the 27B model. The guide did not pass as written. The fixes are queued and the failure stays on the record.",
        href: "https://interplane.io/drakestapleton/aien-sovereign-core-mv/tree/alpha/fresh-account-evidence/evidence/alpha-fresh-account-20261019",
        plain: "",
        on_branch: true,
    },
];

pub fn render_owned() -> Markup {
    html! {
        article class="narr-page" {
            div class="narr-column" {
                header class="narr-header" {
                    p class="narr-kicker" { "Ownership" }
                    h1 class="narr-title" { "Intelligence on hardware I own" }
                    p class="narr-standfirst" { (THESIS) }
                    p class="narr-byline" { (SIGNATURE_LINE) }
                }

                section id="inheritance" class="narr-section" aria-labelledby="inheritance-heading" {
                    h2 id="inheritance-heading" { "Learning from a shared record" }
                    p { "People share knowledge in books, papers, code, and conversations. I want this work to contribute source, experiments, and findings that people can inspect and reproduce." }
                }
                section id="right" class="narr-section" aria-labelledby="right-heading" {
                    h2 id="right-heading" { "Keep a copy" }
                    p { "The public repositories let you read the code, keep a copy, and study how it works under its licence. The release instructions describe the supported machine and the steps to run it." }
                }
                section id="responsibility" class="narr-section" aria-labelledby="responsibility-heading" {
                    h2 id="responsibility-heading" { "Keep a record" }
                    p { "Running it comes with work. Learn how it behaves. Write down what you measured, including failed checks. Share enough detail for the next person to reproduce the result." }
                }
                section id="owned-not-rented" class="narr-section" aria-labelledby="owned-heading" {
                    h2 id="owned-heading" { "The ownership goal" }
                    p { "I want the machine to start, keep its data, change its model, and continue operating on hardware I control. This is a project goal. The receipts below identify the parts that have run and their limits." }
                }
                section id="paywalls" class="narr-section" aria-labelledby="paywalls-heading" {
                    h2 id="paywalls-heading" { "Choose how to run it" }
                    p { "The source and release instructions describe the hardware and software needed for each exercised path. Check that scope before installing or running an experiment." }
                }
                section id="aien" class="narr-section" aria-labelledby="aien-heading" {
                    h2 id="aien-heading" { "What I have built" }
                    p { "The code I and my agents write is public under the project licence. I report speed against the physical limits of the measured hardware and link the receipts." }
                    p {
                        "Here is the evidence recorded with this page, with its original limits beside it. The " a href="/alpha/" { "release page" } " carries the current release state. The receipt notes preserve whether each record was on an unmerged branch when this page was written."
                    }
                    ul class="hub-cards" {
                        @for r in RECEIPTS {
                            li class="hub-card" {
                                @if r.href.is_empty() {
                                    (r.title) " " code { (r.plain) }
                                } @else {
                                    a href=(r.href) target="_blank" rel="noopener noreferrer" { (r.title) }
                                }
                                p { (r.says) }
                                @if r.on_branch {
                                    p class="hub-note" { "This receipt is on a branch that is not merged to main yet." }
                                }
                                @if r.href.is_empty() {
                                    (foot(&source_href(THIS_FILE), Target::Source))
                                } @else {
                                    (foot(r.href, Target::Evidence))
                                }
                            }
                        }
                    }
                    h3 { "Limits recorded with these receipts" }
                    p {
                        "At the time of these receipts, Aien was pre-alpha. The model I served was trained by others and kept its maker's licence. I had not trained a model of my own. The install guide failed its first test. Speed was below the ceiling. I would rather you read those limits here than discover them later. These historical receipts do not establish the state of a later release."
                    }
                }

                section id="ask" class="narr-section" aria-labelledby="ask-heading" {
                    h2 id="ask-heading" { "The ask" }
                    p {
                        "Run it yourself. Whatever you run, on whatever machine you own, keep a copy and learn how it works."
                    }
                    p {
                        "If you want to help here, read the code at "
                        a href="https://interplane.io/drakestapleton" target="_blank" rel="noopener noreferrer" { "the forge" }
                        ". Break the install guide and tell me where. Send a change. Publish what you measure, good or bad, with the receipt beside it."
                    }
                    p {
                        "Then tell someone else that they are allowed to do the same."
                    }
                    p class="narr-byline" { (SIGNATURE_LINE) }
                    ul class="hub-cards" {
                        li class="hub-card" {
                            a href="/philosophy/" { "More on the philosophy behind Aien" }
                            p { "The Stapleton Doctrine and the Post-LLM Case, argued as positions and not as experimental results." }
                            (foot(&source_href(THIS_FILE), Target::Source))
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::base::render_page_layout;

    fn page() -> String {
        render_page_layout(TITLE, DESCRIPTION, URL, "article", html! {}, render_owned()).into_string()
    }

    #[test]
    fn thesis_and_signature_are_present() {
        let p = page();
        assert!(p.contains(THESIS));
        assert!(p.contains(SIGNATURE_LINE));
    }

    #[test]
    fn no_em_or_en_dashes() {
        let p = page();
        assert!(!p.contains('\u{2014}'), "em dash in /owned/");
        assert!(!p.contains('\u{2013}'), "en dash in /owned/");
    }

    #[test]
    fn every_box_links_to_the_forge() {
        let p = page();
        let n = crate::components::boxlink::check_boxes(&p).expect("a box lacks its forge link");
        assert_eq!(n, RECEIPTS.len() + 1);
    }

    #[test]
    fn receipts_point_at_the_forge_or_stay_plain() {
        for r in RECEIPTS {
            assert!(
                (r.href.is_empty() && !r.plain.is_empty()) || r.href.starts_with("https://interplane.io/drakestapleton/"),
                "{} -> {}",
                r.title,
                r.href
            );
        }
    }

    #[test]
    fn no_status_words_on_a_position_page() {
        let body = render_owned().into_string();
        for s in crate::components::research_status::ALLOWED_STATUSES {
            assert!(!body.contains(s), "status word {s} on /owned/");
        }
    }

    #[test]
    fn comparisons_are_dated_and_sourced_or_absent() {
        let body = render_owned().into_string();
        let problems = crate::components::machines::comparison_errors(&body);
        assert!(problems.is_empty(), "comparison problem on /owned/: {problems:?}");
        assert!(crate::components::machines::comparison_problem("faster than ChatGPT").is_some());
        assert!(crate::components::machines::comparison_problem(
            "On 2026-10-21 this was faster than the published ChatGPT figure (https://example.com/n)."
        ).is_some());
        assert!(crate::components::machines::comparison_problem(
            "On 2026-10-21 this was faster than the published ChatGPT figure (https://interplane.io/drakestapleton/sovereign-intelligence)."
        ).is_none());
    }
}
