//! The signature a design makes, as HTML.
//!
//! Tables within tables, at most three deep: columns are cells, gaps are padding on cells,
//! and every cell says its font, size and line itself, as mail apps hand a table none of
//! the message's. Attributes and styles are in the order the engine writes them
//! (`nimbra_core::signature::clean`), so what is made here is what is kept.

use crate::color::{self, Rgb};
use crate::{Button, Design, Icons, Layout, Size, links};

/// A picture as the signature shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub src: String,
    pub width: u32,
    pub height: u32,
}

/// A design's pictures, prepared (`picture`): `icons` one for each of its links, `None`
/// where the link leads nowhere yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pictures {
    pub photo: Option<Shown>,
    pub logo: Option<Shown>,
    pub banner: Option<Shown>,
    pub icons: Vec<Option<Shown>>,
}

/// Between the pictures and the text, and between columns.
const GUTTER: u32 = 16;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn quoted(text: &str) -> String {
    escape(text).replace('"', "&quot;")
}

/// Where a button goes, once it has words and a whole address.
pub(crate) fn button_to(button: &Button) -> Option<String> {
    (!button.label.trim().is_empty())
        .then(|| links::anywhere(&button.to))
        .flatten()
}

/// What the parts of a signature are made with.
struct Maker<'a> {
    design: &'a Design,
    pictures: &'a Pictures,
    accent: Rgb,
    /// The accent as text and links have it.
    ink: Rgb,
}

/// One line of the text column, and the gap over it.
struct Row {
    above: u32,
    html: String,
}

impl Maker<'_> {
    /// A cell's font, size and line.
    fn font(&self, (size, line): (u32, u32)) -> String {
        let stack = self.design.style.font.stack();
        format!("font-family:{stack};font-size:{size}px;line-height:{line}px")
    }

    fn link(&self, to: &str, html: &str) -> String {
        let ink = self.ink;
        format!(
            "<a href=\"{}\" style=\"color:{ink};text-decoration:none\">{html}</a>",
            quoted(to)
        )
    }

    fn muted(&self, html: &str) -> String {
        format!("<span style=\"color:{}\">{html}</span>", color::MUTED)
    }

    /// Between two things on one line. It breaks after the dot, never before it.
    fn dot(&self) -> String {
        self.muted("\u{a0}\u{b7} ")
    }

    fn picture(&self, picture: &Shown, alt: &str, to: Option<String>) -> String {
        let Shown { src, width, height } = picture;
        let image = format!(
            "<img src=\"{}\" alt=\"{}\" width=\"{width}\" height=\"{height}\" border=\"0\" style=\"vertical-align:middle\">",
            quoted(src),
            quoted(alt)
        );
        match to {
            Some(to) => format!(
                "<a href=\"{}\" style=\"text-decoration:none\">{image}</a>",
                quoted(&to)
            ),
            None => image,
        }
    }

    fn website(&self) -> Option<String> {
        links::web(&self.design.details.website)
    }

    fn photo(&self) -> Option<(String, u32)> {
        let shown = self.pictures.photo.as_ref()?;
        let name = self.design.details.name.trim();
        let alt = if name.is_empty() { "Photo" } else { name };
        Some((self.picture(shown, alt, None), shown.width))
    }

    fn logo(&self) -> Option<(String, u32)> {
        let shown = self.pictures.logo.as_ref()?;
        let company = self.design.details.company.trim();
        let alt = if company.is_empty() { "Logo" } else { company };
        Some((self.picture(shown, alt, self.website()), shown.width))
    }

    /// The photo over the logo, as one column of cells, with its width.
    fn pictures(&self, align: &str) -> Option<(String, u32)> {
        let both: Vec<(String, u32)> = [self.photo(), self.logo()].into_iter().flatten().collect();
        let width = both.iter().map(|(_, w)| *w).max()?;
        let rows = both.into_iter().enumerate().map(|(i, (html, _))| Row {
            above: if i == 0 { 0 } else { 12 },
            html,
        });
        Some((self.column(rows.collect(), align), width))
    }

    fn name(&self) -> Option<Row> {
        let details = &self.design.details;
        let (name, pronouns) = (details.name.trim(), details.pronouns.trim());
        if name.is_empty() {
            return None;
        }
        let (size, line) = self.design.style.size.name();
        let mut html = format!(
            "<span style=\"font-size:{size}px;font-weight:bold;line-height:{line}px\">{}</span>",
            escape(name)
        );
        if !pronouns.is_empty() {
            html.push_str(&self.muted(&format!(" ({})", escape(pronouns))));
        }
        Some(Row { above: 0, html })
    }

    /// Title and department on a line, the company on the next.
    fn work(&self) -> Option<Row> {
        let details = &self.design.details;
        let filled = |parts: &[&String]| -> Vec<String> {
            let parts = parts.iter().map(|p| p.trim());
            parts.filter(|p| !p.is_empty()).map(escape).collect()
        };
        let role = filled(&[&details.title, &details.department]).join(&self.dot());
        let company = filled(&[&details.company]);
        let company = company.iter().map(|c| format!("<b>{c}</b>"));
        let lines: Vec<String> = Some(role)
            .filter(|r| !r.is_empty())
            .into_iter()
            .chain(company)
            .collect();
        (!lines.is_empty()).then(|| Row {
            above: 2,
            html: lines.join("<br>"),
        })
    }

    /// Each way to reach the person, on its own.
    fn ways(&self) -> Vec<String> {
        let details = &self.design.details;
        let plain = |text: &str| Some(escape(text.trim())).filter(|t| !t.is_empty());
        let email = links::email(&details.email).and_then(|address| {
            let to = links::mail(&address)?;
            Some(self.link(&to, &escape(&address)))
        });
        let website = self
            .website()
            .map(|to| self.link(&to, &escape(&links::shown(&to))));
        [
            ("T", plain(&details.phone)),
            ("M", plain(&details.mobile)),
            ("E", email),
            ("W", website),
            ("A", plain(&details.address)),
        ]
        .into_iter()
        .filter_map(|(letter, way)| {
            let way = way?;
            Some(if self.design.style.letters {
                format!("{}{way}", self.muted(&format!("{letter}\u{a0}\u{a0}")))
            } else {
                way
            })
        })
        .collect()
    }

    fn reach(&self, above: u32, between: &str) -> Option<Row> {
        let ways = self.ways();
        (!ways.is_empty()).then(|| Row {
            above,
            html: ways.join(between),
        })
    }

    /// The links' icons side by side, or their names.
    fn icons(&self, above: u32) -> Option<Row> {
        let links = self.design.links.iter().enumerate();
        let links = links.filter_map(|(i, link)| Some((i, link, links::address(link)?)));
        if self.design.style.icons == Icons::Words {
            let names: Vec<String> = links
                .map(|(_, link, to)| self.link(&to, &escape(&name_of(link.network, &to))))
                .collect();
            return (!names.is_empty()).then(|| Row {
                above,
                html: names.join(&self.dot()),
            });
        }
        let shown: Vec<(String, u32)> = links
            .filter_map(|(i, link, to)| {
                let icon = self.pictures.icons.get(i)?.as_ref()?;
                let name = name_of(link.network, &to);
                Some((self.picture(icon, &name, Some(to)), icon.width))
            })
            .collect();
        let last = shown.len().checked_sub(1)?;
        let line = self.design.style.size.icon();
        let cells: String = shown
            .into_iter()
            .enumerate()
            .map(|(i, (icon, width))| {
                let gap = if i == last { 0 } else { 8 };
                format!(
                    "<td width=\"{width}\" style=\"padding-right:{gap}px;{}\">{icon}</td>",
                    self.font((self.design.style.size.text().0, line))
                )
            })
            .collect();
        Some(Row {
            above,
            html: table(&format!("<tr>{cells}</tr>")),
        })
    }

    fn button(&self, above: u32) -> Option<Row> {
        let to = button_to(&self.design.button)?;
        let ink = color::ink_on(self.accent);
        let (size, line) = self.design.style.size.text();
        // The cell is the button: Outlook draws no padding on a link.
        let html = format!(
            "<table border=\"0\" cellpadding=\"0\" cellspacing=\"0\" style=\"border-collapse:separate\"><tbody><tr><td bgcolor=\"{}\" style=\"border-radius:6px;padding:7px 14px;{}\"><a href=\"{}\" style=\"color:{ink};font-weight:bold;text-decoration:none\">{}</a></td></tr></tbody></table>",
            self.accent,
            self.font((size, line)),
            quoted(&to),
            escape(self.design.button.label.trim())
        );
        Some(Row { above, html })
    }

    /// A short line in the accent colour.
    fn rule(&self, above: u32) -> Row {
        let html = format!(
            "<table border=\"0\" cellpadding=\"0\" cellspacing=\"0\"><tbody><tr><td bgcolor=\"{}\" height=\"3\" width=\"40\" style=\"font-size:1px;line-height:3px\">\u{a0}</td></tr></tbody></table>",
            self.accent
        );
        Row { above, html }
    }

    /// Rows one under another, as a table of their own.
    fn column(&self, rows: Vec<Row>, align: &str) -> String {
        let font = self.font(self.design.style.size.text());
        let side = if align == "left" {
            String::new()
        } else {
            format!(" align=\"{align}\"")
        };
        let rows: String = rows
            .into_iter()
            .map(|Row { above, html }| {
                format!("<tr><td{side} style=\"padding-top:{above}px;{font}\">{html}</td></tr>")
            })
            .collect();
        table(&rows)
    }

    /// The banner and the small print, under everything.
    fn below(&self) -> Vec<Row> {
        let banner = self.pictures.banner.as_ref().map(|shown| {
            let banner = self.design.banner.as_ref();
            let alt = banner.map_or("", |b| b.alt.trim());
            let to = banner.and_then(|b| links::anywhere(&b.to));
            Row {
                above: GUTTER,
                html: self.picture(shown, alt, to),
            }
        });
        let lines: Vec<String> = self.design.note.trim().lines().map(escape).collect();
        let (size, line) = self.design.style.size.note();
        let note = (!self.design.note.trim().is_empty()).then(|| Row {
            above: 14,
            html: format!(
                "<span style=\"color:{};font-size:{size}px;line-height:{line}px\">{}</span>",
                color::MUTED,
                lines.join("<br>")
            ),
        });
        banner.into_iter().chain(note).collect()
    }

    /// Pictures, a line between, and the text: in the order `cells` has them.
    fn side_by_side(&self, cells: &[String]) -> String {
        table(&format!("<tr>{}</tr>", cells.concat()))
    }

    /// The accent's bar before a column.
    fn bar(&self, html: &str) -> String {
        format!(
            "<td valign=\"middle\" style=\"border-left:3px solid {};padding-left:{GUTTER}px\">{html}</td>",
            self.accent
        )
    }

    fn body(&self) -> String {
        let gap = match self.design.style.size {
            Size::Small => 6,
            Size::Medium => 8,
            Size::Large => 10,
        };
        let rows = |parts: Vec<Option<Row>>| -> Vec<Row> {
            let mut rows: Vec<Row> = parts.into_iter().flatten().collect();
            if let Some(first) = rows.first_mut() {
                first.above = 0;
            }
            rows
        };
        // As wide as its picture: some mail apps let a picture shrink to nothing beside text.
        let picture_cell = |(html, width): (String, u32), valign: &str| {
            format!(
                "<td valign=\"{valign}\" width=\"{width}\" style=\"padding-right:{GUTTER}px\">{html}</td>"
            )
        };
        match self.design.layout {
            Layout::Classic | Layout::Reversed => {
                let text = rows(vec![
                    self.name(),
                    self.work(),
                    self.reach(gap, "<br>"),
                    self.icons(gap + 2),
                    self.button(gap + 4),
                ]);
                let text = (!text.is_empty()).then(|| self.column(text, "left"));
                let pictures = self.pictures("center");
                match (pictures, text) {
                    (Some(pictures), Some(text)) if self.design.layout == Layout::Classic => {
                        self.side_by_side(&[picture_cell(pictures, "middle"), self.bar(&text)])
                    }
                    (Some((html, width)), Some(text)) => self.side_by_side(&[
                        format!("<td valign=\"middle\" style=\"padding-right:{GUTTER}px\">{text}</td>"),
                        format!(
                            "<td valign=\"middle\" width=\"{width}\" style=\"border-left:3px solid {};padding-left:{GUTTER}px\">{html}</td>",
                            self.accent
                        ),
                    ]),
                    (Some((pictures, _)), None) => pictures,
                    // The bar stands at the text's side with no picture beside it.
                    (None, Some(text)) => self.side_by_side(&[self.bar(&text)]),
                    (None, None) => String::new(),
                }
            }
            Layout::Columns => {
                let who = rows(vec![
                    self.name(),
                    self.work(),
                    self.logo().map(|(html, _)| Row { above: 10, html }),
                ]);
                let how = rows(vec![
                    self.reach(0, "<br>"),
                    self.icons(gap + 2),
                    self.button(gap + 4),
                ]);
                let mut cells = Vec::new();
                if let Some(photo) = self.photo() {
                    cells.push(picture_cell(photo, "top"));
                }
                let both = !who.is_empty() && !how.is_empty();
                if !who.is_empty() {
                    let after = if both { GUTTER + 4 } else { 0 };
                    let who = self.column(who, "left");
                    cells.push(format!(
                        "<td valign=\"top\" style=\"padding-right:{after}px\">{who}</td>"
                    ));
                }
                if !how.is_empty() {
                    let how = self.column(how, "left");
                    cells.push(if both {
                        format!(
                            "<td valign=\"top\" style=\"border-left:1px solid {};padding-left:{}px\">{how}</td>",
                            self.accent,
                            GUTTER + 4
                        )
                    } else {
                        format!("<td valign=\"top\">{how}</td>")
                    });
                }
                if cells.is_empty() {
                    String::new()
                } else {
                    self.side_by_side(&cells)
                }
            }
            Layout::Stacked | Layout::Centered => {
                let centered = self.design.layout == Layout::Centered;
                let align = if centered { "center" } else { "left" };
                let who = [self.name(), self.work()];
                let reach = if centered {
                    self.reach(gap + 2, &self.dot())
                } else {
                    self.reach(gap + 2, "<br>")
                };
                let rest = [reach, self.icons(gap + 4), self.button(gap + 4)];
                // The short line stands between who it is and the rest.
                let between = who.iter().any(Option::is_some) && rest.iter().any(Option::is_some);
                let mut parts = vec![self.photo().map(|(html, _)| Row { above: 0, html })];
                parts.extend(who.into_iter().enumerate().map(|(i, row)| {
                    row.map(|row| Row {
                        above: if i == 0 { 10 } else { row.above },
                        ..row
                    })
                }));
                parts.push(between.then(|| self.rule(gap)));
                parts.extend(rest);
                parts.push(self.logo().map(|(html, _)| Row { above: 14, html }));
                let rows = rows(parts);
                if rows.is_empty() {
                    String::new()
                } else {
                    self.column(rows, align)
                }
            }
            Layout::Compact => {
                let details = &self.design.details;
                let mut first: Vec<String> = self.name().map(|r| r.html).into_iter().collect();
                let work = [&details.title, &details.department, &details.company];
                let work = work.iter().map(|p| p.trim()).filter(|p| !p.is_empty());
                first.extend(work.map(escape));
                let first = (!first.is_empty()).then(|| Row {
                    above: 0,
                    html: first.join(&self.dot()),
                });
                let text = rows(vec![
                    first,
                    self.reach(2, &self.dot()),
                    self.icons(gap),
                    self.button(gap + 2),
                ]);
                let picture = self.photo().or_else(|| self.logo());
                let text = (!text.is_empty()).then(|| self.column(text, "left"));
                match (picture, text) {
                    (Some(picture), Some(text)) => self.side_by_side(&[
                        picture_cell(picture, "middle"),
                        format!("<td valign=\"middle\">{text}</td>"),
                    ]),
                    (Some((picture, _)), None) => format!("<div>{picture}</div>"),
                    (None, Some(text)) => text,
                    (None, None) => String::new(),
                }
            }
        }
    }
}

/// A link's name: the place's, or a website's own.
fn name_of(network: links::Network, to: &str) -> String {
    match network {
        links::Network::Website => {
            let shown = links::shown(to);
            shown.split('/').next().unwrap_or(&shown).to_string()
        }
        network => network.name().to_string(),
    }
}

fn table(rows: &str) -> String {
    format!("<table border=\"0\" cellpadding=\"0\" cellspacing=\"0\"><tbody>{rows}</tbody></table>")
}

/// The signature `design` makes, with its `pictures`. Empty when there is nothing in it.
pub fn render(design: &Design, pictures: &Pictures) -> String {
    let accent = color::parse(&design.style.accent)
        .or_else(|| color::parse(crate::ACCENT))
        .unwrap_or(color::MUTED);
    let maker = Maker {
        design,
        pictures,
        accent,
        ink: color::as_text(accent),
    };
    let body = maker.body();
    let mut below = maker.below();
    if below.is_empty() {
        return body;
    }
    let align = if design.layout == Layout::Centered {
        "center"
    } else {
        "left"
    };
    if body.is_empty() {
        below[0].above = 0;
        return maker.column(below, align);
    }
    let mut rows = vec![Row {
        above: 0,
        html: body,
    }];
    rows.extend(below);
    maker.column(rows, align)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links::Network;
    use crate::{Details, Link, Style};

    fn design() -> Design {
        Design {
            details: Details {
                name: "Mira Solberg".into(),
                title: "Head of Design".into(),
                company: "Fjord & Co".into(),
                phone: "+47 555 01 000".into(),
                email: "mira@example.com".into(),
                website: "www.example.com".into(),
                ..Default::default()
            },
            links: vec![
                Link {
                    network: Network::LinkedIn,
                    to: "mira".into(),
                },
                Link {
                    network: Network::GitHub,
                    to: "not a name".into(),
                },
            ],
            ..Default::default()
        }
    }

    fn shown(src: &str) -> Option<Shown> {
        Some(Shown {
            src: src.into(),
            width: 24,
            height: 24,
        })
    }

    #[test]
    fn every_layout_has_every_detail_and_only_whole_links() {
        for layout in Layout::ALL {
            let design = Design { layout, ..design() };
            let pictures = Pictures {
                photo: shown("photo"),
                logo: shown("logo"),
                icons: vec![shown("linkedin"), None],
                banner: None,
            };
            let html = render(&design, &pictures);
            for part in [
                "Mira Solberg",
                "Head of Design",
                "Fjord &amp; Co",
                "+47 555 01 000",
                "href=\"mailto:mira@example.com\"",
                "href=\"https://www.example.com/\"",
                ">example.com</a>",
                "href=\"https://www.linkedin.com/in/mira\"",
                "alt=\"LinkedIn\"",
                "src=\"photo\"",
            ] {
                assert!(html.contains(part), "{layout:?} lacks {part}: {html}");
            }
            assert!(!html.contains("github"), "{layout:?}: {html}");
            // Two lines have room for one picture.
            assert_eq!(html.contains("src=\"logo\""), layout != Layout::Compact);
            assert_eq!(
                html.matches("<table").count(),
                html.matches("</table>").count()
            );
            assert_eq!(html.matches("<td").count(), html.matches("</td>").count());
        }
    }

    #[test]
    fn what_is_typed_is_text_and_never_html() {
        let mut design = design();
        design.details.name = "<script>\"&".into();
        design.details.website = "example.com/?a=\"><b>".into();
        design.note = "a < b\nc".into();
        let html = render(&design, &Pictures::default());
        assert!(html.contains("&lt;script&gt;\"&amp;"), "{html}");
        assert!(!html.contains("<script"), "{html}");
        assert!(html.contains("a &lt; b<br>c"), "{html}");
        assert!(!html.contains("\"><b>\""), "{html}");
    }

    #[test]
    fn nothing_filled_in_makes_nothing() {
        for layout in Layout::ALL {
            let design = Design {
                layout,
                ..Default::default()
            };
            assert_eq!(render(&design, &Pictures::default()), "");
        }
    }

    #[test]
    fn plain_text_has_no_colour_and_links_read_on_white_and_dark() {
        let mut design = design();
        design.style = Style {
            accent: "#ffe000".into(),
            icons: Icons::Words,
            ..Default::default()
        };
        design.button = Button {
            label: "Book a meeting".into(),
            to: "example.com/book".into(),
        };
        let html = render(&design, &Pictures::default());
        // The bar and the button are the colour itself, with dark words on it.
        assert!(html.contains("3px solid #ffe000"), "{html}");
        assert!(html.contains("bgcolor=\"#ffe000\""), "{html}");
        assert!(html.contains("color:#16151c"), "{html}");
        // The links are a darker one.
        let ink = color::as_text(color::Rgb(0xff, 0xe0, 0));
        assert!(
            html.contains(&format!("color:{ink};text-decoration:none\">LinkedIn")),
            "{html}"
        );
        let name = html.find("Mira Solberg").unwrap();
        let open = html[..name].rfind('<').unwrap();
        assert!(!html[open..name].contains("color"), "{html}");
    }
}
