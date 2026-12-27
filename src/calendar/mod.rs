//! The calendar, beside the mail: month, week, day and agenda views of the calendars on
//! CalDAV servers, by link and on this device. The engine (`crates/nimbra-calendar`) knows
//! what an event is and how a server is asked; `desk` keeps the calendars and syncs them;
//! `pane` is the screen, drawn where the list and the reader are (`Nimbra::render_main`).
//!
//! - `layout`, `form`, `words`: where events go, what the editor makes, and how it is all
//!   said; none of them draws.
//! - `grids`, `side`: the views, and the column with the small month and the calendars.
//! - `sheets`, `editor`, `popup`: an event's card, the questions, the event editor, adding
//!   an account, and the menus they open.

mod desk;
mod editor;
mod form;
mod grids;
mod layout;
mod net;
mod pane;
mod popup;
mod prefs;
mod sample;
mod sheets;
mod side;
#[cfg(test)]
mod tests;
mod words;

pub use desk::{Desk, DeskEvent, fresh_uid, here};
pub use pane::{Login, NewEvent, Pane, PaneEvent, bindings};
pub use prefs::{Prefs, current as prefs, set as set_prefs};
pub use words::{answer as answer_word, span as span_words, title as title_words};

/// The account a reminder's notification is under, where mail's have an account's id: a
/// click on it opens the calendar.
pub const NOTICES: &str = "calendar";
