use maud::{html, Markup};

// Compatibility pass retained for callers. The popup and advertising pixel are retired.
pub fn enrich(page: String) -> String { page }

pub fn render_privacy() -> Markup {
    html! {
        article class="prose" {
            h1 { "Privacy, Global Regulatory Compliance, Defense Boundary & Terms" }
            p { "Data controller and independent operator: M. Drake Stapleton (United States). Direct contact: " a href="mailto:drake@aienos.com" { "drake@aienos.com" } " or " a href="/contact/" { "/contact/" } "." }
            p { "I do not run advertising trackers, analytics beacons, outside fonts, or passive third-party video iframes on www.aienos.com or interplane.io. The old Aien introduction popup, its retired X conversion pixel, and passive YouTube iframes on /turing/ have been removed. Public browsing sets zero cookies and zero localStorage or sessionStorage keys, so no cookie consent banner is required under EU ePrivacy Directive Art. 5(3) and UK PECR." }
            h2 { "EU/UK GDPR Lawful Bases, US Hosting & Rights" }
            p { "Public browsing relies on Art. 6(1)(f) for transient TLS/HTTP delivery. Interactive requests (such as stateless /aien/ chat with zero prompt or IP logging, /omega/compile/, /strands/, or optional forge sign-in) rely on Art. 6(1)(b). Hardware (DGX Spark and Raspberry Pi Hub) is operated in the United States; voluntary interactive submissions transfer under GDPR/UK GDPR Art. 49(1)(b). EU/EEA and UK visitors hold Arts. 15 to 22 rights with a 30-day response pledge and the Art. 77 right to complain to a Supervisory Authority or the UK ICO. I do not sell or share personal information (CCPA/CPRA) and honor GPC automatically." }
            h2 { "EU DSA, EU AI Act Art. 50 & CJEU Breyer-Safe Security Defense" }
            p { "DSA single point of contact and notice-and-action reports: drake@aienos.com. Under EU AI Act Art. 50, Aien (/aien/) is an automated AI and pure-Omega system, not a human. Confirmed unauthorized backend probes are logged strictly for network security under GDPR Art. 6(1)(f) and Recital 49 for at most 90 days before anonymization or deletion; under CJEU Breyer (C-582/14), public defensive disclosures never publish raw personal IP addresses or identifiable natural persons, publishing only anonymized attack patterns, protocol violations, scanner signatures, and network-level ASN summaries." }
            p { "This page documents real technical architecture and compliance commitments transparently and is not individualized legal advice. " a href="https://interplane.io/drakestapleton/aienos.com" { "Read the website source" } "." }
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
