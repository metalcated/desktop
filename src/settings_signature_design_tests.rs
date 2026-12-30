//! The designer from the keyboard and the screen reader: made, saved, undone, opened again.

use super::*;
use crate::app::a11y_tests::{A11yTree, redraw, screen_reader_on};
use crate::app::app_tests::{OneApp, launched_with, server_with};
use gpui::VisualTestContext;

struct Page {
    _one: OneApp,
    mirador: Entity<Mirador>,
    settings: gpui::WindowHandle<SettingsWindow>,
    cx: VisualTestContext,
}

impl Page {
    /// Composing, with one signature holding `html`.
    fn open(app: &mut gpui::TestAppContext, html: &str) -> Page {
        let (one, _, mirador, cx) = launched_with(app, &[server_with("me@work.example", "w1")]);
        cx.simulate_keystrokes("secondary-,");
        cx.run_until_parked();
        let settings = mirador
            .read_with(cx, |n, _| n.settings_window)
            .expect("the Settings window opens");
        let scx = VisualTestContext::from_window(settings.into(), &cx.cx);
        let mut page = Page {
            _one: one,
            mirador,
            settings,
            cx: scx,
        };
        let html = html.to_string();
        page.with(|s, cx| {
            s.show(Tab::Composing, None, cx);
            // None but this one: a new account starts with a signature of Mirador's.
            s.owner.update(cx, |n, _| n.settings.signatures.clear());
            s.new_signature(cx);
            let id = s.sig_editing(cx).expect("a signature").id;
            s.change_signature(&id, cx, |s| s.html = html);
        });
        page
    }

    fn with<T>(
        &mut self,
        f: impl FnOnce(&mut SettingsWindow, &mut Context<SettingsWindow>) -> T,
    ) -> T {
        let out = self
            .settings
            .update(&mut self.cx, |s, _, cx| f(s, cx))
            .expect("the Settings window is open");
        self.cx.run_until_parked();
        redraw(&mut self.cx);
        out
    }

    fn press(&mut self, id: impl Into<gpui::ElementId>) {
        let focus = self.with(|s, cx| s.stops.handle(id, cx));
        self.cx.update(|window, cx| window.focus(&focus, cx));
        self.cx.run_until_parked();
        self.keys("space");
        let up = gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("space").expect("a key"),
        };
        self.cx
            .update(|window, cx| window.dispatch_event(gpui::PlatformInput::KeyUp(up), cx));
        self.cx.run_until_parked();
        redraw(&mut self.cx);
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    /// `text` typed in the field `id`, in place of what it has.
    fn types(&mut self, id: &str, text: &str) {
        let field = self.with(|s, _| {
            let page = s.sig_design.as_ref().expect("the page is open");
            page.field(id).expect("the field").clone()
        });
        self.fill(&field, text);
    }

    fn fill(&mut self, field: &Entity<TextInput>, text: &str) {
        let focus = field.read_with(&self.cx, |f, cx| f.focus_handle(cx));
        self.cx.update(|window, cx| window.focus(&focus, cx));
        self.keys("secondary-a backspace");
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn design(&mut self) -> Design {
        self.with(|s, _| {
            s.sig_design
                .as_ref()
                .expect("the page is open")
                .design
                .clone()
        })
    }

    fn findings(&mut self) -> Vec<Finding> {
        self.with(|s, _| {
            let page = s.sig_design.as_ref().expect("the page is open");
            page.baked.findings.clone()
        })
    }

    fn is_open(&mut self) -> bool {
        self.with(|s, _| s.sig_design.is_some())
    }

    /// The signatures' HTML as saved.
    fn saved(&mut self) -> Vec<String> {
        self.mirador.read_with(&self.cx, |n, _| {
            n.settings
                .signatures
                .iter()
                .map(|s| s.html.clone())
                .collect()
        })
    }
}

fn picture_file(name: &str, width: u32, height: u32) -> PathBuf {
    let path = crate::folders::cache().expect("a folder").join(name);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
    image::RgbaImage::from_fn(width, height, |x, y| {
        image::Rgba([(x % 200) as u8 + 40, (y % 200) as u8, 120, 255])
    })
    .save(&path)
    .expect("the picture is written");
    path
}

#[test]
fn a_signature_is_designed_saved_and_opened_again_as_it_was() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "");
    page.press("signature-design");
    // It starts from the account.
    assert_eq!(page.design().details.email, "me@work.example");
    page.types("design-name", "Mira Solberg");
    page.types("design-title", "Head of Design");
    page.types("design-website", "example.com");
    page.press(("design-link-add", 0usize));
    // The row's field has the keyboard: a name, or a whole address of another place.
    page.cx.simulate_input("https://github.com/mira");
    page.cx.run_until_parked();
    let design = page.design();
    assert_eq!(design.links.len(), 1);
    assert_eq!(
        design.links[0].network,
        Network::GitHub,
        "told by its address"
    );
    page.press(("design-layout", 4usize));
    assert_eq!(page.design().layout, Layout::Centered);
    assert_eq!(page.findings(), []);
    // Nothing is saved until it is.
    assert_eq!(page.saved(), [""]);
    let design = page.design();
    page.press("design-save");
    assert!(!page.is_open());
    let saved = page.saved();
    assert_eq!(saved.len(), 1, "the same signature");
    for part in [
        "Mira Solberg",
        "Head of Design",
        "https://example.com",
        "https://github.com/mira",
    ] {
        assert!(saved[0].contains(part), "{part} in {}", saved[0]);
    }
    // Its icon is kept, as any signature's picture is.
    let pictures = crate::signature::pictures(&saved[0]);
    assert_eq!(pictures.len(), 1);
    assert!(mirador_core::signature_pictures::load(&pictures[0]).is_some());
    // Opened again: the same design, nothing to save, so Back asks nothing.
    page.press("signature-design");
    assert_eq!(page.design(), design);
    page.keys("escape");
    assert!(!page.is_open());
}

#[test]
fn undo_brings_back_the_signature_and_the_design_from_before() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "<div>Mira, by hand</div>");
    page.press("signature-design");
    page.types("design-name", "First");
    page.press("design-save");
    let first = page.saved();
    page.press("sig-ai-undo");
    assert_eq!(page.saved(), ["<div>Mira, by hand</div>"]);
    // Designed twice: Undo goes back to the first one, which opens as it was.
    page.press("signature-design");
    page.types("design-name", "First");
    page.press("design-save");
    assert_eq!(page.saved(), first);
    page.press("signature-design");
    page.types("design-name", "Second");
    page.press("design-save");
    assert!(page.saved()[0].contains("Second"));
    page.press("sig-ai-undo");
    assert_eq!(page.saved(), first);
    page.press("signature-design");
    let (name, as_made) = page.with(|s, _| {
        let page = s.sig_design.as_ref().expect("the page is open");
        (
            page.design.details.name.clone(),
            page.replaces == Replaces::Nothing,
        )
    });
    assert_eq!((name.as_str(), as_made), ("First", true));
}

#[test]
fn leaving_with_changes_asks_first_and_escape_stays() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "<div>Mira</div>");
    page.press("signature-design");
    page.types("design-name", "Mira Solberg");
    page.keys("escape");
    let asking =
        |page: &mut Page| page.with(|s, _| s.sig_design.as_ref().is_some_and(|page| page.leaving));
    assert!(asking(&mut page));
    // Escape is Cancel: back to the page, its changes there.
    page.keys("escape");
    assert!(!asking(&mut page) && page.is_open());
    assert_eq!(page.design().details.name, "Mira Solberg");
    page.press("settings-back");
    assert!(asking(&mut page));
    page.keys("enter");
    assert!(!page.is_open());
    assert_eq!(page.saved(), ["<div>Mira</div>"]);
}

#[test]
fn another_section_keeps_unsaved_changes_and_so_does_closing_the_window() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "");
    page.press("signature-design");
    // Untouched, it closes with the section.
    page.with(|s, cx| s.show(Tab::General, None, cx));
    assert!(!page.is_open());
    page.with(|s, cx| s.show(Tab::Composing, None, cx));
    page.press("signature-design");
    page.types("design-name", "Mira Solberg");
    page.with(|s, cx| s.show(Tab::General, None, cx));
    // Escape closes the window from a section, and asks nothing about a page out of sight.
    assert!(!page.with(|s, cx| s.page_back(cx)));
    page.with(|s, cx| s.show(Tab::Composing, None, cx));
    assert_eq!(page.design().details.name, "Mira Solberg");
    let id = page.with(|s, cx| s.sig_editing(cx).map(|s| s.id));
    page.with(|s, _| s.design_window_closed());
    assert!(!page.is_open());
    page.press("signature-design");
    let (name, changed, of) = page.with(|s, _| {
        let page = s.sig_design.as_ref().expect("the page is open");
        let name = page.design.details.name.clone();
        (name, page.changed(), page.signature.clone())
    });
    assert_eq!((name.as_str(), changed, of), ("Mira Solberg", true, id));
}

#[test]
fn a_signature_edited_by_hand_says_so_before_it_is_replaced() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "");
    page.press("signature-design");
    page.types("design-name", "Mira");
    page.press("design-save");
    page.with(|s, cx| {
        let id = s.sig_editing(cx).expect("a signature").id;
        s.change_signature(&id, cx, |s| s.html.push_str("<div>P.S.</div>"));
    });
    page.press("signature-design");
    let replaces = page.with(|s, _| {
        let page = s.sig_design.as_ref().expect("the page is open");
        page.replaces == Replaces::Edits && page.design.details.name == "Mira"
    });
    assert!(replaces);
}

#[test]
fn a_new_signature_is_made_when_it_is_saved_and_not_before() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "<div>Mira</div>");
    page.with(|s, cx| s.pick_signature(SigPick::Nothing, cx));
    page.press("signature-design");
    page.types("design-name", "Mira Solberg");
    assert_eq!(page.saved().len(), 1);
    page.press("design-save");
    let saved = page.saved();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0], "<div>Mira</div>");
    assert!(saved[1].contains("Mira Solberg"));
    // It is the one shown, and there is none before it to undo to.
    let (html, undo) = page.with(|s, cx| {
        let shown = s.sig_editing(cx).expect("a signature");
        (shown.html, s.sig_ai_can_undo(&shown.id))
    });
    assert_eq!((html, undo), (saved[1].clone(), false));
}

#[test]
fn pictures_are_chosen_placed_and_taken_out() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "");
    page.press("signature-design");
    let photo = picture_file("photo.png", 400, 800);
    page.with(|s, cx| s.design_picture(Slot::Photo, photo, cx));
    let placed = |page: &mut Page| {
        let photo = page.design().photo.expect("a photo");
        (photo.x, photo.y, photo.zoom)
    };
    assert_eq!(placed(&mut page), (0.5, 0.3, 1.));
    // Under the arrows, the part shown moves down; nothing to see at the sides, until
    // zoomed in.
    let focus = page.with(|s, cx| s.stops.handle("design-photo-place", cx));
    page.cx.update(|window, cx| window.focus(&focus, cx));
    page.keys("down right");
    let (x, y, _) = placed(&mut page);
    assert!(x == 0.5 && y > 0.3, "{x} {y}");
    let focus = page.with(|s, cx| s.stops.handle("design-photo-zoom", cx));
    page.cx.update(|window, cx| window.focus(&focus, cx));
    page.keys("right right");
    assert_eq!(placed(&mut page).2, 1.5);
    let banner = picture_file("banner.png", 900, 300);
    page.with(|s, cx| s.design_picture(Slot::Banner, banner, cx));
    assert_eq!(page.findings(), [Finding::BannerAlt]);
    page.types("design-banner-alt", "Meet us in Oslo");
    assert_eq!(page.findings(), []);
    page.press("design-photo-remove");
    page.press("design-banner-remove");
    let design = page.design();
    assert!(design.photo.is_none() && design.banner.is_none());
    // A file that is no picture says why, and changes nothing.
    let text = crate::folders::cache().expect("a folder").join("notes.txt");
    std::fs::write(&text, "not a picture").expect("the file is written");
    page.with(|s, cx| s.design_picture(Slot::Logo, text, cx));
    let refused = page.with(|s, _| {
        let page = s.sig_design.as_ref().expect("the page is open");
        page.refused.clone()
    });
    let why = t!("settings-signature-picture-not-picture");
    assert_eq!(refused, Some((Slot::Logo, why)));
}

#[test]
fn links_are_moved_and_taken_out_and_seven_are_the_most() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "");
    page.press("signature-design");
    for place in 0..9usize {
        page.press(("design-link-add", place));
    }
    let places = |page: &mut Page| -> Vec<Network> {
        page.design().links.iter().map(|l| l.network).collect()
    };
    assert_eq!(places(&mut page), Network::ALL[..MAX_LINKS]);
    page.press(("design-link-up", 2usize));
    page.press(("design-link-remove", 0usize));
    let now = places(&mut page);
    assert_eq!(now[..2], [Network::ALL[2], Network::ALL[1]]);
    assert_eq!(now.len(), MAX_LINKS - 1);
    // Nothing typed is nothing wrong; what leads nowhere is, and says so.
    assert_eq!(page.findings(), []);
    let field = page.with(|s, _| {
        let page = s.sig_design.as_ref().expect("the page is open");
        page.rows[1].input.clone()
    });
    page.fill(&field, "two words");
    assert_eq!(page.findings(), [Finding::Link(1)]);
}

#[test]
fn an_accent_is_picked_typed_and_taken_from_the_logo() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "");
    page.press("signature-design");
    page.types(HEX, "#0a7");
    assert_eq!(page.design().style.accent, "#00aa77");
    // Half typed, the last colour stays.
    page.types(HEX, "#12");
    assert_eq!(page.design().style.accent, "#00aa77");
    let logo = crate::folders::cache().expect("a folder").join("logo.png");
    image::RgbaImage::from_fn(300, 100, |x, _| match x {
        0..200 => image::Rgba([200, 30, 60, 255]),
        _ => image::Rgba([90, 90, 90, 255]),
    })
    .save(&logo)
    .expect("the logo is written");
    page.with(|s, cx| s.design_picture(Slot::Logo, logo, cx));
    let focus = page.with(|s, cx| s.stops.handle("design-accents", cx));
    page.cx.update(|window, cx| window.focus(&focus, cx));
    page.keys("right");
    let accent = page.design().style.accent;
    assert_eq!(accent, "#c81e3c", "the logo's red comes first");
    let field = page.with(|s, cx| {
        let page = s.sig_design.as_ref().expect("the page is open");
        page.field(HEX).expect("the field").read(cx).text()
    });
    assert_eq!(field, accent);
}

#[test]
fn a_signature_there_already_gives_its_links_and_not_miradors() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(
        &mut app,
        "<div>Mira<br>+1 555 010 0100<br><a href=\"https://github.com/mira\">GitHub</a><br>\
         Sent with <a href=\"https://github.com/metalcated/mirador-desktop\">Mirador</a></div>",
    );
    page.press("signature-design");
    let design = page.design();
    assert_eq!(design.details.phone, "+1 555 010 0100");
    assert_eq!(design.details.website, "");
    assert_eq!(design.links.len(), 1);
    assert_eq!(design.links[0].network, Network::GitHub);
}

#[test]
fn a_backup_brings_the_design_back_with_its_signature() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "");
    page.press("signature-design");
    page.types("design-name", "Mira Solberg");
    page.press("design-save");
    let made = page.saved();
    let bytes = page.mirador.read_with(&page.cx, |n, _| {
        n.backup_file(&Default::default()).expect("a backup")
    });
    let backup = mirador_core::backup::Backup::read(&bytes).expect("a backup");
    // Another one saved over it since.
    page.press("signature-design");
    page.types("design-name", "Someone Else");
    page.press("design-save");
    let mirador = page.mirador.clone();
    page.with(|_, cx| mirador.update(cx, |n, cx| n.import_backup(&backup, cx)));
    assert_eq!(page.saved(), made);
    page.press("signature-design");
    assert_eq!(page.design().details.name, "Mira Solberg");
}

#[test]
fn a_screen_reader_is_told_what_each_part_of_the_page_is() {
    let mut app = gpui::TestAppContext::single();
    let mut page = Page::open(&mut app, "");
    screen_reader_on(&mut page.cx);
    let tree = A11yTree::of(&mut page.cx);
    let open = tree.expect("Button", &t!("settings-signature-design-open"));
    assert_eq!(
        open.description(),
        Some(t!("settings-signature-design-detail").as_ref())
    );
    page.press("signature-design");
    let logo = picture_file("logo.png", 300, 100);
    page.with(|s, cx| s.design_picture(Slot::Logo, logo, cx));
    let photo = picture_file("face.png", 300, 300);
    page.with(|s, cx| s.design_picture(Slot::Photo, photo, cx));
    page.press(("design-link-add", 2usize));
    page.types("design-email", "mira@");
    redraw(&mut page.cx);
    let tree = A11yTree::of(&mut page.cx);
    tree.expect("Heading", &t!("settings-signature-design"));
    tree.expect("Button", &t!("settings-signature-design-save"));
    for (_, label, _) in DETAILS {
        tree.expect("TextInput", &crate::i18n::lookup(label, None));
    }
    let github = t!("settings-signature-design-link-a11y", place = "GitHub");
    tree.expect("TextInput", &github);
    let add = t!("settings-signature-design-add-link", place = "LinkedIn");
    tree.expect("Button", &add);
    let remove = t!("settings-signature-design-remove", what = "GitHub");
    tree.expect("Button", &remove);
    let classic = tree.expect("RadioButton", &t!("settings-signature-design-classic"));
    assert_eq!(classic.selected(), Some(true));
    let zoom = tree.expect("Slider", &t!("settings-signature-design-zoom"));
    assert_eq!(zoom.numeric_value(), Some(100.));
    tree.expect("Group", &t!("settings-signature-design-place-a11y"));
    tree.expect("Switch", &t!("settings-signature-design-letters"));
    // What is wrong is said where it is, and counted under the preview.
    tree.expect("Status", &t!("settings-signature-design-bad-email"));
    tree.expect(
        "Status",
        &t!("settings-signature-design-findings", count = 1i64),
    );
    // Every button has a name.
    for button in tree.with_role("Button") {
        assert!(
            button.label().is_some_and(|l| !l.trim().is_empty()),
            "{:?} has no name",
            button.element_id()
        );
    }
}
