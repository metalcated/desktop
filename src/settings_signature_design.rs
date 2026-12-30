//! Settings › Composing › Design signature: a page that makes a signature from what is
//! filled in (details, links, a photo, a logo, a banner), in a layout and a look picked
//! from pictures, with the signature itself over the page as it changes: on white or on
//! dark, as wide as a computer's window or a phone's.
//!
//! What it makes is `mirador_signature`'s; `signature_designs.rs` makes it a signature of
//! the app's and keeps what it was made from, so it opens here again. Nothing is saved
//! until Save signature, and Undo then brings the one before back. What would not look
//! right (a link that leads nowhere, a logo that melts into a dark page) is said beside it.
//!
//! The Preview is the signature editor's web view (`SettingsWindow::sync_signature_editor`):
//! exactly what a message shows.

use super::settings_signature_ai::SigAiMemory;
use super::*;
use crate::signature_designs::{self as designs, Baked, Left, Made};
use gpui::Role;
use mirador_signature::check::Finding;
use mirador_signature::color::Rgb;
use mirador_signature::links::{self, Network};
use mirador_signature::picture::{self, Refused};
use mirador_signature::{
    ACCENT, Banner, Design, Font, Ground, Icons, Layout, Link, Logo, MAX_LINKS, MAX_ZOOM, Photo,
    Shape, Size, color,
};
use std::path::PathBuf;

/// The accents to pick from, besides a logo's own colours and any typed.
const ACCENTS: [&str; 10] = [
    ACCENT, "#2563eb", "#0e7490", "#15803d", "#a16207", "#ea580c", "#dc2626", "#db2777", "#475569",
    "#111827",
];

/// The square a photo is placed in.
const PLACE: f32 = 96.;
/// How far an arrow key moves the photo under it, of the square's side.
const PLACE_STEP: f32 = 0.05;
/// A zoom step with the keys.
const ZOOM_STEP: f32 = 0.25;

/// Where a line of text goes in the design; `None` when what it is about is gone (the
/// banner's description, once the banner is).
type Of = fn(&mut Design) -> Option<&mut String>;

/// The lines of text of a design: the field's id, its label, and what it fills in.
const DETAILS: [(&str, &str, Of); 10] = [
    ("design-name", "settings-signature-design-name", |d| {
        Some(&mut d.details.name)
    }),
    (
        "design-pronouns",
        "settings-signature-design-pronouns",
        |d| Some(&mut d.details.pronouns),
    ),
    ("design-title", "settings-signature-design-title", |d| {
        Some(&mut d.details.title)
    }),
    (
        "design-department",
        "settings-signature-design-department",
        |d| Some(&mut d.details.department),
    ),
    ("design-company", "settings-signature-design-company", |d| {
        Some(&mut d.details.company)
    }),
    ("design-website", "settings-signature-design-website", |d| {
        Some(&mut d.details.website)
    }),
    ("design-phone", "settings-signature-design-phone", |d| {
        Some(&mut d.details.phone)
    }),
    ("design-mobile", "settings-signature-design-mobile", |d| {
        Some(&mut d.details.mobile)
    }),
    ("design-email", "settings-signature-design-email", |d| {
        Some(&mut d.details.email)
    }),
    ("design-address", "settings-signature-design-address", |d| {
        Some(&mut d.details.address)
    }),
];
const BUTTON: [(&str, &str, Of); 2] = [
    (
        "design-button-label",
        "settings-signature-design-button-label",
        |d| Some(&mut d.button.label),
    ),
    (
        "design-button-to",
        "settings-signature-design-link-to",
        |d| Some(&mut d.button.to),
    ),
];
const BANNER: [(&str, &str, Of); 2] = [
    (
        "design-banner-alt",
        "settings-signature-design-banner-alt",
        |d| d.banner.as_mut().map(|b| &mut b.alt),
    ),
    (
        "design-banner-to",
        "settings-signature-design-link-to",
        |d| d.banner.as_mut().map(|b| &mut b.to),
    ),
];
const NOTE: (&str, &str, Of) = ("design-note", "settings-signature-design-note", |d| {
    Some(&mut d.note)
});
/// The accent typed: kept apart, as it is only taken once it is a colour.
const HEX: &str = "design-accent-hex";

/// A field of the page.
struct Field {
    id: &'static str,
    of: Option<Of>,
    input: Entity<TextInput>,
    _typed: gpui::Subscription,
}

/// A link's row: a key of its own, as rows are moved and taken out, its place, and what is
/// typed.
struct Row {
    key: usize,
    network: Network,
    input: Entity<TextInput>,
    _typed: gpui::Subscription,
}

/// The pictures a design has room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    Photo,
    Logo,
    Banner,
}

/// What saving does to the signature there is.
#[derive(Clone, Copy, PartialEq)]
enum Replaces {
    /// Nothing of anyone's: there is none, or this page made it.
    Nothing,
    /// A signature made elsewhere.
    Another,
    /// This page's, edited by hand since.
    Edits,
}

/// The design on the page.
pub(super) struct DesignPage {
    /// The signature it is for: `None` for a new one, made when it is saved.
    signature: Option<String>,
    account: String,
    design: Design,
    /// The design as the page opened: another one now has changes to save.
    opened: Design,
    replaces: Replaces,
    fields: Vec<Field>,
    rows: Vec<Row>,
    next_row: usize,
    made: Arc<Made>,
    /// The signature the design makes, as last made, and how many times it was.
    baked: Baked,
    revision: u64,
    baking: bool,
    /// The design changed while it was being made: made again after.
    stale: bool,
    on_dark: bool,
    on_phone: bool,
    /// What is shown of the photo, the logo and the banner.
    pictures: [Option<Arc<gpui::Image>>; 3],
    /// The photo's own size, in pixels.
    photo_size: (u32, u32),
    logo_colors: Vec<Rgb>,
    /// The picture being read, and why the last one chosen can't be used.
    busy: Option<Slot>,
    refused: Option<(Slot, SharedString)>,
    /// Why it could not be saved.
    failed: Option<SharedString>,
    /// Asking, in a dialog, whether to leave without saving.
    pub(super) leaving: bool,
    zoom: super::slider::SliderState,
    /// The pointer where it last was while it drags the photo.
    drag: std::rc::Rc<std::cell::Cell<Option<gpui::Point<gpui::Pixels>>>>,
}

impl DesignPage {
    fn changed(&self) -> bool {
        self.design != self.opened
    }

    fn field(&self, id: &str) -> Option<&Entity<TextInput>> {
        self.fields.iter().find(|f| f.id == id).map(|f| &f.input)
    }

    fn found(&self, finding: Finding) -> bool {
        self.baked.findings.contains(&finding)
    }

    /// The links of the rows, as the design has them.
    fn links(&self, cx: &App) -> Vec<Link> {
        let link = |row: &Row| Link {
            network: row.network,
            to: row.input.read(cx).text().trim().to_string(),
        };
        self.rows.iter().map(link).collect()
    }

    /// The design as just made into a signature.
    fn take(&mut self, baked: Baked, cx: &mut Context<SettingsWindow>) {
        let shown = [baked.photo(), baked.logo(), baked.banner()];
        for (image, bytes) in self.pictures.iter_mut().zip(shown) {
            let same = match (&image, bytes) {
                (Some(image), Some(bytes)) => image.bytes() == bytes,
                (None, None) => true,
                _ => false,
            };
            if same {
                continue;
            }
            // Moving a photo about makes many: each goes from GPUI's cache with the next.
            if let Some(old) = image.take() {
                old.remove_asset(cx);
            }
            *image = bytes.map(image_of);
        }
        self.baked = baked;
        self.revision += 1;
    }
}

/// `bytes` (`Baked`'s: a PNG or a JPEG) to draw.
fn image_of(bytes: &[u8]) -> Arc<gpui::Image> {
    let format = match bytes.starts_with(&[0xff, 0xd8]) {
        true => gpui::ImageFormat::Jpeg,
        false => gpui::ImageFormat::Png,
    };
    Arc::new(gpui::Image::from_bytes(format, bytes.to_vec()))
}

/// The networks' icons in their own colours, for the page's buttons and rows, made once.
fn network_icon(network: Network) -> Arc<gpui::Image> {
    thread_local! {
        static ICONS: std::cell::RefCell<HashMap<Network, Arc<gpui::Image>>> = Default::default();
    }
    ICONS.with_borrow_mut(|icons| {
        icons
            .entry(network)
            .or_insert_with(|| crate::ui::png(&picture::icon(network, None, 26).png))
            .clone()
    })
}

fn network_name(network: Network) -> SharedString {
    match network {
        Network::Website => t!("settings-signature-design-website"),
        other => other.name().into(),
    }
}

/// Why a chosen file can't be a picture of the signature.
fn refusal(refused: Option<Refused>) -> SharedString {
    match refused {
        None => t!("settings-signature-picture-unreadable"),
        Some(Refused::TooLarge) => t!("settings-signature-design-too-large"),
        Some(Refused::NotAPicture) => t!("settings-signature-picture-not-picture"),
        Some(Refused::TooSmall) => t!("settings-signature-design-too-small"),
    }
}

/// Where the links of a signature go, as its cleaned HTML has them.
fn addresses(html: &str) -> Vec<String> {
    html.split(" href=\"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"'))
        .map(|(address, _)| address.replace("&amp;", "&"))
        // The signature a new account starts with is Mirador's, not the person's site.
        .filter(|address| !address.starts_with("https://github.com/metalcated/mirador-desktop"))
        .collect()
}

/// A file read and made a picture the design keeps, with its size and its colours.
fn chosen(slot: Slot, path: &std::path::Path) -> Result<Chosen, Option<Refused>> {
    let size = std::fs::metadata(path).map_err(|_| None)?.len();
    if size > picture::MAX_INPUT as u64 {
        return Err(Some(Refused::TooLarge));
    }
    let bytes = std::fs::read(path).map_err(|_| None)?;
    let source = match slot {
        Slot::Photo => picture::photo_source(&bytes)?,
        Slot::Logo | Slot::Banner => picture::logo_source(&bytes)?,
    };
    Ok(Chosen {
        size: picture::dimensions(&source).unwrap_or((1, 1)),
        colors: match slot {
            Slot::Logo => picture::colors(&source),
            _ => Vec::new(),
        },
        source,
    })
}

struct Chosen {
    source: Vec<u8>,
    size: (u32, u32),
    colors: Vec<Rgb>,
}

impl SettingsWindow {
    // ---------------------------------------------------------------- opening and leaving

    /// The signatures there are: ids and HTML, as the designs go by.
    fn signatures_made(&self, cx: &App) -> Vec<(String, String)> {
        signatures_of(&self.owner.read(cx).settings)
    }

    /// Opens the page on the signature being edited, or on a new one when none is.
    pub(super) fn open_design(&mut self, cx: &mut Context<Self>) {
        let Some((account, email)) = self.sig_account(cx) else {
            return;
        };
        let signature = self.sig_editing(cx);
        let id = signature.as_ref().map(|s| s.id.clone());
        let full = signature.as_ref().map(|s| s.full_html());
        let html = full.unwrap_or_default();
        let kept = id.as_deref().and_then(|id| {
            designs::read(|designs| {
                designs
                    .of(id, &html)
                    .map(|(design, as_made)| (design.clone(), as_made))
            })
        });
        let (opened, replaces) = match kept {
            Some((design, true)) => (design.tidy(), Replaces::Nothing),
            Some((design, false)) => (design.tidy(), Replaces::Edits),
            None => {
                let name = {
                    let accounts = &self.owner.read(cx).settings.accounts;
                    let account = accounts.iter().find(|a| a.id == account);
                    account.map(|a| a.name.clone()).unwrap_or_default()
                };
                let mut design = Design::default();
                design.details.name = name;
                let links = addresses(&crate::signature::clean(&html));
                mirador_signature::read::fill(
                    &mut design,
                    &crate::signature::to_text(&html),
                    &links,
                );
                if design.details.email.is_empty() {
                    design.details.email = email;
                }
                let blank = html.trim().is_empty();
                let replaces = if blank {
                    Replaces::Nothing
                } else {
                    Replaces::Another
                };
                (design.tidy(), replaces)
            }
        };
        let left = designs::take_left(id.as_deref(), &account);
        let design = left.unwrap_or_else(|| opened.clone());
        self.show_design(id, account, opened, design, replaces, cx);
    }

    fn show_design(
        &mut self,
        signature: Option<String>,
        account: String,
        opened: Design,
        design: Design,
        replaces: Replaces,
        cx: &mut Context<Self>,
    ) {
        let logo = design.logo.as_ref();
        let photo = design.photo.as_ref();
        let mut page = DesignPage {
            signature,
            account,
            opened,
            replaces,
            fields: Vec::new(),
            rows: Vec::new(),
            next_row: 0,
            made: Default::default(),
            baked: Baked::default(),
            revision: 0,
            baking: false,
            stale: false,
            // As the app looks, so the page opens on what most of its reader's mail is on.
            on_dark: self.owner.read(cx).dark,
            on_phone: false,
            pictures: [None, None, None],
            photo_size: photo
                .and_then(|p| picture::dimensions(&p.source))
                .unwrap_or((1, 1)),
            logo_colors: logo.map(|l| picture::colors(&l.source)).unwrap_or_default(),
            busy: None,
            refused: None,
            failed: None,
            leaving: false,
            zoom: Default::default(),
            drag: Default::default(),
            design,
        };
        for (id, label, of) in DETAILS
            .into_iter()
            .chain(BUTTON)
            .chain(BANNER)
            .chain([NOTE])
        {
            let text = of(&mut page.design).cloned().unwrap_or_default();
            let hint = match id {
                "design-website" | "design-button-to" | "design-banner-to" => "example.com".into(),
                "design-button-label" => t!("settings-signature-design-button-hint"),
                _ => SharedString::default(),
            };
            let field = self.design_input(&hint, &crate::i18n::lookup(label, None), text, cx);
            if id == NOTE.0 {
                field.update(cx, |input, _| input.multiline());
            }
            let typed = cx.subscribe(&field, move |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Changed) {
                    this.design_typed(id, cx);
                }
            });
            page.fields.push(Field {
                id,
                of: Some(of),
                input: field,
                _typed: typed,
            });
        }
        let label = t!("settings-signature-design-accent-hex");
        let hex = self.design_input(ACCENT, &label, page.design.style.accent.clone(), cx);
        let typed = cx.subscribe(&hex, |this, hex, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Changed)
                && let Some(typed) = color::parse(&hex.read(cx).text())
            {
                this.change_design(cx, |design| design.style.accent = typed.to_string());
            }
        });
        page.fields.push(Field {
            id: HEX,
            of: None,
            input: hex,
            _typed: typed,
        });
        let links = page.design.links.clone();
        self.sig_design = Some(Box::new(page));
        for link in links {
            self.add_design_row(link.network, link.to, cx);
        }
        self.sig_ai = None;
        self.stops.scroll.set_offset(gpui::Point::default());
        // The first thing to fill in or, filled in already, the way back, before the rest.
        let name = self.sig_design.as_ref().and_then(|page| {
            let empty = page.design.details.name.is_empty();
            page.field("design-name").filter(|_| empty)
        });
        self.pending_focus = Some(match name {
            Some(name) => name.read(cx).focus_handle(cx),
            None => self.stops.handle("settings-back", cx),
        });
        self.make_design(cx);
    }

    fn design_input(
        &self,
        hint: &str,
        label: &SharedString,
        text: String,
        cx: &mut Context<Self>,
    ) -> Entity<TextInput> {
        let t = Theme::of(self.owner.read(cx).dark);
        cx.new(|cx| {
            let mut input = TextInput::new(cx, hint, t.faint, t.violet);
            input.tab_moves_focus();
            input.set_label(label.clone());
            input.set(text, usize::MAX, cx);
            input
        })
    }

    /// The page's title while it is open.
    pub(super) fn design_title(&self) -> Option<SharedString> {
        self.sig_design
            .as_ref()
            .map(|_| t!("settings-signature-design"))
    }

    /// Back from the page: with changes, asks first. Whether the page was open.
    pub(super) fn leave_design(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(page) = &mut self.sig_design else {
            return false;
        };
        if page.changed() {
            page.leaving = true;
            self.dialog_return = Some(self.stops.handle("settings-back", cx));
            self.pending_focus = Some(self.dialog_focus.clone());
        } else {
            self.close_design(cx);
        }
        cx.notify();
        true
    }

    /// Another section is shown: the page closes, unless it has changes, which are there
    /// when this one is shown again.
    pub(super) fn design_out_of_sight(&mut self, cx: &mut Context<Self>) {
        if self.sig_design.as_ref().is_some_and(|page| !page.changed()) {
            self.close_design(cx);
        }
    }

    /// The window closed: changes are kept until it opens again.
    pub(super) fn design_window_closed(&mut self) {
        if let Some(page) = self.sig_design.take()
            && page.changed()
        {
            designs::leave(Left {
                signature: page.signature,
                account: page.account,
                design: page.design,
            });
        }
    }

    fn close_design(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.sig_design.take() {
            for image in page.pictures.into_iter().flatten() {
                image.remove_asset(cx);
            }
        }
        self.sig_loaded = None;
        self.stops.scroll.set_offset(gpui::Point::default());
        self.pending_focus = Some(self.stops.handle("signature-design", cx));
        cx.notify();
    }

    /// The dialog over the page: leave without saving?
    pub(super) fn design_leave_dialog(
        &self,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.sig_design.as_ref().filter(|page| page.leaving)?;
        let question = Question {
            id: "design-leave",
            title: t!("settings-signature-design-leave"),
            detail: Some(t!("settings-signature-design-leave-detail")),
            confirm: t!("settings-signature-design-leave-confirm"),
            on_cancel: |this, cx| {
                if let Some(page) = &mut this.sig_design {
                    page.leaving = false;
                }
                this.dialog_closed();
                cx.notify();
            },
            on_confirm: |this, cx| {
                this.dialog_return = None;
                this.close_design(cx);
            },
        };
        Some(self.question_dialog(t, question, cx))
    }

    // ---------------------------------------------------------------- changing it

    fn change_design(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Design)) {
        if let Some(page) = &mut self.sig_design {
            change(&mut page.design);
            self.make_design(cx);
        }
    }

    fn design_typed(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some(page) = &mut self.sig_design else {
            return;
        };
        let Some(field) = page.fields.iter().find(|f| f.id == id) else {
            return;
        };
        let text = field.input.read(cx).text();
        if let Some(line) = field.of.and_then(|of| of(&mut page.design))
            && *line != text
        {
            *line = text;
            self.make_design(cx);
        }
    }

    /// Makes the signature of the design as it is now, off the main thread; a change made
    /// meanwhile makes it again, once.
    fn make_design(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(page) = &mut self.sig_design else {
            return;
        };
        page.failed = None;
        if page.baking {
            page.stale = true;
            return;
        }
        page.baking = true;
        page.stale = false;
        let (design, made) = (page.design.clone(), page.made.clone());
        let baking = cx.background_executor().spawn({
            let made = made.clone();
            async move { designs::bake(&design, &made) }
        });
        cx.spawn(async move |this, cx| {
            let baked = baking.await;
            this.update(cx, |this, cx| {
                let Some(page) = &mut this.sig_design else {
                    return;
                };
                // Closed and opened again meanwhile: another page's.
                if !Arc::ptr_eq(&page.made, &made) {
                    return;
                }
                page.baking = false;
                page.take(baked, cx);
                if page.stale {
                    this.make_design(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn add_design_row(&mut self, network: Network, to: String, cx: &mut Context<Self>) {
        let label = t!(
            "settings-signature-design-link-a11y",
            place = network_name(network).to_string()
        );
        let input = self.design_input(network.example(), &label, to, cx);
        let Some(page) = &mut self.sig_design else {
            return;
        };
        let key = page.next_row;
        page.next_row += 1;
        let typed = cx.subscribe(&input, move |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Changed) {
                this.design_link_typed(key, cx);
            }
        });
        page.rows.push(Row {
            key,
            network,
            input,
            _typed: typed,
        });
    }

    /// A place picked from the row of icons: a line for it, to type in.
    fn add_design_link(&mut self, network: Network, cx: &mut Context<Self>) {
        let full = |page: &DesignPage| page.rows.len() >= MAX_LINKS;
        if self.sig_design.as_deref().is_none_or(full) {
            return;
        }
        self.add_design_row(network, String::new(), cx);
        let added = self.sig_design.as_ref().and_then(|page| page.rows.last());
        self.pending_focus = added.map(|row| row.input.read(cx).focus_handle(cx));
        self.stops.reveal();
        self.design_links_changed(cx);
    }

    /// A whole address of another place typed or pasted: the row becomes that place's.
    fn design_link_typed(&mut self, key: usize, cx: &mut Context<Self>) {
        let Some(page) = &mut self.sig_design else {
            return;
        };
        if let Some(row) = page.rows.iter_mut().find(|row| row.key == key) {
            let place = links::recognize(&row.input.read(cx).text());
            if place != Network::Website && place != row.network {
                row.network = place;
                let label = t!(
                    "settings-signature-design-link-a11y",
                    place = network_name(place).to_string()
                );
                row.input.update(cx, |input, _| input.set_label(label));
            }
        }
        self.design_links_changed(cx);
    }

    fn design_links_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = &self.sig_design {
            let links = page.links(cx);
            self.change_design(cx, |design| design.links = links);
        }
    }

    fn remove_design_link(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(page) = &mut self.sig_design
            && at < page.rows.len()
        {
            page.rows.remove(at);
            self.design_links_changed(cx);
        }
    }

    fn raise_design_link(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(page) = &mut self.sig_design
            && at > 0
            && at < page.rows.len()
        {
            page.rows.swap(at, at - 1);
            self.design_links_changed(cx);
        }
    }

    fn set_design_accent(&mut self, accent: String, cx: &mut Context<Self>) {
        let hex = self.sig_design.as_ref().and_then(|page| page.field(HEX));
        if let Some(hex) = hex.cloned() {
            hex.update(cx, |input, cx| input.set(accent.clone(), usize::MAX, cx));
        }
        self.change_design(cx, |design| design.style.accent = accent);
    }

    /// The system's Open dialog, for a picture.
    fn pick_design_picture(&mut self, slot: Slot, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("settings-signature-picture-prompt")),
        });
        cx.spawn(async move |this, cx| {
            let answer = crate::picker::answer(picked.await);
            this.update(cx, |this, cx| match answer {
                Ok(Some(paths)) => {
                    if let Some(path) = paths.into_iter().next() {
                        this.design_picture(slot, path, cx);
                    }
                }
                Ok(None) => {}
                Err(said) => {
                    if let Some(page) = &mut this.sig_design {
                        page.refused = Some((slot, said));
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// The file at `path` as the design's photo, logo or banner, read off the main thread.
    pub(super) fn design_picture(&mut self, slot: Slot, path: PathBuf, cx: &mut Context<Self>) {
        let Some(page) = &mut self.sig_design else {
            return;
        };
        if page.busy.is_some() {
            return;
        }
        page.busy = Some(slot);
        page.refused = None;
        let made = page.made.clone();
        cx.notify();
        let reading = cx
            .background_executor()
            .spawn(async move { chosen(slot, &path) });
        cx.spawn(async move |this, cx| {
            let chosen = reading.await;
            this.update(cx, |this, cx| {
                let Some(page) = &mut this.sig_design else {
                    return;
                };
                if !Arc::ptr_eq(&page.made, &made) {
                    return;
                }
                page.busy = None;
                match chosen {
                    Ok(chosen) => this.set_design_picture(slot, chosen, cx),
                    Err(refused) => page.refused = Some((slot, refusal(refused))),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn set_design_picture(&mut self, slot: Slot, chosen: Chosen, cx: &mut Context<Self>) {
        let Some(page) = &mut self.sig_design else {
            return;
        };
        let source = chosen.source;
        let design = &mut page.design;
        match slot {
            // The shape and the size picked stay; where it was placed was another photo's.
            Slot::Photo => {
                let before = design.photo.take().unwrap_or_default();
                page.photo_size = chosen.size;
                design.photo = Some(Photo {
                    source,
                    shape: before.shape,
                    size: before.size,
                    ..Photo::default()
                });
            }
            Slot::Logo => {
                let before = design.logo.take().unwrap_or_default();
                page.logo_colors = chosen.colors;
                design.logo = Some(Logo { source, ..before });
            }
            Slot::Banner => {
                let before = design.banner.take().unwrap_or_default();
                design.banner = Some(Banner { source, ..before });
            }
        }
        self.make_design(cx);
    }

    fn remove_design_picture(&mut self, slot: Slot, cx: &mut Context<Self>) {
        let Some(page) = &mut self.sig_design else {
            return;
        };
        page.refused = None;
        match slot {
            Slot::Photo => page.design.photo = None,
            Slot::Logo => {
                page.design.logo = None;
                page.logo_colors.clear();
            }
            Slot::Banner => {
                page.design.banner = None;
                for (id, ..) in BANNER {
                    if let Some(field) = page.field(id).cloned() {
                        field.update(cx, |input, cx| input.set(String::new(), 0, cx));
                    }
                }
            }
        }
        self.pending_focus = Some(self.stops.handle(slot_ids(slot).0, cx));
        self.make_design(cx);
    }

    fn drag_design_photo(&mut self, by: (f32, f32), cx: &mut Context<Self>) {
        if let Some(page) = &mut self.sig_design
            && let Some(photo) = &mut page.design.photo
        {
            photo.drag(page.photo_size, by);
            self.make_design(cx);
        }
    }

    fn zoom_design_photo(&mut self, zoom: f32, cx: &mut Context<Self>) {
        self.change_design(cx, |design| {
            if let Some(photo) = &mut design.photo {
                photo.zoom = zoom.clamp(1., MAX_ZOOM);
            }
        });
    }

    // ---------------------------------------------------------------- saving

    /// Save signature: its pictures kept, its HTML the signature's, its design kept beside
    /// it, and the page closed on it, with an Undo.
    pub(super) fn save_design(&mut self, cx: &mut Context<Self>) {
        let Some(page) = &mut self.sig_design else {
            return;
        };
        let design = page.design.clone().tidy();
        if design.is_empty() {
            return;
        }
        // What was typed last may not be in the one shown yet.
        let baked = designs::bake(&design, &page.made);
        if !baked.adopt() {
            page.failed = Some(t!("settings-signature-picture-not-saved"));
            cx.notify();
            return;
        }
        let account = page.account.clone();
        let there = page.signature.clone().filter(|id| {
            let settings = &self.owner.read(cx).settings;
            settings.signature(id).is_some()
        });
        let new = there.is_none();
        let id = there.or_else(|| {
            self.owner
                .update(cx, |n, _| n.settings.add_signature(&account))
        });
        let Some(id) = id else {
            if let Some(page) = &mut self.sig_design {
                page.failed = Some(t!(
                    "settings-signature-limit",
                    n = crate::settings::SIGNATURES_PER_ACCOUNT
                ));
            }
            cx.notify();
            return;
        };
        let before = {
            let settings = &self.owner.read(cx).settings;
            settings.signature(&id).cloned()
        };
        let html = baked.html.clone();
        self.owner.update(cx, |n, cx| {
            let signatures = &mut n.settings.signatures;
            if let Some(signature) = signatures.iter_mut().find(|s| s.id == id) {
                signature.html = html.clone();
                // One kept the old way is in the HTML it had, not in this.
                signature.picture = None;
            }
            n.save_settings(cx);
        });
        let replaced = designs::keep(&id, &html, design, &self.signatures_made(cx), cx);
        self.sig_ai_memory = before.filter(|_| !new).map(|before| SigAiMemory {
            id: id.clone(),
            asks: Vec::new(),
            before: Some(before.full_html()),
            design: Some(replaced),
        });
        self.sig_mode = SigMode::Preview;
        self.sig_source = None;
        self.sig_reveal = true;
        if new {
            self.sig_scroll_to = Some(id.clone());
        }
        self.sig_pick = Some(SigPick::Signature(id));
        self.close_design(cx);
    }

    /// Undo after Save signature: the design it took the place of, back in it.
    pub(super) fn design_undone(
        &mut self,
        id: &str,
        replaced: Option<designs::Kept>,
        cx: &mut Context<Self>,
    ) {
        designs::put_back(id, replaced, &self.signatures_made(cx), cx);
    }

    // ---------------------------------------------------------------- the row that opens it

    /// The row over the signature's editor (and where there is no signature yet) that opens
    /// the page.
    pub(super) fn design_row(
        &self,
        t: &Theme,
        signature: Option<&crate::settings::Signature>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let setting = setting!(
            Composing,
            "signature-design",
            "settings-signature-design",
            "settings-signature-design-detail",
            keywords = [
                "signature",
                "designer",
                "generator",
                "builder",
                "template",
                "layout",
                "logo",
                "photo",
                "banner",
                "social",
                "icons",
                "linkedin"
            ],
            available = |n| !n.signature_accounts().is_empty()
        );
        let designed = signature.is_some_and(|s| {
            designs::read(|designs| {
                designs
                    .of(&s.id, &s.html)
                    .is_some_and(|(_, as_made)| as_made)
            })
        });
        let label = if designed {
            t!("settings-signature-design-edit")
        } else {
            t!("settings-signature-design-open")
        };
        self.setting_row(t, setting, |id| {
            button(t, ButtonKind::Secondary, &label, None)
                .id(id)
                .a11y_button(label.clone())
                .aria_description(setting.detail())
                .stop(self.stops.get(id, cx), t)
                .press_soft()
                .on_click(cx.listener(|this, _, _, cx| this.open_design(cx)))
        })
    }

    // ---------------------------------------------------------------- the preview

    /// The signature editor shows the design: which one (each time it is made anew, another),
    /// and it is hidden under a dialog.
    pub(super) fn design_wanted(&self) -> Option<Option<(String, SigMode)>> {
        let page = self.sig_design.as_ref()?;
        let shown = !page.leaving && !page.baked.html.is_empty() && !self.sig_editor_failed;
        Some(shown.then(|| (format!("design {}", page.revision), SigMode::Preview)))
    }

    /// The signature the design makes, as the Preview shows it.
    pub(super) fn design_shown(&self) -> Option<String> {
        self.sig_design
            .as_ref()
            .map(|page| page.baked.for_display())
    }

    /// What the design is shown on: dark or white, and as wide as a phone.
    pub(super) fn design_look(&self) -> Option<(bool, bool)> {
        self.sig_design
            .as_ref()
            .map(|page| (page.on_dark, page.on_phone))
    }

    /// The preview over the page, what it is shown on, whether anything needs a look, and
    /// Save signature.
    pub(super) fn design_top(
        &self,
        t: &Theme,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let page = self.sig_design.as_ref()?;
        let empty = page.design.is_empty();
        let ground = preview_ground(page.on_dark);
        let words = t!("settings-signature-preview");
        let shown: AnyElement = if self.sig_editor_failed && !page.baked.html.is_empty() {
            self.signature_preview(t, &page.baked.html, height)
        } else if page.baked.html.is_empty() {
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(dp(height))
                .px(dp(24.))
                .text_color(crate::theme::c(
                    if page.on_dark { 0xb0b0b0 } else { 0x666666 },
                    1.,
                ))
                // Nothing filled in, rather than not made yet.
                .when(empty, |d| d.child(t!("settings-signature-design-empty")))
                .into_any_element()
        } else {
            self.editor_slot(t, words.clone(), SharedString::default(), height)
                .into_any_element()
        };
        let on = [t!("settings-theme-light"), t!("settings-theme-dark")];
        let wide = [
            t!("settings-signature-design-computer"),
            t!("settings-signature-design-phone-width"),
        ];
        let on = self.choice_named(
            t,
            "design-on",
            "",
            &t!("settings-signature-design-on-a11y"),
            false,
            &on.iter().map(|o| o.as_ref()).collect::<Vec<_>>(),
            page.on_dark as usize,
            cx,
            |this, i, cx| {
                if let Some(page) = &mut this.sig_design {
                    page.on_dark = i == 1;
                }
                cx.notify();
            },
        );
        let wide = self.choice_named(
            t,
            "design-width",
            "",
            &t!("settings-signature-design-width-a11y"),
            false,
            &wide.iter().map(|o| o.as_ref()).collect::<Vec<_>>(),
            page.on_phone as usize,
            cx,
            |this, i, cx| {
                if let Some(page) = &mut this.sig_design {
                    page.on_phone = i == 1;
                }
                cx.notify();
            },
        );
        let count = page.baked.findings.len();
        let (glyph, tone, status) = match &page.failed {
            Some(why) => ("alert", t.error, why.clone()),
            None if count > 0 => (
                "alert",
                t.amber,
                t!("settings-signature-design-findings", count = count as i64),
            ),
            // The account's address is there from the start, and no more makes a signature.
            None if page.design.nameless() => {
                ("alert", t.amber, t!("settings-signature-design-nameless"))
            }
            None => ("circle-check", t.mint, t!("settings-signature-design-fine")),
        };
        let status = div()
            .id("design-status")
            .role(Role::Status)
            .aria_live(gpui::Live::Polite)
            .aria_label(status.clone())
            .flex()
            .flex_1()
            .min_w(dp(120.))
            .items_center()
            .gap(dp(6.))
            .when(!empty || page.failed.is_some(), |d| {
                d.child(icon(glyph, 14., tone))
                    .child(meta(status, t.text2).min_w(dp(0.)))
            });
        let save = button(
            t,
            ButtonKind::Primary,
            &t!("settings-signature-design-save"),
            None,
        )
        .id("design-save")
        .a11y_button(t!("settings-signature-design-save"))
        .stop(self.stops.get("design-save", cx).round(9.), t)
        .aria_disabled(empty)
        .when(empty, |d| {
            d.opacity(crate::theme::DISABLED).cursor_default()
        })
        .on_click(cx.listener(|this, _, _, cx| this.save_design(cx)));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(dp(10.))
                .child(
                    div()
                        .id("design-preview")
                        .role(Role::Group)
                        .aria_label(words)
                        .rounded(dp(10.))
                        .border_1()
                        .border_color(t.border)
                        .bg(crate::theme::c(ground, 1.))
                        .overflow_hidden()
                        .child(shown),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(dp(10.))
                        .child(on)
                        .child(wide)
                        .child(status)
                        .child(save),
                )
                .into_any_element(),
        )
    }

    // ---------------------------------------------------------------- the page

    /// The cards of the page, under the preview.
    pub(super) fn design_page(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(page) = &self.sig_design else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let replaces = match page.replaces {
            Replaces::Nothing => None,
            Replaces::Another => Some(t!("settings-signature-design-replaces")),
            Replaces::Edits => Some(t!("settings-signature-design-replaces-edits")),
        };
        out.extend(replaces.map(|says| images_note("design-replaces", says.to_string(), t)));
        out.push(self.design_layouts(t, page, cx));
        out.push(self.design_details(t, page, cx));
        out.push(self.design_pictures(t, page, cx));
        out.push(self.design_links(t, page, cx));
        out.push(self.design_button(t, page, cx));
        out.push(self.design_style(t, page, cx));
        out.push(self.design_note(t, page, cx));
        out
    }

    fn design_layouts(&self, t: &Theme, page: &DesignPage, cx: &mut Context<Self>) -> AnyElement {
        let options = Layout::ALL
            .iter()
            .map(|layout| (layout_name(*layout), layout_picture(t, *layout)))
            .collect();
        let at = Layout::ALL.iter().position(|l| *l == page.design.layout);
        let tiles = self.picture_tiles(
            t,
            "design-layout",
            options,
            at.unwrap_or(0),
            cx,
            |this, i, cx| this.change_design(cx, |design| design.layout = Layout::ALL[i]),
        );
        let mut rows = vec![tiles];
        if page.found(Finding::WideOnPhones) {
            rows.push(finding_row(
                t,
                "design-wide",
                t!("settings-signature-design-wide"),
            ));
        }
        group(t, Some(&t!("settings-signature-design-layout")), rows)
    }

    fn design_details(&self, t: &Theme, page: &DesignPage, cx: &mut Context<Self>) -> AnyElement {
        let fields = DETAILS.map(|(id, label, _)| {
            let why = match id {
                "design-email" if page.found(Finding::Email) => {
                    Some(t!("settings-signature-design-bad-email"))
                }
                "design-website" if page.found(Finding::Website) => {
                    Some(t!("settings-signature-design-bad-address"))
                }
                _ => None,
            };
            self.design_field(t, page, id, label, why, cx)
        });
        let grid = field_grid().children(fields).into_any_element();
        group(
            t,
            Some(&t!("settings-signature-design-details")),
            vec![grid],
        )
    }

    /// A field with its name over it and, when what is typed can't be used, why under it.
    fn design_field(
        &self,
        t: &Theme,
        page: &DesignPage,
        id: &'static str,
        label: &str,
        why: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(input) = page.field(id) else {
            return div();
        };
        let focus = input.read(cx).focus_handle(cx);
        let note = id == NOTE.0;
        div()
            .flex_1()
            // Two beside each other, where there is room for two that read.
            .min_w(dp(220.))
            .flex()
            .flex_col()
            .gap(dp(6.))
            .when(!note, |d| {
                d.child(
                    div()
                        .pl(dp(2.))
                        .child(meta(crate::i18n::lookup(label, None), t.text2)),
                )
            })
            .child(
                div()
                    .flex()
                    .map(|d| {
                        if note {
                            d.min_h(dp(64.)).py(dp(9.))
                        } else {
                            d.items_center().h(dp(36.))
                        }
                    })
                    .px(dp(11.))
                    .rounded(dp(9.))
                    .bg(t.hover)
                    .border_1()
                    .border_color(if why.is_some() { t.amber } else { t.border })
                    .relative()
                    .child(div().w_full().min_w(dp(0.)).child(input.clone()))
                    .child(self.stops.reveal_for(&focus, 9., t)),
            )
            .children(why.map(|why| finding_line(t, (id, 0usize), why)))
    }

    fn design_pictures(&self, t: &Theme, page: &DesignPage, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = vec![self.design_slot(t, page, Slot::Photo, cx)];
        if let Some(photo) = &page.design.photo {
            rows.push(self.design_photo_place(t, page, photo, cx));
            let shapes = [
                t!("settings-signature-design-round"),
                t!("settings-signature-design-rounded"),
                t!("settings-signature-design-square"),
            ];
            let at = Shape::ALL.iter().position(|s| *s == photo.shape);
            rows.push(self.design_choice(
                t,
                "design-photo-shape",
                t!("settings-signature-design-shape"),
                &shapes,
                at,
                cx,
                |design, i| {
                    if let Some(photo) = &mut design.photo {
                        photo.shape = Shape::ALL[i];
                    }
                },
            ));
            rows.push(self.design_size(
                t,
                "design-photo-size",
                t!("settings-signature-design-photo-size"),
                photo.size,
                cx,
                |design, size| {
                    if let Some(photo) = &mut design.photo {
                        photo.size = size;
                    }
                },
            ));
        }
        rows.push(self.design_slot(t, page, Slot::Logo, cx));
        if let Some(logo) = &page.design.logo {
            rows.push(self.design_size(
                t,
                "design-logo-size",
                t!("settings-signature-design-logo-size"),
                logo.size,
                cx,
                |design, size| {
                    if let Some(logo) = &mut design.logo {
                        logo.size = size;
                    }
                },
            ));
            let grounds = [
                t!("settings-signature-design-ground-none"),
                t!("settings-signature-design-ground-white"),
                t!("settings-signature-design-ground-dark"),
            ];
            let at = Ground::ALL.iter().position(|g| *g == logo.ground);
            rows.push(self.design_choice(
                t,
                "design-logo-ground",
                t!("settings-signature-design-ground"),
                &grounds,
                at,
                cx,
                |design, i| {
                    if let Some(logo) = &mut design.logo {
                        logo.ground = Ground::ALL[i];
                    }
                },
            ));
        }
        rows.push(self.design_slot(t, page, Slot::Banner, cx));
        if page.design.banner.is_some() {
            let fields = BANNER.map(|(id, label, _)| {
                let why = match id {
                    "design-banner-to" if page.found(Finding::BannerTo) => {
                        Some(t!("settings-signature-design-bad-address"))
                    }
                    "design-banner-alt" if page.found(Finding::BannerAlt) => {
                        Some(t!("settings-signature-design-no-alt"))
                    }
                    _ => None,
                };
                self.design_field(t, page, id, label, why, cx)
            });
            rows.push(field_grid().children(fields).into_any_element());
        }
        group(t, Some(&t!("settings-signature-design-pictures")), rows)
    }

    /// A picture's row: what it is for, the picture, and Choose or Replace and a bin.
    /// A picture dropped on it is chosen.
    fn design_slot(
        &self,
        t: &Theme,
        page: &DesignPage,
        slot: Slot,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (label, detail) = match slot {
            Slot::Photo => (
                t!("settings-signature-design-photo"),
                t!("settings-signature-design-photo-detail"),
            ),
            Slot::Logo => (
                t!("settings-signature-design-logo"),
                t!("settings-signature-design-logo-detail"),
            ),
            Slot::Banner => (
                t!("settings-signature-design-banner"),
                t!("settings-signature-design-banner-detail"),
            ),
        };
        let has = match slot {
            Slot::Photo => page.design.photo.is_some(),
            Slot::Logo => page.design.logo.is_some(),
            Slot::Banner => page.design.banner.is_some(),
        };
        let image = page.pictures[slot as usize].clone().filter(|_| has);
        let busy = page.busy == Some(slot);
        let (pick, bin) = slot_ids(slot);
        let words = if busy {
            t!("settings-signature-picture-adding")
        } else if has {
            t!("settings-signature-design-replace")
        } else {
            t!("settings-signature-design-choose")
        };
        let control = div()
            .flex()
            .items_center()
            .gap(dp(8.))
            // The photo is shown larger, where it is placed.
            .children(image.filter(|_| slot != Slot::Photo).map(|image| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(dp(32.))
                    .max_w(dp(150.))
                    .child(
                        gpui::img(image)
                            .h(dp(32.))
                            .max_w(dp(150.))
                            .object_fit(gpui::ObjectFit::Contain),
                    )
            }))
            .child(
                button(t, ButtonKind::Secondary, &words, None)
                    .id(pick)
                    .role(Role::Button)
                    .spoken(
                        SharedString::from(format!("{label}: {words}")),
                        detail.clone(),
                    )
                    .stop(self.stops.get(pick, cx), t)
                    .press_soft()
                    .aria_disabled(busy)
                    .when(busy, |d| d.opacity(crate::theme::DISABLED))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let busy = |page: &DesignPage| page.busy.is_some();
                        if !this.sig_design.as_deref().is_none_or(busy) {
                            this.pick_design_picture(slot, cx);
                        }
                    })),
            )
            .when(has, |d| {
                let rose = t.rose;
                d.child(
                    small_button(t, bin)
                        .stop(self.stops.get(bin, cx), t)
                        .hover(move |s| s.bg(rose.opacity(0.1)).border_color(rose.opacity(0.35)))
                        .labelled_tip(
                            t.dark,
                            t!("settings-signature-design-remove", what = label.to_string()),
                            "",
                        )
                        .child(icon("trash", 15., t.rose))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.remove_design_picture(slot, cx)),
                        ),
                )
            });
        let refused = page.refused.as_ref().filter(|(s, _)| *s == slot);
        let says = match slot {
            Slot::Photo if page.found(Finding::PhotoSoft) => {
                Some(t!("settings-signature-design-photo-soft"))
            }
            Slot::Logo if page.found(Finding::LogoLostOnWhite) => {
                Some(t!("settings-signature-design-lost-on-white"))
            }
            Slot::Logo if page.found(Finding::LogoLostOnDark) => {
                Some(t!("settings-signature-design-lost-on-dark"))
            }
            Slot::Logo if page.found(Finding::LogoSoft) => {
                Some(t!("settings-signature-design-soft"))
            }
            Slot::Banner if page.found(Finding::BannerSoft) => {
                Some(t!("settings-signature-design-soft"))
            }
            _ => None,
        };
        let title = div().font_weight(FontWeight::MEDIUM).child(label.clone());
        let row = match (refused, says) {
            (Some((_, why)), _) => {
                let why = why.clone();
                let note = meta(why.clone(), t.error)
                    .id((pick, 1usize))
                    .role(Role::Alert)
                    .aria_live(gpui::Live::Assertive)
                    .aria_label(why);
                let title = div().flex().flex_col().gap(dp(2.)).child(title).child(note);
                row_with(t, title.into_any_element(), "", control)
            }
            (None, Some(says)) => {
                let note = finding_line(t, (pick, 1usize), says);
                let title = div().flex().flex_col().gap(dp(4.)).child(title).child(note);
                row_with(t, title.into_any_element(), "", control)
            }
            (None, None) => row_with(t, title.into_any_element(), &detail, control),
        };
        let violet = t.violet;
        div()
            .id((pick, 2usize))
            .on_drop(
                cx.listener(move |this, paths: &gpui::ExternalPaths, _, cx| {
                    if let Some(path) = paths.paths().first() {
                        this.design_picture(slot, path.clone(), cx);
                    }
                }),
            )
            .drag_over::<gpui::ExternalPaths>(move |style, _, _, _| style.bg(violet.opacity(0.08)))
            .child(row)
            .into_any_element()
    }

    /// The photo as it is cut, dragged to place it, and how far in it is.
    fn design_photo_place(
        &self,
        t: &Theme,
        page: &DesignPage,
        photo: &Photo,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let me = cx.entity().downgrade();
        let (down, moving) = (page.drag.clone(), page.drag.clone());
        let step = |x: f32, y: f32| {
            move |this: &mut Self, cx: &mut Context<Self>| {
                this.drag_design_photo((x * PLACE_STEP, y * PLACE_STEP), cx)
            }
        };
        let place = div()
            .id("design-photo-place")
            .role(Role::Group)
            .aria_label(t!("settings-signature-design-place-a11y"))
            .aria_description(t!("settings-signature-design-place"))
            .stop(self.stops.get("design-photo-place", cx), t)
            .flex_none()
            .size(dp(PLACE))
            .rounded(dp(8.))
            .bg(t.hover)
            .cursor(gpui::CursorStyle::OpenHand)
            .children(
                page.pictures[Slot::Photo as usize]
                    .clone()
                    .map(|image| gpui::img(image).size(dp(PLACE))),
            )
            .on_mouse_down(gpui::MouseButton::Left, move |event, _, cx| {
                cx.stop_propagation();
                down.set(Some(event.position));
            })
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                // The part shown moves as the arrow says.
                match event.keystroke.key.as_str() {
                    "left" => step(1., 0.)(this, cx),
                    "right" => step(-1., 0.)(this, cx),
                    "up" => step(0., 1.)(this, cx),
                    "down" => step(0., -1.)(this, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            // The drag is the window's, so it goes on past the square's edges.
            .child(
                gpui::canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let side = f32::from(bounds.size.width).max(1.);
                        let ended = moving.clone();
                        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, _, cx| {
                            let Some(last) = moving.get() else {
                                return;
                            };
                            if phase != gpui::DispatchPhase::Bubble {
                                return;
                            }
                            if event.pressed_button != Some(gpui::MouseButton::Left) {
                                moving.set(None);
                                return;
                            }
                            moving.set(Some(event.position));
                            let by = event.position - last;
                            let by = (f32::from(by.x) / side, f32::from(by.y) / side);
                            me.update(cx, |this, cx| this.drag_design_photo(by, cx))
                                .ok();
                        });
                        window.on_mouse_event(move |_: &gpui::MouseUpEvent, _, _, _| {
                            ended.set(None);
                        });
                    },
                )
                .absolute()
                .inset_0(),
            );
        let along = (photo.zoom - 1.) / (MAX_ZOOM - 1.);
        let said = SharedString::from(format!("{}%", (photo.zoom * 100.).round()));
        let zoom = photo.zoom;
        let me = cx.entity().downgrade();
        let act = move |by: f32| {
            let me = me.clone();
            move |_: Option<&gpui::accesskit::ActionData>, _: &mut Window, cx: &mut App| {
                me.update(cx, |this, cx| this.zoom_design_photo(zoom + by, cx))
                    .ok();
            }
        };
        let slider = div()
            .id("design-photo-zoom")
            .role(Role::Slider)
            .aria_label(t!("settings-signature-design-zoom"))
            .aria_value(said.clone())
            .aria_numeric_value(f64::from(zoom * 100.))
            .aria_min_numeric_value(100.)
            .aria_max_numeric_value(f64::from(MAX_ZOOM * 100.))
            .aria_numeric_value_step(f64::from(ZOOM_STEP * 100.))
            .on_a11y_action(gpui::AccessibleAction::Increment, act(ZOOM_STEP))
            .on_a11y_action(gpui::AccessibleAction::Decrement, act(-ZOOM_STEP))
            .stop(self.stops.get("design-photo-zoom", cx), t)
            .key_context("SettingsChoice")
            .on_action(cx.listener(move |this, _: &OptionPrev, _, cx| {
                this.zoom_design_photo(zoom - ZOOM_STEP, cx);
            }))
            .on_action(cx.listener(move |this, _: &OptionNext, _, cx| {
                this.zoom_design_photo(zoom + ZOOM_STEP, cx);
            }))
            .w_full()
            .max_w(dp(240.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .h(dp(22.))
            .child(super::slider::track(
                t,
                "design-photo-zoom-track",
                along,
                &[],
                &page.zoom,
                cx,
                |this: &mut Self, along, cx| {
                    this.zoom_design_photo(1. + along * (MAX_ZOOM - 1.), cx)
                },
            ))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .w(dp(40.))
                    .text_color(t.text2)
                    .child(said),
            );
        div()
            .flex()
            .items_center()
            .gap(dp(18.))
            .px(dp(16.))
            .py(dp(14.))
            .child(place)
            .child(
                div()
                    .flex_1()
                    .min_w(dp(0.))
                    .flex()
                    .flex_col()
                    .gap(dp(10.))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(t!("settings-signature-design-zoom")),
                    )
                    .child(slider)
                    .child(meta(t!("settings-signature-design-place"), t.text3)),
            )
            .into_any_element()
    }

    fn design_links(&self, t: &Theme, page: &DesignPage, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<AnyElement> = Vec::new();
        for (i, row) in page.rows.iter().enumerate() {
            let key = row.key;
            let name = network_name(row.network);
            let focus = row.input.read(cx).focus_handle(cx);
            let wrong = page.found(Finding::Link(i)).then(|| {
                t!(
                    "settings-signature-design-bad-link",
                    example = row.network.example()
                )
            });
            let hover = t.hover;
            let tool = |id: &'static str, cx: &mut Context<Self>| {
                small_button(t, (id, key))
                    .stop(self.stops.get((id, key), cx), t)
                    .hover(move |s| s.bg(hover))
            };
            let up = tool("design-link-up", cx)
                .labelled_tip(
                    t.dark,
                    t!("settings-signature-design-up", what = name.to_string()),
                    "",
                )
                .child(icon("up", 14., t.text2))
                .on_click(cx.listener(move |this, _, _, cx| this.raise_design_link(i, cx)));
            let remove = tool("design-link-remove", cx)
                .labelled_tip(
                    t.dark,
                    t!("settings-signature-design-remove", what = name.to_string()),
                    "",
                )
                .child(icon("x", 14., t.text2))
                .on_click(cx.listener(move |this, _, _, cx| this.remove_design_link(i, cx)));
            rows.push(
                div()
                    .flex()
                    .items_start()
                    .gap(dp(10.))
                    .px(dp(16.))
                    .py(dp(8.))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(dp(10.))
                            .w(dp(128.))
                            .h(dp(36.))
                            .child(gpui::img(network_icon(row.network)).size(dp(24.)))
                            .child(
                                div()
                                    .min_w(dp(0.))
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(name),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(dp(0.))
                            .flex()
                            .flex_col()
                            .gap(dp(6.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .h(dp(36.))
                                    .px(dp(11.))
                                    .rounded(dp(9.))
                                    .bg(t.hover)
                                    .border_1()
                                    .border_color(if wrong.is_some() { t.amber } else { t.border })
                                    .relative()
                                    .child(div().w_full().min_w(dp(0.)).child(row.input.clone()))
                                    .child(self.stops.reveal_for(&focus, 9., t)),
                            )
                            .children(
                                wrong.map(|why| finding_line(t, ("design-link-wrong", key), why)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(dp(6.))
                            .h(dp(36.))
                            // Its room stays, so the fields line up.
                            .child(if i > 0 {
                                up.into_any_element()
                            } else {
                                div().w(dp(32.)).into_any_element()
                            })
                            .child(remove),
                    )
                    .into_any_element(),
            );
        }
        let full = page.rows.len() >= MAX_LINKS;
        let places = Network::ALL.iter().enumerate().map(|(i, network)| {
            let network = *network;
            let id = ("design-link-add", i);
            div()
                .id(id)
                .role(Role::Button)
                .aria_disabled(full)
                .stop(self.stops.get(id, cx).pill(), t)
                .flex_none()
                .size(dp(26.))
                .rounded_full()
                .labelled_tip(
                    t.dark,
                    t!(
                        "settings-signature-design-add-link",
                        place = network_name(network).to_string()
                    ),
                    "",
                )
                .child(gpui::img(network_icon(network)).size(dp(26.)))
                .when(full, |d| d.opacity(crate::theme::DISABLED))
                .when(!full, |d| {
                    d.cursor_pointer()
                        .hover(|s| s.opacity(0.8))
                        .press_soft()
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.add_design_link(network, cx)),
                        )
                })
        });
        let places = div()
            .id("design-link-places")
            .role(Role::Group)
            .aria_label(t!("settings-signature-design-links"))
            .flex()
            .flex_wrap()
            .gap(dp(6.))
            .children(places);
        let says = if full {
            t!("settings-signature-design-links-full", n = MAX_LINKS as i64)
        } else {
            t!("settings-signature-design-links-detail")
        };
        rows.push(
            div()
                .flex()
                .flex_col()
                .gap(dp(10.))
                .px(dp(16.))
                .py(dp(12.))
                .child(places)
                .child(meta(says, t.text3))
                .into_any_element(),
        );
        group(t, Some(&t!("settings-signature-design-links")), rows)
    }

    fn design_button(&self, t: &Theme, page: &DesignPage, cx: &mut Context<Self>) -> AnyElement {
        let fields = BUTTON.map(|(id, label, _)| {
            let why = match id {
                "design-button-to" if page.found(Finding::ButtonTo) => {
                    Some(t!("settings-signature-design-button-no-link"))
                }
                "design-button-label" if page.found(Finding::ButtonLabel) => {
                    Some(t!("settings-signature-design-button-no-label"))
                }
                _ => None,
            };
            self.design_field(t, page, id, label, why, cx)
        });
        group(
            t,
            Some(&t!("settings-signature-design-button")),
            vec![field_grid().children(fields).into_any_element()],
        )
    }

    fn design_style(&self, t: &Theme, page: &DesignPage, cx: &mut Context<Self>) -> AnyElement {
        let style = &page.design.style;
        let mut rows = vec![self.design_accent(t, page, cx)];
        let fonts = Font::ALL.map(Font::name);
        let at = Font::ALL.iter().position(|f| *f == style.font);
        let label = t!("settings-signature-design-font");
        rows.push(row(
            t,
            &label,
            &t!("settings-signature-design-font-detail"),
            self.choice_tree(
                t,
                "design-font",
                &label,
                "",
                false,
                &fonts,
                None,
                at.unwrap_or(0),
                cx,
                |this, i, cx| this.change_design(cx, |design| design.style.font = Font::ALL[i]),
            ),
        ));
        rows.push(self.design_size(
            t,
            "design-text-size",
            t!("settings-signature-design-text-size"),
            style.size,
            cx,
            |design, size| design.style.size = size,
        ));
        let icons = [
            t!("settings-signature-design-icons-accent"),
            t!("settings-signature-design-icons-brand"),
            t!("settings-signature-design-icons-gray"),
            t!("settings-signature-design-icons-words"),
        ];
        let at = Icons::ALL.iter().position(|i| *i == style.icons);
        rows.push(self.design_choice(
            t,
            "design-icons",
            t!("settings-signature-design-icons"),
            &icons,
            at,
            cx,
            |design, i| design.style.icons = Icons::ALL[i],
        ));
        let letters = style.letters;
        let label = t!("settings-signature-design-letters");
        let detail = t!("settings-signature-design-letters-detail");
        rows.push(row(
            t,
            &label,
            &detail,
            switch(t, "design-letters", letters)
                .spoken(label.clone(), detail.clone())
                .stop(self.stops.get("design-letters", cx).round(10.5), t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change_design(cx, |design| design.style.letters = !letters)
                })),
        ));
        group(t, Some(&t!("settings-signature-design-style")), rows)
    }

    /// The accent: the logo's own colours first, then those there are, and any other typed.
    fn design_accent(&self, t: &Theme, page: &DesignPage, cx: &mut Context<Self>) -> AnyElement {
        let accent = color::parse(&page.design.style.accent);
        let own = page.logo_colors.iter().copied();
        let given = ACCENTS.iter().filter_map(|a| color::parse(a));
        let mut colors: Vec<Rgb> = Vec::new();
        for color in own.chain(given) {
            // A logo's blue beside ours would be two of one, unless ours is the one picked.
            let same = |c: &Rgb| *c == color || (alike(*c, color) && Some(color) != accent);
            if !colors.iter().any(same) {
                colors.push(color);
            }
        }
        let at = colors.iter().position(|c| Some(*c) == accent);
        let step = {
            let colors = colors.clone();
            move |this: &mut Self, by: isize, cx: &mut Context<Self>| {
                let last = colors.len() as isize - 1;
                let to = at.map_or(0, |at| (at as isize + by).clamp(0, last) as usize);
                if Some(to) != at {
                    this.set_design_accent(colors[to].to_string(), cx);
                }
            }
        };
        let back = step.clone();
        let count = colors.len();
        let swatches: Vec<_> = colors
            .into_iter()
            .enumerate()
            .map(|(i, color)| {
                let on = Some(color) == accent;
                let shown = crate::theme::c(
                    u32::from(color.0) << 16 | u32::from(color.1) << 8 | u32::from(color.2),
                    1.,
                );
                div()
                    .id(("design-accent", i))
                    .role(Role::RadioButton)
                    .aria_label(color.to_string())
                    .aria_toggled(on.into())
                    .aria_selected(on)
                    .aria_position_in_set(i + 1)
                    .aria_size_of_set(count)
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(dp(26.))
                    .rounded_full()
                    .border_2()
                    .border_color(if on {
                        t.text
                    } else {
                        gpui::transparent_black()
                    })
                    .cursor_pointer()
                    .child(
                        div()
                            .size(dp(18.))
                            .rounded_full()
                            .border_1()
                            .border_color(t.border_strong)
                            .bg(shown),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_design_accent(color.to_string(), cx)
                    }))
            })
            .collect();
        let label = t!("settings-signature-design-accent");
        let swatches = div()
            .id("design-accents")
            .role(Role::RadioGroup)
            .aria_label(label.clone())
            .stop(self.stops.get("design-accents", cx), t)
            .key_context("SettingsChoice")
            .on_action(cx.listener(move |this, _: &OptionNext, _, cx| step(this, 1, cx)))
            .on_action(cx.listener(move |this, _: &OptionPrev, _, cx| back(this, -1, cx)))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(2.))
            .children(swatches);
        let hex = page.field(HEX).map(|input| {
            let focus = input.read(cx).focus_handle(cx);
            div()
                .flex()
                .flex_none()
                .items_center()
                .w(dp(96.))
                .h(dp(30.))
                .px(dp(10.))
                .rounded(dp(8.))
                .bg(t.hover)
                .border_1()
                .border_color(t.border)
                .relative()
                .child(div().w_full().min_w(dp(0.)).child(input.clone()))
                .child(self.stops.reveal_for(&focus, 8., t))
        });
        // What the accent becomes where it is text, when that is another colour.
        let detail = match mirador_signature::check::accent_as_text(&page.design) {
            Some(ink) => t!(
                "settings-signature-design-accent-ink",
                color = ink.to_string()
            ),
            None => t!("settings-signature-design-accent-detail"),
        };
        stacked_row(
            t,
            &label,
            &detail,
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(dp(12.))
                .child(swatches)
                .children(hex),
        )
    }

    fn design_note(&self, t: &Theme, page: &DesignPage, cx: &mut Context<Self>) -> AnyElement {
        let field = self.design_field(t, page, NOTE.0, NOTE.1, None, cx);
        let card = div()
            .flex()
            .flex_col()
            .gap(dp(8.))
            .px(dp(16.))
            .py(dp(14.))
            .child(field)
            .child(meta(t!("settings-signature-design-note-detail"), t.text3));
        group(
            t,
            Some(&t!("settings-signature-design-note")),
            vec![card.into_any_element()],
        )
    }

    /// A row with a few options beside each other.
    #[allow(clippy::too_many_arguments)]
    fn design_choice(
        &self,
        t: &Theme,
        id: &'static str,
        label: SharedString,
        options: &[SharedString],
        at: Option<usize>,
        cx: &mut Context<Self>,
        pick: impl Fn(&mut Design, usize) + Clone + 'static,
    ) -> AnyElement {
        let options: Vec<&str> = options.iter().map(|o| o.as_ref()).collect();
        row(
            t,
            &label,
            "",
            self.choice_with(
                t,
                id,
                &label,
                &options,
                at.unwrap_or(0),
                cx,
                move |this, i, cx| {
                    let pick = pick.clone();
                    this.change_design(cx, move |design| pick(design, i))
                },
            ),
        )
    }

    fn design_size(
        &self,
        t: &Theme,
        id: &'static str,
        label: SharedString,
        size: Size,
        cx: &mut Context<Self>,
        pick: impl Fn(&mut Design, Size) + Clone + 'static,
    ) -> AnyElement {
        let sizes = [
            t!("settings-signature-design-small"),
            t!("settings-signature-design-medium"),
            t!("settings-signature-design-large"),
        ];
        let at = Size::ALL.iter().position(|s| *s == size);
        self.design_choice(t, id, label, &sizes, at, cx, move |design, i| {
            pick(design, Size::ALL[i])
        })
    }
}

/// The signatures of `settings`, as the designs go by them (`signature_designs`).
pub(super) fn signatures_of(settings: &crate::settings::Settings) -> Vec<(String, String)> {
    let signatures = settings.signatures.iter();
    signatures.map(|s| (s.id.clone(), s.html.clone())).collect()
}

/// What the preview's page is: mail's white, or the dark it is read on at night.
pub(super) fn preview_ground(dark: bool) -> u32 {
    if dark { 0x1e1e1e } else { 0xffffff }
}

/// The ids of a picture's Choose button and its bin.
fn slot_ids(slot: Slot) -> (&'static str, &'static str) {
    match slot {
        Slot::Photo => ("design-photo", "design-photo-remove"),
        Slot::Logo => ("design-logo", "design-logo-remove"),
        Slot::Banner => ("design-banner", "design-banner-remove"),
    }
}

/// A square button with an icon, as the signature's Delete is.
fn small_button(t: &Theme, id: impl Into<gpui::ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(dp(32.))
        .rounded(dp(8.))
        .border_1()
        .border_color(t.border)
        .cursor_pointer()
        .press_soft()
}

/// Fields two beside each other, or one where there is no room for two.
fn field_grid() -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap_x(dp(14.))
        .gap_y(dp(12.))
        .px(dp(16.))
        .py(dp(14.))
}

/// What needs a look, beside what it is about.
fn finding_line(t: &Theme, id: impl Into<gpui::ElementId>, says: SharedString) -> Stateful<Div> {
    div()
        .flex()
        .items_start()
        .gap(dp(6.))
        .child(
            div()
                .flex_none()
                .pt(dp(2.))
                .child(icon("alert", 12., t.amber)),
        )
        .child(meta(says.clone(), t.text2).flex_1().min_w(dp(0.)))
        .id(id)
        .role(Role::Status)
        .aria_live(gpui::Live::Polite)
        .aria_label(says)
}

fn finding_row(t: &Theme, id: &'static str, says: SharedString) -> AnyElement {
    div()
        .px(dp(16.))
        .py(dp(10.))
        .child(finding_line(t, id, says))
        .into_any_element()
}

/// Whether two colours can hardly be told apart as swatches.
fn alike(a: Rgb, b: Rgb) -> bool {
    a.0.abs_diff(b.0)
        .max(a.1.abs_diff(b.1))
        .max(a.2.abs_diff(b.2))
        <= 16
}

fn layout_name(layout: Layout) -> SharedString {
    match layout {
        Layout::Classic => t!("settings-signature-design-classic"),
        Layout::Columns => t!("settings-signature-design-columns"),
        Layout::Reversed => t!("settings-signature-design-reversed"),
        Layout::Stacked => t!("settings-signature-design-stacked"),
        Layout::Centered => t!("settings-signature-design-centered"),
        Layout::Compact => t!("settings-signature-design-compact"),
    }
}

/// A small picture of a layout: a round photo, a line for each line of text, the accent's
/// bar where the layout has one.
fn layout_picture(t: &Theme, layout: Layout) -> Div {
    let face = || {
        div()
            .flex_none()
            .size(dp(13.))
            .rounded_full()
            .bg(t.text3.opacity(0.75))
    };
    let line = |width: f32, strong: bool| {
        div()
            .flex_none()
            .w(dp(width))
            .h(dp(2.))
            .rounded(dp(1.))
            .bg(if strong {
                t.text2
            } else {
                t.text3.opacity(0.6)
            })
    };
    let bar = || div().flex_none().w(dp(1.5)).h(dp(22.)).bg(t.violet);
    let lines = || {
        div()
            .flex()
            .flex_col()
            .gap(dp(3.))
            .child(line(20., true))
            .child(line(15., false))
            .child(line(23., false))
            .child(line(18., false))
    };
    let across = || div().flex().items_center().gap(dp(5.));
    let down = || div().flex().flex_col().gap(dp(4.));
    let drawn = match layout {
        Layout::Classic => across().child(face()).child(bar()).child(lines()),
        Layout::Columns => across()
            .child(
                down()
                    .child(face())
                    .child(line(17., true))
                    .child(line(12., false)),
            )
            .child(bar())
            .child(lines()),
        Layout::Reversed => across().child(lines()).child(bar()).child(face()),
        Layout::Stacked => down()
            .child(face())
            .child(line(24., true))
            .child(line(36., false)),
        Layout::Centered => down()
            .items_center()
            .child(face())
            .child(line(24., true))
            .child(line(36., false)),
        Layout::Compact => down().child(line(24., true)).child(line(42., false)),
    };
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(t.surface)
        .child(drawn)
}

#[cfg(test)]
#[path = "settings_signature_design_tests.rs"]
mod tests;
