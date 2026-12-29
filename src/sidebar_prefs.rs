//! The sidebar's preferences that only the desktop app has, kept in `sidebar.json` in the
//! data folder (the mailboxes it hides are in the shared settings, `sidebar_hidden`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarPrefs {
    /// A section with hidden mailboxes ends with a row saying how many ("4 hidden"), to
    /// show them for now. Off, they come back from Settings › Appearance › Sidebar, or a
    /// right-click on the row while it is there.
    pub hidden_row: bool,
    /// The Space switcher at the bottom of the sidebar while there are fewer than two
    /// Spaces: Home (every account) and +, to make one. With two Spaces or more it always
    /// shows. Off, the sidebar is as it was before Spaces; back on from Settings › Spaces.
    pub show_space_switcher: bool,
    /// The slim sidebar, a strip of icons left of the sidebar: the accounts, mail and the
    /// calendar (`rail.rs`).
    pub slim: bool,
    /// The sidebar's Accounts section, while the slim sidebar has the accounts too
    /// (`lists_accounts`).
    pub accounts: bool,
}

impl SidebarPrefs {
    /// Whether the sidebar has its Accounts section: always without the slim sidebar, as
    /// nothing else would lead to an account with the pointer then.
    pub fn lists_accounts(&self) -> bool {
        self.accounts || !self.slim
    }

    /// Whether the sidebar has its Calendar row, above Settings: only without the slim
    /// sidebar, which has the calendar's icon.
    pub fn lists_calendar(&self) -> bool {
        !self.slim
    }
}

impl Default for SidebarPrefs {
    fn default() -> Self {
        SidebarPrefs {
            hidden_row: true,
            show_space_switcher: true,
            slim: true,
            accounts: true,
        }
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::folders::data_file("sidebar.json")
}

/// The saved preferences; the defaults where none are saved (or the file isn't understood).
pub fn load() -> SidebarPrefs {
    crate::window_frame::kept()
        .then(path)
        .flatten()
        .and_then(|path| std::fs::read(path).ok())
        .map(|bytes| parse(&bytes))
        .unwrap_or_default()
}

fn parse(bytes: &[u8]) -> SidebarPrefs {
    serde_json::from_slice(bytes).unwrap_or_default()
}

/// The preferences to save: the last change wins, whichever save finishes last.
static SAVING: crate::folders::Latest<SidebarPrefs> = crate::folders::Latest::new();

/// Saves them off the main thread, written whole or not at all.
pub fn save(prefs: SidebarPrefs) {
    let Some(path) = path().filter(|_| crate::window_frame::kept()) else {
        return;
    };
    SAVING.set(prefs);
    std::thread::spawn(move || {
        if SAVING.write(&path, serde_json::to_vec).is_err() {
            eprintln!("mirador: could not save the sidebar's preferences");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hidden_row_shows_unless_turned_off() {
        assert!(SidebarPrefs::default().hidden_row);
        assert!(parse(b"{}").hidden_row);
        assert!(!parse(br#"{"hidden_row":false}"#).hidden_row);
        assert!(parse(b"not json").hidden_row);
    }

    #[test]
    fn the_space_switcher_shows_unless_turned_off() {
        assert!(SidebarPrefs::default().show_space_switcher);
        // Saved before there was the setting: on.
        assert!(parse(br#"{"hidden_row":false}"#).show_space_switcher);
        assert!(!parse(br#"{"show_space_switcher":false}"#).show_space_switcher);
    }

    #[test]
    fn a_file_from_before_the_slim_sidebar_has_it_and_the_accounts_in_both() {
        let older = parse(br#"{"hidden_row":false,"show_space_switcher":false}"#);
        assert!(older.slim && older.accounts && older.lists_accounts());
        assert!(!parse(br#"{"slim":false}"#).slim);
    }

    #[test]
    fn the_accounts_leave_the_sidebar_only_for_the_slim_one() {
        let prefs = |slim, accounts| SidebarPrefs {
            slim,
            accounts,
            ..SidebarPrefs::default()
        };
        assert!(!prefs(true, false).lists_accounts());
        assert!(prefs(true, true).lists_accounts());
        // With no slim sidebar they stay, whatever was picked, and the pick is kept.
        assert!(prefs(false, false).lists_accounts());
    }
}
