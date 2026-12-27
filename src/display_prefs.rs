//! Settings › Appearance: how the interface follows the system's accessibility display
//! settings, whether the sidebar is see-through, and its icons' colours. Only the desktop
//! app's: kept in `display.json` in the data folder, and in the backup
//! (`settings_backup.rs`).
//!
//! - Follow the system's text size (off unless turned on, so an update changes nothing
//!   on screen): the interface is drawn at
//!   Interface size times the system's text size (`integration::DisplayOptions::text_scale`).
//! - Contrast: as the system asks (macOS Increase Contrast, a Windows contrast theme, a
//!   Linux desktop's high contrast through the Settings portal), or always increased, for
//!   desktops that have no such setting or don't tell (Hyprland, KDE's older portals).
//! - Sidebar transparency (on unless turned off): the desktop shows through the sidebar
//!   where the system lets it. Off, the sidebar is the theme's colour exactly.
//! - Transparency style: Frosted, the desktop blurred and without its colours (which tinted
//!   the sidebar in every colour of the picture), or Clear, what is behind the window as it is.
//! - Sidebar opacity: how much of the theme's colour is over it, in percent. At 100 the
//!   sidebar is as with transparency off.
//! - Sidebar icons (as each theme has them unless chosen): folders and labels each in their
//!   own colour, or all in one, in every theme but Custom, whose colours have their own
//!   choice for light and dark (`CustomPalette::sidebar_icons_plain`).

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// The interface's contrast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Contrast {
    /// As the system asks.
    #[default]
    System,
    /// Increased, whatever the system says.
    Increased,
}

/// The sidebar's folder and label icons, in every theme but Custom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidebarIcons {
    /// As the theme has them: one colour in Mono, each their own in the others.
    #[default]
    Theme,
    Multicolor,
    OneColor,
}

impl SidebarIcons {
    const ALL: [SidebarIcons; 3] = [
        SidebarIcons::Theme,
        SidebarIcons::Multicolor,
        SidebarIcons::OneColor,
    ];
}

/// What shows through the sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidebarStyle {
    /// The desktop picture, blurred and without its colours.
    #[default]
    Frosted,
    /// What is behind the window, as it is.
    Clear,
}

impl SidebarStyle {
    pub const ALL: [SidebarStyle; 2] = [SidebarStyle::Frosted, SidebarStyle::Clear];

    /// Whether there is a choice: on Windows the window is opaque, and the app draws the
    /// desktop picture itself (`wallpaper_windows`), so nothing else can show.
    pub fn offered() -> bool {
        !cfg!(target_os = "windows")
    }
}

/// How opaque the sidebar can be made, in percent. Under 10, macOS starts to pass clicks on
/// it to the window behind.
pub const OPACITY: std::ops::RangeInclusive<u8> = 10..=100;
/// As opaque as it always was.
const OPACITY_DEFAULT: u8 = 88;

/// A percent from a file, brought within `OPACITY`.
fn opacity<'de, D: serde::Deserializer<'de>>(from: D) -> Result<u8, D::Error> {
    let percent = <i64 as serde::Deserialize>::deserialize(from)?;
    let (least, most) = (i64::from(*OPACITY.start()), i64::from(*OPACITY.end()));
    Ok(percent.clamp(least, most) as u8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DisplayPrefs {
    pub follow_text_size: bool,
    pub contrast: Contrast,
    /// The desktop shows through the sidebar, where `opaque_sidebar` finds nothing against it.
    pub sidebar_transparency: bool,
    pub sidebar_style: SidebarStyle,
    /// In percent, within `OPACITY`.
    #[serde(deserialize_with = "opacity")]
    pub sidebar_opacity: u8,
    pub sidebar_icons: SidebarIcons,
}

impl Default for DisplayPrefs {
    fn default() -> Self {
        DisplayPrefs {
            follow_text_size: false,
            contrast: Contrast::System,
            sidebar_transparency: true,
            sidebar_style: SidebarStyle::Frosted,
            sidebar_opacity: OPACITY_DEFAULT,
            sidebar_icons: SidebarIcons::Theme,
        }
    }
}

static FOLLOW_TEXT_SIZE: AtomicBool = AtomicBool::new(false);
static INCREASED: AtomicBool = AtomicBool::new(false);
static SIDEBAR_TRANSPARENCY: AtomicBool = AtomicBool::new(true);
static SIDEBAR_CLEAR: AtomicBool = AtomicBool::new(false);
static SIDEBAR_OPACITY: AtomicU8 = AtomicU8::new(OPACITY_DEFAULT);
/// `SidebarIcons`, by its place in `SidebarIcons::ALL`.
static SIDEBAR_ICONS: AtomicU8 = AtomicU8::new(0);

#[cfg(test)]
thread_local! {
    /// Tests: each test's own (they run side by side, and Increased would change the
    /// colours another one checks).
    static TEST_PREFS: std::cell::Cell<DisplayPrefs> =
        std::cell::Cell::new(DisplayPrefs::default());
}

/// The choices as they are now.
pub fn current() -> DisplayPrefs {
    #[cfg(test)]
    if cfg!(test) {
        return TEST_PREFS.with(|p| p.get());
    }
    DisplayPrefs {
        follow_text_size: FOLLOW_TEXT_SIZE.load(Ordering::Relaxed),
        contrast: if INCREASED.load(Ordering::Relaxed) {
            Contrast::Increased
        } else {
            Contrast::System
        },
        sidebar_transparency: SIDEBAR_TRANSPARENCY.load(Ordering::Relaxed),
        sidebar_style: if SIDEBAR_CLEAR.load(Ordering::Relaxed) {
            SidebarStyle::Clear
        } else {
            SidebarStyle::Frosted
        },
        sidebar_opacity: SIDEBAR_OPACITY.load(Ordering::Relaxed),
        sidebar_icons: SidebarIcons::ALL[SIDEBAR_ICONS.load(Ordering::Relaxed) as usize],
    }
}

/// Reads the saved choices as the app starts. `NIMBRA_SIDEBAR_GLASS=frosted-40` (or
/// `clear-40`, or `off`) starts with that sidebar, for the sample data's screenshots, which
/// keep no preferences.
pub fn init() {
    let saved = load();
    let asked = std::env::var("NIMBRA_SIDEBAR_GLASS").ok();
    apply(
        asked
            .and_then(|glass| with_glass(saved, &glass))
            .unwrap_or(saved),
    );
}

/// `prefs` with the sidebar `NIMBRA_SIDEBAR_GLASS` asks for, if it reads.
fn with_glass(prefs: DisplayPrefs, glass: &str) -> Option<DisplayPrefs> {
    if glass == "off" {
        return Some(DisplayPrefs {
            sidebar_transparency: false,
            ..prefs
        });
    }
    let (style, percent) = glass.split_once('-')?;
    let percent = percent.parse().ok().filter(|p| OPACITY.contains(p))?;
    Some(DisplayPrefs {
        sidebar_transparency: true,
        sidebar_style: match style {
            "frosted" => SidebarStyle::Frosted,
            "clear" => SidebarStyle::Clear,
            _ => return None,
        },
        sidebar_opacity: percent,
        ..prefs
    })
}

/// Takes `prefs` from the next frame, and remembers them.
pub fn set(prefs: DisplayPrefs) {
    apply(prefs);
    save(prefs);
}

fn apply(prefs: DisplayPrefs) {
    #[cfg(test)]
    TEST_PREFS.with(|p| p.set(prefs));
    FOLLOW_TEXT_SIZE.store(prefs.follow_text_size, Ordering::Relaxed);
    INCREASED.store(prefs.contrast == Contrast::Increased, Ordering::Relaxed);
    SIDEBAR_TRANSPARENCY.store(prefs.sidebar_transparency, Ordering::Relaxed);
    SIDEBAR_CLEAR.store(
        prefs.sidebar_style == SidebarStyle::Clear,
        Ordering::Relaxed,
    );
    SIDEBAR_OPACITY.store(prefs.sidebar_opacity, Ordering::Relaxed);
    SIDEBAR_ICONS.store(prefs.sidebar_icons as u8, Ordering::Relaxed);
}

/// Whether the interface is drawn with increased contrast: chosen here, or asked by the
/// system.
pub fn increased_contrast() -> bool {
    current().contrast == Contrast::Increased
        || crate::integration::display_options().increase_contrast
}

/// Whether the sidebar is drawn opaque, without the desktop showing through it: Sidebar
/// transparency is off or its opacity whole, the system reduces transparency (Windows'
/// transparency effects are off; a Linux desktop gives windows no blur), or contrast is
/// increased.
pub fn opaque_sidebar() -> bool {
    let prefs = current();
    !prefs.sidebar_transparency
        || prefs.sidebar_opacity >= *OPACITY.end()
        || crate::integration::display_options().reduce_transparency
        || increased_contrast()
}

/// How opaque the sidebar's colour is over what shows through it (0 to 1).
pub fn sidebar_opacity() -> f32 {
    if opaque_sidebar() {
        1.
    } else {
        f32::from(current().sidebar_opacity) / 100.
    }
}

/// Whether what is behind the window shows through the sidebar as it is, rather than the
/// desktop picture blurred.
pub fn clear_sidebar() -> bool {
    SidebarStyle::offered() && !opaque_sidebar() && current().sidebar_style == SidebarStyle::Clear
}

/// The system's text size the interface is drawn at, in percent: the system's while it is
/// followed, else 100.
pub fn text_scale() -> u16 {
    if current().follow_text_size {
        crate::integration::display_options().text_scale
    } else {
        100
    }
}

fn prefs_path() -> Option<std::path::PathBuf> {
    crate::folders::data_file("display.json")
}

fn load() -> DisplayPrefs {
    crate::window_frame::kept()
        .then(prefs_path)
        .flatten()
        .and_then(|path| std::fs::read(path).ok())
        .map(|bytes| parse(&bytes))
        .unwrap_or_default()
}

fn parse(bytes: &[u8]) -> DisplayPrefs {
    serde_json::from_slice(bytes).unwrap_or_default()
}

/// Saves them off the main thread, written whole or not at all. A drag of the opacity's
/// slider saves many times a second: one write at a time, each of the newest choices, so an
/// older one never lands last.
fn save(prefs: DisplayPrefs) {
    use std::sync::{Mutex, PoisonError};
    static NEWEST: Mutex<Option<DisplayPrefs>> = Mutex::new(None);
    static WRITING: Mutex<()> = Mutex::new(());
    let Some(path) = prefs_path().filter(|_| crate::window_frame::kept()) else {
        return;
    };
    *NEWEST.lock().unwrap_or_else(PoisonError::into_inner) = Some(prefs);
    std::thread::spawn(move || {
        let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let newest = NEWEST.lock().unwrap_or_else(PoisonError::into_inner).take();
        let Some(prefs) = newest else {
            return;
        };
        let written = serde_json::to_vec(&prefs)
            .map_err(std::io::Error::other)
            .and_then(|json| crate::folders::write_whole(&path, &json));
        if written.is_err() {
            eprintln!("nimbra: could not save the display preferences");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_follow_the_system_unless_chosen_and_keep_what_they_dont_know() {
        assert_eq!(parse(b"{}"), DisplayPrefs::default());
        // Off unless turned on: a file without it (or none) leaves the size as it was.
        assert!(!parse(b"{}").follow_text_size);
        assert!(!DisplayPrefs::default().follow_text_size);
        assert_eq!(parse(b"not json"), DisplayPrefs::default());
        let prefs = DisplayPrefs {
            follow_text_size: false,
            contrast: Contrast::Increased,
            sidebar_transparency: false,
            sidebar_style: SidebarStyle::Clear,
            sidebar_opacity: 60,
            sidebar_icons: SidebarIcons::OneColor,
        };
        let json = serde_json::to_vec(&prefs).unwrap();
        assert_eq!(parse(&json), prefs);
        assert_eq!(
            String::from_utf8(json).unwrap(),
            r#"{"follow_text_size":false,"contrast":"increased","sidebar_transparency":false,"sidebar_style":"clear","sidebar_opacity":60,"sidebar_icons":"one_color"}"#
        );
        // A file this version can't read is the defaults.
        let newer = parse(br#"{"follow_text_size":false,"contrast":"maximum"}"#);
        assert_eq!(newer, DisplayPrefs::default());
    }

    #[test]
    fn a_file_from_before_sidebar_transparency_keeps_the_sidebar_see_through() {
        assert!(DisplayPrefs::default().sidebar_transparency);
        let older = parse(br#"{"follow_text_size":true,"contrast":"increased"}"#);
        assert!(older.sidebar_transparency);
        assert!(older.follow_text_size && older.contrast == Contrast::Increased);
        assert!(!parse(br#"{"sidebar_transparency":false}"#).sidebar_transparency);
    }

    #[test]
    fn a_file_from_before_the_opacity_keeps_the_sidebar_as_opaque_as_it_was() {
        let older = parse(br#"{"sidebar_transparency":true,"sidebar_icons":"one_color"}"#);
        assert_eq!(older.sidebar_opacity, 88);
        assert_eq!(older.sidebar_style, SidebarStyle::Frosted);
        // Off stays off, with the same waiting for when it is turned on.
        let off = parse(br#"{"sidebar_transparency":false}"#);
        assert!(!off.sidebar_transparency && off.sidebar_opacity == 88);
        // A percent out of range is brought into it, and loses nothing else.
        for (percent, read) in [
            (-5, 10),
            (0, 10),
            (10, 10),
            (37, 37),
            (100, 100),
            (400, 100),
        ] {
            let json = format!(r#"{{"sidebar_opacity":{percent},"follow_text_size":true}}"#);
            let prefs = parse(json.as_bytes());
            assert_eq!(prefs.sidebar_opacity, read, "{percent}");
            assert!(prefs.follow_text_size);
        }
    }

    #[test]
    fn screenshots_ask_for_a_sidebar() {
        let asked = |glass| {
            with_glass(DisplayPrefs::default(), glass).map(|prefs| {
                (
                    prefs.sidebar_transparency,
                    prefs.sidebar_style,
                    prefs.sidebar_opacity,
                )
            })
        };
        assert_eq!(asked("off"), Some((false, SidebarStyle::Frosted, 88)));
        assert_eq!(asked("clear-60"), Some((true, SidebarStyle::Clear, 60)));
        assert_eq!(asked("frosted-10"), Some((true, SidebarStyle::Frosted, 10)));
        for unread in ["", "clear", "clear-", "clear-5", "glass-50", "frosted-101"] {
            assert_eq!(asked(unread), None, "{unread}");
        }
    }

    #[test]
    fn the_sidebar_is_as_opaque_as_chosen_and_whole_once_solid() {
        let with = |prefs: DisplayPrefs| {
            set(prefs);
            let seen = (sidebar_opacity(), opaque_sidebar(), clear_sidebar());
            set(DisplayPrefs::default());
            seen
        };
        let some = DisplayPrefs {
            sidebar_opacity: 40,
            sidebar_style: SidebarStyle::Clear,
            ..DisplayPrefs::default()
        };
        assert_eq!(with(DisplayPrefs::default()), (0.88, false, false));
        assert_eq!(with(some), (0.4, false, SidebarStyle::offered()));
        // Solid at 100%, with transparency off and with increased contrast.
        for solid in [
            DisplayPrefs {
                sidebar_opacity: 100,
                ..some
            },
            DisplayPrefs {
                sidebar_transparency: false,
                ..some
            },
            DisplayPrefs {
                contrast: Contrast::Increased,
                ..some
            },
        ] {
            assert_eq!(with(solid), (1., true, false), "{solid:?}");
        }
    }

    #[test]
    fn a_file_from_before_sidebar_icons_keeps_each_themes_own() {
        let older = parse(br#"{"contrast":"increased","sidebar_transparency":false}"#);
        assert_eq!(older.sidebar_icons, SidebarIcons::Theme);
        assert!(!older.sidebar_transparency && older.contrast == Contrast::Increased);
        for (at, icons) in SidebarIcons::ALL.into_iter().enumerate() {
            assert_eq!(icons as usize, at);
            let prefs = DisplayPrefs {
                sidebar_icons: icons,
                ..DisplayPrefs::default()
            };
            assert_eq!(parse(&serde_json::to_vec(&prefs).unwrap()), prefs);
        }
    }
}
