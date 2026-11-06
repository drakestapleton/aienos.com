use maud::{html, Markup};

pub const HEAD: &str = "<link rel=\"stylesheet\" href=\"/assets/allen-intro.css\"><script defer src=\"/js/allen-intro.js\"></script>";

fn dialog() -> Markup {
    html! {
        dialog id="aien-allen-intro" role="dialog" aria-modal="true" aria-labelledby="allen-intro-title" aria-describedby="allen-intro-intro allen-intro-consent" {
            h2 id="allen-intro-title" { "Say hello to Aien?" }
            p id="allen-intro-intro" {
                "Hey, you just clicked an ad. I just want you to know that if you didn't intend to click an ad, that's cool. Just click No and this popup will close. Nothing will be tracked by my X pixel. Your browser may not let me close a page I didn't open."
            }
            p id="allen-intro-consent" {
                "But if you did want to see it, do you mind if I track you and know you were here? Aien is my AI. Introduce yourself to Aien by saying hello below. Saying hello means you consent to the X conversion pixel, so X receives information about your visit and helps me reach the right people. This doesn't open a chat or publish your identity."
            }
            div class="allen-intro-actions" {
                button id="allen-intro-no" type="button" autofocus { "No" }
                button id="allen-intro-yes" type="button" { "Introduce yourself to Aien" }
            }
            p id="allen-intro-memory" {
                "Saying hello covers only the X pixel. Whether Aien remembers you is a separate choice that only the chat asks, and saying hello never makes it for you: "
                a href="/aien/?mode=remember" { "Tell Aien my name" } " or " a href="/aien/?mode=anonymous" { "chat with Aien anonymously" } "."
            }
            details id="allen-intro-who" class="allen-intro-who" {
                summary { "Who can see me right now?" }
                p { "This panel reads only this page and your browser. It sends nothing and stores nothing." }
                h3 { "Outside sites this page has loaded: " span id="allen-intro-tracker-count" { "checking" } }
                ul id="allen-intro-trackers" {}
                p id="allen-intro-trackers-none" hidden { "None. Only this site's own files have loaded on this page." }
                h3 { "What your browser tells every website" }
                dl id="allen-intro-facts" {}
                p { "Any site you visit can read these. I don't keep them. Your IP address and browser name also reach this site's hosting providers with every request, as on any site." }
                h3 { "What this page can't see" }
                p { "Trackers on other sites, in other tabs or inside embedded frames, tracking by your internet provider or network, and your browser extensions. These tools check more:" }
                ul {
                    li { a href="https://coveryourtracks.eff.org/" rel="noopener noreferrer" { "EFF Cover Your Tracks" } }
                    li { a href="https://themarkup.org/blacklight" rel="noopener noreferrer" { "The Markup's Blacklight" } }
                }
            }
            p { a href="/privacy/" { "Privacy, what X receives, and your choice" } }
        }
    }
}

/// Final shared document pass covers generated, hand-written and translated pages.
/// Idempotence prevents duplicate loaders if an already-enriched page is copied.
pub fn enrich(mut page: String) -> String {
    if !page.contains("src=\"/js/allen-intro.js\"") {
        let end = page.find("</head>").expect("allen-intro page has a head");
        page.insert_str(end, HEAD);
    }
    if !page.contains("href=\"/privacy/\"") {
        let link = "<p class=\"allen-intro-footer\"><a href=\"/privacy/\">Privacy &amp; saying hello to Aien</a></p>";
        let end = page.rfind("</footer>").or_else(|| page.rfind("</body>")).expect("allen-intro page has a body");
        page.insert_str(end, link);
    }
    if !page.contains("id=\"aien-allen-intro\"") {
        let end = page.rfind("</body>").expect("allen-intro page has a body");
        page.insert_str(end, &dialog().into_string());
    }
    page
}

pub fn render_privacy() -> Markup {
    html! {
        article id="allen-intro-privacy" class="allen-intro-privacy" {
            h1 { "Privacy & saying hello to Aien" }
            p { "I do not sell your information. I'm open source and free with information about my work, not with your personal data. You can read this site without introducing yourself." }
            h2 { "Saying hello means consent to X tracking" }
            p { "Aien is Drake's AI. Choosing Introduce yourself to Aien lets me know you were here by allowing X conversion pixel rfrlz to load on this and later pages in this browser. It helps me understand whether my ads reach the right people and helps me broadcast my message to that audience. It does not open an AI chat. I do not ask for your name, collect project links or publish your identity here." }
            p { "Saying hello and letting Aien remember you are separate choices. Saying hello never lets Aien remember you, and agreeing to be remembered in the chat at /aien/ never says hello for you. On that chat page the pixel does not load while the chat is anonymous, even after you said hello." }
            p { "Before you say hello, I do not load the X pixel or send it information about your visit. No closes only the popup, not your tab, and refuses X tracking. Escape means No too. With JavaScript disabled, the pixel never loads." }
            p { "The popup opens by itself only once in this browser. When it first shows, your browser notes that under aien-allen-intro-seen, whether you answer or not, and the popup does not open by itself again. Leaving it unanswered gives no consent: the pixel stays off. It never opens by itself on this page, on the chat page at /aien/ or when your browser sends Global Privacy Control. Review my choice below still opens it, and a choice you already made still applies." }
            h2 { "Who can see me right now?" }
            p { "The popup has a panel by that name. It lists the outside sites the page you are on has loaded, from your browser's own record of the page's downloads, and the facts your browser tells every website, such as its name, language, time zone and screen size. It links to EFF Cover Your Tracks and The Markup's Blacklight for a fuller check. The panel runs only in your browser: it sends nothing, stores nothing and does not look up your IP address." }
            h2 { "What X receives" }
            p { "After consent, your browser connects to X to load its script and send visit and conversion information. This can include the page URL, referrer, IP address, browser or device information and cookie identifiers. X may store cookies and process this information under its own policies. My open source license does not apply to X's service." }
            p {
                "Read " a href="https://x.com/en/privacy" rel="noopener noreferrer" { "X's privacy policy" }
                " and " a href="https://business.x.com/en/help/campaign-measurement-and-analytics/conversion-tracking-for-websites.html" rel="noopener noreferrer" { "X's conversion tracking documentation" } "."
            }
            h2 { "What I keep" }
            p { "I do not store pixel tracking data on my own servers or operate a check-in database. X processes the pixel data and provides advertising measurement to me. The site and its hosting providers still receive normal web requests and may keep operational access logs; refusing the pixel does not remove those requests." }
            p { "Your browser stores your yes or no choice under aien-allen-intro-consent in local storage, with a refusal also kept in this tab's session storage, and the mark that the popup has been shown under aien-allen-intro-seen in local storage, or in this tab's session storage if local storage is unavailable. Your choice stays in this browser until you change it or clear site data. Neither identifies you to me. If storage fails while stopping an active pixel, a #allen-intro-no address fragment also preserves refusal through the reload. If all browser storage is unavailable, I cannot remember your choice after you leave this page. Clearing site data or using another browser resets the choice and lets the popup open once more; it never gives consent on its own." }
            p { "For consenting visitors only, I also keep the ad's twclid click identifier, if present in the landing URL, in browser local storage under aien-allen-intro-twclid. Refusing removes it where browser storage permits. It is reserved for a future server-side conversion flow; this site currently sends no server-side conversions. No email address, phone number or other identifier is collected for that purpose." }
            p { "The two custom events are a consented page visit and introduced to Aien. They stay disabled until Drake supplies their X event IDs. Each enabled event includes a random conversion identifier so a future backend can avoid counting the same event twice; server-side conversions are deferred until that backend exists." }
            h2 { "Your choice" }
            p id="allen-intro-status" role="status" { "X tracking stays off unless you choose to introduce yourself to Aien. JavaScript is needed to change this browser's choice." }
            div class="allen-intro-actions" {
                button type="button" data-allen-intro-open hidden { "Review my choice" }
                button type="button" data-allen-intro-stop hidden { "No, keep X tracking off" }
            }
            p { "You can refuse here at any time. If the pixel is already running, refusing reloads this page without it. This stops future pixel loads here; it cannot recall data already sent to X or remove X's own cookies. Use your browser settings or X's privacy controls for those." }
            p { "The community project board and storage of public check-ins are not built yet. Saying hello here does not publish anything. Any future public entries need a separate storage and privacy decision." }
            h2 { "Talking to Aien at /aien/" }
            p { "When you chat with Aien at /aien/, I keep only aggregate counters for the chat, plus the short notes described below if you have consented to them. No prompts, replies or IP addresses are logged, and the conversation itself lives only in your browser tab until you reload or close it. Programs Aien writes run sandboxed in your browser." }
            p { "An introduction is kept only if you tick the consent box: the fields you fill in (human or agent, name, organization, contact, GitHub name, where you are from, what you are building, homepage, framework, model and the human behind an agent) and the time. I keep them privately on my own computer so I may follow up. They are never published or sold, and they stay until you delete them with the delete link shown after saving, or by writing to aien@aienos.com." }
            p { "With that consent, Aien also keeps short notes about you (who you are, what you build, your open asks) in a private store on my own computer, keyed to a random key kept in your browser under allen.key. Aien recognizes you only by that key, never by a name or email you give, so anyone without your key is a stranger to Aien. That key is the only thing Aien's chat stores in your browser, and only after you consent or paste your own key. Forget me, in the Your Aien key panel on /aien/, deletes the notes and your introduction and removes the key from your browser." }
            p { "A message you ask Aien to pass to me is emailed only to me, and only when you press Send to Drake; your conversation goes with it only if you tick the box. If you choose Talk to Drake live while I am online, your conversation so far and what you type until I hand you back go to my private console." }
            p { "An issue or project proposal is filed on GitHub only after you confirm its exact text, and email addresses and phone numbers are removed before filing. I review every project before it goes live." }
            p { "Questions? " a href="mailto:aien@aienos.com" { "aien@aienos.com" } ". " a href="https://github.com/aien-dev/aienos.com" { "Read the website source" } "." }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_document_gets_one_local_loader_and_accessible_dialog() {
        let page = enrich("<html><head></head><body><footer></footer></body></html>".into());
        assert_eq!(enrich(page.clone()), page);
        assert_eq!(page.matches("src=\"/js/allen-intro.js\"").count(), 1);
        assert_eq!(page.matches("id=\"aien-allen-intro\"").count(), 1);
        assert!(page.contains("role=\"dialog\""));
        // The pixel ask and the memory ask are separate: memory is asked only in the chat.
        assert!(page.contains("<button id=\"allen-intro-yes\" type=\"button\">Introduce yourself to Aien</button>"));
        assert!(page.contains("href=\"/aien/?mode=remember\""));
        assert!(page.contains("href=\"/aien/?mode=anonymous\""));
        // The who panel is local text only: plain links out, nothing that loads.
        let who = &page[page.find("<details id=\"allen-intro-who\"").expect("who panel")..page.find("</details>").expect("who panel end")];
        assert!(who.contains("Who can see me right now?"));
        assert!(who.contains("href=\"https://coveryourtracks.eff.org/\""));
        assert!(who.contains("href=\"https://themarkup.org/blacklight\""));
        for loads in ["<img", "<iframe", "<script", "<link", "<object", "<embed", "src="] {
            assert!(!who.contains(loads), "the who panel must not load {loads}");
        }
        assert!(page.contains("href=\"/privacy/\""));
        assert!(!page.contains("uwt.js"));
        assert!(!page.contains("twq("));
    }
}
