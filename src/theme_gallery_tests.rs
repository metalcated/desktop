//! The themes offered on https://metalcated.dev/mirador/themes, which that page reads from
//! `docs/themes.json` on `main`: each one pastes, can be read and says whose colours it has.
//! The page takes the same file only as a whole, so one bad theme would hold back the rest.

use std::collections::HashSet;

use serde_json::{Map, Value};

use super::*;
use crate::theme::{TEXT_CONTRAST, contrast, custom_from, hex_color, mixed};

/// The colours of a side, all of them asked for here (Paste itself fills in what is left out).
const ROLES: [&str; 8] = [
    "background",
    "text",
    "sidebar",
    "sidebar_text",
    "accent",
    "alert",
    "star",
    "done",
];
/// What else a theme may say.
const WORDS: [&str; 5] = ["id", "name", "about", "by", "palette"];
/// The least an accent stands out from the background, as the app's own sets do.
const ACCENT_CONTRAST: f32 = 3.0;

fn gallery() -> Vec<Map<String, Value>> {
    let file: Value = serde_json::from_str(include_str!("../docs/themes.json")).expect("JSON");
    let themes = file["themes"].as_array().expect("a list of themes");
    let themes: Vec<_> = themes
        .iter()
        .map(|theme| theme.as_object().expect("a theme").clone())
        .collect();
    assert!(!themes.is_empty() && themes.len() <= 200);
    themes
}

fn word<'a>(theme: &'a Map<String, Value>, key: &str) -> &'a str {
    theme.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// A theme as the page's Copy button gives it.
fn copied(theme: &Map<String, Value>) -> CustomColors {
    let file: Map<_, _> = ["name", "light", "dark"]
        .into_iter()
        .map(|key| (key.to_string(), theme[key].clone()))
        .collect();
    let pasted = read(&Value::Object(file).to_string()).expect("a theme that pastes");
    assert_eq!(pasted.name.as_deref(), Some(word(theme, "name")));
    pasted.colors
}

#[test]
fn every_theme_in_the_gallery_is_whole_and_named_once() {
    let mut seen = HashSet::new();
    for theme in gallery() {
        let id = word(&theme, "id");
        assert!(
            !id.is_empty()
                && id.len() <= MOST_SHOWN
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "{id:?}: small letters, digits and dashes only"
        );
        let (name, about) = (word(&theme, "name"), word(&theme, "about"));
        assert!(seen.insert(id.to_string()), "{id}: the id is taken");
        assert!(
            seen.insert(format!("name {}", name.to_lowercase())),
            "{id}: the name {name} is taken"
        );
        assert!(!name.is_empty() && shown(name) == name, "{id}: the name");
        assert!(
            !about.is_empty()
                && about.chars().count() <= 120
                && !about.chars().any(char::is_control),
            "{id}: one sentence of up to 120 characters about it"
        );
        for key in theme.keys() {
            assert!(
                WORDS.contains(&key.as_str())
                    || ["in_app", "light", "dark"].contains(&key.as_str()),
                "{id}: {key} is nothing the page knows"
            );
        }
        for side in ["light", "dark"] {
            let colors = theme
                .get(side)
                .and_then(Value::as_object)
                .unwrap_or_else(|| panic!("{id}: {side} is missing"));
            assert_eq!(colors.len(), ROLES.len(), "{id}: {side} has eight colours");
            for role in ROLES {
                let color = colors.get(role).and_then(Value::as_str).unwrap_or_default();
                assert!(
                    color.starts_with('#') && hex(color).as_deref() == Some(color),
                    "{id}: {side}.{role} is {color:?}, not a colour like #6e5cf6"
                );
            }
        }
        copied(&theme);
    }
}

#[test]
fn every_theme_in_the_gallery_can_be_read() {
    let mut hard = Vec::new();
    // The app's own sets are held to it by their own tests, on every surface.
    for theme in gallery().iter().filter(|t| !t.contains_key("in_app")) {
        for side in ["light", "dark"] {
            let color = |role: &str| {
                hex_color(theme[side][role].as_str().unwrap_or_default()).expect("a colour")
            };
            for (ink, ground, least) in [
                ("text", "background", TEXT_CONTRAST),
                ("sidebar_text", "sidebar", TEXT_CONTRAST),
                ("accent", "background", ACCENT_CONTRAST),
            ] {
                // An email's own words are drawn a step toward the ground (`text_levels`).
                let (ink_as_drawn, ground_color) = match ink {
                    "accent" => (color(ink), color(ground)),
                    _ => (mixed(color(ground), color(ink), 0.8), color(ground)),
                };
                let ratio = contrast(ink_as_drawn, ground_color);
                if ratio < least {
                    hard.push(format!(
                        "{} {side}: {ink} on {ground} is {ratio:.2} as mail is drawn, not {least}",
                        word(theme, "id")
                    ));
                }
            }
        }
    }
    assert!(hard.is_empty(), "hard to read:\n{}", hard.join("\n"));
}

#[test]
fn the_gallery_shows_the_apps_own_sets_as_they_are() {
    let themes = gallery();
    let own: Vec<_> = themes.iter().filter(|t| t.contains_key("in_app")).collect();
    let presets: Vec<_> = ThemeColors::ALL
        .into_iter()
        .filter(|preset| *preset != ThemeColors::Custom)
        .collect();
    assert_eq!(own.len(), presets.len());
    for preset in presets {
        let theme = own
            .iter()
            .find(|theme| word(theme, "name") == preset.name())
            .unwrap_or_else(|| panic!("{} is missing", preset.name()));
        assert_eq!(theme["in_app"], Value::Bool(true));
        let (shown, app) = (copied(theme), custom_from(preset));
        for (shown, app) in [(shown.light, app.light), (shown.dark, app.dark)] {
            let colors = |side: &CustomPalette| {
                [
                    &side.background,
                    &side.text,
                    &side.sidebar,
                    &side.sidebar_text,
                    &side.accent,
                    &side.alert,
                    &side.star,
                    &side.done,
                ]
                .map(String::clone)
            };
            assert_eq!(colors(&shown), colors(&app), "{}", preset.name());
        }
    }
}

#[test]
fn a_palette_by_someone_else_is_credited_with_its_license() {
    let licenses = include_str!("../docs/theme-licenses.md");
    for theme in gallery() {
        let id = word(&theme, "id");
        if let Some(palette) = theme.get("palette") {
            let palette = palette.as_object().expect("who made the palette");
            assert_eq!(palette.len(), 3, "{id}: by, url and license");
            assert!(!word(palette, "by").is_empty(), "{id}: who made it");
            assert!(word(palette, "url").starts_with("https://"), "{id}: a link");
            assert_eq!(word(palette, "license"), "MIT", "{id}: the license");
            let heading = format!("## {}\n", word(&theme, "name"));
            assert!(
                licenses.contains(&heading) && licenses.contains(word(palette, "url")),
                "{id}: its license belongs in docs/theme-licenses.md"
            );
        }
        if let Some(by) = theme.get("by") {
            let by = by.as_str().unwrap_or_default();
            assert!(
                (1..=39).contains(&by.len())
                    && by.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
                "{id}: `by` is a GitHub username"
            );
        }
    }
}
