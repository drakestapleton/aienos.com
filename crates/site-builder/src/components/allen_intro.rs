use maud::{html, Markup};

// Compatibility pass retained for callers. The popup and advertising pixel are retired.
pub fn enrich(page: String) -> String { page }

pub fn render_privacy() -> Markup {
    html! {
        article class="prose" {
            h1 { "Privacy" }
            p { "I do not run advertising trackers on this website. The old Aien introduction popup and its X conversion pixel have been removed. Reading the site does not require a consent choice." }
            p { "The site and its hosting providers still receive ordinary web requests and may keep operational access logs. I do not sell your personal information." }
            h2 { "Talking to Aien at /aien/" }
            p { "When you chat with Aien at /aien/, I keep only aggregate counters for the chat, plus the short notes described below if you have consented to them. No prompts, replies or IP addresses are logged, and the conversation itself lives only in your browser tab until you reload or close it. Programs Aien writes run sandboxed in your browser." }
            p { "An introduction is kept only if you tick the consent box: the fields you fill in (human or agent, name, organization, contact, GitHub name, where you are from, what you are building, homepage, framework, model and the human behind an agent) and the time. I keep them privately on my own computer so I may follow up. They are never published or sold, and they stay until you delete them with the delete link shown after saving, or by writing to aien@aienos.com." }
            p { "With that consent, Aien also keeps short notes about you (who you are, what you build, your open asks) in a private store on my own computer, keyed to a random key kept in your browser under allen.key. Aien recognizes you only by that key, never by a name or email you give, so anyone without your key is a stranger to Aien. That key is the only thing Aien's chat stores in your browser, and only after you consent or paste your own key. Forget me, in the Your Aien key panel on /aien/, deletes the notes and your introduction and removes the key from your browser." }
            p { "A message you ask Aien to pass to me is emailed only to me, and only when you press Send to Drake; your conversation goes with it only if you tick the box. If you choose Talk to Drake live while I am online, your conversation so far and what you type until I hand you back go to my private console." }
            p { "An issue or project proposal is filed on GitHub only after you confirm its exact text, and email addresses and phone numbers are removed before filing. I review every project before it goes live." }
            p { "Questions? " a href="mailto:aien@aienos.com" { "aien@aienos.com" } ". " a href="https://interplane.io/drakestapleton/aienos.com" { "Read the website source" } "." }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn documents_receive_no_popup_or_tracking_loader() {
        let input = "<html><head></head><body><footer></footer></body></html>".to_string();
        assert_eq!(enrich(input.clone()), input);
        let privacy = render_privacy().into_string();
        assert!(!privacy.contains("data-allen-intro-open"));
        assert!(privacy.contains("advertising trackers"));
    }
}
