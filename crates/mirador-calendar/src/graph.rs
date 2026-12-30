//! Microsoft 365 and Outlook.com, through Microsoft Graph.
//!
//! An event is kept as iCalendar here too, so everything above this file is the same for
//! every server: `read` writes what Graph says of an event as one, and what changed between
//! two of them is sent back field by field (`fields`). An event's address is its Graph id,
//! its version its `changeKey`.
//!
//! Exchange does more by itself than a CalDAV server: it puts invitations in the calendar,
//! tells the guests about every change, and takes an event out when it is declined.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use jiff::civil::{Date, DateTime, Weekday};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde_json::{Map, Value, json};
use url::Url;

use crate::book::{Calendar, Kept, What, make};
use crate::dav::{Auth, Delta, Failure, File, Listed, Request, Response, Transport};
use crate::event::{Answer, Draft, Person, Privacy, trigger};
use crate::ics::{Component, Prop};
use crate::object::{Change, Object, envelope};
use crate::recur::{Freq, Rule, Until};
use crate::time::{When, Zone, known, windows};

pub const SERVER: &str = "https://graph.microsoft.com/v1.0/";
/// What is asked of an event.
const FIELDS: &str = "id,changeKey,iCalUId,type,subject,body,start,end,isAllDay,\
originalStartTimeZone,originalStart,location,recurrence,attendees,organizer,isOrganizer,\
responseStatus,responseRequested,showAs,sensitivity,isReminderOn,reminderMinutesBeforeStart,\
categories,isCancelled,isOnlineMeeting,onlineMeeting,lastModifiedDateTime";
/// And of a series: those of its occurrences that are not as it says.
const SERIES: &str = "exceptionOccurrences,cancelledOccurrences&$expand=exceptionOccurrences";
/// More changed events than this are not asked for one by one.
const FEW: usize = 20;
/// How long a server that is asked too much is waited for, in all of one sync.
const PATIENCE: Duration = Duration::from_secs(90);
/// The most pages of one list.
const MOST_PAGES: usize = 1000;
/// Where the UID of an event made here is kept with it, to know it again when the answer to
/// making it got lost.
const OWN_UID: &str = "String {8b2c6d3e-58a4-4c0b-9d27-3f1e6a90b7c5} Name MiradorUid";

pub struct Graph {
    transport: Arc<dyn Transport>,
    auth: Auth,
    /// The addresses the user is invited by.
    mine: Vec<String>,
    here: TimeZone,
    waited: std::sync::Mutex<Duration>,
}

/// Who signed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    /// Their addresses, the one they send from first.
    pub emails: Vec<String>,
}

impl Graph {
    pub fn new(
        transport: Arc<dyn Transport>,
        auth: Auth,
        mine: Vec<String>,
        here: TimeZone,
    ) -> Self {
        Graph {
            transport,
            auth,
            mine,
            here,
            waited: std::sync::Mutex::new(Duration::ZERO),
        }
    }

    /// Sends a request to Graph and nowhere else: the token goes with it. `notes` is how
    /// the notes come back, "text" or "html".
    fn call(
        &self,
        method: &'static str,
        url: &str,
        body: Option<&Value>,
        notes: &str,
    ) -> Result<Response, Failure> {
        if !url.starts_with(SERVER) {
            return Err(Failure::Elsewhere(url.to_string()));
        }
        let Auth::Token(token) = &self.auth else {
            return Err(Failure::SignIn);
        };
        let mut headers = vec![
            ("Authorization", format!("Bearer {token}")),
            ("Accept", "application/json".to_string()),
            // Ids that stay when an event moves.
            (
                "Prefer",
                format!("IdType=\"ImmutableId\", outlook.body-content-type=\"{notes}\""),
            ),
        ];
        if body.is_some() {
            headers.push(("Content-Type", "application/json".to_string()));
        }
        let request = Request {
            method,
            url: url.to_string(),
            headers,
            body: body.map(Value::to_string),
        };
        loop {
            let response = self.transport.send(&request).map_err(Failure::Offline)?;
            if !matches!(response.status, 429 | 503) || !self.wait(&response) {
                return Ok(response);
            }
        }
    }

    /// Waits as long as the server asks to be left alone. `false` when that is too long.
    fn wait(&self, response: &Response) -> bool {
        let Some(asked) = response
            .header("retry-after")
            .and_then(|s| s.trim().parse().ok())
            .map(Duration::from_secs)
        else {
            return false;
        };
        let mut waited = self.waited.lock().expect("no panic while waiting");
        // Counted as a second at least, so that it ends.
        *waited += asked.max(Duration::from_secs(1));
        if *waited > PATIENCE {
            return false;
        }
        drop(waited);
        std::thread::sleep(asked);
        true
    }

    fn json(
        &self,
        method: &'static str,
        url: &str,
        body: Option<&Value>,
    ) -> Result<Value, Failure> {
        said(&self.call(method, url, body, "text")?)
    }

    /// Every item of a list, through all its pages.
    fn all(&self, url: &str) -> Result<Vec<Value>, Failure> {
        let mut found = Vec::new();
        let mut next = Some(url.to_string());
        for _ in 0..MOST_PAGES {
            let Some(url) = next.take() else {
                return Ok(found);
            };
            let mut page = self.json("GET", &url, None)?;
            next = page["@odata.nextLink"].as_str().map(str::to_string);
            match page["value"].take() {
                Value::Array(items) => found.extend(items),
                _ => return Err(Failure::NoCalendars),
            }
        }
        // Half a list would look like events that were taken away.
        Err(Failure::Later(500))
    }

    /// Who this is.
    pub fn account(&self) -> Result<Account, Failure> {
        let me = self.json(
            "GET",
            &format!("{SERVER}me?$select=displayName,mail,userPrincipalName"),
            None,
        )?;
        let mut emails: Vec<String> = Vec::new();
        for name in ["mail", "userPrincipalName"] {
            if let Some(email) = text(&me[name]).filter(|e| e.contains('@'))
                && !emails.iter().any(|e| e.eq_ignore_ascii_case(&email))
            {
                emails.push(email);
            }
        }
        Ok(Account {
            name: text(&me["displayName"]).unwrap_or_default(),
            emails,
        })
    }

    pub fn calendars(&self) -> Result<Vec<Listed>, Failure> {
        let url = format!(
            "{SERVER}me/calendars?$top=100&$select=id,name,color,hexColor,canEdit,isDefaultCalendar"
        );
        let mut found = Vec::new();
        for (order, calendar) in self.all(&url)?.iter().enumerate() {
            let Some(id) = calendar["id"].as_str() else {
                continue;
            };
            let url = place(&["me", "calendars", id]);
            // The one new events go in by themselves comes first.
            let first = calendar["isDefaultCalendar"] == true;
            found.push(Listed {
                name: text(&calendar["name"]).unwrap_or_default(),
                color: color(calendar),
                order: Some(if first { -1 } else { order as i32 }),
                writable: calendar["canEdit"] == true,
                ctag: self.state(&url)?,
                token: None,
                url,
            });
        }
        Ok(found)
    }

    /// How many events a calendar has and when one last changed: as it was, there is
    /// nothing to ask. `None` where the server will not say.
    fn state(&self, calendar: &str) -> Result<Option<String>, Failure> {
        let url = format!(
            "{calendar}/events?$count=true&$top=1&$orderby=lastModifiedDateTime%20desc\
&$select=id,changeKey,lastModifiedDateTime"
        );
        let page = match self.json("GET", &url, None) {
            Ok(page) => page,
            Err(Failure::Refused(..)) => return Ok(None),
            Err(why) => return Err(why),
        };
        let last = page["value"].get(0);
        let said = |name: &str| last.and_then(|l| l[name].as_str()).unwrap_or_default();
        Ok(page["@odata.count"].as_u64().map(|count| {
            format!(
                "{count} {} {}",
                said("lastModifiedDateTime"),
                said("changeKey")
            )
        }))
    }

    /// What changed in a calendar since `known`: its events, each with its version.
    pub fn changes(
        &self,
        calendar: &str,
        known: &BTreeMap<String, Option<String>>,
    ) -> Result<Delta, Failure> {
        let list = format!("{calendar}/events?$select=id,changeKey,type&$top=500");
        let mut there = BTreeMap::new();
        for event in self.all(&list)? {
            if let (Some(id), Some(version)) = (event["id"].as_str(), event["changeKey"].as_str()) {
                there.insert(id.to_string(), (version.to_string(), event));
            }
        }
        let mut delta = Delta {
            removed: known
                .keys()
                .filter(|id| !there.contains_key(*id))
                .cloned()
                .collect(),
            ..Delta::default()
        };
        there.retain(|id, (version, _)| {
            known.get(id).and_then(Option::as_deref) != Some(version.as_str())
        });
        // Many at once come in pages, all but the series, whose occurrences do not.
        if there.len() > FEW {
            let list = format!("{calendar}/events?$select={FIELDS}&$top=100");
            for event in self.all(&list)? {
                let id = event["id"].as_str().unwrap_or_default();
                if is_series(&event) || there.remove(id).is_none() {
                    continue;
                }
                delta.changed.extend(self.file(&event));
            }
        }
        for (id, (_, event)) in &there {
            match self.event(calendar, id, is_series(event)) {
                Ok(event) => delta.changed.extend(self.file(&event)),
                // Taken away just now.
                Err(Failure::Gone) => {}
                Err(why) => return Err(why),
            }
        }
        Ok(delta)
    }

    /// An event as Graph has it now, with the occurrences changed apart from it when it is
    /// a `series`.
    fn event(&self, calendar: &str, id: &str, series: bool) -> Result<Value, Failure> {
        let at = under(calendar, &["events", id]);
        let more = if series {
            format!(",{SERIES}")
        } else {
            String::new()
        };
        let mut event = self.json("GET", &format!("{at}?$select={FIELDS}{more}"), None)?;
        if !series && is_series(&event) {
            return self.event(calendar, id, true);
        }
        // Many of them come in pages too.
        if let Some(next) = event["exceptionOccurrences@odata.nextLink"].as_str() {
            let more = self.all(next)?;
            if let Value::Array(all) = &mut event["exceptionOccurrences"] {
                all.extend(more);
            }
        }
        Ok(event)
    }

    fn file(&self, event: &Value) -> Option<File> {
        let ics = read(event, &self.mine)?;
        Some(File {
            href: event["id"].as_str()?.to_string(),
            etag: event["changeKey"].as_str().map(str::to_string),
            ics,
        })
    }

    fn kept(&self, event: &Value) -> Result<(String, Kept), Failure> {
        let file = self.file(event).ok_or(Failure::NoCalendars)?;
        Ok((
            file.href,
            Kept {
                etag: file.etag,
                ics: file.ics,
            },
        ))
    }

    /// Sends one change, made to the event as the server has it now, whoever changed it
    /// last. Its address and what it is then; `None` when it is gone.
    pub fn send(
        &self,
        calendar: &Calendar,
        id: &str,
        what: &What,
    ) -> Result<Option<(String, Kept)>, Failure> {
        let at = calendar.url.as_str();
        let change = match what {
            What::Add { ics } => return self.create(at, ics).map(Some),
            What::Change(change) => change,
        };
        let removes = matches!(change, Change::Remove { .. });
        let now = match self.event(at, id, false) {
            Err(Failure::Gone) if removes => return Ok(None),
            now => now?,
        };
        let (_, kept) = self.kept(&now)?;
        let object = Object::read(kept.ics.as_bytes()).map_err(|_| Failure::NoCalendars)?;
        match change {
            Change::Answer {
                id: one, answer, ..
            } => {
                let which = match one {
                    Some(one) if object.repeats() => self.occurrence(at, &now, &object, one)?,
                    _ => id.to_string(),
                };
                self.answer(at, &which, *answer, now["responseRequested"] != false)?;
            }
            // Exchange reads the invitation's emails itself.
            Change::Update { .. } => return Ok(Some((id.to_string(), kept))),
            _ => {
                let made = match make(Some(&object), what, Timestamp::now(), &self.here) {
                    Ok(made) => made,
                    // Gone there already, as was asked.
                    Err(_) if removes => return Ok(Some((id.to_string(), kept))),
                    Err(_) => return Err(Failure::Gone),
                };
                match made {
                    Some(made) => self.bring(at, now, &made)?,
                    None => {
                        self.delete(at, id)?;
                        return Ok(None);
                    }
                }
            }
        }
        match self.event(at, id, object.repeats()) {
            Ok(event) => self.kept(&event).map(Some),
            // Declined, or its last occurrence taken away.
            Err(Failure::Gone) => Ok(None),
            Err(why) => Err(why),
        }
    }

    /// Makes an event. Asked again after its answer got lost, it is not made twice.
    fn create(&self, calendar: &str, ics: &str) -> Result<(String, Kept), Failure> {
        let object = Object::read(ics.as_bytes()).map_err(|_| Failure::NoCalendars)?;
        let event = object.events().next().ok_or(Failure::NoCalendars)?;
        let mut now = Draft::of(event);
        // Someone else sends these invitations: made here, their guests would get another.
        if event.organizer.is_some() && !event.is_mine(&self.mine) {
            now.guests.clear();
        }
        let blank = Draft::new(now.start.clone(), now.end.clone());
        let mut body = self.fields(calendar, &Value::Null, &object, &blank, &now)?;
        body.extend(self.times(&object, &now)?);
        // It would get the one the calendar gives every event.
        body.entry("isReminderOn").or_insert(json!(false));
        let uid = object.uid();
        body.insert("transactionId".into(), json!(uid));
        body.insert(
            "singleValueExtendedProperties".into(),
            json!([{ "id": OWN_UID, "value": uid }]),
        );
        let events = format!("{calendar}/events");
        let made = match self.json("POST", &events, Some(&Value::Object(body))) {
            Err(Failure::Changed) => {
                let own = format!(
                    "id eq '{OWN_UID}' and ep/value eq '{}'",
                    uid.replace('\'', "''")
                );
                let mut url = Url::parse(&events).map_err(|_| Failure::NoCalendars)?;
                url.query_pairs_mut()
                    .append_pair("$select", "id,type")
                    .append_pair(
                        "$filter",
                        &format!("singleValueExtendedProperties/Any(ep: ep/{own})"),
                    );
                let mut there = self.all(url.as_str())?;
                there.pop().ok_or(Failure::Changed)?
            }
            made => made?,
        };
        let id = made["id"].as_str().ok_or(Failure::NoCalendars)?;
        let made = self.event(calendar, id, object.repeats())?;
        // What is not in the series itself.
        if object.events().count() > 1 || !event.skipped.is_empty() {
            self.apart(calendar, &made, &object)?;
            return self.kept(&self.event(calendar, id, true)?);
        }
        self.kept(&made)
    }

    /// Makes the event `now`, as the server has it, what `made` is.
    fn bring(&self, calendar: &str, now: Value, made: &Object) -> Result<(), Failure> {
        let id = now["id"].as_str().unwrap_or_default().to_string();
        let was = read(&now, &self.mine).ok_or(Failure::NoCalendars)?;
        let was = Object::read(was.as_bytes()).map_err(|_| Failure::NoCalendars)?;
        let (Some(before), Some(after)) = (was.events().next(), made.events().next()) else {
            return Err(Failure::Gone);
        };
        let body = self.fields(calendar, &now, made, &Draft::of(before), &Draft::of(after))?;
        let moved = body.contains_key("start") || body.contains_key("recurrence");
        if !body.is_empty() {
            self.patch(calendar, &id, body)?;
        }
        let apart = made.events().count() > 1 || !after.skipped.is_empty();
        if !apart || after.rule.is_none() {
            return Ok(());
        }
        // A series at other times starts over there: what was changed or taken out of it
        // apart is so no more.
        let now = if moved {
            self.event(calendar, &id, true)?
        } else {
            now
        };
        self.apart(calendar, &now, made)
    }

    /// Changes and takes away the occurrences of the series `now` that `made` has changed
    /// apart from it, or left out.
    fn apart(&self, calendar: &str, now: &Value, made: &Object) -> Result<(), Failure> {
        let was = read(now, &self.mine).ok_or(Failure::NoCalendars)?;
        let was = Object::read(was.as_bytes()).map_err(|_| Failure::NoCalendars)?;
        let Some(series) = was.events().next().cloned() else {
            return Err(Failure::Gone);
        };
        for own in made.events() {
            let Some(id) = own.id.as_ref().filter(|_| !own.cancelled) else {
                continue;
            };
            let there = was
                .events()
                .find(|e| e.id.as_ref().is_some_and(|e| was.same(e, id, &self.here)));
            let before = match there {
                Some(there) => Draft::of(there),
                None => {
                    let mut draft = Draft::of(&series);
                    let length = series.start.civil().duration_until(series.end.civil());
                    let end = id.civil().checked_add(length).unwrap_or(id.civil());
                    draft.start = series.start.at(id.civil());
                    draft.end = series.end.at(end);
                    draft
                }
            };
            let mut after = Draft::of(own);
            after.rule.clone_from(&before.rule);
            let raw = exception(now, &was, id, &self.here).unwrap_or(now);
            let body = self.fields(calendar, raw, made, &before, &after)?;
            if !body.is_empty() {
                let which = self.occurrence(calendar, now, made, id)?;
                self.patch(calendar, &which, body)?;
            }
        }
        let gone = made.events().next().map(|e| e.skipped.clone());
        for id in gone.unwrap_or_default() {
            if series.skipped.iter().any(|s| was.same(s, &id, &self.here)) {
                continue;
            }
            match self.occurrence(calendar, now, made, &id) {
                Ok(which) => self.delete(calendar, &which)?,
                Err(Failure::Gone) => {}
                Err(why) => return Err(why),
            }
        }
        Ok(())
    }

    /// The address of one occurrence of the series `now`, which `object` names `id`.
    fn occurrence(
        &self,
        calendar: &str,
        now: &Value,
        object: &Object,
        id: &When,
    ) -> Result<String, Failure> {
        if let Some(own) = exception(now, object, id, &self.here)
            && let Some(id) = own["id"].as_str()
        {
            return Ok(id.to_string());
        }
        let series = now["id"].as_str().unwrap_or_default();
        let at = id.moment(object.zones(), &self.here);
        let near = |by: i64| {
            let to = at.checked_add(SignedDuration::from_hours(by)).unwrap_or(at);
            to.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
        };
        let list = format!(
            "{}?startDateTime={}&endDateTime={}&$select=id,originalStart,start,isAllDay&$top=50",
            under(calendar, &["events", series, "instances"]),
            near(-36),
            near(36),
        );
        self.all(&list)?
            .iter()
            .find(|o| is_at(o, id, at))
            .and_then(|o| Some(o["id"].as_str()?.to_string()))
            .ok_or(Failure::Gone)
    }

    fn patch(&self, calendar: &str, id: &str, body: Map<String, Value>) -> Result<(), Failure> {
        let at = under(calendar, &["events", id]);
        self.json("PATCH", &at, Some(&Value::Object(body)))
            .map(|_| ())
    }

    fn delete(&self, calendar: &str, id: &str) -> Result<(), Failure> {
        match self.json("DELETE", &under(calendar, &["events", id]), None) {
            Ok(_) | Err(Failure::Gone) => Ok(()),
            Err(why) => Err(why),
        }
    }

    fn answer(&self, calendar: &str, id: &str, answer: Answer, tell: bool) -> Result<(), Failure> {
        let said = match answer {
            Answer::Yes => "accept",
            Answer::Maybe => "tentativelyAccept",
            Answer::No => "decline",
            // There is no taking an answer back.
            Answer::None => return Ok(()),
        };
        let at = under(calendar, &["events", id, said]);
        self.json("POST", &at, Some(&json!({ "sendResponse": tell })))
            .map(|_| ())
    }

    // ------------------------------------------------------------------- what is sent

    /// What differs between two drafts, as Graph has it. `raw` is the event as Graph has
    /// it, for what a draft does not say; `object` has the zones the times are in.
    fn fields(
        &self,
        calendar: &str,
        raw: &Value,
        object: &Object,
        was: &Draft,
        now: &Draft,
    ) -> Result<Map<String, Value>, Failure> {
        let mut body = Map::new();
        let mut set = |name: &str, value: Value| body.insert(name.to_string(), value);
        if now.title != was.title {
            set("subject", json!(now.title));
        }
        if now.place != was.place {
            set("location", json!({ "displayName": now.place }));
        }
        if now.notes != was.notes || now.link != was.link {
            set("body", self.notes(calendar, raw, was, now)?);
        }
        if now.free != was.free {
            set("showAs", json!(if now.free { "free" } else { "busy" }));
        }
        if now.privacy != was.privacy {
            let said = match now.privacy {
                Privacy::Public => "normal",
                Privacy::Private => "private",
                Privacy::Confidential => "confidential",
            };
            set("sensitivity", json!(said));
        }
        if now.categories != was.categories {
            set("categories", json!(now.categories));
        }
        if now.alarms != was.alarms {
            // One is all there is: the last to come.
            let last = now.alarms.iter().min();
            set("isReminderOn", json!(last.is_some()));
            if let Some(minutes) = last {
                set("reminderMinutesBeforeStart", json!((*minutes).max(0)));
            }
        }
        if now.guests != was.guests {
            set("attendees", guests(raw, &now.guests));
        }
        let moved = now.start != was.start || now.end != was.end;
        if moved {
            body.extend(self.times(object, now)?);
        } else if now.rule != was.rule {
            body.insert("recurrence".into(), self.repeats(object, now)?);
        }
        Ok(body)
    }

    /// When a draft is, and how it repeats.
    fn times(&self, object: &Object, draft: &Draft) -> Result<Map<String, Value>, Failure> {
        let mut body = Map::new();
        body.insert("start".into(), self.time(object, &draft.start));
        body.insert("end".into(), self.time(object, &draft.end));
        body.insert("isAllDay".into(), json!(draft.start.is_day()));
        if draft.rule.is_some() {
            body.insert("recurrence".into(), self.repeats(object, draft)?);
        }
        Ok(body)
    }

    fn time(&self, object: &Object, when: &When) -> Value {
        let (at, zone) = self.clock(object, when);
        json!({ "dateTime": at.strftime("%Y-%m-%dT%H:%M:%S").to_string(), "timeZone": zone })
    }

    /// A time with its zone by Windows' name for it, or in UTC where there is none.
    fn clock(&self, object: &Object, when: &When) -> (DateTime, String) {
        let zone = object.zones().of(when, &self.here);
        match windows(&zone, when.civil().year()) {
            Some(name) => (when.civil(), name),
            None if when.is_day() => (when.civil(), "UTC".into()),
            None => {
                let at = when.moment(object.zones(), &self.here);
                (TimeZone::UTC.to_datetime(at), "UTC".into())
            }
        }
    }

    fn repeats(&self, object: &Object, draft: &Draft) -> Result<Value, Failure> {
        let Some(rule) = &draft.rule else {
            return Ok(Value::Null);
        };
        let rule = Rule::read(rule).ok_or(Failure::Repeat)?;
        let (start, zone) = self.clock(object, &draft.start);
        let pattern = pattern(&rule, start.date()).ok_or(Failure::Repeat)?;
        let mut range = json!({
            "startDate": start.date().to_string(),
            "recurrenceTimeZone": zone,
        });
        match &rule.until {
            Until::Forever => range["type"] = json!("noEnd"),
            Until::Count(n) => {
                range["type"] = json!("numbered");
                range["numberOfOccurrences"] = json!(n);
            }
            Until::When(until) => {
                let last = match until {
                    When::Day(day) => *day,
                    _ if draft.start.is_day() => until.civil().date(),
                    at => {
                        // On the event's own clock; earlier in the day than the event is,
                        // the day is not in it.
                        let zone = object.zones().of(&draft.start, &self.here);
                        let at = zone.to_datetime(at.moment(object.zones(), &self.here));
                        let whole = at.time() >= draft.start.civil().time();
                        let day = at.date();
                        if whole {
                            day
                        } else {
                            day.yesterday().unwrap_or(day)
                        }
                    }
                };
                range["type"] = json!("endDate");
                range["endDate"] = json!(last.max(start.date()).to_string());
            }
        }
        Ok(json!({ "pattern": pattern, "range": range }))
    }

    /// The notes, with a link of its own as their last line: an event has no other place for
    /// one. Those of an online meeting have how to join it at their end, and the meeting
    /// goes with it.
    fn notes(
        &self,
        calendar: &str,
        raw: &Value,
        was: &Draft,
        now: &Draft,
    ) -> Result<Value, Failure> {
        let mut notes = now.notes.trim_end().to_string();
        let link = now.link.trim();
        if !link.is_empty() && link != was.link.trim() && !notes.contains(link) {
            if !notes.is_empty() {
                notes.push_str("\n\n");
            }
            notes.push_str(link);
        }
        let joins = (raw["isOnlineMeeting"] == true)
            .then(|| notes.find(RULER))
            .flatten();
        let Some(end) = joins else {
            return Ok(json!({ "contentType": "text", "content": notes }));
        };
        // As it is there, which the text is not.
        let id = raw["id"].as_str().unwrap_or_default();
        let at = format!("{}?$select=body", under(calendar, &["events", id]));
        let whole = said(&self.call("GET", &at, None, "html")?)?;
        let html = whole["body"]["content"].as_str().unwrap_or_default();
        let Some(from) = html.find(RULER) else {
            return Ok(json!({ "contentType": "text", "content": notes }));
        };
        let own = notes[..end]
            .trim_end()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace("\r\n", "\n")
            .replace('\n', "<br>");
        Ok(json!({
            "contentType": "html",
            "content": format!("<html><body>{own}<br><br>{}", &html[from..]),
        }))
    }
}

// ----------------------------------------------------------------------- what is read

/// The line Teams puts before and after how to join a meeting, in its notes.
const RULER: &str = "____________________";

/// An event of Graph's as iCalendar, with its occurrences changed apart from it.
fn read(event: &Value, mine: &[String]) -> Option<String> {
    let uid = uid(event["iCalUId"].as_str().or(event["id"].as_str())?);
    let zone = zone_of(event);
    let mut root = envelope();
    root.children.push(component(event, &uid, &zone, mine)?);
    let apart = event["exceptionOccurrences"].as_array();
    for own in apart.into_iter().flatten() {
        let Some(id) = original(own, event["isAllDay"] == true, &zone) else {
            continue;
        };
        if let Some(mut component) = component(own, &uid, &zone, mine) {
            component.drop("RRULE");
            component.set(id.write("RECURRENCE-ID"));
            root.children.push(component);
        }
    }
    let mut object = Object::of(root).ok()?;
    let changed = event["lastModifiedDateTime"].as_str();
    let changed = changed.and_then(|t| t.parse().ok());
    object.settle(changed.unwrap_or(Timestamp::UNIX_EPOCH));
    Some(object.write())
}

fn component(
    event: &Value,
    uid: &str,
    zone: &Option<TimeZone>,
    mine: &[String],
) -> Option<Component> {
    let mut out = Component::new("VEVENT");
    out.props.push(Prop::new("UID", uid));
    let days = event["isAllDay"] == true;
    let start = when(&event["start"], days, zone)?;
    let end = when(&event["end"], days, zone)?;
    out.set(start.write("DTSTART"));
    out.set(end.write("DTEND"));
    for (name, value) in [
        ("SUMMARY", &event["subject"]),
        ("LOCATION", &event["location"]["displayName"]),
        ("DESCRIPTION", &event["body"]["content"]),
    ] {
        if let Some(text) = text(value) {
            out.set_text(name, &text.replace("\r\n", "\n"));
        }
    }
    if let Some(link) = text(&event["onlineMeeting"]["joinUrl"]) {
        out.set(Prop::new("URL", link));
    }
    if event["isCancelled"] == true {
        out.set(Prop::new("STATUS", "CANCELLED"));
    }
    if event["showAs"] == "free" {
        out.set(Prop::new("TRANSP", "TRANSPARENT"));
    }
    match event["sensitivity"].as_str() {
        Some("private" | "personal") => out.set(Prop::new("CLASS", "PRIVATE")),
        Some("confidential") => out.set(Prop::new("CLASS", "CONFIDENTIAL")),
        _ => {}
    }
    for category in event["categories"].as_array().into_iter().flatten() {
        if let Some(category) = text(category) {
            out.props.push(Prop::of_text("CATEGORIES", &category));
        }
    }
    people(event, mine, &mut out);
    if let Some(rule) = rule(&event["recurrence"], &start, zone) {
        out.set(Prop::new("RRULE", rule.write()));
        let taken = event["cancelledOccurrences"].as_array();
        for id in taken.into_iter().flatten().filter_map(Value::as_str) {
            // "OID.<the series' id>.2026-12-24"
            let day = id.rsplit('.').next().and_then(|d| d.parse::<Date>().ok());
            if let Some(day) = day {
                let at = day.to_datetime(start.civil().time());
                out.props.push(start.at(at).write("EXDATE"));
            }
        }
    }
    if event["isReminderOn"] == true
        && let Some(minutes) = event["reminderMinutesBeforeStart"].as_i64()
    {
        let mut alarm = Component::new("VALARM");
        alarm.set(Prop::new("ACTION", "DISPLAY"));
        alarm.set(Prop::new("TRIGGER", trigger(minutes)));
        alarm.set(Prop::new("DESCRIPTION", "Reminder"));
        out.children.push(alarm);
    }
    Some(out)
}

/// Who invites and who is invited. An event of the user's own has nobody.
fn people(event: &Value, mine: &[String], out: &mut Component) {
    let person = |value: &Value| {
        let value = &value["emailAddress"];
        let email = text(&value["address"])?;
        Some(Person {
            name: text(&value["name"]).filter(|n| !n.eq_ignore_ascii_case(&email)),
            email,
        })
    };
    let guests: Vec<&Value> = event["attendees"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let own = event["isOrganizer"] == true;
    if guests.is_empty() && own {
        return;
    }
    let organizer = person(&event["organizer"]);
    if let Some(organizer) = &organizer {
        out.props.push(organizer.write("ORGANIZER"));
    }
    let is_me = |p: &Person| mine.iter().any(|m| p.is(m));
    let mine_said = event["responseStatus"]["response"].as_str();
    let mut asked = own;
    for guest in guests {
        let Some(who) = person(guest) else {
            continue;
        };
        let mut said = guest["status"]["response"].as_str();
        if is_me(&who) && !own {
            asked = true;
            said = mine_said;
        }
        let kind = guest["type"].as_str().unwrap_or("required");
        let role = if kind == "optional" {
            "OPT-PARTICIPANT"
        } else {
            "REQ-PARTICIPANT"
        };
        let prop = who.write("ATTENDEE").with("ROLE", role);
        let prop = if kind == "resource" {
            prop.with("CUTYPE", "RESOURCE")
        } else {
            prop
        };
        out.props
            .push(prop.with("PARTSTAT", answered(said).written()));
    }
    // Invited by another address of theirs, or as one of a group.
    let answers = !matches!(mine_said, None | Some("none" | "organizer"));
    if !asked
        && answers
        && let Some(email) = mine.first()
    {
        let me = Person {
            name: None,
            email: email.clone(),
        };
        out.props.push(
            me.write("ATTENDEE")
                .with("ROLE", "REQ-PARTICIPANT")
                .with("PARTSTAT", answered(mine_said).written()),
        );
    }
}

fn answered(said: Option<&str>) -> Answer {
    match said {
        Some("accepted" | "organizer") => Answer::Yes,
        Some("tentativelyAccepted") => Answer::Maybe,
        Some("declined") => Answer::No,
        _ => Answer::None,
    }
}

/// Everyone invited, as Graph has those it knows: rooms and all that is theirs stay.
fn guests(raw: &Value, now: &[Person]) -> Value {
    let there: Vec<&Value> = raw["attendees"].as_array().into_iter().flatten().collect();
    let email = |v: &Value| text(&v["emailAddress"]["address"]).unwrap_or_default();
    let mut all: Vec<Value> = there
        .iter()
        .filter(|g| g["type"] == "resource" || now.iter().any(|p| p.is(&email(g))))
        .map(|g| json!({ "emailAddress": g["emailAddress"], "type": g["type"] }))
        .collect();
    for person in now {
        if !there.iter().any(|g| person.is(&email(g))) {
            all.push(json!({
                "emailAddress": { "address": person.email, "name": person.shown() },
                "type": "required",
            }));
        }
    }
    Value::Array(all)
}

fn text(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn is_series(event: &Value) -> bool {
    event["type"] == "seriesMaster"
}

/// The zone an event was made in; `None` where it is one nobody knows.
fn zone_of(event: &Value) -> Option<TimeZone> {
    let range = &event["recurrence"]["range"];
    [
        &event["originalStartTimeZone"],
        &range["recurrenceTimeZone"],
    ]
    .into_iter()
    .find_map(|name| known(name.as_str()?))
}

/// A time as Graph gives it (in UTC, as nothing else was asked for), on the event's own
/// clock. A day is a midnight, whatever the zone.
fn when(value: &Value, day: bool, zone: &Option<TimeZone>) -> Option<When> {
    let at: DateTime = value["dateTime"].as_str()?.parse().ok()?;
    let theirs = value["timeZone"].as_str().and_then(known);
    let theirs = theirs.unwrap_or(TimeZone::UTC);
    Some(on_clock(at, &theirs, day, zone))
}

fn on_clock(at: DateTime, theirs: &TimeZone, day: bool, zone: &Option<TimeZone>) -> When {
    let own = |zone: &TimeZone| zone.to_datetime(crate::time::moment(at, theirs));
    if day {
        let midnight = at.time() == jiff::civil::Time::midnight();
        let at = match zone {
            Some(zone) if !midnight => own(zone),
            _ => at,
        };
        return When::Day(at.date());
    }
    match zone.as_ref().and_then(|z| Some((z, z.iana_name()?))) {
        Some((zone, name)) if name != "UTC" => When::At(own(zone), Zone::Named(name.into())),
        _ => When::At(own(&TimeZone::UTC), Zone::Utc),
    }
}

/// When an occurrence was to be, by its series.
fn original(own: &Value, day: bool, zone: &Option<TimeZone>) -> Option<When> {
    let at: Timestamp = own["originalStart"].as_str()?.parse().ok()?;
    let at = TimeZone::UTC.to_datetime(at);
    Some(on_clock(at, &TimeZone::UTC, day, zone))
}

/// Whether Graph's occurrence `own` is the one its series has at `at`, named `id`.
fn is_at(own: &Value, id: &When, at: Timestamp) -> bool {
    let said = own["originalStart"].as_str();
    let said = said.and_then(|t| t.parse::<Timestamp>().ok()).or_else(|| {
        let start: DateTime = own["start"]["dateTime"].as_str()?.parse().ok()?;
        Some(crate::time::moment(start, &TimeZone::UTC))
    });
    let Some(said) = said else {
        return false;
    };
    match id {
        When::Day(day) => {
            let there = TimeZone::UTC.to_datetime(said);
            there.date() == *day || at == said
        }
        When::At(..) => at == said,
    }
}

/// The occurrence of the series `now` that was changed apart from it at `id`.
fn exception<'a>(now: &'a Value, object: &Object, id: &When, here: &TimeZone) -> Option<&'a Value> {
    let (days, zone) = (now["isAllDay"] == true, zone_of(now));
    let all = now["exceptionOccurrences"].as_array()?;
    all.iter()
        .find(|own| original(own, days, &zone).is_some_and(|own| object.same(&own, id, here)))
}

const DAYS: [(&str, Weekday); 7] = [
    ("sunday", Weekday::Sunday),
    ("monday", Weekday::Monday),
    ("tuesday", Weekday::Tuesday),
    ("wednesday", Weekday::Wednesday),
    ("thursday", Weekday::Thursday),
    ("friday", Weekday::Friday),
    ("saturday", Weekday::Saturday),
];
const WHICH: [(&str, i16); 5] = [
    ("first", 1),
    ("second", 2),
    ("third", 3),
    ("fourth", 4),
    ("last", -1),
];

fn day_named(name: &str) -> Option<Weekday> {
    let found = DAYS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
    found.map(|(_, day)| *day)
}

fn name_of(day: Weekday) -> &'static str {
    let found = DAYS.iter().find(|(_, d)| *d == day);
    found.map_or("sunday", |(name, _)| name)
}

/// The day of the month `day`: in a month without it, the last, as Outlook has it.
fn month_day(rule: &mut Rule, day: i8, start: Date) {
    match day {
        31 => rule.by_month_day = vec![-1],
        29 | 30 => {
            rule.by_month_day = (28..=day).collect();
            rule.by_set = vec![-1];
        }
        day if day == start.day() => {}
        day => rule.by_month_day = vec![day],
    }
}

/// How an event repeats, out of Graph's pattern and range. What goes without saying of one
/// that starts at `start` is not said, as in the rules the editor makes.
fn rule(value: &Value, start: &When, zone: &Option<TimeZone>) -> Option<Rule> {
    let (pattern, range) = (&value["pattern"], &value["range"]);
    let interval = pattern["interval"].as_u64().unwrap_or(1).max(1) as u32;
    let number = |name: &str| pattern[name].as_i64().and_then(|n| i8::try_from(n).ok());
    let first = start.civil().date();
    let days: Vec<Weekday> = pattern["daysOfWeek"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| day_named(d.as_str()?))
        .collect();
    let which = pattern["index"].as_str().unwrap_or("first");
    let which = WHICH.iter().find(|(name, _)| *name == which)?.1;
    // "The first weekday" is the first of five; "the second Tuesday" is of one.
    let relative = |rule: &mut Rule| match days.as_slice() {
        [day] => rule.by_day = vec![(which, *day)],
        days => {
            rule.by_day = days.iter().map(|d| (0, *d)).collect();
            rule.by_set = vec![which];
        }
    };
    let rule = match pattern["type"].as_str()? {
        "daily" => Rule::every(Freq::Daily, interval),
        "weekly" => {
            let mut rule = Rule::every(Freq::Weekly, interval);
            let start = first.weekday();
            if days != [start] {
                rule.by_day = days.iter().map(|d| (0, *d)).collect();
                rule.by_day.sort_by_key(|(_, d)| d.to_monday_zero_offset());
            }
            // It says nothing where every week counts.
            if interval > 1 {
                let week = pattern["firstDayOfWeek"].as_str().and_then(day_named);
                rule.week_start = week.unwrap_or(Weekday::Sunday);
            }
            rule
        }
        "absoluteMonthly" => {
            let mut rule = Rule::every(Freq::Monthly, interval);
            month_day(&mut rule, number("dayOfMonth")?, first);
            rule
        }
        "relativeMonthly" => {
            let mut rule = Rule::every(Freq::Monthly, interval);
            relative(&mut rule);
            rule
        }
        kind @ ("absoluteYearly" | "relativeYearly") => {
            let mut rule = Rule::every(Freq::Yearly, interval);
            let month = number("month").unwrap_or(first.month());
            if kind == "relativeYearly" {
                relative(&mut rule);
                rule.by_month = vec![month];
                return with_end(rule, range, start, zone);
            }
            let day = number("dayOfMonth")?;
            if (month, day) != (first.month(), first.day()) {
                rule.by_month = vec![month];
                rule.by_month_day = vec![day];
            }
            // 29 February is the 28th in most years.
            if (month, day) == (2, 29) {
                rule.by_month = vec![2];
                rule.by_month_day = vec![-1];
            }
            rule
        }
        _ => return None,
    };
    with_end(rule, range, start, zone)
}

fn with_end(mut rule: Rule, range: &Value, start: &When, zone: &Option<TimeZone>) -> Option<Rule> {
    match range["type"].as_str() {
        Some("numbered") => {
            let count = range["numberOfOccurrences"].as_u64().filter(|n| *n > 0)?;
            rule.until = Until::Count(count.min(u64::from(u32::MAX)) as u32);
        }
        Some("endDate") => {
            let last: Date = range["endDate"].as_str()?.parse().ok()?;
            rule.until = Until::When(match start {
                When::Day(_) => When::Day(last),
                When::At(..) => {
                    // The last moment of that day where the event is.
                    let zone = zone.clone().unwrap_or(TimeZone::UTC);
                    let end = crate::time::moment(last.at(23, 59, 59, 0), &zone);
                    When::At(TimeZone::UTC.to_datetime(end), Zone::Utc)
                }
            });
        }
        _ => {}
    }
    Some(rule)
}

/// Graph's pattern for a rule; `None` where it has none.
fn pattern(rule: &Rule, start: Date) -> Option<Value> {
    let odd = !rule.by_year_day.is_empty()
        || !rule.by_week.is_empty()
        || !rule.by_hour.is_empty()
        || !rule.by_minute.is_empty()
        || !rule.by_second.is_empty();
    if odd {
        return None;
    }
    let names = |days: &[(i16, Weekday)]| -> Vec<&str> {
        days.iter().map(|(_, day)| name_of(*day)).collect()
    };
    let plain = rule.by_day.iter().all(|(nth, _)| *nth == 0);
    let weekly = |days: &[(i16, Weekday)]| {
        let own = [(0, start.weekday())];
        let days = if days.is_empty() { &own } else { days };
        json!({
            "type": "weekly",
            "interval": rule.interval,
            "daysOfWeek": names(days),
            "firstDayOfWeek": name_of(rule.week_start),
        })
    };
    // Which of the month's days: "the 15th", or "the second Tuesday".
    let day = || -> Option<(bool, Value)> {
        let which = |n: i16| WHICH.iter().find(|(_, i)| *i == n).map(|(name, _)| *name);
        let absolute = |day: i8| Some((true, json!({ "dayOfMonth": day })));
        let relative = |days: &[(i16, Weekday)], n: i16| {
            Some((
                false,
                json!({ "daysOfWeek": names(days), "index": which(n)? }),
            ))
        };
        match (
            rule.by_day.as_slice(),
            rule.by_month_day.as_slice(),
            rule.by_set.as_slice(),
        ) {
            ([], [], []) => absolute(start.day()),
            ([], [-1], []) => absolute(31),
            ([], [day], []) if *day > 0 => absolute(*day),
            ([], [28, .., last], [-1]) if rule.by_month_day.len() as i8 == last - 27 => {
                absolute(*last)
            }
            (all @ [(nth, _)], [], []) if *nth != 0 => relative(all, *nth),
            (all, [], [which]) if plain && !all.is_empty() => relative(all, *which),
            _ => None,
        }
    };
    let bare = rule.by_month.is_empty() && rule.by_month_day.is_empty() && rule.by_set.is_empty();
    Some(match rule.freq {
        Freq::Daily if bare && rule.by_day.is_empty() => {
            json!({ "type": "daily", "interval": rule.interval })
        }
        // Every day that is one of these.
        Freq::Daily if bare && plain && rule.interval == 1 => weekly(&rule.by_day),
        Freq::Weekly if bare && plain => weekly(&rule.by_day),
        Freq::Monthly if bare && plain && !rule.by_day.is_empty() && rule.interval == 1 => {
            weekly(&rule.by_day)
        }
        Freq::Monthly if rule.by_month.is_empty() => {
            let (absolute, mut pattern) = day()?;
            let kind = if absolute {
                "absoluteMonthly"
            } else {
                "relativeMonthly"
            };
            pattern["type"] = json!(kind);
            pattern["interval"] = json!(rule.interval);
            pattern
        }
        Freq::Yearly => {
            let month = match rule.by_month.as_slice() {
                [] if rule.by_day.is_empty() => start.month(),
                [month] => *month,
                _ => return None,
            };
            let (absolute, mut pattern) = day()?;
            // The last of February is written as its 29th.
            if absolute && month == 2 && pattern["dayOfMonth"].as_i64() > Some(29) {
                pattern["dayOfMonth"] = json!(29);
            }
            let kind = if absolute {
                "absoluteYearly"
            } else {
                "relativeYearly"
            };
            pattern["type"] = json!(kind);
            pattern["interval"] = json!(rule.interval);
            pattern["month"] = json!(month);
            pattern
        }
        _ => return None,
    })
}

/// The colours Outlook has names for, where a calendar has no other.
fn color(calendar: &Value) -> Option<u32> {
    let own = calendar["hexColor"].as_str().unwrap_or_default();
    let own = own.trim_start_matches('#');
    if own.len() == 6
        && let Ok(color) = u32::from_str_radix(own, 16)
    {
        return Some(color);
    }
    Some(match calendar["color"].as_str()? {
        "lightBlue" => 0x2f9bff,
        "lightGreen" => 0x5a8f29,
        "lightOrange" => 0xe0862b,
        "lightGray" => 0x7a8290,
        "lightYellow" => 0xc9a227,
        "lightTeal" => 0x1fa88a,
        "lightPink" => 0xd95c9e,
        "lightBrown" => 0x8a7a5c,
        "lightRed" => 0xd9566a,
        "maxColor" => 0x7c5cff,
        _ => return None,
    })
}

/// The UID an invitation's email has. Exchange packs those of other calendars into its own.
fn uid(own: &str) -> String {
    const PACKED: &[u8] = b"vCal-Uid\x01\0\0\0";
    let bytes: Option<Vec<u8>> = own
        .as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect();
    let bytes = bytes.unwrap_or_default();
    let packed = bytes
        .get(40..)
        .and_then(|data| data.strip_prefix(PACKED))
        .and_then(|data| data.split(|b| *b == 0).next())
        .and_then(|data| std::str::from_utf8(data).ok())
        .filter(|uid| !uid.is_empty());
    packed.unwrap_or(own).to_string()
}

// ------------------------------------------------------------------------- addresses

/// `text` as one step of an address.
fn piece(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~=".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn place(steps: &[&str]) -> String {
    under(SERVER.trim_end_matches('/'), steps)
}

fn under(at: &str, steps: &[&str]) -> String {
    steps
        .iter()
        .fold(at.to_string(), |at, step| format!("{at}/{}", piece(step)))
}

/// The answer, or why there is none.
fn said(response: &Response) -> Result<Value, Failure> {
    if !(200..300).contains(&response.status) {
        return Err(failure(response));
    }
    if response.body.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&response.body).map_err(|_| Failure::NoCalendars)
}

fn failure(response: &Response) -> Failure {
    match response.status {
        401 => Failure::SignIn,
        404 | 410 => Failure::Gone,
        409 | 412 => Failure::Changed,
        408 | 423 | 425 | 429 | 500..=599 if response.status != 501 => {
            Failure::Later(response.status)
        }
        status => {
            let body: Value = serde_json::from_slice(&response.body).unwrap_or_default();
            let words: String = text(&body["error"]["message"])
                .or_else(|| text(&body["error"]["code"]))
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect();
            Failure::Refused(status, words)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Book, Key, Refused};
    use crate::fake_graph::{FakeGraph, State, TOKEN, WORK};
    use crate::object::Scope;
    use jiff::civil::{date, datetime};
    use std::sync::MutexGuard;

    fn here() -> TimeZone {
        TimeZone::get("America/New_York").unwrap()
    }

    fn now() -> Timestamp {
        "2026-12-01T12:00:00Z".parse().unwrap()
    }

    fn at(day: i8, hour: i8) -> When {
        let zone = Zone::Named("America/New_York".into());
        When::At(datetime(2026, 12, day, hour, 0, 0, 0), zone)
    }

    fn draft(title: &str, day: i8) -> Draft {
        Draft {
            title: title.into(),
            ..Draft::new(at(day, 10), at(day, 11))
        }
    }

    fn person(email: &str) -> Person {
        Person {
            name: None,
            email: email.into(),
        }
    }

    /// A book with a Microsoft account, and Graph.
    struct Desk {
        graph: Arc<FakeGraph>,
        book: Book,
        source: String,
    }

    impl Desk {
        fn new() -> Self {
            let graph = Arc::new(FakeGraph::default());
            let token = Auth::Token(TOKEN.into());
            let account = Graph::new(graph.clone(), token, Vec::new(), here())
                .account()
                .unwrap();
            assert_eq!(account.name, "Ann Ames");
            assert_eq!(
                account.emails,
                ["ann@example.com", "ann.ames@corp.example.com"]
            );
            let mut book = Book::default();
            let (source, _) = book.add_microsoft(&account, None);
            assert_eq!(book.add_microsoft(&account, None).0, source);
            let mut desk = Desk {
                graph,
                book,
                source,
            };
            assert_eq!(desk.sync(), []);
            desk
        }

        fn state(&self) -> MutexGuard<'_, State> {
            self.graph.state.lock().unwrap()
        }

        fn run(&mut self) -> (Option<Failure>, Vec<Refused>) {
            let job = self.book.job(&self.source, &here()).unwrap();
            let report = job.run(self.graph.clone(), Auth::Token(TOKEN.into()));
            let failure = report.failure.clone();
            (failure, self.book.take(report, &here()).1)
        }

        fn sync(&mut self) -> Vec<Refused> {
            let (failure, refused) = self.run();
            assert_eq!(failure, None);
            refused
        }

        fn work(&self) -> String {
            let mut all = self.book.calendars().iter();
            all.find(|c| c.url == WORK).unwrap().id.clone()
        }

        fn add(&mut self, draft: &Draft) -> Key {
            let uid = format!("uid-{}", draft.title);
            let work = self.work();
            let added = self.book.add(&work, draft, &uid, now(), &here());
            added.unwrap().0
        }

        /// What shows from December to March: day, hour and title.
        fn shows(&self) -> Vec<String> {
            let to = "2027-03-01T00:00:00Z".parse().unwrap();
            self.book
                .between("2026-12-01T00:00:00Z".parse().unwrap(), to, &here())
                .iter()
                .map(|s| {
                    let title = &s.at.event.title;
                    match s.at.days {
                        Some((first, after)) => format!("{first}/{after} {title}"),
                        None => {
                            let at = here().to_datetime(s.at.start);
                            format!("{} {title}", at.strftime("%m-%d %H:%M"))
                        }
                    }
                })
                .collect()
        }

        fn edit(&mut self, key: &Key, id: Option<When>, scope: Scope, f: impl Fn(&mut Draft)) {
            let object = self.book.object(key).unwrap();
            let far = "2028-01-01T00:00:00Z".parse().unwrap();
            let all = object.occurrences(Timestamp::MIN, far, &here());
            let of = |o: &&crate::object::Occurrence| match (&o.id, &id) {
                (Some(own), Some(id)) => object.same(own, id, &here()),
                _ => true,
            };
            let was = all.iter().find(of).unwrap().draft();
            let mut then = was.clone();
            f(&mut then);
            let change = Change::Edit {
                id,
                scope,
                was: was.into(),
                now: then.into(),
                me: Some(person("ann@example.com")),
            };
            self.book
                .change(key, change, "uid-rest", now(), &here())
                .unwrap();
        }

        fn remove(&mut self, key: &Key, id: Option<When>, scope: Scope) {
            let change = Change::Remove { id, scope };
            self.book.change(key, change, "x", now(), &here()).unwrap();
        }

        /// What shows is what the server has: read anew, it shows the same.
        fn agrees(&mut self) {
            let shown = self.shows();
            assert_eq!(self.sync(), []);
            assert_eq!(self.shows(), shown);
            let mut fresh = Desk {
                graph: self.graph.clone(),
                book: Book::default(),
                source: String::new(),
            };
            let account = Account {
                name: String::new(),
                emails: vec!["ann@example.com".into()],
            };
            fresh.source = fresh.book.add_microsoft(&account, None).0;
            fresh.sync();
            assert_eq!(fresh.shows(), shown);
        }
    }

    #[test]
    fn calendars_and_what_others_put_in_them() {
        let mut desk = Desk::new();
        let calendars = desk.book.calendars();
        let of = |c: &Calendar| (c.name.clone(), c.color, c.writable);
        assert_eq!(
            calendars.iter().map(of).collect::<Vec<_>>(),
            [
                ("Calendar".to_string(), 0x5a8f29, true),
                ("Birthdays".to_string(), crate::book::COLORS[0], false),
            ]
        );
        desk.state().put("AQ1", json!({ "subject": "Lunch" }));
        desk.state().put(
            "AQ2",
            json!({
                "subject": "Away",
                "isAllDay": true,
                "start": { "dateTime": "2026-12-24T00:00:00.0000000", "timeZone": "UTC" },
                "end": { "dateTime": "2026-12-27T00:00:00.0000000", "timeZone": "UTC" },
                "originalStartTimeZone": "Tokyo Standard Time",
            }),
        );
        desk.sync();
        assert_eq!(
            desk.shows(),
            ["2026-12-24/2026-12-27 Away", "12-03 10:00 Lunch"]
        );
        // Nothing new: only the calendars are asked for, and how they are.
        desk.state().asked.clear();
        desk.sync();
        assert_eq!(
            std::mem::take(&mut desk.state().asked),
            [
                "GET me/calendars",
                "GET me/calendars/AQbirthdays=/events",
                "GET me/calendars/AQwork=/events",
            ]
        );
        desk.state().put("AQ1", json!({ "subject": "Brunch" }));
        desk.state().events.remove("AQ2");
        desk.sync();
        assert_eq!(desk.shows(), ["12-03 10:00 Brunch"]);
        // Two hundred at once, in pages of fifty, then one at a time when asked too much.
        for n in 0..200 {
            let title = json!({ "subject": format!("E{n}") });
            desk.state().put(&format!("AR{n}"), title);
        }
        desk.state().page = 50;
        desk.state().busy = 3;
        desk.state().asked.clear();
        desk.sync();
        assert_eq!(desk.shows().len(), 201);
        assert!(desk.state().asked.len() < 20, "{:?}", desk.state().asked);
    }

    #[test]
    fn an_event_made_here_is_changed_and_taken_away_there() {
        let mut desk = Desk::new();
        let key = desk.add(&Draft {
            place: "Room 4".into(),
            notes: "Bring it".into(),
            link: "https://example.com/plan".into(),
            alarms: vec![30],
            free: true,
            privacy: Privacy::Private,
            categories: vec!["Red".into()],
            guests: vec![person("bob@example.com")],
            ..draft("Plan", 3)
        });
        assert_eq!(desk.sync(), []);
        {
            let mut state = desk.state();
            let sent = state.sent.remove(0);
            assert_eq!(sent["start"]["timeZone"], "Eastern Standard Time");
            assert_eq!(sent["start"]["dateTime"], "2026-12-03T10:00:00");
            assert_eq!(
                sent["body"]["content"],
                "Bring it\n\nhttps://example.com/plan"
            );
            assert_eq!(sent["location"]["displayName"], "Room 4");
            assert_eq!(sent["showAs"], "free");
            assert_eq!(sent["sensitivity"], "private");
            assert_eq!(sent["isReminderOn"], true);
            assert_eq!(sent["reminderMinutesBeforeStart"], 30);
            assert_eq!(state.mailed, ["invited bob@example.com"]);
        }
        // It has another address there; the screen still finds it by the one it had.
        assert!(!desk.book.waits(&key));
        assert_ne!(desk.book.now_at(&key), &key);
        let event = desk
            .book
            .object(&key)
            .unwrap()
            .events()
            .next()
            .unwrap()
            .clone();
        assert_eq!(event.title, "Plan");
        assert_eq!(event.guests.len(), 1);
        assert_eq!(event.alarms, [30]);
        assert!(event.free && event.privacy == Privacy::Private);
        assert_eq!(event.categories, ["Red"]);
        desk.agrees();
        // Only what changed is sent, and nobody is asked again.
        desk.state().sent.clear();
        desk.state().mailed.clear();
        desk.edit(&key, None, Scope::All, |d| d.title = "Plan B".into());
        assert_eq!(desk.sync(), []);
        assert_eq!(desk.state().sent, [json!({ "subject": "Plan B" })]);
        assert_eq!(desk.state().mailed.len(), 0);
        desk.edit(&key, None, Scope::All, |d| {
            d.start = When::Day(date(2026, 12, 5));
            d.end = When::Day(date(2026, 12, 6));
            d.alarms.clear();
        });
        assert_eq!(desk.sync(), []);
        assert_eq!(desk.shows(), ["2026-12-05/2026-12-06 Plan B"]);
        desk.agrees();
        desk.remove(&key, None, Scope::All);
        assert_eq!(desk.sync(), []);
        assert!(desk.state().events.is_empty());
        assert_eq!(desk.shows().len(), 0);
    }

    #[test]
    fn a_change_waits_for_the_network_and_is_made_once() {
        let mut desk = Desk::new();
        desk.state().offline = true;
        let key = desk.add(&draft("Plan", 3));
        desk.edit(&key, None, Scope::All, |d| d.place = "Here".into());
        assert!(matches!(desk.run(), (Some(Failure::Offline(_)), _)));
        assert_eq!(desk.shows(), ["12-03 10:00 Plan"]);
        // The answer to making it is lost: made, but not known here.
        desk.state().offline = false;
        desk.state().lose_answer = true;
        assert!(matches!(desk.run(), (Some(Failure::Offline(_)), _)));
        assert_eq!(desk.state().events.len(), 1);
        assert_eq!(desk.sync(), []);
        assert_eq!(desk.state().events.len(), 1);
        assert_eq!(desk.shows(), ["12-03 10:00 Plan"]);
        let event = desk.state().events.values().next().unwrap().1.clone();
        assert_eq!(event["location"]["displayName"], "Here");
        desk.agrees();
        // Changed there and here: both stay.
        let id = desk.book.now_at(&key).href.clone();
        let mut theirs = event;
        theirs["subject"] = json!("Theirs");
        desk.state().put(&id, theirs);
        desk.edit(&key, None, Scope::All, |d| d.place = "There".into());
        assert_eq!(desk.sync(), []);
        let event = desk.state().events[&id].1.clone();
        assert_eq!(
            (&event["subject"], &event["location"]["displayName"]),
            (&json!("Theirs"), &json!("There"))
        );
        // Taken away there in the meantime.
        desk.state().events.clear();
        desk.edit(&key, None, Scope::All, |d| d.title = "Mine".into());
        let refused = desk.sync();
        assert_eq!(refused[0].why, Failure::Gone);
        assert_eq!(desk.shows().len(), 0);
    }

    #[test]
    fn what_the_server_refuses_is_undone_and_said() {
        let mut desk = Desk::new();
        let key = desk.add(&draft("Plan", 3));
        desk.sync();
        desk.state().refuse = Some((403, "Access is denied.".into()));
        desk.edit(&key, None, Scope::All, |d| d.title = "Other".into());
        assert_eq!(desk.shows(), ["12-03 10:00 Other"]);
        let refused = desk.sync();
        assert_eq!(
            refused[0].why,
            Failure::Refused(403, "Access is denied.".into())
        );
        assert_eq!(desk.shows(), ["12-03 10:00 Plan"]);
        // A sign-in that ended keeps what waits.
        desk.state().refuse = None;
        desk.edit(&key, None, Scope::All, |d| d.title = "Other".into());
        let job = desk.book.job(&desk.source, &here()).unwrap();
        let report = job.run(desk.graph.clone(), Auth::Token("old".into()));
        assert_eq!(report.failure, Some(Failure::SignIn));
        desk.book.take(report, &here());
        assert_eq!(desk.shows(), ["12-03 10:00 Other"]);
        desk.agrees();
    }

    #[test]
    fn a_series_is_changed_one_by_one_from_one_on_and_whole() {
        let mut desk = Desk::new();
        let key = desk.add(&Draft {
            rule: Some("FREQ=WEEKLY;COUNT=5".into()),
            ..draft("Yoga", 1)
        });
        assert_eq!(desk.sync(), []);
        assert_eq!(desk.shows().len(), 5);
        desk.edit(&key, Some(at(8, 10)), Scope::One, |d| {
            d.start = at(8, 18);
            d.end = at(8, 19);
        });
        desk.remove(&key, Some(at(15, 10)), Scope::One);
        assert_eq!(desk.sync(), []);
        let now = [
            "12-01 10:00 Yoga",
            "12-08 18:00 Yoga",
            "12-22 10:00 Yoga",
            "12-29 10:00 Yoga",
        ];
        assert_eq!(desk.shows(), now);
        desk.agrees();
        // Changed again, by the series' day it was on.
        desk.edit(&key, Some(at(8, 10)), Scope::One, |d| {
            d.title = "Late".into()
        });
        desk.sync();
        assert_eq!(desk.shows()[1], "12-08 18:00 Late");
        desk.agrees();
        // The series an hour later: what was changed or left out apart from it stays so,
        // though Exchange starts it over.
        desk.edit(&key, Some(at(1, 10)), Scope::All, |d| {
            d.start = at(1, 11);
            d.end = at(1, 12);
        });
        assert_eq!(desk.sync(), []);
        let now = [
            "12-01 11:00 Yoga",
            "12-08 18:00 Late",
            "12-22 11:00 Yoga",
            "12-29 11:00 Yoga",
        ];
        assert_eq!(desk.shows(), now);
        desk.agrees();
        desk.edit(&key, Some(at(22, 11)), Scope::Following, |d| {
            d.title = "Pilates".into();
        });
        assert_eq!(desk.sync(), []);
        let now = [
            "12-01 11:00 Yoga",
            "12-08 18:00 Late",
            "12-22 11:00 Pilates",
            "12-29 11:00 Pilates",
        ];
        assert_eq!(desk.shows(), now);
        assert_eq!(desk.state().events.len(), 2);
        desk.agrees();
        desk.remove(&key, None, Scope::All);
        assert_eq!(desk.sync(), []);
        assert_eq!(desk.shows().len(), 2);
        desk.agrees();
    }

    #[test]
    fn a_series_of_whole_days_loses_one() {
        let mut desk = Desk::new();
        let key = desk.add(&Draft {
            rule: Some("FREQ=DAILY;UNTIL=20261206".into()),
            ..Draft {
                title: "Fair".into(),
                ..Draft::new(When::Day(date(2026, 12, 3)), When::Day(date(2026, 12, 4)))
            }
        });
        desk.remove(&key, Some(When::Day(date(2026, 12, 4))), Scope::One);
        desk.edit(&key, Some(When::Day(date(2026, 12, 5))), Scope::One, |d| {
            d.title = "Prizes".into()
        });
        assert_eq!(desk.sync(), []);
        let now = [
            "2026-12-03/2026-12-04 Fair",
            "2026-12-05/2026-12-06 Prizes",
            "2026-12-06/2026-12-07 Fair",
        ];
        assert_eq!(desk.shows(), now);
        desk.agrees();
    }

    #[test]
    fn invitations_are_answered_and_nobody_is_invited_twice() {
        let mut desk = Desk::new();
        let invited = json!({
            "subject": "Review",
            "iCalUId": "040000008200E00074C5B7101A82E00800000000000000000000000000000000000000001D0000007643616C2D55696401000000726576696577403132330000",
            "isOrganizer": false,
            "organizer": { "emailAddress": { "name": "Bob", "address": "bob@example.com" } },
            "responseStatus": { "response": "notResponded" },
            "attendees": [
                { "type": "required", "status": { "response": "none" },
                  "emailAddress": { "name": "Ann", "address": "Ann@example.com" } },
                { "type": "optional", "status": { "response": "declined" },
                  "emailAddress": { "name": "Cy", "address": "cy@example.com" } },
                { "type": "resource", "status": { "response": "accepted" },
                  "emailAddress": { "name": "Room 4", "address": "room4@example.com" } },
            ],
        });
        desk.state().put("AQ1", invited.clone());
        desk.sync();
        let mine = ["ann@example.com".to_string()];
        // It is known by the UID its email has.
        let key = desk.book.by_uid("review@123").unwrap();
        let event = desk
            .book
            .object(&key)
            .unwrap()
            .events()
            .next()
            .unwrap()
            .clone();
        assert_eq!(event.my_answer(&mine), Some(Answer::None));
        let guests: Vec<_> = event
            .guests
            .iter()
            .map(|g| (g.person.shown(), g.answer, g.optional))
            .collect();
        assert_eq!(
            guests,
            [("Ann", Answer::None, false), ("Cy", Answer::No, true)]
        );
        let say = |desk: &mut Desk, answer| {
            let change = Change::Answer {
                id: None,
                mine: mine.to_vec(),
                answer,
            };
            let key = desk.book.by_uid("review@123").unwrap();
            desk.book.change(&key, change, "x", now(), &here()).unwrap();
            assert_eq!(desk.sync(), []);
        };
        say(&mut desk, Answer::Maybe);
        let event = desk
            .book
            .object(&key)
            .unwrap()
            .events()
            .next()
            .unwrap()
            .clone();
        assert_eq!(event.my_answer(&mine), Some(Answer::Maybe));
        assert_eq!(
            desk.state().mailed,
            ["tentativelyAccept AQ1 to bob@example.com"]
        );
        // An answer nobody asked for is kept to oneself.
        let mut quiet = invited;
        quiet["responseRequested"] = json!(false);
        desk.state().put("AQ1", quiet);
        desk.sync();
        desk.state().mailed.clear();
        say(&mut desk, Answer::Yes);
        assert_eq!(desk.state().mailed.len(), 0);
        // Declined, it leaves the calendar.
        say(&mut desk, Answer::No);
        assert_eq!(desk.shows().len(), 0);
        // One out of an email, sent by someone else: put in as an event of one's own, the
        // others are not invited by it again.
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:party@456\r\n\
SUMMARY:Party\r\nDTSTART:20261205T200000Z\r\nDTEND:20261205T220000Z\r\n\
ORGANIZER:mailto:dee@example.com\r\nATTENDEE:mailto:ann@example.com\r\n\
ATTENDEE:mailto:cy@example.com\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let party = Object::read(ics.as_bytes()).unwrap();
        let work = desk.work();
        desk.book.add_object(&work, &party, None, &here()).unwrap();
        assert_eq!(desk.sync(), []);
        assert_eq!(desk.shows(), ["12-05 15:00 Party"]);
        assert_eq!(desk.state().mailed.len(), 0);
    }

    #[test]
    fn guests_added_keep_the_room_and_the_meeting_its_way_in() {
        let mut desk = Desk::new();
        let line = "_".repeat(80);
        let notes = format!(
            "<html><body>Agenda<br><div><span>{line}</span><br><a href=\"https://teams.microsoft.com/meet/1\">Join</a></div></body></html>"
        );
        desk.state().put(
            "AQ1",
            json!({
                "subject": "Sync",
                "isOnlineMeeting": true,
                "onlineMeeting": { "joinUrl": "https://teams.microsoft.com/meet/1" },
                "body": { "html": true, "content": notes },
                "attendees": [
                    { "type": "resource", "status": { "response": "accepted" },
                      "emailAddress": { "name": "Room 4", "address": "room4@example.com" } },
                ],
            }),
        );
        desk.sync();
        let key = desk.book.by_uid("uid-AQ1").unwrap();
        let event = desk
            .book
            .object(&key)
            .unwrap()
            .events()
            .next()
            .unwrap()
            .clone();
        assert_eq!(
            event.join().as_deref(),
            Some("https://teams.microsoft.com/meet/1")
        );
        assert!(event.notes.starts_with("Agenda\n___"), "{}", event.notes);
        desk.edit(&key, None, Scope::All, |d| {
            d.notes = d.notes.replace("Agenda", "Agenda & <more>");
            d.guests.push(person("bob@example.com"));
        });
        assert_eq!(desk.sync(), []);
        let sent = desk.state().sent.last().unwrap().clone();
        assert_eq!(
            sent["body"]["content"],
            format!(
                "<html><body>Agenda &amp; &lt;more&gt;<br><br>{line}</span><br><a href=\"https://teams.microsoft.com/meet/1\">Join</a></div></body></html>"
            )
        );
        let emails: Vec<_> = sent["attendees"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| (g["emailAddress"]["address"].clone(), g["type"].clone()))
            .collect();
        assert_eq!(
            emails,
            [
                (json!("room4@example.com"), json!("resource")),
                (json!("bob@example.com"), json!("required")),
            ]
        );
    }

    #[test]
    fn rules_go_there_and_come_back() {
        let start = date(2026, 12, 8); // A Tuesday, the second.
        for (written, back) in [
            ("FREQ=DAILY", "FREQ=DAILY"),
            ("FREQ=DAILY;INTERVAL=3", "FREQ=DAILY;INTERVAL=3"),
            ("FREQ=WEEKLY", "FREQ=WEEKLY"),
            ("FREQ=WEEKLY;BYDAY=TU", "FREQ=WEEKLY"),
            (
                "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,FR;WKST=SU",
                "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,FR;WKST=SU",
            ),
            (
                "FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR",
                "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
            ),
            ("FREQ=MONTHLY", "FREQ=MONTHLY"),
            ("FREQ=MONTHLY;BYMONTHDAY=15", "FREQ=MONTHLY;BYMONTHDAY=15"),
            ("FREQ=MONTHLY;BYMONTHDAY=-1", "FREQ=MONTHLY;BYMONTHDAY=-1"),
            ("FREQ=MONTHLY;BYMONTHDAY=31", "FREQ=MONTHLY;BYMONTHDAY=-1"),
            (
                "FREQ=MONTHLY;BYMONTHDAY=30",
                "FREQ=MONTHLY;BYMONTHDAY=28,29,30;BYSETPOS=-1",
            ),
            (
                "FREQ=MONTHLY;BYMONTHDAY=28,29,30;BYSETPOS=-1",
                "FREQ=MONTHLY;BYMONTHDAY=28,29,30;BYSETPOS=-1",
            ),
            ("FREQ=MONTHLY;BYDAY=2TU", "FREQ=MONTHLY;BYDAY=2TU"),
            ("FREQ=MONTHLY;BYDAY=-1FR", "FREQ=MONTHLY;BYDAY=-1FR"),
            (
                "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
                "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
            ),
            ("FREQ=YEARLY", "FREQ=YEARLY"),
            (
                "FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=5",
                "FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=5",
            ),
            (
                "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1",
                "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1",
            ),
            (
                "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH",
                "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH",
            ),
        ] {
            let pattern = pattern(&Rule::read(written).unwrap(), start)
                .unwrap_or_else(|| panic!("no pattern for {written}"));
            let value = json!({ "pattern": pattern, "range": { "type": "noEnd" } });
            let read = rule(&value, &When::Day(start), &None).unwrap();
            assert_eq!(read.write(), back, "{written}");
        }
        for odd in [
            "FREQ=HOURLY",
            "FREQ=MONTHLY;BYDAY=5TU",
            "FREQ=MONTHLY;BYMONTHDAY=1,15",
            "FREQ=MONTHLY;INTERVAL=2;BYDAY=TU",
            "FREQ=YEARLY;BYWEEKNO=20",
            "FREQ=YEARLY;BYDAY=20MO",
            "FREQ=DAILY;BYHOUR=9,17",
        ] {
            assert_eq!(pattern(&Rule::read(odd).unwrap(), start), None, "{odd}");
        }
    }

    #[test]
    fn a_rule_ends_on_its_last_day_there() {
        let mut desk = Desk::new();
        // Until ten o'clock on the 10th in New York, when the last one starts.
        let key = desk.add(&Draft {
            rule: Some("FREQ=DAILY;UNTIL=20261210T150000Z".into()),
            ..draft("Stand-up", 8)
        });
        assert_eq!(desk.sync(), []);
        let sent = desk.state().sent.last().unwrap()["recurrence"]["range"].clone();
        assert_eq!(sent["endDate"], "2026-12-10");
        assert_eq!(sent["startDate"], "2026-12-08");
        assert_eq!(sent["recurrenceTimeZone"], "Eastern Standard Time");
        assert_eq!(desk.shows().len(), 3);
        desk.agrees();
        // From the 10th on it is gone: the 9th is the last.
        desk.remove(&key, Some(at(10, 10)), Scope::Following);
        assert_eq!(desk.sync(), []);
        let sent = desk.state().sent.last().unwrap()["recurrence"]["range"].clone();
        assert_eq!(sent["endDate"], "2026-12-09");
        desk.agrees();
        // It repeats no more.
        desk.edit(&key, Some(at(8, 10)), Scope::All, |d| d.rule = None);
        assert_eq!(desk.sync(), []);
        assert_eq!(desk.shows(), ["12-08 10:00 Stand-up"]);
        desk.agrees();
    }

    #[test]
    fn the_token_goes_to_graph_alone() {
        struct Elsewhere;
        impl Transport for Elsewhere {
            fn send(&self, request: &Request) -> Result<Response, String> {
                assert!(request.url.starts_with(SERVER));
                let next = json!({ "value": [], "@odata.nextLink": "https://example.com/more" });
                Ok(Response {
                    status: 200,
                    headers: Vec::new(),
                    body: next.to_string().into_bytes(),
                })
            }
        }
        let token = Auth::Token(TOKEN.into());
        let graph = Graph::new(Arc::new(Elsewhere), token, Vec::new(), here());
        assert_eq!(
            graph.calendars(),
            Err(Failure::Elsewhere("https://example.com/more".into()))
        );
        assert!(!format!("{:?}", graph.auth).contains(TOKEN));
    }

    #[test]
    fn zones_go_by_names_windows_knows() {
        for (zone, name) in [
            ("America/New_York", "Eastern Standard Time"),
            ("America/Detroit", "Eastern Standard Time"),
            ("Europe/Rome", "W. Europe Standard Time"),
            ("Asia/Kolkata", "India Standard Time"),
            ("Etc/UTC", "UTC"),
            ("UTC", "UTC"),
        ] {
            let zone = TimeZone::get(zone).unwrap();
            let said = windows(&zone, 2026).unwrap();
            assert_eq!(
                known(&said).unwrap().to_offset(now()),
                zone.to_offset(now())
            );
            assert_eq!(said, name);
        }
    }
}
