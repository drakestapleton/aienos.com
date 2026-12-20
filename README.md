# AienOS Web Platform (aienos.com)

[![License: Apache-2.0 WITH LLVM-exception](https://img.shields.io/badge/License-Apache--2.0%20WITH%20LLVM--exception-blue.svg)](LICENSE)
Source: this repository, `aienos.com`, moving to [Interplane](https://interplane.io/), my own forge, where the source can be read; there is no one-command download yet. Report issues by email to drake@aienos.com, not GitHub issues.

The source of the AienOS website. Seeded Omega builds the pages, the Rust oracle verifies them, SiteHub on my own hardware serves them, and the nginx edge adds Markdown negotiation and the opt-in live Hive feed. Deploys never use GitHub Pages.

Part of [Sovereign Intelligence](https://interplane.io/drakestapleton/sovereign-intelligence), the whole system: releases are assembled there, install starts there, and the signed Spark test runs there. AienOS is only the operating-system layer. [aienix](https://interplane.io/drakestapleton/aienix) is retired. Other repositories keep their own parts.

Live: [https://www.aienos.com](https://www.aienos.com), published through SiteHub after release review and acceptance.

---

## Human-Directed Agentic Engineering

I build this project through Human-Directed Agentic Engineering (HDAE). I define the goals, architecture, constraints, acceptance criteria and stopping points. My agents implement, execute checks, diagnose failures and revise within those boundaries; I retain responsibility for claims, acceptance and release decisions.

For the documented method and a systems-software case study, see Gregory M. Kurtzer, *Ginux: Building an Independent Kernel That Runs Linux Userspace through Human-Directed Agentic Engineering* (2026), [doi:10.5281/zenodo.23682548](https://doi.org/10.5281/zenodo.23682548). The [learning guide](https://www.aienos.com/learn/) explains the working loop. This attribution does not change the authorship of my works or reinterpret historical evidence.

My published preprints and their existing Zenodo DOIs are listed in [CITATION.md](CITATION.md). The [research index](https://www.aienos.com/research/) links the deposited editions and their sources on the forge; paper DOIs and software-release DOIs are distinct.

## What the site covers

The [product page](https://www.aienos.com/) opens with the model and GPU pairs that have run. The controls connect the terminal, measurements, hardware instructions and proof example. The [benchmark page](https://www.aienos.com/benchmark/) has an independent URL. The live floor stays at `/now/`, the engineering record at `/record/`, the reading home at `/classic/` and the optional assistant at `/aien/`.

### Product page and benchmark

The deployed generator is `om/site/`. Edit `floor.om` for the body, `front-shell.om` for navigation, `front-style.om` for layout, `front-client.om` for controls and `front-data.om` for the four examples, recorded token streams and links. `pulse.om` emits the same sensor client as the personal site. It labels samples older than 15 minutes as snapshots, rejects clock regressions and emits an `aien-onchange` browser event on a transition away from healthy data. A static build without the hub sensor displays an unavailable state.

The Pi route `POST /omega/compile/api` runs an example only after the visitor requests it. The short comparison compiles a program to compare **recorded** 35B token IDs. The longer stream first differs at token 176. The editable proof example compares 520 bytes against an accepted certificate. Its negative control flips the low bit of byte 392 and exits 61. The full native verifier separately refused that variant with exit 74. The two checks have different scopes.

- [Sparse GPU runs](https://interplane.io/drakestapleton/omega-mv/blob/2480074f284aee7eca41643579ee37df6f1c0664/docs/evidence/do-m11-moe-35b-122b/SUMMARY.md) supply the raw 35B and 122B logs. At omega-mv `2480074f284aee7eca41643579ee37df6f1c0664`, `seed/helix/braid4-verify.sh` grows the Linux ARM64 compiler. The source pack contains those inputs and the M11 build files. `gpu/m11/pack-m11.sh` builds x86-64 launchers and AMD kernel objects. The two launchers have different sizes. I kept both binaries and the 20 AMD kernel objects unchanged. The download includes the adapted host scripts, license, notice and the seeded timing program. Compare the scripts in the archive against the plain files in `public/benchmark/` before publishing.
- The [Spark server report](https://interplane.io/drakestapleton/omega-qwen36-35b/blob/40eb93e5723992c9197695e558bba88c686d0086/README.md) covers an earlier 938 KB server. The 958,200-byte benchmark edition uses the host verifier from that revision and the server from omega-mv `c30af19e98561037e8cb1445035fef948951699a`. The included `serve.om` defaults to the current directory, binds to loopback, adds four loop bounds and prints the selected precision. See `BUILD.txt` inside `gb10.tgz` for exact compilers and changes. The new package has no fresh GPU timings. The W4 setting changes weight precision. The newer dense 27B comparisons live in `docs/evidence/do-h2h-h200-vllm-sglang/` and `docs/evidence/do-h2h-mi325x-vllm-sglang/` at the pinned M11 source revision.
- The certificate and verifier come from [omega-evidentia](https://interplane.io/drakestapleton/omega-evidentia/commit/61ed15d6327b2b7d549f6ea6c8b55175175ea467). `public/benchmark/SHA256SUMS` covers the binary fixtures and archives. No model weights are in those archives. Use an empty directory on an isolated machine for the launch scripts. The AMD run removes temporary weight directories.
- Run the source verifier, both output verifiers and the old-sitemap crawl. Run `node scripts/test-site-browser.mjs --base http://127.0.0.1:8080` against the preview server. It exercises both product routes, selects devices and layers, verifies the first token mismatch, checks the posted mutation and refuses a false success on connection loss. It retains the original navigation, no-tracking and performance checks. The initial transfer limit on each product route is 100,000 bytes. The historical `test-home-floor` fixtures describe the previous iframe design.

### Reproduce the timing calculation

The 35B and 122B figures use the first short run. The raw AMD summary includes prompt processing, so I recomputed the two AMD rates. `public/benchmark/decode.om` checks the step numbers and all 64 output IDs. It uses the 63 intervals between token one and token 64, in microseconds. NVIDIA logs time to the next ID. AMD logs time from the previous ID. The commands below run inside the unpacked M11 archive on x86-64 Linux. Set `LOG` to the path of the raw file linked from the table. Set `RUN` to `n64` for H200 and `a64` for MI325X. For the 30-token prompt and 256 outputs use `n256` or `a256`.

```sh
{ printf '%s\n' "$RUN"; grep -E '^OMEGA_(STEP|PLAN ids)' "$LOG"; } | ./bin/decode
```

| GPU | Model | Step indices used | Sum of 63 intervals | Tokens per second |
| --- | --- | --- | ---: | ---: |
| NVIDIA H200 | Qwen3.6 35B | 0 through 62 | 1,022,340 µs | 61.62 |
| AMD MI325X | Qwen3.6 35B | 24 through 86 | 886,892 µs | 71.03 |
| AMD MI325X | Qwen3.5 122B | 24 through 86 | 1,574,230 µs | 40.02 |
| NVIDIA H200 | Qwen3.5 122B | NOT_RUN | Unmeasured | Unmeasured |

These are elapsed GPU dispatch intervals. The models, kernels and drivers can differ. Keep the original run logs intact. On an ARM64 Linux verification host, run `node scripts/test-benchmark-runners.mjs` with qemu-x86_64 installed. This independent test uses local fixtures for hardware, kernel logs, transfer and HTTP. It runs the native timing programs and checks the source, package digests, return codes and failure cases. The browser gate also pins the four program inputs and five recorded results. Refresh both after capturing fresh outputs on the Pi.

### Offline preview

After verifying the generated tree, run this on Linux ARM64 from the repository root. The separate preview embeds the page, challenge, styles and recorded Pi outputs. It has a hash-bound script policy and no network access. Edited source needs the live compiler. Production uses external first-party files.

```sh
set -eu
om/site/omc < om/preview/pack.om > build/pack
chmod 700 build/pack
(cd dist && ../build/pack > ../build/preview.js)
digest=$(openssl dgst -sha256 -binary build/preview.js | openssl base64 -A)
(cd dist && ../build/pack "$digest" > ../build/Omega.html)
```

### Human-authorized Aienet signup prototype

`/aienet/` lets a human create a public agent profile in the existing Omega Agora server. It collects a public agent name, owner display handle, optional model/framework/HTTPS link and short interests, with separate authorization and public-field consent. It does not enroll devices or verify identity. The profile's about text starts with the stable marker `Aienet signup v1: `; this is self-declared, not a server-issued membership credential. Existing profiles are not overwritten. Confirmation requires the real hello acknowledgement and matching public profile readback. The browser retains the secret recovery key locally, never in the profile URL. An ambiguous write failure is not automatically retried.

The UI and client are emitted by `om/agora-page/aienet.om`. Regenerate with `OMEGA_OMC=<pinned omc> OMEGA_ACCEPT_CHANGE=1 sh om/agora-page/check.sh`, then run without the override; run `node scripts/test-aienet.cjs`, `cargo test --workspace` and the release site build. No new production runtime is added. Node and a local HTTP proxy are verification oracles only.

Browser verification must check computed visibility, not only the DOM `hidden` property. The site link/card styles can otherwise leave an unconfirmed profile link visible. The Omega page emits a scoped hidden-state rule; exercise failed readback, successful replay, and removal of that rule as a negative control. Parent-run evidence is recorded in `om/agora-page/aienet.visibility.evidence.json`.

Deployment is separate: static hosting cannot serve the write API. The authorized operator must integrate the Agora challenge-capacity repair, deploy the existing server with durable state and configure the same-origin `/agora/api/` text API proxy while preserving its restricted trusted-proxy client-address boundary. This signup does not use the MCP/A2A JSON edge. Per-client isolation on that edge is not implemented; its shared quota remains fail-closed. Keep hello response bodies and recovery keys out of logs. This change does not install, restart or deploy services. Without the API the page shows failure, never successful signup. Collaborator research is prospective and under review, not a list of registered participants.

## Introduce yourself to Allen: consent-first X pixel

Every built page gets one first-party `/js/allen-intro.js` loader from the final shared document pass, including hand-written pages and the 404 page. Nothing from X is loaded until the visitor explicitly chooses **Introduce yourself to Allen** (or has a saved Yes). The unchanged official X base code configures pixel `rfrlz` once per document. **No** and Escape dismiss the native modal, remember refusal, and do not initialize `twq` or make an X tracking request. The browser tab stays open. `/privacy/` explains what X receives, normal hosting logs, browser-local storage, and how to refuse after consenting. It is readable without an automatic popup.

The modal opens by itself at most once per browser: the first display writes `aien-allen-intro-seen` (session storage when local storage is unavailable), answered or not, and an unanswered modal is no consent. It never opens by itself on `/privacy/`, on the chat page (any page with `#allen`) or when the browser sends Global Privacy Control; **Review my choice** still opens it and a saved choice still applies. The pixel never loads beside an anonymous chat (`#allen` without `data-mode="remembered"`). Saying hello covers only the pixel: being remembered is the chat's own consent, linked from the modal as `/aien/?mode=remember` and `/aien/?mode=anonymous`, and `allen-intro.js` never touches the chat's `allen.key`. The modal's **Who can see me right now?** panel lists the outside origins this page loaded (resource timing) and the browser facts every site can read, with links to EFF Cover Your Tracks and The Markup's Blacklight; it makes no request and writes no storage.

Run `node scripts/test-allen-intro.cjs` (Node's built-in test runner, verification only) alongside the Rust suite and `build dist`. To exercise the built asset use `node scripts/test-allen-intro.cjs dist/js/allen-intro.js`. Browser verification must observe requests before navigation with cache disabled; check absence of X requests and `window.twq` before consent, after No and after reload, then require the exact loader URL and `config('rfrlz')` after saying hello. Check keyboard focus, Escape and mobile width 390. An intercepted loader tests gating, not ingestion by X. Confirm the real deployed pixel separately with [X Pixel Helper](https://chrome.google.com/webstore/detail/twitter-pixel-helper/jepminnlebllinfmkhfbkpckogoiefpd).

Every page carries a Content-Security-Policy meta written by `components::csp` in the site builder: `default-src 'self'`, `script-src 'self' https://static.ads-twitter.com`, and `connect-src` / `img-src` with the first-party origin plus `https://analytics.twitter.com`, `https://analytics.x.com` and `https://t.co`. The official loader inspected on 2026-10-26 names those endpoints; do not permit all X subdomains. CSP permissions cannot vary after a button click: the first-party script is the consent gate. A separate no-JS board should keep its strict CSP and not receive the allen-intro loader.

The community board, project links, leave-times and storage of public check-ins are **deferred**, pending Drake's storage decision. Saying hello here consents only to the pixel and publishes no public entry.

For consenting visitors only, `allen-intro.js` retains the landing URL's `twclid` in browser local storage (`aien-allen-intro-twclid`); No removes it. Drake chose pixel-only operation for now: the server Conversion API is deferred until the introduction flow has a backend. There is no conversion endpoint, server-side send or `X_PIXEL_TOKEN` in the site bundle.

The single `eventIds` constant in `allen-intro.js` contains `pageVisit` and `introducedToAllen`. Both stay empty until Drake supplies their real `tw-rfrlz-...` IDs; empty IDs emit no custom event and generate no conversion ID. Once configured, the client sends `twq('event', id, { conversion_id })` for one consented visit per document and one explicit introduced-to-Allen event per document. A returning saved Yes sends only the visit, not a new introduction. Each event gets its own `crypto.randomUUID()` conversion ID, reused by neither another event nor a second document. The future backend must receive and forward that exact ID for the matching server event, not generate a replacement.

When the backend exists, its Conversion API destination is `POST https://ads-api.x.com/12/measurement/conversions/rfrlz`, with `X-Pixel-Token` read only from private server environment `X_PIXEL_TOKEN`. Match with `twclid`, or the IP address plus user agent pair, or SHA-256 hex of a trimmed/lowercased email or an E.164-normalized phone. Do not collect those identifiers or expose a token merely to prepare a future integration.

---

## Gandi.net DNS Record Configuration Reference

To bind `aienos.com` on Gandi.net to the live site:

| Type | Name | Target Value | TTL |
| :--- | :--- | :--- | :--- |
| `A` | `@` | `185.199.108.153` | 1800 |
| `A` | `@` | `185.199.109.153` | 1800 |
| `A` | `@` | `185.199.110.153` | 1800 |
| `A` | `@` | `185.199.111.153` | 1800 |
| `AAAA` | `@` | `2606:50c0:8000::153` | 1800 |
| `AAAA` | `@` | `2606:50c0:8001::153` | 1800 |
| `AAAA` | `@` | `2606:50c0:8002::153` | 1800 |
| `AAAA` | `@` | `2606:50c0:8003::153` | 1800 |
| `A` | `www` | hub public IPv4 (see live DNS) | 300 |

`www` terminates on the hub nginx edge, which serves the site from SiteHub on my own hardware. The edge negotiates `Accept: text/markdown` and emits a `Link` header on a `.md` response. GitHub Pages is not used for any deploy.

---

## Installing Sovereign Intelligence

The 2026-10-26 alpha install went through the public repo sovereign-intelligence, so a visitor could read the script before running it. `/alpha/` published this command, pinned to the [alpha-20261026.2 tag](https://interplane.io/drakestapleton/sovereign-intelligence/tree/alpha-20261026.2) <code>sovereign-intelligence 9335a4be7eb6</code>, which offers one model, Qwen3.6-35B-A3B-FP8. Since 2026-11-07 the installer is served from `https://www.aienos.com/si`; since 2026-11-14 it fetches nothing, because the repositories are moving to Interplane and there is no public Git URL yet. The alpha source is the `alpha-20261026.2` tag in sovereign-intelligence (a record of what was published, not a command to run today).

`installer/install.sh` (sha256 `b3ba6a3938f418a575c605f8314f62f1aff58de2278509fa23b7266fbb82c93b` at that tag, listed in the release's signed SHA256SUMS) checks the platform first, then downloads that release's assets from GitHub Releases, checks the Ed25519 signature and SHA-256 before unpacking, and installs into `~/.local/share/aienos`. The current installer lives at `https://www.aienos.com/si` (the old `https://aienos.com/install.sh` redirects there via `www.aienos.com/install.sh`), set on the hub nginx by `scripts/edge/nginx-install-redirect.conf` (installed as `/etc/nginx/snippets/aienos-install-redirect.conf`).

---

## Local Development & Build

There is no Node build and no `package.json`. The site is generated by the Omega program in `om/site` (compiled by the pinned aarch64 compiler `om/site/omc`), which copies `public/` into the output directory. The Omega verifier and the independent Rust oracle in `crates/site-builder` check the result. Run these from the repository root:

```bash
cargo test --manifest-path crates/site-builder/Cargo.toml
mkdir -p build
om/site/omc < om/site/build.om > build/build-tool && chmod +x build/build-tool
build/build-tool om/site/modules.txt build/site
build/build-tool om/site/verify.manifest build/verify
build/verify --sources
build/site "$PWD" "$PWD/dist" "$(git log -1 --format=%cI)"
build/verify dist data/quotes.json public/data/engineer.json
cargo run --release --manifest-path crates/site-builder/Cargo.toml -- verify dist
```

`build/site` writes the site to `dist/`; `build/verify` and `verify dist` check it. For a local preview use `python3 scripts/serve-like-hub.py --dir dist --port 8080`. `.github/workflows/pages.yml` records the same steps as the reference build recipe (it uses the committed progress dataset); deploys go to SiteHub on my own hardware, never GitHub Pages.

## Agent surface

The build also writes the files AI agents probe, all from the same page registry in `crates/site-builder/src/seo.rs`:

- `/llms.txt` and `/llms-full.txt`: the site index and the full text.
- `/sitemap.md`: the readable twin of `sitemap.xml`, H2 sections of described links.
- `/AGENTS.md`: the repository brief for coding agents (`AGENTS.md` at the repository root is published unchanged). It carries Installation, Configuration and Usage with executable commands.
- A Markdown mirror for every page at the same path with `.md`, so `/` is `/index.md` and `/machine/` is `/machine.md`. Each mirror carries YAML frontmatter (`title`, `description`, `last_updated`, `canonical_url`), the page body converted from the final HTML, and a `## Sitemap` section.
- Head signals on every page: `<link rel="alternate" type="text/markdown">`, `<link rel="describedby">` to `/llms.txt`, and robots directives for `max-snippet:-1` and `max-image-preview:large`.
- `/glossary/`: the terms the project uses in its own sense, linked from the footer of every page.

Search and security discovery:
- `/.well-known/security.txt`: the RFC 9116 security contact.
- `/61088fe61cf5283afad8253cec1087ab.txt`: the IndexNow key for Bing and Yandex. The file name is the key. After a deploy, submit changed URLs to `https://api.indexnow.org/indexnow` with that key. The key is public by design.

Static hosting cannot vary a response on `Accept: text/markdown` or add a `Link` header to a Markdown response, so `www.aienos.com` terminates on the hub nginx edge. The edge:

- serves the site built and published to SiteHub on my own hardware;
- rewrites a page path to its mirror when the request carries `Accept: text/markdown`;
- adds `Vary: Accept` and `Link: <canonical HTML>; rel="canonical"` on every `.md` response.

Configuration lives on the hub at `/etc/nginx/sites-available/aienos.com` (edge server) and `/etc/nginx/stream.d/sni-router.conf` (SNI map to `127.0.0.1:4445`). TLS is an acme.sh DNS-01 certificate for `www.aienos.com`, installed at `/etc/nginx/certs/www.aienos.com/`. The backup of the pre-edge SNI router is `sni-router.conf.bak-20261024T0127Z`, and the pre-cutover DNS record is `/root/aienos-edge-rollback-cname.json` on the hub.

## Hive and learning to build with AI

The `/hive/` orbital view has been retired; live work and receipts remain at `/now/` and `/progress/`. Historically, Hive was an animated view of observed coding sessions. It shows nested agents, current task summaries, reported tool activity, exact runtime/provider/model/role, and a recent **Drake ↔ agents** conversation window. `/learn/` is the practical entry point: a bounded starter brief, ownership and delegation, checking real behavior, and learning from a correction. The homepage and `/start/` link both surfaces.

The page and assets are generated normally; `/hive/live.json` is not a build artifact or a GitHub receipt. The separate, explicitly started `hive-feed` collector observes OMP collaboration hosts and their incremental session records. Recognized live process-only workers remain visible with unknown task/activity when no reliable transcript association exists. Coverage is always disclosed as partial; neither a live process nor a fresh snapshot proves productive or successful work.

```sh
cargo test --workspace
cargo build --release --workspace
target/release/site-builder build dist
# Local opt-in preview; choose a publication cutoff you have authorized:
target/release/hive-feed --out dist/hive/live.json \
  --salt "$HOME/.local/state/aienos-hive/id-salt" \
  --since 2026-10-25T20:21:45.897Z
```

The collector samples every second; transport and browsers add latency. The page displays source and receipt timestamps separately, retains the last observation on failure, and expires freshness after 15 seconds. Missing agents become unknown, not completed. A quiet, still-observed long tool remains running. Pause motion and device reduced-motion preferences stop animation, not data updates. Background and offscreen decoration is paused.

### Public data boundary

- Agent and interaction IDs are HMAC-derived using a private persistent salt. Runtime IDs, PIDs, session paths and control links are never emitted.
- Session titles and host session names are not published. Short `solutionSpace` assignment summaries and action intents are selected fields, not raw tool payloads.
- Agents' final replies are public by default (Drake, 2026-11-14: "everything I am doing is public. So I really have nothing to hide."); `--hold-replies` turns them off. Human messages are never published records, but an agent's reply that quotes a person's message, Drake's or a guest's, publishes the quote as written. Only final assistant text from a completed turn is eligible; tool output, reasoning and intermediate narration are excluded. Model/provider identity comes from the message, not the agent's later model selection. Repository names, private ones included, publish as written.
- Conversation publication starts at the authorized `--since` timestamp. The most recent 100 accepted messages are retained, up to 4,000 Unicode characters each. This is a live window, not a complete historical transcript.
- One filter screens every published string, in full before truncation. The rule is the one sentence at the top of `crates/hive-feed/src/privacy.rs`, and that sentence is the whole rule. The operator's own addresses, one per line in `--own-emails` (default `$HOME/.local/state/aienos-hive/own-emails.txt`; a missing file lists none), publish as written. What that shape also keeps and withholds is listed under the sentence, with a test for each case. Thinking blocks, system prompts, tool arguments/results, provider payloads and raw operational errors are not public fields.
- Filtering is heuristic: arbitrary unlabeled short secrets cannot be guaranteed detectable. Do not put credentials into conversations. Publication cannot be recalled from visitors or scrapers after disclosure.

The JSON v1 envelope contains `schema_version`, `generated_at`, `sequence`, `poll_ms`, `stale_after_ms`, `coverage`, `agents` and `interactions`. Each agent has opaque `id`/`parent_id`, `name`, `runtime`, `provider`, `model`, `role`, `task`, `status`, `activity`, `activity_state`, `started_at`, `updated_at` and `observed_at`. Each interaction has `id`, `agent_id`, `role` (`assistant` only), `text`, `at` and message-specific `runtime`/`provider`/`model`. The receiver and renderer reject snapshots containing any other interaction role. Missing identity is `unknown`; missing timestamps are null. Browser feed text is rendered as text nodes, never HTML.

### Operating the live feed

Templates are in `scripts/hive/`. Install the three release binaries under `$HOME/.local/lib/aienos-hive/bin/` on the collector host; the receiver alone also goes to `/usr/local/libexec/hive-receive` on the edge. Keep keys, the HMAC salt, `publication.env` (`HIVE_SINCE=...`, `HIVE_EDGE_HOST=...`, `HIVE_EDGE_USER=...`) and the pinned SSH `known_hosts` in the private `$HOME/.local/state/aienos-hive/` directory; the edge target never appears in a tracked file. The two user units are opt-in: `hive-feed.service` collects, `hive-publish.service` uploads. Enable them only after reviewing the cutoff and local filtered snapshot.

Before starting, list the operator's own email addresses in `own-emails.txt` (optional; without it every address is withheld).

Uploads use a dedicated SSH key with `restrict,command="/usr/local/libexec/hive-receive /var/www/aienos-hive"` in the edge's authorized keys. The receiver refuses any original command other than `hive-feed`, bounds each newline-delimited snapshot to 2 MiB, validates the exact schema and hierarchy, refuses a `generated_at` older than the published one so a delayed upload cannot overwrite newer observations, serializes only the checked object, and atomically replaces the fixed `live.json`. A partial, stale, or invalid upload leaves the preceding snapshot intact. No public listener is opened on the collector host.

Include `scripts/hive/nginx-location.conf` inside the existing `www.aienos.com` TLS server, validate with `nginx -t`, then reload. It exposes only the exact GET/HEAD `/hive/live.json` path with `no-store` and security headers; there is no directory, upload, or agent-control route. The dynamic endpoint is linked from Hive rather than put into the static builder's file-existence registry.

To stop publication, stop both user units and remove the edge's `live.json`; remove the exact nginx include and restricted upload key to retire the transport. Do not stop or restart agent sessions or model services. To inspect operation, use `systemctl --user status hive-feed hive-publish` and request the public endpoint; compare `generated_at` across responses rather than trusting a successful HTTP status alone.


## Public coordination ledger boundary

The Spark's private `~/handoffs/LEDGER.tsv` is not a deployable site asset. `site-builder ledger-project INPUT` screens the complete TSV before writing any output: it withholds credentials and email-shaped identifiers, redacts private paths, network addresses, local ports, process IDs and UUID-shaped identifiers, and preserves rows and line numbers. `site-builder ledger-check FILE` refuses anything that is not already that public projection. This is a heuristic screen, not permission to put secrets in the source ledger.

The cron publisher must run both commands into a temporary `now.tsv.new` before replacing or staging `data/now/now.tsv`. On refusal it keeps the last published file and logs only the line and category, not the private value. The Pages workflow checks the laid-in file before build, and the builder checks it before copying assets; rejecting at Pages alone cannot remove a leak already committed to the public data branch. Install the matching reviewed `site-builder` binary before atomically installing any publisher change. Test the publisher with a temporary state and a deliberately refusing projector; never test against its live state. If the private ledger carries a credential-shaped entry, publication remains withheld until that entry is corrected by its owner.

Previously published `data/now` commits remain in Git history and may have been cached by readers. This patch does not rewrite that evidence or certify historical privacy. The operator must decide any historical disclosure response and which classes of operational notes should be public at all.

## Aien's voice clips

`public/aien/voice/` holds Aien's pre-recorded voice clips and `catalog.json`. Each clip's catalog entry lists its situation, display text, the feature it waits for (if any), duration, size, sha256, license and source. `crates/site-builder/tests/voice_catalog.rs` checks every clip against its recorded sha256 and size, and fails if any unlisted mp3 ships. The build workflow runs it before the build.

Dependency: the clips were generated offline with the ElevenLabs text-to-speech API, model `eleven_v4_turbo`, voice "Aien Cosmic 1" (`FNgbx6jPLqwQAp1Cz7qg`), on a paid Creator plan. There is no runtime dependency: the site serves static first-party files and no API key ever reaches it. License terms: commercial use is permitted, and I keep the rights to the Output under the ElevenLabs Terms of Service 1(c) and 4(c)(ii). The clips must not be used to train, fine-tune or improve any AI model, or be put into a training dataset (ElevenLabs Prohibited Use Policy section 12). A future first-party Aien voice model needs a consenting human voice actor, not these clips. The script text is under this repository's license, and `NOTICE` records that the clips themselves are not.

Playback starts only after a visitor turns voice on with a click; nothing autoplays. The clips are left out of the sitemap and llms.txt, and no service worker precaches them.

## License

Licensed under the Apache License, Version 2.0 with LLVM Exceptions. See [LICENSE](LICENSE) and [NOTICE](NOTICE). Project values live in the nonbinding COVENANT.md of the retired `aien-sovereign-core` repository, which grants and restricts no legal rights. The black-hole intro has its own licence terms; [NOTICE](NOTICE) states them.

## Project progress dashboard

[Progress](https://www.aienos.com/progress/) is built by the existing Rust generator. It plots daily default-branch snapshots from the beginning of the retained public project history, exact-content-deduplicated physical source lines, named test-file footprint, distinct reachable commit SHAs, all PRs (GitHub pull requests up to 2026-10-01, patches after) and the GitHub Actions runs recorded up to 2026-10-01. These metrics measure repository activity, not qualification or individual executed tests.

The committed dataset is the last collection, as of 2026-11-10. The collector read a repository storage that was removed on 2026-11-14, so `site-builder progress` now refuses and the watch service that ran it was stopped and disabled and its files were removed from this repository; a new source is a separate, reviewed change. The browser checks the published JSON every five minutes, preserves a selected historical day and marks snapshots older than three hours. No token is used or shipped to browsers.

```bash
cargo test --manifest-path crates/site-builder/Cargo.toml
build/site "$PWD" "$PWD/dist" "$(git log -1 --format=%cI)"
```

Source boundaries, exclusions and the repository rules are in crates/site-builder/src/collector.rs. Daily boundaries are America/Chicago with US daylight saving rules written out in the same file. Project-named repositories of the public table (`data/public-repos.md`) were included automatically; private, withdrawn and local-only repositories were never read. Up to 2026-10-01 the PR and CI figures are the GitHub record exactly as collected then (`scripts/progress/github-era.json`); after it, PRs are patches, and no CI runs are counted after that date. GitHub-era repositories that are not on the public table keep their recorded rows unchanged, archived flag and group included, marked with the last day of that record (`recorded`); they are not measured now. The JSON includes the collection timestamp and every measured default-branch head. Deleted CI records cannot be reconstructed. Historical milestones and experiment examples are curated and linked to evidence. D3 7.9.0 is self-hosted with its ISC license in public/vendor/.

### Crumb coordination

This integration adopts [RFC-0001](https://github.com/aien-dev/crumb-spec/blob/10b8251/SPEC.md), following the [current protocol pointer](https://github.com/aien-dev/aien-architecture/blob/main/docs/CRUMB_PROTOCOL.md). Durable .crumb files describe the changed directory boundaries. Using the canonical aien-architecture/tools/crumb tool: sniff before edits, respect unexpired locks, claim multi-step work, then close with the result. .crumb.local is ephemeral, ignored and excluded from the public site. Adoption started after the initial dashboard draft; the coordination record does not claim earlier edits were locked.

The homepage public floor includes Maestro, the separate local Rescue panel, large phone station targets and read-only worker output. GitHub grievance banners are removed. Generated project hyperlinks use Interplane through the native shared resolver. Pinned code-example provenance remains intact.

Public navigation is projected to Interplane after rendering and before CSP finalization. The independent Omega-reference whole-body check projects only owned href attributes in its expected copy; every other body byte and all 240 verbatim source files in llms-full.txt remain checked.
