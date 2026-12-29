//! Where links go: profiles from a name or an address, websites, email addresses. Each is
//! made a whole address, or refused, so no signature has a link that leads nowhere.

use crate::Link;
use crate::color::Rgb;
use serde::{Deserialize, Serialize};
use url::Url;

/// Places people have a page, and any other website.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    LinkedIn,
    X,
    GitHub,
    Instagram,
    Facebook,
    YouTube,
    WhatsApp,
    Telegram,
    TikTok,
    Bluesky,
    Mastodon,
    Threads,
    Discord,
    Medium,
    Behance,
    Dribbble,
    Pinterest,
    /// Any other address: also one a newer version knows by name.
    #[serde(other)]
    Website,
}

impl Network {
    pub const ALL: [Network; 18] = [
        Network::LinkedIn,
        Network::X,
        Network::GitHub,
        Network::Instagram,
        Network::Facebook,
        Network::YouTube,
        Network::WhatsApp,
        Network::Telegram,
        Network::TikTok,
        Network::Bluesky,
        Network::Mastodon,
        Network::Threads,
        Network::Discord,
        Network::Medium,
        Network::Behance,
        Network::Dribbble,
        Network::Pinterest,
        Network::Website,
    ];

    /// Its own name, the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Network::LinkedIn => "LinkedIn",
            Network::X => "X",
            Network::GitHub => "GitHub",
            Network::Instagram => "Instagram",
            Network::Facebook => "Facebook",
            Network::YouTube => "YouTube",
            Network::WhatsApp => "WhatsApp",
            Network::Telegram => "Telegram",
            Network::TikTok => "TikTok",
            Network::Bluesky => "Bluesky",
            Network::Mastodon => "Mastodon",
            Network::Threads => "Threads",
            Network::Discord => "Discord",
            Network::Medium => "Medium",
            Network::Behance => "Behance",
            Network::Dribbble => "Dribbble",
            Network::Pinterest => "Pinterest",
            Network::Website => "Website",
        }
    }

    /// Its own colour.
    pub(crate) fn brand(self) -> Rgb {
        match self {
            Network::LinkedIn => Rgb(0x0a, 0x66, 0xc2),
            Network::X => Rgb(0x0f, 0x14, 0x19),
            Network::GitHub => Rgb(0x24, 0x29, 0x2f),
            Network::Instagram => Rgb(0xe1, 0x30, 0x6c),
            Network::Facebook => Rgb(0x08, 0x66, 0xff),
            Network::YouTube => Rgb(0xff, 0x00, 0x00),
            Network::WhatsApp => Rgb(0x12, 0x8c, 0x4a),
            Network::Telegram => Rgb(0x1f, 0x8f, 0xce),
            Network::TikTok => Rgb(0x01, 0x01, 0x01),
            Network::Bluesky => Rgb(0x00, 0x7c, 0xf0),
            Network::Mastodon => Rgb(0x63, 0x64, 0xff),
            Network::Threads => Rgb(0x10, 0x10, 0x10),
            Network::Discord => Rgb(0x58, 0x65, 0xf2),
            Network::Medium => Rgb(0x19, 0x19, 0x19),
            Network::Behance => Rgb(0x17, 0x69, 0xff),
            Network::Dribbble => Rgb(0xd8, 0x3a, 0x79),
            Network::Pinterest => Rgb(0xe6, 0x00, 0x23),
            Network::Website => Rgb(0x5b, 0x5b, 0x66),
        }
    }

    /// The sites its pages are on.
    fn hosts(self) -> &'static [&'static str] {
        match self {
            Network::LinkedIn => &["linkedin.com", "lnkd.in"],
            Network::X => &["x.com", "twitter.com"],
            Network::GitHub => &["github.com"],
            Network::Instagram => &["instagram.com", "instagr.am"],
            Network::Facebook => &["facebook.com", "fb.com", "fb.me"],
            Network::YouTube => &["youtube.com", "youtu.be"],
            Network::WhatsApp => &["wa.me", "whatsapp.com"],
            Network::Telegram => &["t.me", "telegram.me"],
            Network::TikTok => &["tiktok.com"],
            Network::Bluesky => &["bsky.app"],
            // Its pages are on servers of their own.
            Network::Mastodon => &["mastodon.social", "mastodon.online", "mstdn.social"],
            Network::Threads => &["threads.com", "threads.net"],
            Network::Discord => &["discord.gg", "discord.com"],
            Network::Medium => &["medium.com"],
            Network::Behance => &["behance.net"],
            Network::Dribbble => &["dribbble.com"],
            Network::Pinterest => &["pinterest.com", "pin.it"],
            Network::Website => &[],
        }
    }

    /// Where the page of someone called `name` there is.
    fn page_of(self, name: &str) -> Option<String> {
        let name = name.trim_start_matches('@');
        // A name on another server: mira@example.social.
        if self == Network::Mastodon {
            let (name, server) = name.split_once('@')?;
            return Some(format!("https://{server}/@{name}"));
        }
        if self == Network::WhatsApp {
            // A number as it is dialled from anywhere, with its country's code.
            let number: String = name.chars().filter(char::is_ascii_digit).collect();
            let typed = name
                .chars()
                .all(|c| c.is_ascii_digit() || "+ ()-./".contains(c));
            return (typed && (7..=15).contains(&number.len()))
                .then(|| format!("https://wa.me/{number}"));
        }
        let plain = |c: char| c.is_alphanumeric() || "._-".contains(c);
        if name.is_empty() || !name.chars().all(plain) {
            return None;
        }
        Some(match self {
            Network::LinkedIn => format!("https://www.linkedin.com/in/{name}"),
            Network::X => format!("https://x.com/{name}"),
            Network::GitHub => format!("https://github.com/{name}"),
            Network::Instagram => format!("https://www.instagram.com/{name}"),
            Network::Facebook => format!("https://www.facebook.com/{name}"),
            Network::YouTube => format!("https://www.youtube.com/@{name}"),
            Network::Telegram => format!("https://t.me/{name}"),
            Network::TikTok => format!("https://www.tiktok.com/@{name}"),
            // A whole handle, or the name before the usual ".bsky.social".
            Network::Bluesky if name.contains('.') => format!("https://bsky.app/profile/{name}"),
            Network::Bluesky => format!("https://bsky.app/profile/{name}.bsky.social"),
            Network::Threads => format!("https://www.threads.com/@{name}"),
            Network::Discord => format!("https://discord.gg/{name}"),
            Network::Medium => format!("https://medium.com/@{name}"),
            Network::Behance => format!("https://www.behance.net/{name}"),
            Network::Dribbble => format!("https://dribbble.com/{name}"),
            Network::Pinterest => format!("https://www.pinterest.com/{name}"),
            Network::Mastodon | Network::WhatsApp | Network::Website => return None,
        })
    }

    /// What its field suggests.
    pub fn example(self) -> &'static str {
        match self {
            Network::LinkedIn => "linkedin.com/in/name",
            Network::WhatsApp => "+1 555 010 0100",
            Network::Mastodon => "@name@server.social",
            Network::Bluesky => "name.bsky.social",
            Network::Discord => "discord.gg/invite",
            Network::Website => "example.com",
            _ => "@name",
        }
    }
}

/// Whether `host` is `site` or a part of it (`www.`, `de.`).
fn is_at(host: &str, site: &str) -> bool {
    host == site
        || host
            .strip_suffix(site)
            .is_some_and(|front| front.ends_with('.'))
}

/// The place an address belongs to.
pub fn recognize(address: &str) -> Network {
    let host = web(address)
        .and_then(|a| Url::parse(&a).ok())
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default();
    let known = |n: &&Network| n.hosts().iter().any(|site| is_at(&host, site));
    *Network::ALL.iter().find(known).unwrap_or(&Network::Website)
}

/// A website as someone types it ("example.com", "https://example.com/a"), as its whole
/// address; `None` when it is none.
pub fn web(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() || typed.contains(char::is_whitespace) {
        return None;
    }
    let lower = typed.to_ascii_lowercase();
    let whole = if lower.starts_with("https://") || lower.starts_with("http://") {
        typed.to_string()
    } else if lower.contains("://") || lower.starts_with("mailto:") {
        return None;
    } else {
        format!("https://{typed}")
    };
    let url = Url::parse(&whole).ok()?;
    // Nobody else reaches a name with no dot, and a sign-in has no place in a signature.
    let host = url.host_str()?;
    let reached = host.contains('.') && !host.starts_with('.') && !host.ends_with('.');
    (reached && url.username().is_empty() && url.as_str().len() <= 2000).then(|| url.to_string())
}

/// A website as the signature shows it: without what every address has.
pub fn shown(address: &str) -> String {
    let bare = address
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    bare.strip_prefix("www.")
        .unwrap_or(bare)
        .trim_end_matches('/')
        .to_string()
}

/// An email address, or `None` when it isn't a whole one.
pub fn email(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let (name, domain) = typed.rsplit_once('@')?;
    let fine = |c: char| !c.is_whitespace() && !c.is_control() && !"<>()[]\\,;:\"@".contains(c);
    let parts: Vec<&str> = domain.split('.').collect();
    let whole = !name.is_empty()
        && name.chars().all(fine)
        && domain.chars().all(fine)
        && parts.len() >= 2
        && parts.iter().all(|p| !p.is_empty());
    whole.then(|| typed.to_string())
}

/// The whole address of a button or a picture's link: a website, or an email address.
pub fn anywhere(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let bare = typed
        .strip_prefix("mailto:")
        .or_else(|| typed.strip_prefix("MAILTO:"))
        .unwrap_or(typed);
    match email(bare) {
        Some(address) if !typed.contains("://") => mail(&address),
        _ => web(typed),
    }
}

/// `mailto:` an address, as the URL parser writes it.
pub(crate) fn mail(address: &str) -> Option<String> {
    Url::parse(&format!("mailto:{address}"))
        .ok()
        .map(|url| url.to_string())
}

/// Where a link goes; `None` until it is a name or an address of that place's.
pub fn address(link: &Link) -> Option<String> {
    let typed = link.to.trim();
    if typed.is_empty() {
        return None;
    }
    // An address has its site: "linkedin.com/in/mira". A name may have a dot of its own.
    let site = |host: &str| {
        let sites = link.network.hosts();
        sites.is_empty() || sites.iter().any(|site| is_at(host, site))
    };
    if let Some(whole) = web(typed) {
        let url = Url::parse(&whole).ok()?;
        let path = !matches!(url.path(), "" | "/") || url.query().is_some();
        let its_own = url.host_str().is_some_and(site);
        // Mastodon's are on servers of any name: "example.social/@mira".
        let server = link.network == Network::Mastodon && url.path().starts_with("/@");
        if its_own && (path || link.network == Network::Website) || server {
            return Some(whole);
        }
        if path || typed.contains("://") || its_own {
            return None;
        }
    }
    let page = link.network.page_of(typed)?;
    web(&page)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(network: Network, typed: &str) -> Option<String> {
        address(&Link {
            network,
            to: typed.into(),
        })
    }

    #[test]
    fn a_name_or_an_address_leads_to_the_page() {
        for (network, typed, page) in [
            (
                Network::LinkedIn,
                "mira-solberg",
                "https://www.linkedin.com/in/mira-solberg",
            ),
            (
                Network::LinkedIn,
                "linkedin.com/in/mira",
                "https://linkedin.com/in/mira",
            ),
            (
                Network::LinkedIn,
                "https://no.linkedin.com/company/x",
                "https://no.linkedin.com/company/x",
            ),
            (Network::X, "@mira", "https://x.com/mira"),
            (Network::X, "twitter.com/mira", "https://twitter.com/mira"),
            (Network::GitHub, "mira", "https://github.com/mira"),
            (
                Network::Instagram,
                "mira.solberg",
                "https://www.instagram.com/mira.solberg",
            ),
            (Network::YouTube, "mira", "https://www.youtube.com/@mira"),
            (
                Network::WhatsApp,
                "+47 555 01 000",
                "https://wa.me/4755501000",
            ),
            (
                Network::Mastodon,
                "@mira@example.social",
                "https://example.social/@mira",
            ),
            (
                Network::Mastodon,
                "example.social/@mira",
                "https://example.social/@mira",
            ),
            (
                Network::Bluesky,
                "mira.example.com",
                "https://bsky.app/profile/mira.example.com",
            ),
            (
                Network::Bluesky,
                "mira",
                "https://bsky.app/profile/mira.bsky.social",
            ),
            (
                Network::Website,
                "example.com/shop",
                "https://example.com/shop",
            ),
            (Network::Website, "example.com", "https://example.com/"),
        ] {
            assert_eq!(
                to(network, typed).as_deref(),
                Some(page),
                "{network:?} {typed}"
            );
        }
    }

    #[test]
    fn what_leads_nowhere_is_refused() {
        for (network, typed) in [
            (Network::LinkedIn, ""),
            (Network::LinkedIn, "mira solberg"),
            (Network::LinkedIn, "https://github.com/mira"),
            (Network::LinkedIn, "linkedin.com"),
            (Network::WhatsApp, "call me"),
            (Network::Mastodon, "mira"),
            (Network::Website, "example"),
            (Network::Website, "javascript:alert(1)"),
            (Network::Website, "ftp://example.com"),
            (Network::Website, "https://user:pass@example.com"),
        ] {
            assert_eq!(to(network, typed), None, "{network:?} {typed}");
        }
    }

    #[test]
    fn a_pasted_address_is_known_by_its_site() {
        assert_eq!(
            recognize("https://www.linkedin.com/in/mira"),
            Network::LinkedIn
        );
        assert_eq!(recognize("github.com/mira"), Network::GitHub);
        assert_eq!(recognize("https://example.com/x.com"), Network::Website);
        assert_eq!(recognize("notlinkedin.com/in/mira"), Network::Website);
    }

    #[test]
    fn websites_and_email_addresses() {
        assert_eq!(web("Example.com").as_deref(), Some("https://example.com/"));
        assert_eq!(shown("https://www.example.com/"), "example.com");
        assert_eq!(shown("https://example.com/shop/"), "example.com/shop");
        assert_eq!(
            email(" mira@example.com ").as_deref(),
            Some("mira@example.com")
        );
        for wrong in [
            "mira",
            "mira@",
            "@example.com",
            "mira@example",
            "a b@example.com",
            "a@b@c.com",
        ] {
            assert_eq!(email(wrong), None, "{wrong}");
        }
        assert_eq!(
            anywhere("mira@example.com").as_deref(),
            Some("mailto:mira@example.com")
        );
        assert_eq!(
            anywhere("cal.example.com/mira").as_deref(),
            Some("https://cal.example.com/mira")
        );
        assert_eq!(anywhere("soon"), None);
    }
}
