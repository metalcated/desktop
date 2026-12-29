//! How the calendar is shown and what a new event starts with. Kept in `calendar.json` in the
//! data folder, and in the backup (`settings_backup.rs`). The calendars themselves are not
//! here: they are in the encrypted store (`desk`).

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Day,
    ThreeDays,
    WorkWeek,
    Week,
    #[default]
    Month,
    Agenda,
}

impl View {
    pub const ALL: [View; 6] = [
        View::Day,
        View::ThreeDays,
        View::WorkWeek,
        View::Week,
        View::Month,
        View::Agenda,
    ];

    pub fn name(self) -> gpui::SharedString {
        match self {
            View::Day => t!("calendar-view-day"),
            View::ThreeDays => t!("calendar-view-three-days"),
            View::WorkWeek => t!("calendar-view-work-week"),
            View::Week => t!("calendar-view-week"),
            View::Month => t!("calendar-view-month"),
            View::Agenda => t!("calendar-view-agenda"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// The view shown last.
    pub view: View,
    /// Whether the column with the small month and the calendars shows.
    pub side: bool,
    /// Whether reminders are notified on this computer.
    pub reminders: bool,
    /// What a new event reminds of, in minutes before (`None`: nothing).
    pub alarm: Option<i64>,
    /// The calendar the last new event went in: the next one starts there. This computer's
    /// own id for it, so it is not in a backup.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calendar: Option<String>,
    /// The mail accounts, by id, whose calendars came with them once, or were not wanted:
    /// they do not come again by themselves. This computer's own too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub with_mail: Vec<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            view: View::Month,
            side: true,
            reminders: true,
            alarm: Some(15),
            calendar: None,
            with_mail: Vec::new(),
        }
    }
}

impl Prefs {
    pub fn for_backup(&self) -> Self {
        Prefs {
            calendar: None,
            with_mail: Vec::new(),
            ..self.clone()
        }
    }

    /// Out of a backup: new events still go in this computer's own calendar.
    pub fn restored(self) -> Self {
        let own = current();
        Prefs {
            calendar: own.calendar,
            with_mail: own.with_mail,
            ..self
        }
    }
}

static CURRENT: Mutex<Option<Prefs>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    /// Each test's own: they run side by side.
    static TEST: std::cell::RefCell<Prefs> = std::cell::RefCell::new(Prefs::default());
}

fn path() -> Option<std::path::PathBuf> {
    // Test copies and screenshots leave the real one alone.
    crate::window_frame::kept()
        .then(|| crate::folders::data_file("calendar.json"))
        .flatten()
}

/// The choices as they are now, read from disk the first time.
pub fn current() -> Prefs {
    #[cfg(test)]
    if cfg!(test) {
        return TEST.with(|p| p.borrow().clone());
    }
    let mut current = CURRENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    current
        .get_or_insert_with(|| {
            path()
                .and_then(|path| std::fs::read(path).ok())
                .map(|bytes| serde_json::from_slice(&bytes).unwrap_or_default())
                .unwrap_or_default()
        })
        .clone()
}

/// Takes `prefs` from now on, and remembers them.
pub fn set(prefs: Prefs) {
    #[cfg(test)]
    if cfg!(test) {
        TEST.with(|p| *p.borrow_mut() = prefs);
        return;
    }
    let mut current = CURRENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if current.as_ref() == Some(&prefs) {
        return;
    }
    *current = Some(prefs.clone());
    drop(current);
    let Some(path) = path() else { return };
    std::thread::spawn(move || {
        let written = serde_json::to_vec(&prefs)
            .map_err(std::io::Error::other)
            .and_then(|json| crate::folders::write_whole(&path, &json));
        if written.is_err() {
            eprintln!("mirador: could not save the calendar's preferences");
        }
    });
}

/// The calendars of the mail account `account` are here, or were not wanted: they do not come
/// with its mail again.
pub fn came_with_mail(account: &str) {
    edit(|prefs| {
        if !prefs.with_mail.iter().any(|a| a == account) {
            prefs.with_mail.push(account.to_string());
        }
    });
}

pub fn edit(change: impl FnOnce(&mut Prefs)) {
    let mut prefs = current();
    change(&mut prefs);
    set(prefs);
}
