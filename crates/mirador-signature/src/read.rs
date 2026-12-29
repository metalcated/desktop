//! A design's first details, from the signature someone has already: only what is certain,
//! its links and its telephone number. Which line is a title or a company is not guessed.

use crate::links::{self, Network};
use crate::{Design, Link, MAX_LINKS};

/// Fills in what `design` lacks from a signature: its `text`, and where its links go.
pub fn fill(design: &mut Design, text: &str, addresses: &[String]) {
    for address in addresses {
        if let Some(mail) = address.strip_prefix("mailto:") {
            let mail = mail.split('?').next().unwrap_or(mail);
            if design.details.email.is_empty()
                && let Some(mail) = links::email(mail)
            {
                design.details.email = mail;
            }
            continue;
        }
        let Some(whole) = links::web(address) else {
            continue;
        };
        match links::recognize(&whole) {
            Network::Website => {
                if design.details.website.is_empty() {
                    design.details.website = links::shown(&whole);
                }
            }
            network => {
                let link = Link {
                    network,
                    to: links::shown(&whole),
                };
                let new = design.links.iter().all(|l| l.network != network);
                if new && design.links.len() < MAX_LINKS && links::address(&link).is_some() {
                    design.links.push(link);
                }
            }
        }
    }
    let mut numbers = text.lines().filter_map(number);
    if design.details.phone.is_empty()
        && let Some(first) = numbers.next()
    {
        design.details.phone = first;
        if design.details.mobile.is_empty()
            && let Some(second) = numbers.next()
        {
            design.details.mobile = second;
        }
    }
}

/// The telephone number on a line, if there is one.
fn number(line: &str) -> Option<String> {
    let part = |c: char| c.is_ascii_digit() || " +()-./\u{a0}".contains(c);
    line.split(|c: char| !part(c))
        .map(|run| run.trim_matches(|c: char| !(c.is_ascii_digit() || c == '+' || c == '(')))
        .find(|run| {
            let digits = run.chars().filter(char::is_ascii_digit).count();
            // A year, a postcode or a date is shorter, or has no group of its own.
            let grouped = run.contains([' ', '-', '\u{a0}', '(', '+']);
            (8..=15).contains(&digits) && grouped
        })
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_numbers_are_found_and_nothing_is_guessed() {
        let mut design = Design::default();
        design.details.name = "Mira".into();
        let text = "Mira Solberg\nHead of Design, Fjord\nT +47 555 01 000 | M (555) 010-0100\nPB 1042, 0150 Oslo 2026";
        let addresses = [
            "mailto:mira@example.com?subject=Hi",
            "https://www.example.com/",
            "https://example.com/second",
            "https://www.linkedin.com/in/mira",
            "https://linkedin.com/in/other",
            "https://github.com/",
        ]
        .map(String::from);
        fill(&mut design, text, &addresses);
        assert_eq!(design.details.name, "Mira");
        assert_eq!(design.details.title, "");
        assert_eq!(design.details.email, "mira@example.com");
        assert_eq!(design.details.website, "example.com");
        assert_eq!(design.details.phone, "+47 555 01 000");
        assert_eq!(design.links.len(), 1);
        assert_eq!(design.links[0].to, "linkedin.com/in/mira");
    }

    #[test]
    fn what_was_filled_in_stays() {
        let mut design = Design::default();
        design.details.email = "me@example.com".into();
        design.details.phone = "+1 555 0100".into();
        fill(
            &mut design,
            "+47 555 01 000",
            &["mailto:mira@example.com".to_string()],
        );
        assert_eq!(design.details.email, "me@example.com");
        assert_eq!(design.details.phone, "+1 555 0100");
        assert_eq!(design.details.mobile, "");
    }
}
