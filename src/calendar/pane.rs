//! The calendar's screen: what it shows, its bar, its keys, and what is done to an event.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, KeyBinding,
    MouseButton, Pixels, Point, ScrollHandle, SharedString, Stateful, Task, Window, actions, div,
    point, px, relative,
};
use mirador_calendar::book::{Key, Seen};
use mirador_calendar::dav::of_google;
use mirador_calendar::event::{Answer, Draft};
use mirador_calendar::jiff::civil::{Date, DateTime};
use mirador_calendar::jiff::{SignedDuration, Timestamp, Zoned, tz::TimeZone};
use mirador_calendar::object::{Change, Scope};

use super::desk::{Desk, Look, State, With, here};
use super::form;
use super::layout::{self, plus};
use super::net::Search;
use super::popup::{Item, Popup, below, noted};
use super::prefs::{self, View};
use super::sheets::{Ask, Sheet};
use super::signin::Provider;
use super::words;
use crate::a11y::Accessible as _;
use crate::input::{InputEvent, TextInput};
use crate::theme::Theme;
use crate::ui::{ButtonKind, Press as _, button, dp, from_screen, icon, icon_button};
use crate::when;

actions!(
    calendar,
    [
        NextPeriod,
        PrevPeriod,
        GoToday,
        CreateEvent,
        FindEvent,
        DayLeft,
        DayRight,
        DayUp,
        DayDown,
        OpenDay,
        DeletePicked,
        ShowDay,
        ShowThreeDays,
        ShowWorkWeek,
        ShowWeek,
        ShowMonth,
        ShowAgenda,
        UndoChange,
        Leave,
        StopNext,
        StopPrev,
        SheetNext,
        SheetPrev,
        SheetDone,
        MenuDown,
        MenuUp,
        MenuLeft,
        MenuRight,
        MenuRun,
    ]
);

/// The calendar with the keyboard in no field, sheet or menu.
const PLAIN: &str = "Calendar && !TextInput";

/// The calendar's keys. They are its own, apart from the mail's (`shortcuts::TABLE`): the
/// letters mean something else here.
pub fn bindings() -> Vec<KeyBinding> {
    use crate::shortcuts::fixed;
    let plain = Some(PLAIN);
    let calendar = Some("Calendar");
    let (sheet, menu) = (Some("CalendarSheet"), Some("CalendarMenu"));
    crate::shortcuts::unique(vec![
        fixed("n", NextPeriod, plain),
        fixed("j", NextPeriod, plain),
        fixed("p", PrevPeriod, plain),
        fixed("k", PrevPeriod, plain),
        fixed("t", GoToday, plain),
        fixed("c", CreateEvent, plain),
        fixed("/", FindEvent, plain),
        fixed("secondary-f", FindEvent, calendar),
        fixed("left", DayLeft, plain),
        fixed("right", DayRight, plain),
        fixed("up", DayUp, plain),
        fixed("down", DayDown, plain),
        fixed("enter", OpenDay, plain),
        fixed("backspace", DeletePicked, plain),
        fixed("delete", DeletePicked, plain),
        fixed("d", ShowDay, plain),
        fixed("w", ShowWeek, plain),
        fixed("m", ShowMonth, plain),
        fixed("a", ShowAgenda, plain),
        fixed("1", ShowDay, plain),
        fixed("2", ShowThreeDays, plain),
        fixed("3", ShowWorkWeek, plain),
        fixed("4", ShowWeek, plain),
        fixed("5", ShowMonth, plain),
        fixed("6", ShowAgenda, plain),
        fixed("z", UndoChange, plain),
        fixed("secondary-z", UndoChange, plain),
        fixed("g i", Leave, plain),
        fixed("tab", StopNext, plain),
        fixed("shift-tab", StopPrev, plain),
        fixed("tab", SheetNext, sheet),
        fixed("shift-tab", SheetPrev, sheet),
        fixed("secondary-enter", SheetDone, sheet),
        fixed("down", MenuDown, menu),
        fixed("up", MenuUp, menu),
        fixed("left", MenuLeft, menu),
        fixed("right", MenuRight, menu),
        fixed("enter", MenuRun, menu),
    ])
}

/// A mail account whose password may open its calendars too.
#[derive(Clone, Debug, PartialEq)]
pub struct Login {
    pub account: String,
    pub email: String,
    pub user: String,
    /// Its mail servers, which often have its calendars.
    pub hosts: Vec<String>,
    /// Whose page its calendars are signed in to on, apart from the mail's own sign-in.
    pub on: Option<Provider>,
    /// Its calendars did not come with its mail, as that sign-in was not asked for them, or
    /// the account is from before they did: they are offered.
    pub offered: bool,
}

impl Login {
    /// The provider it is an account of, where that is known. A Google account whose mail
    /// signs in with an app password opens its calendars with it too.
    pub fn provider(&self) -> Option<Provider> {
        let google = || self.hosts.iter().any(|host| of_google(host));
        self.on.or_else(|| google().then_some(Provider::Google))
    }

    /// Its calendars, looked for with the password of its mail.
    pub fn look(&self) -> Look {
        // Google has them by the address that signs in, which the account's may not be.
        let google = self.provider() == Some(Provider::Google) && self.user.contains('@');
        Look {
            search: Search {
                typed: if google { &self.user } else { &self.email }.clone(),
                hosts: self.hosts.clone(),
            },
            user: self.user.clone(),
            name: self.email.clone(),
            with: With::Mail(self.account.clone()),
            whole: false,
        }
    }
}

/// What a new event starts with, from outside the calendar.
#[derive(Clone, Debug, Default)]
pub struct NewEvent {
    pub title: String,
    pub notes: String,
    pub guests: Vec<String>,
}

pub enum PaneEvent {
    /// A message to these people.
    Write { to: Vec<String>, subject: String },
    /// The user answered an invitation: `id` is the occurrence it was for alone.
    Answered {
        key: Key,
        id: Option<mirador_calendar::time::When>,
        answer: Answer,
    },
    /// Back to the mail.
    Leave,
}

impl EventEmitter<PaneEvent> for Pane {}

/// What is dragged on a grid.
#[derive(Clone)]
pub(super) enum Grab {
    /// An empty place: a new event as long as the drag.
    New,
    Move(Box<Seen>),
    /// The end of an event: it gets longer or shorter.
    End(Box<Seen>),
}

pub(super) struct Drag {
    pub grab: Grab,
    /// Over days rather than hours: the month, and the row of whole days.
    pub days: bool,
    pub from: (Date, i32),
    pub to: (Date, i32),
    pub start: Point<Pixels>,
    /// It went far enough not to be a click.
    pub moved: bool,
}

pub(super) type Place = Rc<Cell<Bounds<Pixels>>>;

pub struct Pane {
    pub(super) desk: Entity<Desk>,
    pub(super) focus: FocusHandle,
    pub(super) dark: bool,
    pub(super) logins: Vec<Login>,
    /// Where the pane starts in the window, and how big it is (design points).
    pub(super) size: (f32, f32),
    pub(super) view: View,
    /// The day the view is about, and the one the keys are on.
    pub(super) day: Date,
    /// The month the small calendar shows.
    pub(super) month: Date,
    /// The event opened or clicked last.
    pub(super) picked: Option<Seen>,
    pub(super) hours: ScrollHandle,
    pub(super) hours_set: bool,
    pub(super) list: ScrollHandle,
    pub(super) side: ScrollHandle,
    /// How many weeks the agenda lists.
    pub(super) weeks: i64,
    pub(super) drag: Option<Drag>,
    /// A drag just ended on what it started on: not a click.
    pub(super) dragged: bool,
    pub(super) sheets: Vec<Sheet>,
    pub(super) popup: Option<Popup>,
    pub(super) find: Entity<TextInput>,
    pub(super) undo: Option<(Key, Change, SharedString)>,
    _undo: Option<Task<()>>,
    pub(super) month_at: Place,
    pub(super) row_at: Place,
    pub(super) view_at: Place,
    pub(super) wants_find: bool,
    _find: gpui::Subscription,
    _desk: gpui::Subscription,
    _minute: Task<()>,
}

/// What the clock says here.
pub(super) fn now() -> Zoned {
    Timestamp::now().to_zoned(here())
}

/// A stop of the Tab order, with the ring that shows where the keyboard is.
pub(super) fn stop(d: Stateful<Div>, t: &Theme) -> Stateful<Div> {
    let ring = gpui::BoxShadow {
        inset: true,
        ..crate::ui::shadow(t.focus, 0., 0., 2.)
    };
    d.tab_index(0).focus_visible(move |s| s.shadow(vec![ring]))
}

impl Pane {
    pub fn new(desk: Entity<Desk>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = prefs::current();
        let day = now().date();
        let find = cx.new(|cx| {
            let t = Theme::of(true);
            let mut find = TextInput::new(cx, &t!("calendar-find"), t.text3, t.violet);
            find.make_tab_stop();
            find
        });
        let _find = cx.subscribe_in(&find, window, |this, _, event, window, cx| match event {
            InputEvent::Changed => {
                this.list.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
            InputEvent::Tab => window.focus_next(cx),
            InputEvent::BackTab => window.focus_prev(cx),
            InputEvent::Enter | InputEvent::Down => window.focus(&this.focus, cx),
            _ => {}
        });
        let _desk = cx.observe(&desk, |this, _, cx| {
            this.freshen(cx);
            cx.notify();
        });
        // The line across the hours moves with the clock.
        let _minute = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(30))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Pane {
            desk,
            focus: cx.focus_handle(),
            dark: true,
            logins: Vec::new(),
            size: (900., 700.),
            view: prefs.view,
            day,
            month: day.first_of_month(),
            picked: None,
            hours: ScrollHandle::new(),
            hours_set: false,
            list: ScrollHandle::new(),
            side: ScrollHandle::new(),
            weeks: 8,
            drag: None,
            dragged: false,
            sheets: Vec::new(),
            popup: None,
            find,
            undo: None,
            _undo: None,
            month_at: Default::default(),
            row_at: Default::default(),
            view_at: Default::default(),
            wants_find: false,
            _find,
            _desk,
            _minute,
        }
    }

    /// What the window knows and the pane draws by: called before each frame.
    pub fn frame(&mut self, dark: bool, size: (f32, f32), logins: Vec<Login>) {
        self.dark = dark;
        self.size = size;
        self.logins = logins;
    }

    pub(super) fn theme(&self) -> Theme {
        Theme::of(self.dark)
    }

    /// Something of the calendar's is over the window, and has the keyboard.
    pub fn over(&self) -> bool {
        self.popup.is_some() || !self.sheets.is_empty()
    }

    /// Gives the keyboard to what is on top.
    pub fn take_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = match (&self.popup, self.sheets.last()) {
            (Some(popup), _) => popup.focus(cx),
            (None, Some(sheet)) => sheet.focus(),
            (None, None) => self.focus.clone(),
        };
        window.focus(&focus, cx);
    }

    /// Esc: closes what is on top, then the search. Whether there was anything.
    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.drag.take().is_some() {
            self.dragged = true;
            cx.notify();
        } else if self.popup.is_some() {
            self.close_popup(window, cx);
        } else if !self.sheets.is_empty() {
            self.close_sheet(window, cx);
        } else if !self.query(cx).is_empty() {
            self.find.update(cx, |f, cx| f.set(String::new(), 0, cx));
            window.focus(&self.focus, cx);
            cx.notify();
        } else if !self.focus.is_focused(window) {
            window.focus(&self.focus, cx);
            cx.notify();
        } else {
            return false;
        }
        true
    }

    pub(super) fn query(&self, cx: &gpui::App) -> String {
        self.find.read(cx).text().trim().to_string()
    }

    /// The event picked and the card open follow what a sync brought.
    fn freshen(&mut self, cx: &mut Context<Self>) {
        let desk = self.desk.read(cx);
        let again = |seen: &Seen| -> Option<Seen> {
            let object = desk.book().object(&seen.key)?;
            let second = SignedDuration::from_secs(1);
            let from = seen.at.start.checked_sub(second).ok()?;
            let to = seen.at.start.checked_add(second).ok()?;
            let all = object.occurrences(from, to, &here());
            let at = all.into_iter().find(|o| o.id == seen.at.id)?;
            Some(Seen {
                key: seen.key.clone(),
                at,
            })
        };
        let picked = self.picked.as_ref().and_then(again);
        let mut gone = None;
        for (n, sheet) in self.sheets.iter_mut().enumerate() {
            if let Sheet::Card(card) = sheet {
                match again(&card.seen) {
                    Some(seen) => card.seen = seen,
                    None => gone = Some(n),
                }
            }
        }
        self.picked = picked;
        if let Some(gone) = gone {
            self.sheets.remove(gone);
        }
    }

    // ----------------------------------------------------------------- what it shows

    /// The days the columns of the view are.
    pub(super) fn columns(&self) -> Vec<Date> {
        let first = layout::week_start(self.day, words::first_weekday());
        let monday = layout::week_start(self.day, mirador_calendar::jiff::civil::Weekday::Monday);
        let (from, days) = match self.view {
            View::Day => (self.day, 1),
            View::ThreeDays => (self.day, 3),
            View::WorkWeek => (monday, 5),
            _ => (first, 7),
        };
        (0..days).map(|n| plus(from, n)).collect()
    }

    /// The events on the days from `first` to `last`, as they are dragged.
    pub(super) fn events(&self, first: Date, last: Date, cx: &gpui::App) -> Vec<Seen> {
        let here = here();
        let at = |day: Date| mirador_calendar::time::moment(day.at(0, 0, 0, 0), &here);
        let (from, to) = (at(first), at(plus(last, 1)));
        let mut all = self.desk.read(cx).book().between(from, to, &here);
        if let Some(moved) = self.dragged_event()
            && let Some(seen) = all.iter_mut().find(|s| same(s, &moved))
        {
            *seen = moved;
        } else if let Some(moved) = self.dragged_event() {
            all.push(moved);
        }
        all
    }

    /// The event being dragged, where it would be.
    fn dragged_event(&self) -> Option<Seen> {
        let drag = self.drag.as_ref().filter(|d| d.moved)?;
        let (Grab::Move(seen) | Grab::End(seen)) = &drag.grab else {
            return None;
        };
        let (days, minutes) = drag.by();
        let mut seen = (**seen).clone();
        let ends = matches!(drag.grab, Grab::End(_));
        if let Some((first, end)) = &mut seen.at.days {
            if ends {
                *end = plus(*end, days).max(plus(*first, 1));
            } else {
                (*first, *end) = (plus(*first, days), plus(*end, days));
            }
            return Some(seen);
        }
        let here = here();
        let shift = |at: Timestamp| {
            let civil = at.to_zoned(here.clone()).datetime();
            mirador_calendar::time::moment(shifted(civil, days, minutes), &here)
        };
        if !ends {
            seen.at.start = shift(seen.at.start);
        }
        seen.at.end = shift(seen.at.end).max(seen.at.start);
        Some(seen)
    }

    pub fn show_day(&mut self, day: Date, cx: &mut Context<Self>) {
        self.day = day;
        self.month = day.first_of_month();
        cx.notify();
    }

    pub(super) fn show(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.hours_set = false;
        self.weeks = 8;
        self.list.set_offset(point(px(0.), px(0.)));
        prefs::edit(|p| p.view = view);
        cx.notify();
    }

    pub(super) fn period(&mut self, by: i64, cx: &mut Context<Self>) {
        let day = match self.view {
            View::Day => plus(self.day, by),
            View::ThreeDays => plus(self.day, 3 * by),
            View::WorkWeek | View::Week => plus(self.day, 7 * by),
            View::Month | View::Agenda => layout::plus_months(self.day, by),
        };
        self.list.set_offset(point(px(0.), px(0.)));
        self.show_day(day, cx);
    }

    pub fn today(&mut self, cx: &mut Context<Self>) {
        self.hours_set = false;
        self.list.set_offset(point(px(0.), px(0.)));
        self.show_day(now().date(), cx);
    }

    /// The state `MIRADOR_SCREEN=calendar-…` asks for, on the sample data: a view by its
    /// name, an event's card, the editor, or adding a calendar.
    pub fn screen(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let view = match name {
            "day" => Some(View::Day),
            "month" => Some(View::Month),
            "agenda" => Some(View::Agenda),
            "week" | "event" | "new" | "edit" | "add" | "google" | "account" => Some(View::Week),
            _ => None,
        };
        if let Some(view) = view {
            self.view = view;
        }
        let days = self.columns();
        let mut events = self.events(days[0], days[days.len() - 1], cx);
        let sample = events
            .iter()
            .position(|s| !s.at.event.guests.is_empty())
            .map(|n| events.swap_remove(n));
        match (name, sample) {
            ("event", Some(seen)) => {
                let size = window.viewport_size();
                let at = point(size.width * 0.5, size.height * 0.35);
                self.open_card(seen, at, window, cx);
            }
            ("edit", Some(seen)) => self.edit(seen, window, cx),
            ("new", _) => self.create(NewEvent::default(), window, cx),
            ("add", _) => self.open_add(window, cx),
            ("google", _) => self.open_add_google(window, cx),
            _ => self.take_focus(window, cx),
        }
        cx.notify();
    }

    /// Opens a reminder's event, or an invitation's, on its day.
    pub fn open_at(
        &mut self,
        key: &Key,
        at: Option<Timestamp>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let here = here();
        let Some(object) = self.desk.read(cx).book().object(key).cloned() else {
            return;
        };
        let second = SignedDuration::from_secs(1);
        let near = |at: Timestamp| {
            let from = at.checked_sub(second).unwrap_or(at);
            let to = at.checked_add(second).unwrap_or(at);
            object.occurrences(from, to, &here)
        };
        let found = at.and_then(|at| near(at).into_iter().find(|o| o.start == at));
        // Without a time: the next it takes place, or its first.
        let now = Timestamp::now();
        let year = SignedDuration::from_hours(24 * 366);
        let found = found.or_else(|| {
            let (from, to) = (now.checked_sub(year).ok()?, now.checked_add(year).ok()?);
            let all = object.occurrences(from, to, &here);
            let next = all.iter().find(|o| o.end >= now);
            next.or(all.last()).cloned()
        });
        let Some(at) = found else { return };
        let seen = Seen {
            key: key.clone(),
            at,
        };
        let (day, _) = layout::days_of(&seen.at, &here);
        self.show_day(day, cx);
        self.sheets.clear();
        let middle = window.viewport_size();
        let at = point(middle.width * 0.5, middle.height * 0.25);
        self.open_card(seen, at, window, cx);
    }

    fn title(&self) -> String {
        match self.view {
            View::Day => words::day(self.day, when::FULL_DAY),
            View::Month | View::Agenda => words::day(self.day, when::MONTH_YEAR),
            _ => {
                let days = self.columns();
                let (first, last) = (days[0], days[days.len() - 1]);
                if first.month() == last.month() {
                    words::day(first, when::MONTH_YEAR)
                } else {
                    let from = if first.year() == last.year() {
                        words::day(first, when::SHORT_MONTH)
                    } else {
                        words::day(first, when::MONTH_YEAR)
                    };
                    let to = words::day(last, when::MONTH_YEAR);
                    t!("calendar-from-to", from = from, to = to).to_string()
                }
            }
        }
    }

    // ------------------------------------------------------------------- what is done

    /// Whether the event can be changed here: its calendar can, and it is not someone
    /// else's invitation.
    pub(super) fn can_edit(&self, seen: &Seen, cx: &gpui::App) -> bool {
        let desk = self.desk.read(cx);
        let writable = desk
            .book()
            .calendar(&seen.key.calendar)
            .is_some_and(|c| c.writable);
        let event = &seen.at.event;
        let theirs = event.organizer.is_some() && !event.is_mine(&desk.mine(&seen.key.calendar));
        writable && !theirs && *desk.state() == State::Ready
    }

    pub(super) fn can_remove(&self, seen: &Seen, cx: &gpui::App) -> bool {
        self.desk
            .read(cx)
            .book()
            .calendar(&seen.key.calendar)
            .is_some_and(|c| c.writable)
    }

    /// Whether the server tells the event's guests of a change to it.
    pub(super) fn tells_guests(&self, seen: &Seen, cx: &gpui::App) -> bool {
        let desk = self.desk.read(cx);
        let source = desk.book().source_of(&seen.key.calendar);
        let event = &seen.at.event;
        source.is_some_and(|s| s.invites)
            && event.is_mine(&desk.mine(&seen.key.calendar))
            && !event.guests.is_empty()
    }

    /// Changes an event, once it is known how much of its series is meant and that its guests
    /// are to be told. `then` runs when it is done.
    pub(super) fn propose(
        &mut self,
        seen: Seen,
        was: Draft,
        now: Draft,
        then: impl Fn(&mut Pane, &mut Window, &mut Context<Pane>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if was == now {
            return then(self, window, cx);
        }
        let invites = self
            .desk
            .read(cx)
            .book()
            .source_of(&seen.key.calendar)
            .is_some_and(|s| s.invites);
        let invited = invites && !now.guests.is_empty() && was.guests != now.guests;
        let tells = invited || self.tells_guests(&seen, cx);
        let (repeats, rule_changed) = (seen.at.id.is_some(), was.rule != now.rule);
        let then = Rc::new(then);
        let edit = move |scope: Scope| {
            let (seen, was, now, then) = (seen.clone(), was.clone(), now.clone(), then.clone());
            move |this: &mut Pane, window: &mut Window, cx: &mut Context<Pane>| {
                this.edit_event(&seen, &was, &now, scope, cx);
                then(this, window, cx);
            }
        };
        if !repeats && !tells {
            return edit(Scope::All)(self, window, cx);
        }
        let ask = if repeats {
            let mut ask = Ask::new(t!("calendar-series-edit"), cx);
            // How it repeats is the series', not one event's.
            if !rule_changed {
                ask = ask.choice(t!("calendar-scope-one"), edit(Scope::One));
            }
            ask.choice(t!("calendar-scope-following"), edit(Scope::Following))
                .choice(t!("calendar-scope-all"), edit(Scope::All))
        } else {
            Ask::new(t!("calendar-guests-title"), cx)
                .choice(t!("calendar-guests-save"), edit(Scope::All))
        };
        let ask = if tells {
            ask.body(t!("calendar-guests-told"))
        } else {
            ask
        };
        self.open_ask(ask, window, cx);
    }

    pub(super) fn edit_event(
        &mut self,
        seen: &Seen,
        was: &Draft,
        now: &Draft,
        scope: Scope,
        cx: &mut Context<Self>,
    ) {
        let me = self.desk.read(cx).book().me(&seen.key.calendar);
        let change = Change::Edit {
            id: seen.at.id.clone(),
            scope,
            was: Box::new(was.clone()),
            now: Box::new(now.clone()),
            me: me.clone(),
        };
        let done = self
            .desk
            .update(cx, |desk, cx| desk.change(&seen.key, change, cx));
        self.undo = None;
        match done {
            // Only what can be put back as it was is offered: from here on makes a second
            // series.
            Ok(()) if scope != Scope::Following && !was.same_time(now) => {
                let back = Change::Edit {
                    id: seen.at.id.clone(),
                    scope,
                    was: Box::new(now.clone()),
                    now: Box::new(was.clone()),
                    me,
                };
                self.offer_undo(seen.key.clone(), back, t!("calendar-moved"), cx);
            }
            Ok(()) => {}
            Err(why) => self.say(format!("{why:#}").into(), cx),
        }
        cx.notify();
    }

    fn offer_undo(&mut self, key: Key, change: Change, said: SharedString, cx: &mut Context<Self>) {
        self.undo = Some((key, change, said));
        self._undo = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(8))
                .await;
            this.update(cx, |this, cx| {
                this.undo = None;
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn undo_change(&mut self, cx: &mut Context<Self>) {
        if let Some((key, change, _)) = self.undo.take() {
            let done = self
                .desk
                .update(cx, |desk, cx| desk.change(&key, change, cx));
            if let Err(why) = done {
                self.say(format!("{why:#}").into(), cx);
            }
            cx.notify();
        }
    }

    /// Tells the user something went wrong, in a sheet of its own.
    pub(super) fn say(&mut self, what: SharedString, cx: &mut Context<Self>) {
        self.sheets
            .push(Sheet::Ask(Ask::notice(t!("calendar-not-done"), what, cx)));
        cx.notify();
    }

    pub(super) fn answer(
        &mut self,
        seen: &Seen,
        answer: Answer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mine = self.desk.read(cx).mine(&seen.key.calendar);
        let key = seen.key.clone();
        let run = move |id: Option<mirador_calendar::time::When>| {
            let (key, mine) = (key.clone(), mine.clone());
            move |this: &mut Pane, _: &mut Window, cx: &mut Context<Pane>| {
                let change = Change::Answer {
                    id: id.clone(),
                    mine: mine.clone(),
                    answer,
                };
                let done = this
                    .desk
                    .update(cx, |desk, cx| desk.change(&key, change, cx));
                match done {
                    Ok(()) => cx.emit(PaneEvent::Answered {
                        key: key.clone(),
                        id: id.clone(),
                        answer,
                    }),
                    Err(why) => this.say(format!("{why:#}").into(), cx),
                }
                cx.notify();
            }
        };
        match &seen.at.id {
            None => run(None)(self, window, cx),
            Some(id) => {
                let ask = Ask::new(t!("calendar-series-answer"), cx)
                    .choice(t!("calendar-scope-one"), run(Some(id.clone())))
                    .choice(t!("calendar-scope-all"), run(None));
                self.open_ask(ask, window, cx);
            }
        }
    }

    pub(super) fn duplicate(&mut self, seen: &Seen, window: &mut Window, cx: &mut Context<Self>) {
        let mut draft = seen.at.draft();
        // A copy is the user's own, and has no guests until they are invited.
        draft.guests.clear();
        draft.rule = None;
        self.open_editor(None, Some(seen.key.calendar.clone()), draft, window, cx);
    }

    pub(super) fn copy_to(&mut self, seen: &Seen, calendar: &str, cx: &mut Context<Self>) {
        let mut draft = seen.at.draft();
        draft.guests.clear();
        let done = self
            .desk
            .update(cx, |desk, cx| desk.add(calendar, &draft, cx));
        if let Err(why) = done {
            self.say(format!("{why:#}").into(), cx);
        }
    }

    /// The editor for a new event at `start`.
    pub(super) fn new_event(
        &mut self,
        start: DateTime,
        end: DateTime,
        all_day: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_event_with(start, end, all_day, NewEvent::default(), window, cx);
    }

    pub(super) fn new_event_with(
        &mut self,
        start: DateTime,
        end: DateTime,
        all_day: bool,
        new: NewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use mirador_calendar::time::When;
        let mut draft = if all_day {
            Draft::new(When::Day(start.date()), When::Day(plus(end.date(), 1)))
        } else {
            let zone = form::local_zone(&here());
            Draft::new(When::At(start, zone.clone()), When::At(end, zone))
        };
        draft.title = new.title;
        draft.notes = new.notes;
        draft.guests = new
            .guests
            .into_iter()
            .map(|email| mirador_calendar::event::Person { name: None, email })
            .collect();
        if !all_day {
            draft.alarms = prefs::current().alarm.into_iter().collect();
        }
        self.open_editor(None, None, draft, window, cx);
    }

    /// New event: on the day shown, at the next hour.
    pub fn create(&mut self, new: NewEvent, window: &mut Window, cx: &mut Context<Self>) {
        let now = now().datetime();
        let (start, end) = form::next_hour(self.day, now);
        self.new_event_with(start, end, false, new, window, cx);
    }

    /// Deletes the event picked, once asked.
    fn delete_picked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(seen) = self.picked.clone()
            && self.can_remove(&seen, cx)
        {
            self.ask_delete(seen, window, cx);
        }
    }

    // --------------------------------------------------------------------- dragging

    /// Follows a press on a grid that may become a drag.
    pub(super) fn grab(
        &mut self,
        grab: Grab,
        days: bool,
        from: (Date, i32),
        start: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.dragged = false;
        self.drag = Some(Drag {
            grab,
            days,
            from,
            to: from,
            start,
            moved: false,
        });
        cx.notify();
    }

    fn drag_to(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        let far = (at - drag.start).magnitude() > 4.;
        if !drag.moved && !far {
            return;
        }
        let to = if drag.days {
            self.day_at(at).map(|day| (day, 0))
        } else {
            self.edge_scroll(at);
            match drag.grab {
                Grab::New => self.minute_at(at),
                _ => self.exact_at(at),
            }
        };
        if let (Some(drag), Some(to)) = (&mut self.drag, to) {
            drag.to = to;
            drag.moved = true;
            cx.notify();
        }
    }

    fn drop_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else { return };
        cx.notify();
        if !drag.moved {
            return;
        }
        self.dragged = true;
        let (days, minutes) = drag.by();
        match drag.grab {
            Grab::New if drag.days => {
                let (a, b) = (drag.from.0.min(drag.to.0), drag.from.0.max(drag.to.0));
                let hour = |day: Date| day.at(9, 0, 0, 0);
                self.new_event(hour(a), hour(b), true, window, cx);
            }
            Grab::New => {
                let (from, to) = drag.span();
                let start = form::at_minute(drag.from.0, from);
                self.new_event(start, form::at_minute(drag.from.0, to), false, window, cx);
            }
            Grab::Move(seen) if (days, minutes) != (0, 0) => {
                let was = seen.at.draft();
                let mut now = was.clone();
                now.start = was.start.at(shifted(was.start.civil(), days, minutes));
                now.end = was.end.at(shifted(was.end.civil(), days, minutes));
                self.propose(*seen, was, now, |_, _, _| {}, window, cx);
            }
            Grab::End(seen) if (days, minutes) != (0, 0) => {
                let was = seen.at.draft();
                let mut now = was.clone();
                let end = shifted(was.end.civil(), days, minutes);
                let least = if was.start.is_day() {
                    plus(was.start.civil().date(), 1).at(0, 0, 0, 0)
                } else {
                    was.start.civil()
                };
                now.end = was.end.at(if was.start.is_day() {
                    end.max(least)
                } else {
                    end
                });
                self.propose(*seen, was, now, |_, _, _| {}, window, cx);
            }
            _ => {}
        }
    }

    /// While something is dragged: it follows the pointer anywhere in the window.
    fn drag_events(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        gpui::canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let moved = entity.clone();
                window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, _, cx| {
                    if phase == gpui::DispatchPhase::Bubble {
                        moved.update(cx, |this, cx| {
                            if event.pressed_button != Some(MouseButton::Left) {
                                // Let go outside the window: nothing is moved.
                                this.drag = None;
                                cx.notify();
                            } else {
                                this.drag_to(event.position, cx);
                            }
                        });
                    }
                });
                let dropped = entity.clone();
                window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, window, cx| {
                    if phase == gpui::DispatchPhase::Capture && event.button == MouseButton::Left {
                        dropped.update(cx, |this, cx| this.drop_drag(window, cx));
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }

    // ----------------------------------------------------------------------- the bar

    pub(super) fn narrow(&self) -> bool {
        self.size.0 - crate::csd::reserve() < 820.
    }

    pub(super) fn side_shown(&self) -> bool {
        prefs::current().side && self.size.0 >= 720.
    }

    fn bar(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = *self.desk.read(cx).state() == State::Ready;
        let narrow = self.narrow();
        let today = self.day == now().date();
        let any = !self.desk.read(cx).book().calendars().is_empty();
        div()
            .id("calendar-bar")
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .h(dp(crate::ui::top_bar()))
            .pl(dp(14.))
            // Clear of the window's buttons where the app draws them (`csd`).
            .pr(dp(14. + crate::csd::reserve()))
            .border_b_1()
            .border_color(t.border)
            .on_mouse_down(MouseButton::Left, crate::app::drag_or_zoom)
            .on_mouse_down(MouseButton::Right, |event, window, _| {
                crate::csd::title_menu(event, window)
            })
            .child(
                stop(icon_button(t, "sidebar").id("calendar-side"), t)
                    .role(gpui::Role::Button)
                    .aria_expanded(self.side_shown())
                    .labelled_tip(t.dark, t!("calendar-side"), "")
                    .press(t)
                    .on_click(cx.listener(|_, _, _, cx| {
                        prefs::edit(|p| p.side = !p.side);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        stop(icon_button(t, "back").id("calendar-back"), t)
                            .role(gpui::Role::Button)
                            .labelled_tip(t.dark, t!("calendar-earlier"), "P")
                            .press(t)
                            .on_click(cx.listener(|this, _, _, cx| this.period(-1, cx))),
                    )
                    .child(
                        stop(icon_button(t, "next").id("calendar-on"), t)
                            .role(gpui::Role::Button)
                            .labelled_tip(t.dark, t!("calendar-later"), "N")
                            .press(t)
                            .on_click(cx.listener(|this, _, _, cx| this.period(1, cx))),
                    ),
            )
            .child(
                div()
                    .id("calendar-title")
                    .role(gpui::Role::Heading)
                    .aria_label(self.title())
                    .flex_1()
                    .min_w(dp(0.))
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(dp(16.))
                    .line_height(dp(22.))
                    .child(self.title()),
            )
            .child(
                stop(
                    button(t, ButtonKind::Ghost, &t!("calendar-today"), None).id("calendar-today"),
                    t,
                )
                .a11y_button(t!("calendar-today"))
                .aria_disabled(today)
                .press_soft()
                .on_click(cx.listener(|this, _, _, cx| this.today(cx))),
            )
            .child(
                stop(
                    button(t, ButtonKind::Secondary, &self.view.name(), None)
                        .child(icon("down", 12., t.text3))
                        .id("calendar-view"),
                    t,
                )
                .map(|d| super::popup::labelled(d, &t!("calendar-view"), &self.view.name()))
                .aria_expanded(false)
                .relative()
                .child(noted(&self.view_at))
                .press_soft()
                .on_click(cx.listener(|this, _, window, cx| this.view_menu(window, cx))),
            )
            .when(!narrow && any, |d| {
                let focused = self.wants_find;
                let typed = !self.query(cx).is_empty();
                d.child(
                    crate::ui::search_frame(t, typed, focused)
                        .w(dp(190.))
                        .h(dp(32.))
                        .child(icon("search", 14., t.text3))
                        .child(div().flex_1().min_w(dp(0.)).child(self.find.clone())),
                )
            })
            .child(self.sync_button(t, cx))
            .child(
                stop(
                    button(
                        t,
                        ButtonKind::Primary,
                        &if narrow {
                            t!("calendar-new")
                        } else {
                            t!("calendar-new-event")
                        },
                        None,
                    )
                    .id("calendar-new"),
                    t,
                )
                .role(gpui::Role::Button)
                .aria_disabled(!ready)
                .labelled_tip(t.dark, t!("calendar-new-event"), "C")
                .press_soft()
                .on_click(
                    cx.listener(|this, _, window, cx| this.create(NewEvent::default(), window, cx)),
                ),
            )
    }

    fn view_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items = View::ALL
            .into_iter()
            .map(|view| {
                Item::new(view.name(), move |this, _, cx| this.show(view, cx)).on(view == self.view)
            })
            .collect();
        let at = below(&self.view_at);
        self.open_menu(t!("calendar-view"), at, 170., items, window, cx);
    }

    /// Syncs now; turning while it does, and says when something is wrong.
    fn sync_button(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let desk = self.desk.read(cx);
        let remote = desk
            .book()
            .sources()
            .iter()
            .any(|s| s.kind != mirador_calendar::book::Kind::Here);
        if !remote {
            return div().into_any_element();
        }
        let problem = desk
            .book()
            .sources()
            .iter()
            .find_map(|s| desk.problem(&s.id));
        let said = match (problem, desk.updated()) {
            _ if desk.syncing() => t!("calendar-syncing"),
            (Some(problem), _) => words::failure(problem),
            (None, Some(at)) => t!("calendar-updated", time = words::time_of(at, &here())),
            (None, None) => t!("calendar-sync"),
        };
        let face = if desk.syncing() {
            crate::ui::icon_button_spinning(t, "reload")
        } else if problem.is_some() {
            icon_button(t, "reload").child(
                div()
                    .absolute()
                    .top(dp(4.))
                    .right(dp(4.))
                    .size(dp(7.))
                    .rounded_full()
                    .bg(t.amber),
            )
        } else {
            icon_button(t, "reload")
        };
        stop(face.relative().id("calendar-sync"), t)
            .role(gpui::Role::Button)
            .labelled_tip(t.dark, said, "")
            .press(t)
            .on_click(cx.listener(|this, _, _, cx| {
                this.desk.update(cx, |desk, cx| desk.sync_all(cx));
            }))
            .into_any_element()
    }

    /// What the user should know before the calendar itself: records that could not be
    /// opened, changes a server would not take.
    fn notices(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let desk = self.desk.read(cx);
        let mut all = Vec::new();
        if let State::Locked(why) = desk.state() {
            let said = t!("calendar-locked", why = why.to_string());
            all.push(crate::ui::error_callout(t, &said, None));
        }
        if !desk.refused().is_empty() {
            let mut lines: Vec<String> = desk
                .refused()
                .iter()
                .take(3)
                .map(|r| {
                    t!(
                        "calendar-refused",
                        title = words::title(&r.title).to_string(),
                        why = words::failure(&r.why).to_string()
                    )
                    .to_string()
                })
                .collect();
            if desk.refused().len() > 3 {
                lines.push(t!("calendar-more", n = desk.refused().len() - 3).to_string());
            }
            let seen = stop(
                button(t, ButtonKind::Secondary, &t!("calendar-ok"), None).id("calendar-refused"),
                t,
            )
            .a11y_button(t!("calendar-ok"))
            .press_soft()
            .on_click(cx.listener(|this, _, _, cx| {
                this.desk.update(cx, |desk, cx| desk.seen_refused(cx));
            }))
            .into_any_element();
            let said: SharedString = lines.join("\n").into();
            all.push(crate::ui::callout(t, t.amber, said, Some(seen)).into_any_element());
        }
        all.into_iter()
            .map(|notice| {
                div()
                    .px(dp(14.))
                    .pt(dp(10.))
                    .child(notice)
                    .into_any_element()
            })
            .collect()
    }

    /// "Event moved · Undo", at the bottom for a few seconds.
    fn undo_view(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (_, _, said) = self.undo.as_ref()?;
        Some(
            div()
                .absolute()
                .bottom(dp(18.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .id("calendar-undone")
                        .role(gpui::Role::Status)
                        .aria_label(said.clone())
                        .aria_live(gpui::Live::Polite)
                        .occlude()
                        .flex()
                        .items_center()
                        .gap(dp(10.))
                        .pl(dp(14.))
                        .pr(dp(6.))
                        .py(dp(6.))
                        .rounded(dp(11.))
                        .bg(t.raised)
                        .border_1()
                        .border_color(t.border_strong)
                        .shadow(vec![crate::ui::shadow(t.shadow, 8., 24., -6.)])
                        .child(said.clone())
                        .child(
                            button(t, ButtonKind::Ghost, &t!("calendar-undo"), Some("Z"))
                                .id("calendar-undo")
                                .a11y_button(t!("calendar-undo"))
                                .press_soft()
                                .on_click(cx.listener(|this, _, _, cx| this.undo_change(cx))),
                        ),
                )
                .into_any_element(),
        )
    }

    /// No calendars yet: how to get some.
    fn empty(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(dp(10.))
            .p(dp(30.))
            .child(icon("calendar", 34., t.text3))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(dp(18.))
                    .line_height(dp(24.))
                    .child(t!("calendar-empty-title")),
            )
            .child(
                div()
                    .max_w(dp(400.))
                    .text_center()
                    .text_color(t.text2)
                    .child(t!("calendar-empty-body")),
            )
            .children(self.offers(t, cx))
            .child(
                div().pt(dp(8.)).child(
                    stop(
                        button(t, ButtonKind::Primary, &t!("calendar-add"), None)
                            .id("calendar-first"),
                        t,
                    )
                    .a11y_button(t!("calendar-add"))
                    .press_soft()
                    .on_click(cx.listener(|this, _, window, cx| this.open_add(window, cx))),
                ),
            )
            .into_any_element()
    }

    /// What the calendar draws over the whole window: its sheets, and a menu over them.
    pub fn overlay(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.over() {
            return None;
        }
        let t = self.theme();
        let sheets: Vec<AnyElement> = (0..self.sheets.len())
            .map(|n| self.sheet_view(n, &t, window, cx))
            .collect();
        let popup = self.popup_view(&t, cx);
        Some(
            div()
                .absolute()
                .inset_0()
                .key_context("CalendarSheet")
                .on_action(cx.listener(|_, _: &SheetNext, window, cx| window.focus_next(cx)))
                .on_action(cx.listener(|_, _: &SheetPrev, window, cx| window.focus_prev(cx)))
                .on_action(
                    cx.listener(|this, _: &SheetDone, window, cx| this.sheet_done(window, cx)),
                )
                .on_action(cx.listener(|this, _: &MenuDown, _, cx| this.menu_step(1, cx)))
                .on_action(cx.listener(|this, _: &MenuUp, _, cx| this.menu_step(-1, cx)))
                .on_action(cx.listener(|this, _: &MenuLeft, _, cx| this.menu_side(-1, cx)))
                .on_action(cx.listener(|this, _: &MenuRight, _, cx| this.menu_side(1, cx)))
                .on_action(cx.listener(|this, _: &MenuRun, window, cx| this.menu_run(window, cx)))
                .children(sheets)
                .children(popup)
                .into_any_element(),
        )
    }
}

impl Render for Pane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        self.find.update(cx, |find, _| {
            find.muted = t.text3;
            find.accent = t.violet;
        });
        self.wants_find = gpui::Focusable::focus_handle(self.find.read(cx), cx).is_focused(window);
        self.set_hours();
        let state = self.desk.read(cx).state().clone();
        let none = self.desk.read(cx).book().calendars().is_empty();
        let searching = !self.query(cx).is_empty();
        let main = match state {
            State::Reading => div().flex_1().into_any_element(),
            _ if none => self.empty(&t, cx),
            _ if searching => self.found(&t, cx),
            _ => match self.view {
                View::Month => self.month_view(&t, cx),
                View::Agenda => self.agenda(&t, cx),
                _ => self.days_view(&t, cx),
            },
        };
        let side = (self.side_shown() && !none).then(|| self.side_view(&t, cx));
        let bar = self.bar(&t, cx).into_any_element();
        div()
            .id("calendar")
            .role(gpui::Role::Region)
            .aria_label(t!("calendar-name"))
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.surface)
            .text_color(t.text)
            .on_action(cx.listener(|this, _: &NextPeriod, _, cx| this.period(1, cx)))
            .on_action(cx.listener(|this, _: &PrevPeriod, _, cx| this.period(-1, cx)))
            .on_action(cx.listener(|this, _: &GoToday, _, cx| this.today(cx)))
            .on_action(cx.listener(|this, _: &CreateEvent, window, cx| {
                this.create(NewEvent::default(), window, cx)
            }))
            .on_action(cx.listener(|this, _: &FindEvent, window, cx| {
                window.focus(&gpui::Focusable::focus_handle(this.find.read(cx), cx), cx)
            }))
            .on_action(
                cx.listener(|this, _: &DayLeft, _, cx| this.show_day(plus(this.day, -1), cx)),
            )
            .on_action(
                cx.listener(|this, _: &DayRight, _, cx| this.show_day(plus(this.day, 1), cx)),
            )
            .on_action(cx.listener(|this, _: &DayUp, _, cx| this.up_or_down(-1, cx)))
            .on_action(cx.listener(|this, _: &DayDown, _, cx| this.up_or_down(1, cx)))
            .on_action(cx.listener(|this, _: &OpenDay, _, cx| {
                if this.view == View::Month {
                    this.show(View::Day, cx)
                }
            }))
            .on_action(
                cx.listener(|this, _: &DeletePicked, window, cx| this.delete_picked(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowDay, _, cx| this.show(View::Day, cx)))
            .on_action(cx.listener(|this, _: &ShowThreeDays, _, cx| this.show(View::ThreeDays, cx)))
            .on_action(cx.listener(|this, _: &ShowWorkWeek, _, cx| this.show(View::WorkWeek, cx)))
            .on_action(cx.listener(|this, _: &ShowWeek, _, cx| this.show(View::Week, cx)))
            .on_action(cx.listener(|this, _: &ShowMonth, _, cx| this.show(View::Month, cx)))
            .on_action(cx.listener(|this, _: &ShowAgenda, _, cx| this.show(View::Agenda, cx)))
            .on_action(cx.listener(|this, _: &UndoChange, _, cx| this.undo_change(cx)))
            .on_action(cx.listener(|_, _: &Leave, _, cx| cx.emit(PaneEvent::Leave)))
            .on_action(cx.listener(|_, _: &StopNext, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &StopPrev, window, cx| window.focus_prev(cx)))
            .child(bar)
            .children(self.notices(&t, cx))
            .child(
                div()
                    .flex_1()
                    .min_h(dp(0.))
                    .flex()
                    .children(side)
                    .child(main),
            )
            .children(self.undo_view(&t, cx))
            .when(self.drag.is_some(), |d| d.child(self.drag_events(cx)))
    }
}

impl Pane {
    fn up_or_down(&mut self, by: i64, cx: &mut Context<Self>) {
        match self.view {
            View::Month => self.show_day(plus(self.day, 7 * by), cx),
            View::Agenda => {
                let at = self.list.offset();
                self.list.set_offset(point(
                    at.x,
                    (at.y - crate::ui::to_screen(60. * by as f32)).min(px(0.)),
                ));
                cx.notify();
            }
            _ => {
                let at = self.hours.offset();
                let to = at.y - crate::ui::to_screen(super::grids::HOUR * by as f32);
                self.hours.set_offset(point(at.x, to.min(px(0.))));
                cx.notify();
            }
        }
    }
}

impl Drag {
    /// How far it went, in days and minutes, to the nearest quarter of an hour.
    pub fn by(&self) -> (i64, i32) {
        const SNAP: i32 = super::grids::SNAP;
        let minutes = self.to.1 - self.from.1;
        (
            layout::between(self.from.0, self.to.0),
            (minutes + SNAP / 2).div_euclid(SNAP) * SNAP,
        )
    }

    /// A new event's minutes: from where the drag started to where it is, either way, at
    /// least a quarter of an hour.
    pub fn span(&self) -> (i32, i32) {
        let (from, to) = (self.from.1.min(self.to.1), self.from.1.max(self.to.1));
        (from, to.max(from + super::grids::SNAP))
    }
}

/// The same time of the same event.
pub(super) fn same(a: &Seen, b: &Seen) -> bool {
    a.key == b.key && a.at.id == b.at.id
}

pub(super) fn shifted(at: DateTime, days: i64, minutes: i32) -> DateTime {
    let minutes = i64::from(minutes) + days * i64::from(layout::DAY);
    at.checked_add(SignedDuration::from_mins(minutes))
        .unwrap_or(at)
}

/// Notes where the element it is put in is drawn (`within`).
pub(super) fn noted_place(at: &Place) -> impl IntoElement + use<> {
    noted(at)
}

/// Its share of a row, for `left` and `width`.
pub(super) fn share(of: f32) -> gpui::DefiniteLength {
    relative(of)
}

/// The place of the pointer in `at`, from 0 to 1 each way, when it is in it.
pub(super) fn within(at: &Place, pointer: Point<Pixels>) -> Option<(f32, f32)> {
    let b = at.get();
    if b.size.width <= px(0.) || b.size.height <= px(0.) {
        return None;
    }
    let x = from_screen(pointer.x - b.origin.x) / from_screen(b.size.width);
    let y = from_screen(pointer.y - b.origin.y) / from_screen(b.size.height);
    Some((x.clamp(0., 0.9999), y.clamp(0., 0.9999)))
}

/// The time zone's own name, for a time that is not on the clock here.
pub(super) fn zone_name(zone: &TimeZone) -> String {
    zone.iana_name().unwrap_or_default().replace('_', " ")
}
