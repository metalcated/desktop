//! Signatures made in the designer (Settings › Composing › Design signature): what each was
//! made from, so it opens in the designer again, and the way from a design to a signature.
//!
//! The signature itself is the engine's, as any other: HTML in the settings, its pictures
//! kept by `signature_pictures`. What it was made from is only the desktop app's, in
//! `signature-designs.json` in the data folder, and in the backup (`settings_backup.rs`).
//! A design goes by its signature's id and by the HTML it made: the id finds it on this
//! computer, the HTML on another, where a backup gives signatures new ids. HTML that
//! changed since was edited by hand, which the designer says before it replaces it.
//!
//! What the designs are is `mirador_signature`'s, which knows nothing of this app.

use mirador_core::signature_pictures;
use mirador_signature::check::{Finding, Seen, check};
use mirador_signature::html::{Pictures, Shown, render};
use mirador_signature::picture::{self, Looks, Ready};
use mirador_signature::{Design, Icons, color, links};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// One signature's design.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The signature's id (`settings::Signature`).
    pub signature: String,
    /// The SHA-256 of the HTML it made.
    made: String,
    pub design: Design,
}

/// The designs of the signatures there are, one each.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Designs {
    #[serde(deserialize_with = "each")]
    designs: Vec<Kept>,
}

/// The designs of a file, less those that can't be read: one from a newer version, say.
fn each<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<Kept>, D::Error> {
    let every = Vec::<serde_json::Value>::deserialize(from)?;
    let read = |one| serde_json::from_value(one).ok();
    Ok(every.into_iter().filter_map(read).collect())
}

/// The most a backup carries of designs, their pictures included: a backup file has a limit
/// of its own (8 MB), and the signatures themselves are in it whatever happens to these.
const BACKUP_AT_MOST: usize = 3 * 1024 * 1024;

fn hash(bytes: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

impl Designs {
    /// Signature `id`'s design, and whether `html`, the signature as it is now, is still
    /// what the design made. From a file: to be held to its limits (`Design::tidy`) before
    /// it is used.
    pub fn of(&self, id: &str, html: &str) -> Option<(&Design, bool)> {
        let kept = self.designs.iter().find(|k| k.signature == id)?;
        Some((&kept.design, kept.made == hash(html.as_bytes())))
    }

    /// Keeps `design`, which made `html`, for signature `id`: what was kept for it until now.
    pub fn keep(&mut self, id: &str, html: &str, design: Design) -> Option<Kept> {
        let kept = Kept {
            signature: id.to_string(),
            made: hash(html.as_bytes()),
            design,
        };
        self.put(id, Some(kept))
    }

    /// Puts `kept` (from `keep`) in signature `id`'s place, or nothing there.
    fn put(&mut self, id: &str, kept: Option<Kept>) -> Option<Kept> {
        let at = self.designs.iter().position(|k| k.signature == id);
        let before = at.map(|at| self.designs.remove(at));
        self.designs.extend(kept);
        before
    }

    /// Lets go of the designs of signatures that are gone.
    fn only(&mut self, signatures: &[(String, String)]) {
        self.designs
            .retain(|k| signatures.iter().any(|(id, _)| *id == k.signature));
    }

    /// The designs a backup carries: of `signatures` (id and HTML) that are still as they
    /// were made, as far as there is room.
    fn for_backup(&self, signatures: &[(String, String)]) -> Designs {
        let mut room = BACKUP_AT_MOST;
        let fits = |k: &&Kept| {
            let size = serde_json::to_vec(k).map_or(usize::MAX, |json| json.len());
            let fits = size <= room;
            if fits {
                room -= size;
            }
            fits
        };
        let as_made = |k: &&Kept| {
            signatures
                .iter()
                .any(|(id, html)| *id == k.signature && k.made == hash(html.as_bytes()))
        };
        Designs {
            designs: self
                .designs
                .iter()
                .filter(as_made)
                .filter(fits)
                .cloned()
                .collect(),
        }
    }

    /// Takes a backup's designs for the signatures here that they made.
    fn restore(&mut self, file: Designs, signatures: &[(String, String)]) {
        for (id, html) in signatures {
            let made = hash(html.as_bytes());
            if let Some(kept) = file.designs.iter().find(|k| k.made == made) {
                self.keep(id, html, kept.design.clone());
            }
        }
    }
}

thread_local! {
    /// The designs, read the first time they are asked for. The main thread's: Settings and
    /// the backup are the only ones to ask.
    static KEPT: RefCell<Option<Designs>> = const { RefCell::new(None) };
    /// A design left unsaved when the Settings window closed, for when it opens again.
    static LEFT: RefCell<Option<Left>> = const { RefCell::new(None) };
}

/// A design left unsaved: the signature it is for (`None`: a new one), its account, and the
/// design as it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    pub signature: Option<String>,
    pub account: String,
    pub design: Design,
}

pub fn leave(left: Left) {
    LEFT.set(Some(left));
}

/// The design left for signature `id` of `account`, once.
pub fn take_left(id: Option<&str>, account: &str) -> Option<Design> {
    LEFT.with_borrow_mut(|left| {
        left.take_if(|l| l.signature.as_deref() == id && (id.is_some() || l.account == account))
            .map(|l| l.design)
    })
}

/// Screenshots and the sample data keep nothing, and tests have no file.
fn path() -> Option<std::path::PathBuf> {
    (crate::window_frame::kept() && !cfg!(test))
        .then(|| crate::folders::data_file("signature-designs.json"))
        .flatten()
}

fn load(path: &std::path::Path) -> Designs {
    let read = std::fs::read(path).ok();
    read.and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn read<T>(f: impl FnOnce(&Designs) -> T) -> T {
    KEPT.with_borrow_mut(|kept| {
        f(kept.get_or_insert_with(|| path().map(|path| load(&path)).unwrap_or_default()))
    })
}

static SAVING: crate::folders::Latest<Designs> = crate::folders::Latest::new();

/// Changes the designs and saves them. `signatures`: the ids and the HTML of those there
/// are, whose designs are kept.
fn change<T>(
    signatures: &[(String, String)],
    cx: &gpui::App,
    f: impl FnOnce(&mut Designs) -> T,
) -> T {
    let mut designs = read(Designs::clone);
    let out = f(&mut designs);
    designs.only(signatures);
    if let Some(path) = path() {
        SAVING.set(designs.clone());
        cx.background_executor()
            .spawn(async move {
                if let Err(error) = SAVING.write(&path, serde_json::to_vec) {
                    eprintln!("mirador: the signature's design was not saved: {error}");
                }
            })
            .detach();
    }
    KEPT.set(Some(designs));
    out
}

/// `Designs::keep`, saved.
pub fn keep(
    id: &str,
    html: &str,
    design: Design,
    signatures: &[(String, String)],
    cx: &gpui::App,
) -> Option<Kept> {
    change(signatures, cx, |designs| designs.keep(id, html, design))
}

/// Undo: what `keep` took the place of, back in it.
pub fn put_back(id: &str, kept: Option<Kept>, signatures: &[(String, String)], cx: &gpui::App) {
    change(signatures, cx, |designs| designs.put(id, kept));
}

/// What the backup carries, when there is anything.
pub fn for_backup(signatures: &[(String, String)]) -> Option<Designs> {
    let designs = read(|designs| designs.for_backup(signatures));
    (!designs.designs.is_empty()).then_some(designs)
}

pub fn restore(file: Designs, signatures: &[(String, String)], cx: &gpui::App) {
    change(signatures, cx, |designs| designs.restore(file, signatures));
}

/// One picture of a signature, as it is kept and sent.
#[derive(Clone, Debug)]
struct Part {
    /// What the signature points to it with (`signature_pictures::src`).
    src: String,
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    looks: Looks,
}

impl Part {
    fn new(ready: &Ready, looks: Looks) -> Option<Part> {
        let (bytes, ..) = signature_pictures::prepare(&ready.png).ok()?;
        Some(Part {
            src: signature_pictures::src(&hash(&bytes)),
            bytes,
            width: ready.width,
            height: ready.height,
            looks,
        })
    }

    fn shown(&self) -> Shown {
        Shown {
            src: self.src.clone(),
            width: self.width,
            height: self.height,
        }
    }
}

/// Pictures made already, by what they were made from, so that a change to a line of text
/// makes none of them again.
#[derive(Default)]
pub struct Made(Mutex<HashMap<u64, Option<Arc<Part>>>>);

/// The most kept made: moving a photo about makes one at every step.
const MADE_AT_MOST: usize = 64;

impl Made {
    fn get(
        &self,
        from: impl std::hash::Hash,
        make: impl FnOnce() -> Option<(Ready, Looks)>,
    ) -> Option<Arc<Part>> {
        use std::hash::{DefaultHasher, Hasher as _};
        let mut hasher = DefaultHasher::new();
        from.hash(&mut hasher);
        let key = hasher.finish();
        let lock = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(made) = lock().get(&key) {
            return made.clone();
        }
        let made = make()
            .and_then(|(ready, looks)| Part::new(&ready, looks))
            .map(Arc::new);
        let mut kept = lock();
        if kept.len() >= MADE_AT_MOST {
            kept.clear();
        }
        kept.insert(key, made.clone());
        made
    }
}

/// A design made into a signature. Nothing of it is saved until `adopt`.
#[derive(Clone, Default)]
pub struct Baked {
    /// The signature, cleaned as the engine keeps it.
    pub html: String,
    pub findings: Vec<Finding>,
    photo: Option<Arc<Part>>,
    logo: Option<Arc<Part>>,
    banner: Option<Arc<Part>>,
    icons: Vec<Option<Arc<Part>>>,
}

/// Makes `design` into a signature. It takes a few milliseconds a picture: off the main
/// thread while someone types.
pub fn bake(design: &Design, made: &Made) -> Baked {
    let photo = design.photo.as_ref().and_then(|photo| {
        let place = [photo.zoom, photo.x, photo.y].map(f32::to_bits);
        let from = (0, &photo.source, photo.shape as u8, photo.size as u8, place);
        made.get(from, || picture::photo(photo))
    });
    let logo = design.logo.as_ref().and_then(|logo| {
        let room = design.logo_room();
        let from = (1, &logo.source, room, logo.ground as u8);
        made.get(from, || picture::logo(logo, room))
    });
    let banner = design
        .banner
        .as_ref()
        .and_then(|banner| made.get((2, &banner.source), || picture::banner(&banner.source)));
    let fill = match design.style.icons {
        Icons::Accent => color::parse(&design.style.accent),
        Icons::Gray => Some(color::MUTED),
        Icons::Brand | Icons::Words => None,
    };
    let icons: Vec<Option<Arc<Part>>> = design
        .links
        .iter()
        .map(|link| {
            if design.style.icons == Icons::Words || links::address(link).is_none() {
                return None;
            }
            let side = design.style.size.icon();
            let from = (3, link.network as u8, fill.map(|c| [c.0, c.1, c.2]), side);
            made.get(from, || {
                Some((picture::icon(link.network, fill, side), Looks::default()))
            })
        })
        .collect();
    let shown = |part: &Option<Arc<Part>>| part.as_ref().map(|p| p.shown());
    let html = render(
        design,
        &Pictures {
            photo: shown(&photo),
            logo: shown(&logo),
            banner: shown(&banner),
            icons: icons.iter().map(shown).collect(),
        },
    );
    let looks = |part: &Option<Arc<Part>>| part.as_ref().map(|p| p.looks).unwrap_or_default();
    let findings = check(
        design,
        &Seen {
            photo: looks(&photo),
            logo: looks(&logo),
            logo_width: logo.as_ref().map(|p| p.shown().width),
            banner: looks(&banner),
        },
    );
    Baked {
        html: if design.is_empty() {
            String::new()
        } else {
            crate::signature::clean(&html)
        },
        findings,
        photo,
        logo,
        banner,
        icons,
    }
}

impl Baked {
    fn parts(&self) -> impl Iterator<Item = &Arc<Part>> {
        [&self.photo, &self.logo, &self.banner]
            .into_iter()
            .chain(&self.icons)
            .flatten()
    }

    /// The signature as the Preview shows it (`signature::for_display`), its pictures from
    /// here: they are not kept yet.
    pub fn for_display(&self) -> String {
        use base64::Engine as _;
        crate::signature::for_display_with(&self.html, |src| {
            let part = self.parts().find(|p| p.src == src)?;
            let kind = match part.bytes.starts_with(&[0xff, 0xd8]) {
                true => "jpeg",
                false => "png",
            };
            let data = base64::engine::general_purpose::STANDARD.encode(&part.bytes);
            Some(format!("data:image/{kind};base64,{data}"))
        })
    }

    /// The photo as it goes out, a PNG or a JPEG.
    pub fn photo(&self) -> Option<&[u8]> {
        self.photo.as_ref().map(|p| p.bytes.as_slice())
    }

    pub fn logo(&self) -> Option<&[u8]> {
        self.logo.as_ref().map(|p| p.bytes.as_slice())
    }

    pub fn banner(&self) -> Option<&[u8]> {
        self.banner.as_ref().map(|p| p.bytes.as_slice())
    }

    /// Keeps the pictures the signature points to, as those of any signature: false when one
    /// could not be written.
    pub fn adopt(&self) -> bool {
        self.parts()
            .all(|part| signature_pictures::adopt(&part.bytes).is_some())
    }
}

#[cfg(test)]
#[path = "signature_designs_tests.rs"]
mod tests;
