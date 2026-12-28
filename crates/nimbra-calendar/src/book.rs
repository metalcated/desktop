//! Every calendar the app has: what the servers have of each, and the changes made here that
//! they don't have yet. What is shown is the first with the second made to it, so a change
//! shows at once, works offline, and goes when a server refuses it, with nothing to undo.
//!
//! The app keeps two kinds of record of it (`Index`, and `Files` for each calendar) and runs
//! `Job`s off its main thread: `job` takes what a sync needs, `Job::run` talks to the server
//! and touches nothing else, and `take` brings back what came of it.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use anyhow::{Result, anyhow, bail};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use url::Url;

use crate::dav::{self, Auth, Dav, Delta, Failure, File, Listed, Place, Transport};
use crate::event::{Draft, Person};
use crate::graph::{self, Graph};
use crate::object::{Change, Left, Object, Occurrence, Scope};

/// Google's CalDAV server.
pub const GOOGLE: &str = "https://apidata.googleusercontent.com/caldav/v2/";
/// The colours calendars get that say none of their own, in turn.
pub const COLORS: [u32; 8] = [
    0x7c5cff, 0x2f9bff, 0x1fa88a, 0xe0862b, 0xd9566a, 0xb35bd6, 0x5a8f29, 0x8a7a5c,
];
/// How often a change is tried again on a newer copy before it waits for the next sync.
const MOST_TRIES: usize = 4;

/// Where calendars come from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    /// The addresses the user is invited by there.
    #[serde(default)]
    pub emails: Vec<String>,
    /// The server sends invitations and answers itself.
    #[serde(default)]
    pub invites: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// On this device only.
    Here,
    /// A calendar by link, read only.
    Link { url: String },
    /// An account on a CalDAV server.
    Dav {
        /// The server the sign-in is for.
        address: String,
        home: String,
        user: String,
        /// The mail account whose password it signs in with, if not one of its own.
        #[serde(default)]
        mail: Option<String>,
    },
    /// A Microsoft 365 or Outlook.com account, by the address that signed in.
    Microsoft {
        user: String,
        /// The mail account whose sign-in it uses, if not one of its own.
        #[serde(default)]
        mail: Option<String>,
    },
    /// A Google account: CalDAV too, but signed in to on Google's page.
    Google { user: String, home: String },
}

impl Kind {
    /// Whether an event there has one reminder at most, and none once it began.
    pub fn one_alarm(&self) -> bool {
        matches!(self, Kind::Microsoft { .. })
    }

    /// Who signs in to it.
    pub fn user(&self) -> Option<&str> {
        match self {
            Kind::Here | Kind::Link { .. } => None,
            Kind::Dav { user, .. } | Kind::Microsoft { user, .. } | Kind::Google { user, .. } => {
                Some(user)
            }
        }
    }

    /// Whether it is a Google account signed in to with an app password.
    pub fn by_app_password(&self) -> bool {
        let Kind::Dav { address, .. } = self else {
            return false;
        };
        Url::parse(address).is_ok_and(|address| dav::by_app_password(&address))
    }

    /// The mail account it signs in as, if not by itself.
    pub fn mail(&self) -> Option<&str> {
        match self {
            Kind::Dav { mail, .. } | Kind::Microsoft { mail, .. } => mail.as_deref(),
            Kind::Here | Kind::Link { .. } | Kind::Google { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Calendar {
    pub id: String,
    pub source: String,
    /// Where it is on its server; its link's address; empty here.
    pub url: String,
    pub name: String,
    pub color: u32,
    pub writable: bool,
    /// Whether its events show.
    pub shown: bool,
    #[serde(default)]
    pub order: Option<i32>,
    /// A name or a colour given here stays when the server says another.
    #[serde(default)]
    pub own_name: bool,
    #[serde(default)]
    pub own_color: bool,
    #[serde(default)]
    ctag: Option<String>,
    #[serde(default)]
    token: Option<String>,
}

/// An event's file as its server has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub etag: Option<String>,
    pub ics: String,
}

/// A change its server does not have yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waiting {
    pub id: u64,
    pub calendar: String,
    pub href: String,
    pub what: What,
    /// Only once this one is done, and not at all if it is refused: taking an event out of
    /// the calendar it was moved from.
    #[serde(default)]
    pub after: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum What {
    Add { ics: String },
    Change(Change),
}

/// The record of the calendars and of what waits.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Index {
    pub sources: Vec<Source>,
    pub calendars: Vec<Calendar>,
    #[serde(default)]
    pub waiting: Vec<Waiting>,
    #[serde(default)]
    next: u64,
}

/// The record of one calendar's events: by address, as its server has them.
pub type Files = BTreeMap<String, Kept>;

/// An event of the book: its calendar, and its address there.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub calendar: String,
    pub href: String,
}

/// One time an event of the book takes place.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub key: Key,
    pub at: Occurrence,
}

/// What must be written again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dirty {
    pub index: bool,
    /// Calendars whose files changed, or that went.
    pub files: Vec<String>,
}

impl Dirty {
    pub fn is_empty(&self) -> bool {
        !self.index && self.files.is_empty()
    }

    fn index() -> Self {
        Dirty {
            index: true,
            files: Vec::new(),
        }
    }

    fn with(mut self, calendar: &str) -> Self {
        if !self.files.iter().any(|c| c == calendar) {
            self.files.push(calendar.to_string());
        }
        self
    }
}

#[derive(Default)]
pub struct Book {
    index: Index,
    files: HashMap<String, Files>,
    /// As they show: the files with what waits made to them.
    shown: HashMap<String, BTreeMap<String, Arc<Object>>>,
    /// Events made here that their server gave an address of its own since: by the one they
    /// had, which the screen may still know them by.
    renamed: HashMap<Key, Key>,
}

impl Book {
    /// `files` reads a calendar's record.
    pub fn new(index: Index, files: impl Fn(&str) -> Option<Files>, here: &TimeZone) -> Self {
        let mut book = Book {
            files: index
                .calendars
                .iter()
                .map(|c| (c.id.clone(), files(&c.id).unwrap_or_default()))
                .collect(),
            index,
            shown: HashMap::new(),
            renamed: HashMap::new(),
        };
        let ids: Vec<String> = book.index.calendars.iter().map(|c| c.id.clone()).collect();
        for id in ids {
            book.show_all(&id, here);
        }
        book
    }

    pub fn index(&self) -> &Index {
        &self.index
    }

    pub fn files(&self, calendar: &str) -> Option<&Files> {
        self.files.get(calendar)
    }

    pub fn sources(&self) -> &[Source] {
        &self.index.sources
    }

    pub fn calendars(&self) -> &[Calendar] {
        &self.index.calendars
    }

    pub fn calendar(&self, id: &str) -> Option<&Calendar> {
        self.index.calendars.iter().find(|c| c.id == id)
    }

    pub fn source(&self, id: &str) -> Option<&Source> {
        self.index.sources.iter().find(|s| s.id == id)
    }

    pub fn source_of(&self, calendar: &str) -> Option<&Source> {
        self.source(&self.calendar(calendar)?.source)
    }

    /// The event's address now.
    pub fn now_at<'a>(&'a self, key: &'a Key) -> &'a Key {
        self.renamed.get(key).unwrap_or(key)
    }

    pub fn object(&self, key: &Key) -> Option<&Arc<Object>> {
        let key = self.now_at(key);
        self.shown.get(&key.calendar)?.get(&key.href)
    }

    /// Whether the event has changes its server does not have yet.
    pub fn waits(&self, key: &Key) -> bool {
        let key = self.now_at(key);
        self.index
            .waiting
            .iter()
            .any(|w| w.calendar == key.calendar && w.href == key.href)
    }

    /// The event with this UID, in any calendar: an invitation's, already in one. The one
    /// that can be changed, where a calendar that can only be read has it too.
    pub fn by_uid(&self, uid: &str) -> Option<Key> {
        let found = self.shown.iter().filter_map(|(calendar, objects)| {
            let (href, _) = objects.iter().find(|(_, o)| o.uid() == uid)?;
            Some(Key {
                calendar: calendar.clone(),
                href: href.clone(),
            })
        });
        found.max_by_key(|key| self.calendar(&key.calendar).is_some_and(|c| c.writable))
    }

    /// Every event of the calendars shown between `from` and `to`, in order.
    pub fn between(&self, from: Timestamp, to: Timestamp, here: &TimeZone) -> Vec<Seen> {
        let mut all: Vec<Seen> = self
            .index
            .calendars
            .iter()
            .filter(|c| c.shown)
            .filter_map(|c| Some((c, self.shown.get(&c.id)?)))
            .flat_map(|(c, objects)| {
                objects.iter().flat_map(move |(href, object)| {
                    object
                        .occurrences(from, to, here)
                        .into_iter()
                        .map(move |at| Seen {
                            key: Key {
                                calendar: c.id.clone(),
                                href: href.clone(),
                            },
                            at,
                        })
                })
            })
            .collect();
        // Whole days first, then by start, the longer first.
        all.sort_by(|a, b| {
            let rank = |s: &Seen| (s.at.days.is_none(), s.at.start, std::cmp::Reverse(s.at.end));
            rank(a)
                .cmp(&rank(b))
                .then_with(|| a.at.event.title.cmp(&b.at.event.title))
                .then_with(|| a.key.cmp(&b.key))
        });
        all
    }

    /// The reminders due after `from`, up to `to`: when, and of what.
    pub fn reminders(
        &self,
        from: Timestamp,
        to: Timestamp,
        here: &TimeZone,
    ) -> Vec<(Timestamp, Seen)> {
        let furthest = self
            .shown
            .values()
            .flat_map(BTreeMap::values)
            .flat_map(|o| o.events())
            .flat_map(|e| e.alarms.iter().copied())
            .max();
        let Some(furthest) = furthest else {
            return Vec::new();
        };
        let ahead = jiff::SignedDuration::from_mins(furthest.clamp(0, 60 * 24 * 60));
        // Just past it: a range ends before its last moment.
        let ahead = ahead + jiff::SignedDuration::from_secs(1);
        let until = to.checked_add(ahead).unwrap_or(to);
        let day = jiff::SignedDuration::from_hours(24);
        let mut due: Vec<(Timestamp, Seen)> = self
            .between(from.checked_sub(day).unwrap_or(from), until, here)
            .into_iter()
            .filter(|s| !s.at.event.cancelled)
            .flat_map(|seen| {
                let alarms = seen.at.event.alarms.clone();
                alarms.into_iter().filter_map(move |minutes| {
                    let before = jiff::SignedDuration::from_mins(minutes);
                    let at = seen.at.start.checked_sub(before).ok()?;
                    (at > from && at <= to).then(|| (at, seen.clone()))
                })
            })
            .collect();
        due.sort_by_key(|(at, _)| *at);
        due
    }

    /// The events with every word of `query` in them, those to come first, then the past ones
    /// from the latest.
    pub fn search(&self, query: &str, now: Timestamp, here: &TimeZone, most: usize) -> Vec<Seen> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let year = jiff::SignedDuration::from_hours(24 * 366);
        let (mut next, mut past) = (Vec::new(), Vec::new());
        for calendar in &self.index.calendars {
            for (href, object) in self.shown.get(&calendar.id).into_iter().flatten() {
                let has = object.events().any(|e| {
                    let guests: String = e
                        .guests
                        .iter()
                        .map(|g| format!("{} {}\n", g.person.shown(), g.person.email))
                        .collect();
                    let text =
                        format!("{}\n{}\n{}\n{guests}", e.title, e.place, e.notes).to_lowercase();
                    words.iter().all(|w| text.contains(w))
                });
                if !has {
                    continue;
                }
                let key = Key {
                    calendar: calendar.id.clone(),
                    href: href.clone(),
                };
                let seen = |at| Seen {
                    key: key.clone(),
                    at,
                };
                // One line for each event: its next time, or else its last.
                let ahead = object.occurrences(now, now.checked_add(year).unwrap_or(now), here);
                if let Some(at) = ahead.into_iter().next() {
                    next.push(seen(at));
                } else if let Some(at) = object.occurrences(Timestamp::MIN, now, here).pop() {
                    past.push(seen(at));
                }
            }
        }
        next.sort_by_key(|s| s.at.start);
        past.sort_by_key(|s| std::cmp::Reverse(s.at.start));
        next.extend(past);
        next.truncate(most);
        next
    }

    // ------------------------------------------------------------------- calendars

    /// A calendar on this device only.
    pub fn add_here(&mut self, name: &str, color: u32) -> (String, Dirty) {
        let source = match self.index.sources.iter().find(|s| s.kind == Kind::Here) {
            Some(source) => source.id.clone(),
            None => {
                let id = self.fresh("here");
                self.index.sources.push(Source {
                    id: id.clone(),
                    kind: Kind::Here,
                    name: String::new(),
                    emails: Vec::new(),
                    invites: false,
                });
                id
            }
        };
        let id = self.fresh("calendar");
        self.index.calendars.push(Calendar {
            id: id.clone(),
            source,
            url: String::new(),
            name: name.to_string(),
            color,
            writable: true,
            shown: true,
            order: None,
            own_name: true,
            own_color: true,
            ctag: None,
            token: None,
        });
        self.files.insert(id.clone(), Files::new());
        (id.clone(), Dirty::index().with(&id))
    }

    /// A calendar by link. The one there is, when it has been added before.
    pub fn add_link(&mut self, url: &Url, name: &str) -> (String, Dirty) {
        let there = self
            .index
            .sources
            .iter()
            .find(|s| matches!(&s.kind, Kind::Link { url: u } if *u == url.as_str()));
        if let Some(source) = there {
            return (source.id.clone(), Dirty::default());
        }
        let source = self.fresh("link");
        let id = self.fresh("calendar");
        self.index.sources.push(Source {
            id: source.clone(),
            kind: Kind::Link {
                url: url.to_string(),
            },
            name: name.to_string(),
            emails: Vec::new(),
            invites: false,
        });
        self.index.calendars.push(Calendar {
            id: id.clone(),
            source: source.clone(),
            url: url.to_string(),
            name: name.to_string(),
            color: self.next_color(),
            writable: false,
            shown: true,
            order: None,
            own_name: !name.is_empty(),
            own_color: false,
            ctag: None,
            token: None,
        });
        self.files.insert(id.clone(), Files::new());
        (source, Dirty::index().with(&id))
    }

    /// An account on a CalDAV server, its calendars listed by its first sync. The one there
    /// is, brought up to date, when it has been added before.
    pub fn add_dav(
        &mut self,
        address: &Url,
        place: &Place,
        user: &str,
        name: &str,
        mail: Option<&str>,
    ) -> (String, Dirty) {
        let kind = Kind::Dav {
            address: address.to_string(),
            home: place.home.clone(),
            user: user.to_string(),
            mail: mail.map(str::to_string),
        };
        let mut emails = place.emails.clone();
        if user.contains('@') && !emails.iter().any(|e| e.eq_ignore_ascii_case(user)) {
            emails.push(user.to_string());
        }
        let there = self.index.sources.iter_mut().find(|s| {
            matches!(&s.kind, Kind::Dav { home, user: u, .. } if *home == place.home && u == user)
        });
        if let Some(source) = there {
            source.kind = kind;
            source.emails = emails;
            source.invites = place.invites;
            return (source.id.clone(), Dirty::index());
        }
        let id = self.fresh("dav");
        self.index.sources.push(Source {
            id: id.clone(),
            kind,
            name: name.to_string(),
            emails,
            invites: place.invites,
        });
        (id, Dirty::index())
    }

    /// A Microsoft account, its calendars listed by its first sync. The one there is, when
    /// it has been added before. `mail` is the mail account whose sign-in it uses.
    pub fn add_microsoft(
        &mut self,
        account: &graph::Account,
        mail: Option<&str>,
    ) -> (String, Dirty) {
        let user = account.emails.first().cloned().unwrap_or_default();
        let mail = mail.map(str::to_string);
        self.add_signed_in(Kind::Microsoft { user, mail }, account.emails.clone())
    }

    /// The Microsoft account known by one of these addresses.
    pub fn microsoft(&self, emails: &[String]) -> Option<&Source> {
        let known = |own: &String| emails.iter().any(|e| e.eq_ignore_ascii_case(own));
        self.index.sources.iter().find(|s| match &s.kind {
            Kind::Microsoft { user, .. } => known(user) || s.emails.iter().any(known),
            _ => false,
        })
    }

    /// The Google account `user`, signed in to on its page or with an app password.
    pub fn google(&self, user: &str) -> Option<&Source> {
        self.index.sources.iter().find(|s| {
            (matches!(s.kind, Kind::Google { .. }) || s.kind.by_app_password())
                && s.kind.user().is_some_and(|u| u.eq_ignore_ascii_case(user))
        })
    }

    /// A Google account, by the address that signed in and its place on `GOOGLE`.
    pub fn add_google(&mut self, user: &str, place: &Place) -> (String, Dirty) {
        let kind = Kind::Google {
            user: user.to_string(),
            home: place.home.clone(),
        };
        let mut emails = vec![user.to_string()];
        let others = place.emails.iter();
        emails.extend(others.filter(|e| !e.eq_ignore_ascii_case(user)).cloned());
        self.add_signed_in(kind, emails)
    }

    /// An account signed in to on its provider's page, which sends the invitations itself.
    fn add_signed_in(&mut self, kind: Kind, emails: Vec<String>) -> (String, Dirty) {
        let user = kind.user().unwrap_or_default().to_string();
        let there = self.index.sources.iter_mut().find(|s| {
            std::mem::discriminant(&s.kind) == std::mem::discriminant(&kind)
                && s.kind.user().is_some_and(|u| u.eq_ignore_ascii_case(&user))
        });
        if let Some(source) = there {
            source.kind = kind;
            source.emails = emails;
            return (source.id.clone(), Dirty::index());
        }
        let id = self.fresh(match kind {
            Kind::Google { .. } => "google",
            _ => "microsoft",
        });
        self.index.sources.push(Source {
            id: id.clone(),
            kind,
            name: user,
            emails,
            invites: true,
        });
        (id, Dirty::index())
    }

    /// Whether an account shows one calendar only, the one its address is of.
    pub fn is_one_calendar(&self, id: &str) -> bool {
        let Some(Kind::Dav { home, .. }) = self.source(id).map(|s| &s.kind) else {
            return false;
        };
        let mut own = self.index.calendars.iter().filter(|c| c.source == id);
        own.any(|c| c.url.trim_end_matches('/') == home.trim_end_matches('/'))
    }

    /// Whether an account has changes its server does not have yet.
    pub fn has_waiting(&self, id: &str) -> bool {
        let of = |calendar: &str| self.calendar(calendar).is_some_and(|c| c.source == id);
        self.index.waiting.iter().any(|w| of(&w.calendar))
    }

    /// Looks for an account's calendars at another address from now on, or as another user.
    /// Those that are there too stay as they are, with their name, colour and events; its
    /// next sync adds the others, and lets go of those that are not. `None`, and nothing
    /// changed, when that account is here already.
    pub fn move_dav(
        &mut self,
        id: &str,
        address: &Url,
        place: &Place,
        user: &str,
        mail: Option<&str>,
    ) -> Option<Dirty> {
        let taken = self.index.sources.iter().any(|s| {
            s.id != id
                && matches!(&s.kind, Kind::Dav { home, user: u, .. }
                    if *home == place.home && u == user)
        });
        if taken {
            return None;
        }
        let source = self.index.sources.iter_mut().find(|s| s.id == id)?;
        let Kind::Dav { user: was, .. } = &source.kind else {
            return None;
        };
        // Named after who signs in, unless it was given a name.
        if source.name == *was {
            source.name = user.to_string();
        }
        source.emails = place.emails.clone();
        if user.contains('@') && !source.emails.iter().any(|e| e.eq_ignore_ascii_case(user)) {
            source.emails.push(user.to_string());
        }
        source.invites = place.invites;
        source.kind = Kind::Dav {
            address: address.to_string(),
            home: place.home.clone(),
            user: user.to_string(),
            mail: mail.map(str::to_string),
        };
        // Another server's are not asked for with this sign-in.
        let host = |url: &str| Url::parse(url).ok().map(|u| u.origin());
        let there = host(&place.home);
        let gone: Vec<String> = self
            .index
            .calendars
            .iter()
            .filter(|c| c.source == id && host(&c.url) != there)
            .map(|c| c.id.clone())
            .collect();
        self.forget(&gone);
        Some(gone.iter().fold(Dirty::index(), |dirty, c| dirty.with(c)))
    }

    /// Signs in by itself from now on, no longer as its mail account.
    pub fn own_sign_in(&mut self, id: &str) -> Dirty {
        for source in &mut self.index.sources {
            if source.id == id
                && let Kind::Dav { mail, .. } | Kind::Microsoft { mail, .. } = &mut source.kind
            {
                *mail = None;
            }
        }
        Dirty::index()
    }

    /// Takes a source off this device, with its calendars. Its server keeps them.
    pub fn remove_source(&mut self, id: &str) -> Dirty {
        let gone: Vec<String> = self
            .index
            .calendars
            .iter()
            .filter(|c| c.source == id)
            .map(|c| c.id.clone())
            .collect();
        self.index.sources.retain(|s| s.id != id);
        self.forget(&gone);
        gone.iter().fold(Dirty::index(), |dirty, c| dirty.with(c))
    }

    /// Takes away a calendar kept on this device only, with its events.
    pub fn remove_here(&mut self, id: &str) -> Dirty {
        let here = self.source_of(id).is_some_and(|s| s.kind == Kind::Here);
        if !here {
            return Dirty::default();
        }
        self.forget(&[id.to_string()]);
        Dirty::index().with(id)
    }

    fn forget(&mut self, calendars: &[String]) {
        self.index.calendars.retain(|c| !calendars.contains(&c.id));
        self.index
            .waiting
            .retain(|w| !calendars.contains(&w.calendar));
        for id in calendars {
            self.files.remove(id);
            self.shown.remove(id);
        }
    }

    pub fn set_shown(&mut self, id: &str, shown: bool) -> Dirty {
        self.set(id, |c| c.shown = shown)
    }

    pub fn set_color(&mut self, id: &str, color: u32) -> Dirty {
        self.set(id, |c| {
            c.color = color;
            c.own_color = true;
        })
    }

    pub fn set_name(&mut self, id: &str, name: &str) -> Dirty {
        let name = name.trim();
        if name.is_empty() {
            return Dirty::default();
        }
        self.set(id, |c| {
            c.name = name.to_string();
            c.own_name = true;
        })
    }

    fn set(&mut self, id: &str, f: impl FnOnce(&mut Calendar)) -> Dirty {
        match self.index.calendars.iter_mut().find(|c| c.id == id) {
            Some(calendar) => {
                f(calendar);
                Dirty::index()
            }
            None => Dirty::default(),
        }
    }

    fn next_color(&self) -> u32 {
        let used = |c: &u32| {
            self.index
                .calendars
                .iter()
                .filter(|x| x.color == *c)
                .count()
        };
        *COLORS.iter().min_by_key(|c| used(c)).expect("some colours")
    }

    fn fresh(&mut self, kind: &str) -> String {
        self.index.next += 1;
        format!("{kind}-{}", self.index.next)
    }

    // ---------------------------------------------------------------------- events

    /// A new event in `calendar`. `uid` is one nobody else has.
    pub fn add(
        &mut self,
        calendar: &str,
        draft: &Draft,
        uid: &str,
        now: Timestamp,
        here: &TimeZone,
    ) -> Result<(Key, Dirty)> {
        let me = self.me(calendar);
        let object = Object::new(draft, uid, me.as_ref(), now);
        self.add_object(calendar, &object, None, here)
    }

    /// Who the user is in `calendar`, for the invitations they send.
    pub fn me(&self, calendar: &str) -> Option<Person> {
        let email = self.source_of(calendar)?.emails.first()?;
        Some(Person {
            name: None,
            email: email.clone(),
        })
    }

    /// An event there already is, put in `calendar`: an invitation, one from a file, one
    /// from another calendar.
    pub fn add_object(
        &mut self,
        calendar: &str,
        object: &Object,
        after: Option<u64>,
        here: &TimeZone,
    ) -> Result<(Key, Dirty)> {
        let at = self
            .calendar(calendar)
            .filter(|c| c.writable)
            .ok_or_else(|| anyhow!("this calendar can only be read"))?;
        let name = file_name(object.uid());
        let href = match Url::parse(&at.url) {
            Ok(url) => {
                let folder = format!("{}/", url.path().trim_end_matches('/'));
                format!("{folder}{name}")
            }
            Err(_) => name,
        };
        let key = Key {
            calendar: calendar.to_string(),
            href,
        };
        if self.object(&key).is_some() {
            bail!("this event is already in the calendar");
        }
        let what = What::Add {
            ics: object.write(),
        };
        let dirty = self.enqueue(&key, what, after, here)?;
        Ok((key, dirty))
    }

    /// Makes a change to an event. Shown at once, and sent with the next sync.
    pub fn change(
        &mut self,
        key: &Key,
        change: Change,
        uid: &str,
        now: Timestamp,
        here: &TimeZone,
    ) -> Result<Dirty> {
        let key = &self.now_at(key).clone();
        let Some(object) = self.object(key).cloned() else {
            bail!("this event is no longer in the calendar");
        };
        if !self.calendar(&key.calendar).is_some_and(|c| c.writable) {
            bail!("this calendar can only be read");
        }
        // From one occurrence on: what is left ends there, and the rest is a series of its
        // own.
        if let Change::Edit {
            id: Some(id),
            scope: Scope::Following,
            was,
            now: draft,
            me,
        } = &change
        {
            let Some(new) = object.following(id, (was, draft), uid, me.as_ref(), now, here) else {
                let Change::Edit {
                    id,
                    was,
                    now: draft,
                    me,
                    ..
                } = change
                else {
                    unreachable!("matched above");
                };
                let all = Change::Edit {
                    id,
                    scope: Scope::All,
                    was,
                    now: draft,
                    me,
                };
                return self.enqueue(key, What::Change(all), None, here);
            };
            let (_, dirty) = self.add_object(&key.calendar, &new, None, here)?;
            let added = self.index.waiting.last().map(|w| w.id);
            let end = Change::Remove {
                id: Some(id.clone()),
                scope: Scope::Following,
            };
            return Ok(dirty.and(self.enqueue(key, What::Change(end), added, here)?));
        }
        self.enqueue(key, What::Change(change), None, here)
    }

    /// Moves an event, all of it, to another calendar.
    pub fn move_to(&mut self, key: &Key, calendar: &str, here: &TimeZone) -> Result<(Key, Dirty)> {
        let key = &self.now_at(key).clone();
        let Some(object) = self.object(key).cloned() else {
            bail!("this event is no longer in the calendar");
        };
        if !self.calendar(&key.calendar).is_some_and(|c| c.writable) {
            bail!("this calendar can only be read");
        }
        let (new, dirty) = self.add_object(calendar, &object, None, here)?;
        let added = self.index.waiting.last().map(|w| w.id);
        let away = Change::Remove {
            id: None,
            scope: Scope::All,
        };
        Ok((
            new,
            dirty.and(self.enqueue(key, What::Change(away), added, here)?),
        ))
    }

    /// Adds a change to what waits, or makes it at once in a calendar kept here.
    fn enqueue(
        &mut self,
        key: &Key,
        what: What,
        after: Option<u64>,
        here: &TimeZone,
    ) -> Result<Dirty> {
        let now = Timestamp::now();
        // It has to be possible on what is shown.
        let done = make(self.object(key).map(Arc::as_ref), &what, now, here)?;
        if self
            .source_of(&key.calendar)
            .is_some_and(|s| s.kind == Kind::Here)
        {
            let files = self.files.entry(key.calendar.clone()).or_default();
            match done {
                Some(object) => {
                    let kept = Kept {
                        etag: None,
                        ics: object.write(),
                    };
                    files.insert(key.href.clone(), kept);
                }
                None => {
                    files.remove(&key.href);
                }
            }
            self.show(key, here);
            return Ok(Dirty::default().with(&key.calendar));
        }
        self.index.next += 1;
        self.index.waiting.push(Waiting {
            id: self.index.next,
            calendar: key.calendar.clone(),
            href: key.href.clone(),
            what,
            after,
        });
        self.show(key, here);
        Ok(Dirty::index())
    }

    /// Works out again how an event shows.
    fn show(&mut self, key: &Key, here: &TimeZone) {
        let kept = self
            .files
            .get(&key.calendar)
            .and_then(|f| f.get(&key.href))
            .and_then(|k| Object::read(k.ics.as_bytes()).ok());
        let mut object = kept;
        for waiting in &self.index.waiting {
            if waiting.calendar == key.calendar && waiting.href == key.href {
                match make(object.as_ref(), &waiting.what, Timestamp::now(), here) {
                    Ok(done) => object = done,
                    // It no longer applies: the server's copy shows until the sync says so.
                    Err(_) => continue,
                }
            }
        }
        let shown = self.shown.entry(key.calendar.clone()).or_default();
        match object {
            Some(object) => {
                shown.insert(key.href.clone(), Arc::new(object));
            }
            None => {
                shown.remove(&key.href);
            }
        }
    }

    fn show_all(&mut self, calendar: &str, here: &TimeZone) {
        let mut hrefs: Vec<String> = self
            .files
            .get(calendar)
            .into_iter()
            .flat_map(|f| f.keys().cloned())
            .collect();
        hrefs.extend(
            self.index
                .waiting
                .iter()
                .filter(|w| w.calendar == calendar)
                .map(|w| w.href.clone()),
        );
        for href in hrefs {
            let key = Key {
                calendar: calendar.to_string(),
                href,
            };
            self.show(&key, here);
        }
    }

    // ------------------------------------------------------------------------ sync

    /// What a sync of `source` needs. `None` for calendars kept here only.
    pub fn job(&self, source: &str, here: &TimeZone) -> Option<Job> {
        let source = self.source(source)?.clone();
        if source.kind == Kind::Here {
            return None;
        }
        let calendars: Vec<Calendar> = self
            .index
            .calendars
            .iter()
            .filter(|c| c.source == source.id)
            .cloned()
            .collect();
        let ids: Vec<&String> = calendars.iter().map(|c| &c.id).collect();
        let waiting: Vec<Waiting> = self
            .index
            .waiting
            .iter()
            .filter(|w| ids.contains(&&w.calendar))
            .cloned()
            .collect();
        let of = |w: &Waiting| self.files.get(&w.calendar)?.get(&w.href).cloned();
        Some(Job {
            kept: waiting
                .iter()
                .filter_map(|w| Some(((w.calendar.clone(), w.href.clone()), of(w)?)))
                .collect(),
            etags: calendars
                .iter()
                .map(|c| {
                    let files = self.files.get(&c.id).into_iter().flatten();
                    let etags = files.map(|(h, k)| (h.clone(), k.etag.clone())).collect();
                    (c.id.clone(), etags)
                })
                .collect(),
            source,
            calendars,
            waiting,
            here: here.clone(),
        })
    }

    /// Brings in what came of a sync. What must be written, and what the user must know.
    pub fn take(&mut self, report: Report, here: &TimeZone) -> (Dirty, Vec<Refused>) {
        let mut dirty = Dirty::default();
        let mut refused = Vec::new();
        // The source was removed while it synced.
        if self.source(&report.source).is_none() {
            return (dirty, refused);
        }
        for (id, sent) in report.sent {
            let Some(at) = self.index.waiting.iter().position(|w| w.id == id) else {
                continue;
            };
            let waiting = self.index.waiting.remove(at);
            dirty.index = true;
            let key = Key {
                calendar: waiting.calendar.clone(),
                href: waiting.href.clone(),
            };
            match sent {
                Sent::Done(there) => {
                    dirty = dirty.with(&key.calendar);
                    let files = self.files.entry(key.calendar.clone()).or_default();
                    match there {
                        Some((href, kept)) => {
                            files.insert(href.clone(), kept);
                            if href != key.href {
                                self.rename(&key, href, here);
                            }
                        }
                        None => {
                            files.remove(&key.href);
                        }
                    }
                }
                Sent::Refused(why) => {
                    let title = self
                        .object(&key)
                        .and_then(|o| Some(o.events().next()?.title.clone()))
                        .unwrap_or_default();
                    refused.push(Refused {
                        key: key.clone(),
                        title,
                        why,
                    });
                }
                Sent::Dropped => {}
            }
            self.show(&key, here);
        }
        if let Some(listed) = report.listed {
            dirty = dirty.and(self.list(&report.source, listed));
        }
        for (url, delta, ctag) in report.deltas {
            let found = self
                .index
                .calendars
                .iter_mut()
                .find(|c| c.source == report.source && c.url == url);
            let Some(calendar) = found else {
                continue;
            };
            if calendar.token != delta.token || calendar.ctag != ctag {
                calendar.token = delta.token.clone();
                calendar.ctag = ctag;
                dirty.index = true;
            }
            let id = calendar.id.clone();
            if delta.changed.is_empty() && delta.removed.is_empty() {
                continue;
            }
            dirty = dirty.with(&id);
            let files = self.files.entry(id.clone()).or_default();
            let mut touched = delta.removed.clone();
            for gone in &delta.removed {
                files.remove(gone);
            }
            for file in delta.changed {
                touched.push(file.href.clone());
                let kept = Kept {
                    etag: file.etag,
                    ics: file.ics,
                };
                files.insert(file.href, kept);
            }
            for href in touched {
                let key = Key {
                    calendar: id.clone(),
                    href,
                };
                self.show(&key, here);
            }
        }
        if let Some(name) = report.name
            && let Some(calendar) = self
                .index
                .calendars
                .iter_mut()
                .find(|c| c.source == report.source && !c.own_name && c.name != name)
        {
            calendar.name = name;
            dirty.index = true;
        }
        (dirty, refused)
    }

    /// The event at `key` has another address on its server: what waits goes there.
    fn rename(&mut self, key: &Key, href: String, here: &TimeZone) {
        let new = Key {
            calendar: key.calendar.clone(),
            href,
        };
        for waiting in &mut self.index.waiting {
            if waiting.calendar == key.calendar && waiting.href == key.href {
                waiting.href.clone_from(&new.href);
            }
        }
        self.show(&new, here);
        self.renamed.insert(key.clone(), new);
    }

    /// The calendars the server lists now: new ones added, those it no longer has let go.
    fn list(&mut self, source: &str, listed: Vec<Listed>) -> Dirty {
        let mut dirty = Dirty::default();
        let gone: Vec<String> = self
            .index
            .calendars
            .iter()
            .filter(|c| c.source == source && !listed.iter().any(|l| l.url == c.url))
            .map(|c| c.id.clone())
            .collect();
        if !gone.is_empty() {
            self.forget(&gone);
            dirty.index = true;
            for id in &gone {
                dirty = dirty.with(id);
            }
        }
        for new in listed {
            let there = self
                .index
                .calendars
                .iter_mut()
                .find(|c| c.source == source && c.url == new.url);
            if let Some(calendar) = there {
                let was = calendar.clone();
                if !calendar.own_name {
                    calendar.name = new.name;
                }
                if let Some(color) = new.color.filter(|_| !calendar.own_color) {
                    calendar.color = color;
                }
                calendar.writable = new.writable;
                calendar.order = new.order;
                dirty.index |= *calendar != was;
                continue;
            }
            let id = self.fresh("calendar");
            let color = new.color.unwrap_or_else(|| self.next_color());
            self.index.calendars.push(Calendar {
                id: id.clone(),
                source: source.to_string(),
                url: new.url,
                name: new.name,
                color,
                writable: new.writable,
                shown: true,
                order: new.order,
                own_name: false,
                own_color: false,
                ctag: None,
                token: None,
            });
            self.files.insert(id, Files::new());
            dirty.index = true;
        }
        let place: HashMap<String, usize> = self
            .index
            .sources
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id.clone(), i))
            .collect();
        // By source, then in the server's order.
        self.index
            .calendars
            .sort_by_key(|c| (place.get(&c.source).copied(), c.order.unwrap_or(i32::MAX)));
        dirty
    }
}

impl Dirty {
    pub fn and(mut self, other: Dirty) -> Self {
        self.index |= other.index;
        for id in &other.files {
            self = self.with(id);
        }
        self
    }
}

/// A change the server would not take. It is not shown any more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub key: Key,
    pub title: String,
    pub why: Failure,
}

/// The event with `what` made to it; `None` when that leaves nothing.
pub(crate) fn make(
    object: Option<&Object>,
    what: &What,
    now: Timestamp,
    here: &TimeZone,
) -> Result<Option<Object>> {
    match (what, object) {
        (What::Add { ics }, _) => Ok(Some(Object::read(ics.as_bytes())?)),
        (What::Change(_), None) => bail!("this event is no longer in the calendar"),
        (What::Change(change), Some(object)) => {
            let mut object = object.clone();
            Ok(match object.apply(change, now, here)? {
                Left::Event => Some(object),
                Left::Nothing => None,
            })
        }
    }
}

/// A file's name for an event: its UID where that is a plain one, as most calendars do.
fn file_name(uid: &str) -> String {
    let plain = !uid.is_empty()
        && uid.len() <= 120
        && uid
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_@.".contains(&b))
        && !uid.starts_with('.');
    if plain {
        // "@" may come back from the server written "%40".
        return format!("{}.ics", uid.replace('@', "-"));
    }
    let hash = Sha256::digest(uid.as_bytes());
    let name: String = hash.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!("{name}.ics")
}

/// Where a Google account's calendars are, by the address that signed in.
pub fn google_place(
    transport: Arc<dyn Transport>,
    auth: Auth,
    user: &str,
) -> Result<Place, Failure> {
    let own = |what: &str| dav::of_user(GOOGLE, user, what).expect("a good address");
    // The account, or else its first calendar alone.
    let (_, place) = dav::find(&transport, &auth, &[own("user"), own("events")])?;
    Ok(place)
}

/// A sync of one source, with all it needs: it runs on any thread.
#[derive(Clone, Debug)]
pub struct Job {
    pub source: Source,
    calendars: Vec<Calendar>,
    waiting: Vec<Waiting>,
    kept: HashMap<(String, String), Kept>,
    etags: HashMap<String, BTreeMap<String, Option<String>>>,
    here: TimeZone,
}

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    /// The server has it: the event's address and file there, or none any more.
    Done(Option<(String, Kept)>),
    Refused(Failure),
    /// Not sent: what it was to come after was refused.
    Dropped,
}

/// What came of a sync.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub source: String,
    sent: Vec<(u64, Sent)>,
    listed: Option<Vec<Listed>>,
    /// By calendar address.
    deltas: Vec<(String, Delta, Option<String>)>,
    /// A calendar by link's own name.
    name: Option<String>,
    /// Why it did not get to the end, if it did not.
    pub failure: Option<Failure>,
}

impl Job {
    /// Whether there are changes to send.
    pub fn sends(&self) -> bool {
        !self.waiting.is_empty()
    }

    pub fn run(self, transport: Arc<dyn Transport>, auth: Auth) -> Report {
        let mut report = Report {
            source: self.source.id.clone(),
            ..Report::default()
        };
        let done = match &self.source.kind {
            Kind::Here => Ok(()),
            Kind::Link { url } => self.follow(&*transport, url, &mut report),
            Kind::Dav { address, home, .. } => {
                self.on_dav(transport, auth, address, home, &mut report)
            }
            Kind::Google { home, .. } => self.on_dav(transport, auth, GOOGLE, home, &mut report),
            Kind::Microsoft { .. } => {
                let mine = self.source.emails.clone();
                let graph = Graph::new(transport, auth, mine, self.here.clone());
                self.sync(&graph, &mut report)
            }
        };
        report.failure = done.err();
        report
    }

    fn on_dav(
        &self,
        transport: Arc<dyn Transport>,
        auth: Auth,
        address: &str,
        home: &str,
        report: &mut Report,
    ) -> Result<(), Failure> {
        let (Ok(address), Ok(home)) = (Url::parse(address), Url::parse(home)) else {
            return Err(Failure::NoCalendars);
        };
        let dav = Dav::new(transport, auth, &address);
        let here = self.here.clone();
        self.sync(&OnDav { dav, home, here }, report)
    }

    /// What was changed here first, then what was changed there.
    fn sync(&self, server: &dyn Server, report: &mut Report) -> Result<(), Failure> {
        let mut kept = self.kept.clone();
        let mut etags = self.etags.clone();
        let mut refused: Vec<u64> = Vec::new();
        let mut renamed: HashMap<(String, String), String> = HashMap::new();
        for waiting in &self.waiting {
            if waiting.after.is_some_and(|a| refused.contains(&a)) {
                refused.push(waiting.id);
                report.sent.push((waiting.id, Sent::Dropped));
                continue;
            }
            let Some(calendar) = self.calendars.iter().find(|c| c.id == waiting.calendar) else {
                continue;
            };
            let mut key = (waiting.calendar.clone(), waiting.href.clone());
            if let Some(href) = renamed.get(&key) {
                key.1.clone_from(href);
            }
            match server.send(calendar, &key.1, kept.get(&key), &waiting.what) {
                Ok(done) => {
                    let known = etags.entry(waiting.calendar.clone()).or_default();
                    match &done {
                        Some((href, k)) => {
                            known.insert(href.clone(), k.etag.clone());
                            if *href != key.1 {
                                renamed.insert(key.clone(), href.clone());
                                key.1.clone_from(href);
                            }
                            kept.insert(key, k.clone());
                        }
                        None => {
                            known.remove(&key.1);
                            kept.remove(&key);
                        }
                    }
                    report.sent.push((waiting.id, Sent::Done(done)));
                }
                // Nothing more goes through for now.
                Err(why) if why.passes() || why == Failure::SignIn => return Err(why),
                Err(why) => {
                    refused.push(waiting.id);
                    report.sent.push((waiting.id, Sent::Refused(why)));
                }
            }
        }
        let listed = server.calendars()?;
        report.listed = Some(listed.clone());
        let mut failed = None;
        for new in &listed {
            let was = self.calendars.iter().find(|c| c.url == new.url);
            let none = BTreeMap::new();
            let known = was.and_then(|c| etags.get(&c.id)).unwrap_or(&none);
            // As it was, says the server: nothing to ask.
            let same = was.is_some_and(|c| {
                (new.ctag.is_some() && c.ctag == new.ctag)
                    || (new.ctag.is_none() && new.token.is_some() && c.token == new.token)
            });
            if same {
                continue;
            }
            let token = was.and_then(|c| c.token.as_deref());
            match server.changes(new, token, known) {
                Ok(delta) => report
                    .deltas
                    .push((new.url.clone(), delta, new.ctag.clone())),
                Err(why) if why == Failure::SignIn || matches!(why, Failure::Offline(_)) => {
                    return Err(why);
                }
                // One calendar's trouble is not the others'.
                Err(why) => failed = Some(why),
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// A calendar by link: its file, taken apart, when it is not as it was.
    fn follow(
        &self,
        transport: &dyn Transport,
        link: &str,
        report: &mut Report,
    ) -> Result<(), Failure> {
        let Some(calendar) = self.calendars.first() else {
            return Ok(());
        };
        let Some(feed) = dav::feed(transport, link, calendar.ctag.as_deref())? else {
            return Ok(());
        };
        let objects = Object::all(&feed.body).map_err(|_| Failure::NoCalendars)?;
        let root = crate::ics::parse(&feed.body).map_err(|_| Failure::NoCalendars)?;
        report.name = root.text("X-WR-CALNAME").or_else(|| root.text("NAME"));
        let none = BTreeMap::new();
        let known = self.etags.get(&calendar.id).unwrap_or(&none);
        let mut delta = Delta::default();
        let mut there = Vec::new();
        for object in objects {
            let ics = object.write();
            let hash = Sha256::digest(ics.as_bytes());
            let etag: String = hash.iter().take(12).map(|b| format!("{b:02x}")).collect();
            let href = file_name(object.uid());
            if known.get(&href) != Some(&Some(etag.clone())) {
                delta.changed.push(File {
                    href: href.clone(),
                    etag: Some(etag),
                    ics,
                });
            }
            there.push(href);
        }
        let there: std::collections::HashSet<String> = there.into_iter().collect();
        delta
            .removed
            .extend(known.keys().filter(|h| !there.contains(*h)).cloned());
        report.deltas.push((calendar.url.clone(), delta, feed.etag));
        Ok(())
    }
}

/// What a sync asks of a server, whatever it speaks.
trait Server {
    fn calendars(&self) -> Result<Vec<Listed>, Failure>;
    /// What changed in a calendar since `token`, or since its events were at `known`.
    fn changes(
        &self,
        calendar: &Listed,
        token: Option<&str>,
        known: &BTreeMap<String, Option<String>>,
    ) -> Result<Delta, Failure>;
    /// Sends one change to the event at `href`: its address, which can be a new one, and
    /// its file then. `None` when it is there no more.
    fn send(
        &self,
        calendar: &Calendar,
        href: &str,
        kept: Option<&Kept>,
        what: &What,
    ) -> Result<Option<(String, Kept)>, Failure>;
}

impl Server for Graph {
    fn calendars(&self) -> Result<Vec<Listed>, Failure> {
        self.calendars()
    }

    fn changes(
        &self,
        calendar: &Listed,
        _token: Option<&str>,
        known: &BTreeMap<String, Option<String>>,
    ) -> Result<Delta, Failure> {
        self.changes(&calendar.url, known)
    }

    fn send(
        &self,
        calendar: &Calendar,
        href: &str,
        _kept: Option<&Kept>,
        what: &What,
    ) -> Result<Option<(String, Kept)>, Failure> {
        self.send(calendar, href, what)
    }
}

/// An account on a CalDAV server.
struct OnDav {
    dav: Dav,
    home: Url,
    here: TimeZone,
}

impl Server for OnDav {
    fn calendars(&self) -> Result<Vec<Listed>, Failure> {
        self.dav.calendars(&self.home)
    }

    fn changes(
        &self,
        calendar: &Listed,
        token: Option<&str>,
        known: &BTreeMap<String, Option<String>>,
    ) -> Result<Delta, Failure> {
        self.dav.changes(calendar, token, known)
    }

    fn send(
        &self,
        calendar: &Calendar,
        href: &str,
        kept: Option<&Kept>,
        what: &What,
    ) -> Result<Option<(String, Kept)>, Failure> {
        let url = Url::parse(&calendar.url)
            .and_then(|u| u.join(href))
            .map_err(|_| Failure::NoCalendars)?;
        let done = self.put(&url, kept, what)?;
        Ok(done.map(|kept| (href.to_string(), kept)))
    }
}

impl OnDav {
    /// Sends one change, made to the event as the server has it. When someone else changed
    /// it in the meantime, it is made again to theirs.
    fn put(&self, url: &Url, kept: Option<&Kept>, what: &What) -> Result<Option<Kept>, Failure> {
        let mut kept = kept.cloned();
        let removes = matches!(what, What::Change(Change::Remove { .. }));
        let mut last = Failure::Changed;
        for _ in 0..MOST_TRIES {
            let object = kept
                .as_ref()
                .and_then(|k| Object::read(k.ics.as_bytes()).ok());
            let made = match make(object.as_ref(), what, Timestamp::now(), &self.here) {
                Ok(made) => made,
                // Gone there already, as was asked.
                Err(_) if removes => return Ok(kept),
                Err(_) => return Err(Failure::Gone),
            };
            let etag = kept.as_ref().map(|k| &k.etag);
            let done = match &made {
                Some(object) => {
                    let ics = object.write();
                    self.dav.put(url, &ics, etag).map(|etag| Some((etag, ics)))
                }
                None => self
                    .dav
                    .delete(url, etag.and_then(|e| e.as_deref()))
                    .map(|()| None),
            };
            match done {
                Ok(None) => return Ok(None),
                Ok(Some((Some(etag), ics))) => {
                    return Ok(Some(Kept {
                        etag: Some(etag),
                        ics,
                    }));
                }
                // The server says no version: it changed something of it (sent the
                // invitations, say). Its copy is the event now.
                Ok(Some((None, ics))) => {
                    return Ok(Some(match self.dav.file(url) {
                        Ok(file) => Kept::from(file),
                        Err(_) => Kept { etag: None, ics },
                    }));
                }
                Err(Failure::Changed) => match self.dav.file(url) {
                    // Sent before, and the answer never came.
                    Ok(file) if matches!(what, What::Add { .. }) => {
                        return Ok(Some(Kept::from(file)));
                    }
                    Ok(file) => kept = Some(Kept::from(file)),
                    Err(Failure::Gone) if removes => return Ok(None),
                    Err(Failure::Gone) => return Err(Failure::Gone),
                    Err(why) => return Err(why),
                },
                Err(Failure::Gone) if !matches!(what, What::Add { .. }) => {
                    return Err(Failure::Gone);
                }
                Err(why) => {
                    last = why;
                    break;
                }
            }
        }
        Err(last)
    }
}

impl From<File> for Kept {
    fn from(file: File) -> Self {
        Kept {
            etag: file.etag,
            ics: file.ics,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Answer;
    use crate::fake::{Fake, WORK, Ways};
    use crate::time::{When, Zone};
    use jiff::civil::datetime;

    fn here() -> TimeZone {
        TimeZone::get("America/New_York").unwrap()
    }

    fn now() -> Timestamp {
        "2026-12-01T12:00:00Z".parse().unwrap()
    }

    fn draft(title: &str, day: i8) -> Draft {
        let at = |h| {
            let zone = Zone::Named("America/New_York".into());
            When::At(datetime(2026, 12, day, h, 0, 0, 0), zone)
        };
        Draft {
            title: title.into(),
            ..Draft::new(at(10), at(11))
        }
    }

    #[test]
    fn a_microsoft_account_is_its_mail_accounts_or_its_own() {
        let ann = |emails: &[&str]| graph::Account {
            name: "Ann".into(),
            emails: emails.iter().map(|e| e.to_string()).collect(),
        };
        let account = ann(&["ann@example.com", "ann.ames@corp.example.com"]);
        let mut book = Book::default();
        let (id, _) = book.add_microsoft(&account, Some("0123456789ab"));
        let mail = |book: &Book| book.source(&id).unwrap().kind.mail().map(str::to_string);
        assert_eq!(mail(&book).as_deref(), Some("0123456789ab"));
        // Known by any address of its own.
        let by = |email: &str| book.microsoft(&[email.to_string()]).map(|s| s.id.clone());
        assert_eq!(by("Ann.Ames@corp.example.com"), Some(id.clone()));
        assert_eq!(by("bob@example.com"), None);
        // Signed in by itself, it is the same account still.
        assert_eq!(book.add_microsoft(&account, None).0, id);
        assert_eq!(mail(&book), None);
        // One kept before there was a mail account to it.
        let kept: Kind = serde_json::from_str(r#"{"Microsoft":{"user":"ann@example.com"}}"#)
            .expect("as it was kept");
        assert_eq!(kept, book.source(&id).unwrap().kind);
    }

    fn ics(uid: &str, title: &str, more: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{title}\r\n\
DTSTART:20261203T120000Z\r\nDTEND:20261203T130000Z\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }

    /// A book with the fake server's account, and the server.
    struct Desk {
        fake: Arc<Fake>,
        book: Book,
        source: String,
        password: String,
    }

    impl Desk {
        fn new(ways: Ways) -> Self {
            let fake = Arc::new(Fake::new(ways));
            let mut book = Book::default();
            let place = Place {
                home: "https://cal.example.com/dav/ann/".into(),
                emails: vec!["ann@example.com".into()],
                invites: true,
            };
            let address = Url::parse("https://cal.example.com/").unwrap();
            let (source, _) = book.add_dav(&address, &place, "ann", "Example", None);
            let mut desk = Desk {
                fake,
                book,
                source,
                password: "secret".into(),
            };
            assert_eq!(desk.sync(), []);
            desk
        }

        fn run(&self) -> Report {
            let auth = Auth::Password {
                user: "ann".into(),
                password: self.password.clone(),
            };
            let job = self.book.job(&self.source, &here()).unwrap();
            job.run(self.fake.clone(), auth)
        }

        fn sync(&mut self) -> Vec<Refused> {
            let report = self.run();
            assert_eq!(report.failure, None);
            let (_, refused) = self.book.take(report, &here());
            // What is kept says the same when it is read back.
            let index: Index =
                serde_json::from_str(&serde_json::to_string(self.book.index()).unwrap()).unwrap();
            let again = Book::new(index, |id| self.book.files(id).cloned(), &here());
            assert_eq!(all(&again), self.titles());
            refused
        }

        fn work(&self) -> String {
            self.book.calendars()[0].id.clone()
        }

        fn titles(&self) -> Vec<String> {
            all(&self.book)
        }

        fn add(&mut self, title: &str, day: i8) -> Key {
            let work = self.work();
            let uid = format!("uid-{title}");
            let (key, dirty) = self
                .book
                .add(&work, &draft(title, day), &uid, now(), &here())
                .unwrap();
            assert!(dirty.index);
            key
        }

        fn retitle(&mut self, key: &Key, title: &str) {
            let object = self.book.object(key).unwrap();
            let was = Draft::of(object.events().next().unwrap());
            let mut then = was.clone();
            then.title = title.into();
            let change = Change::Edit {
                id: None,
                scope: Scope::All,
                was: was.into(),
                now: then.into(),
                me: None,
            };
            self.book.change(key, change, "x", now(), &here()).unwrap();
        }

        fn remove(&mut self, key: &Key) {
            let change = Change::Remove {
                id: None,
                scope: Scope::All,
            };
            self.book.change(key, change, "x", now(), &here()).unwrap();
        }
    }

    fn all(book: &Book) -> Vec<String> {
        let to = "2027-01-01T00:00:00Z".parse().unwrap();
        book.between("2026-12-01T00:00:00Z".parse().unwrap(), to, &here())
            .iter()
            .map(|s| s.at.event.title.clone())
            .collect()
    }

    #[test]
    fn a_google_account_is_signed_in_to_with_a_token() {
        let fake = Arc::new(Fake::new(Ways::default()));
        fake.state.lock().unwrap().token = Some("key".into());
        let auth = Auth::Token("key".into());
        let place = google_place(fake.clone(), auth.clone(), "ann@example.com").unwrap();
        assert_eq!(place.home, "https://apidata.googleusercontent.com/dav/ann/");
        let mut book = Book::default();
        let (source, _) = book.add_google("ann@example.com", &place);
        assert_eq!(book.add_google("Ann@example.com", &place).0, source);
        let own = book.source(&source).unwrap();
        assert!(own.invites && own.emails == ["Ann@example.com"]);
        fake.write(&format!("{WORK}a.ics"), &ics("a", "Lunch", ""));
        let run = |book: &mut Book, auth: &Auth| {
            let job = book.job(&source, &here()).unwrap();
            let report = job.run(fake.clone(), auth.clone());
            let failure = report.failure.clone();
            book.take(report, &here());
            failure
        };
        assert_eq!(run(&mut book, &auth), None);
        assert_eq!(all(&book), ["Lunch"]);
        let old = Auth::Token("old".into());
        assert_eq!(run(&mut book, &old), Some(Failure::SignIn));
        assert_eq!(all(&book), ["Lunch"]);
    }

    #[test]
    fn a_google_account_is_signed_in_to_with_an_app_password() {
        let fake = Arc::new(Fake::new(Ways::default()));
        {
            let mut state = fake.state.lock().unwrap();
            state.user = "ann@gmail.com".into();
            state.password = "abcdefghijklmnop".into();
        }
        // As Google shows it.
        let auth = |password: &str| Auth::Password {
            user: "ann@gmail.com".into(),
            password: password.into(),
        };
        let transport: Arc<dyn Transport> = fake.clone();
        let addresses = dav::addresses("ann@gmail.com", &[]);
        let find = |password: &str| dav::find(&transport, &auth(password), &addresses[..1]);
        assert_eq!(find("my own password").unwrap_err(), Failure::SignIn);
        let (address, place) = find("abcd efgh ijkl mnop").unwrap();
        assert_eq!(place.home, "https://www.google.com/dav/ann/");
        assert!(place.invites);
        let mut book = Book::default();
        let (source, _) = book.add_dav(&address, &place, "ann@gmail.com", "ann@gmail.com", None);
        assert!(book.source(&source).unwrap().kind.by_app_password());
        assert_eq!(book.google("Ann@gmail.com").unwrap().id, source);
        assert_eq!(book.google("bob@gmail.com"), None);
        fake.write(&format!("{WORK}a.ics"), &ics("a", "Lunch", ""));
        let job = book.job(&source, &here()).unwrap();
        let report = job.run(transport.clone(), auth("abcd efgh ijkl mnop"));
        assert_eq!(report.failure, None);
        book.take(report, &here());
        assert_eq!(all(&book), ["Lunch"]);
    }

    #[test]
    fn an_account_moves_to_all_of_its_calendars_and_keeps_the_one_it_had() {
        let fake = Arc::new(Fake::new(Ways::default()));
        fake.write(&format!("{WORK}a.ics"), &ics("a", "Lunch", ""));
        let auth = Auth::Password {
            user: "ann".into(),
            password: "secret".into(),
        };
        let work = Url::parse(&format!("https://cal.example.com{WORK}")).unwrap();
        let dav = Dav::new(fake.clone(), auth.clone(), &work);
        let mut book = Book::default();
        let one = dav.place(&work).unwrap();
        let (source, _) = book.add_dav(&work, &one, "ann", "ann", None);
        let sync = |book: &mut Book| {
            let job = book.job(&source, &here()).unwrap();
            let report = job.run(fake.clone(), auth.clone());
            assert_eq!(report.failure, None);
            book.take(report, &here());
        };
        sync(&mut book);
        assert!(book.is_one_calendar(&source));
        let had = book.calendars()[0].id.clone();
        book.set_color(&had, 0x123456);

        let all = dav.whole_place(&work).unwrap();
        let home = Url::parse(&all.home).unwrap();
        // Not yet sent, and not lost by the move.
        book.add(&had, &draft("Ours", 4), "uid-ours", now(), &here())
            .unwrap();
        assert!(book.has_waiting(&source));
        assert!(book.move_dav(&source, &home, &all, "ann", None).is_some());
        assert_eq!(book.calendars().len(), 1);
        sync(&mut book);
        assert!(!book.is_one_calendar(&source) && !book.has_waiting(&source));
        assert_eq!(fake.paths().len(), 2);
        let calendars = book.calendars();
        assert_eq!(calendars.len(), 2);
        let kept = calendars.iter().find(|c| c.id == had).unwrap();
        assert_eq!((kept.color, kept.url.as_str()), (0x123456, work.as_str()));
        assert_eq!(super::tests::all(&book), ["Lunch", "Ours"]);

        // The same account twice is once.
        let (other, _) = book.add_dav(&work, &one, "ann", "ann", None);
        assert!(book.move_dav(&other, &home, &all, "ann", None).is_none());
        // On another server, none of the old one's calendars stay to be asked for there.
        let away = Place {
            home: "https://dav.example.org/ann/".into(),
            ..all
        };
        let there = Url::parse(&away.home).unwrap();
        assert!(book.move_dav(&source, &there, &away, "ann", None).is_some());
        assert!(book.calendars().iter().all(|c| c.source != source));
    }

    #[test]
    fn events_go_both_ways() {
        for ways in [
            Ways::default(),
            Ways {
                tokens: false,
                etags_on_put: false,
                ..Ways::default()
            },
        ] {
            let mut desk = Desk::new(ways);
            assert_eq!(desk.book.calendars().len(), 2);
            desk.fake
                .write(&format!("{WORK}a.ics"), &ics("a", "Theirs", ""));
            let ours = desk.add("Ours", 4);
            // Before any sync.
            assert_eq!(desk.titles(), ["Ours"]);
            assert!(desk.book.waits(&ours));
            desk.sync();
            assert_eq!(desk.titles(), ["Theirs", "Ours"]);
            assert!(!desk.book.waits(&ours));
            assert!(desk.fake.read(&ours.href).unwrap().contains("SUMMARY:Ours"));
            desk.retitle(&ours, "Ours again");
            desk.sync();
            assert!(desk.fake.read(&ours.href).unwrap().contains("Ours again"));
            desk.fake.remove(&format!("{WORK}a.ics"));
            desk.remove(&ours);
            assert_eq!(desk.titles(), ["Theirs"]);
            desk.sync();
            assert_eq!(desk.titles(), Vec::<String>::new());
            assert!(desk.fake.paths().is_empty());
            // Nothing changed: only the list is asked for, and the one that says nothing of
            // its state.
            desk.fake.asked();
            desk.sync();
            assert_eq!(
                desk.fake.asked(),
                ["PROPFIND /dav/ann/", "REPORT /dav/ann/shared/"]
            );
        }
    }

    #[test]
    fn what_was_done_offline_is_sent_in_order_later() {
        let mut desk = Desk::new(Ways::default());
        desk.fake.state.lock().unwrap().offline = true;
        let key = desk.add("Plan", 4);
        desk.retitle(&key, "Better plan");
        let report = desk.run();
        assert!(matches!(report.failure, Some(Failure::Offline(_))));
        assert_eq!(desk.book.take(report, &here()).1, []);
        assert_eq!(desk.titles(), ["Better plan"]);
        assert_eq!(desk.book.index().waiting.len(), 2);
        desk.fake.state.lock().unwrap().offline = false;
        desk.sync();
        assert_eq!(desk.titles(), ["Better plan"]);
        assert!(desk.book.index().waiting.is_empty());
        assert!(desk.fake.read(&key.href).unwrap().contains("Better plan"));
    }

    #[test]
    fn a_change_there_and_one_here_are_both_kept() {
        let mut desk = Desk::new(Ways::default());
        let path = format!("{WORK}a.ics");
        desk.fake.write(&path, &ics("a", "Lunch", ""));
        desk.sync();
        let key = desk.book.by_uid("a").unwrap();
        desk.retitle(&key, "Long lunch");
        desk.fake
            .write(&path, &ics("a", "Lunch", "LOCATION:Room 4\r\n"));
        assert_eq!(desk.sync(), []);
        let there = desk.fake.read(&path).unwrap();
        assert!(
            there.contains("Long lunch") && there.contains("Room 4"),
            "{there}"
        );
        let event = desk
            .book
            .object(&key)
            .unwrap()
            .events()
            .next()
            .unwrap()
            .clone();
        assert_eq!((&*event.title, &*event.place), ("Long lunch", "Room 4"));
    }

    #[test]
    fn a_change_to_an_event_removed_there_is_given_up_and_said() {
        let mut desk = Desk::new(Ways::default());
        let path = format!("{WORK}a.ics");
        desk.fake.write(&path, &ics("a", "Lunch", ""));
        desk.sync();
        let key = desk.book.by_uid("a").unwrap();
        desk.retitle(&key, "Long lunch");
        desk.fake.remove(&path);
        let refused = desk.sync();
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].why, Failure::Gone);
        assert_eq!(desk.titles(), Vec::<String>::new());
        // Removed in both places is what was wanted.
        desk.fake.write(&path, &ics("a", "Lunch", ""));
        desk.sync();
        desk.remove(&key);
        desk.fake.remove(&path);
        assert_eq!(desk.sync(), []);
    }

    #[test]
    fn a_refused_change_goes_and_a_moved_event_is_never_lost() {
        let mut desk = Desk::new(Ways::default());
        let key = desk.add("Keep me", 4);
        desk.sync();
        let (local, _) = desk.book.add_here("Mine", COLORS[0]);
        // To this device and back.
        let (kept, dirty) = desk.book.move_to(&key, &local, &here()).unwrap();
        assert!(dirty.files.contains(&local));
        assert_eq!(desk.titles(), ["Keep me"]);
        desk.sync();
        assert!(desk.fake.paths().is_empty());
        let work = desk.work();
        desk.book.move_to(&kept, &work, &here()).unwrap();
        desk.fake.state.lock().unwrap().refuse = Some(403);
        let refused = desk.sync();
        assert_eq!(
            refused[0].why,
            Failure::Refused(403, "Not in this calendar".into())
        );
    }

    #[test]
    fn a_move_refused_by_the_server_leaves_the_event_where_it_was() {
        let mut desk = Desk::new(Ways::default());
        let shared = "/dav/ann/shared/a.ics";
        desk.fake.write(shared, &ics("a", "Shared", ""));
        let key = desk.add("Keep me", 4);
        desk.sync();
        let other = desk.book.calendars()[1].id.clone();
        // It can only be read.
        assert!(desk.book.move_to(&key, &other, &here()).is_err());
        desk.book
            .index
            .calendars
            .iter_mut()
            .for_each(|c| c.writable = true);
        desk.book.move_to(&key, &other, &here()).unwrap();
        desk.fake.state.lock().unwrap().refuse = Some(403);
        assert_eq!(desk.sync().len(), 1);
        assert_eq!(desk.titles(), ["Shared", "Keep me"]);
        assert!(desk.fake.read(&key.href).is_some());
    }

    #[test]
    fn a_wrong_password_keeps_everything_waiting() {
        let mut desk = Desk::new(Ways::default());
        desk.add("Plan", 4);
        desk.password = "old".into();
        let report = desk.run();
        assert_eq!(report.failure, Some(Failure::SignIn));
        desk.book.take(report, &here());
        assert_eq!(desk.book.index().waiting.len(), 1);
        assert_eq!(desk.titles(), ["Plan"]);
    }

    #[test]
    fn an_add_whose_answer_was_lost_is_not_added_twice() {
        let mut desk = Desk::new(Ways::default());
        let key = desk.add("Once", 4);
        // It got there.
        let ics = match &desk.book.index().waiting[0].what {
            What::Add { ics } => ics.clone(),
            other => panic!("{other:?}"),
        };
        desk.fake.write(&key.href, &ics);
        assert_eq!(desk.sync(), []);
        assert_eq!(desk.titles(), ["Once"]);
        assert_eq!(desk.fake.paths().len(), 1);
    }

    #[test]
    fn a_change_made_while_a_sync_runs_is_kept() {
        let mut desk = Desk::new(Ways::default());
        let key = desk.add("First", 4);
        let report = desk.run();
        desk.retitle(&key, "Second");
        desk.book.take(report, &here());
        assert_eq!(desk.titles(), ["Second"]);
        assert_eq!(desk.book.index().waiting.len(), 1);
        desk.sync();
        assert!(desk.fake.read(&key.href).unwrap().contains("Second"));
    }

    #[test]
    fn a_series_split_here_is_two_events_there() {
        let mut desk = Desk::new(Ways::default());
        let work = desk.work();
        let mut daily = draft("Daily", 2);
        daily.rule = Some("FREQ=DAILY;COUNT=6".into());
        let (key, _) = desk
            .book
            .add(&work, &daily, "daily", now(), &here())
            .unwrap();
        desk.sync();
        let to = "2027-01-01T00:00:00Z".parse().unwrap();
        let third = desk.book.between(now(), to, &here())[2].at.clone();
        let was = third.draft();
        let mut then = was.clone();
        then.title = "Later".into();
        let change = Change::Edit {
            id: third.id.clone(),
            scope: Scope::Following,
            was: was.into(),
            now: then.into(),
            me: None,
        };
        desk.book
            .change(&key, change, "daily-2", now(), &here())
            .unwrap();
        let split = ["Daily", "Daily", "Later", "Later", "Later", "Later"];
        assert_eq!(desk.titles(), split);
        desk.sync();
        assert_eq!(desk.titles(), split);
        assert_eq!(desk.fake.paths().len(), 2);
    }

    #[test]
    fn a_calendar_that_is_gone_or_new_there_is_so_here() {
        let mut desk = Desk::new(Ways::default());
        desk.fake
            .write("/dav/ann/shared/a.ics", &ics("a", "Shared", ""));
        desk.sync();
        let work = desk.work();
        desk.book.set_name(&work, "Job");
        desk.book.set_color(&work, 0x123456);
        desk.sync();
        let calendar = desk.book.calendar(&work).unwrap();
        assert_eq!((&*calendar.name, calendar.color), ("Job", 0x123456));
        let shared = desk.book.calendars()[1].id.clone();
        desk.book.set_shown(&shared, false);
        assert_eq!(desk.titles(), Vec::<String>::new());
        let only = vec![Listed {
            url: format!("https://cal.example.com{WORK}"),
            name: "Work".into(),
            writable: true,
            ..Listed::default()
        }];
        let source = desk.source.clone();
        let dirty = desk.book.list(&source, only);
        assert_eq!(dirty.files, std::slice::from_ref(&shared));
        assert!(desk.book.calendar(&shared).is_none());
    }

    #[test]
    fn reminders_come_before_their_events() {
        let mut desk = Desk::new(Ways::default());
        let work = desk.work();
        let mut plan = draft("Plan", 2);
        plan.alarms = vec![15, 1440];
        plan.rule = Some("FREQ=DAILY".into());
        desk.book.add(&work, &plan, "plan", now(), &here()).unwrap();
        // 10:00 in New York is 15:00 UTC.
        let at = |t: &str| t.parse::<Timestamp>().unwrap();
        let due = desk.book.reminders(
            at("2026-12-01T14:00:00Z"),
            at("2026-12-02T15:00:00Z"),
            &here(),
        );
        let times: Vec<_> = due
            .iter()
            .map(|(t, s)| (t.to_string(), s.at.start.to_string()))
            .collect();
        assert_eq!(
            times,
            [
                (
                    "2026-12-01T15:00:00Z".to_string(),
                    "2026-12-02T15:00:00Z".to_string()
                ),
                ("2026-12-02T14:45:00Z".into(), "2026-12-02T15:00:00Z".into()),
                ("2026-12-02T15:00:00Z".into(), "2026-12-03T15:00:00Z".into()),
            ]
        );
    }

    #[test]
    fn search_finds_what_is_next_and_then_what_was() {
        let mut desk = Desk::new(Ways::default());
        desk.add("Dentist visit", 20);
        let mut old = draft("Dentist", 1);
        old.start = When::At(datetime(2025, 5, 1, 9, 0, 0, 0), Zone::Utc);
        old.end = When::At(datetime(2025, 5, 1, 10, 0, 0, 0), Zone::Utc);
        old.guests = vec![Person {
            name: Some("Bo Li".into()),
            email: "bo@example.com".into(),
        }];
        let work = desk.work();
        desk.book.add(&work, &old, "old", now(), &here()).unwrap();
        let found = |q: &str| -> Vec<String> {
            let all = desk.book.search(q, now(), &here(), 10);
            all.iter().map(|s| s.at.event.title.clone()).collect()
        };
        assert_eq!(found("dentist"), ["Dentist visit", "Dentist"]);
        assert_eq!(found("DENT bo"), ["Dentist"]);
        assert!(found("  ").is_empty() && found("nothing").is_empty());
    }

    #[test]
    fn an_answer_is_sent_with_the_event() {
        let mut desk = Desk::new(Ways::default());
        let path = format!("{WORK}i.ics");
        let invited = "ORGANIZER:mailto:bob@example.com\r\n\
ATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:ann@example.com\r\n";
        desk.fake.write(&path, &ics("i", "Review", invited));
        desk.sync();
        let key = desk.book.by_uid("i").unwrap();
        let change = Change::Answer {
            id: None,
            mine: vec!["ann@example.com".into()],
            answer: Answer::Yes,
        };
        desk.book.change(&key, change, "x", now(), &here()).unwrap();
        desk.sync();
        assert!(desk.fake.read(&path).unwrap().contains("PARTSTAT=ACCEPTED"));
    }

    /// A calendar by link that changes, then answers that nothing did.
    struct Site(std::sync::Mutex<(String, u32)>);

    impl Transport for Site {
        fn send(&self, request: &dav::Request) -> Result<dav::Response, String> {
            let state = self.0.lock().unwrap();
            let etag = format!("\"{}\"", state.1);
            let known = request
                .headers
                .iter()
                .any(|(k, v)| *k == "If-None-Match" && *v == etag);
            Ok(dav::Response {
                status: if known { 304 } else { 200 },
                headers: vec![("etag".into(), etag)],
                body: state.0.clone().into_bytes(),
            })
        }
    }

    #[test]
    fn a_calendar_by_link_is_followed() {
        let file = |titles: &[&str]| {
            let events: String = titles
                .iter()
                .map(|t| format!("BEGIN:VEVENT\nUID:{t} 1\nSUMMARY:{t}\nDTSTART:20261203T120000Z\nEND:VEVENT\n"))
                .collect();
            format!("BEGIN:VCALENDAR\nX-WR-CALNAME:Matches\n{events}END:VCALENDAR")
        };
        let site = Arc::new(Site(std::sync::Mutex::new((file(&["A", "B"]), 1))));
        let mut book = Book::default();
        let url = dav::feed_address("webcal://example.com/m.ics").unwrap();
        let (source, _) = book.add_link(&url, "");
        assert_eq!(book.add_link(&url, "").0, source);
        let sync = |book: &mut Book| {
            let report = book
                .job(&source, &here())
                .unwrap()
                .run(site.clone(), Auth::None);
            assert_eq!(report.failure, None);
            book.take(report, &here()).0
        };
        sync(&mut book);
        assert_eq!(all(&book), ["A", "B"]);
        assert_eq!(book.calendars()[0].name, "Matches");
        assert_eq!(sync(&mut book), Dirty::default());
        *site.0.lock().unwrap() = (file(&["B", "C"]), 2);
        sync(&mut book);
        assert_eq!(all(&book), ["B", "C"]);
        let key = book.by_uid("B 1").unwrap();
        let gone = Change::Remove {
            id: None,
            scope: Scope::All,
        };
        assert!(book.change(&key, gone, "x", now(), &here()).is_err());
    }

    #[test]
    fn a_calendar_here_keeps_its_events_without_a_server() {
        let mut book = Book::default();
        let (id, _) = book.add_here("Home", COLORS[1]);
        let (key, dirty) = book
            .add(&id, &draft("Read", 5), "r", now(), &here())
            .unwrap();
        assert_eq!((dirty.index, &dirty.files), (false, &vec![id.clone()]));
        assert!(book.index().waiting.is_empty());
        assert!(
            book.job(&book.calendar(&id).unwrap().source.clone(), &here())
                .is_none()
        );
        let again = Book::new(book.index().clone(), |c| book.files(c).cloned(), &here());
        assert_eq!(all(&again), ["Read"]);
        let gone = Change::Remove {
            id: None,
            scope: Scope::All,
        };
        book.change(&key, gone, "x", now(), &here()).unwrap();
        assert!(all(&book).is_empty());
    }

    #[test]
    fn names_of_files_are_plain() {
        assert_eq!(file_name("a1-b2@example.com"), "a1-b2-example.com.ics");
        for odd in ["", "../../etc", "日本", "a/b", ".hidden"] {
            let name = file_name(odd);
            assert_eq!(name.len(), 36, "{odd}: {name}");
        }
    }
}
