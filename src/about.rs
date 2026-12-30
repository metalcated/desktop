//! Mirador › About Mirador: the system About panel, with Mirador's icon (light or dark, as macOS
//! shows the app), its version, a line on its license, and links to the source.
// The panel is the Mac's: elsewhere these are not used yet.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

/// Mirador's page on its maker's site: here and in Settings › About.
pub const HOMEPAGE: &str = "https://metalcated.dev/mirador";
/// Where the source is, which the license asks to say.
pub const SOURCE: &str = "https://github.com/metalcated/mirador-desktop";
const LICENSE: &str = "https://github.com/metalcated/mirador-desktop/blob/main/LICENSE";
const CHANGELOG: &str = "https://github.com/metalcated/mirador-desktop/blob/main/CHANGELOG.md";
/// Whose work Mirador is, and their site: here and in Settings › About. The same in every
/// language.
pub const MAKER: &str = "© 2026 metalcated.dev";
pub const MAKER_SITE: &str = "https://metalcated.dev";
const MAKER_NAME: &str = "metalcated.dev";
/// The app Mirador is made from, credited here and in Settings › About.
// nimbra:keep
pub const MADE_FROM: &str = "https://github.com/nimbra-mail/desktop";
const MADE_FROM_NAME: &str = "Nimbra";
// nimbra:end

/// What is under the version as one string, and where each link sits in it, in UTF-16 units
/// (as AppKit counts them): whose work Mirador is and the app it is made from, the names
/// linked, then the links, then the license. The panel shows about nine lines and scrolls
/// for the rest, so the links come before the long text.
fn credits_text() -> (String, Vec<(usize, usize, &'static str)>) {
    let units = |s: &str| s.encode_utf16().count();
    let mut text = format!("{MAKER}\n{}", t!("system-about-based-on"));
    let mut ranges = Vec::new();
    for (name, url) in [(MAKER_NAME, MAKER_SITE), (MADE_FROM_NAME, MADE_FROM)] {
        if let Some(at) = text.find(name) {
            ranges.push((units(&text[..at]), units(name), url));
        }
    }
    let links = [
        (t!("settings-about-website"), HOMEPAGE),
        (t!("system-about-source-code"), SOURCE),
        (t!("system-about-license"), LICENSE),
        (t!("system-about-changelog"), CHANGELOG),
    ];
    for (i, (label, url)) in links.iter().enumerate() {
        // Two to a line: four don't fit the panel, and a "·" would be left at the end.
        text.push_str(match i {
            0 => "\n\n",
            2 => "\n",
            _ => "  ·  ",
        });
        ranges.push((units(&text), units(label), *url));
        text.push_str(label);
    }
    text.push_str("\n\n");
    text.push_str(&t!("system-about-credits"));
    (text, ranges)
}

#[cfg(target_os = "macos")]
pub fn show() {
    use objc2::runtime::AnyObject;
    use objc2::{Encode, Encoding, class, msg_send};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NSRange {
        location: usize,
        length: usize,
    }
    // SAFETY: NSRange's encoding on 64-bit macOS (two 64-bit unsigned fields), which the
    // `repr(C)` struct above matches.
    unsafe impl Encode for NSRange {
        const ENCODING: Encoding =
            Encoding::Struct("_NSRange", &[usize::ENCODING, usize::ENCODING]);
    }

    // SAFETY: main thread (a menu action); plain Foundation and AppKit calls on objects
    // made here, all of them autoreleased or owned by the panel.
    unsafe {
        let string = |s: &str| -> *mut AnyObject {
            let c = std::ffi::CString::new(s).unwrap_or_default();
            msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()]
        };
        let (text, links) = credits_text();
        let total = text.encode_utf16().count();

        let credits: *mut AnyObject = msg_send![class!(NSMutableAttributedString), alloc];
        let credits: *mut AnyObject = msg_send![credits, initWithString: string(&text)];
        let credits: *mut AnyObject = msg_send![credits, autorelease];

        // Centred, small, and in the secondary label colour, which follows light and dark.
        let style: *mut AnyObject = msg_send![class!(NSMutableParagraphStyle), new];
        let style: *mut AnyObject = msg_send![style, autorelease];
        let _: () = msg_send![style, setAlignment: 1isize]; // NSTextAlignmentCenter
        let _: () = msg_send![style, setLineSpacing: 2.0f64];
        let font: *mut AnyObject = msg_send![class!(NSFont), systemFontOfSize: 11.0f64];
        let colour: *mut AnyObject = msg_send![class!(NSColor), secondaryLabelColor];
        let all = NSRange {
            location: 0,
            length: total,
        };
        let _: () = msg_send![credits, addAttribute: string("NSFont"), value: font, range: all];
        let _: () = msg_send![credits, addAttribute: string("NSColor"), value: colour, range: all];
        let _: () =
            msg_send![credits, addAttribute: string("NSParagraphStyle"), value: style, range: all];
        for (start, length, url) in links {
            let address: *mut AnyObject = msg_send![class!(NSURL), URLWithString: string(url)];
            if address.is_null() {
                continue;
            }
            let range = NSRange {
                location: start,
                length,
            };
            let _: () =
                msg_send![credits, addAttribute: string("NSLink"), value: address, range: range];
        }

        // The panel's own keys. "Version" is the build number in brackets: left out, as
        // Mirador's is the same as its version.
        let version = env!("CARGO_PKG_VERSION");
        let keys = [
            string("ApplicationName"),
            string("ApplicationVersion"),
            string("Version"),
            string("Copyright"),
            string("Credits"),
        ];
        let values = [
            string("Mirador"),
            string(version),
            string(""),
            string(""),
            credits,
        ];
        let options: *mut AnyObject = msg_send![class!(NSDictionary),
            dictionaryWithObjects: values.as_ptr(),
            forKeys: keys.as_ptr(),
            count: keys.len()];

        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, activateIgnoringOtherApps: true];
        let _: () = msg_send![app, orderFrontStandardAboutPanelWithOptions: options];
    }
}

#[cfg(not(target_os = "macos"))]
pub fn show() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_link_covers_its_label() {
        let (text, links) = credits_text();
        let units: Vec<u16> = text.encode_utf16().collect();
        let labels: Vec<String> = links
            .iter()
            .map(|(start, length, _)| String::from_utf16(&units[*start..start + length]).unwrap())
            .collect();
        assert_eq!(
            labels,
            [
                MAKER_NAME,
                MADE_FROM_NAME,
                "Visit website",
                "Source code",
                "License",
                "Changelog"
            ]
        );
        // Named once, as the app this one is made from.
        assert_eq!(text.matches(MADE_FROM_NAME).count(), 1);
        assert!(text.starts_with(
            "© 2026 metalcated.dev\nBased on Nimbra, © 2026 Luan Gjokaj.\n\nVisit website  ·  Source code\nLicense  ·  Changelog\n\nMirador is free software"
        ));
    }
}
