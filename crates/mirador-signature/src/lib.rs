//! The signature designer, without any UI: what a person fills in (`Design`), and the
//! signature it makes (`html::render`).
//!
//! A signature from here looks the same wherever it is read because it only uses what every
//! mail app draws: tables for the layout (Outlook on Windows lays mail out with Word, which
//! knows no other columns), styles on the elements themselves, fonts every computer has,
//! sizes in pixels, and pictures cut to their shape beforehand (`picture`), as Outlook
//! rounds no corners. Plain text has no colour of its own, so it turns white where mail is
//! read on dark; colours are brought to where they read on white and on dark (`color`).
//!
//! What is written is what the engine keeps of a signature (`mirador_core::signature::clean`
//! changes nothing in it: the app's tests check that), and `check` says what would not look
//! right before it is sent.

pub mod check;
pub mod color;
pub mod html;
pub mod links;
pub mod picture;
pub mod read;

use links::Network;
use serde::{Deserialize, Serialize};

/// The most links with an icon. With a photo, a logo and a banner that is ten pictures,
/// the most a settings backup carries for a signature.
pub const MAX_LINKS: usize = 7;
/// The longest a detail may be, and the small print, in characters. Together they stay
/// under the engine's limit for a signature.
pub const MAX_DETAIL: usize = 120;
pub const MAX_NOTE: usize = 700;
/// The longest an address (a link) may be.
pub const MAX_ADDRESS: usize = 300;

/// Everything a designed signature is made from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Design {
    pub layout: Layout,
    pub details: Details,
    pub links: Vec<Link>,
    pub button: Button,
    /// Small print under everything: a legal notice, a line about the company.
    pub note: String,
    pub style: Style,
    pub photo: Option<Photo>,
    pub logo: Option<Logo>,
    pub banner: Option<Banner>,
}

/// Where things go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// The pictures on the left, a bar in the accent colour, the text on the right.
    #[default]
    Classic,
    /// Who you are on the left, how to reach you on the right.
    Columns,
    /// The text on the left, the pictures on the right.
    Reversed,
    /// One thing under another, from the left.
    Stacked,
    /// One thing under another, in the middle.
    Centered,
    /// Two lines.
    Compact,
}

impl Layout {
    pub const ALL: [Layout; 6] = [
        Layout::Classic,
        Layout::Columns,
        Layout::Reversed,
        Layout::Stacked,
        Layout::Centered,
        Layout::Compact,
    ];
}

/// The person's details, each left out where it is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    pub name: String,
    pub pronouns: String,
    pub title: String,
    pub department: String,
    pub company: String,
    pub phone: String,
    pub mobile: String,
    pub email: String,
    pub website: String,
    pub address: String,
}

/// A profile or page, shown as its icon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub network: Network,
    /// As typed: a whole address, or the name used there.
    pub to: String,
}

/// A button: its words and where it goes. Left out unless it has both.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Button {
    pub label: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    /// `#rrggbb`.
    pub accent: String,
    pub font: Font,
    pub size: Size,
    pub icons: Icons,
    /// A letter before each way to reach you (T, M, E, W, A).
    pub letters: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            accent: ACCENT.into(),
            font: Font::default(),
            size: Size::default(),
            icons: Icons::default(),
            letters: false,
        }
    }
}

/// The accent a design starts with.
pub const ACCENT: &str = "#6c4df6";

/// Fonts that are on every computer and phone, each with the one to use where it is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Font {
    #[default]
    Arial,
    Verdana,
    Tahoma,
    Trebuchet,
    Georgia,
    Times,
    Courier,
}

impl Font {
    pub const ALL: [Font; 7] = [
        Font::Arial,
        Font::Verdana,
        Font::Tahoma,
        Font::Trebuchet,
        Font::Georgia,
        Font::Times,
        Font::Courier,
    ];

    /// Its own name, the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Font::Arial => "Arial",
            Font::Verdana => "Verdana",
            Font::Tahoma => "Tahoma",
            Font::Trebuchet => "Trebuchet MS",
            Font::Georgia => "Georgia",
            Font::Times => "Times New Roman",
            Font::Courier => "Courier New",
        }
    }

    pub(crate) fn stack(self) -> &'static str {
        match self {
            Font::Arial => "Arial,Helvetica,sans-serif",
            Font::Verdana => "Verdana,Geneva,sans-serif",
            Font::Tahoma => "Tahoma,Geneva,sans-serif",
            Font::Trebuchet => "'Trebuchet MS',Helvetica,sans-serif",
            Font::Georgia => "Georgia,'Times New Roman',serif",
            Font::Times => "'Times New Roman',Times,serif",
            Font::Courier => "'Courier New',Courier,monospace",
        }
    }

    /// How wide its letters are, beside Arial's.
    pub(crate) fn width(self) -> f32 {
        match self {
            Font::Arial => 1.,
            Font::Verdana => 1.18,
            Font::Tahoma | Font::Trebuchet | Font::Georgia => 1.05,
            Font::Times => 0.94,
            Font::Courier => 1.2,
        }
    }
}

/// How large the text, the icons and the gaps are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

    /// The text's size and line, in pixels.
    pub(crate) fn text(self) -> (u32, u32) {
        match self {
            Size::Small => (12, 18),
            Size::Medium => (13, 20),
            Size::Large => (15, 22),
        }
    }

    /// The name's size and line.
    pub(crate) fn name(self) -> (u32, u32) {
        match self {
            Size::Small => (15, 20),
            Size::Medium => (17, 24),
            Size::Large => (20, 26),
        }
    }

    /// The small print's.
    pub(crate) fn note(self) -> (u32, u32) {
        match self {
            Size::Small => (10, 14),
            Size::Medium => (11, 16),
            Size::Large => (12, 17),
        }
    }

    /// An icon's side.
    pub fn icon(self) -> u32 {
        match self {
            Size::Small => 20,
            Size::Medium => 24,
            Size::Large => 28,
        }
    }
}

/// How the links look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Icons {
    /// Icons in the accent colour.
    #[default]
    Accent,
    /// Icons each in its own colour.
    Brand,
    /// Icons in one grey.
    Gray,
    /// Their names, no pictures.
    Words,
}

impl Icons {
    pub const ALL: [Icons; 4] = [Icons::Accent, Icons::Brand, Icons::Gray, Icons::Words];
}

/// A photo of the person, cut to its shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Photo {
    /// The picture it is cut from (`picture::photo_source`).
    #[serde(with = "as_base64")]
    pub source: Vec<u8>,
    pub shape: Shape,
    pub size: Size,
    /// How far in, from 1 (all of the shorter side) to `MAX_ZOOM`.
    pub zoom: f32,
    /// The part shown, from the left and from the top (0 to 1).
    pub x: f32,
    pub y: f32,
}

/// The furthest a photo is zoomed in.
pub const MAX_ZOOM: f32 = 4.;

impl Default for Photo {
    fn default() -> Self {
        Photo {
            source: Vec::new(),
            shape: Shape::default(),
            size: Size::default(),
            zoom: 1.,
            // Faces are above the middle of a portrait.
            x: 0.5,
            y: 0.3,
        }
    }
}

impl Photo {
    /// The side it is shown at.
    pub fn side(&self) -> u32 {
        match self.size {
            Size::Small => 64,
            Size::Medium => 80,
            Size::Large => 96,
        }
    }

    /// Moves the picture under its frame, as a hand on it would: `by` the frame's own width
    /// and height (1 is all of it), right and down. `size` is the source's
    /// (`picture::dimensions`). It stops at the picture's edges.
    pub fn drag(&mut self, (w, h): (u32, u32), by: (f32, f32)) {
        let side = w.min(h) as f32 / self.zoom.clamp(1., MAX_ZOOM);
        let moved = |at: f32, room: u32, by: f32| {
            let free = room as f32 - side;
            // Nowhere to go: the frame shows all of it this way.
            if free < 1. {
                return at;
            }
            (at - by * side / free).clamp(0., 1.)
        };
        self.x = moved(self.x, w, by.0);
        self.y = moved(self.y, h, by.1);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Round,
    Rounded,
    Square,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Round, Shape::Rounded, Shape::Square];
}

/// The company's logo, its empty edge cut off.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Logo {
    /// `picture::logo_source`.
    #[serde(with = "as_base64")]
    pub source: Vec<u8>,
    pub size: Size,
    pub ground: Ground,
}

/// What a see-through logo stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ground {
    #[default]
    None,
    White,
    Dark,
}

impl Ground {
    pub const ALL: [Ground; 3] = [Ground::None, Ground::White, Ground::Dark];
}

/// A wide picture under the signature: an offer, an event, an award.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Banner {
    /// `picture::logo_source`.
    #[serde(with = "as_base64")]
    pub source: Vec<u8>,
    /// Where a click on it goes.
    pub to: String,
    /// What it says, for whoever can't see it.
    pub alt: String,
}

mod as_base64 {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize as _, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(from)?;
        STANDARD.decode(text).map_err(serde::de::Error::custom)
    }
}

/// One line of text as a signature has it: spaces for line breaks and the like, none at the
/// ends, at most `limit` characters.
fn one_line(text: &str, limit: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let line = words.join(" ");
    let short: String = line.chars().take(limit).collect();
    short.trim_end().to_string()
}

impl Design {
    /// The design held to its limits, whatever file it came from: lines of a sensible
    /// length, no picture that can't be read.
    pub fn tidy(mut self) -> Design {
        let details = &mut self.details;
        for detail in [
            &mut details.name,
            &mut details.pronouns,
            &mut details.title,
            &mut details.department,
            &mut details.company,
            &mut details.phone,
            &mut details.mobile,
            &mut details.email,
            &mut details.website,
            &mut details.address,
            &mut self.button.label,
        ] {
            *detail = one_line(detail, MAX_DETAIL);
        }
        self.links.truncate(MAX_LINKS);
        for link in &mut self.links {
            link.to = one_line(&link.to, MAX_ADDRESS);
        }
        self.button.to = one_line(&self.button.to, MAX_ADDRESS);
        let lines: Vec<String> = self.note.lines().map(|l| one_line(l, MAX_NOTE)).collect();
        self.note = lines.join("\n").trim().chars().take(MAX_NOTE).collect();
        if color::parse(&self.style.accent).is_none() {
            self.style.accent = ACCENT.into();
        }
        if let Some(photo) = &mut self.photo {
            let within = |v: f32, least: f32, most: f32, otherwise: f32| {
                if v.is_finite() {
                    v.clamp(least, most)
                } else {
                    otherwise
                }
            };
            photo.zoom = within(photo.zoom, 1., MAX_ZOOM, 1.);
            photo.x = within(photo.x, 0., 1., 0.5);
            photo.y = within(photo.y, 0., 1., 0.3);
        }
        self.photo = self.photo.filter(|p| picture::readable(&p.source));
        self.logo = self.logo.filter(|l| picture::readable(&l.source));
        self.banner = self.banner.filter(|b| picture::readable(&b.source));
        if let Some(banner) = &mut self.banner {
            banner.to = one_line(&banner.to, MAX_ADDRESS);
            banner.alt = one_line(&banner.alt, MAX_DETAIL);
        }
        self
    }

    /// The most the logo is shown at: width and height. Under a photo beside the text it is
    /// narrower: the face comes first there, and a phone has room for both columns.
    pub fn logo_room(&self) -> (u32, u32) {
        let size = self.logo.as_ref().map(|l| l.size).unwrap_or_default();
        let beside = matches!(self.layout, Layout::Classic | Layout::Reversed);
        match (size, beside && self.photo.is_some()) {
            (Size::Small, true) => (96, 32),
            (Size::Medium, true) => (120, 40),
            (Size::Large, true) => (160, 56),
            (Size::Small, false) => (120, 32),
            (Size::Medium, false) => (160, 44),
            (Size::Large, false) => (220, 64),
        }
    }

    /// Whether it says nowhere whose it is.
    pub fn nameless(&self) -> bool {
        self.details.name.trim().is_empty() && self.details.company.trim().is_empty()
    }

    /// Whether nothing of it would show.
    pub fn is_empty(&self) -> bool {
        let details = &self.details;
        [
            &details.name,
            &details.title,
            &details.department,
            &details.company,
            &details.phone,
            &details.mobile,
            &details.email,
            &details.website,
            &details.address,
            &self.note,
        ]
        .iter()
        .all(|d| d.trim().is_empty())
            && self.photo.is_none()
            && self.logo.is_none()
            && self.banner.is_none()
            && self.links.iter().all(|l| links::address(l).is_none())
            && html::button_to(&self.button).is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_design_from_a_file_is_held_to_its_limits() {
        let long = "word ".repeat(400);
        let design = Design {
            details: Details {
                name: "  Mira\nSolberg ".into(),
                title: long.clone(),
                ..Default::default()
            },
            note: format!("{long}\n\n{long}"),
            style: Style {
                accent: "red;}".into(),
                ..Default::default()
            },
            photo: Some(Photo {
                source: b"not a picture".to_vec(),
                zoom: f32::NAN,
                ..Default::default()
            }),
            links: vec![
                Link {
                    network: Network::GitHub,
                    to: "mira".into()
                };
                40
            ],
            ..Default::default()
        }
        .tidy();
        assert_eq!(design.details.name, "Mira Solberg");
        assert!(design.details.title.chars().count() <= MAX_DETAIL);
        assert!(design.note.chars().count() <= MAX_NOTE);
        assert_eq!(design.style.accent, ACCENT);
        assert_eq!(design.photo, None);
        assert_eq!(design.links.len(), MAX_LINKS);
    }

    #[test]
    fn a_design_reads_back_as_it_was_kept_and_from_a_file_that_lacks_most_of_it() {
        let design = Design {
            layout: Layout::Columns,
            photo: Some(Photo {
                source: vec![1, 2, 3],
                zoom: 1.5,
                ..Default::default()
            }),
            links: vec![Link {
                network: Network::LinkedIn,
                to: "mira".into(),
            }],
            ..Default::default()
        };
        let json = serde_json::to_string(&design).unwrap();
        assert_eq!(serde_json::from_str::<Design>(&json).unwrap(), design);
        let little: Design = serde_json::from_str(r#"{"details":{"name":"Mira"}}"#).unwrap();
        assert_eq!(little.details.name, "Mira");
        assert_eq!(little.style, Style::default());
    }

    #[test]
    fn a_photo_follows_the_hand_and_stops_at_its_edges() {
        let mut photo = Photo {
            x: 0.5,
            y: 0.5,
            ..Default::default()
        };
        // Twice as wide as high: only the width has room, and all of it is one frame.
        photo.drag((200, 100), (0.25, 0.25));
        assert_eq!((photo.x, photo.y), (0.25, 0.5));
        photo.drag((200, 100), (3., 0.));
        assert_eq!(photo.x, 0.);
        // Zoomed in, there is room both ways.
        photo.zoom = 2.;
        photo.drag((200, 100), (0., -0.5));
        assert_eq!(photo.y, 1.);
    }

    #[test]
    fn a_design_with_nothing_to_show_is_empty() {
        let mut design = Design::default();
        design.links.push(Link {
            network: Network::X,
            to: " ".into(),
        });
        design.button.label = "Book a meeting".into();
        assert!(design.is_empty());
        design.details.phone = "+1 555 0100".into();
        assert!(!design.is_empty());
    }
}
