//! The event editor: a sheet with all an event has. What its fields mean is in `form`.

use std::collections::HashMap;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, Entity, FocusHandle, Focusable as _, ScrollHandle, SharedString,
    Stateful, Window, div,
};
use mirador_calendar::book::Seen;
use mirador_calendar::event::{Draft, Person, Privacy};
use mirador_calendar::jiff::civil::{Date, DateTime, Weekday};
use mirador_calendar::jiff::tz;
use mirador_calendar::recur::{Freq, Rule, Until};
use mirador_calendar::time::{When, Zone};

use super::desk::here;
use super::form::{self, ALARMS, DAY_ALARMS, Form};
use super::layout::plus;
use super::pane::{Pane, Place, stop};
use super::popup::{Item, below, labelled, noted};
use super::sheets::{Sheet, day_words, dialog, field, heading, input};
use super::{prefs, words};
use crate::a11y::Accessible as _;
use crate::input::{InputEvent, TextInput};
use crate::theme::Theme;
use crate::ui::{ButtonKind, OwnPress as _, Press as _, button, dp, icon};

pub struct Editor {
    /// The event it changes; none for a new one.
    seen: Option<Seen>,
    pub form: Form,
    calendar: Option<String>,
    calendar_before: Option<String>,
    pub title: Entity<TextInput>,
    pub place: Entity<TextInput>,
    pub link: Entity<TextInput>,
    pub notes: Entity<TextInput>,
    pub categories: Entity<TextInput>,
    /// Who is typed next; `guests` are the ones there are.
    pub guest: Entity<TextInput>,
    guests: Vec<Person>,
    pub starts: Entity<TextInput>,
    pub ends: Entity<TextInput>,
    interval: Entity<TextInput>,
    times: Entity<TextInput>,
    /// How it repeats is put together from its parts, not picked.
    custom: bool,
    alarms: Vec<i64>,
    free: bool,
    privacy: Privacy,
    pub error: Option<SharedString>,
    scroll: ScrollHandle,
    places: HashMap<&'static str, Place>,
    pub focus: FocusHandle,
    _subs: Vec<gpui::Subscription>,
}

/// The fields whose words are read as they are typed.
#[derive(Clone, Copy, PartialEq)]
enum Typed {
    Title,
    Starts,
    Ends,
    Interval,
    Times,
    Guest,
    Other,
}

/// A field's text, unless only the blank around what was there differs.
fn text_of(input: &Entity<TextInput>, was: &str, cx: &gpui::App) -> String {
    let text = input.read(cx).text();
    if text.trim() == was.trim() {
        was.to_string()
    } else {
        text.trim().to_string()
    }
}

/// The people in what was typed: "Ada Example <ada@example.com>, bo@example.com".
fn people(typed: &str) -> Option<Vec<Person>> {
    let parts = typed
        .split([',', ';', '\n'])
        .map(str::trim)
        .filter(|p| !p.is_empty());
    parts
        .map(|part| {
            let (name, email) = match part.rsplit_once('<') {
                Some((name, email)) => {
                    let name = name.trim().trim_matches('"').trim();
                    let name = (!name.is_empty()).then(|| name.to_string());
                    (name, email.trim_end_matches('>').trim())
                }
                None => (None, part),
            };
            let good = email.split_once('@').is_some_and(|(user, host)| {
                !user.is_empty() && !host.is_empty() && !host.contains('@')
            }) && !email.contains(char::is_whitespace);
            good.then(|| Person {
                name,
                email: email.to_string(),
            })
        })
        .collect()
}

impl Editor {
    /// The event as the fields have it.
    pub fn draft(&self, cx: &gpui::App) -> Draft {
        let was = self.form.was();
        let mut draft = self.form.draft();
        draft.title = text_of(&self.title, &was.title, cx);
        draft.place = text_of(&self.place, &was.place, cx);
        draft.link = text_of(&self.link, &was.link, cx);
        draft.notes = text_of(&self.notes, &was.notes, cx);
        let categories = self.categories.read(cx).text();
        let categories = categories.split(',').map(str::trim);
        draft.categories = categories
            .filter(|c| !c.is_empty())
            .map(str::to_string)
            .collect();
        draft.guests = self.guests.clone();
        draft.alarms = self.alarms.clone();
        draft.free = self.free;
        draft.privacy = self.privacy;
        draft
    }

    /// Whether closing it would lose something.
    pub fn changed(&self, cx: &gpui::App) -> bool {
        self.draft(cx) != *self.form.was()
            || self.calendar != self.calendar_before
            || !self.guest.read(cx).text().trim().is_empty()
    }

    fn place(&self, name: &'static str) -> Place {
        self.places.get(name).cloned().unwrap_or_default()
    }

    /// Puts the times in their fields as the language writes them.
    fn show_times(&self, but: Option<Typed>, cx: &mut gpui::App) {
        let times = &self.form.times;
        for (field, typed, time) in [
            (&self.starts, Typed::Starts, times.start.time()),
            (&self.ends, Typed::Ends, times.end.time()),
        ] {
            if but != Some(typed) {
                let shown = words::clock(time);
                if field.read(cx).text() != shown {
                    field.update(cx, |field, cx| {
                        let end = shown.len();
                        field.set(shown, end, cx)
                    });
                }
            }
        }
    }

    /// The reminders to pick from; with `one`, where the calendar takes no second and none
    /// once the event began.
    fn alarm_choices(&self, one: bool) -> Vec<i64> {
        let of: &[i64] = if self.form.times.all_day {
            &DAY_ALARMS
        } else {
            &ALARMS
        };
        of.iter()
            .copied()
            .filter(|m| !self.alarms.contains(m) && !(one && *m < 0))
            .collect()
    }
}

/// Every place a menu opens under.
const PLACES: [&str; 9] = [
    "calendar", "starts", "ends", "zone", "repeats", "unit", "monthly", "until", "alarm",
];

impl Pane {
    pub(super) fn edit(&mut self, seen: Seen, window: &mut Window, cx: &mut Context<Self>) {
        self.close_card();
        let draft = seen.at.draft();
        let calendar = seen.key.calendar.clone();
        self.open_editor(Some(seen), Some(calendar), draft, window, cx);
    }

    /// The editor on `draft`: of the event `seen`, or of a new one.
    pub(super) fn open_editor(
        &mut self,
        seen: Option<Seen>,
        calendar: Option<String>,
        draft: Draft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let calendar = calendar.filter(|_| seen.is_some()).or_else(|| {
            let desk = self.desk.read(cx);
            desk.calendar_for_new(prefs::current().calendar.as_deref())
        });
        if calendar.is_none() {
            // Nowhere to put an event yet.
            return self.open_add(window, cx);
        }
        let t = self.theme();
        let form = Form::new(draft, &here());
        let was = form.was().clone();
        let title = input(
            t!("calendar-title-hint"),
            t!("calendar-title"),
            &was.title,
            &t,
            cx,
        );
        let place = input(
            t!("calendar-place-hint"),
            t!("calendar-place"),
            &was.place,
            &t,
            cx,
        );
        let link = input(
            t!("calendar-link-hint"),
            t!("calendar-event-link"),
            &was.link,
            &t,
            cx,
        );
        let notes = input(
            t!("calendar-notes-hint"),
            t!("calendar-notes"),
            &was.notes,
            &t,
            cx,
        );
        notes.update(cx, |notes, _| notes.multiline());
        let categories = input(
            t!("calendar-categories-hint"),
            t!("calendar-categories"),
            &was.categories.join(", "),
            &t,
            cx,
        );
        let guest = input(t!("calendar-guest-hint"), t!("calendar-guests"), "", &t, cx);
        let none = SharedString::default;
        let starts = input(none(), t!("calendar-start-time"), "", &t, cx);
        let ends = input(none(), t!("calendar-end-time"), "", &t, cx);
        let number = |rule: Option<u32>| rule.unwrap_or(1).max(1).to_string();
        let every = form.rule().map(|r| r.interval);
        let interval = input(none(), t!("calendar-interval"), &number(every), &t, cx);
        let count = form.rule().and_then(|r| match r.until {
            Until::Count(n) => Some(n),
            _ => None,
        });
        let count = count.unwrap_or(10).to_string();
        let times = input(none(), t!("calendar-times"), &count, &t, cx);
        let start = form.times.start.date();
        let custom = form.rule().is_some_and(|rule| {
            !form::repeats(start)
                .iter()
                .any(|choice| form::same_days(choice, rule))
        });
        let kinds = [
            (&title, Typed::Title),
            (&starts, Typed::Starts),
            (&ends, Typed::Ends),
            (&interval, Typed::Interval),
            (&times, Typed::Times),
            (&guest, Typed::Guest),
            (&place, Typed::Other),
            (&link, Typed::Other),
            (&notes, Typed::Other),
            (&categories, Typed::Other),
        ];
        let subs = kinds.map(|(field, typed)| {
            cx.subscribe_in(field, window, move |this, _, event, window, cx| {
                this.editor_typed(typed, event, window, cx)
            })
        });
        let focus = title.focus_handle(cx);
        let editor = Editor {
            seen,
            calendar_before: calendar.clone(),
            calendar,
            custom,
            alarms: was.alarms.clone(),
            guests: was.guests.clone(),
            free: was.free,
            privacy: was.privacy,
            error: None,
            scroll: ScrollHandle::new(),
            places: PLACES.map(|name| (name, Place::default())).into(),
            focus: cx.focus_handle(),
            _subs: subs.into(),
            form,
            title,
            place,
            link,
            notes,
            categories,
            guest,
            starts,
            ends,
            interval,
            times,
        };
        editor.show_times(None, cx);
        self.push_sheet(Sheet::Editor(Box::new(editor)), focus, window, cx);
    }

    pub(super) fn editor(&mut self) -> Option<&mut Editor> {
        self.sheets.iter_mut().rev().find_map(|s| match s {
            Sheet::Editor(editor) => Some(&mut **editor),
            _ => None,
        })
    }

    /// Changes the editor's values, and what its fields show of them.
    fn set_editor(&mut self, cx: &mut Context<Self>, set: impl FnOnce(&mut Editor)) {
        if let Some(editor) = self.editor() {
            set(editor);
            editor.error = None;
            editor.show_times(None, cx);
            cx.notify();
        }
    }

    fn editor_typed(
        &mut self,
        typed: Typed,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor() else { return };
        match (typed, event) {
            (Typed::Starts | Typed::Ends, InputEvent::Changed) => {
                let field = if typed == Typed::Starts {
                    &editor.starts
                } else {
                    &editor.ends
                };
                let text = field.read(cx).text();
                let times = &editor.form.times;
                let at = if typed == Typed::Starts {
                    times.start
                } else {
                    times.end
                };
                // What it already shows, put there by `show_times`, is no change.
                if text != words::clock(at.time())
                    && let Some(time) = words::read_time(&text)
                {
                    self.set_time(typed, at.date().to_datetime(time), Some(typed), cx);
                }
            }
            (Typed::Starts | Typed::Ends, InputEvent::Up | InputEvent::Down) => {
                let by = if matches!(event, InputEvent::Up) {
                    15
                } else {
                    -15
                };
                let times = &editor.form.times;
                let at = if typed == Typed::Starts {
                    times.start
                } else {
                    times.end
                };
                self.set_time(typed, super::pane::shifted(at, 0, by), None, cx);
            }
            (Typed::Starts | Typed::Ends, InputEvent::Blur | InputEvent::Enter) => {
                // What is no time stays, to be put right: saving says so.
                let text = |field: &Entity<TextInput>| field.read(cx).text();
                let field = if typed == Typed::Starts {
                    text(&editor.starts)
                } else {
                    text(&editor.ends)
                };
                if words::read_time(&field).is_some() {
                    editor.show_times(None, cx);
                }
                if matches!(event, InputEvent::Enter) {
                    window.focus_next(cx);
                }
            }
            (Typed::Interval, InputEvent::Changed) => {
                if let Some(n) = whole(&editor.interval.read(cx).text()) {
                    editor.form.edit_rule(|rule| rule.interval = n);
                }
            }
            (Typed::Times, InputEvent::Changed) => {
                if let Some(n) = whole(&editor.times.read(cx).text()) {
                    editor.form.edit_rule(|rule| {
                        if matches!(rule.until, Until::Count(_)) {
                            rule.until = Until::Count(n);
                        }
                    });
                }
            }
            (Typed::Guest, InputEvent::Changed) => {
                // A comma ends an address, as in the message composer.
                if editor.guest.read(cx).text().ends_with([',', ';']) {
                    self.take_guests(cx);
                }
            }
            (Typed::Guest, InputEvent::Enter | InputEvent::Blur) => {
                self.take_guests(cx);
            }
            (Typed::Guest, InputEvent::BackspaceAtStart) => {
                editor.guests.pop();
            }
            (Typed::Title, InputEvent::Enter) => return self.save_editor(window, cx),
            _ => {}
        }
        if let Some(editor) = self.editor()
            && matches!(event, InputEvent::Changed)
        {
            editor.error = None;
        }
        cx.notify();
    }

    fn set_time(&mut self, typed: Typed, at: DateTime, but: Option<Typed>, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor() {
            if typed == Typed::Starts {
                editor.form.set_start(at);
            } else {
                editor.form.times.set_end(at);
            }
            editor.show_times(but, cx);
            cx.notify();
        }
    }

    /// The guests typed so far join the others. Whether what was typed was all addresses.
    fn take_guests(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self.editor() else {
            return true;
        };
        let Some(typed) = people(&editor.guest.read(cx).text()) else {
            return false;
        };
        for person in typed {
            if !editor.guests.iter().any(|g| g.is(&person.email)) {
                editor.guests.push(person);
            }
        }
        if !editor.guest.read(cx).text().is_empty() {
            editor
                .guest
                .update(cx, |guest, cx| guest.set(String::new(), 0, cx));
        }
        cx.notify();
        true
    }

    fn editor_error(&mut self, said: SharedString, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor() {
            editor.error = Some(said);
            cx.notify();
        }
    }

    pub(super) fn save_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.take_guests(cx) {
            return self.editor_error(t!("calendar-guest-wrong"), cx);
        }
        let Some(editor) = self.editor() else { return };
        let times = &editor.form.times;
        let read = |field: &Entity<TextInput>| words::read_time(&field.read(cx).text()).is_some();
        if !times.all_day && !(read(&editor.starts) && read(&editor.ends)) {
            return self.editor_error(t!("calendar-time-wrong"), cx);
        }
        if times.backwards() {
            return self.editor_error(t!("calendar-ends-before"), cx);
        }
        let (was, now) = (editor.form.was().clone(), editor.draft(cx));
        let (seen, calendar) = (editor.seen.clone(), editor.calendar.clone());
        let Some(calendar) = calendar else { return };
        match seen {
            None => {
                let done = self
                    .desk
                    .update(cx, |desk, cx| desk.add(&calendar, &now, cx));
                match done {
                    Ok(_) => {
                        prefs::edit(|p| p.calendar = Some(calendar));
                        let day = now.start.civil().date();
                        self.editor_done(window, cx);
                        self.show_day_if_away(day, cx);
                    }
                    Err(why) => self.editor_error(format!("{why:#}").into(), cx),
                }
            }
            Some(seen) => {
                let key = seen.key.clone();
                let then = move |this: &mut Pane, window: &mut Window, cx: &mut Context<Pane>| {
                    this.editor_done(window, cx);
                    if key.calendar != calendar {
                        let moved = this
                            .desk
                            .update(cx, |desk, cx| desk.move_to(&key, &calendar, cx));
                        if let Err(why) = moved {
                            this.say(format!("{why:#}").into(), cx);
                        }
                    }
                };
                self.propose(seen, was, now, then, window, cx);
            }
        }
    }

    fn editor_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sheets.retain(|s| !matches!(s, Sheet::Editor(_)));
        self.take_focus(window, cx);
        cx.notify();
    }

    /// A new event on a day the view does not show is gone to, or it would seem lost.
    fn show_day_if_away(&mut self, day: Date, cx: &mut Context<Self>) {
        use super::prefs::View;
        let shown = match self.view {
            View::Month => day.first_of_month() == self.day.first_of_month(),
            View::Agenda => day >= self.day && day < plus(self.day, 7 * self.weeks),
            _ => self.columns().contains(&day),
        };
        if !shown {
            self.show_day(day, cx);
        }
    }

    // -------------------------------------------------------------------------- menus

    fn set_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let (at, now) = (below(&editor.place("calendar")), editor.calendar.clone());
        let calendars = self.desk.read(cx).book().calendars().to_vec();
        let items = calendars.into_iter().filter(|c| c.writable).map(|c| {
            let id = c.id.clone();
            Item::new(super::side::calendar_title(&c), move |this, _, cx| {
                let id = id.clone();
                let one = this.one_alarm(Some(&id), cx);
                this.set_editor(cx, |e| {
                    e.calendar = Some(id);
                    if one {
                        // The last to come is the one it would keep.
                        e.alarms.retain(|m| *m >= 0);
                        e.alarms.sort();
                        e.alarms.truncate(1);
                    }
                });
            })
            .color(c.color)
            .on(now.as_deref() == Some(&c.id))
        });
        let items = items.collect();
        self.open_menu(t!("calendar-calendar"), at, 260., items, window, cx);
    }

    fn pick_day(&mut self, typed: Typed, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let times = &editor.form.times;
        let (name, label, now) = if typed == Typed::Starts {
            ("starts", t!("calendar-start-day"), times.start)
        } else {
            ("ends", t!("calendar-end-day"), times.end)
        };
        let at = below(&editor.place(name));
        let pick = Rc::new(
            move |this: &mut Pane, day: Date, _: &mut Window, cx: &mut Context<Pane>| {
                this.set_editor(cx, |e| {
                    if typed == Typed::Starts {
                        e.form.set_start(day.to_datetime(now.time()));
                    } else {
                        e.form.times.set_end(day.to_datetime(now.time()));
                    }
                });
            },
        );
        self.open_days(label, at, now.date(), pick, window, cx);
    }

    fn pick_zone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let (at, now) = (below(&editor.place("zone")), editor.form.times.zone.clone());
        let mut zones = vec![form::local_zone(&here()), Zone::Utc];
        zones.extend(
            tz::db()
                .available()
                .map(|name| name.to_string())
                .filter(|name| name.contains('/') && !name.starts_with("Etc/"))
                .map(Zone::Named),
        );
        let mut seen = std::collections::HashSet::new();
        zones.retain(|zone| seen.insert(zone_label(zone)));
        let items = zones.into_iter().map(|zone| {
            let to = zone.clone();
            Item::new(zone_label(&zone), move |this, _, cx| {
                let to = to.clone();
                this.set_editor(cx, |e| e.form.times.set_zone(to));
            })
            .on(zone == now)
        });
        let items = items.collect();
        self.open_menu(t!("calendar-zone"), at, 280., items, window, cx);
    }

    fn pick_repeat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let at = below(&editor.place("repeats"));
        let start = editor.form.times.start.date();
        let (now, custom) = (editor.form.rule().cloned(), editor.custom);
        let set = |rule: Option<Rule>, custom: bool| {
            move |this: &mut Pane, _: &mut Window, cx: &mut Context<Pane>| {
                let rule = rule.clone();
                this.set_editor(cx, |e| {
                    e.form.set_rule(rule);
                    e.custom = custom;
                });
                this.show_interval(cx);
            }
        };
        let mut items =
            vec![Item::new(t!("calendar-repeat-never"), set(None, false)).on(now.is_none())];
        for (n, rule) in form::repeats(start).into_iter().enumerate() {
            let on = !custom && now.as_ref().is_some_and(|r| form::same_days(r, &rule));
            let item = Item::new(words::rule(&rule, start), set(Some(rule), false)).on(on);
            items.push(if n == 0 { item.apart() } else { item });
        }
        // What it is now, to be changed in its parts.
        let own = now.unwrap_or_else(|| Rule::every(Freq::Weekly, 1));
        items.push(
            Item::new(t!("calendar-repeat-custom"), set(Some(own), true))
                .on(custom)
                .apart(),
        );
        self.open_menu(t!("calendar-repeat"), at, 300., items, window, cx);
    }

    fn show_interval(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let Some(n) = editor.form.rule().map(|r| r.interval.to_string()) else {
            return;
        };
        if editor.interval.read(cx).text() != n {
            editor.interval.update(cx, |field, cx| {
                let end = n.len();
                field.set(n, end, cx)
            });
        }
    }

    fn pick_unit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let at = below(&editor.place("unit"));
        let Some((now, n)) = editor.form.rule().map(|r| (r.freq, r.interval)) else {
            return;
        };
        let items = UNITS.map(|freq| {
            Item::new(unit(freq, n), move |this, _, cx| {
                this.set_editor(cx, |e| {
                    let Some(rule) = e.form.rule().filter(|r| r.freq != freq) else {
                        return;
                    };
                    let mut new = Rule::every(freq, rule.interval);
                    new.until = rule.until.clone();
                    new.week_start = rule.week_start;
                    e.form.set_rule(Some(new));
                });
            })
            .on(freq == now)
        });
        let items = items.into();
        self.open_menu(t!("calendar-unit"), at, 160., items, window, cx);
    }

    /// A month's rule: on that day of the month, or on that weekday of it.
    fn pick_monthly(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let at = below(&editor.place("monthly"));
        let start = editor.form.times.start.date();
        let Some(now) = editor.form.rule().cloned() else {
            return;
        };
        let choices = form::repeats(start)
            .into_iter()
            .filter(|r| r.freq == Freq::Monthly);
        let items = choices.map(|choice| {
            let on = (&choice.by_day, &choice.by_month_day) == (&now.by_day, &now.by_month_day);
            let label = monthly(&choice, start);
            Item::new(label, move |this, _, cx| {
                let choice = choice.clone();
                this.set_editor(cx, |e| {
                    e.form.edit_rule(|rule| {
                        rule.by_day = choice.by_day;
                        rule.by_month_day = choice.by_month_day;
                    })
                });
            })
            .on(on)
        });
        let items = items.collect();
        self.open_menu(t!("calendar-monthly"), at, 240., items, window, cx);
    }

    fn pick_until(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let at = below(&editor.place("until"));
        let start = editor.form.times.start.date();
        let count = whole(&editor.times.read(cx).text()).unwrap_or(10);
        let now = editor.form.rule().map(|r| r.until.clone());
        let last = match &now {
            Some(Until::When(last)) => last.civil().date(),
            _ => super::layout::plus_months(start, 3),
        };
        let set = |until: Until| {
            move |this: &mut Pane, _: &mut Window, cx: &mut Context<Pane>| {
                let until = until.clone();
                this.set_editor(cx, |e| e.form.edit_rule(|rule| rule.until = until));
            }
        };
        let pick = Rc::new(
            |this: &mut Pane, day: Date, _: &mut Window, cx: &mut Context<Pane>| {
                this.set_editor(cx, |e| {
                    e.form
                        .edit_rule(|rule| rule.until = Until::When(When::Day(day)))
                });
            },
        );
        let items = vec![
            Item::new(t!("calendar-ends-never"), set(Until::Forever))
                .on(matches!(now, Some(Until::Forever))),
            Item::new(t!("calendar-ends-on"), move |this, window, cx| {
                this.open_days(
                    t!("calendar-ends-on"),
                    at,
                    last.max(start),
                    pick.clone(),
                    window,
                    cx,
                );
            })
            .on(matches!(now, Some(Until::When(_)))),
            Item::new(t!("calendar-ends-after"), set(Until::Count(count)))
                .on(matches!(now, Some(Until::Count(_)))),
        ];
        self.open_menu(t!("calendar-series-ends"), at, 240., items, window, cx);
    }

    /// Whether the calendar takes one reminder for an event, not several.
    fn one_alarm(&self, calendar: Option<&str>, cx: &gpui::App) -> bool {
        let book = self.desk.read(cx).book();
        let source = calendar.and_then(|id| book.source_of(id));
        source.is_some_and(|s| s.kind.one_alarm())
    }

    fn pick_alarm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let calendar = editor.calendar.clone();
        let one = self.one_alarm(calendar.as_deref(), cx);
        let Some(editor) = self.editor() else { return };
        let at = below(&editor.place("alarm"));
        let whole = editor.form.times.all_day;
        let items = editor.alarm_choices(one).into_iter().map(|minutes| {
            Item::new(words::alarm(minutes, whole), move |this, _, cx| {
                this.set_editor(cx, |e| {
                    if one {
                        e.alarms.clear();
                    }
                    e.alarms.push(minutes);
                    e.alarms.sort();
                });
            })
        });
        let items = items.collect();
        self.open_menu(t!("calendar-reminder"), at, 240., items, window, cx);
    }

    fn set_all_day(&mut self, on: bool, cx: &mut Context<Self>) {
        self.set_editor(cx, |e| {
            if e.form.times.all_day == on {
                return;
            }
            e.form.times.all_day = on;
            // A quarter of an hour before a whole day is in the middle of the night, so its
            // reminder becomes one of that kind, and back.
            if !e.alarms.is_empty() {
                let usual = prefs::current().alarm.unwrap_or(15);
                e.alarms = vec![if on { DAY_ALARMS[1] } else { usual }];
            }
        });
    }

    // ------------------------------------------------------------------------ drawing

    pub(super) fn editor_view(
        &self,
        editor: &Editor,
        t: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let new = editor.seen.is_none();
        let title = if new {
            t!("calendar-new-event")
        } else {
            t!("calendar-edit-event")
        };
        let times = &editor.form.times;
        let start = times.start.date();
        // A button that opens a menu under itself, showing what is picked.
        let pick = |id: &'static str, label: SharedString, value: SharedString| {
            stop(
                labelled(
                    div()
                        .id(id)
                        .relative()
                        .flex()
                        .items_center()
                        .gap(dp(7.))
                        .min_w(dp(0.))
                        .px(dp(11.))
                        .py(dp(6.))
                        .rounded(dp(9.))
                        .bg(t.hover)
                        .border_1()
                        .border_color(t.control_edge)
                        .cursor_pointer(),
                    &label,
                    &value,
                )
                .press(t),
                t,
            )
            .child(
                div()
                    .flex_1()
                    .min_w(dp(0.))
                    .truncate()
                    .line_height(dp(24.))
                    .child(value),
            )
            .child(icon("unfold", 12., t.text3))
        };
        let spot = |name: &'static str| noted(&editor.place(name));
        let row = |name: &'static str, body: AnyElement| {
            div()
                .flex()
                .gap(dp(12.))
                .child(
                    div()
                        .flex_none()
                        .w(dp(16.))
                        .pt(dp(11.))
                        .child(icon(name, 15., t.text3)),
                )
                .child(div().flex_1().min_w(dp(0.)).child(body))
        };
        let line = || div().flex().flex_wrap().items_center().gap(dp(8.));
        let day = |day: Date| -> SharedString { day_words(day).into() };

        let calendar = editor.calendar.as_deref().and_then(|id| {
            let book = self.desk.read(cx).book();
            book.calendar(id).cloned()
        });
        let calendar_row = row(
            "calendar",
            pick(
                "calendar-pick-calendar",
                t!("calendar-calendar"),
                calendar
                    .as_ref()
                    .map(super::side::calendar_title)
                    .unwrap_or_default(),
            )
            .children(calendar.map(|c| {
                div()
                    .absolute()
                    .right(dp(32.))
                    .top(dp(13.))
                    .size(dp(11.))
                    .rounded(dp(3.))
                    .bg(crate::theme::c(c.color, 1.))
            }))
            .child(spot("calendar"))
            .on_click(cx.listener(|this, _, window, cx| this.set_calendar(window, cx)))
            .into_any_element(),
        );

        let from = pick("calendar-start-day", t!("calendar-start-day"), day(start))
            .w(dp(208.))
            .child(spot("starts"))
            .on_click(cx.listener(|this, _, window, cx| this.pick_day(Typed::Starts, window, cx)));
        let to = pick(
            "calendar-end-day",
            t!("calendar-end-day"),
            day(times.end.date()),
        )
        .w(dp(208.))
        .child(spot("ends"))
        .on_click(cx.listener(|this, _, window, cx| this.pick_day(Typed::Ends, window, cx)));
        let clock = |input: &Entity<TextInput>| field(input, t, window, cx).w(dp(104.));
        let word =
            |text: SharedString| div().w(dp(44.)).flex_none().text_color(t.text2).child(text);
        let whole = div()
            .flex()
            .items_center()
            .gap(dp(9.))
            .child(
                stop(
                    crate::app::settings_switch(t, "calendar-all-day", times.all_day),
                    t,
                )
                .aria_label(t!("calendar-all-day"))
                .on_click(cx.listener(|this, _, _, cx| {
                    let on = this.editor().is_some_and(|e| e.form.times.all_day);
                    this.set_all_day(!on, cx);
                })),
            )
            .child(div().text_color(t.text2).child(t!("calendar-all-day")));
        let zone = pick(
            "calendar-pick-zone",
            t!("calendar-zone"),
            zone_label(&times.zone).into(),
        )
        .w(dp(320.))
        .child(spot("zone"))
        .on_click(cx.listener(|this, _, window, cx| this.pick_zone(window, cx)));
        let when = row(
            "clock",
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(
                    line()
                        .child(word(t!("calendar-starts")))
                        .child(from)
                        .when(!times.all_day, |d| d.child(clock(&editor.starts))),
                )
                .child(
                    line()
                        .child(word(t!("calendar-ends")))
                        .child(to)
                        .when(!times.all_day, |d| d.child(clock(&editor.ends))),
                )
                .child(line().child(div().w(dp(44.))).child(whole))
                .when(!times.all_day, |d| {
                    d.child(line().child(div().w(dp(44.))).child(zone))
                })
                .into_any_element(),
        );

        let rule = editor.form.rule();
        let said = match rule {
            None => t!("calendar-repeat-never"),
            Some(rule) => words::rule(rule, start),
        };
        let repeats = row(
            "reload",
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(
                    pick("calendar-pick-repeat", t!("calendar-repeat"), said)
                        .child(spot("repeats"))
                        .on_click(cx.listener(|this, _, window, cx| this.pick_repeat(window, cx))),
                )
                .children(rule.map(|rule| self.repeat_view(editor, rule, t, window, cx)))
                .into_any_element(),
        );

        let alarms = editor.alarms.iter().enumerate().map(|(n, minutes)| {
            let minutes = *minutes;
            chip(
                ("calendar-alarm", n),
                words::alarm(minutes, times.all_day),
                t,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_editor(cx, |e| e.alarms.retain(|m| *m != minutes))
            }))
        });
        let alarms: Vec<_> = alarms.collect();
        let add_alarm = if !alarms.is_empty() && self.one_alarm(editor.calendar.as_deref(), cx) {
            t!("calendar-change-reminder")
        } else {
            t!("calendar-add-reminder")
        };
        let add_alarm = stop(
            button(t, ButtonKind::Ghost, &add_alarm, None)
                .id("calendar-add-alarm")
                .relative(),
            t,
        )
        .a11y_button(add_alarm)
        .press_soft()
        .child(spot("alarm"))
        .on_click(cx.listener(|this, _, window, cx| this.pick_alarm(window, cx)));
        let reminders = row(
            "bell",
            line().children(alarms).child(add_alarm).into_any_element(),
        );

        let guests = editor.guests.iter().enumerate().map(|(n, person)| {
            let email = person.email.clone();
            chip(("calendar-guest", n), person.shown().to_string().into(), t).on_click(cx.listener(
                move |this, _, _, cx| {
                    let email = email.clone();
                    this.set_editor(cx, |e| e.guests.retain(|g| !g.is(&email)))
                },
            ))
        });
        let guests: Vec<_> = guests.collect();
        let any = !guests.is_empty();
        // Whether they hear of it depends on whose calendar it is in.
        let told = editor.calendar.as_deref().is_some_and(|id| {
            let book = self.desk.read(cx).book();
            book.source_of(id).is_some_and(|s| s.invites)
        });
        let people = row(
            "users",
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(field(&editor.guest, t, window, cx))
                .when(any, |d| {
                    d.child(line().children(guests)).child(crate::ui::meta(
                        if told {
                            t!("calendar-guests-sent")
                        } else {
                            t!("calendar-guests-not-sent")
                        },
                        t.text3,
                    ))
                })
                .into_any_element(),
        );

        let segments = |id: &'static str, label: SharedString, all: Vec<AnyElement>| {
            div()
                .id(id)
                .role(gpui::Role::RadioGroup)
                .aria_label(label)
                .flex()
                .flex_wrap()
                .gap(dp(6.))
                .children(all)
        };
        let shows = [(false, t!("calendar-busy")), (true, t!("calendar-free"))];
        let shows = shows.into_iter().enumerate().map(|(n, (free, label))| {
            choice(("calendar-shows", n), label, editor.free == free, t)
                .on_click(cx.listener(move |this, _, _, cx| this.set_editor(cx, |e| e.free = free)))
                .into_any_element()
        });
        let shows = segments(
            "calendar-shows-as",
            t!("calendar-shows-as"),
            shows.collect(),
        );
        let who = [
            (Privacy::Public, t!("calendar-public")),
            (Privacy::Private, t!("calendar-private")),
            (Privacy::Confidential, t!("calendar-confidential")),
        ];
        let who = who.into_iter().enumerate().map(|(n, (privacy, label))| {
            choice(("calendar-privacy", n), label, editor.privacy == privacy, t)
                .on_click(
                    cx.listener(move |this, _, _, cx| this.set_editor(cx, |e| e.privacy = privacy)),
                )
                .into_any_element()
        });
        let who = segments("calendar-privacy", t!("calendar-privacy"), who.collect());

        let text = |name: &'static str, input: &Entity<TextInput>| {
            row(name, field(input, t, window, cx).into_any_element())
        };
        let body = div()
            .id("calendar-editor-in")
            .flex_1()
            .min_h(dp(0.))
            .overflow_y_scroll()
            .track_scroll(&editor.scroll)
            .px(dp(22.))
            .py(dp(4.))
            .flex()
            .flex_col()
            .gap(dp(12.))
            .child(field(&editor.title, t, window, cx).text_size(dp(16.)))
            .child(when)
            .child(repeats)
            .child(calendar_row)
            .child(text("map-pin", &editor.place))
            .child(people)
            .child(reminders)
            .child(text("align-left", &editor.notes))
            .child(text("link", &editor.link))
            .child(text("tag", &editor.categories))
            .child(row("eye", shows.pt(dp(5.)).into_any_element()))
            .child(row("lock", who.pt(dp(5.)).into_any_element()));
        let cancel = stop(
            button(t, ButtonKind::Ghost, &t!("calendar-cancel"), None).id("calendar-editor-cancel"),
            t,
        )
        .a11y_button(t!("calendar-cancel"))
        .press_soft()
        .on_click(cx.listener(|this, _, window, cx| this.close_sheet(window, cx)))
        .into_any_element();
        let save = if new {
            t!("calendar-add-event")
        } else {
            t!("calendar-save")
        };
        let done = stop(
            button(t, ButtonKind::Primary, &save, Some("⌘↵")).id("calendar-editor-save"),
            t,
        )
        .a11y_button(save)
        .press_soft()
        .on_click(cx.listener(|this, _, window, cx| this.save_editor(window, cx)))
        .into_any_element();
        dialog("calendar-editor", title.clone(), 560., &editor.focus, t)
            .max_h(dp((self.size.1 - 48.).max(320.)))
            .child(
                div()
                    .flex_none()
                    .px(dp(22.))
                    .pt(dp(20.))
                    .pb(dp(10.))
                    .child(heading(title, t)),
            )
            .child(body)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(dp(10.))
                    .px(dp(22.))
                    .pt(dp(12.))
                    .pb(dp(20.))
                    .children(
                        editor
                            .error
                            .as_ref()
                            .map(|error| crate::ui::error_callout(t, error, None)),
                    )
                    .child(crate::ui::dialog_buttons(None, [cancel, done])),
            )
            .into_any_element()
    }

    /// Below how it repeats: its parts when it is put together, and when it ends.
    fn repeat_view(
        &self,
        editor: &Editor,
        rule: &Rule,
        t: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let start = editor.form.times.start.date();
        let line = || div().flex().flex_wrap().items_center().gap(dp(8.));
        let pick = |id: &'static str, label: SharedString, value: SharedString, at: Place| {
            stop(
                labelled(
                    div()
                        .id(id)
                        .relative()
                        .flex()
                        .items_center()
                        .gap(dp(7.))
                        .px(dp(11.))
                        .py(dp(6.))
                        .rounded(dp(9.))
                        .bg(t.hover)
                        .border_1()
                        .border_color(t.control_edge)
                        .cursor_pointer(),
                    &label,
                    &value,
                )
                .press(t),
                t,
            )
            .child(div().line_height(dp(24.)).child(value))
            .child(icon("unfold", 12., t.text3))
            .child(noted(&at))
        };
        let parts = editor.custom.then(|| {
            let every = line()
                .child(div().text_color(t.text2).child(t!("calendar-every")))
                .child(field(&editor.interval, t, window, cx).w(dp(58.)))
                .child(
                    pick(
                        "calendar-pick-unit",
                        t!("calendar-unit"),
                        unit(rule.freq, rule.interval),
                        editor.place("unit"),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.pick_unit(window, cx))),
                );
            let first = words::first_weekday();
            let days = (rule.freq == Freq::Weekly).then(|| {
                let days = (0..7).map(|n| {
                    let day = first.wrapping_add(n);
                    let on = if rule.by_day.is_empty() {
                        day == start.weekday()
                    } else {
                        rule.by_day.iter().any(|(_, d)| *d == day)
                    };
                    self.weekday(day, n as usize, on, start, t, cx)
                });
                let days: Vec<_> = days.collect();
                div()
                    .id("calendar-weekdays")
                    .role(gpui::Role::Group)
                    .aria_label(t!("calendar-weekdays"))
                    .flex()
                    .gap(dp(5.))
                    .children(days)
            });
            let on = (rule.freq == Freq::Monthly).then(|| {
                pick(
                    "calendar-pick-monthly",
                    t!("calendar-monthly"),
                    monthly(rule, start),
                    editor.place("monthly"),
                )
                .on_click(cx.listener(|this, _, window, cx| this.pick_monthly(window, cx)))
            });
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(every)
                .children(days)
                .children(on.map(|on| line().child(on)))
        });
        let (until, count) = match &rule.until {
            Until::Forever => (t!("calendar-ends-never"), false),
            Until::Count(_) => (t!("calendar-ends-after"), true),
            Until::When(last) => {
                let day = words::day(last.civil().date(), crate::when::DAY_MONTH_YEAR);
                (t!("calendar-ends-on-day", day = day), false)
            }
        };
        let ends = line()
            .child(div().text_color(t.text2).child(t!("calendar-series-ends")))
            .child(
                pick(
                    "calendar-pick-until",
                    t!("calendar-series-ends"),
                    until,
                    editor.place("until"),
                )
                .on_click(cx.listener(|this, _, window, cx| this.pick_until(window, cx))),
            )
            .when(count, |d| {
                d.child(field(&editor.times, t, window, cx).w(dp(64.)))
                    .child(div().text_color(t.text2).child(t!("calendar-times")))
            });
        div()
            .flex()
            .flex_col()
            .gap(dp(8.))
            .children(parts)
            .child(ends)
            .into_any_element()
    }

    fn weekday(
        &self,
        day: Weekday,
        n: usize,
        on: bool,
        start: Date,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let name = words::full_weekday(day);
        let letter: String = name.chars().take(1).collect();
        let (hover, plain) = (t.selected, t.hover);
        stop(
            div()
                .id(("calendar-weekday", n))
                .flex()
                .items_center()
                .justify_center()
                .size(dp(32.))
                .rounded_full()
                .cursor_pointer()
                .map(|d| {
                    if on {
                        d.bg(t.violet).text_color(t.on_accent())
                    } else {
                        d.bg(plain).text_color(t.text2).hover(move |s| s.bg(hover))
                    }
                })
                .child(letter),
            t,
        )
        .role(gpui::Role::CheckBox)
        .aria_label(name)
        .aria_toggled(on.into())
        .press_soft()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.set_editor(cx, |e| {
                e.form
                    .edit_rule(|rule| form::toggle_weekday(rule, day, start))
            })
        }))
    }
}

const UNITS: [Freq; 4] = [Freq::Daily, Freq::Weekly, Freq::Monthly, Freq::Yearly];

fn unit(freq: Freq, n: u32) -> SharedString {
    match freq {
        Freq::Daily => t!("calendar-unit-days", n = n),
        Freq::Monthly => t!("calendar-unit-months", n = n),
        Freq::Yearly => t!("calendar-unit-years", n = n),
        _ => t!("calendar-unit-weeks", n = n),
    }
}

/// "On day 5", "On the first Thursday".
fn monthly(rule: &Rule, start: Date) -> SharedString {
    match (rule.by_day.as_slice(), rule.by_month_day.as_slice()) {
        ([(which, day)], _) => t!(
            "calendar-monthly-on",
            which = words::which_word(*which),
            day = words::full_weekday(*day)
        ),
        (_, [day]) if *day > 0 => t!("calendar-monthly-day", day = *day as i64),
        (_, []) => t!("calendar-monthly-day", day = start.day() as i64),
        _ => t!("calendar-repeats"),
    }
}

fn zone_label(zone: &Zone) -> String {
    match zone {
        Zone::Named(name) => name.replace('_', " "),
        Zone::Utc => "UTC".to_string(),
        Zone::Floating => t!("calendar-zone-floating").to_string(),
    }
}

/// A count of one or more, as typed.
fn whole(text: &str) -> Option<u32> {
    text.trim().parse().ok().filter(|n| (1..=999).contains(n))
}

/// Something there is one or more of, taken away with a click.
fn chip(id: (&'static str, usize), label: SharedString, t: &Theme) -> Stateful<Div> {
    let hover = t.selected;
    stop(
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(dp(6.))
            .max_w_full()
            .pl(dp(10.))
            .pr(dp(7.))
            .py(dp(4.))
            .rounded(dp(8.))
            .bg(t.hover)
            .border_1()
            .border_color(t.border)
            .cursor_pointer()
            .hover(move |s| s.bg(hover)),
        t,
    )
    .a11y_button(t!("calendar-take-away", name = label.clone()))
    .press_soft()
    .child(div().min_w(dp(0.)).truncate().child(label))
    .child(icon("x", 11., t.text3))
}

/// One of a few, the one there is lit.
fn choice(id: (&'static str, usize), label: SharedString, on: bool, t: &Theme) -> Stateful<Div> {
    let (hover, face) = (t.selected, if on { t.selected } else { t.hover });
    stop(
        div()
            .id(id)
            .px(dp(11.))
            .py(dp(5.))
            .rounded(dp(8.))
            .bg(face)
            .border_1()
            .border_color(if on { t.violet } else { t.border })
            .text_color(if on { t.text } else { t.text2 })
            .cursor_pointer()
            .hover(move |s| s.bg(hover)),
        t,
    )
    .role(gpui::Role::RadioButton)
    .aria_label(label.clone())
    .aria_selected(on)
    .press_soft()
    .own_press()
    .child(label)
}

#[cfg(test)]
mod tests {
    use super::people;

    #[test]
    fn guests_are_read_as_they_are_typed() {
        let read = |typed: &str| {
            people(typed).map(|all| {
                all.into_iter()
                    .map(|p| (p.name.unwrap_or_default(), p.email))
                    .collect::<Vec<_>>()
            })
        };
        let of = |all: &[(&str, &str)]| {
            Some(
                all.iter()
                    .map(|(n, e)| (n.to_string(), e.to_string()))
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            read("Ada Example <ada@example.com>, bo@example.com;"),
            of(&[("Ada Example", "ada@example.com"), ("", "bo@example.com")])
        );
        assert_eq!(
            read("\"Example, Ada\" <ada@example.com>"),
            None,
            "a comma in a name is not read"
        );
        assert_eq!(read("  "), of(&[]));
        for wrong in ["ada", "ada@", "@example.com", "ada @example.com"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
