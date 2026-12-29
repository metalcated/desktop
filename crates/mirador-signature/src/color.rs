//! Colours that read wherever a signature is opened: on white, and on the near-black mail
//! apps use at night, which show a signature's colours as they are.

/// The dark a mail app reads mail on.
pub const DARK: Rgb = Rgb(0x1e, 0x1e, 0x1e);
pub const WHITE: Rgb = Rgb(0xff, 0xff, 0xff);
/// The ink on a light accent.
const INK: Rgb = Rgb(0x16, 0x15, 0x1c);
/// Text that says less: read at 4.5:1 on white and 3.6:1 on the dark.
pub const MUTED: Rgb = Rgb(0x76, 0x76, 0x76);

/// The least contrast text in colour has on white, and on the dark. No colour reaches 4.5
/// on both; most mail is read on white.
const ON_WHITE: f32 = 4.5;
const ON_DARK: f32 = 3.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl std::fmt::Display for Rgb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

/// "#6c4df6", "6C4DF6" or "#64f", as someone types or pastes it.
pub fn parse(text: &str) -> Option<Rgb> {
    let hex = text.trim().trim_start_matches('#');
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(Rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)),
        3 => {
            let twice = |shift: u32| ((value >> shift) & 0xf) as u8 * 0x11;
            Some(Rgb(twice(8), twice(4), twice(0)))
        }
        _ => None,
    }
}

/// How light a colour is, from 0 to 1 (WCAG's relative luminance).
pub fn luminance(Rgb(r, g, b): Rgb) -> f32 {
    let linear = |c: u8| {
        let c = f32::from(c) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn mixed(a: Rgb, b: Rgb, part: f32) -> Rgb {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * part).round() as u8;
    Rgb(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

/// `accent` as text: itself where it reads on white and on the dark, else as little darker
/// or lighter as it takes.
pub fn as_text(accent: Rgb) -> Rgb {
    let toward = if contrast(accent, WHITE) < ON_WHITE {
        Rgb(0, 0, 0)
    } else if contrast(accent, DARK) < ON_DARK {
        WHITE
    } else {
        return accent;
    };
    (1..=100)
        .map(|n| mixed(accent, toward, n as f32 / 100.))
        .find(|c| contrast(*c, WHITE) >= ON_WHITE && contrast(*c, DARK) >= ON_DARK)
        .unwrap_or(MUTED)
}

/// White or near-black, whichever reads better on `fill`; white where it reads well enough,
/// as brands have it.
pub fn ink_on(fill: Rgb) -> Rgb {
    if contrast(fill, WHITE) >= 3.5 || contrast(fill, WHITE) >= contrast(fill, INK) {
        WHITE
    } else {
        INK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_read_as_people_write_it() {
        assert_eq!(parse(" #6C4DF6 "), Some(Rgb(0x6c, 0x4d, 0xf6)));
        assert_eq!(parse("6c4df6"), Some(Rgb(0x6c, 0x4d, 0xf6)));
        assert_eq!(parse("#fa0"), Some(Rgb(0xff, 0xaa, 0)));
        for wrong in ["", "#", "#12345", "red", "#+12345", "#12345g"] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn every_accent_reads_as_text_on_white_and_on_dark() {
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(17) {
                    let accent = Rgb(r as u8, g as u8, b as u8);
                    let text = as_text(accent);
                    assert!(contrast(text, WHITE) >= ON_WHITE, "{accent} {text}");
                    assert!(contrast(text, DARK) >= ON_DARK, "{accent} {text}");
                    let ink = ink_on(accent);
                    assert!(contrast(ink, accent) >= 3.5, "{accent} {ink}");
                }
            }
        }
        // One that reads already is left alone.
        let ours = parse(crate::ACCENT).unwrap();
        assert_eq!(as_text(ours), ours);
        assert!(contrast(MUTED, WHITE) >= 4.5 && contrast(MUTED, DARK) >= 3.6);
    }
}
