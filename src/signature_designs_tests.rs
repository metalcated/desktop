//! A design made into a signature: that the engine keeps it exactly as it was made, and
//! that a design finds its signature again.

use super::*;
use mirador_signature::links::Network;
use mirador_signature::{Banner, Button, Font, Ground, Layout, Link, Logo, Photo, Shape, Size};

fn png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let picture = image::RgbaImage::from_fn(width, height, |x, y| {
        // An edge of its own, so nothing is cut off, and something to see in it.
        let [r, g, b, a] = color;
        image::Rgba(match (x + y) % 40 {
            0..20 => [r, g, b, a],
            _ => [b, r, g, a],
        })
    });
    let mut out = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("a picture is written");
    out.into_inner()
}

/// A design with everything a design can have.
pub(crate) fn everything() -> Design {
    let link = |network, to: &str| Link {
        network,
        to: to.into(),
    };
    let mut design = Design {
        links: vec![
            link(Network::LinkedIn, "linkedin.com/in/mira"),
            link(Network::GitHub, "@mira"),
            link(Network::WhatsApp, "+1 555 010 0100"),
            link(Network::Website, "example.com/a?b=1&c=2"),
        ],
        button: Button {
            label: "Book a \"meeting\" & more".into(),
            to: "example.com/book".into(),
        },
        note: "This message is for the person it was sent to.\nExample AS <registered>".into(),
        photo: Some(Photo {
            source: picture::photo_source(&png(300, 400, [200, 120, 90, 255])).unwrap(),
            ..Default::default()
        }),
        logo: Some(Logo {
            source: picture::logo_source(&png(400, 120, [30, 90, 200, 255])).unwrap(),
            ..Default::default()
        }),
        banner: Some(Banner {
            source: picture::logo_source(&png(900, 280, [20, 140, 90, 255])).unwrap(),
            to: "example.com/event".into(),
            alt: "Meet us in Oslo & Bergen".into(),
        }),
        ..Default::default()
    };
    let details = &mut design.details;
    details.name = "Mira O'Hara <Solberg>".into();
    details.pronouns = "she/her".into();
    details.title = "Head of Design & Research".into();
    details.department = "Product".into();
    details.company = "Example AS".into();
    details.phone = "+1 (555) 010-0100".into();
    details.mobile = "+1 555 010 0101".into();
    details.email = "mira@example.com".into();
    details.website = "example.com".into();
    details.address = "1 Example Street, 0150 Oslo".into();
    design.tidy()
}

/// What `render` writes for `design`, before the engine cleans it.
fn as_written(design: &Design, baked: &Baked) -> String {
    let shown = |part: &Option<Arc<Part>>| part.as_ref().map(|p| p.shown());
    render(
        design,
        &Pictures {
            photo: shown(&baked.photo),
            logo: shown(&baked.logo),
            banner: shown(&baked.banner),
            icons: baked.icons.iter().map(shown).collect(),
        },
    )
}

/// Every layout, and with it each of the other choices at least once.
fn every_look(design: &Design) -> Vec<Design> {
    let mut looks = Vec::new();
    for (i, layout) in Layout::ALL.into_iter().enumerate() {
        for icons in Icons::ALL {
            let mut design = design.clone();
            design.layout = layout;
            design.style.icons = icons;
            design.style.font = Font::ALL[(i + icons as usize) % Font::ALL.len()];
            design.style.size = Size::ALL[i % 3];
            design.style.letters = i % 2 == 0;
            if let Some(photo) = &mut design.photo {
                photo.shape = Shape::ALL[i % 3];
                photo.size = Size::ALL[(i + 1) % 3];
            }
            if let Some(logo) = &mut design.logo {
                logo.ground = Ground::ALL[i % 3];
                logo.size = Size::ALL[(i + 2) % 3];
            }
            looks.push(design);
        }
    }
    looks
}

#[test]
fn the_engine_keeps_every_signature_exactly_as_it_was_made() {
    let made = Made::default();
    let full = everything();
    let mut bare = Design::default();
    bare.details.name = "Mira".into();
    for design in every_look(&full).into_iter().chain(every_look(&bare)) {
        let baked = bake(&design, &made);
        let written = as_written(&design, &baked);
        let at = baked
            .html
            .bytes()
            .zip(written.bytes())
            .position(|(a, b)| a != b);
        let differs = at.map(|at| &written[at.saturating_sub(60)..written.len().min(at + 60)]);
        assert!(
            baked.html == written,
            "{:?} {:?}: {differs:?}",
            design.layout,
            design.style
        );
        // Nothing to put right, but that much beside each other is wide.
        let fine = |f: &Finding| *f == Finding::WideOnPhones;
        assert!(baked.findings.iter().all(fine), "{:?}", baked.findings);
    }
}

#[test]
fn a_signature_with_the_longest_of_everything_is_kept_whole() {
    let made = Made::default();
    let mut design = everything();
    let long = |n: usize| "Wide & <long> ".repeat(n / 14 + 1)[..n].to_string();
    let details = &mut design.details;
    for detail in [
        &mut details.name,
        &mut details.pronouns,
        &mut details.title,
        &mut details.department,
        &mut details.company,
        &mut details.phone,
        &mut details.mobile,
        &mut details.address,
    ] {
        *detail = long(mirador_signature::MAX_DETAIL);
    }
    let path = "a".repeat(mirador_signature::MAX_ADDRESS - 40);
    details.website = format!("example.com/{}", "a".repeat(100));
    design.button.label = long(mirador_signature::MAX_DETAIL);
    design.button.to = format!("example.com/{path}");
    design.note = long(mirador_signature::MAX_NOTE - 8) + "the end.";
    design.links = (0..mirador_signature::MAX_LINKS)
        .map(|n| Link {
            network: Network::Website,
            to: format!("example.com/{n}/{path}"),
        })
        .collect();
    for design in every_look(&design) {
        let baked = bake(&design, &made);
        assert!(baked.html == as_written(&design, &baked));
        assert!(baked.html.contains("the end."), "{}", baked.html.len());
    }
}

#[test]
fn a_signature_reads_as_text_line_by_line() {
    let baked = bake(&everything(), &Made::default());
    let text = crate::signature::to_text(&baked.html);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    for line in [
        "Mira O'Hara <Solberg> (she/her)",
        "1 Example Street, 0150 Oslo",
    ] {
        assert!(lines.contains(&line), "{line} in\n{text}");
    }
    // A photo beside the name says nothing the name doesn't.
    assert_eq!(text.matches("Mira").count(), 1, "{text}");
    assert!(text.contains("mira@example.com"), "{text}");
    assert!(text.contains("https://linkedin.com/in/mira"), "{text}");
}

#[test]
fn the_preview_shows_every_picture_before_any_is_kept() {
    let baked = bake(&everything(), &Made::default());
    let shown = baked.for_display();
    // Photo, logo, banner and four icons.
    assert_eq!(shown.matches("src=\"data:image/").count(), 7, "{shown}");
    assert!(!shown.contains("mirador-image"), "no placeholder");
    assert!(!shown.contains("mirador-sig:"), "nothing left to look up");
}

#[test]
fn a_change_of_text_makes_no_picture_again() {
    let made = Made::default();
    let mut design = everything();
    let before = bake(&design, &made);
    design.details.name = "Mira Solberg".into();
    let after = bake(&design, &made);
    let same = |a: &Option<Arc<Part>>, b: &Option<Arc<Part>>| {
        Arc::ptr_eq(a.as_ref().unwrap(), b.as_ref().unwrap())
    };
    assert!(same(&before.photo, &after.photo) && same(&before.banner, &after.banner));
    design.photo.as_mut().unwrap().zoom = 2.;
    assert!(!same(&before.photo, &bake(&design, &made).photo));
}

#[test]
fn an_empty_design_makes_nothing() {
    assert_eq!(bake(&Design::default(), &Made::default()).html, "");
}

fn named(name: &str) -> Design {
    let mut design = Design::default();
    design.details.name = name.into();
    design
}

#[test]
fn a_design_is_found_by_its_signature_and_says_when_that_was_edited() {
    let mut designs = Designs::default();
    assert_eq!(designs.keep("a", "<b>A</b>", named("A")), None);
    assert_eq!(designs.of("a", "<b>A</b>"), Some((&named("A"), true)));
    assert_eq!(designs.of("a", "<b>A!</b>"), Some((&named("A"), false)));
    assert_eq!(designs.of("b", "<b>A</b>"), None);
    // Saved again, one stays, and what it replaced can be put back.
    let before = designs.keep("a", "<b>B</b>", named("B"));
    assert_eq!(designs.designs.len(), 1);
    designs.put("a", before);
    assert_eq!(designs.of("a", "<b>A</b>"), Some((&named("A"), true)));
    designs.put("a", None);
    assert_eq!(designs, Designs::default());
}

fn signatures(list: &[(&str, &str)]) -> Vec<(String, String)> {
    let own = |(id, html): &(&str, &str)| (id.to_string(), html.to_string());
    list.iter().map(own).collect()
}

#[test]
fn a_backups_designs_find_their_signatures_by_what_they_made() {
    let mut here = Designs::default();
    here.keep("a", "<b>A</b>", named("A"));
    here.keep("b", "<b>B</b>", named("B"));
    // B was edited by hand since: its design no longer says what it is.
    let file = here.for_backup(&signatures(&[("a", "<b>A</b>"), ("b", "<i>B</i>")]));
    assert_eq!(file.designs.len(), 1);
    // On another computer the signature has another id.
    let mut there = Designs::default();
    there.restore(
        file,
        &signatures(&[("new", "<b>A</b>"), ("own", "<p>C</p>")]),
    );
    assert_eq!(there.of("new", "<b>A</b>"), Some((&named("A"), true)));
    assert_eq!(there.designs.len(), 1);
}

#[test]
fn a_backup_leaves_out_the_designs_it_has_no_room_for() {
    let mut designs = Designs::default();
    let mut large = named("Large");
    large.photo = Some(Photo {
        source: vec![7; BACKUP_AT_MOST],
        ..Default::default()
    });
    designs.keep("large", "<b>L</b>", large);
    designs.keep("small", "<b>S</b>", named("Small"));
    let file = designs.for_backup(&signatures(&[("large", "<b>L</b>"), ("small", "<b>S</b>")]));
    assert_eq!(file.designs.len(), 1);
    assert_eq!(file.designs[0].signature, "small");
}

#[test]
fn the_file_reads_back_without_the_designs_it_cannot_read() {
    let mut designs = Designs::default();
    designs.keep("a", "<b>A</b>", everything());
    let path = std::env::temp_dir().join(format!("mirador-designs-{}.json", std::process::id()));
    let mut json = serde_json::to_value(&designs).unwrap();
    json["designs"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "signature": "b", "made": "", "design": {"layout": "spiral"}
        }));
    std::fs::write(&path, json.to_string()).unwrap();
    let read = load(&path);
    std::fs::remove_file(&path).ok();
    assert_eq!(read, designs);
    assert_eq!(load(&path), Designs::default(), "no file: none");
}

#[test]
fn a_design_left_unsaved_is_there_once_for_its_signature() {
    let left = |id: Option<&str>| Left {
        signature: id.map(str::to_string),
        account: "one".into(),
        design: named("Mira"),
    };
    leave(left(Some("a")));
    assert_eq!(take_left(Some("b"), "one"), None);
    assert_eq!(take_left(None, "one"), None);
    assert_eq!(take_left(Some("a"), "one"), Some(named("Mira")));
    assert_eq!(take_left(Some("a"), "one"), None);
    // A new signature's goes by its account.
    leave(left(None));
    assert_eq!(take_left(None, "two"), None);
    assert_eq!(take_left(None, "one"), Some(named("Mira")));
}
