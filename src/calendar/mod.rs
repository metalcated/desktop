//! The calendar, beside the mail: month, week, day and agenda views of the calendars on
//! CalDAV servers, by link and on this device. The engine (`crates/mirador-calendar`) knows
//! what an event is and how a server is asked; `desk` keeps the calendars and syncs them;
//! `pane` is the screen, drawn where the list and the reader are (`Mirador::render_main`).
//!
//! - `layout`, `form`, `words`: where events go, what the editor makes, and how it is all
//!   said; none of them draws.
//! - `net`, `signin`, `keys`: the way to the network, signing in on Microsoft's or Google's
//!   page, and the system's keychain.
//! - `phone`: what a phone or computer set up from here gets; `computer`: the same, coming
//!   from another computer.
//! - `grids`, `side`: the views, and the column with the small month and the calendars.
//! - `sheets`, `editor`, `popup`: an event's card, the questions, the event editor, adding
//!   an account, and the menus they open.

mod computer;
mod desk;
mod editor;
mod form;
mod grids;
mod keys;
mod layout;
mod net;
mod pane;
mod phone;
mod popup;
mod prefs;
mod sample;
mod sheets;
mod side;
mod signin;
#[cfg(test)]
pub(crate) mod tests;
mod words;

pub use desk::{Desk, DeskEvent, Found, here};
pub use pane::{Login, Pane, PaneEvent, bindings};
pub use prefs::{Prefs, came_with_mail, current as prefs, edit as edit_prefs, set as set_prefs};
pub use signin::{Provider, with_calendars};
pub use words::{answer_note, span as span_words, title as title_words};

/// The account a reminder's notification is under, where mail's have an account's id: a
/// click on it opens the calendar.
pub const NOTICES: &str = "calendar";
