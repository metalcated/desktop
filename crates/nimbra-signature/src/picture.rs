//! The signature's pictures: a photo cut to its shape, a logo with its empty edge cut off,
//! and the links' icons, each twice the size it is shown at, for sharp screens.
//!
//! Shapes are cut into the picture itself, with nothing around them: Outlook on Windows
//! rounds no corners, and a round photo stays round there and on any background.

use crate::color::{self, Rgb};
use crate::links::Network;
use crate::{Ground, Logo, Photo, Shape};
use image::imageops::{self, FilterType};
use image::{DynamicImage, Rgba, RgbaImage};

/// The largest file read.
pub const MAX_INPUT: usize = 20 * 1024 * 1024;
/// What decoding one may take.
const MAX_SIDE: u32 = 16_000;
const MAX_DECODED: u64 = 512 * 1024 * 1024;
/// The sides of what a design keeps to cut from again: enough for the largest photo zoomed
/// in, and for a logo or a banner twice its size.
const PHOTO_SIDE: u32 = 640;
const LOGO_SIDE: u32 = 800;
/// The most a kept source may be read at.
const MAX_SOURCE: usize = 4 * 1024 * 1024;
/// Smaller than this is no picture worth showing.
const LEAST_SIDE: u32 = 16;
/// A banner's width and height at most, as it is shown.
const BANNER: (u32, u32) = (300, 96);

/// Why a file could not be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Over `MAX_INPUT`.
    TooLarge,
    /// Not a PNG, JPEG, GIF or WebP picture.
    NotAPicture,
    /// Too few pixels to show.
    TooSmall,
}

/// A picture ready to go in the signature, and the size it is shown at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// A PNG, twice as large as it is shown where the source has the pixels.
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// How a picture will look, for `check`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Looks {
    /// Too few pixels for a sharp screen.
    pub soft: bool,
    /// Most of it can't be seen on white, or on the dark mail is read on at night.
    pub lost_on_white: bool,
    pub lost_on_dark: bool,
}

fn decode(bytes: &[u8]) -> Result<RgbaImage, Refused> {
    use image::ImageDecoder as _;
    if bytes.len() > MAX_INPUT {
        return Err(Refused::TooLarge);
    }
    let read = || -> image::ImageResult<DynamicImage> {
        let mut reader =
            image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        limits.max_alloc = Some(MAX_DECODED);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        // A phone's photo says which way is up.
        let turned = decoder.orientation().ok();
        let mut picture = DynamicImage::from_decoder(decoder)?;
        if let Some(turned) = turned {
            picture.apply_orientation(turned);
        }
        Ok(picture)
    };
    let picture = read().map_err(|_| Refused::NotAPicture)?;
    if picture.width() < LEAST_SIDE || picture.height() < LEAST_SIDE {
        return Err(Refused::TooSmall);
    }
    Ok(picture.to_rgba8())
}

fn see_through(picture: &RgbaImage) -> bool {
    picture.pixels().any(|p| p.0[3] < 255)
}

fn png(picture: &RgbaImage) -> Vec<u8> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let mut out = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut out, CompressionType::Best, FilterType::Adaptive);
    // Written to memory: it has nothing to fail at.
    let written = picture.write_with_encoder(encoder);
    debug_assert!(written.is_ok(), "{written:?}");
    out
}

/// The picture made smaller; never larger, which adds nothing but weight.
fn sized(picture: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    if (width, height) == picture.dimensions() {
        return picture.clone();
    }
    // Colour under see-through pixels must not bleed into the edge.
    let mut flat = picture.clone();
    for p in flat.pixels_mut() {
        let a = u16::from(p.0[3]);
        for c in &mut p.0[..3] {
            *c = ((u16::from(*c) * a + 127) / 255) as u8;
        }
    }
    let mut small = imageops::resize(&flat, width, height, FilterType::Lanczos3);
    for p in small.pixels_mut() {
        let a = u16::from(p.0[3]);
        for c in &mut p.0[..3] {
            *c = (u16::from(*c) * 255 + a / 2)
                .checked_div(a)
                .map_or(0, |c| c.min(255) as u8);
        }
    }
    small
}

/// `size` made to fit in `room`, its shape kept; never larger.
fn fitted((w, h): (u32, u32), room: (u32, u32)) -> (u32, u32) {
    let scale = 1f64
        .min(f64::from(room.0) / f64::from(w))
        .min(f64::from(room.1) / f64::from(h));
    let side = |s: u32| ((f64::from(s) * scale).round() as u32).max(1);
    (side(w), side(h))
}

/// Whether a kept source can still be used.
pub fn readable(source: &[u8]) -> bool {
    !source.is_empty() && source.len() <= MAX_SOURCE && decode(source).is_ok()
}

/// A kept source's width and height, in pixels.
pub fn dimensions(source: &[u8]) -> Option<(u32, u32)> {
    decode(source).ok().map(|picture| picture.dimensions())
}

/// A photo chosen from a file, as a design keeps it: upright, small, and with nothing else
/// the file carried (where and when it was taken).
pub fn photo_source(bytes: &[u8]) -> Result<Vec<u8>, Refused> {
    let picture = decode(bytes)?;
    // By its shorter side: the photo is cut square.
    let (w, h) = picture.dimensions();
    let scale = (f64::from(PHOTO_SIDE) / f64::from(w.min(h))).min(1.);
    let long = (f64::from(w.max(h)) * scale)
        .round()
        .min(4. * f64::from(PHOTO_SIDE)) as u32;
    let small = sized(
        &picture,
        fitted((w, h), (long, long)).0,
        fitted((w, h), (long, long)).1,
    );
    if see_through(&small) {
        return Ok(png(&small));
    }
    jpeg(small)
}

/// `picture`, which nothing shows through, as a JPEG.
fn jpeg(picture: RgbaImage) -> Result<Vec<u8>, Refused> {
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
    DynamicImage::ImageRgba8(picture)
        .to_rgb8()
        .write_with_encoder(encoder)
        .map_err(|_| Refused::NotAPicture)?;
    Ok(out)
}

/// A PNG source larger than this is a photo rather than a drawing: kept as a JPEG where
/// nothing shows through it, a fraction of the size.
const DRAWING: usize = 200 * 1024;

/// A logo or a banner chosen from a file, as a design keeps it: its empty edge cut off.
pub fn logo_source(bytes: &[u8]) -> Result<Vec<u8>, Refused> {
    let picture = trimmed(&decode(bytes)?);
    let (w, h) = fitted(picture.dimensions(), (LOGO_SIDE, LOGO_SIDE));
    let small = sized(&picture, w, h);
    let drawing = png(&small);
    if drawing.len() <= DRAWING || see_through(&small) {
        return Ok(drawing);
    }
    jpeg(small)
}

/// The colours a logo is made of, the one it has most of first: at most three, none of them
/// a grey, and no two alike. For the accent to be picked from.
pub fn colors(source: &[u8]) -> Vec<Rgb> {
    let Ok(picture) = decode(source) else {
        return Vec::new();
    };
    let (w, h) = fitted(picture.dimensions(), (96, 96));
    let small = sized(&picture, w, h);
    // By a coarse grid of colours, each with how many pixels it has and their sum.
    let mut found: std::collections::BTreeMap<[u8; 3], (u32, [u32; 3])> = Default::default();
    for p in small.pixels() {
        let [r, g, b, a] = p.0;
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        // Nor the pale mix where a colour meets the white around it.
        if a < 200 || most < 40 || u32::from(most - least) * 5 < u32::from(most) * 2 {
            continue;
        }
        let (count, sum) = found.entry([r >> 5, g >> 5, b >> 5]).or_default();
        *count += 1;
        for (sum, c) in sum.iter_mut().zip([r, g, b]) {
            *sum += u32::from(c);
        }
    }
    let mut found: Vec<(u32, [u32; 3])> = found.into_values().collect();
    found.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    // Fewer than this are the mixes where two colours meet.
    let enough = found.first().map_or(0, |(count, _)| count / 8).max(8);
    let mut colors: Vec<Rgb> = Vec::new();
    for (count, sum) in found {
        let [r, g, b] = sum.map(|c| ((c + count / 2) / count) as u8);
        let far = |other: &Rgb| {
            u32::from(other.0.abs_diff(r))
                + u32::from(other.1.abs_diff(g))
                + u32::from(other.2.abs_diff(b))
                > 90
        };
        if count > enough && colors.iter().all(far) {
            colors.push(Rgb(r, g, b));
        }
        if colors.len() == 3 {
            break;
        }
    }
    colors
}

/// `picture` without the edge that is all see-through, or all one colour (a logo on a white
/// sheet), so it lines up with the text beside it.
fn trimmed(picture: &RgbaImage) -> RgbaImage {
    let (w, h) = picture.dimensions();
    let corner = *picture.get_pixel(0, 0);
    let clear = corner.0[3] < 8;
    let empty = |p: &Rgba<u8>| {
        if clear {
            p.0[3] < 8
        } else {
            p.0.iter().zip(corner.0).all(|(a, b)| a.abs_diff(b) <= 6)
        }
    };
    // A picture with its own ground (a photo, a badge) has corners that differ.
    let corners = [(w - 1, 0), (0, h - 1), (w - 1, h - 1)];
    if !corners
        .iter()
        .all(|(x, y)| empty(picture.get_pixel(*x, *y)))
    {
        return picture.clone();
    }
    let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
    for (x, y, p) in picture.enumerate_pixels() {
        if !empty(p) {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
    }
    if left > right || right - left < LEAST_SIDE || bottom - top < LEAST_SIDE / 2 {
        return picture.clone();
    }
    imageops::crop_imm(picture, left, top, right - left + 1, bottom - top + 1).to_image()
}

/// How much of a pixel is inside a square of `side` with corners of `radius`, from 0 to 1.
fn inside(x: u32, y: u32, side: (f32, f32), radius: f32) -> f32 {
    let from_middle = |at: u32, side: f32| (at as f32 + 0.5 - side / 2.).abs();
    let out = |at: u32, side: f32| from_middle(at, side) - (side / 2. - radius);
    let (dx, dy) = (out(x, side.0), out(y, side.1));
    let past = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius;
    (0.5 - past).clamp(0., 1.)
}

fn round_corners(picture: &mut RgbaImage, radius: f32) {
    let side = (picture.width() as f32, picture.height() as f32);
    for (x, y, p) in picture.enumerate_pixels_mut() {
        p.0[3] = (f32::from(p.0[3]) * inside(x, y, side, radius)).round() as u8;
    }
}

/// The square of the source a photo shows: left, top and side, in its pixels.
fn part(photo: &Photo, (w, h): (u32, u32)) -> (u32, u32, u32) {
    let shorter = w.min(h);
    let side =
        ((shorter as f32 / photo.zoom.clamp(1., crate::MAX_ZOOM)).round() as u32).clamp(1, shorter);
    let place = |along: f32, room: u32| {
        let free = room - side;
        ((free as f32 * along.clamp(0., 1.)).round() as u32).min(free)
    };
    (place(photo.x, w), place(photo.y, h), side)
}

/// The photo as the signature has it. `None` when its source can't be read.
pub fn photo(photo: &Photo) -> Option<(Ready, Looks)> {
    let source = decode(&photo.source).ok()?;
    let (left, top, side) = part(photo, source.dimensions());
    let shown = photo.side();
    let cut = imageops::crop_imm(&source, left, top, side, side).to_image();
    // Made larger only where the shape needs the pixels: a smooth edge.
    let full = shown * 2;
    let mut picture = if side >= full {
        sized(&cut, full, full)
    } else {
        imageops::resize(&cut, full, full, FilterType::CatmullRom)
    };
    match photo.shape {
        Shape::Round => round_corners(&mut picture, full as f32 / 2.),
        Shape::Rounded => round_corners(&mut picture, full as f32 * 0.14),
        Shape::Square => {}
    }
    let looks = Looks {
        soft: side < shown * 3 / 2,
        ..Looks::default()
    };
    let ready = Ready {
        png: png(&picture),
        width: shown,
        height: shown,
    };
    Some((ready, looks))
}

/// The logo as the signature has it, in at most `room` (`Design::logo_room`).
pub fn logo(logo: &Logo, room: (u32, u32)) -> Option<(Ready, Looks)> {
    let source = decode(&logo.source).ok()?;
    let (ground, over) = match logo.ground {
        Ground::None => (None, 0),
        Ground::White => (Some(color::WHITE), 6),
        Ground::Dark => (Some(Rgb(0x16, 0x15, 0x1c)), 6),
    };
    let shown = fitted(source.dimensions(), (room.0 - 2 * over, room.1 - 2 * over));
    let full = fitted(source.dimensions(), (shown.0 * 2, shown.1 * 2));
    let picture = sized(&source, full.0, full.1);
    let mut looks = Looks {
        soft: full.0 < shown.0 * 3 / 2,
        lost_on_white: lost(&picture, color::WHITE),
        lost_on_dark: lost(&picture, color::DARK),
    };
    let Some(ground) = ground else {
        let ready = Ready {
            png: png(&picture),
            width: shown.0,
            height: shown.1,
        };
        return Some((ready, looks));
    };
    // It is seen on its ground wherever that is.
    let on_ground = lost(&picture, ground);
    looks.lost_on_white = on_ground;
    looks.lost_on_dark = on_ground;
    let edge = (over as f32 * full.0 as f32 / shown.0 as f32).round() as u32;
    let mut sheet = RgbaImage::from_pixel(
        full.0 + 2 * edge,
        full.1 + 2 * edge,
        Rgba([ground.0, ground.1, ground.2, 255]),
    );
    imageops::overlay(&mut sheet, &picture, i64::from(edge), i64::from(edge));
    round_corners(&mut sheet, edge as f32);
    let ready = Ready {
        png: png(&sheet),
        width: shown.0 + 2 * over,
        height: shown.1 + 2 * over,
    };
    Some((ready, looks))
}

/// The banner as the signature has it.
pub fn banner(source: &[u8]) -> Option<(Ready, Looks)> {
    let source = decode(source).ok()?;
    let shown = fitted(source.dimensions(), BANNER);
    let full = fitted(source.dimensions(), (shown.0 * 2, shown.1 * 2));
    let looks = Looks {
        soft: full.0 < shown.0 * 3 / 2,
        ..Looks::default()
    };
    let ready = Ready {
        png: png(&sized(&source, full.0, full.1)),
        width: shown.0,
        height: shown.1,
    };
    Some((ready, looks))
}

/// Whether most of what can be seen of a see-through picture melts into `ground`.
fn lost(picture: &RgbaImage, ground: Rgb) -> bool {
    if !see_through(picture) {
        return false;
    }
    let drawn = picture.pixels().filter(|p| p.0[3] >= 128);
    let (mut all, mut gone) = (0u32, 0u32);
    for p in drawn {
        all += 1;
        let [r, g, b, _] = p.0;
        gone += u32::from(color::contrast(Rgb(r, g, b), ground) < 1.6);
    }
    all > 0 && gone * 2 > all
}

/// A place's mark, white where the ink goes on a filled disc: 128 pixels a side.
fn mark(network: Network) -> &'static [u8] {
    macro_rules! glyph {
        ($name:literal) => {
            include_bytes!(concat!("../glyphs/", $name, ".png"))
        };
    }
    match network {
        Network::LinkedIn => glyph!("linkedin"),
        Network::X => glyph!("x"),
        Network::GitHub => glyph!("github"),
        Network::Instagram => glyph!("instagram"),
        Network::Facebook => glyph!("facebook"),
        Network::YouTube => glyph!("youtube"),
        Network::WhatsApp => glyph!("whatsapp"),
        Network::Telegram => glyph!("telegram"),
        Network::TikTok => glyph!("tiktok"),
        Network::Bluesky => glyph!("bluesky"),
        Network::Mastodon => glyph!("mastodon"),
        Network::Threads => glyph!("threads"),
        Network::Discord => glyph!("discord"),
        Network::Medium => glyph!("medium"),
        Network::Behance => glyph!("behance"),
        Network::Dribbble => glyph!("dribbble"),
        Network::Pinterest => glyph!("pinterest"),
        Network::Website => glyph!("globe"),
    }
}

/// A link's icon, `side` as it is shown: a disc of `fill` (its own colour with `None`) with
/// the place's mark on it.
pub fn icon(network: Network, fill: Option<Rgb>, side: u32) -> Ready {
    let fill = fill.unwrap_or(network.brand());
    let ink = color::ink_on(fill);
    let full = side * 2;
    let mark = image::load_from_memory(mark(network)).map(DynamicImage::into_luma8);
    let mark = mark.map(|m| imageops::resize(&m, full, full, FilterType::Lanczos3));
    let picture = RgbaImage::from_fn(full, full, |x, y| {
        let inked = mark
            .as_ref()
            .map_or(0., |m| f32::from(m.get_pixel(x, y).0[0]) / 255.);
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * inked).round();
        let disc = inside(x, y, (full as f32, full as f32), full as f32 / 2.);
        Rgba([
            mix(fill.0, ink.0) as u8,
            mix(fill.1, ink.1) as u8,
            mix(fill.2, ink.2) as u8,
            (disc * 255.).round() as u8,
        ])
    });
    Ready {
        png: png(&picture),
        width: side,
        height: side,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Size;

    fn file(picture: &RgbaImage) -> Vec<u8> {
        png(picture)
    }

    fn read(png: &[u8]) -> RgbaImage {
        image::load_from_memory(png).unwrap().to_rgba8()
    }

    #[test]
    fn a_round_photo_has_nothing_in_its_corners_and_is_whole_in_the_middle() {
        let source = RgbaImage::from_fn(900, 1200, |x, y| {
            Rgba([(x % 256) as u8, (y % 256) as u8, 90, 255])
        });
        let kept = photo_source(&file(&source)).unwrap();
        assert_eq!(read(&kept).dimensions(), (640, 853));
        for shape in Shape::ALL {
            let (ready, looks) = photo(&Photo {
                source: kept.clone(),
                shape,
                size: Size::Large,
                ..Default::default()
            })
            .unwrap();
            let picture = read(&ready.png);
            assert_eq!((ready.width, picture.width()), (96, 192));
            assert_eq!(picture.get_pixel(0, 0).0[3] == 0, shape != Shape::Square);
            assert_eq!(picture.get_pixel(96, 96).0[3], 255);
            assert!(picture.get_pixel(96, 0).0[3] >= 200, "{shape:?}");
            assert_eq!(looks, Looks::default());
        }
    }

    #[test]
    fn a_photo_is_cut_where_it_is_placed() {
        // Four quarters, each its own colour.
        let source = RgbaImage::from_fn(400, 400, |x, y| {
            Rgba([
                if x < 200 { 0 } else { 255 },
                if y < 200 { 0 } else { 255 },
                0,
                255,
            ])
        });
        let at = |x: f32, y: f32| {
            let (ready, _) = photo(&Photo {
                source: file(&source),
                shape: Shape::Square,
                zoom: 2.,
                x,
                y,
                ..Default::default()
            })
            .unwrap();
            let [r, g, ..] = read(&ready.png).get_pixel(80, 80).0;
            (r > 128, g > 128)
        };
        assert_eq!(at(0., 0.), (false, false));
        assert_eq!(at(1., 0.), (true, false));
        assert_eq!(at(1., 1.), (true, true));
    }

    #[test]
    fn a_small_photo_zoomed_in_is_said_to_be_soft() {
        let source = file(&RgbaImage::from_pixel(120, 120, Rgba([200, 90, 40, 255])));
        let looks = |zoom: f32| {
            let small = Photo {
                source: source.clone(),
                zoom,
                ..Default::default()
            };
            photo(&small).unwrap().1.soft
        };
        assert!(!looks(1.));
        assert!(looks(2.));
    }

    #[test]
    fn a_logo_loses_its_empty_edge_and_keeps_its_shape() {
        for ground in [Rgba([0, 0, 0, 0]), Rgba([255, 255, 255, 255])] {
            let mut sheet = RgbaImage::from_pixel(1000, 1000, ground);
            for y in 400..600 {
                for x in 100..900 {
                    sheet.put_pixel(x, y, Rgba([30, 90, 200, 255]));
                }
            }
            let kept = logo_source(&file(&sheet)).unwrap();
            assert_eq!(read(&kept).dimensions(), (800, 200));
            let kept = Logo {
                source: kept,
                ..Default::default()
            };
            let (ready, looks) = logo(&kept, (160, 44)).unwrap();
            assert_eq!((ready.width, ready.height), (160, 40));
            assert_eq!(read(&ready.png).dimensions(), (320, 80));
            assert_eq!(looks, Looks::default());
        }
    }

    #[test]
    fn a_dark_see_through_logo_is_lost_at_night_until_it_stands_on_white() {
        let mut mark = RgbaImage::from_pixel(300, 100, Rgba([0, 0, 0, 0]));
        for y in 0..100 {
            for x in 0..200 {
                mark.put_pixel(x, y, Rgba([20, 20, 24, 255]));
            }
        }
        let with = |ground: Ground| {
            let mark = Logo {
                source: file(&mark),
                ground,
                ..Default::default()
            };
            logo(&mark, (160, 44)).unwrap()
        };
        let (_, looks) = with(Ground::None);
        assert!(looks.lost_on_dark && !looks.lost_on_white);
        let (ready, looks) = with(Ground::White);
        assert!(!looks.lost_on_dark && !looks.lost_on_white);
        let picture = read(&ready.png);
        assert_eq!(picture.get_pixel(0, 0).0[3], 0);
        assert_eq!(picture.get_pixel(picture.width() - 14, 40).0, [255; 4]);
        assert!(ready.height <= 44 && ready.width <= 160);
        assert!(with(Ground::Dark).1.lost_on_dark);
    }

    #[test]
    fn every_place_has_an_icon_with_its_mark_on_a_disc() {
        for network in Network::ALL {
            let ready = icon(network, None, 24);
            let picture = read(&ready.png);
            assert_eq!(picture.dimensions(), (48, 48));
            assert_eq!(picture.get_pixel(0, 0).0[3], 0);
            let fill = network.brand();
            let filled = picture
                .pixels()
                .filter(|p| p.0[..3] == [fill.0, fill.1, fill.2]);
            assert!(filled.count() > 300, "{network:?}");
            let inked = picture.pixels().filter(|p| p.0 == [255; 4]).count();
            assert!(inked > 60, "{network:?} {inked}");
            assert!(ready.png.len() < 6_000, "{network:?} {}", ready.png.len());
        }
    }

    #[test]
    fn what_is_no_picture_is_refused() {
        assert_eq!(photo_source(b"hello"), Err(Refused::NotAPicture));
        let dot = file(&RgbaImage::from_pixel(4, 4, Rgba([0, 0, 0, 255])));
        assert_eq!(logo_source(&dot), Err(Refused::TooSmall));
        assert_eq!(
            photo_source(&vec![0; MAX_INPUT + 1]),
            Err(Refused::TooLarge)
        );
        assert!(!readable(b"") && !readable(b"hello"));
    }

    #[test]
    fn a_banner_is_shown_at_most_as_wide_as_a_phone() {
        let wide = file(&RgbaImage::from_pixel(1200, 300, Rgba([9, 120, 90, 255])));
        let (ready, looks) = banner(&wide).unwrap();
        assert_eq!((ready.width, ready.height), (300, 75));
        assert!(!looks.soft);
        let small = file(&RgbaImage::from_pixel(200, 50, Rgba([9, 120, 90, 255])));
        let (ready, looks) = banner(&small).unwrap();
        assert_eq!((ready.width, ready.height), (200, 50));
        assert!(looks.soft);
    }

    #[test]
    fn a_logos_colours_are_offered_and_its_greys_are_not() {
        let mut logo = RgbaImage::from_pixel(200, 100, Rgba([255, 255, 255, 255]));
        for (x, _, p) in logo.enumerate_pixels_mut() {
            match x {
                20..100 => *p = Rgba([20, 90, 200, 255]),
                100..140 => *p = Rgba([230, 120, 20, 255]),
                140..180 => *p = Rgba([60, 60, 64, 255]),
                _ => {}
            }
        }
        let near = |a: Rgb, b: Rgb| {
            a.0.abs_diff(b.0) < 4 && a.1.abs_diff(b.1) < 4 && a.2.abs_diff(b.2) < 4
        };
        match colors(&png(&logo)).as_slice() {
            [blue, orange] => assert!(
                near(*blue, Rgb(20, 90, 200)) && near(*orange, Rgb(230, 120, 20)),
                "{blue} {orange}"
            ),
            other => panic!("{other:?}"),
        }
        assert_eq!(colors(b"not a picture"), []);
    }

    #[test]
    fn a_large_photo_as_a_banner_is_kept_small() {
        // Noise, the worst there is for a PNG.
        let mut seed = 7u32;
        let noise = RgbaImage::from_fn(1600, 500, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let [r, g, b, _] = seed.to_be_bytes();
            Rgba([r, g, b, 255])
        });
        let kept = logo_source(&png(&noise)).unwrap();
        assert!(kept.starts_with(&[0xff, 0xd8]), "a JPEG");
        assert!(readable(&kept) && kept.len() < 400 * 1024, "{}", kept.len());
    }
}
