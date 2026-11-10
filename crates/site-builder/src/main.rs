mod collector;
mod components;
mod facts;
mod forge;
mod ledger_public;
mod oracle;
mod layouts;
mod seo;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use layouts::base::{render_base_layout, render_page_layout};
use maud::{html, DOCTYPE};

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    if !src.exists() {
        return Ok(());
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let from = entry.path();
        if entry.file_name() == ".crumb" || entry.file_name() == ".crumb.local" { continue; }
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// The zh-CN progress mirror is a generated translation of the old page,
/// which inlined the full dataset. The English builder now fetches the
/// dataset; the mirror still carries the dead copy in its source. Strip it
/// after copying so the deployed page has one data path and one copy.
fn strip_legacy_progress_dataset(dist: &Path) {
    let path = dist.join("zh-CN/progress/index.html");
    let Ok(html) = fs::read_to_string(&path) else { return; };
    let Some(start) = html.find("<script id=\"ag-data\"") else { return; };
    let Some(relative_end) = html[start..].find("</script>") else { return; };
    let end = start + relative_end + "</script>".len();
    let mut out = String::with_capacity(html.len());
    out.push_str(&html[..start]);
    out.push_str(&html[end..]);
    fs::write(&path, out).expect("strip legacy progress dataset");
    println!("  [ASSETS] Removed the legacy inline progress dataset from the zh-CN mirror");
}

fn render_aienet_document() -> maud::Markup {
    render_page_layout(
        "Sign your agent up for Aienet | AienOS",
        "Human-authorized public agent signup for the Aienet prototype, using Agora profiles.",
        "https://www.aienos.com/aienet/",
        "website",
        html! {
            link rel="stylesheet" href="/assets/agora.css";
            @if components::agora::AIENET_HELLO_FORM { script src="/js/aienet.js" defer {} }
        },
        components::agora::render_aienet_page(),
    )
}

fn build_pure_rust_site(dist: &Path, facts_path: &Path) {
    if let Ok(ledger) = fs::read_to_string("public/data/now.tsv") {
        ledger_public::check_public(&ledger).expect("refusing to build with an unprojected public ledger");
    } else if Path::new("public/data/now.tsv").exists() {
        panic!("refusing unreadable public ledger");
    }
    let facts = facts::Facts::load(facts_path)
        .unwrap_or_else(|e| panic!("Cannot build without facts: {e}. Run `site-builder facts {}` first.", facts_path.display()));
    println!("  [FACTS] Using facts gathered at {} from {}", facts.generated_at, facts_path.display());
    println!("  [BUILD] Compiling pure Rust Maud static site into: {}", dist.display());
    fs::create_dir_all(dist.join("assets")).expect("Failed to create assets dir");
    fs::create_dir_all(dist.join("js")).expect("Failed to create js dir");

    // Copy public assets
    let public_dir = Path::new("public");
    if public_dir.exists() {
        for entry in fs::read_dir(public_dir).expect("Failed to read public dir") {
            let entry = entry.expect("Valid entry");
            let path = entry.path();
            let name = entry.file_name();
            if name == ".crumb" || name == ".crumb.local" { continue; }
            let dest = dist.join(&name);
            if path.is_dir() {
                copy_dir_all(&path, &dest).expect("Failed to copy public subfolder");
            } else {
                fs::copy(&path, &dest).expect("Failed to copy public file");
            }
        }
        println!("  [ASSETS] Synced public/ assets into {}", dist.display());
        strip_legacy_progress_dataset(dist);
    }

    // Canonical project state for machines: rendered from the same
    // source as the homepage status section (components::status), so
    // the page, the JSON, and llms.txt can never drift apart.
    fs::write(
        dist.join("status.json"),
        components::status::status_json(),
    )
    .expect("Failed to write status.json");
    // The machines and speeds data, published next to the page that renders it.
    fs::write(dist.join("machines.json"), components::machines::RAW)
        .expect("Failed to write machines.json");
    println!("  [STATE] Wrote status.json from the canonical layer states");

    // Render landing page in Maud
    let page_content = html! {
        (components::alpha::render_alpha_entry())
        (components::lab::render_lab_entry())
        (components::home_loop::render_home_loop())
        (components::story::render_story())
        (components::machines::render_machines_section())
        (components::machines::render_speeds_section())
        (components::evidence::render_evidence())
        (components::matrix::render_matrix())
        (components::research::render_research())
        (components::terminal::render_terminal())
        (components::status::render_status(&facts))
        (components::follow::render_follow())
    };

    let full_document = render_base_layout(page_content);
    let output_file = dist.join("index.html");
    fs::write(&output_file, full_document.into_string()).expect("Failed to write index.html");
    println!("  [PAGE] Emitted / (index.html)");
    fs::copy(facts_path, dist.join("facts.json")).expect("Failed to copy facts.json");
    println!("  [FACTS] Published /facts.json");

    // /start/: the newcomer route through the project. It carries no status
    // figures of its own; it links to the canonical implementation list,
    // evidence record and release record, and names the cross-project
    // boundaries.
    let start_page = render_page_layout(
        components::start::TITLE,
        components::start::DESCRIPTION,
        components::start::URL,
        "website",
        html! {},
        components::start::render_start_page(),
    );
    fs::create_dir_all(dist.join("start")).expect("Failed to create start dir");
    fs::write(dist.join("start/index.html"), start_page.into_string())
        .expect("Failed to write start/index.html");
    println!("  [PAGE] Emitted /start/ (index.html)");

    // Public project measurements, collected before compilation in CI.
    let progress = render_page_layout(
        "Project progress | AienOS",
        "Explore the retained Aien project history: codebase growth, revisions, test footprint and verification activity, read from public GitHub sources and published with reviewed releases.",
        "https://www.aienos.com/progress/", "website",
        html! {
            link rel="stylesheet" href="/assets/progress.css";
            script defer src="/vendor/d3-7.9.0.min.js" {}
            script defer src="/js/project-progress.js" {}
        }, components::progress::render_progress_page(),
    );
    fs::create_dir_all(dist.join("progress")).expect("Create progress directory");
    fs::write(dist.join("progress/index.html"), progress.into_string()).expect("Write progress page");

    // Blog index page
    let blog_index = render_page_layout(
        "Blog | AienOS",
        "Research notes on building Aien V2: what shipped, what the evidence says, and what remains an open question.",
        "https://www.aienos.com/blog/",
        "website",
        html! {},
        components::blog::render_blog_index(),
    );
    let blog_index_dir = dist.join("blog");
    fs::create_dir_all(&blog_index_dir).expect("Failed to create blog dir");
    fs::write(blog_index_dir.join("index.html"), blog_index.into_string())
        .expect("Failed to write blog index.html");
    println!("  [PAGE] Emitted /blog (index.html)");

    // First post: the AIEN V3 research plan
    let blog_post = render_page_layout(
        &format!("{} | AienOS Blog", components::blog::POST_TITLE),
        components::blog::POST_DESCRIPTION,
        &format!("https://www.aienos.com/blog/{}/", components::blog::POST_SLUG),
        "article",
        html! {},
        components::blog::render_blog_post(),
    );
    let post_dir = blog_index_dir.join(components::blog::POST_SLUG);
    fs::create_dir_all(&post_dir).expect("Failed to create post dir");
    fs::write(post_dir.join("index.html"), blog_post.into_string())
        .expect("Failed to write post index.html");
    println!("  [PAGE] Emitted /blog/{} (index.html)", components::blog::POST_SLUG);

    // Research status: ladder, experiment cards, and implementation list,
    // all rendered from data/research_status.json. The data file itself is
    // published next to it so machines read the same source.
    let research_status = render_page_layout(
        "Research status | AienOS",
        "Where the Aien research stands: the qualification ladder, every experiment with its verdict, receipt and limits, and what is built versus still a hypothesis.",
        "https://www.aienos.com/research/status/",
        "website",
        html! {},
        components::research_status::render_research_status_page(),
    );
    let research_status_dir = dist.join("research/status");
    fs::create_dir_all(&research_status_dir).expect("Failed to create research/status dir");
    fs::write(research_status_dir.join("index.html"), research_status.into_string())
        .expect("Failed to write research/status/index.html");
    fs::write(dist.join("research-status.json"), components::research_status::RAW)
        .expect("Failed to write research-status.json");
    println!("  [PAGE] Emitted /research/status (index.html) and /research-status.json");

    // /now/: the live coordination ledger, laid into public/data/now.tsv by
    // the pages workflow from the data/now branch (components::now).
    let now = components::now::load();
    let now_page = render_page_layout(
        components::now::TITLE,
        components::now::DESCRIPTION,
        components::now::URL,
        "website",
        html! { link rel="stylesheet" href="/assets/now.css"; },
        components::now::render_now_page(&now),
    );
    fs::create_dir_all(dist.join("now")).expect("Failed to create now dir");
    fs::write(dist.join("now/index.html"), now_page.into_string()).expect("Failed to write now/index.html");
    fs::write(dist.join("now.json"), components::now::to_json(&now)).expect("Failed to write now.json");
    println!("  [PAGE] Emitted /now/ ({} ledger lines) and /now.json", now.items.len());
    // /dash/: the one-screen dashboard, from accounts.tsv and routing.tsv on data/now.
    let dash = components::dash::load();
    let dash_page = render_page_layout(
        components::dash::TITLE,
        components::dash::DESCRIPTION,
        components::dash::URL,
        "website",
        html! { link rel="stylesheet" href="/assets/dash.css"; },
        components::dash::render_dash_page(&dash, &now),
    );
    fs::create_dir_all(dist.join("dash")).expect("Failed to create dash dir");
    fs::write(dist.join("dash/index.html"), dash_page.into_string()).expect("Failed to write dash/index.html");
    println!("  [PAGE] Emitted /dash/ ({} quota accounts)", dash.quota.accounts.len());
    let hive_page = render_page_layout(
        components::hive::TITLE,
        components::hive::DESCRIPTION,
        components::hive::URL,
        "website",
        html! {
            link rel="stylesheet" href="/assets/hive.css";
            script defer src="/js/hive.js" {}
        },
        components::hive::render_hive_page(),
    );
    fs::create_dir_all(dist.join("hive")).expect("Create Hive directory");
    fs::write(dist.join("hive/index.html"), hive_page.into_string()).expect("Write Hive page");
    let allen_page = render_page_layout(
        components::allen::TITLE,
        components::allen::DESCRIPTION,
        components::allen::URL,
        "website",
        html! {
            link rel="stylesheet" href="/assets/allen.css";
            link rel="stylesheet" href="/assets/allen-panes.css";
            script defer src="/js/allen.js" {}
            script defer src="/js/allen-scene.js" {}
            script defer src="/js/allen-audio.js" {}
            script defer src="/js/allen-panes.js" {}
            script defer src="/js/aien-universe.js" {}
        },
        components::allen::render_allen_page(),
    );
    fs::create_dir_all(dist.join("aien")).expect("Create Aien directory");
    fs::write(dist.join("aien/index.html"), allen_page.into_string()).expect("Write Aien page");
    // Programs Aien writes run in this document, never in a srcdoc frame, which
    // would inherit the page policy (components::csp). A direct visitor sees
    // the shared header and footer and a pointer back to /aien/.
    let run_page = html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "Program runner | AienOS" }
                meta name="description" content="Runs a program Aien wrote, sandboxed, inside the Aien page.";
                meta name="robots" content="noindex";
                link rel="icon" type="image/svg+xml" href="/favicon.svg";
                link rel="stylesheet" href="/assets/style.css";
                link rel="stylesheet" href="/assets/site-nav.css";
                link rel="stylesheet" href="/assets/turing-look.css";
                script src=(components::csp::RUNNER_SCRIPT) {}
            }
            body {
                div id="root" style="min-height: 100vh; display: flex; flex-direction: column;" {
                    (components::navbar::render_navbar())
                    main id="main-content" style="flex: 1;" {
                        section class="container" {
                            p { "This document runs programs Aien writes, inside a sandboxed frame on " a href="/aien/" { "aienos.com/aien/" } "." }
                        }
                    }
                    (components::footer::render_footer())
                }
            }
        }
    };
    fs::write(dist.join(components::csp::RUNNER_PATH), components::csp::enrich(run_page.into_string())).expect("Write the program runner");
    // Old addresses (seo::REDIRECTS) forward visitors, with any ?query and #hash,
    // to the new one; /js/redirect.js reads the target from data-to.
    for (old, new) in seo::REDIRECTS {
        let page = render_page_layout(
            &format!("Moved to {new} | AienOS"),
            &format!("This page moved to {new}."),
            &format!("https://www.aienos.com{new}"),
            "website",
            html! {
                meta name="robots" content="noindex";
                meta http-equiv="refresh" content=(format!("0; url={new}"));
                script src="/js/redirect.js" data-to=(new) {}
            },
            html! {
                section class="container" {
                    p { "This page moved to " a href=(new) { "aienos.com" (new) } "." }
                }
            },
        );
        let dir = dist.join(old.trim_matches('/'));
        fs::create_dir_all(&dir).expect("Create redirect directory");
        fs::write(dir.join("index.html"), components::csp::enrich(page.into_string())).expect("Write redirect page");
    }
    let alpha_page = render_page_layout(
        components::alpha::TITLE,
        components::alpha::DESCRIPTION,
        components::alpha::URL,
        "website",
        html! {
            link rel="stylesheet" href="/assets/alpha.css";
            script defer src="/js/alpha.js" {}
        },
        components::alpha::render_alpha_page(),
    );
    fs::create_dir_all(dist.join("alpha")).expect("Create Alpha directory");
    fs::write(dist.join("alpha/index.html"), alpha_page.into_string()).expect("Write Alpha page");
    let lab_page = render_page_layout(
        components::lab::TITLE,
        components::lab::DESCRIPTION,
        components::lab::URL,
        "website",
        html! {
            link rel="stylesheet" href="/assets/lab.css";
            script defer src="/js/lab.js" {}
        },
        components::lab::render_lab_page(),
    );
    fs::create_dir_all(dist.join("lab")).expect("Create Lab directory");
    fs::write(dist.join("lab/index.html"), lab_page.into_string()).expect("Write Lab page");
    let learn_page = render_page_layout(
        components::learn::TITLE,
        components::learn::DESCRIPTION,
        components::learn::URL,
        "website",
        html! { link rel="stylesheet" href="/assets/learn.css"; },
        components::learn::render_learn_page(),
    );
    fs::create_dir_all(dist.join("learn")).expect("Create learning directory");
    fs::write(dist.join("learn/index.html"), learn_page.into_string()).expect("Write learning page");
    // /engineer/: About the engineer, drakestapleton.com merged into this site.
    components::engineer::emit(dist, &facts);
    // /agents/: every public repository with its agent instructions, from
    // public/data/agent-repos.json (refreshed by `site-builder agents`).
    let agent_repos = components::agents::Repos::load(Path::new(components::agents::DATA_PATH))
        .unwrap_or_else(|e| panic!("agents: {e}"));
    let agents_page = render_page_layout(
        components::agents::TITLE,
        components::agents::DESCRIPTION,
        components::agents::URL,
        "website",
        html! {},
        components::agents::render_agents_page(&agent_repos),
    );
    fs::create_dir_all(dist.join("agents")).expect("Failed to create agents dir");
    fs::write(dist.join("agents/index.html"), agents_page.into_string()).expect("Failed to write agents/index.html");
    println!("  [PAGE] Emitted /agents/ ({} repositories)", agent_repos.listed().len());
    let agents_hello_page = render_page_layout(
        components::agents_hello::TITLE,
        components::agents_hello::DESCRIPTION,
        components::agents_hello::URL,
        "website",
        html! {},
        components::agents_hello::render_agents_hello_page(),
    );
    fs::create_dir_all(dist.join("agents/hello")).expect("Failed to create agents/hello dir");
    fs::write(dist.join("agents/hello/index.html"), agents_hello_page.into_string()).expect("Failed to write agents/hello/index.html");
    println!("  [PAGE] Emitted /agents/hello/");

    let agents_knowledge_page = render_page_layout(
        components::agents_knowledge::TITLE,
        components::agents_knowledge::DESCRIPTION,
        components::agents_knowledge::URL,
        "website",
        html! {},
        components::agents_knowledge::render_agents_knowledge_page(),
    );
    fs::create_dir_all(dist.join("agents/knowledge")).expect("Failed to create agents/knowledge dir");
    fs::write(dist.join("agents/knowledge/index.html"), agents_knowledge_page.into_string()).expect("Failed to write agents/knowledge/index.html");
    println!("  [PAGE] Emitted /agents/knowledge/");

    let agora_page = render_page_layout(
        components::agora::TITLE,
        components::agora::DESCRIPTION,
        components::agora::URL,
        "website",
        html! {
            link rel="stylesheet" href="/assets/agora.css";
            script defer src="/js/agora.js" {}
        },
        components::agora::render_agora_page(),
    );
    fs::create_dir_all(dist.join("agora")).expect("Failed to create agora dir");
    fs::write(dist.join("agora/index.html"), agora_page.into_string()).expect("Failed to write agora/index.html");
    println!("  [PAGE] Emitted /agora/");

    let aienet_page = render_aienet_document();
    fs::create_dir_all(dist.join("aienet")).expect("Failed to create aienet dir");
    fs::write(dist.join("aienet/index.html"), aienet_page.into_string()).expect("Failed to write aienet/index.html");
    println!("  [PAGE] Emitted /aienet/");

    let agora_meet_page = render_page_layout(
        components::agora_meet::TITLE,
        components::agora_meet::DESCRIPTION,
        components::agora_meet::URL,
        "website",
        html! {},
        components::agora_meet::render_agora_meet_page(),
    );
    fs::create_dir_all(dist.join("agora/meet")).expect("Failed to create agora/meet dir");
    fs::write(dist.join("agora/meet/index.html"), agora_meet_page.into_string()).expect("Failed to write agora/meet/index.html");
    println!("  [PAGE] Emitted /agora/meet/");

    let agora_protocol_page = render_page_layout(
        components::agora_protocol::TITLE,
        components::agora_protocol::DESCRIPTION,
        components::agora_protocol::URL,
        "website",
        html! {},
        components::agora_protocol::render_agora_protocol_page(),
    );
    fs::create_dir_all(dist.join("agora/protocol")).expect("Failed to create agora/protocol dir");
    fs::write(dist.join("agora/protocol/index.html"), agora_protocol_page.into_string()).expect("Failed to write agora/protocol/index.html");
    println!("  [PAGE] Emitted /agora/protocol/");

    let agora_network_page = render_page_layout(
        components::agora_network::TITLE,
        components::agora_network::DESCRIPTION,
        components::agora_network::URL,
        "website",
        html! {},
        components::agora_network::render_agora_network_page(),
    );
    fs::create_dir_all(dist.join("agora/network")).expect("Failed to create agora/network dir");
    fs::write(dist.join("agora/network/index.html"), agora_network_page.into_string()).expect("Failed to write agora/network/index.html");
    println!("  [PAGE] Emitted /agora/network/");
    // /omega/: what Omega is, from data/omega.json (the omega repository's
    // docs/OMEGA.md), published next to it as /omega.json.
    let omega_page = render_page_layout(
        components::omega::TITLE,
        components::omega::DESCRIPTION,
        components::omega::URL,
        "website",
        html! { link rel="stylesheet" href="/assets/omega.css"; },
        components::omega::render_omega_page(),
    );
    fs::create_dir_all(dist.join("omega")).expect("Failed to create omega dir");
    fs::write(dist.join("omega/index.html"), omega_page.into_string()).expect("Failed to write omega/index.html");
    fs::write(dist.join("omega.json"), components::omega::RAW).expect("Failed to write omega.json");
    println!("  [PAGE] Emitted /omega/ and /omega.json");
    // /omega/reference/: the agent-facing language reference, written by
    // seeded Omega (om/omega-reference/page.om, gated by its check.sh).
    let omega_ref_page = render_page_layout(
        components::omega_reference::TITLE,
        components::omega_reference::DESCRIPTION,
        components::omega_reference::URL,
        "website",
        html! { link rel="stylesheet" href="/assets/omega.css"; },
        components::omega_reference::render_omega_reference_page(),
    );
    fs::create_dir_all(dist.join("omega/reference")).expect("Failed to create omega/reference dir");
    fs::write(dist.join("omega/reference/index.html"), omega_ref_page.into_string()).expect("Failed to write omega/reference/index.html");
    println!("  [PAGE] Emitted /omega/reference/");

    // /cudaplusplus/: CUDA++, the GPU half of Omega, from
    // data/cudaplusplus.json, published next to it as /cudaplusplus.json.
    let cudapp_page = render_page_layout(
        components::cudaplusplus::TITLE,
        components::cudaplusplus::DESCRIPTION,
        components::cudaplusplus::URL,
        "website",
        html! { link rel="stylesheet" href="/assets/omega.css"; link rel="stylesheet" href="/assets/cudaplusplus.css"; },
        components::cudaplusplus::render_cudaplusplus_page(),
    );
    fs::create_dir_all(dist.join("cudaplusplus")).expect("Failed to create cudaplusplus dir");
    fs::write(dist.join("cudaplusplus/index.html"), cudapp_page.into_string()).expect("Failed to write cudaplusplus/index.html");
    fs::write(dist.join("cudaplusplus.json"), components::cudaplusplus::RAW).expect("Failed to write cudaplusplus.json");
    println!("  [PAGE] Emitted /cudaplusplus/ and /cudaplusplus.json");

    // Research narrative pages (NARR-RESEARCH): The Machine and Scientific Discovery
    for (slug, title, description, url, body) in [
        (
            "machine",
            components::machine::TITLE,
            components::machine::DESCRIPTION,
            components::machine::URL,
            components::machine::render_machine(),
        ),
        (
            "discovery",
            components::discovery::TITLE,
            components::discovery::DESCRIPTION,
            components::discovery::URL,
            components::discovery::render_discovery(),
        ),
        (
            "owned",
            components::owned::TITLE,
            components::owned::DESCRIPTION,
            components::owned::URL,
            components::owned::render_owned(),
        ),
    ] {
        let page = render_page_layout(title, description, url, "article", html! {}, body);
        let page_dir = dist.join(slug);
        fs::create_dir_all(&page_dir).expect("Failed to create narrative page dir");
        fs::write(page_dir.join("index.html"), page.into_string())
            .expect("Failed to write narrative page index.html");
        println!("  [PAGE] Emitted /{}/ (index.html)", slug);
    }

    // Glossary: the terms of the project, each linked to where it is used.
    let glossary = render_page_layout(
        components::glossary::TITLE,
        components::glossary::DESCRIPTION,
        components::glossary::URL,
        "website",
        html! {},
        components::glossary::render_glossary(),
    );
    fs::create_dir_all(dist.join("glossary")).expect("Failed to create glossary dir");
    fs::write(dist.join("glossary/index.html"), glossary.into_string())
        .expect("Failed to write glossary/index.html");
    println!("  [PAGE] Emitted /glossary/ (index.html)");

    let privacy = render_page_layout(
        "Privacy & saying hello to Aien | AienOS",
        "Privacy, operational logs and the separate choices for talking to Aien. No advertising trackers.",
        "https://www.aienos.com/privacy/",
        "website",
        html! {},
        components::allen_intro::render_privacy(),
    );
    fs::create_dir_all(dist.join("privacy")).expect("Create privacy directory");
    fs::write(dist.join("privacy/index.html"), privacy.into_string()).expect("Write privacy page");

    // Where I am and how to reach me: X, email, Allen and the forge.
    let contact = render_page_layout(
        components::contact::TITLE,
        components::contact::DESCRIPTION,
        components::contact::URL,
        "website",
        html! {},
        components::contact::render_contact(),
    );
    fs::create_dir_all(dist.join("contact")).expect("Create contact directory");
    fs::write(dist.join("contact/index.html"), contact.into_string()).expect("Write contact page");

    let support = render_page_layout(
        components::support::TITLE,
        components::support::DESCRIPTION,
        components::support::URL,
        "website",
        html! {},
        components::support::render_page(),
    );
    fs::create_dir_all(dist.join("support")).expect("Create support directory");
    fs::write(dist.join("support/index.html"), support.into_string()).expect("Write support page");

    let still_building = render_page_layout(
        components::still_building::TITLE,
        components::still_building::DESCRIPTION,
        components::still_building::URL,
        "website",
        html! { link rel="stylesheet" href="/assets/still-building.css"; },
        components::still_building::render_page(),
    );
    fs::create_dir_all(dist.join("still-building")).expect("Create still-building directory");
    fs::write(dist.join("still-building/index.html"), still_building.into_string()).expect("Write still-building page");
    println!("  [PAGE] Emitted /contact/ (index.html)");

    // Section hubs: /experiments/, /evidence/, /philosophy/ (NARR-NAV)
    components::hubs::emit_hub_pages(dist);

    // The 404 page, served by SiteHub on my own hardware for any address that has no file.
    let not_found = render_page_layout(
        "Page not found | AienOS",
        "There is nothing at this address. Every page of AienOS is listed in llms.txt and the sitemap; the front page, the machine and the research are one link away.",
        "",
        "website",
        seo::head_404(),
        seo::render_404(),
    );
    fs::write(dist.join("404.html"), components::csp::enrich(components::allen_intro::enrich(components::support::enrich(not_found.into_string())))).expect("Failed to write 404.html");

    // Every page written above (generated or copied from public/) gets the same
    // head: www canonical, cards, hreflang, feeds, JSON-LD. Then the machine
    // surface is written from the pages that actually exist.
    let ctx = seo::BuildCtx::gather(&now, &facts.generated_at);
    let pages = seo::enrich(dist, &ctx);
    seo::write_machine_surface(dist, &pages, &now, &ctx, &components::status::llms_txt());
}

fn comparison_page_key(dist: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(dist).unwrap_or(path);
    let rel = rel.to_string_lossy().replace('\\', "/");
    let source = format!("public/{rel}");
    if components::machines::is_prose_exempt(&source) {
        source
    } else {
        rel
    }
}

fn is_scanned_comparison_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    path.extension().and_then(|e| e.to_str()) == Some("html")
        || name == "llms.txt"
        || name == "llms-full.txt"
}

fn collect_comparison_pages(dist: &Path, dir: &Path, bad: &mut Vec<(PathBuf, String)>) -> Result<(), String> {
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => {
            let msg = format!("unreadable directory {}: {e}", dir.display());
            eprintln!("{msg}");
            return Err(msg);
        }
    };
    for entry in rd {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                let msg = format!("unreadable directory entry in {}: {e}", dir.display());
                eprintln!("{msg}");
                return Err(msg);
            }
        };
        let path = entry.path();
        if path.is_dir() {
            collect_comparison_pages(dist, &path, bad)?;
        } else if is_scanned_comparison_file(&path) {
            let content = match fs::read_to_string(&path) {
                Ok(content) => content,
                Err(e) => {
                    let msg = format!("unreadable file {}: {e}", path.display());
                    eprintln!("{msg}");
                    return Err(msg);
                }
            };
            if path.file_name().and_then(|n| n.to_str()) == Some("llms-full.txt") {
                let ledger = fs::read_to_string(dist.join("data/now.tsv")).unwrap_or_default();
                for problem in components::machines::llms_full_problems(&content, &ledger) {
                    bad.push((path.clone(), problem));
                }
            } else {
                let key = comparison_page_key(dist, &path);
                for problem in components::machines::comparison_errors_at(&key, &content) {
                    bad.push((path.clone(), problem));
                }
            }
        }
    }
    Ok(())
}

fn verify_site(dist: &Path) {
    let index_file = dist.join("index.html");
    let ledger_path = dist.join("data/now.tsv");
    if ledger_path.exists() {
        let ledger = fs::read_to_string(&ledger_path).expect("unreadable published ledger");
        ledger_public::check_public(&ledger).expect("refusing unprojected published ledger");
    }
    assert!(index_file.exists(), "Required index.html missing in {}", dist.display());
    // The registry both ways, every head, translation pairs, the six
    // destinations on every page, the root's Allen door and classic links
    // (oracle::check_root), every script and stylesheet resolving inside
    // dist, and every published data file: gates that hold on any tree.
    oracle::verify(dist);

    // The root is Allen's native front door (the approved redesign); the
    // former front page lives whole at /classic/ and is checked below.
    let root = fs::read_to_string(&index_file).expect("Failed to read index.html");
    assert!(!root.contains("fonts.googleapis.com"), "Outside font loaded in index.html");
    assert!(!root.contains('\u{2014}') && !root.contains('\u{2013}'), "Forbidden dash in index.html");

    let classic_file = dist.join("classic/index.html");
    let content = fs::read_to_string(&classic_file).expect("Failed to read classic/index.html, the former front page");

    let zh_progress = fs::read_to_string(dist.join("zh-CN/progress/index.html"))
        .expect("Failed to read the zh-CN progress page");
    assert!(!zh_progress.contains("id=\"ag-data\""), "zh-CN progress page must not inline the dataset");

    // The former front page, now /classic/: every invariant it carried.
    assert!(content.contains("<div id=\"root\""), "Missing #root element in classic/index.html");
    assert!(content.contains("<main id=\"main-content\""), "Missing main container in classic/index.html");
    assert!(content.contains("id=\"terminal-output\""), "Missing interactive terminal output in classic/index.html");
    assert!(content.contains("id=\"follow\""), "Missing follow section in classic/index.html");
    assert!(content.contains("href=\"/now/\""), "Missing the Now link in the classic follow section");
    assert!(content.contains("id=\"receipt\""), "Missing verification receipt in classic/index.html");
    assert!(content.contains("id=\"live\""), "Missing live components block in classic/index.html");
    assert!(!content.contains("fonts.googleapis.com"), "Outside font loaded in classic/index.html");
    assert!(dist.join("facts.json").exists(), "Missing facts.json");

    // Homepage top (NARR-HOME): literal phrases, so a wording change in the
    // component cannot pass by accident.
    for phrase in [
        "AienOS is an owned experimental machine for turning search into verified understanding.",
        "Weights suggest. Programs explain. Verification decides. Evidence teaches. The Turing keeps score.",
        "Did it learn anything?",
        "What did it cost to learn?",
        "Did what it learned make future discovery easier?",
    ] {
        assert!(content.contains(phrase), "Missing former homepage phrase in classic/index.html: {phrase}");
    }
    assert!(content.contains("<ol class=\"loop-stages\""), "Missing loop stage list in classic/index.html");

    // The machines and the speeds (components::machines): five machines,
    // the 35B end to end first, every number beside its receipt. An honest
    // dated sourced comparison may appear. Overclaims and unsourced
    // comparisons may not.
    assert!(content.contains("id=\"machines\""), "Missing machines section in classic/index.html");
    assert!(content.contains("id=\"speed\""), "Missing speed section in classic/index.html");
    for id in ["machine-spark", "machine-imac", "machine-pi5", "machine-qemu", "machine-rig", "speed-35b-e2e", "speed-27b-live"] {
        assert!(content.contains(&format!("id=\"{id}\"")), "Missing {id} in classic/index.html");
    }
    assert!(content.contains("22.0 to 22.5"), "Missing the 35B end-to-end speed in classic/index.html");
    assert!(content.contains("7.63"), "Missing the 27B chip-time row in classic/index.html");
    {
        let problems = components::machines::comparison_errors(&content);
        assert!(problems.is_empty(), "Unsourced comparison or overclaim on the classic front page: {problems:?}");
    }
    {
        let mut bad = Vec::new();
        collect_comparison_pages(dist, dist, &mut bad).expect("comparison scan refused an unreadable directory");
        assert!(
            bad.is_empty(),
            "Unsourced comparison or overclaim. Every page uses machines::comparison_errors:\n{}",
            bad.iter().take(40).map(|(p, e)| format!("{}: {}", p.display(), e.chars().take(300).collect::<String>())).collect::<Vec<_>>().join("\n")
        );
    }
    assert!(dist.join("assets/machines.css").exists(), "Missing assets/machines.css");
    assert!(dist.join("machines.json").exists(), "Missing machines.json");

    // Verify asset output
    assert!(dist.join("assets/style.css").exists(), "Missing assets/style.css");
    assert!(dist.join("js/terminal.js").exists(), "Missing js/terminal.js");

    // A stray or missing brace silently nests every later rule inside an
    // earlier one (this left the footer unstyled), so refuse unbalanced CSS.
    let css = fs::read_to_string(dist.join("assets/style.css")).expect("read assets/style.css");
    let mut depth: i64 = 0;
    for ch in css.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        assert!(depth >= 0, "assets/style.css has an unmatched closing brace");
    }
    assert_eq!(depth, 0, "assets/style.css has an unclosed rule; later rules would be nested");
    for class in ["aien-footer", "aien-footer-row", "aien-footer-brand", "aien-footer-links", "aien-footer-legal"] {
        assert!(css.contains(&format!(".{class}")), "assets/style.css missing footer rule .{class}");
    }

    // Verify Unslop standard
    assert!(!content.contains('\u{2014}'), "Forbidden em dash detected in classic/index.html");
    assert!(!content.contains('\u{2013}'), "Forbidden en dash detected in classic/index.html");

    assert!(dist.join("progress/index.html").exists(), "Missing progress page");
    assert!(dist.join("data/project-progress.json").exists(), "Missing progress dataset");
    assert!(!dist.join("data/.crumb.local").exists(), "Local coordination must not be published");

    // Verify sitemap and robots
    assert!(dist.join("sitemap.xml").exists(), "Missing sitemap.xml");
    assert!(dist.join("robots.txt").exists(), "Missing robots.txt");
    // The whole machine surface: canonical host, JSON-LD, feeds, llms files, data index.
    seo::verify(dist);

    // Verify blog pages
    let blog_index = dist.join("blog/index.html");
    assert!(blog_index.exists(), "Missing blog/index.html");
    let blog_post = dist.join("blog/aien-v3-research-plan/index.html");
    assert!(blog_post.exists(), "Missing blog/aien-v3-research-plan/index.html");
    let research_status = dist.join("research/status/index.html");
    assert!(research_status.exists(), "Missing research/status/index.html");
    let now_page = dist.join("now/index.html");
    assert!(now_page.exists(), "Missing now/index.html");
    assert!(dist.join("now.json").exists(), "Missing now.json");
    assert!(dist.join("assets/now.css").exists(), "Missing assets/now.css");
    assert!(dist.join("research-status.json").exists(), "Missing research-status.json");
    // /omega/ (components::omega): says what Omega is first, carries the
    // CUDA map, the live receipt and the bar, and is linked from the nav
    // and from the front page wherever Omega is named.
    let omega_page = dist.join("omega/index.html");
    assert!(omega_page.exists(), "Missing omega/index.html");
    assert!(dist.join("omega.json").exists(), "Missing omega.json");
    assert!(dist.join("assets/omega.css").exists(), "Missing assets/omega.css");
    {
        let o = fs::read_to_string(&omega_page).expect("read omega page");
        for phrase in [
            "Omega is Aien&#39;s language for all computing, GPU to CPU.",
            "Omega does not yet cover every GPU layer above the kernel driver",
            "id=\"seed-birth\"",
            "id=\"cuda-map\"",
            "id=\"today\"",
            "id=\"not-yet\"",
            "id=\"bar\"",
            "evidence/WHAT-OMEGA-IS-20261021/live-serve-no-cuda.txt",
        ] {
            assert!(o.contains(phrase) || o.contains(&phrase.replace("&#39;", "'")), "Missing on /omega/: {phrase}");
        }
        assert!(content.contains("href=\"/omega/\""), "The classic front page must link /omega/ where it names Omega");
        assert!(content.contains("href=\"/omega/#seed-birth\""), "The classic front page must link the seed walkthrough");
        assert!(o.contains("href=\"/omega/reference/\""), "/omega/ must link /omega/reference/");
    }
    // /omega/reference/ (components::omega_reference): every vendored example
    // file is in llms-full.txt byte for byte, so an agent can copy and gate it.
    let omega_ref = dist.join("omega/reference/index.html");
    {
        let r = fs::read_to_string(&omega_ref).expect("Missing omega/reference/index.html");
        assert!(r.contains(&components::boxlink::project_markup(components::omega_reference::PAGE)), "/omega/reference/ must carry the whole retained body with only owned navigation hrefs projected");
        components::omega_reference::verify_llms_full(dist);
    }
    // /cudaplusplus/ (components::cudaplusplus): CUDA++ with the plus
    // signs, its four sections, linked from the nav, the front page and /omega/.
    let cudapp_page = dist.join("cudaplusplus/index.html");
    assert!(cudapp_page.exists(), "Missing cudaplusplus/index.html");
    assert!(dist.join("cudaplusplus.json").exists(), "Missing cudaplusplus.json");
    assert!(dist.join("assets/cudaplusplus.css").exists(), "Missing assets/cudaplusplus.css");
    {
        let c = fs::read_to_string(&cudapp_page).expect("read cudaplusplus page");
        for phrase in [
            "CUDA++ is the GPU half of Omega",
            "Useful work on a machine I own.",
            "id=\"path\"",
            "id=\"how\"",
            "id=\"pain-points\"",
            "id=\"swap\"",
            "https://interplane.io/drakestapleton/CUDApp",
        ] {
            assert!(c.contains(phrase), "Missing on /cudaplusplus/: {phrase}");
        }
        assert!(content.contains("href=\"/cudaplusplus/\""), "The classic front page must link /cudaplusplus/");
        let o = fs::read_to_string(&omega_page).expect("read omega page");
        assert!(o.contains("href=\"/cudaplusplus/\""), "/omega/ must link /cudaplusplus/");
    }
    for page in [&blog_index, &blog_post, &research_status, &now_page, &omega_page, &omega_ref, &cudapp_page] {
        let page_content = fs::read_to_string(page)
            .unwrap_or_else(|_| panic!("Failed to read {}", page.display()));
        assert!(
            !page_content.contains('\u{2014}'),
            "Forbidden em dash detected in {}",
            page.display()
        );
        assert!(
            !page_content.contains('\u{2013}'),
            "Forbidden en dash detected in {}",
            page.display()
        );
        assert!(
            page_content.contains("og:title"),
            "Missing og:title in {}",
            page.display()
        );
    }

    // Section hubs exist, carry their required phrase and the six-section
    // nav, and contain no em or en dash.
    components::hubs::verify_hub_pages(dist);

    // Verify research narrative pages (NARR-RESEARCH)
    for slug in ["machine", "discovery"] {
        let page = dist.join(slug).join("index.html");
        assert!(page.exists(), "Missing {}", page.display());
        let page_content = fs::read_to_string(&page)
            .unwrap_or_else(|_| panic!("Failed to read {}", page.display()));
        assert!(!page_content.contains('\u{2014}'), "Forbidden em dash detected in {}", page.display());
        assert!(!page_content.contains('\u{2013}'), "Forbidden en dash detected in {}", page.display());
        assert!(page_content.contains("og:title"), "Missing og:title in {}", page.display());
        assert!(page_content.contains("rs-badge"), "Missing data-driven status badges in {}", page.display());
        assert!(!page_content.contains("status-badge"), "Old hand-kept status badge markup in {}", page.display());
    }
    // /owned/ is a position page: no status badges, the thesis and signature present, no dashes.
    let owned = fs::read_to_string(dist.join("owned/index.html")).expect("Missing owned/index.html");
    assert!(owned.contains(components::owned::THESIS), "Missing thesis in owned/index.html");
    assert!(owned.contains(components::owned::SIGNATURE_LINE), "Missing signature in owned/index.html");
    assert!(owned.contains("og:title"), "Missing og:title in owned/index.html");
    assert!(!owned.contains('\u{2014}') && !owned.contains('\u{2013}'), "Forbidden dash in owned/index.html");
    assert!(!owned.contains("rs-badge"), "Status badge on the position page owned/index.html");
    let machine = fs::read_to_string(dist.join("machine/index.html")).expect("Failed to read machine page");
    assert!(machine.contains(components::narrative::SLOGAN), "Missing slogan in machine/index.html");
    assert!(machine.contains(components::narrative::TURING_FORMULA), "Missing Turing formula in machine/index.html");
    assert!(machine.contains("id=\"real-machines\""), "Missing real-machines section in machine/index.html");
    assert!(machine.find("id=\"real-machines\"") < machine.find("id=\"loop\""), "Real machines must come before the loop in machine/index.html");
    assert!(machine.contains("id=\"research-ladder\""), "Missing research-ladder section in machine/index.html");
    assert!(machine.contains("class=\"rs-ladder\""), "Missing research ladder markup in machine/index.html");
    assert!(machine.contains("class=\"rs-impl\""), "Missing implementation list in machine/index.html");

    // The newcomer route must reach the canonical status, evidence,
    // reproduction and cross-project surfaces.
    let start = fs::read_to_string(dist.join("start/index.html")).expect("Failed to read start/index.html");
    for needle in [
        "/machine/#today",
        "/research/status/#implementation",
        "/evidence/",
        "/AGENTS.md",
        "/engineer/",
        "https://interplane.io/",
    ] {
        assert!(start.contains(needle), "/start/ is missing {needle}");
    }

    // Every box on every generated page links to its evidence on the forge
    // (components::boxlink). A page listed here with a floor below it must
    // carry at least that many boxes, so a component that stops rendering
    // its cards is caught as well as one that renders them without a link.
    let mut boxes_total = 0;
    for (page, floor) in GENERATED_PAGES {
        let path = dist.join(page);
        let html = fs::read_to_string(&path).unwrap_or_else(|_| panic!("Failed to read {}", path.display()));
        let n = components::boxlink::check_boxes(&html).unwrap_or_else(|e| panic!("/{page}: {e}"));
        assert!(n >= *floor, "/{page}: expected at least {floor} boxes, found {n}");
        boxes_total += n;
    }
    assert!(
        fs::read_to_string(dist.join("assets/turing-look.css")).expect("read turing-look.css").contains(".box-link::after"),
        "assets/turing-look.css must stretch .box-link over its box"
    );
    // About the engineer: every page written, filled and self-contained.
    components::engineer::verify(dist);
    // Drake writes alone: no we, us, our, ours or ourselves in rendered copy.
    components::voice::verify_singular_voice(dist);
    // Ledger rows keep their historical wording; withdrawn phrases carry the 2026-11-07 note on every /now/ surface.
    components::now::verify_withdrawn_notes(dist);
    // Published only with reviewed releases: no page claims an hourly or GitHub refresh.
    components::voice::verify_no_refresh_claims(dist);
    // Project, product and vendor names spelled one way: AienOS, Aien, GitHub, NVIDIA.
    components::names::verify_canonical_names(dist);
    // Every page shows the X contact button in its header and the contact line in its footer.
    components::contact::verify(dist);
    // Every page carries its Content-Security-Policy and needs no inline script.
    components::csp::verify(dist);

    println!("------------------------------------------------------------");
    println!("  Verified index.html ({} bytes) and classic/index.html ({} bytes)", root.len(), content.len());
    println!("  Every box links to the forge: {boxes_total} boxes across {} pages", GENERATED_PAGES.len());
    println!("  Integrity & Unslop Invariants: PASS");
}

/// Every page this builder generates, with the least number of boxes it
/// must carry. /now/ has no floor because the ledger may be absent.
const GENERATED_PAGES: &[(&str, usize)] = &[
    ("index.html", 0),
    ("classic/index.html", 30),
    ("discoveries/index.html", 0),
    ("aien/index.html", 0),
    ("alpha/index.html", 0),
    ("research/computing-machinery-and-understanding/profiles/index.html", 0),
    ("support/index.html", 0),
    ("still-building/index.html", 0),
    ("start/index.html", 0),
    ("privacy/index.html", 0),
    ("contact/index.html", 0),
    ("machine/index.html", 15),
    ("discovery/index.html", 0),
    ("experiments/index.html", 15),
    ("evidence/index.html", 7),
    ("philosophy/index.html", 4),
    ("owned/index.html", 7),
    ("research/status/index.html", 40),
    ("now/index.html", 0),
    ("dash/index.html", 0),
    ("hive/index.html", 0),
    ("aien/index.html", 0),
    ("alpha/index.html", 0),
    ("lab/index.html", 0),
    ("learn/index.html", 0),
    ("omega/index.html", 30),
    ("omega/reference/index.html", 0),
    ("cudaplusplus/index.html", 12),
    ("progress/index.html", 0),
    ("agents/index.html", 10),
    ("blog/index.html", 2),
    ("blog/aien-v3-research-plan/index.html", 0),
];

fn main() {
    let start = Instant::now();
    let first_arg = std::env::args().nth(1).unwrap_or_else(|| "build".to_string());
    if first_arg == "ledger-project" || first_arg == "ledger-check" {
        let path = std::env::args().nth(2).filter(|_| std::env::args().nth(3).is_none())
            .unwrap_or_else(|| { eprintln!("{first_arg}: expected one TSV path"); std::process::exit(2) });
        let input = fs::read_to_string(&path).unwrap_or_else(|_| {
            eprintln!("{first_arg}: unreadable ledger");
            std::process::exit(1);
        });
        let result = if first_arg == "ledger-project" {
            ledger_public::project(&input)
        } else {
            ledger_public::check_public(&input).map(|()| String::new())
        };
        let output = result.unwrap_or_else(|e| {
            eprintln!("{first_arg}: {e}");
            std::process::exit(1);
        });
        if first_arg == "ledger-project" {
            std::io::stdout().write_all(output.as_bytes()).expect("cannot write projected ledger");
        }
        return;
    }

    // `facts [facts.json]`: read the public GitHub record and write the facts file. Read-only,
    // needs `gh`. Run by the workflow before every build so the page never goes stale by hand.
    if first_arg == "facts" {
        let out = std::env::args().nth(2).unwrap_or_else(|| "facts.json".to_string());
        let gathered = facts::gather().unwrap_or_else(|e| {
            eprintln!("facts: {e}");
            std::process::exit(1);
        });
        gathered.save(Path::new(&out)).unwrap_or_else(|e| {
            eprintln!("facts: cannot write {out}: {e}");
            std::process::exit(1);
        });
        println!(
            "  [FACTS] {out}: {} components, {} decisions, receipt {} for {} ({:.2?})",
            gathered.components.len(),
            gathered.decisions.len(),
            gathered.receipt.state,
            &gathered.receipt.sha[..gathered.receipt.sha.len().min(12)],
            start.elapsed()
        );
        return;
    }

    // `agents [out.json]`: read every public repository of the organization and
    // the agent brief it carries (AGENTS.md or CLAUDE.md). Read-only, needs `gh`.
    if first_arg == "agents" {
        let out = std::env::args().nth(2).unwrap_or_else(|| components::agents::DATA_PATH.to_string());
        let gathered = components::agents::gather().unwrap_or_else(|e| {
            eprintln!("agents: {e}");
            std::process::exit(1);
        });
        gathered.save(Path::new(&out)).unwrap_or_else(|e| {
            eprintln!("agents: cannot write {out}: {e}");
            std::process::exit(1);
        });
        println!(
            "  [AGENTS] {out}: {} public repositories, {} with a brief ({:.2?})",
            gathered.repos.len(),
            gathered.repos.iter().filter(|r| r.brief.is_some()).count(),
            start.elapsed()
        );
        return;
    }

    // `progress [out.json] [--asof T] [--cache DIR] [--no-fetch]`: read the retained public
    // history of every public project repository and write the /progress/ dataset. Needs `gh`
    // and `git`. The existing file supplies the curated events and policy text; a snapshot that
    // does not reconcile is refused and the existing file is left as it was.
    if first_arg == "progress" {
        let args: Vec<String> = std::env::args().skip(2).collect();
        let mut out = None;
        let mut opts = collector::Options {
            output: "public/data/project-progress.json".into(),
            cache_dir: ".progress-cache".into(),
            asof: None,
            fetch: true,
        };
        let mut i = 0;
        while i < args.len() {
            let value = |i: usize| {
                args.get(i + 1).cloned().unwrap_or_else(|| {
                    eprintln!("progress: {} needs a value", args[i]);
                    std::process::exit(2);
                })
            };
            match args[i].as_str() {
                "--asof" => { opts.asof = Some(value(i)); i += 1; }
                "--cache" => { opts.cache_dir = value(i).into(); i += 1; }
                "--no-fetch" => opts.fetch = false,
                other if !other.starts_with("--") && out.is_none() => out = Some(other.to_string()),
                other => {
                    eprintln!("progress: unknown argument {other}");
                    std::process::exit(2);
                }
            }
            i += 1;
        }
        if let Some(out) = out {
            opts.output = out.into();
        }
        match collector::collect(&opts) {
            Ok(r) => println!(
                "  [PROGRESS] {}: {} public repositories: {} source lines, {} revisions, {} PRs, {} CI runs. Cutoff {} ({} GitHub API calls, {:.2?})",
                opts.output.display(), r.repos, r.loc, r.commits, r.prs, r.ci, r.asof, r.api_calls, start.elapsed()
            ),
            Err(e) => {
                eprintln!("Progress refresh failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let (mode, target_dir) = if first_arg == "build" || first_arg == "verify" {
        (first_arg, std::env::args().nth(2).unwrap_or_else(|| "dist-rust".to_string()))
    } else {
        ("verify".to_string(), first_arg)
    };
    let facts_file = std::env::args().nth(3).unwrap_or_else(|| "facts.json".to_string());

    let dist = Path::new(&target_dir);

    println!("============================================================");
    println!("  AienOS Native Static Site Builder & Integrity Verifier   ");
    println!("  Engine: Pure Rust & Maud | Target: {}", dist.display());
    println!("  Mode: {}", mode);
    println!("============================================================");

    if mode == "build" {
        build_pure_rust_site(dist, Path::new(&facts_file));
        verify_site(dist);
    } else {
        if !dist.exists() {
            eprintln!("Error: Target directory '{}' does not exist.", dist.display());
            std::process::exit(1);
        }
        verify_site(dist);
    }

    let elapsed = start.elapsed();
    println!("  Build and Verification Completed in: {:.2?}", elapsed);
    println!("============================================================");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unslop_punctuation_invariants() {
        let sample = "AienOS: The GPU-Native Neural Operating Environment.";
        assert!(!sample.contains('\u{2014}'), "Must not contain em dash");
        assert!(!sample.contains('\u{2013}'), "Must not contain en dash");
    }

    #[test]
    fn turing_sliders_have_accessible_names() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for rel in ["public/turing/index.html", "public/zh-CN/turing/index.html"] {
            let page = fs::read_to_string(root.join(rel)).unwrap_or_else(|_| panic!("cannot read {rel}"));
            for id in ["r-gain", "r-cost", "r-base"] {
                assert!(page.contains(&format!("for=\"{id}\"")), "{rel}: no label for {id}");
                let pos = page.find(&format!("id=\"{id}\"")).unwrap_or_else(|| panic!("{rel}: missing id {id}"));
                let tag_start = page[..pos].rfind("<input").unwrap_or_else(|| panic!("{rel}: {id} is not an input"));
                let tag_end = page[tag_start..].find('>').unwrap_or(0) + tag_start;
                let tag = &page[tag_start..=tag_end];
                assert!(tag.contains("aria-label="), "{rel}: input {id} has no accessible name");
            }
            assert!(!page.contains("<output"), "{rel}: <output> inside a label is invalid");
        }
    }

    /// `uses: owner/action@<40 hex> # vX.Y.Z`: a moving tag lets whoever controls
    /// the action change what runs in this repository's CI.
    fn unpinned_uses(text: &str) -> Vec<String> {
        text.lines()
            .filter_map(|l| l.trim_start().trim_start_matches("- ").strip_prefix("uses:"))
            .map(str::trim)
            .filter(|u| {
                let Some((spec, comment)) = u.split_once(" # v") else { return true };
                let Some((_, sha)) = spec.split_once('@') else { return true };
                sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) || comment.trim().is_empty()
            })
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn workflow_actions_are_pinned_to_commit_shas() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
        let mut seen = 0;
        for entry in fs::read_dir(&dir).expect("workflows directory") {
            let path = entry.unwrap().path();
            if !matches!(path.extension().and_then(|e| e.to_str()), Some("yml" | "yaml")) {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            seen += text.lines().filter(|l| l.trim_start().trim_start_matches("- ").starts_with("uses:")).count();
            let bad = unpinned_uses(&text);
            assert!(bad.is_empty(), "{}: unpinned actions {bad:?}", path.display());
        }
        assert!(seen > 0, "no uses: lines found; the scan is not reading the workflows");
        // Negative controls: a moving tag, a short sha and a missing version comment are refused.
        assert_eq!(unpinned_uses("      - uses: actions/checkout@v4").len(), 1);
        assert_eq!(unpinned_uses("        uses: actions/checkout@11d5960a # v4.4.0").len(), 1);
        assert_eq!(unpinned_uses("      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262").len(), 1);
        assert!(unpinned_uses("      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0").is_empty());
    }

    /// The document `main` writes for /aienet/, head included, before the shared SEO pass.
    #[test]
    fn aienet_built_page_has_no_script_or_api_while_form_is_paused() {
        if components::agora::AIENET_HELLO_FORM { return; }
        let page = render_aienet_document().into_string();
        assert!(page.contains("<!DOCTYPE html>"));
        assert!(page.contains("<head>"));
        assert!(page.contains("href=\"/assets/agora.css\""));
        assert!(page.contains("src=\"/js/turing-look.js\""));
        assert!(page.contains("id=\"aienet-paused\""));
        assert!(page.contains("class=\"hub-card\" inert>"));
        assert!(page.contains("type=\"submit\" disabled>"));
        assert!(page.contains("id=\"aienet-recheck\" type=\"button\" disabled>"));
        assert!(!page.contains("aienet.js"), "full /aienet/ page still loads aienet.js");
        assert!(!page.contains("/agora/api/"), "full /aienet/ page still names /agora/api/");
    }

    #[test]
    fn unreadable_directory_fails_the_comparison_scan() {
        let missing = std::env::temp_dir().join(format!("aienos-unreadable-{}", std::process::id()));
        let _ = fs::remove_dir_all(&missing);
        let err = collect_comparison_pages(&missing, &missing, &mut Vec::new())
            .expect_err("a missing directory is unreadable");
        assert!(err.contains("unreadable directory"), "{err}");
    }

    #[test]
    fn llms_txt_and_llms_full_are_scanned() {
        let dir = std::env::temp_dir().join(format!("aienos-llms-scan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("llms.txt"), "Omega beats vLLM.\n").unwrap();
        fs::write(dir.join("llms-full.txt"), "Omega matches vLLM.\n").unwrap();
        fs::write(dir.join("notes.txt"), "Omega beats vLLM.\n").unwrap();
        fs::write(dir.join("ok.html"), "<p>A quiet page.</p>\n").unwrap();
        let mut bad = Vec::new();
        collect_comparison_pages(&dir, &dir, &mut bad).expect("readable scan");
        let joined = bad.iter().map(|(p, e)| format!("{} {e}", p.display())).collect::<Vec<_>>().join("\n");
        assert!(joined.contains("llms.txt") && joined.contains("beats vLLM"), "{joined}");
        assert!(joined.contains("llms-full.txt") && joined.contains("matches vLLM"), "{joined}");
        assert!(!joined.contains("notes.txt"), "{joined}");
        assert!(!joined.contains("ok.html"), "{joined}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_layout_rendering() {
        let markup = render_base_layout(html! { p { "Test" } });
        let s = markup.into_string();
        assert!(s.contains("<!DOCTYPE html>"));
        assert!(s.contains("<div id=\"root\""));
        assert!(s.contains("AienOS"));
    }
}
