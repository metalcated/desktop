//! What would not look right, before anyone gets it.

use crate::picture::Looks;
use crate::{Design, Font, Layout, color, html, links};

/// How the pictures of a design look (`picture`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub photo: Looks,
    pub logo: Looks,
    /// How wide the logo is shown, in pixels, once that is known.
    pub logo_width: Option<u32>,
    pub banner: Looks,
}

/// One thing to put right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finding {
    /// The email address or the website isn't a whole one, so it is left out.
    Email,
    Website,
    /// This link leads nowhere, or to another place than its icon says: left out.
    Link(usize),
    /// The button has words and no whole address, or an address and no words: left out.
    ButtonTo,
    ButtonLabel,
    BannerTo,
    /// The banner has nothing to say to who can't see it.
    BannerAlt,
    /// Too few pixels: blurred on a sharp screen.
    PhotoSoft,
    LogoSoft,
    BannerSoft,
    /// A see-through logo that melts into the page at night, or by day.
    LogoLostOnDark,
    LogoLostOnWhite,
    /// Wider than a phone's screen, which then shows the whole message smaller.
    WideOnPhones,
}

/// The room a phone has for a message: 375 points wide, less the margins.
const PHONE: f32 = 343.;

/// What isn't right about `design`, most important first.
pub fn check(design: &Design, seen: &Seen) -> Vec<Finding> {
    let mut found = Vec::new();
    let details = &design.details;
    let wrong = |typed: &str, whole: Option<String>| !typed.trim().is_empty() && whole.is_none();
    if wrong(&details.email, links::email(&details.email)) {
        found.push(Finding::Email);
    }
    if wrong(&details.website, links::web(&details.website)) {
        found.push(Finding::Website);
    }
    for (i, link) in design.links.iter().enumerate() {
        if wrong(&link.to, links::address(link)) {
            found.push(Finding::Link(i));
        }
    }
    let button = &design.button;
    match (button.label.trim().is_empty(), button.to.trim().is_empty()) {
        (false, _) if html::button_to(button).is_none() => found.push(Finding::ButtonTo),
        (true, false) => found.push(Finding::ButtonLabel),
        _ => {}
    }
    if design.photo.is_some() && seen.photo.soft {
        found.push(Finding::PhotoSoft);
    }
    if design.logo.is_some() {
        if seen.logo.lost_on_white {
            found.push(Finding::LogoLostOnWhite);
        } else if seen.logo.lost_on_dark {
            found.push(Finding::LogoLostOnDark);
        }
        if seen.logo.soft {
            found.push(Finding::LogoSoft);
        }
    }
    if let Some(banner) = &design.banner {
        if wrong(&banner.to, links::anywhere(&banner.to)) {
            found.push(Finding::BannerTo);
        }
        if banner.alt.trim().is_empty() {
            found.push(Finding::BannerAlt);
        }
        if seen.banner.soft {
            found.push(Finding::BannerSoft);
        }
    }
    if least_width(design, seen.logo_width) > PHONE {
        found.push(Finding::WideOnPhones);
    }
    found
}

/// The colour links and text in the accent colour have, when the accent itself would not
/// read everywhere.
pub fn accent_as_text(design: &Design) -> Option<color::Rgb> {
    let accent = color::parse(&design.style.accent)?;
    Some(color::as_text(accent)).filter(|ink| *ink != accent)
}

/// About how wide a word is, in pixels.
fn width(word: &str, size: u32, font: Font) -> f32 {
    let ems: f32 = word
        .chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | 'I' => 0.25,
            'f' | 't' | 'r' | '-' | '(' | ')' | '/' | ' ' | '\u{a0}' => 0.33,
            'm' | 'w' | 'M' | 'W' | '@' => 0.88,
            c if c.is_ascii_uppercase() => 0.7,
            c if c.is_ascii() => 0.54,
            // Chinese, Japanese and Korean are as wide as they are tall.
            c if c as u32 >= 0x2e80 => 1.,
            _ => 0.58,
        })
        .sum();
    ems * size as f32 * font.width()
}

/// The widest word of `texts`: a line breaks at spaces only.
fn widest(texts: &[&str], size: u32, font: Font) -> f32 {
    let words = texts.iter().flat_map(|t| t.split(' '));
    words.map(|w| width(w, size, font)).fold(0., f32::max)
}

/// About the narrowest the signature gets, with every line broken where it can be.
fn least_width(design: &Design, logo_width: Option<u32>) -> f32 {
    let details = &design.details;
    let style = &design.style;
    let font = style.font;
    let (text, name) = (style.size.text().0, style.size.name().0);
    let email = links::email(&details.email).unwrap_or_default();
    let website = links::web(&details.website).map(|w| links::shown(&w));
    let website = website.unwrap_or_default();
    // Bold letters are a little wider.
    let who = (widest(&[&details.name], name, font) * 1.08).max(widest(
        &[&details.title, &details.department, &details.company],
        text,
        font,
    ));
    let letters = if style.letters { 20. } else { 0. };
    let icons = design.links.iter().filter(|l| links::address(l).is_some());
    let icons = match (style.icons, icons.count()) {
        (crate::Icons::Words, _) | (_, 0) => 0.,
        (_, count) => count as f32 * (style.size.icon() as f32 + 8.) - 8.,
    };
    let ways = [
        &details.phone,
        &details.mobile,
        &email,
        &website,
        &details.address,
    ];
    let how = (widest(&ways.map(String::as_str), text, font) + letters).max(icons);
    let photo = design.photo.as_ref().map_or(0., |p| p.side() as f32);
    let logo = design.logo.as_ref();
    let logo = logo.map_or(0., |_| logo_width.unwrap_or(design.logo_room().0) as f32);
    let beside = |w: f32| if w > 0. { w + 16. } else { 0. };
    match design.layout {
        Layout::Classic | Layout::Reversed => beside(photo.max(logo)) + 19. + who.max(how),
        Layout::Columns => beside(photo) + who.max(logo) + 41. + how,
        Layout::Stacked | Layout::Centered => photo.max(logo).max(who).max(how),
        Layout::Compact => beside(if photo > 0. { photo } else { logo }) + who.max(how),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links::Network;
    use crate::{Banner, Button, Details, Link, Logo, Photo, Style};

    fn design() -> Design {
        Design {
            details: Details {
                name: "Mira Solberg".into(),
                title: "Head of Design".into(),
                email: "mira@example.com".into(),
                website: "example.com".into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn a_good_design_has_nothing_to_put_right() {
        for layout in Layout::ALL {
            let mut design = design();
            design.layout = layout;
            design.photo = Some(Photo::default());
            assert_eq!(check(&design, &Seen::default()), [], "{layout:?}");
        }
        assert_eq!(check(&Design::default(), &Seen::default()), []);
    }

    #[test]
    fn what_is_left_out_is_said() {
        let mut design = design();
        design.details.email = "mira@".into();
        design.details.website = "example".into();
        design.links = vec![
            Link {
                network: Network::LinkedIn,
                to: "mira".into(),
            },
            Link {
                network: Network::LinkedIn,
                to: "https://example.com/mira".into(),
            },
            Link {
                network: Network::X,
                to: String::new(),
            },
        ];
        design.button = Button {
            label: "Book".into(),
            to: "soon".into(),
        };
        design.banner = Some(Banner {
            to: "soon".into(),
            ..Default::default()
        });
        assert_eq!(
            check(&design, &Seen::default()),
            [
                Finding::Email,
                Finding::Website,
                Finding::Link(1),
                Finding::ButtonTo,
                Finding::BannerTo,
                Finding::BannerAlt
            ]
        );
    }

    #[test]
    fn a_signature_too_wide_for_a_phone_is_said_to_be() {
        let mut design = design();
        design.layout = Layout::Columns;
        design.photo = Some(Photo::default());
        design.details.email = "mira.solberg-lindqvist@design.example.com".into();
        assert_eq!(check(&design, &Seen::default()), [Finding::WideOnPhones]);
        design.layout = Layout::Stacked;
        assert_eq!(check(&design, &Seen::default()), []);
    }

    #[test]
    fn a_photo_over_a_logo_with_every_usual_detail_fits_a_phone() {
        let mut design = design();
        design.photo = Some(Photo::default());
        design.logo = Some(Logo::default());
        design.details.phone = "+47 555 01 000".into();
        design.details.address = "12 Harbour Street, 0150 Oslo".into();
        design.links = [
            Network::LinkedIn,
            Network::GitHub,
            Network::Instagram,
            Network::YouTube,
            Network::X,
        ]
        .map(|network| Link {
            network,
            to: "mira".into(),
        })
        .to_vec();
        for layout in [Layout::Classic, Layout::Reversed] {
            design.layout = layout;
            assert_eq!(check(&design, &Seen::default()), [], "{layout:?}");
        }
    }

    #[test]
    fn a_logo_lost_at_night_is_said_only_while_there_is_one() {
        let seen = Seen {
            logo: Looks {
                lost_on_dark: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut design = design();
        assert_eq!(check(&design, &seen), []);
        design.logo = Some(Logo::default());
        assert_eq!(check(&design, &seen), [Finding::LogoLostOnDark]);
    }

    #[test]
    fn an_accent_that_reads_everywhere_is_its_own_text() {
        assert_eq!(accent_as_text(&design()), None);
        let yellow = Design {
            style: Style {
                accent: "#ffe000".into(),
                ..Default::default()
            },
            ..design()
        };
        assert!(accent_as_text(&yellow).is_some());
    }
}
