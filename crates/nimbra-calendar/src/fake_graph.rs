//! Microsoft Graph's calendar in memory, for tests: what its documentation says of events,
//! and what Exchange does with them by itself.

use std::collections::BTreeMap;
use std::sync::Mutex;

use jiff::ToSpan as _;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use serde_json::{Value, json};

use crate::dav::{Request, Response, Transport};
use crate::time::{known, moment};

pub const WORK: &str = "https://graph.microsoft.com/v1.0/me/calendars/AQwork=";
pub const TOKEN: &str = "token";

#[derive(Default)]
pub struct State {
    /// By id: the calendar it is in, and the event, its series' exceptions with it.
    pub events: BTreeMap<String, (String, Value)>,
    version: u64,
    /// Every request, as "METHOD path".
    pub asked: Vec<String>,
    /// What was sent with each request that changes something.
    pub sent: Vec<Value>,
    /// Who got an email of Exchange's, and what about.
    pub mailed: Vec<String>,
    pub offline: bool,
    /// The next request that makes an event is done, and its answer lost.
    pub lose_answer: bool,
    /// So many requests are turned away first.
    pub busy: u32,
    /// The status and words any write is refused with.
    pub refuse: Option<(u16, String)>,
    /// How many items a page has at most.
    pub page: usize,
}

pub struct FakeGraph {
    pub state: Mutex<State>,
}

impl Default for FakeGraph {
    fn default() -> Self {
        FakeGraph {
            state: Mutex::new(State {
                page: 1000,
                ..State::default()
            }),
        }
    }
}

fn answer(status: u16, body: Value) -> Response {
    Response {
        status,
        headers: Vec::new(),
        body: if body.is_null() {
            Vec::new()
        } else {
            body.to_string().into_bytes()
        },
    }
}

fn error(status: u16, code: &str, message: &str) -> Response {
    answer(
        status,
        json!({ "error": { "code": code, "message": message } }),
    )
}

/// A time as it was sent, in UTC as Graph gives it back; a zone it does not know is refused.
fn in_utc(value: &Value, day: bool) -> Option<Value> {
    let zone = value["timeZone"].as_str()?;
    // Windows' names, as mailboxes have them.
    if zone != "UTC" && zone.contains('/') {
        return None;
    }
    let zone = known(zone)?;
    let at: DateTime = value["dateTime"].as_str()?.parse().ok()?;
    let at = if day {
        at
    } else {
        TimeZone::UTC.to_datetime(moment(at, &zone))
    };
    let at = at.strftime("%Y-%m-%dT%H:%M:%S.0000000").to_string();
    Some(json!({ "dateTime": at, "timeZone": "UTC" }))
}

fn utc(value: &Value) -> DateTime {
    value["dateTime"].as_str().unwrap().parse().unwrap()
}

/// The days a series takes place on, the first few hundred.
fn days(event: &Value) -> Vec<Date> {
    let (pattern, range) = (
        &event["recurrence"]["pattern"],
        &event["recurrence"]["range"],
    );
    let first: Date = range["startDate"].as_str().unwrap().parse().unwrap();
    let last: Option<Date> = range["endDate"].as_str().map(|d| d.parse().unwrap());
    let most = range["numberOfOccurrences"].as_u64().unwrap_or(400) as usize;
    let interval = pattern["interval"].as_i64().unwrap();
    let mut found = Vec::new();
    for n in 0..800 {
        let day = first.checked_add(n.days()).unwrap();
        if last.is_some_and(|last| day > last) || found.len() == most {
            break;
        }
        let is = match pattern["type"].as_str().unwrap() {
            "daily" => n % interval == 0,
            "weekly" => {
                let name = format!("{:?}", day.weekday()).to_lowercase();
                let of = pattern["daysOfWeek"].as_array().unwrap();
                of.iter().any(|d| d == &json!(name)) && (n / 7) % interval == 0
            }
            "absoluteMonthly" => i64::from(day.day()) == pattern["dayOfMonth"].as_i64().unwrap(),
            other => panic!("the server in memory has no {other}"),
        };
        if is {
            found.push(day);
        }
    }
    found
}

impl State {
    fn stamp(&mut self, event: &mut Value) {
        self.version += 1;
        event["changeKey"] = json!(format!("k{}", self.version));
        event["lastModifiedDateTime"] = json!(format!(
            "2026-12-01T{:02}:{:02}:{:02}Z",
            self.version / 3600,
            self.version / 60 % 60,
            self.version % 60
        ));
    }

    /// Writes what was sent over an event. `false` for what Exchange would not take.
    fn write(&mut self, event: &mut Value, sent: &Value) -> bool {
        let day = sent["isAllDay"].as_bool();
        let day = day.unwrap_or(event["isAllDay"] == true);
        for (name, value) in sent.as_object().unwrap() {
            let value = match name.as_str() {
                "start" | "end" => {
                    if name == "start" {
                        event["originalStartTimeZone"] = value["timeZone"].clone();
                    }
                    match in_utc(value, day) {
                        Some(value) => value,
                        None => return false,
                    }
                }
                "attendees" => {
                    let mut all = value.clone();
                    for guest in all.as_array_mut().unwrap() {
                        guest["status"] = json!({ "response": "none" });
                        let email = guest["emailAddress"]["address"].as_str().unwrap();
                        self.mailed.push(format!("invited {email}"));
                    }
                    all
                }
                "body" => {
                    let html = value["contentType"] == "html";
                    let content = value["content"].as_str().unwrap();
                    json!({ "html": html, "content": content })
                }
                _ => value.clone(),
            };
            event[name.as_str()] = value;
        }
        event["type"] = json!(if event["recurrence"].is_object() {
            "seriesMaster"
        } else {
            "singleInstance"
        });
        true
    }

    /// Someone else puts an event in the calendar: `more` over a plain hour.
    pub fn put(&mut self, id: &str, more: Value) {
        let mut event = json!({
            "id": id,
            "iCalUId": format!("uid-{id}"),
            "type": "singleInstance",
            "subject": "",
            "body": { "html": false, "content": "" },
            "start": { "dateTime": "2026-12-03T15:00:00.0000000", "timeZone": "UTC" },
            "end": { "dateTime": "2026-12-03T16:00:00.0000000", "timeZone": "UTC" },
            "originalStartTimeZone": "Eastern Standard Time",
            "isAllDay": false,
            "isOrganizer": true,
            "organizer": { "emailAddress": { "name": "Ann", "address": "ann@example.com" } },
            "responseStatus": { "response": "organizer" },
            "responseRequested": true,
            "attendees": [],
            "categories": [],
            "showAs": "busy",
            "sensitivity": "normal",
            "isReminderOn": false,
            "reminderMinutesBeforeStart": 15,
            "exceptionOccurrences": [],
            "cancelledOccurrences": [],
        });
        for (name, value) in more.as_object().unwrap() {
            event[name.as_str()] = value.clone();
        }
        self.stamp(&mut event);
        self.events
            .insert(id.to_string(), ("AQwork=".to_string(), event));
    }

    /// "AQ1.2026-12-08" is that day's occurrence of the series AQ1.
    fn series_of(&self, id: &str) -> Option<(String, Date)> {
        let (series, day) = id.rsplit_once('.')?;
        self.events.contains_key(series).then_some(())?;
        Some((series.to_string(), day.parse().ok()?))
    }

    /// One occurrence as the series has it.
    fn occurrence(event: &Value, day: Date) -> Value {
        let mut own = event.clone();
        let zone = known(event["originalStartTimeZone"].as_str().unwrap()).unwrap();
        let (start, end) = (utc(&event["start"]), utc(&event["end"]));
        let at = if event["isAllDay"] == true {
            day.at(0, 0, 0, 0)
        } else {
            let clock = zone.to_datetime(moment(start, &TimeZone::UTC)).time();
            TimeZone::UTC.to_datetime(moment(day.to_datetime(clock), &zone))
        };
        let written = |at: DateTime| {
            let at = at.strftime("%Y-%m-%dT%H:%M:%S.0000000").to_string();
            json!({ "dateTime": at, "timeZone": "UTC" })
        };
        let until = at.checked_add(start.duration_until(end)).unwrap();
        own["start"] = written(at);
        own["end"] = written(until);
        own["originalStart"] = json!(at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string());
        own["id"] = json!(format!("{}.{day}", event["id"].as_str().unwrap()));
        own["type"] = json!("occurrence");
        let own_fields = own.as_object_mut().unwrap();
        for name in ["recurrence", "exceptionOccurrences", "cancelledOccurrences"] {
            own_fields.remove(name);
        }
        own
    }
}

/// An event as it is given back: its notes as they were asked for.
fn given(event: &Value, prefer: &str) -> Value {
    let mut event = event.clone();
    let html = prefer.contains("content-type=\"html\"");
    let write = |event: &mut Value| {
        let was = event["body"].take();
        let content = was["content"].as_str().unwrap_or_default().to_string();
        let content = match (was["html"] == true, html) {
            (true, false) => content
                .replace("<br>", "\r\n")
                .replace("&lt;", "<")
                .replace("&amp;", "&")
                .split('<')
                .map(|part| part.split_once('>').map_or(part, |(_, text)| text))
                .collect(),
            (false, true) => format!("<html><body>{content}</body></html>"),
            _ => content,
        };
        event["body"] =
            json!({ "contentType": if html { "html" } else { "text" }, "content": content });
    };
    write(&mut event);
    if let Some(all) = event["exceptionOccurrences"].as_array_mut() {
        all.iter_mut().for_each(write);
    }
    event
}

impl Transport for FakeGraph {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let mut state = self.state.lock().unwrap();
        if state.offline {
            return Err("offline".into());
        }
        let url = url::Url::parse(&request.url).unwrap();
        assert_eq!(url.host_str(), Some("graph.microsoft.com"));
        let path = url.path().trim_start_matches("/v1.0/").to_string();
        state.asked.push(format!("{} {path}", request.method));
        let header = |name: &str| {
            let found = request.headers.iter().find(|(k, _)| *k == name);
            found.map(|(_, v)| v.clone()).unwrap_or_default()
        };
        if state.busy > 0 {
            state.busy -= 1;
            let mut busy = error(429, "TooManyRequests", "");
            busy.headers.push(("retry-after".into(), "0".into()));
            return Ok(busy);
        }
        if header("Authorization") != format!("Bearer {TOKEN}") {
            return Ok(error(401, "InvalidAuthenticationToken", ""));
        }
        let prefer = header("Prefer");
        assert!(prefer.contains("IdType=\"ImmutableId\""));
        let query: BTreeMap<String, String> = url.query_pairs().into_owned().collect();
        let number = |name: &str| query.get(name).and_then(|n| n.parse::<usize>().ok());
        let body: Value = request
            .body
            .as_ref()
            .map_or(Value::Null, |b| serde_json::from_str(b).unwrap());
        if request.method != "GET" {
            state.sent.push(body.clone());
            if let Some((status, words)) = &state.refuse {
                return Ok(error(*status, "ErrorAccessDenied", words));
            }
        }
        // A list, in pages.
        let page = |state: &State, items: Vec<Value>| {
            let size = number("$top").unwrap_or(10).min(state.page);
            let skip = number("$skip").unwrap_or(0);
            let mut out = json!({
                "value": items.iter().skip(skip).take(size).collect::<Vec<_>>(),
            });
            if query.contains_key("$count") {
                out["@odata.count"] = json!(items.len());
            }
            if items.len() > skip + size {
                let mut next = url.clone();
                let others = query.iter().filter(|(name, _)| *name != "$skip");
                next.query_pairs_mut()
                    .clear()
                    .extend_pairs(others)
                    .append_pair("$skip", &(skip + size).to_string());
                out["@odata.nextLink"] = json!(next.to_string());
            }
            answer(200, out)
        };
        let steps: Vec<String> = path
            .split('/')
            .map(|s| s.replace("%3D", "=").to_string())
            .collect();
        let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
        Ok(match (request.method, steps.as_slice()) {
            ("GET", ["me"]) => answer(
                200,
                json!({
                    "displayName": "Ann Ames",
                    "mail": "ann@example.com",
                    "userPrincipalName": "ann.ames@corp.example.com",
                }),
            ),
            ("GET", ["me", "calendars"]) => page(
                &state,
                vec![
                    json!({ "id": "AQbirthdays=", "name": "Birthdays", "color": "auto",
                        "hexColor": "", "canEdit": false }),
                    json!({ "id": "AQwork=", "name": "Calendar", "color": "lightGreen",
                        "hexColor": "", "canEdit": true, "isDefaultCalendar": true }),
                ],
            ),
            ("GET", ["me", "calendars", calendar, "events"]) => {
                let mut all: Vec<Value> = state
                    .events
                    .values()
                    .filter(|(own, _)| own == calendar)
                    .map(|(_, event)| {
                        let mut event = given(event, &prefer);
                        // These only come with one event.
                        let fields = event.as_object_mut().unwrap();
                        fields.remove("exceptionOccurrences");
                        fields.remove("cancelledOccurrences");
                        event
                    })
                    .collect();
                if query
                    .get("$orderby")
                    .is_some_and(|o| o == "lastModifiedDateTime desc")
                {
                    all.sort_by_key(|e| {
                        std::cmp::Reverse(e["lastModifiedDateTime"].as_str().map(str::to_string))
                    });
                }
                if let Some(filter) = query.get("$filter") {
                    all.retain(|e| {
                        let own = &e["singleValueExtendedProperties"][0];
                        let (id, value) = (own["id"].as_str(), own["value"].as_str());
                        id.is_some_and(|id| filter.contains(&format!("ep/id eq '{id}'")))
                            && value.is_some_and(|v| filter.contains(&format!("ep/value eq '{v}'")))
                    });
                }
                page(&state, all)
            }
            ("POST", ["me", "calendars", calendar, "events"]) => {
                let again = body["transactionId"].as_str().is_some_and(|id| {
                    let mut all = state.events.values();
                    all.any(|(_, e)| e["transactionId"] == id)
                });
                if again {
                    return Ok(error(409, "ErrorDuplicateTransactionId", ""));
                }
                let id = format!("AQ{}", state.events.len() + 100);
                state.put(&id, json!({ "isReminderOn": true }));
                let (_, mut event) = state.events.remove(&id).unwrap();
                if !state.write(&mut event, &body) {
                    return Ok(error(400, "TimeZoneNotSupportedException", ""));
                }
                state.stamp(&mut event);
                let out = given(&event, &prefer);
                state.events.insert(id, (calendar.to_string(), event));
                if std::mem::take(&mut state.lose_answer) {
                    return Err("the connection was lost".into());
                }
                answer(201, out)
            }
            ("GET", ["me", "calendars", _, "events", id]) => match state.events.get(*id) {
                Some((_, event)) => answer(200, given(event, &prefer)),
                None => error(404, "ErrorItemNotFound", ""),
            },
            ("GET", ["me", "calendars", _, "events", id, "instances"]) => {
                let Some((_, event)) = state.events.get(*id) else {
                    return Ok(error(404, "ErrorItemNotFound", ""));
                };
                let at = |name: &str| {
                    let at: jiff::Timestamp = query[name].parse().unwrap();
                    TimeZone::UTC.to_datetime(at)
                };
                let (from, to) = (at("startDateTime"), at("endDateTime"));
                let taken = event["cancelledOccurrences"].to_string();
                let apart = event["exceptionOccurrences"].as_array().unwrap();
                let all = days(event)
                    .into_iter()
                    .filter(|day| !taken.contains(&day.to_string()))
                    .map(|day| State::occurrence(event, day))
                    .map(|own| {
                        let changed = apart.iter().find(|e| e["id"] == own["id"]);
                        changed.cloned().unwrap_or(own)
                    })
                    .filter(|own| utc(&own["start"]) < to && utc(&own["end"]) > from)
                    .collect();
                page(&state, all)
            }
            ("PATCH", ["me", "calendars", calendar, "events", id]) => {
                if let Some((series, day)) = state.series_of(id) {
                    let (_, mut event) = state.events[&series].clone();
                    let apart = event["exceptionOccurrences"].as_array().unwrap().clone();
                    let mut apart: Vec<Value> = apart;
                    let there = apart.iter().position(|e| e["id"] == *id);
                    let mut own = match there {
                        Some(at) => apart.remove(at),
                        None => State::occurrence(&event, day),
                    };
                    let original = own["originalStart"].clone();
                    if !state.write(&mut own, &body) {
                        return Ok(error(400, "TimeZoneNotSupportedException", ""));
                    }
                    own["originalStart"] = original;
                    own["type"] = json!("exception");
                    apart.push(own);
                    event["exceptionOccurrences"] = json!(apart);
                    state.stamp(&mut event);
                    state.events.insert(series, (calendar.to_string(), event));
                    return Ok(answer(200, json!({ "id": id })));
                }
                let Some((_, mut event)) = state.events.get(*id).cloned() else {
                    return Ok(error(404, "ErrorItemNotFound", ""));
                };
                if !state.write(&mut event, &body) {
                    return Ok(error(400, "TimeZoneNotSupportedException", ""));
                }
                // A series at other times starts over.
                if body.get("start").is_some() || body.get("recurrence").is_some() {
                    event["exceptionOccurrences"] = json!([]);
                    event["cancelledOccurrences"] = json!([]);
                }
                state.stamp(&mut event);
                state
                    .events
                    .insert(id.to_string(), (calendar.to_string(), event));
                answer(200, json!({ "id": id }))
            }
            ("DELETE", ["me", "calendars", calendar, "events", id]) => {
                if let Some((series, day)) = state.series_of(id) {
                    let (_, mut event) = state.events[&series].clone();
                    let gone = json!(format!("OID.{series}.{day}"));
                    event["cancelledOccurrences"]
                        .as_array_mut()
                        .unwrap()
                        .push(gone);
                    event["exceptionOccurrences"]
                        .as_array_mut()
                        .unwrap()
                        .retain(|e| e["id"] != *id);
                    state.stamp(&mut event);
                    state.events.insert(series, (calendar.to_string(), event));
                    return Ok(answer(204, Value::Null));
                }
                match state.events.remove(*id) {
                    Some(_) => answer(204, Value::Null),
                    None => error(404, "ErrorItemNotFound", ""),
                }
            }
            ("POST", ["me", "calendars", calendar, "events", id, said]) => {
                let (series, one) = match state.series_of(id) {
                    Some((series, _)) => (series, true),
                    None => (id.to_string(), false),
                };
                let Some((_, mut event)) = state.events.get(&series).cloned() else {
                    return Ok(error(404, "ErrorItemNotFound", ""));
                };
                if event["responseRequested"] == false && body["sendResponse"] == true {
                    let why = "The meeting organizer hasn't requested a response.";
                    return Ok(error(400, "ErrorInvalidRequest", why));
                }
                if body["sendResponse"] == true {
                    let to = event["organizer"]["emailAddress"]["address"].clone();
                    let to = to.as_str().unwrap();
                    state.mailed.push(format!("{said} {id} to {to}"));
                }
                assert!(!one, "the server in memory answers whole events");
                if *said == "decline" {
                    state.events.remove(&series);
                    return Ok(answer(202, Value::Null));
                }
                let said = match *said {
                    "accept" => "accepted",
                    "tentativelyAccept" => "tentativelyAccepted",
                    other => panic!("{other}"),
                };
                event["responseStatus"] = json!({ "response": said });
                state.stamp(&mut event);
                state.events.insert(series, (calendar.to_string(), event));
                answer(202, Value::Null)
            }
            other => panic!("Graph has no {other:?}"),
        })
    }
}
