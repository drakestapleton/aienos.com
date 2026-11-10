use maud::{html, Markup};

use super::boxlink::{foot, source_href, Target};

pub const POST_SLUG: &str = "aien-v3-research-plan";
pub const POST_TITLE: &str = "The Aien V3 Research Plan";
pub const POST_DATE: &str = "September 27, 2026";
pub const POST_DESCRIPTION: &str = "The ratified V3 of the Aien research plan, the Substrate Edition: the whole-box continuity thesis and six falsifiable hypotheses, H5 to H10.";

pub const CASE_SLUG: &str = "post-llm-case";
pub const CASE_TITLE: &str = "The Case for Verified Learning";
pub const CASE_DATE: &str = "September 27, 2026";
pub const CASE_DESCRIPTION: &str = "A research proposal for a Synthesis Policy Model that proposes programs, verification that checks them, and knowledge kept as inspectable programs. The page separates the proposed architecture from the evidence still needed.";

pub fn render_blog_index() -> Markup {
    html! {
        div class="container blog-wrap" {
            p class="blog-kicker" { "Research notes" }
            h1 class="blog-title" { "Blog" }
            p class="blog-standfirst" {
                "Occasional notes on building Aien V2: what shipped, what the evidence says, and what remains an open question."
            }
            p class="blog-standfirst" {
                "The notes are written while the work is in progress. Each one states what changed, what the evidence supports, and what remains open. Failures stay in the record."
            }
            p class="blog-standfirst" {
                "Posts fall into three groups: research plans, engineering notes on the build, and postmortems of experiments that did not settle the question. The research pages carry the formal papers and their receipts. The blog carries the working record."
            }
            article class="blog-card" {
                p class="blog-date" { (CASE_DATE) }
                h2 class="blog-card-title" {
                    a href=(format!("/{CASE_SLUG}/")) { (CASE_TITLE) }
                }
                p class="blog-excerpt" { (CASE_DESCRIPTION) }
                a class="blog-read-more" href=(format!("/{CASE_SLUG}/")) { "Read the case" }
                (foot(&source_href(&format!("public/{CASE_SLUG}/index.html")), Target::Source))
            }
            article class="blog-card" {
                p class="blog-date" { (POST_DATE) }
                h2 class="blog-card-title" {
                    a href=(format!("/blog/{POST_SLUG}")) { (POST_TITLE) }
                }
                p class="blog-excerpt" { (POST_DESCRIPTION) }
                a class="blog-read-more" href=(format!("/blog/{POST_SLUG}")) { "Read the post" }
                (foot(&source_href("crates/site-builder/src/components/blog.rs"), Target::Source))
            }
        }
    }
}

fn render_brief_callout(title: &str, sub: &str) -> Markup {
    html! {
        div class="pdf-callout" {
            div {
                div class="pdf-callout-title" { (title) }
                div class="pdf-callout-sub" { (sub) }
            }
            a class="pdf-button" href="/research/aien-research-plan.md" {
                "Read the full research plan (Markdown)"
            }
        }
    }
}

fn render_post_body() -> Markup {
    html! {
        p class="lead" {
            "Today I am publishing the ratified V3 of the Aien research plan: the Substrate Edition. It keeps everything V2 established and adds one architectural thesis plus six testable hypotheses that follow from it. The thesis: the box is one thing; the promise is the architecture. Aien's residency is a continuity guarantee over logical state, not a claim that its identity physically inhabits memory. From that follow the research bets: a shared generation-tagged object pool for CPU and GPU cooperation, a logical object ABI across authority boundaries, an epoch-barrier checkpoint that never stops the world, a synthesis cost model that prices data movement first, and the closed loop where OMEGA proposes, AEGIS proves, the machine executes, evidence measures, and OMEGA searches again."
        }
        (render_brief_callout("Aien Research Plan", "The ratified V3, September 27, 2026 edition"))
        h2 { "The thesis" }
        p {
            "V2's brief opened with a single sentence: " strong { "\"Intelligence should be allowed to propose. Evidence should decide.\"" }
            " V3 keeps that and adds a second one for the substrate: " strong { "\"The box is one thing; the promise is the architecture.\"" }
            " Aien lives or dies on continuity of logical state, organized as a pattern across one physical machine, with the architecture deciding which state gets continuity guarantees and which processor microstate is disposable execution detail."
        }
        p {
            "The lineage is deliberately small. A minimal seed (Atlas) awakens AienOS, the trusted substrate. Above it, OMEGA defines, synthesizes, verifies, and realizes programs, keeping the ones that work in a reusable library. Aien, the neural component, learns to guide the search from OMEGA's own verified search traces, never from human text pretraining. The architecture is explicit on this point: neural weights suggest where to search; they do not define meaning, truth, or authority. Verification does."
        }
        h2 { "The research scope" }
        p {
            "I am studying persistent intelligence on hardware I own. The plan makes its assumptions explicit: continuity of logical state, a shared object pool, checked authority boundaries, and experiments that can reject a hypothesis. The published plan carries the details and the evidence ledger."
        }
        h2 { "The Infinite Game" }
        p {
            "The brief also documents how the system is being built, because the construction method mirrors the system itself. Multiple independent AI systems (Gemini, Claude, Codex, Grok, DeepSeek, and Muse) each contribute parts under a human conductor. No single system is trusted with the whole picture. Independent AI watchers review every commit, checking both the work and whether the other reviewers caught the mistakes, and every finding feeds back into a compounding loop that improves the building and the oversight together."
        }
        p {
            "The loop is designed to keep going, including through succession beyond its original conductor. That is the name: this is not a game played to win and finish. It is a game played to keep playing."
        }
        h2 { "The Succession Test" }
        p {
            "There is a standing question underneath all of this work, and it deserves a name. The Turing test asks whether a machine can imitate a human well enough to fool one. That tests mimicry. A better test asks whether a machine can design, build, and verify its own successor, with no human designing, building, or deciding. That tests independence, and it cannot be faked."
        }
        p {
            "Call it the Succession Test. It is falsifiable in a way the Turing test is not. No human judge, no vibes. Either a working successor exists that humans did not build, or it does not. It is also the finish line this program is already aimed at: the roadmap ends at AIEN_SUCCESSION, verified succession beyond the original conductor. The Infinite Game is not played to win. It is played until the players can build the next players."
        }
        h2 { "The claim ledger" }
        p {
            "The most important discipline in the brief is also the simplest. Every claim is sorted into one of three buckets: demonstrated (built and verified, with evidence), active (being built or repaired right now), or target (planned, with the conditions that would weaken or falsify the hypothesis stated up front). The document gives the project a way to fail, and says so plainly:"
        }
        blockquote {
            "\"The correct response to weak evidence is not stronger language. It is a stronger experiment.\""
        }
        p {
            "A plan is a snapshot. This post accompanies the ratified V3 (September 27, 2026) of the research plan; the live project roadmap remains canonical and will keep moving as the work proceeds."
        }
        (render_brief_callout("Read the whole thing", "Thesis, lineage, method, evidence, risks, and the full claim ledger"))
    }
}

pub fn render_blog_post() -> Markup {
    html! {
        div class="container blog-wrap" {
            nav class="blog-crumb" aria-label="Breadcrumb" {
                a href="/blog" { "Blog" } " / " span { (POST_TITLE) }
            }
            article {
                p class="blog-date" { (POST_DATE) }
                h1 class="blog-title" { (POST_TITLE) }
                p class="blog-byline" {
                    "By Drake Stapleton · "
                    a href="mailto:drake@aienos.com" { "drake@aienos.com" }
                }
                (render_post_body())
            }
        }
    }
}
