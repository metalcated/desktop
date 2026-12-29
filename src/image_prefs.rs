//! Remote images, held back unless asked for: Settings › Reading › Load remote images is off
//! until someone turns it on, and the accounts whose mail loads them although it is off.
//! Only the desktop app's, kept in `remote-images.json` in the data folder and in the backup
//! (`settings_backup.rs`). The switch itself and the senders whose images always load are the
//! engine's (`Settings::load_images`, `Settings::images_from`).
//!
//! The engine has the switch on by default, and every settings file says so, whether anyone
//! chose it or not. So the first launch of a version with this file turns it off once
//! (`start`), and from then on it stays as it is set.

use std::collections::{BTreeMap, BTreeSet};

use mirador_core::settings::Settings;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImagePrefs {
    /// Load remote images was turned off here once: what it says now is someone's choice.
    held_back: bool,
    /// The accounts, by id, whose mail loads its remote images with the switch off.
    accounts: BTreeSet<String>,
}

/// The accounts' switches as a backup has them: by address, as ids are each computer's own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByAddress {
    accounts: BTreeMap<String, bool>,
}

impl ImagePrefs {
    pub fn is_on(&self, account: &str) -> bool {
        self.accounts.contains(account)
    }

    /// Turns `account`'s on or off. Whether that changed anything.
    pub fn set(&mut self, account: &str, on: bool) -> bool {
        if on {
            self.accounts.insert(account.to_string())
        } else {
            self.accounts.remove(account)
        }
    }

    /// `old`'s choice is `new`'s from now on: the same account, under another id. Whether
    /// that changed anything.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        self.set(old, false) && self.set(new, true)
    }

    /// The switch of each of `accounts` (id and address).
    pub fn for_backup<'a>(&self, accounts: impl Iterator<Item = (&'a str, &'a str)>) -> ByAddress {
        ByAddress {
            accounts: accounts
                .map(|(id, address)| (address.trim().to_lowercase(), self.is_on(id)))
                .collect(),
        }
    }

    /// Sets the switches a backup has of `accounts` (id and address); one it does not know
    /// keeps its own. Whether that changed anything.
    pub fn restore<'a>(
        &mut self,
        from: &ByAddress,
        accounts: impl Iterator<Item = (&'a str, &'a str)>,
    ) -> bool {
        let mut changed = false;
        for (id, address) in accounts {
            if let Some(on) = from.accounts.get(&address.trim().to_lowercase()) {
                changed |= self.set(id, *on);
            }
        }
        changed
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::folders::data_file("remote-images.json")
}

fn load() -> ImagePrefs {
    path()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// The preferences as the app starts, with Load remote images turned off in `settings` the
/// first time. `read`: whether `settings` came from the file (`settings::load_checked`).
/// Without it they are the engine's defaults, whose switch is on: never taken for a choice.
///
/// The first time, both files are written before the app goes on, once in its life here:
/// the settings first, so that a crash in between only turns the switch off again.
pub fn start(settings: &mut Settings, read: bool) -> ImagePrefs {
    let mut prefs = load();
    if read && prefs.held_back {
        return prefs;
    }
    settings.load_images = false;
    if prefs.held_back {
        return prefs;
    }
    prefs.held_back = true;
    if crate::window_frame::kept() {
        // Settings that could not be read are left as they are on disk.
        let saved = !read || (crate::settings::save(settings).is_ok() && crate::settings::flush());
        if saved {
            SAVING.set(prefs.clone());
            write();
        }
    }
    prefs
}

/// The preferences to save: the last change wins, whichever save finishes last.
static SAVING: crate::folders::Latest<ImagePrefs> = crate::folders::Latest::new();

fn write() {
    let Some(path) = path() else {
        return;
    };
    if SAVING.write(&path, serde_json::to_vec).is_err() {
        eprintln!("mirador: could not save which accounts load remote images");
    }
}

/// Saves them off the main thread, written whole or not at all.
pub fn save(prefs: &ImagePrefs) {
    if !crate::window_frame::kept() {
        return;
    }
    SAVING.set(prefs.clone());
    std::thread::spawn(write);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_goes_by_its_new_id_once_it_changes_and_only_when_it_was_on() {
        let mut prefs = ImagePrefs::default();
        assert!(!prefs.rename("ab", "cd") && !prefs.is_on("cd"));
        assert!(prefs.set("ab", true) && !prefs.set("ab", true));
        assert!(prefs.rename("ab", "cd"));
        assert!(prefs.is_on("cd") && !prefs.is_on("ab"));
    }

    #[test]
    fn a_backup_sets_the_accounts_it_knows_by_address_and_no_other() {
        let mut from = ImagePrefs::default();
        from.set("1", true);
        let file = from.for_backup([("1", "Ana@Example.com"), ("2", "bo@example.com")].into_iter());
        let file: ByAddress = serde_json::from_value(serde_json::to_value(file).unwrap()).unwrap();
        // There the accounts have other ids, and one the file does not know.
        let mut here = ImagePrefs::default();
        here.set("y", true);
        here.set("z", true);
        let accounts = [
            ("x", "ana@example.com "),
            ("y", "bo@example.com"),
            ("z", "cy@example.com"),
        ];
        assert!(here.restore(&file, accounts.into_iter()));
        assert!(here.is_on("x") && !here.is_on("y") && here.is_on("z"));
        assert!(!here.restore(&file, accounts.into_iter()));
    }
}
