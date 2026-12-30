//! Mirador's calendar engine, without any UI, network, disk or keychain of its own.
//!
//! - `ics`: iCalendar text as a tree that keeps everything in it, and back.
//! - `time`, `recur`: times in their zones, and the dates a repeating rule gives.
//! - `event`, `object`: an event as a person sees it, its series with the occurrences
//!   changed on their own, and the changes a person makes to them.
//! - `dav`: CalDAV servers and calendars by link, through the app's own `Transport`.
//! - `graph`: Microsoft 365 and Outlook.com, the same way.
//! - `book`: every calendar the app has, with the changes the servers don't have yet, and
//!   what a sync does.

pub mod book;
pub mod dav;
pub mod event;
#[cfg(any(test, feature = "testing"))]
pub mod fake;
#[cfg(any(test, feature = "testing"))]
pub mod fake_graph;
pub mod graph;
pub mod ics;
pub mod object;
pub mod recur;
pub mod time;

pub use jiff;
pub use url::Url;
