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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DisplayPrefs {
    pub follow_text_size: bool,
    pub contrast: Contrast,
    /// The desktop shows through the sidebar, where `opaque_sidebar` finds nothing against it.
    pub sidebar_transparency: bool,
    pub sidebar_icons: SidebarIcons,
}

impl Default for DisplayPrefs {
    fn default() -> Self {
        DisplayPrefs {
            follow_text_size: false,
            contrast: Contrast::System,
            sidebar_transparency: true,
            sidebar_icons: SidebarIcons::Theme,
        }
    }
}

static FOLLOW_TEXT_SIZE: AtomicBool = AtomicBool::new(false);
static INCREASED: AtomicBool = AtomicBool::new(false);
static SIDEBAR_TRANSPARENCY: AtomicBool = AtomicBool::new(true);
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
        sidebar_icons: SidebarIcons::ALL[SIDEBAR_ICONS.load(Ordering::Relaxed) as usize],
    }
}

/// Reads the saved choices as the app starts.
pub fn init() {
    apply(load());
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
    SIDEBAR_ICONS.store(prefs.sidebar_icons as u8, Ordering::Relaxed);
}

/// Whether the interface is drawn with increased contrast: chosen here, or asked by the
/// system.
pub fn increased_contrast() -> bool {
    current().contrast == Contrast::Increased
        || crate::integration::display_options().increase_contrast
}

/// Whether the sidebar is drawn opaque, without the desktop showing through it: Sidebar
/// transparency is off, the system reduces transparency (Windows' transparency effects are
/// off; a Linux desktop gives windows no blur), or contrast is increased.
pub fn opaque_sidebar() -> bool {
    !current().sidebar_transparency
        || crate::integration::display_options().reduce_transparency
        || increased_contrast()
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

/// Saves them off the main thread, written whole or not at all.
fn save(prefs: DisplayPrefs) {
    let Some(path) = prefs_path().filter(|_| crate::window_frame::kept()) else {
        return;
    };
    std::thread::spawn(move || {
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
            sidebar_icons: SidebarIcons::OneColor,
        };
        let json = serde_json::to_vec(&prefs).unwrap();
        assert_eq!(parse(&json), prefs);
        assert_eq!(
            String::from_utf8(json).unwrap(),
            r#"{"follow_text_size":false,"contrast":"increased","sidebar_transparency":false,"sidebar_icons":"one_color"}"#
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
