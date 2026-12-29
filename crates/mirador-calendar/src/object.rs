//! An event with everything that belongs to it: its series, the occurrences of it that were
//! changed on their own, and the zones they are in. One file on a CalDAV server.
//!
//! `occurrences` says when it is; `apply` makes a change to it. A change says what the user
//! did, not what the file should be, so it can be made again to the server's newer copy
//! when someone else changed the event in the meantime.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Result, bail};
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan as _};
use serde::{Deserialize, Serialize};

use crate::event::{Answer, Draft, Event, Person, stamp};
use crate::ics::{self, Component, Prop};
use crate::recur::{Rule, Until};
use crate::time::{When, Zone, Zones, describe, moment};

/// The most occurrences of one event given for a range: an event every minute is not one
/// anybody reads.
const MOST: usize = 2000;
const PRODUCT: &str = "-//Mirador//Calendar//EN";

#[derive(Clone, Debug)]
pub struct Object {
    root: Component,
    zones: Zones,
    /// The events in it, each with its place in `root.children`.
    events: Vec<(usize, Arc<Event>)>,
}

/// One time an event takes place.
#[derive(Clone, Debug, PartialEq)]
pub struct Occurrence {
    /// Which of its series it is; `None` for an event that does not repeat.
    pub id: Option<When>,
    pub start: Timestamp,
    pub end: Timestamp,
    /// For an event of whole days: the first, and the day after the last.
    pub days: Option<(Date, Date)>,
    /// The event, or its changed copy: with the times of its series' first.
    pub event: Arc<Event>,
    /// Whether it was changed apart from its series.
    pub changed: bool,
}

/// How much of a series a change is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    One,
    Following,
    All,
}

/// Something the user did to an event.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Change {
    /// `id` is the occurrence it was done on, `None` for an event that does not repeat.
    Edit {
        id: Option<When>,
        scope: Scope,
        was: Box<Draft>,
        now: Box<Draft>,
        me: Option<Person>,
    },
    Remove {
        id: Option<When>,
        scope: Scope,
    },
    Answer {
        id: Option<When>,
        mine: Vec<String>,
        answer: Answer,
    },
    /// The invitation as whoever sends it changed it since, out of an email.
    Update {
        ics: String,
    },
}

/// How often whoever sends an event's invitations has changed it (`SEQUENCE`).
fn number(event: &Component) -> u32 {
    event
        .prop("SEQUENCE")
        .and_then(|p| p.value.trim().parse().ok())
        .unwrap_or(0)
}

/// What a change leaves of the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Event,
    /// All of it was removed.
    Nothing,
}

impl Object {
    pub fn read(bytes: &[u8]) -> Result<Object> {
        Self::of(ics::parse(bytes)?)
    }

    pub fn of(root: Component) -> Result<Object> {
        let mut object = Object {
            zones: Zones::default(),
            events: Vec::new(),
            root,
        };
        object.reread();
        if object.events.is_empty() {
            bail!("there is no event in this file");
        }
        Ok(object)
    }

    /// A file's events, each an object of its own (a calendar by link, a file added).
    pub fn all(bytes: &[u8]) -> Result<Vec<Object>> {
        let root = ics::parse(bytes)?;
        let shared: Vec<Component> = root.kids("VTIMEZONE").cloned().collect();
        let mut by_uid: Vec<(String, Vec<Component>)> = Vec::new();
        let mut at = std::collections::HashMap::new();
        for (n, event) in root.kids("VEVENT").enumerate() {
            let uid = event
                .prop("UID")
                .map(|p| p.value.trim().to_string())
                .filter(|u| !u.is_empty())
                .unwrap_or_else(|| format!("no-uid-{n}"));
            let i = *at.entry(uid.clone()).or_insert_with(|| {
                by_uid.push((uid, Vec::new()));
                by_uid.len() - 1
            });
            by_uid[i].1.push(event.clone());
        }
        Ok(by_uid
            .into_iter()
            .filter_map(|(uid, events)| {
                let mut file = envelope();
                for zone in &shared {
                    let named = zone.prop("TZID").map(|p| p.value.clone());
                    let used = events
                        .iter()
                        .flat_map(|e| &e.props)
                        .any(|p| p.param("TZID") == named);
                    if named.is_some() && used {
                        file.children.push(zone.clone());
                    }
                }
                file.children.extend(events.into_iter().map(|mut e| {
                    e.set(Prop::new("UID", uid.clone()));
                    e
                }));
                Object::of(file).ok()
            })
            .collect())
    }

    /// A new event.
    pub fn new(draft: &Draft, uid: &str, me: Option<&Person>, now: Timestamp) -> Object {
        let mut event = Component::new("VEVENT");
        event.props.push(Prop::new("UID", uid));
        event.props.push(Prop::new("DTSTAMP", stamp(now)));
        event.props.push(Prop::new("CREATED", stamp(now)));
        event.set(draft.start.write("DTSTART"));
        event.set(draft.end.write("DTEND"));
        if let Some(rule) = &draft.rule {
            event.set(Prop::new("RRULE", rule.clone()));
        }
        draft.write_words(
            Some(&Draft::new(draft.start.clone(), draft.end.clone())),
            &mut event,
        );
        draft.write_guests(None, me, &mut event);
        let mut root = envelope();
        root.children.push(event);
        let mut object = Object {
            root,
            zones: Zones::default(),
            events: Vec::new(),
        };
        object.settle(now);
        object
    }

    pub fn write(&self) -> String {
        self.root.write()
    }

    /// The zones its times name.
    pub(crate) fn zones(&self) -> &Zones {
        &self.zones
    }

    pub fn uid(&self) -> &str {
        self.events.first().map_or("", |(_, e)| e.uid.as_str())
    }

    /// Its events: the series, or the only one, first.
    pub fn events(&self) -> impl Iterator<Item = &Arc<Event>> {
        self.events.iter().map(|(_, e)| e)
    }

    fn series(&self) -> Option<&(usize, Arc<Event>)> {
        self.events.iter().find(|(_, e)| e.id.is_none())
    }

    fn reread(&mut self) {
        self.zones = Zones::of_file(&self.root);
        self.events = self
            .root
            .children
            .iter()
            .enumerate()
            .filter(|(_, c)| c.name == "VEVENT")
            .filter_map(|(i, c)| Some((i, Arc::new(Event::read(c)?))))
            .collect();
        self.events.sort_by_key(|(i, e)| (e.id.is_some(), *i));
    }

    /// When it takes place between `from` and `to`, in order. `here` is the clock days and
    /// floating times are on.
    pub fn occurrences(&self, from: Timestamp, to: Timestamp, here: &TimeZone) -> Vec<Occurrence> {
        let mut found = Vec::new();
        let within = |start: Timestamp, end: Timestamp| {
            start < to && (end > from || (start == end && start >= from))
        };
        // The occurrences changed on their own take the place of those they are copies of.
        let mut replaced = Vec::new();
        for (_, event) in self.events.iter().filter(|(_, e)| e.id.is_some()) {
            replaced.extend(event.id.clone());
            let start = event.start.moment(&self.zones, here);
            let end = event.end.moment(&self.zones, here).max(start);
            if within(start, end) {
                found.push(Occurrence {
                    id: event.id.clone(),
                    start,
                    end,
                    days: days(&event.start, &event.end),
                    event: event.clone(),
                    changed: true,
                });
            }
        }
        if let Some((_, event)) = self.series() {
            let left_out = self.marks(event.skipped.iter().chain(&replaced), here);
            let first = event.start.moment(&self.zones, here);
            let lasts = first.duration_until(event.end.moment(&self.zones, here).max(first));
            let whole = days(&event.start, &event.end);
            let mut give = |at: DateTime| -> bool {
                let when = event.start.at(at);
                let start = when.moment(&self.zones, here);
                if start >= to {
                    return false;
                }
                let days = whole.map(|(first, last)| {
                    let n = first.until(last).map_or(1, |s| s.get_days());
                    let day = at.date();
                    (day, day.checked_add(n.days()).unwrap_or(day))
                });
                let end = match days {
                    Some((_, last)) => moment(last.at(0, 0, 0, 0), here),
                    None => start.checked_add(lasts).unwrap_or(start),
                };
                if within(start, end) && !left_out.has(&when, start) {
                    found.push(Occurrence {
                        id: self.repeats().then_some(when),
                        start,
                        end,
                        days,
                        event: event.clone(),
                        changed: false,
                    });
                }
                true
            };
            match &event.rule {
                Some(_) => {
                    // From a little before the range, for one that began before it.
                    let back = lasts.saturating_add(SignedDuration::from_hours(26));
                    let zone = self.zones.of(&event.start, here);
                    let begin = from.checked_sub(back).unwrap_or(Timestamp::MIN);
                    let begin = zone.to_datetime(begin);
                    for at in self.dates(event, begin, here).take(MOST) {
                        if !give(at) {
                            break;
                        }
                    }
                }
                None => {
                    give(event.start.civil());
                }
            }
            for when in &event.added {
                // On the event's own clock, whatever clock the file says it on.
                let zone = self.zones.of(&event.start, here);
                let at = match (when, &event.start) {
                    (When::At(..), When::At(..)) => {
                        zone.to_datetime(when.moment(&self.zones, here))
                    }
                    (When::Day(day), When::At(at, _)) => day.to_datetime(at.time()),
                    _ => when.civil(),
                };
                give(at);
            }
        }
        found.sort_by_key(|o| (o.start, o.end));
        found.dedup_by(|a, b| a.start == b.start && a.id == b.id);
        found
    }

    /// Whether it takes place more than once.
    pub fn repeats(&self) -> bool {
        self.series()
            .is_none_or(|(_, e)| e.rule.is_some() || !e.added.is_empty())
    }

    fn dates<'a>(
        &self,
        event: &'a Event,
        from: DateTime,
        here: &TimeZone,
    ) -> Box<dyn Iterator<Item = DateTime> + 'a> {
        let Some(rule) = &event.rule else {
            return Box::new(std::iter::once(event.start.civil()));
        };
        let start = event.start.civil();
        let until = match &rule.until {
            Until::When(When::Day(day)) => Some(day.at(23, 59, 59, 0)),
            // A day's event with its end written as a moment: that moment's day.
            Until::When(when) if event.start.is_day() => Some(when.civil()),
            Until::When(when @ When::At(_, Zone::Utc)) => {
                let zone = self.zones.of(&event.start, here);
                Some(zone.to_datetime(when.moment(&self.zones, here)))
            }
            Until::When(when) => Some(when.civil()),
            _ => None,
        };
        Box::new(rule.dates(start, until, from))
    }

    fn marks<'a>(&self, whens: impl Iterator<Item = &'a When>, here: &TimeZone) -> Marks {
        let mut marks = Marks::default();
        for when in whens {
            match when {
                When::Day(day) => marks.days.insert(*day),
                at => marks.moments.insert(at.moment(&self.zones, here)),
            };
        }
        marks
    }

    /// Whether two ids name the same occurrence.
    pub(crate) fn same(&self, a: &When, b: &When, here: &TimeZone) -> bool {
        match (a, b) {
            (When::At(..), When::At(..)) => {
                a.moment(&self.zones, here) == b.moment(&self.zones, here)
            }
            _ => a.civil().date() == b.civil().date(),
        }
    }

    // ------------------------------------------------------------------------ changes

    /// Makes `change` to it. An occurrence that is no longer there is an error.
    pub fn apply(&mut self, change: &Change, now: Timestamp, here: &TimeZone) -> Result<Left> {
        let left = match change {
            Change::Edit {
                id,
                scope,
                was,
                now: draft,
                me,
            } => {
                match (id, scope) {
                    (Some(id), Scope::One) if self.repeats() => {
                        let i = self.copy_of(id, here)?;
                        self.edit(i, was, draft, me.as_ref(), false);
                    }
                    _ => self.edit_all(was, draft, me.as_ref(), here)?,
                }
                Left::Event
            }
            Change::Remove { id, scope } => match (id, scope) {
                (Some(id), Scope::One) if self.repeats() => self.remove_one(id, here),
                (Some(id), Scope::Following) if self.repeats() => self.end_before(id, here),
                _ => Left::Nothing,
            },
            Change::Answer { id, mine, answer } => {
                self.answer(id.as_ref(), mine, *answer, here)?;
                Left::Event
            }
            Change::Update { ics } => {
                self.update(&Object::read(ics.as_bytes())?, here)?;
                Left::Event
            }
        };
        if left == Left::Event {
            self.settle(now);
        }
        Ok(left)
    }

    /// Splits off the series from the occurrence `id` on, changed to `now`, as an event of
    /// its own, `was` changed to `draft`. What is left here ends before it (`Change::Remove` with `Scope::Following`).
    /// `None` when `id` is the first: then all of it changes.
    pub fn following(
        &self,
        id: &When,
        (was, draft): (&Draft, &Draft),
        uid: &str,
        me: Option<&Person>,
        now: Timestamp,
        here: &TimeZone,
    ) -> Option<Object> {
        let (i, series) = self.series()?;
        let before = self.count_before(series, id, here);
        if before == 0 {
            return None;
        }
        let mut new = self.clone();
        {
            let event = &mut new.root.children[*i];
            // From where the series is cut, on its own clock.
            event.set(series.start.at(id.civil()).write("DTSTART"));
            let length = civil_length(&series.start, &series.end);
            let end = id.civil().checked_add(length).unwrap_or(id.civil());
            event.set(series.end.at(end).write("DTEND"));
            event.drop("DURATION");
            if let Some(mut rule) = series.rule.clone() {
                if let Until::Count(n) = &mut rule.until {
                    *n = n.saturating_sub(before).max(1);
                }
                event.set(Prop::new("RRULE", rule.write()));
            }
        }
        // The occurrences before it stay with what is left here.
        let at = id.moment(&self.zones, here);
        new.keep_ids(|when| when.moment(&self.zones, here) >= at);
        new.reread();
        // The rule the editor showed is the whole series'; the count of what is left is not
        // a change the user made.
        new.edit_all(was, draft, me, here).ok()?;
        for component in new.root.children.iter_mut().filter(|c| c.name == "VEVENT") {
            component.set(Prop::new("UID", uid));
            component.drop("SEQUENCE");
        }
        new.settle(now);
        Some(new)
    }

    /// How many times the series takes place before `id`, those left out counted too.
    fn count_before(&self, series: &Event, id: &When, here: &TimeZone) -> u32 {
        let at = id.moment(&self.zones, here);
        self.dates(series, series.start.civil(), here)
            .take(100_000)
            .take_while(|d| series.start.at(*d).moment(&self.zones, here) < at)
            .count() as u32
    }

    /// The place of the copy of the occurrence `id`, made when it has none yet.
    fn copy_of(&mut self, id: &When, here: &TimeZone) -> Result<usize> {
        let there = self
            .events
            .iter()
            .find(|(_, e)| e.id.as_ref().is_some_and(|own| self.same(own, id, here)));
        if let Some((i, _)) = there {
            return Ok(*i);
        }
        let Some((i, series)) = self.series() else {
            bail!("this occurrence is no longer in the calendar");
        };
        let at = id.moment(&self.zones, here);
        let after = at.checked_add(SignedDuration::from_secs(1)).unwrap_or(at);
        let found = self.occurrences(at, after, here);
        if !found.iter().any(|o| o.start == at) {
            bail!("this occurrence is no longer in the calendar");
        }
        let mut copy = self.root.children[*i].clone();
        for name in ["RRULE", "RDATE", "EXDATE", "EXRULE", "DURATION"] {
            copy.drop(name);
        }
        let own = series.start.at(id.civil());
        let length = civil_length(&series.start, &series.end);
        let end = id.civil().checked_add(length).unwrap_or(id.civil());
        copy.set(own.write("DTSTART"));
        copy.set(series.end.at(end).write("DTEND"));
        copy.set(own.write("RECURRENCE-ID"));
        self.root.children.push(copy);
        self.reread();
        Ok(self.root.children.len() - 1)
    }

    /// Changes one event component. `all`: it is the series, or the only event, and its
    /// times move as far as the draft's did.
    fn edit(&mut self, i: usize, was: &Draft, now: &Draft, me: Option<&Person>, all: bool) {
        let Some(own) = Event::read(&self.root.children[i]) else {
            return;
        };
        let component = &mut self.root.children[i];
        now.write_words(Some(was), component);
        now.write_guests(Some(was), me, component);
        let moved = now.start != was.start || now.end != was.end;
        if moved {
            let start = if all {
                let by = was.start.civil().duration_until(now.start.civil());
                let from = own.start.civil();
                now.start.at(from.checked_add(by).unwrap_or(from))
            } else {
                now.start.clone()
            };
            let length = civil_length(&now.start, &now.end);
            let end = start.civil().checked_add(length).unwrap_or(start.civil());
            component.set(start.write("DTSTART"));
            component.set(now.end.at(end).write("DTEND"));
            component.drop("DURATION");
        }
        if moved || now.place != was.place || now.rule != was.rule {
            // An invitation's newer copy is known by a higher number, and everyone is
            // asked again when it moved.
            let next = number(component).saturating_add(1);
            component.set(Prop::new("SEQUENCE", next.to_string()));
            if moved {
                let organizer = own.organizer.map(|o| o.email).unwrap_or_default();
                for guest in component.props.iter_mut().filter(|p| p.name == "ATTENDEE") {
                    if !guest
                        .value
                        .to_lowercase()
                        .ends_with(&organizer.to_lowercase())
                    {
                        guest.set_param("PARTSTAT", Answer::None.written());
                        guest.set_param("RSVP", "TRUE");
                    }
                }
            }
        }
    }

    /// Changes the whole series (or the only event): the times move as far as those of the
    /// occurrence the change was made on.
    fn edit_all(
        &mut self,
        was: &Draft,
        now: &Draft,
        me: Option<&Person>,
        here: &TimeZone,
    ) -> Result<()> {
        let Some((i, series)) = self.series().cloned() else {
            bail!("this event is no longer in the calendar");
        };
        self.edit(i, was, now, me, true);
        let (from, to) = (was.start.civil(), now.start.civil());
        let kind = now.start.is_day() != was.start.is_day();
        let rule_changed = now.rule != was.rule;
        if rule_changed {
            let component = &mut self.root.children[i];
            match &now.rule {
                Some(rule) => component.set(Prop::new("RRULE", rule.clone())),
                None => {
                    component.drop("RRULE");
                    component.drop("RDATE");
                    component.drop("EXDATE");
                }
            }
        } else if from.date() != to.date()
            && let Some(mut rule) = series.rule.clone()
        {
            rule.moved(from.date(), to.date());
            self.root.children[i].set(Prop::new("RRULE", rule.write()));
        }
        // An end written on the other kind of clock than the start is not allowed.
        if kind
            && let Some(mut rule) = Event::read(&self.root.children[i]).and_then(|e| e.rule)
            && let Until::When(until) = &rule.until
        {
            let day = until.civil().date();
            rule.until = if now.start.is_day() {
                Until::When(When::Day(day))
            } else {
                Until::When(When::At(day.at(23, 59, 59, 0), Zone::Utc))
            };
            self.root.children[i].set(Prop::new("RRULE", rule.write()));
        }
        if now.start != was.start {
            let by = from.duration_until(to);
            let start = now.start.clone();
            self.move_ids(
                |id| {
                    let at = id.civil().checked_add(by).unwrap_or(id.civil());
                    start.at(at)
                },
                by,
            );
        }
        // The changed occurrences: what the series says anew, where they said the same.
        let copies: Vec<usize> = self
            .events
            .iter()
            .filter(|(_, e)| e.id.is_some())
            .map(|(i, _)| *i)
            .collect();
        for copy in copies {
            let Some(own) = Event::read(&self.root.children[copy]) else {
                continue;
            };
            let own = Draft::of(&own);
            let mut then = own.clone();
            fn follow<T: Clone + PartialEq>(own: &mut T, was: &T, now: &T) {
                if own == was {
                    *own = now.clone();
                }
            }
            follow(&mut then.title, &was.title, &now.title);
            follow(&mut then.place, &was.place, &now.place);
            follow(&mut then.notes, &was.notes, &now.notes);
            follow(&mut then.link, &was.link, &now.link);
            follow(&mut then.alarms, &was.alarms, &now.alarms);
            follow(&mut then.guests, &was.guests, &now.guests);
            follow(&mut then.free, &was.free, &now.free);
            follow(&mut then.privacy, &was.privacy, &now.privacy);
            follow(&mut then.categories, &was.categories, &now.categories);
            then.write_words(Some(&own), &mut self.root.children[copy]);
            then.write_guests(Some(&own), me, &mut self.root.children[copy]);
        }
        self.reread();
        if rule_changed {
            // Those left out or changed of dates the new rule no longer has.
            let Some((_, series)) = self.series().cloned() else {
                return Ok(());
            };
            let gives = |when: &When| {
                let at = when.moment(&self.zones, here);
                let zone = self.zones.of(&series.start, here);
                let from = zone.to_datetime(at);
                self.dates(&series, from, here)
                    .next()
                    .is_some_and(|d| series.start.at(d).moment(&self.zones, here) == at)
            };
            let kept: Vec<When> = self
                .events
                .iter()
                .filter_map(|(_, e)| e.id.clone())
                .chain(series.skipped.iter().cloned())
                .filter(|when| series.rule.is_some() && gives(when))
                .collect();
            self.keep_ids(|when| kept.contains(when));
            self.reread();
        }
        Ok(())
    }

    /// Keeps the left-out dates and the changed occurrences whose id `keep` says to.
    fn keep_ids(&mut self, keep: impl Fn(&When) -> bool) {
        self.root.children.retain(|c| {
            c.name != "VEVENT"
                || c.prop("RECURRENCE-ID")
                    .and_then(When::read)
                    .is_none_or(|id| keep(&id))
        });
        for event in self.root.children.iter_mut().filter(|c| c.name == "VEVENT") {
            rewrite_times(event, "EXDATE", |when| keep(&when).then_some(when));
        }
    }

    /// Moves the ids of the left-out dates and the changed occurrences with their series,
    /// and those of the occurrences that were at the series' own time.
    fn move_ids(&mut self, moved: impl Fn(&When) -> When, by: SignedDuration) {
        for event in self.root.children.iter_mut().filter(|c| c.name == "VEVENT") {
            rewrite_times(event, "EXDATE", |when| Some(moved(&when)));
            rewrite_times(event, "RDATE", |when| Some(moved(&when)));
            let Some(id) = event.prop("RECURRENCE-ID").and_then(When::read) else {
                continue;
            };
            let own = Event::read(event);
            event.set(moved(&id).write("RECURRENCE-ID"));
            if let Some(own) = own.filter(|own| own.start.civil() == id.civil()) {
                let end = own.end.civil().checked_add(by).unwrap_or(own.end.civil());
                let start = moved(&own.start);
                event.set(start.at(end).write("DTEND"));
                event.set(start.write("DTSTART"));
                event.drop("DURATION");
            }
        }
    }

    fn remove_one(&mut self, id: &When, here: &TimeZone) -> Left {
        let gone: Vec<usize> = self
            .events
            .iter()
            .filter(|(_, e)| e.id.as_ref().is_some_and(|own| self.same(own, id, here)))
            .map(|(i, _)| *i)
            .collect();
        for i in gone.into_iter().rev() {
            self.root.children.remove(i);
        }
        self.reread();
        let Some((i, series)) = self.series().cloned() else {
            return if self.events.is_empty() {
                Left::Nothing
            } else {
                Left::Event
            };
        };
        self.root.children[i]
            .props
            .push(series.start.at(id.civil()).write("EXDATE"));
        self.reread();
        // The last one there was.
        let far = Timestamp::MAX;
        if self.repeats_forever() || !self.occurrences(Timestamp::MIN, far, here).is_empty() {
            Left::Event
        } else {
            Left::Nothing
        }
    }

    fn repeats_forever(&self) -> bool {
        self.series()
            .and_then(|(_, e)| e.rule.as_ref())
            .is_some_and(|r| r.until == Until::Forever)
    }

    /// Ends the series before the occurrence `id`.
    fn end_before(&mut self, id: &When, here: &TimeZone) -> Left {
        let Some((i, series)) = self.series().cloned() else {
            return Left::Nothing;
        };
        if self.count_before(&series, id, here) == 0 {
            return Left::Nothing;
        }
        let at = id.moment(&self.zones, here);
        if let Some(mut rule) = series.rule.clone() {
            rule.until = Until::When(match &series.start {
                When::Day(_) => {
                    let day = id.civil().date();
                    When::Day(day.yesterday().unwrap_or(day))
                }
                When::At(_, Zone::Floating) => {
                    let at = id.civil();
                    When::At(at.checked_sub(1.second()).unwrap_or(at), Zone::Floating)
                }
                When::At(..) => {
                    let last = at.checked_sub(SignedDuration::from_secs(1)).unwrap_or(at);
                    When::At(jiff::tz::Offset::UTC.to_datetime(last), Zone::Utc)
                }
            });
            self.root.children[i].set(Prop::new("RRULE", rule.write()));
        }
        let zones = self.zones.clone();
        let before = |when: &When| when.moment(&zones, here) < at;
        self.keep_ids(before);
        for event in self.root.children.iter_mut().filter(|c| c.name == "VEVENT") {
            rewrite_times(event, "RDATE", |when| before(&when).then_some(when));
        }
        Left::Event
    }

    fn answer(
        &mut self,
        id: Option<&When>,
        mine: &[String],
        answer: Answer,
        here: &TimeZone,
    ) -> Result<()> {
        let places: Vec<usize> = match id {
            Some(id) if self.repeats() => vec![self.copy_of(id, here)?],
            // For the whole series, its changed occurrences too.
            _ => self.events.iter().map(|(i, _)| *i).collect(),
        };
        let mut found = false;
        for i in places {
            let component = &mut self.root.children[i];
            for guest in component.props.iter_mut().filter(|p| p.name == "ATTENDEE") {
                let value = guest.value.to_lowercase();
                if mine.iter().any(|m| {
                    let m = m.trim().to_lowercase();
                    value.strip_prefix("mailto:").unwrap_or(&value).trim() == m
                }) {
                    guest.set_param("PARTSTAT", answer.written());
                    guest.drop_param("RSVP");
                    found = true;
                }
            }
        }
        if !found {
            bail!("you are not invited to this event");
        }
        Ok(())
    }

    /// Whether this copy of an invitation has something `kept`, the one in a calendar, does
    /// not: a higher number (RFC 5546), or an occurrence changed apart from its series that
    /// is not there. An answer changes neither.
    pub fn newer_than(&self, kept: &Object, here: &TimeZone) -> bool {
        self.events.iter().any(|(i, event)| {
            let number = number(&self.root.children[*i]);
            match (kept.like(event, here), kept.series()) {
                (Some(there), _) => number > self::number(&kept.root.children[there]),
                // One of its occurrences, still as its series has it.
                (None, Some((there, _))) => number >= self::number(&kept.root.children[*there]),
                (None, None) => true,
            }
        })
    }

    /// This object's own copy of `event`, out of another copy of the same invitation: the
    /// same occurrence, or its series where that was not changed apart from it.
    pub fn copy_of_event(&self, event: &Event, here: &TimeZone) -> Option<&Arc<Event>> {
        let place = self.like(event, here);
        let place = place.or_else(|| self.series().map(|(i, _)| *i))?;
        let mut events = self.events.iter();
        events.find(|(i, _)| *i == place).map(|(_, e)| e)
    }

    /// Whether the occurrence `id` still takes place.
    pub fn holds(&self, id: &When, here: &TimeZone) -> bool {
        let own = self.events.iter().find(|(_, e)| {
            let own = e.id.as_ref();
            own.is_some_and(|own| self.same(own, id, here))
        });
        if let Some((_, event)) = own {
            return !event.cancelled;
        }
        let at = id.moment(&self.zones, here);
        let around = SignedDuration::from_hours(24);
        let (from, to) = (at.checked_sub(around), at.checked_add(around));
        let (Ok(from), Ok(to)) = (from, to) else {
            return false;
        };
        self.occurrences(from, to, here)
            .iter()
            .any(|o| o.id.as_ref().is_some_and(|own| self.same(own, id, here)))
    }

    /// When it first takes place.
    pub fn starts(&self, here: &TimeZone) -> Option<Timestamp> {
        let (_, event) = self.events.first()?;
        Some(event.start.moment(&self.zones, here))
    }

    /// The place of this object's own copy of `event`: the series, or the same occurrence.
    fn like(&self, event: &Event, here: &TimeZone) -> Option<usize> {
        self.events
            .iter()
            .find(|(_, own)| match (&own.id, &event.id) {
                (None, None) => true,
                (Some(own), Some(id)) => self.same(own, id, here),
                _ => false,
            })
            .map(|(i, _)| *i)
    }

    /// Takes what is newer in `new`, another copy of the same invitation. What is the
    /// user's own on it (reminders, categories) stays.
    fn update(&mut self, new: &Object, here: &TimeZone) -> Result<()> {
        if new.uid() != self.uid() {
            bail!("this is another event");
        }
        let mut gone = Vec::new();
        let mut added = Vec::new();
        for (i, event) in &new.events {
            let mut component = new.root.children[*i].clone();
            let newest = number(&component);
            let there = self.like(event, here);
            if let Some(there) = there {
                let own = &self.root.children[there];
                if newest < number(own) {
                    continue;
                }
                component.drop("CATEGORIES");
                component.props.extend(own.all("CATEGORIES").cloned());
                component.children.retain(|c| c.name != "VALARM");
                component.children.extend(own.kids("VALARM").cloned());
                gone.push(there);
            } else if self
                .series()
                .is_some_and(|(i, _)| newest < number(&self.root.children[*i]))
            {
                // Of the series as it was before.
                continue;
            }
            // A new series starts over: what was changed apart from the old one is in the
            // invitation again, if it still is.
            if event.id.is_none() && there.is_some_and(|t| newest > number(&self.root.children[t]))
            {
                let apart = self.events.iter().filter(|(i, own)| {
                    own.id.is_some() && number(&self.root.children[*i]) < newest
                });
                gone.extend(apart.map(|(i, _)| *i));
            }
            added.push(component);
        }
        let mut place = 0;
        self.root.children.retain(|c| {
            place += 1;
            let zone = c.name == "VTIMEZONE"
                && new
                    .root
                    .kids("VTIMEZONE")
                    .any(|z| z.text("TZID") == c.text("TZID"));
            !zone && !gone.contains(&(place - 1))
        });
        let zones: Vec<Component> = new.root.kids("VTIMEZONE").cloned().collect();
        self.root.children.splice(0..0, zones);
        self.root.children.extend(added);
        self.reread();
        Ok(())
    }

    /// The email that answers the invitation: a calendar file with `answer` for whoever
    /// sends the invitations (iTIP, RFC 5546). For a server that does not send it itself.
    /// `id` is the occurrence that was answered apart from its series.
    pub fn reply(
        &self,
        id: Option<&When>,
        mine: &[String],
        answer: Answer,
        now: Timestamp,
        here: &TimeZone,
    ) -> Option<String> {
        let mut out = envelope();
        out.props.push(Prop::new("METHOD", "REPLY"));
        for zone in self.root.kids("VTIMEZONE") {
            out.children.push(zone.clone());
        }
        for (i, event) in &self.events {
            let other = |id| event.id.as_ref().is_none_or(|e| !self.same(e, id, here));
            if id.is_some_and(other) {
                continue;
            }
            let own = &self.root.children[*i];
            let me = own.all("ATTENDEE").find(|p| {
                let value = p.value.to_lowercase();
                let address = value.strip_prefix("mailto:").unwrap_or(&value).trim();
                mine.iter().any(|m| m.trim().eq_ignore_ascii_case(address))
            })?;
            let mut event = Component::new("VEVENT");
            for name in [
                "UID",
                "RECURRENCE-ID",
                "SEQUENCE",
                "ORGANIZER",
                "DTSTART",
                "DTEND",
                "DURATION",
                "SUMMARY",
            ] {
                event.props.extend(own.prop(name).cloned());
            }
            event.props.push(Prop::new("DTSTAMP", stamp(now)));
            let mut me = me.clone();
            me.set_param("PARTSTAT", answer.written());
            me.drop_param("RSVP");
            event.props.push(me);
            out.children.push(event);
            // One answer is for the whole series.
            if own.prop("RECURRENCE-ID").is_none() {
                break;
            }
        }
        out.kids("VEVENT").next()?;
        Some(out.write())
    }

    /// An invitation from an email, as an event to keep: without what the email was for.
    pub fn from_invitation(bytes: &[u8]) -> Result<Object> {
        let mut root = ics::parse(bytes)?;
        root.drop("METHOD");
        root.children
            .retain(|c| c.name == "VEVENT" || c.name == "VTIMEZONE");
        // One file is one event.
        let first = root
            .kids("VEVENT")
            .next()
            .and_then(|e| e.prop("UID"))
            .map(|p| p.value.clone());
        root.children
            .retain(|c| c.name != "VEVENT" || c.prop("UID").map(|p| &p.value) == first.as_ref());
        Self::of(root)
    }

    /// Stamps every event as changed `now`, describes the zones it names, and reads itself
    /// again.
    pub(crate) fn settle(&mut self, now: Timestamp) {
        let mut named: Vec<(String, i16)> = Vec::new();
        for event in self.root.children.iter_mut().filter(|c| c.name == "VEVENT") {
            event.set(Prop::new("DTSTAMP", stamp(now)));
            event.set(Prop::new("LAST-MODIFIED", stamp(now)));
            for prop in &event.props {
                if let Some(name) = prop.param("TZID")
                    && !named.iter().any(|(n, _)| *n == name)
                {
                    let year = When::read_value(prop.value.split(',').next().unwrap_or(""), prop)
                        .map_or(2026, |w| w.civil().year());
                    named.push((name, year));
                }
            }
        }
        for (name, year) in named {
            let told = self
                .root
                .kids("VTIMEZONE")
                .any(|z| z.prop("TZID").is_some_and(|p| p.value == name));
            if !told && let Some(zone) = describe(&name, year) {
                self.root.children.insert(0, zone);
            }
        }
        self.reread();
    }
}

pub(crate) fn envelope() -> Component {
    let mut root = Component::new("VCALENDAR");
    root.props.push(Prop::new("VERSION", "2.0"));
    root.props.push(Prop::new("PRODID", PRODUCT));
    root.props.push(Prop::new("CALSCALE", "GREGORIAN"));
    root
}

fn days(start: &When, end: &When) -> Option<(Date, Date)> {
    match (start, end) {
        (When::Day(first), When::Day(after)) => Some((*first, *after)),
        _ => None,
    }
}

/// How long it is by the clock.
fn civil_length(start: &When, end: &When) -> SignedDuration {
    start
        .civil()
        .duration_until(end.civil())
        .max(SignedDuration::ZERO)
}

/// Rewrites every time in the properties `name`, one property each; `None` leaves it out.
fn rewrite_times(event: &mut Component, name: &str, change: impl Fn(When) -> Option<When>) {
    let mut props = Vec::with_capacity(event.props.len());
    for prop in std::mem::take(&mut event.props) {
        if prop.name != name {
            props.push(prop);
            continue;
        }
        let times = prop
            .value
            .split(',')
            .filter_map(|v| When::read_value(v, &prop));
        props.extend(times.filter_map(&change).map(|when| when.write(name)));
    }
    event.props = props;
}

/// Dates and moments to look occurrences up in.
#[derive(Default)]
struct Marks {
    days: HashSet<Date>,
    moments: HashSet<Timestamp>,
}

impl Marks {
    fn has(&self, when: &When, at: Timestamp) -> bool {
        self.days.contains(&when.civil().date()) || (!when.is_day() && self.moments.contains(&at))
    }
}

/// The occurrence's own times, on the event's own clock: what the editor starts from.
impl Occurrence {
    pub fn draft(&self) -> Draft {
        let mut draft = Draft::of(&self.event);
        if let (Some(id), false) = (&self.id, self.changed) {
            let length = civil_length(&self.event.start, &self.event.end);
            let end = id.civil().checked_add(length).unwrap_or(id.civil());
            draft.start = self.event.start.at(id.civil());
            draft.end = self.event.end.at(end);
        }
        draft
    }

    pub fn rule(&self) -> Option<&Rule> {
        self.event.rule.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Privacy;
    use jiff::civil::{date, datetime};

    const HERE: &str = "America/New_York";

    fn here() -> TimeZone {
        TimeZone::get(HERE).unwrap()
    }

    fn utc(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn now() -> Timestamp {
        utc("2026-12-01T00:00:00Z")
    }

    fn read(events: &str) -> Object {
        let ics = format!("BEGIN:VCALENDAR\nVERSION:2.0\n{events}\nEND:VCALENDAR");
        Object::read(ics.as_bytes()).unwrap()
    }

    /// Every Tuesday at 10 in New York, from 1 December 2026, an hour long.
    fn weekly(more: &str) -> Object {
        read(&format!(
            "BEGIN:VEVENT\nUID:w\nSUMMARY:Standup\nDTSTART;TZID={HERE}:20261201T100000\n\
DTEND;TZID={HERE}:20261201T110000\nRRULE:FREQ=WEEKLY;BYDAY=TU\n{more}END:VEVENT"
        ))
    }

    fn at(y: i16, mo: i8, d: i8, h: i8) -> When {
        When::At(datetime(y, mo, d, h, 0, 0, 0), Zone::Named(HERE.into()))
    }

    /// The local starts from 1 December 2026 to the end of January, with their titles.
    fn times(object: &Object) -> Vec<String> {
        object
            .occurrences(
                utc("2026-12-01T00:00:00Z"),
                utc("2027-01-20T00:00:00Z"),
                &here(),
            )
            .iter()
            .map(|o| {
                let start = here()
                    .to_datetime(o.start)
                    .strftime("%m-%d %H:%M")
                    .to_string();
                format!("{start} {}", o.event.title)
            })
            .collect()
    }

    fn on(object: &Object, day: &str) -> Occurrence {
        let all = object.occurrences(
            utc("2026-12-01T00:00:00Z"),
            utc("2027-02-01T00:00:00Z"),
            &here(),
        );
        all.into_iter()
            .find(|o| here().to_datetime(o.start).strftime("%m-%d").to_string() == day)
            .unwrap()
    }

    fn edit(object: &mut Object, day: &str, scope: Scope, f: impl Fn(&mut Draft)) {
        let o = on(object, day);
        let was = o.draft();
        let mut draft = was.clone();
        f(&mut draft);
        let change = Change::Edit {
            id: o.id,
            scope,
            was: was.into(),
            now: draft.into(),
            me: None,
        };
        assert_eq!(object.apply(&change, now(), &here()).unwrap(), Left::Event);
        // What is written says the same when read again.
        let again = Object::read(object.write().as_bytes()).unwrap();
        assert_eq!(times(&again), times(object));
    }

    fn remove(object: &mut Object, day: &str, scope: Scope) -> Left {
        let id = on(object, day).id;
        object
            .apply(&Change::Remove { id, scope }, now(), &here())
            .unwrap()
    }

    #[test]
    fn a_series_keeps_its_clock_time_when_the_clocks_change() {
        let series = read(&format!(
            "BEGIN:VEVENT\nUID:d\nDTSTART;TZID={HERE}:20261030T090000\nDURATION:PT30M\n\
RRULE:FREQ=DAILY;COUNT=5\nEND:VEVENT"
        ));
        let all = series.occurrences(
            utc("2026-10-01T00:00:00Z"),
            utc("2026-12-01T00:00:00Z"),
            &here(),
        );
        let starts: Vec<String> = all.iter().map(|o| o.start.to_string()).collect();
        // The clocks go back on 1 November 2026.
        assert_eq!(starts[1], "2026-10-31T13:00:00Z");
        assert_eq!(starts[2], "2026-11-01T14:00:00Z");
        assert_eq!(starts.len(), 5);
    }

    #[test]
    fn changed_and_left_out_occurrences_are_seen() {
        let object = read(&format!(
            "BEGIN:VEVENT\nUID:w\nSUMMARY:Standup\nDTSTART;TZID={HERE}:20261201T100000\n\
DTEND;TZID={HERE}:20261201T110000\nRRULE:FREQ=WEEKLY;UNTIL=20261229T150000Z\n\
EXDATE:20261208T150000Z\nRDATE;TZID={HERE}:20261210T160000\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:w\nSUMMARY:Moved\nRECURRENCE-ID:20261215T150000Z\n\
DTSTART;TZID={HERE}:20261216T120000\nDTEND;TZID={HERE}:20261216T130000\nEND:VEVENT"
        ));
        assert_eq!(
            times(&object),
            [
                "12-01 10:00 Standup",
                "12-10 16:00 Standup",
                "12-16 12:00 Moved",
                "12-22 10:00 Standup",
                "12-29 10:00 Standup"
            ]
        );
    }

    #[test]
    fn days_are_days_wherever_one_is() {
        let object = read(
            "BEGIN:VEVENT\nUID:h\nSUMMARY:Holiday\nDTSTART;VALUE=DATE:20261224\nDTEND;VALUE=DATE:20261227\nEND:VEVENT",
        );
        for zone in ["Pacific/Auckland", "America/Los_Angeles"] {
            let zone = TimeZone::get(zone).unwrap();
            let all = object.occurrences(
                utc("2026-12-01T00:00:00Z"),
                utc("2027-01-01T00:00:00Z"),
                &zone,
            );
            assert_eq!(all[0].days, Some((date(2026, 12, 24), date(2026, 12, 27))));
            assert_eq!(all[0].id, None);
        }
    }

    #[test]
    fn a_range_has_what_began_before_it_and_goes_on_in_it() {
        let night = read(
            "BEGIN:VEVENT\nUID:n\nDTSTART:20261201T220000Z\nDTEND:20261202T060000Z\nRRULE:FREQ=DAILY\nEND:VEVENT",
        );
        let day = night.occurrences(
            utc("2026-12-10T00:00:00Z"),
            utc("2026-12-11T00:00:00Z"),
            &TimeZone::UTC,
        );
        assert_eq!(day.len(), 2);
        assert_eq!(day[0].start, utc("2026-12-09T22:00:00Z"));
        // Ending as the range begins is not in it.
        let after = night.occurrences(
            utc("2026-12-10T06:00:00Z"),
            utc("2026-12-10T07:00:00Z"),
            &TimeZone::UTC,
        );
        assert!(after.is_empty());
    }

    #[test]
    fn one_occurrence_is_changed_alone() {
        let mut object = weekly("");
        edit(&mut object, "12-08", Scope::One, |d| {
            d.title = "Retro".into();
            d.start = at(2026, 12, 9, 14);
            d.end = at(2026, 12, 9, 15);
        });
        let all = times(&object);
        assert_eq!(
            all[..3],
            [
                "12-01 10:00 Standup",
                "12-09 14:00 Retro",
                "12-15 10:00 Standup"
            ]
        );
        // Changed again, it is the same copy.
        edit(&mut object, "12-09", Scope::One, |d| {
            d.title = "Retro 2".into()
        });
        assert_eq!(object.events().count(), 2);
        assert_eq!(times(&object)[1], "12-09 14:00 Retro 2");
    }

    #[test]
    fn the_whole_series_moves_from_any_of_its_occurrences() {
        let mut object = weekly(&format!("EXDATE;TZID={HERE}:20261222T100000\n"));
        edit(&mut object, "12-08", Scope::One, |d| {
            d.title = "Special".into()
        });
        // The 15th, dragged to the 16th at noon, for all of them.
        edit(&mut object, "12-15", Scope::All, |d| {
            d.start = at(2026, 12, 16, 12);
            d.end = at(2026, 12, 16, 14);
        });
        assert_eq!(
            times(&object),
            [
                "12-02 12:00 Standup",
                "12-09 12:00 Special",
                "12-16 12:00 Standup",
                "12-30 12:00 Standup",
                "01-06 12:00 Standup",
                "01-13 12:00 Standup"
            ]
        );
        let long = on(&object, "12-16");
        assert_eq!(long.start.duration_until(long.end).as_hours(), 2);
        // A new title reaches the changed one only where it said the same.
        edit(&mut object, "12-16", Scope::All, |d| {
            d.title = "Sync".into();
            d.place = "Room 4".into();
        });
        let special = on(&object, "12-09");
        assert_eq!(
            (&*special.event.title, &*special.event.place),
            ("Special", "Room 4")
        );
    }

    #[test]
    fn this_and_following_become_a_series_of_their_own() {
        let mut object = weekly("");
        edit(&mut object, "12-29", Scope::One, |d| {
            d.title = "New year".into()
        });
        let o = on(&object, "12-15");
        let was = o.draft();
        let mut draft = was.clone();
        draft.start = at(2026, 12, 15, 9);
        draft.end = at(2026, 12, 15, 10);
        let id = o.id.unwrap();
        let new = object
            .following(&id, (&was, &draft), "w2", None, now(), &here())
            .unwrap();
        let cut = Change::Remove {
            id: Some(id),
            scope: Scope::Following,
        };
        assert_eq!(object.apply(&cut, now(), &here()).unwrap(), Left::Event);
        assert_eq!(
            times(&object),
            ["12-01 10:00 Standup", "12-08 10:00 Standup"]
        );
        assert_eq!(new.uid(), "w2");
        assert_eq!(
            times(&new),
            [
                "12-15 09:00 Standup",
                "12-22 09:00 Standup",
                "12-29 09:00 New year",
                "01-05 09:00 Standup",
                "01-12 09:00 Standup",
                "01-19 09:00 Standup"
            ]
        );
    }

    #[test]
    fn a_counted_series_cut_in_two_keeps_its_count() {
        let mut object = read(
            "BEGIN:VEVENT\nUID:c\nSUMMARY:Class\nDTSTART;VALUE=DATE:20261201\nRRULE:FREQ=DAILY;COUNT=6\nEND:VEVENT",
        );
        let o = on(&object, "12-03");
        let was = o.draft();
        let mut draft = was.clone();
        draft.title = "Lab".into();
        let id = o.id.unwrap();
        let new = object
            .following(&id, (&was, &draft), "c2", None, now(), &here())
            .unwrap();
        object
            .apply(
                &Change::Remove {
                    id: Some(id),
                    scope: Scope::Following,
                },
                now(),
                &here(),
            )
            .unwrap();
        assert_eq!(times(&object).len() + times(&new).len(), 6);
        assert_eq!(times(&new)[0], "12-03 00:00 Lab");
        // From the first on is all of it.
        let first = on(&object, "12-01");
        assert!(
            object
                .following(
                    &first.id.unwrap(),
                    (&was, &draft),
                    "x",
                    None,
                    now(),
                    &here()
                )
                .is_none()
        );
    }

    #[test]
    fn occurrences_are_removed_alone_from_one_on_or_all() {
        let mut object = weekly("");
        assert_eq!(remove(&mut object, "12-08", Scope::One), Left::Event);
        assert_eq!(
            times(&object)[..2],
            ["12-01 10:00 Standup", "12-15 10:00 Standup"]
        );
        assert_eq!(remove(&mut object, "12-22", Scope::Following), Left::Event);
        assert_eq!(
            times(&object),
            ["12-01 10:00 Standup", "12-15 10:00 Standup"]
        );
        assert_eq!(remove(&mut object, "12-15", Scope::One), Left::Event);
        assert_eq!(remove(&mut object, "12-01", Scope::One), Left::Nothing);
        assert_eq!(remove(&mut weekly(""), "12-08", Scope::All), Left::Nothing);
        assert_eq!(
            remove(&mut weekly(""), "12-01", Scope::Following),
            Left::Nothing
        );
    }

    #[test]
    fn a_new_rule_drops_what_it_no_longer_gives() {
        let mut object = weekly(&format!("EXDATE;TZID={HERE}:20261215T100000\n"));
        edit(&mut object, "12-08", Scope::One, |d| {
            d.title = "Special".into()
        });
        edit(&mut object, "12-22", Scope::All, |d| {
            d.rule = Some("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU".into())
        });
        assert_eq!(
            times(&object),
            [
                "12-01 10:00 Standup",
                "12-29 10:00 Standup",
                "01-12 10:00 Standup"
            ]
        );
        edit(&mut object, "12-29", Scope::All, |d| d.rule = None);
        assert_eq!(times(&object), ["12-01 10:00 Standup"]);
        assert!(!object.repeats());
    }

    /// A change says what was done, so made to a copy someone else changed meanwhile, it
    /// keeps what they did.
    #[test]
    fn a_change_made_again_to_a_newer_copy_keeps_both() {
        let theirs = read(&format!(
            "BEGIN:VEVENT\nUID:1\nSUMMARY:Lunch\nLOCATION:The new place\nX-THEIRS:kept\n\
DTSTART;TZID={HERE}:20261203T120000\nDTEND;TZID={HERE}:20261203T130000\nEND:VEVENT"
        ));
        let mut was = Draft::of(theirs.events().next().unwrap());
        was.place = "The old place".into();
        let mut draft = was.clone();
        draft.title = "Long lunch".into();
        draft.end = at(2026, 12, 3, 14);
        let mut object = theirs.clone();
        let change = Change::Edit {
            id: None,
            scope: Scope::All,
            was: was.into(),
            now: draft.into(),
            me: None,
        };
        // As it is kept until the server has it.
        let change: Change =
            serde_json::from_str(&serde_json::to_string(&change).unwrap()).unwrap();
        object.apply(&change, now(), &here()).unwrap();
        let e = object.events().next().unwrap();
        assert_eq!((&*e.title, &*e.place), ("Long lunch", "The new place"));
        assert_eq!(e.end, at(2026, 12, 3, 14));
        assert!(object.write().contains("X-THEIRS:kept"));
    }

    #[test]
    fn a_new_event_describes_its_zone_and_invites() {
        let mut draft = Draft::new(at(2026, 12, 3, 12), at(2026, 12, 3, 13));
        draft.title = "Lunch, with a comma".into();
        draft.alarms = vec![10, 1440];
        draft.privacy = Privacy::Private;
        draft.rule = Some("FREQ=WEEKLY".into());
        let person = |email: &str| Person {
            name: None,
            email: email.into(),
        };
        draft.guests = vec![person("bob@example.com")];
        let me = person("ann@example.com");
        let object = Object::new(&draft, "new-1", Some(&me), now());
        let text = object.write();
        assert!(
            text.contains("BEGIN:VTIMEZONE\r\nTZID:America/New_York"),
            "{text}"
        );
        let again = Object::read(text.as_bytes()).unwrap();
        let e = again.events().next().unwrap();
        assert_eq!(Draft::of(e), draft);
        assert!(e.is_mine(&["ann@example.com".into()]));
        assert_eq!(e.guests.len(), 2);
    }

    #[test]
    fn an_invitation_is_answered_in_the_calendar_and_by_email() {
        let mut object = read(&format!(
            "METHOD:REQUEST\nBEGIN:VEVENT\nUID:i\nSEQUENCE:2\nSUMMARY:Review\nDTSTART;TZID={HERE}:20261203T120000\n\
DTEND;TZID={HERE}:20261203T130000\nORGANIZER:mailto:ann@example.com\n\
ATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:Me@example.com\n\
ATTENDEE;PARTSTAT=ACCEPTED:mailto:bob@example.com\nEND:VEVENT"
        ));
        let mine = vec!["me@example.com".to_string()];
        let reply = object
            .reply(None, &mine, Answer::Maybe, now(), &here())
            .unwrap();
        assert!(reply.contains("METHOD:REPLY") && reply.contains("SEQUENCE:2"));
        assert!(reply.contains("PARTSTAT=TENTATIVE") && !reply.contains("bob@"));
        let change = Change::Answer {
            id: None,
            mine: mine.clone(),
            answer: Answer::Yes,
        };
        object.apply(&change, now(), &here()).unwrap();
        let e = object.events().next().unwrap();
        assert_eq!(e.my_answer(&mine), Some(Answer::Yes));
        assert_eq!(e.guests[1].answer, Answer::Yes);
        let stranger = Change::Answer {
            id: None,
            mine: vec!["x@example.com".into()],
            answer: Answer::Yes,
        };
        assert!(object.apply(&stranger, now(), &here()).is_err());
        assert!(
            object
                .reply(None, &["x@example.com".into()], Answer::Yes, now(), &here())
                .is_none()
        );
    }

    #[test]
    fn an_invitation_s_newer_copy_is_taken_with_what_is_the_user_s_own() {
        let mine = vec!["me@example.com".to_string()];
        let invite = |number: u32, id: &str, hour: u32, rule: &str| {
            read(&format!(
                "BEGIN:VEVENT\nUID:i\nSEQUENCE:{number}\nSUMMARY:Review {number}\n{id}\
DTSTART;TZID={HERE}:20261203T{hour:02}0000\nDTEND;TZID={HERE}:20261203T{hour:02}3000\n{rule}\
ORGANIZER:mailto:ann@example.com\n\
ATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:me@example.com\nEND:VEVENT"
            ))
        };
        let mut kept = invite(1, "", 12, "RRULE:FREQ=WEEKLY\n");
        assert!(!kept.newer_than(&kept.clone(), &here()));
        let answer = Change::Answer {
            id: None,
            mine: mine.clone(),
            answer: Answer::Yes,
        };
        kept.apply(&answer, now(), &here()).unwrap();
        let (i, _) = kept.events[0];
        let mut alarm = Component::new("VALARM");
        alarm.props.push(Prop::new("ACTION", "DISPLAY"));
        alarm.props.push(Prop::new("TRIGGER", "-PT10M"));
        kept.root.children[i].children.push(alarm);
        kept.reread();
        assert!(!invite(1, "", 12, "").newer_than(&kept, &here()));
        assert!(!kept.holds(&at(2026, 12, 4, 12), &here()));

        // One occurrence is moved: the rest stays as it was answered.
        let id = format!("RECURRENCE-ID;TZID={HERE}:20261210T120000\n");
        let one = invite(1, &id, 15, "");
        assert!(one.newer_than(&kept, &here()));
        let update = |o: &Object| Change::Update { ics: o.write() };
        kept.apply(&update(&one), now(), &here()).unwrap();
        assert!(!one.newer_than(&kept, &here()));
        let answers = |o: &Object| -> Vec<_> { o.events().map(|e| e.my_answer(&mine)).collect() };
        assert_eq!(answers(&kept), [Some(Answer::Yes), Some(Answer::None)]);
        let its = one.events().next().unwrap().clone();
        let reply = kept.reply(its.id.as_ref(), &mine, Answer::No, now(), &here());
        assert_eq!(reply.unwrap().matches("RECURRENCE-ID").count(), 1);
        assert!(kept.holds(its.id.as_ref().unwrap(), &here()));

        // The series is changed: the user is asked again, and keeps their reminder.
        let all = invite(2, "", 16, "RRULE:FREQ=WEEKLY\n");
        assert!(all.newer_than(&kept, &here()));
        kept.apply(&update(&all), now(), &here()).unwrap();
        assert_eq!(answers(&kept), [Some(Answer::None)]);
        let e = kept.events().next().unwrap();
        assert_eq!((&*e.title, e.alarms.clone()), ("Review 2", vec![10]));
        assert!(!all.newer_than(&kept, &here()));

        // An older copy that comes late changes nothing.
        let before = kept.write();
        kept.apply(&update(&one), now(), &here()).unwrap();
        kept.apply(&update(&invite(1, "", 9, "")), now(), &here())
            .unwrap();
        assert_eq!(kept.events().next().unwrap().title, "Review 2");
        assert_eq!(kept.events().count(), 1, "{before}");
        let other = Change::Update {
            ics: before.replace("UID:i", "UID:j"),
        };
        assert!(kept.apply(&other, now(), &here()).is_err());
    }

    #[test]
    fn a_file_of_many_events_is_taken_apart() {
        let ics = format!(
            "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:Odd\nBEGIN:STANDARD\nDTSTART:19700101T000000\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0200\nEND:STANDARD\nEND:VTIMEZONE\n\
BEGIN:VEVENT\nUID:a\nDTSTART;TZID=Odd:20261203T120000\nRRULE:FREQ=DAILY\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:b\nDTSTART;TZID={HERE}:20261203T120000\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:a\nRECURRENCE-ID;TZID=Odd:20261204T120000\nDTSTART;TZID=Odd:20261204T130000\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:broken\nEND:VEVENT\nEND:VCALENDAR"
        );
        let all = Object::all(ics.as_bytes()).unwrap();
        assert_eq!(all.iter().map(Object::uid).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(all[0].events().count(), 2);
        assert!(all[0].write().contains("TZID:Odd") && !all[1].write().contains("TZID:Odd"));
        let first = &all[0].occurrences(
            utc("2026-12-03T00:00:00Z"),
            utc("2026-12-04T00:00:00Z"),
            &here(),
        )[0];
        assert_eq!(first.start, utc("2026-12-03T10:00:00Z"));
    }
}
