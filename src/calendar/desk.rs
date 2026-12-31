//! The calendars, kept and in sync: the engine's `Book`, its records in an encrypted store
//! of its own (`Store::open_shared("calendar")`), its syncs off the main thread, and the
//! reminders as they come due. One for the app, whether or not the calendar is on screen.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{App, AppContext as _, Context, Entity, EventEmitter, SharedString, Task};
use mirador_calendar::Url;
use mirador_calendar::book::{
    self, Book, Dirty, Files, Index, Key, Kind, Refused, Report, Seen, Source,
};
use mirador_calendar::dav::{Auth, Dav, Failure, Place, Transport};
use mirador_calendar::event::{Draft, Event};
use mirador_calendar::graph::{self, Graph};
use mirador_calendar::jiff::{SignedDuration, Timestamp, tz::TimeZone};
use mirador_calendar::object::{Change, Object};
use mirador_core::phone_setup::CalendarLook;
use mirador_core::store::Store;

use super::keys::{Keychain, Keys};
use super::net::{self, Net, Search};
use super::phone::{ForPhone, Offered};
use super::signin::{self, Access, Client, Provider, SignIn, Tokens, Trouble};

const STORE: &str = "calendar";
const INDEX: &str = "calendars";
const REMINDED: &str = "reminded";
const LOOKS: &str = "looks";
/// How often the servers are asked what is new.
const EVERY: SignedDuration = SignedDuration::from_mins(10);
/// A change waits this long to be sent: several made one after another go together.
const SOON: Duration = Duration::from_secs(2);
/// How often the clock is looked at, for reminders and the next sync. A computer that slept
/// is caught up within this.
const BEAT: Duration = Duration::from_secs(20);
/// How often the port is looked at that a browser comes back to from a sign-in.
const LOOK: Duration = Duration::from_millis(150);
/// How far ahead the reminders are worked out at once.
const AHEAD: SignedDuration = SignedDuration::from_hours(6);

/// The record of a calendar's events.
fn record(calendar: &str) -> String {
    format!("events-{calendar}")
}

/// The calendars as they were kept.
pub(super) fn kept_book(store: &Store) -> Book {
    let index = store.load::<Index>(INDEX).unwrap_or_default();
    let files = |id: &str| store.load::<Files>(&record(id));
    Book::new(index, files, &here())
}

pub enum DeskEvent {
    /// These are due now.
    Remind(Vec<Seen>),
    /// The servers are being asked what is new: as the app starts, wakes or is online again,
    /// and every so often.
    Asking,
}

impl EventEmitter<DeskEvent> for Desk {}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Its records are being read.
    Reading,
    Ready,
    /// They could not be: what the keychain or the disk said. Nothing is written over them.
    Locked(SharedString),
}

/// Whether an event's guests have an address the account `source` is known by.
fn knows(source: &Source, event: &Event) -> bool {
    let has = |m: &String| event.guests.iter().any(|g| g.person.is(m));
    source.emails.iter().any(has)
}

pub struct Desk {
    book: Book,
    state: State,
    pub(super) store: Option<Arc<Store>>,
    opening: bool,
    unsaved: Dirty,
    /// How calendars looked on the computer this one was set up from, until each is here
    /// (`computer`).
    pub(super) looks: Vec<CalendarLook>,
    pub(super) looks_unsaved: bool,
    /// Sample calendars: nothing is kept, and nothing is asked of a server.
    sample: bool,
    pub(super) transport: Arc<dyn Transport>,
    pub(super) sign_ins: SignIns,
    syncing: HashSet<String>,
    /// Asked to sync while it did: once more after.
    again: HashSet<String>,
    problems: HashMap<String, Failure>,
    updated: Option<Timestamp>,
    asked: Option<Timestamp>,
    refused: Vec<Refused>,
    pub(super) reminded: Option<Timestamp>,
    due: Vec<(Timestamp, Seen)>,
    due_until: Option<Timestamp>,
    /// The addresses of the mail accounts, which the user is invited by too.
    own: Vec<String>,
    _soon: Option<Task<()>>,
    _beat: Option<Task<()>>,
}

/// The clock and the time zone, as the system has them now.
pub fn here() -> TimeZone {
    TimeZone::system()
}

/// What signs in to the accounts: kept secrets, and the access they gave for now. Used off
/// the main thread, by one sync of an account at a time.
#[derive(Clone)]
pub(super) struct SignIns {
    pub(super) keys: Arc<dyn Keys>,
    /// By account; never written down.
    access: Arc<Mutex<HashMap<String, Access>>>,
    /// The app's registration with a provider.
    pub(super) client: fn(Provider) -> Option<Client>,
}

impl SignIns {
    /// The sign-in of an account: its own password or its mail account's, or access given
    /// for the sign-in on its provider's page. Blocking.
    fn auth(&self, source: &Source, transport: &dyn Transport) -> Result<Auth, Failure> {
        if let Kind::Dav { user, mail, .. } = &source.kind {
            let password = kept(match mail {
                Some(account) => self.keys.of_mail(account),
                None => self.keys.password(&source.id),
            })?;
            return Ok(Auth::Password {
                user: user.clone(),
                password,
            });
        }
        let Some(provider) = Provider::of(&source.kind) else {
            return Ok(Auth::None);
        };
        let access = self
            .access
            .lock()
            .expect("no panic here")
            .get(&source.id)
            .cloned();
        if let Some(access) = access.filter(|a| a.lasts(Timestamp::now())) {
            return Ok(Auth::Token(access.token));
        }
        let client = (self.client)(provider).ok_or(Failure::SignIn)?;
        let mail = source.kind.mail();
        let refresh = kept(match mail {
            Some(account) => self.keys.microsoft_of_mail(account),
            None => self.keys.password(&source.id),
        })?;
        let tokens = signin::renew(transport, provider, &client, &refresh)?;
        // A mail account's is renewed and kept by its mail: the one there stays good.
        let new = tokens.refresh.as_ref().filter(|_| mail.is_none());
        if let Some(new) = new.filter(|new| **new != refresh)
            && let Err(why) = self.keys.keep(&source.id, new)
        {
            // The one there is stays good for weeks.
            eprintln!("mirador: the calendar's sign-in was not kept: {why:#}");
        }
        let token = tokens.access.token.clone();
        self.remember(&source.id, tokens.access);
        Ok(Auth::Token(token))
    }

    fn remember(&self, source: &str, access: Access) {
        let mut all = self.access.lock().expect("no panic here");
        all.insert(source.to_string(), access);
    }

    /// Access that was turned away, or belongs to an account that was removed.
    fn drop_access(&self, source: &str) {
        self.access.lock().expect("no panic here").remove(source);
    }
}

/// An account that signed in on its provider's page, not added yet.
pub struct Arrived {
    pub user: String,
    from: From,
    tokens: Tokens,
    /// The mail account whose sign-in it is.
    mail: Option<String>,
}

enum From {
    Microsoft(graph::Account),
    Google(Place),
}

/// A sign-in begun: the page to open, and what comes of it, waited for until it is dropped.
pub struct Begun {
    pub page: String,
    pub arrives: Task<Result<Arrived, Trouble>>,
}

/// Who it is that signed in, and where their calendars are. `mail` is the mail account whose
/// sign-in it is, if it is one's. Blocking.
fn arrive(
    provider: Provider,
    tokens: Tokens,
    mail: Option<String>,
    transport: Arc<dyn Transport>,
) -> Result<Arrived, Failure> {
    let auth = Auth::Token(tokens.access.token.clone());
    Ok(match provider {
        Provider::Microsoft => {
            let graph = Graph::new(transport, auth, Vec::new(), here());
            let account = graph.account()?;
            // An account without a mailbox has no calendars either: better known now.
            graph.calendars()?;
            Arrived {
                user: account.emails.first().cloned().unwrap_or_default(),
                from: From::Microsoft(account),
                tokens,
                mail,
            }
        }
        Provider::Google => {
            let user = tokens.email.clone().unwrap_or_default();
            let place = book::google_place(transport, auth, &user)?;
            Arrived {
                user,
                from: From::Google(place),
                tokens,
                mail,
            }
        }
    })
}

impl Desk {
    /// The app's calendars: read from disk, then kept in sync.
    pub fn start(sample: bool, cx: &mut App) -> Entity<Desk> {
        cx.new(|cx| {
            let mut desk = Desk::empty();
            if sample {
                desk.sample = true;
                desk.book = super::sample::book(&here());
                desk.updated = Some(Timestamp::now());
            } else if !cfg!(test) {
                desk.read(cx);
            }
            desk
        })
    }

    pub(super) fn empty() -> Desk {
        Desk {
            book: Book::default(),
            state: State::Ready,
            store: None,
            opening: false,
            unsaved: Dirty::default(),
            looks: Vec::new(),
            looks_unsaved: false,
            sample: false,
            transport: Arc::new(Net::new()),
            sign_ins: SignIns {
                keys: Arc::new(Keychain),
                access: Arc::default(),
                client: Provider::client,
            },
            syncing: HashSet::new(),
            again: HashSet::new(),
            problems: HashMap::new(),
            updated: None,
            asked: None,
            refused: Vec::new(),
            reminded: None,
            due: Vec::new(),
            due_until: None,
            own: Vec::new(),
            _soon: None,
            _beat: None,
        }
    }

    /// Reads the records there are. With none, nothing is made: neither a folder nor a key in
    /// the keychain, until there is a calendar to keep.
    pub(super) fn read(&mut self, cx: &mut Context<Self>) {
        let made = crate::folders::data_file(&format!("shared-{STORE}"))
            .is_some_and(|folder| folder.is_dir());
        if !made {
            self.state = State::Ready;
            self.reminded = Some(Timestamp::now());
            self.beat(cx);
            return;
        }
        self.state = State::Reading;
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_spawn(async move {
                    let store = Arc::new(Store::open_shared(STORE)?);
                    let book = kept_book(&store);
                    let reminded = store.load::<Timestamp>(REMINDED);
                    let looks = store.load::<Vec<CalendarLook>>(LOOKS);
                    anyhow::Ok((store, book, reminded, looks.unwrap_or_default()))
                })
                .await;
            this.update(cx, |this, cx| {
                match read {
                    Ok((store, book, reminded, looks)) => {
                        this.store = Some(store);
                        this.book = book;
                        this.looks = looks;
                        this.state = State::Ready;
                        this.reminded = Some(reminded.unwrap_or_else(Timestamp::now));
                        this.sync_all(cx);
                    }
                    Err(why) => this.state = State::Locked(format!("{why:#}").into()),
                }
                this.beat(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Looks at the clock from now on.
    fn beat(&mut self, cx: &mut Context<Self>) {
        self._beat = Some(cx.spawn(async move |this, cx| {
            loop {
                if this
                    .update(cx, |this, cx| this.tick(Timestamp::now(), cx))
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(BEAT).await;
            }
        }));
    }

    pub(super) fn tick(&mut self, now: Timestamp, cx: &mut Context<Self>) {
        self.remind(now, cx);
        let old = self.asked.is_none_or(|at| now.duration_since(at) >= EVERY);
        if old && self.state == State::Ready {
            self.sync_all(cx);
        }
    }

    // --------------------------------------------------------------------- what there is

    pub fn book(&self) -> &Book {
        &self.book
    }

    pub(super) fn book_mut(&mut self) -> &mut Book {
        &mut self.book
    }

    /// The accounts and links a phone set up from here can have.
    pub fn offered_to_phone(&self) -> Vec<Offered> {
        super::phone::offered(self.book.sources(), self.book.calendars())
    }

    /// Those, as they are now, to read off the main thread.
    pub fn for_phone(&self) -> ForPhone {
        ForPhone {
            sources: self.book.sources().to_vec(),
            calendars: self.book.calendars().to_vec(),
            keys: self.sign_ins.keys.clone(),
            microsoft: (self.sign_ins.client)(Provider::Microsoft).map(|client| client.id),
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Whether accounts can be added by themselves: what is here is known, and is no sample.
    pub fn ready(&self) -> bool {
        self.state == State::Ready && !self.sample
    }

    pub fn syncing(&self) -> bool {
        !self.syncing.is_empty()
    }

    pub fn problem(&self, source: &str) -> Option<&Failure> {
        self.problems.get(source)
    }

    /// When a server last answered, all of it.
    pub fn updated(&self) -> Option<Timestamp> {
        self.updated
    }

    /// Changes a server would not take, until the user has seen them.
    pub fn refused(&self) -> &[Refused] {
        &self.refused
    }

    pub fn seen_refused(&mut self, cx: &mut Context<Self>) {
        self.refused.clear();
        cx.notify();
    }

    pub fn set_own(&mut self, own: Vec<String>) {
        self.own = own;
    }

    /// The addresses the user is invited by in `calendar`: its account's, and those of
    /// their mail, whose invitations are put in any calendar.
    pub fn mine(&self, calendar: &str) -> Vec<String> {
        let account = self.book.source_of(calendar);
        let account = account.into_iter().flat_map(|s| &s.emails);
        account.chain(&self.own).cloned().collect()
    }

    /// Whether the server of `calendar` sends the user's answer to an invitation itself: it
    /// does that for the address it knows them by.
    pub fn tells(&self, calendar: &str, event: &Event) -> bool {
        let source = self.book.source_of(calendar);
        source.is_some_and(|source| source.invites && knows(source, event))
    }

    /// The calendar an invitation goes in: one of the account that was invited, where there
    /// is one, else that of new events.
    pub fn calendar_for_invited(&self, event: &Event, chosen: Option<&str>) -> Option<String> {
        let invited = |id: &str| self.book.source_of(id).is_some_and(|s| knows(s, event));
        let new = self.calendar_for_new(chosen)?;
        if invited(&new) {
            return Some(new);
        }
        let mut theirs = self.book.calendars().iter();
        let theirs = theirs.find(|c| c.writable && c.shown && invited(&c.id));
        Some(theirs.map_or(new, |c| c.id.clone()))
    }

    /// The calendar new events go in: `chosen`, while it can take them, else the first that
    /// can.
    pub fn calendar_for_new(&self, chosen: Option<&str>) -> Option<String> {
        let takes = |id: &str| self.book.calendar(id).is_some_and(|c| c.writable);
        chosen
            .filter(|id| takes(id))
            .map(str::to_string)
            .or_else(|| {
                let mut all = self.book.calendars().iter().filter(|c| c.writable);
                all.clone()
                    .find(|c| c.shown)
                    .or_else(|| all.next())
                    .map(|c| c.id.clone())
            })
    }

    // --------------------------------------------------------------------------- changes

    pub fn add(
        &mut self,
        calendar: &str,
        draft: &Draft,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<Key> {
        let (key, dirty) =
            self.book
                .add(calendar, draft, &fresh_uid(), Timestamp::now(), &here())?;
        self.changed(dirty, Some(calendar), cx);
        Ok(key)
    }

    /// An invitation, or an event of another calendar.
    pub fn add_object(
        &mut self,
        calendar: &str,
        object: &Object,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<Key> {
        let (key, dirty) = self.book.add_object(calendar, object, None, &here())?;
        self.changed(dirty, Some(calendar), cx);
        Ok(key)
    }

    pub fn change(
        &mut self,
        key: &Key,
        change: Change,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let dirty = self
            .book
            .change(key, change, &fresh_uid(), Timestamp::now(), &here())?;
        self.changed(dirty, Some(&key.calendar), cx);
        Ok(())
    }

    pub fn move_to(
        &mut self,
        key: &Key,
        calendar: &str,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<Key> {
        let (new, dirty) = self.book.move_to(key, calendar, &here())?;
        self.changed(dirty, Some(calendar), cx);
        self.sync_soon(&key.calendar, cx);
        Ok(new)
    }

    pub fn add_here(&mut self, name: &str, color: u32, cx: &mut Context<Self>) -> String {
        let (id, dirty) = self.book.add_here(name, color);
        self.changed(dirty, None, cx);
        id
    }

    pub fn add_link(&mut self, url: &Url, name: &str, cx: &mut Context<Self>) -> String {
        let (source, dirty) = self.book.add_link(url, name);
        self.changed(dirty, None, cx);
        self.sync(&source, cx);
        source
    }

    /// An account found by `find`. `password` is one of its own, else its mail account's is
    /// used.
    pub fn add_account(
        &mut self,
        found: &Found,
        password: Option<String>,
        cx: &mut Context<Self>,
    ) -> String {
        let (id, dirty) = self.book.add_dav(
            &found.address,
            &found.place,
            &found.user,
            &found.name,
            found.mail.as_deref(),
        );
        self.added(&id, dirty, password, cx);
        id
    }

    /// `source` was just added (`dirty`), with a password or sign-in of its own if it has one.
    pub(super) fn added(
        &mut self,
        source: &str,
        dirty: Dirty,
        password: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.changed(dirty, None, cx);
        match password {
            Some(password) => self.keep_password(source, password, cx),
            None => self.sync(source, cx),
        }
    }

    /// Signs in to a calendar account with this password from now on.
    pub fn set_password(&mut self, source: &str, password: String, cx: &mut Context<Self>) {
        let dirty = self.book.own_sign_in(source);
        self.changed(dirty, None, cx);
        self.keep_password(source, password, cx);
    }

    fn keep_password(&mut self, source: &str, password: String, cx: &mut Context<Self>) {
        let source = source.to_string();
        let (id, keys) = (source.clone(), self.sign_ins.keys.clone());
        cx.spawn(async move |this, cx| {
            let kept = cx
                .background_spawn(async move { keys.keep(&id, &password) })
                .await;
            this.update(cx, |this, cx| {
                if let Err(why) = kept {
                    eprintln!("mirador: the calendar's password was not kept: {why:#}");
                }
                this.sync(&source, cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn remove_source(&mut self, id: &str, cx: &mut Context<Self>) {
        let dirty = self.book.remove_source(id);
        self.problems.remove(id);
        self.changed(dirty, None, cx);
        if !self.sample {
            self.sign_ins.drop_access(id);
            let (id, keys) = (id.to_string(), self.sign_ins.keys.clone());
            cx.background_spawn(async move { keys.forget(&id) })
                .detach();
        }
    }

    pub fn remove_here(&mut self, id: &str, cx: &mut Context<Self>) {
        let dirty = self.book.remove_here(id);
        self.changed(dirty, None, cx);
    }

    pub fn set_shown(&mut self, id: &str, shown: bool, cx: &mut Context<Self>) {
        let dirty = self.book.set_shown(id, shown);
        self.changed(dirty, None, cx);
    }

    pub fn set_color(&mut self, id: &str, color: u32, cx: &mut Context<Self>) {
        let dirty = self.book.set_color(id, color);
        self.changed(dirty, None, cx);
    }

    pub fn set_name(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        let dirty = self.book.set_name(id, name);
        self.changed(dirty, None, cx);
    }

    /// Keeps what changed, and sends what `calendar`'s server does not have yet.
    fn changed(&mut self, dirty: Dirty, calendar: Option<&str>, cx: &mut Context<Self>) {
        self.keep(dirty, cx);
        self.due_until = None;
        if let Some(calendar) = calendar {
            self.sync_soon(calendar, cx);
        }
        cx.notify();
    }

    // -------------------------------------------------------------------------- on disk

    fn keep(&mut self, dirty: Dirty, cx: &mut Context<Self>) {
        // Records that could not be read are not written over.
        if self.sample || dirty.is_empty() || matches!(self.state, State::Locked(_)) {
            return;
        }
        self.unsaved = std::mem::take(&mut self.unsaved).and(dirty);
        if self.store.is_some() {
            self.write();
            return;
        }
        if self.opening || cfg!(test) {
            return;
        }
        self.opening = true;
        cx.spawn(async move |this, cx| {
            let opened = cx
                .background_spawn(async move { Store::open_shared(STORE) })
                .await;
            this.update(cx, |this, cx| {
                this.opening = false;
                match opened {
                    Ok(store) => {
                        this.store = Some(Arc::new(store));
                        this.write();
                    }
                    Err(why) => {
                        this.state = State::Locked(format!("{why:#}").into());
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn write(&mut self) {
        let Some(store) = &self.store else { return };
        if std::mem::take(&mut self.looks_unsaved) {
            store.save_soon(LOOKS, self.looks.clone());
        }
        let dirty = std::mem::take(&mut self.unsaved);
        // The events first: an index that names a calendar finds its record.
        for id in &dirty.files {
            match self.book.files(id) {
                Some(files) => store.save_soon(&record(id), files.clone()),
                None => store.remove(&record(id)),
            }
        }
        if dirty.index {
            store.save_soon(INDEX, self.book.index().clone());
        }
    }

    // ------------------------------------------------------------------------ in sync

    pub fn sync_all(&mut self, cx: &mut Context<Self>) {
        self.asked = Some(Timestamp::now());
        let ids: Vec<String> = self.book.sources().iter().map(|s| s.id.clone()).collect();
        for id in ids {
            self.sync(&id, cx);
        }
        if self.state == State::Ready {
            cx.emit(DeskEvent::Asking);
        }
    }

    fn sync_soon(&mut self, calendar: &str, cx: &mut Context<Self>) {
        let Some(source) = self.book.source_of(calendar) else {
            return;
        };
        if self.sample || source.kind == Kind::Here {
            return;
        }
        // The timer is one for all, so whoever waits is named by what they have waiting.
        self._soon = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SOON).await;
            this.update(cx, |this, cx| {
                let waiting: Vec<String> = this
                    .book
                    .sources()
                    .iter()
                    .map(|s| s.id.clone())
                    .filter(|id| this.book.job(id, &here()).is_some_and(|job| job.sends()))
                    .collect();
                for id in waiting {
                    this.sync(&id, cx);
                }
            })
            .ok();
        }));
    }

    pub fn sync(&mut self, source: &str, cx: &mut Context<Self>) {
        if self.sample {
            return;
        }
        if self.syncing.contains(source) {
            self.again.insert(source.to_string());
            return;
        }
        let Some(job) = self.book.job(source, &here()) else {
            return;
        };
        self.syncing.insert(source.to_string());
        cx.notify();
        let (transport, sign_ins) = (self.transport.clone(), self.sign_ins.clone());
        cx.spawn(async move |this, cx| {
            let id = job.source.id.clone();
            let report = cx
                .background_spawn(async move {
                    let auth = sign_ins.auth(&job.source, &*transport)?;
                    let source = job.source.id.clone();
                    let report = job.run(transport, auth);
                    // Turned away before its time: the next sync asks for another.
                    if report.failure == Some(Failure::SignIn) {
                        sign_ins.drop_access(&source);
                    }
                    Ok(report)
                })
                .await;
            this.update(cx, |this, cx| this.synced(&id, report, cx))
                .ok();
        })
        .detach();
    }

    fn synced(&mut self, id: &str, report: Result<Report, Failure>, cx: &mut Context<Self>) {
        self.syncing.remove(id);
        let failure = match report {
            Ok(report) => {
                let failure = report.failure.clone();
                let (dirty, refused) = self.book.take(report, &here());
                self.refused.extend(refused);
                self.keep(dirty, cx);
                self.due_until = None;
                self.put_looks(cx);
                failure
            }
            Err(failure) => Some(failure),
        };
        match failure {
            Some(failure) if self.book.source(id).is_some() => {
                self.problems.insert(id.to_string(), failure);
            }
            Some(_) => {}
            None => {
                self.problems.remove(id);
                self.updated = Some(Timestamp::now());
            }
        }
        if self.again.remove(id) {
            self.sync(id, cx);
        }
        cx.notify();
    }

    // ----------------------------------------------------------------------- reminders

    /// Says what came due since the last look. After a long sleep, or a while closed, only
    /// for events that are not over.
    fn remind(&mut self, now: Timestamp, cx: &mut Context<Self>) {
        let Some(since) = self.reminded else { return };
        if self.sample || now <= since {
            return;
        }
        if self.due_until.is_none_or(|until| until <= now) {
            let until = now.checked_add(AHEAD).unwrap_or(now);
            self.due = self.book.reminders(since, until, &here());
            self.due_until = Some(until);
        }
        let ready = self.due.iter().take_while(|(at, _)| *at <= now).count();
        self.reminded = Some(now);
        if ready == 0 {
            return;
        }
        let ready: Vec<Seen> = self
            .due
            .drain(..ready)
            .filter(|(at, seen)| *at > since && seen.at.end >= now)
            .map(|(_, seen)| seen)
            .collect();
        if let Some(store) = &self.store {
            store.save_soon(REMINDED, now);
        }
        if !ready.is_empty() {
            cx.emit(DeskEvent::Remind(ready));
        }
    }

    // ------------------------------------------------------------------ a new account

    /// Looks for the calendars of an account.
    pub fn find(&self, look: Look, cx: &App) -> Task<Result<Found, Failure>> {
        let (transport, keys) = (self.transport.clone(), self.sign_ins.keys.clone());
        cx.background_spawn(async move {
            let (password, mail) = match look.with {
                With::Typed(password) => (password, None),
                With::Mail(account) => (kept(keys.of_mail(&account))?, Some(account)),
                With::Kept(source) => (kept(keys.password(&source))?, None),
            };
            let auth = Auth::Password {
                user: look.user.clone(),
                password,
            };
            let (address, place) = if look.whole {
                let one = Url::parse(&look.search.typed).map_err(|_| Failure::NoCalendars)?;
                let place = Dav::new(transport, auth, &one).whole_place(&one)?;
                let home = Url::parse(&place.home).map_err(|_| Failure::NoCalendars)?;
                (home, place)
            } else {
                net::find(&transport, &look.search, &auth)?
            };
            Ok(Found {
                address,
                place,
                user: look.user,
                name: look.name,
                mail,
            })
        })
    }

    /// The account `source` is where `found` says from now on, with a password of its own
    /// when one was typed. False when that account is here already.
    pub fn move_account(
        &mut self,
        source: &str,
        found: &Found,
        password: Option<String>,
        cx: &mut Context<Self>,
    ) -> bool {
        let moved = self.book.move_dav(
            source,
            &found.address,
            &found.place,
            &found.user,
            found.mail.as_deref(),
        );
        let Some(dirty) = moved else {
            return false;
        };
        self.problems.remove(source);
        self.changed(dirty, None, cx);
        match password {
            Some(password) => self.keep_password(source, password, cx),
            None => self.sync(source, cx),
        }
        true
    }
}

impl Desk {
    /// The providers whose page can be signed in to: those this copy of the app is
    /// registered with.
    pub fn provider(&self, provider: Provider) -> bool {
        (self.sign_ins.client)(provider).is_some()
    }

    /// Starts a sign-in on the provider's page. `hint` is an address to fill in there.
    pub fn begin(
        &self,
        provider: Provider,
        hint: Option<&str>,
        cx: &App,
    ) -> Result<Begun, Trouble> {
        let client = (self.sign_ins.client)(provider).ok_or(Trouble::Start)?;
        let (sign_in, page) = SignIn::start(provider, client, hint)?;
        let transport = self.transport.clone();
        let clock = cx.background_executor().clone();
        let arrives = cx.background_spawn(async move {
            let code = loop {
                match sign_in.code() {
                    Some(code) => break code?,
                    None => clock.timer(LOOK).await,
                }
            };
            let tokens = sign_in.finish(&code, &*transport)?;
            Ok(arrive(provider, tokens, None, transport)?)
        });
        Ok(Begun { page, arrives })
    }

    /// Adds the account that signed in, or signs it in again when it is there already.
    pub fn add_arrived(&mut self, arrived: Arrived, cx: &mut Context<Self>) {
        let own = |s: &Source| s.kind.mail().is_none().then(|| s.id.clone());
        let unused = match &arrived.from {
            From::Microsoft(account) if arrived.mail.is_some() => {
                self.book.microsoft(&account.emails).and_then(own)
            }
            _ => None,
        };
        // It had a sign-in of its own, and uses its mail account's from now on.
        if let Some(id) = unused {
            let keys = self.sign_ins.keys.clone();
            cx.background_spawn(async move { keys.forget(&id) })
                .detach();
        }
        let (id, dirty) = match &arrived.from {
            From::Microsoft(account) => self.book.add_microsoft(account, arrived.mail.as_deref()),
            From::Google(place) => self.book.add_google(&arrived.user, place),
        };
        self.sign_ins.remember(&id, arrived.tokens.access);
        self.changed(dirty, None, cx);
        match arrived.tokens.refresh.filter(|_| arrived.mail.is_none()) {
            Some(refresh) => self.keep_password(&id, refresh, cx),
            None => self.sync(&id, cx),
        }
    }

    /// Looks for the calendars of a mail account that signed in on Microsoft's page, with
    /// that sign-in. `SignIn` when it was not asked for them there.
    pub fn look_with_mail(&self, account: &str, cx: &App) -> Task<Result<Arrived, Failure>> {
        let (transport, sign_ins) = (self.transport.clone(), self.sign_ins.clone());
        let mail = account.to_string();
        cx.background_spawn(async move {
            let provider = Provider::Microsoft;
            let client = (sign_ins.client)(provider).ok_or(Failure::SignIn)?;
            let refresh = kept(sign_ins.keys.microsoft_of_mail(&mail))?;
            let tokens = signin::renew(&*transport, provider, &client, &refresh)?;
            arrive(provider, tokens, Some(mail), transport)
        })
    }

    /// The Microsoft and Google accounts here that use a mail account's sign-in.
    fn with_mail(&self, account: &str) -> Vec<String> {
        let comes = |s: &&Source| {
            Provider::of(&s.kind) == Some(Provider::Microsoft) || s.kind.by_app_password()
        };
        let sources = self.book.sources().iter().filter(comes);
        let theirs = sources.filter(|s| s.kind.mail() == Some(account));
        theirs.map(|s| s.id.clone()).collect()
    }

    /// Whether the calendars here need a mail account's sign-in.
    pub fn needs_mail(&self, account: &str) -> bool {
        !self.with_mail(account).is_empty()
    }

    /// A mail account signed in again: so did its calendars.
    pub fn mail_signed_in(&mut self, account: &str, cx: &mut Context<Self>) {
        for id in self.with_mail(account) {
            self.sign_ins.drop_access(&id);
            self.sync(&id, cx);
        }
    }

    /// A mail account was signed out and its sign-in is gone: the calendars that used it go
    /// too. Those with a sign-in of their own stay.
    pub fn mail_gone(&mut self, account: &str, cx: &mut Context<Self>) {
        for id in self.with_mail(account) {
            self.remove_source(&id, cx);
        }
    }
}

/// What the keychain has of a sign-in. Without it there is nothing to try.
fn kept(found: anyhow::Result<Option<String>>) -> Result<String, Failure> {
    let kept = found.map_err(|why| {
        eprintln!("mirador: the calendar's sign-in could not be read: {why:#}");
        Failure::SignIn
    })?;
    kept.ok_or(Failure::SignIn)
}

/// The password an account's calendars are looked for with.
#[derive(Clone)]
pub enum With {
    Typed(String),
    /// A mail account's.
    Mail(String),
    /// The one a calendar account has of its own.
    Kept(String),
}

/// An account whose calendars are looked for.
#[derive(Clone)]
pub struct Look {
    pub search: Search,
    pub user: String,
    pub name: String,
    pub with: With,
    /// The address is one calendar's, and all of its account's are wanted.
    pub whole: bool,
}

/// An account's calendars, found but not added yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub address: Url,
    pub place: Place,
    pub user: String,
    pub name: String,
    pub mail: Option<String>,
}

/// A name no other event has.
pub fn fresh_uid() -> String {
    let mut bytes = [0u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = Timestamp::now().as_nanosecond() as u128;
        bytes = nanos.to_le_bytes();
    }
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{hex}@mirador")
}
