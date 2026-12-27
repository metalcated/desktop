//! An event as a person sees it, read from its component; and a `Draft`, what the editor
//! changes of it, written back into the component field by field.

use jiff::civil::DateTime;
use jiff::{SignedDuration, Timestamp, ToSpan as _};
use serde::{Deserialize, Serialize};

use crate::ics::{Component, Prop, escape, unescape};
use crate::recur::Rule;
use crate::time::{When, Zone};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub name: Option<String>,
    pub email: String,
}

impl Person {
    pub fn is(&self, email: &str) -> bool {
        self.email.eq_ignore_ascii_case(email.trim())
    }

    /// Their name, or their address without one.
    pub fn shown(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.email)
    }

    fn read(prop: &Prop) -> Option<Person> {
        let value = prop.value.trim();
        let mail = |v: &str| {
            v.get(..7)
                .filter(|scheme| scheme.eq_ignore_ascii_case("mailto:"))
                .map(|_| v[7..].trim().to_string())
        };
        let email = mail(value)
            .or_else(|| prop.param("EMAIL"))
            .or_else(|| value.contains('@').then(|| value.to_string()))
            .unwrap_or_default();
        let name = prop
            .param("CN")
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case(&email));
        (name.is_some() || !email.is_empty()).then_some(Person { name, email })
    }

    pub(crate) fn write(&self, prop: &str) -> Prop {
        let out = Prop::new(prop, format!("mailto:{}", self.email.trim()));
        match &self.name {
            Some(name) => out.with("CN", name),
            None => out,
        }
    }
}

/// What someone invited said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    #[default]
    None,
    Yes,
    Maybe,
    No,
}

impl Answer {
    fn read(prop: &Prop) -> Answer {
        match prop
            .param("PARTSTAT")
            .unwrap_or_default()
            .to_ascii_uppercase()
            .as_str()
        {
            "ACCEPTED" => Answer::Yes,
            "TENTATIVE" => Answer::Maybe,
            "DECLINED" => Answer::No,
            _ => Answer::None,
        }
    }

    pub(crate) fn written(self) -> &'static str {
        match self {
            Answer::None => "NEEDS-ACTION",
            Answer::Yes => "ACCEPTED",
            Answer::Maybe => "TENTATIVE",
            Answer::No => "DECLINED",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guest {
    pub person: Person,
    pub answer: Answer,
    pub optional: bool,
}

/// Who may see an event in a shared calendar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Privacy {
    #[default]
    Public,
    Private,
    /// Others see that the time is taken, and no more.
    Confidential,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub uid: String,
    /// Which occurrence of its series this is a changed copy of.
    pub id: Option<When>,
    pub title: String,
    pub place: String,
    pub notes: String,
    pub link: String,
    pub start: When,
    /// Where it ends: the day after the last, for an event of whole days.
    pub end: When,
    pub rule: Option<Rule>,
    pub skipped: Vec<When>,
    pub added: Vec<When>,
    pub cancelled: bool,
    /// It takes no time: others see it as free.
    pub free: bool,
    pub privacy: Privacy,
    pub categories: Vec<String>,
    pub organizer: Option<Person>,
    pub guests: Vec<Guest>,
    /// Reminders, in minutes before the start.
    pub alarms: Vec<i64>,
}

impl Event {
    pub fn read(component: &Component) -> Option<Event> {
        let start = When::read(component.prop("DTSTART")?)?;
        let day_after = |start: &When| start.at(plus_days(start.civil(), 1));
        let end = component
            .prop("DTEND")
            .and_then(When::read)
            .or_else(|| {
                let lasts = duration(&component.prop("DURATION")?.value)?;
                Some(start.at(start.civil().checked_add(lasts).ok()?))
            })
            .filter(|end| end.is_day() == start.is_day());
        let end = match (&start, end) {
            (When::Day(first), Some(end)) if end.civil().date() > *first => end,
            (When::Day(_), _) => day_after(&start),
            (_, Some(end)) => end,
            // No end is given: it takes no time.
            (_, None) => start.clone(),
        };
        let times = |name| -> Vec<When> {
            component
                .all(name)
                .flat_map(|p| p.value.split(',').filter_map(|v| When::read_value(v, p)))
                .collect()
        };
        let is = |name: &str, value: &str| {
            component
                .prop(name)
                .is_some_and(|p| p.value.trim().eq_ignore_ascii_case(value))
        };
        Some(Event {
            uid: component
                .prop("UID")
                .map(|p| p.value.trim().to_string())
                .unwrap_or_default(),
            id: component.prop("RECURRENCE-ID").and_then(When::read),
            title: component.text("SUMMARY").unwrap_or_default(),
            place: component.text("LOCATION").unwrap_or_default(),
            notes: component.text("DESCRIPTION").unwrap_or_default(),
            link: component
                .prop("URL")
                .map(|p| p.value.trim().to_string())
                .unwrap_or_default(),
            start,
            end,
            rule: component.prop("RRULE").and_then(|p| Rule::read(&p.value)),
            skipped: times("EXDATE"),
            added: times("RDATE"),
            cancelled: is("STATUS", "CANCELLED"),
            free: is("TRANSP", "TRANSPARENT"),
            privacy: if is("CLASS", "PRIVATE") {
                Privacy::Private
            } else if is("CLASS", "CONFIDENTIAL") {
                Privacy::Confidential
            } else {
                Privacy::Public
            },
            categories: component
                .all("CATEGORIES")
                .flat_map(|p| list(&p.value))
                .collect(),
            organizer: component.prop("ORGANIZER").and_then(Person::read),
            guests: component
                .all("ATTENDEE")
                // A room or a projector is no guest.
                .filter(|p| !p.is_param("CUTYPE", "ROOM") && !p.is_param("CUTYPE", "RESOURCE"))
                .filter_map(|p| {
                    Some(Guest {
                        person: Person::read(p)?,
                        answer: Answer::read(p),
                        optional: p.is_param("ROLE", "OPT-PARTICIPANT"),
                    })
                })
                .collect(),
            alarms: alarms(component),
        })
    }

    /// Its reply to the invitation, when one of `mine` is invited.
    pub fn my_answer(&self, mine: &[String]) -> Option<Answer> {
        // Who sends the invitations is coming.
        if self.is_mine(mine) {
            return None;
        }
        self.guests
            .iter()
            .find(|g| mine.iter().any(|m| g.person.is(m)))
            .map(|g| g.answer)
    }

    /// Whether one of `mine` sends its invitations.
    pub fn is_mine(&self, mine: &[String]) -> bool {
        self.organizer
            .as_ref()
            .is_some_and(|o| mine.iter().any(|m| o.is(m)))
    }

    /// Where to join it online: a link of its own, or one to a known video call service in
    /// its place or its notes.
    pub fn join(&self) -> Option<String> {
        let own = [&self.link, &self.place]
            .into_iter()
            .find_map(|text| call_link(text));
        own.or_else(|| call_link(&self.notes))
    }
}

/// The first https link in `text` to a video call service.
fn call_link(text: &str) -> Option<String> {
    const HOSTS: [&str; 9] = [
        "meet.google.com",
        "zoom.us",
        "zoom.com",
        "teams.microsoft.com",
        "teams.live.com",
        "webex.com",
        "whereby.com",
        "meet.jit.si",
        "facetime.apple.com",
    ];
    let ends = |c: char| c.is_whitespace() || "<>\"')".contains(c);
    text.match_indices("https://").find_map(|(at, _)| {
        let host: String = text[at + 8..]
            .chars()
            .take_while(|c| !ends(*c) && !"/?#".contains(*c))
            .take(100)
            .collect::<String>()
            .to_ascii_lowercase();
        HOSTS
            .iter()
            .any(|h| {
                host.strip_suffix(h)
                    .is_some_and(|sub| sub.is_empty() || sub.ends_with('.'))
            })
            .then(|| text[at..].chars().take_while(|c| !ends(*c)).collect())
    })
}

fn plus_days(at: DateTime, days: i64) -> DateTime {
    at.checked_add(days.days()).unwrap_or(at)
}

/// A comma-separated list of texts.
fn list(value: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            ',' => parts.push(String::new()),
            '\\' => {
                let last = parts.last_mut().expect("one part at least");
                last.push('\\');
                last.extend(chars.next());
            }
            c => parts.last_mut().expect("one part at least").push(c),
        }
    }
    parts
        .iter()
        .map(|p| unescape(p).trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// "-PT15M", "P1DT2H", "P2W".
fn duration(value: &str) -> Option<SignedDuration> {
    let value = value.trim().to_ascii_uppercase();
    let (sign, rest) = match value.as_bytes().first()? {
        b'-' => (-1, &value[1..]),
        b'+' => (1, &value[1..]),
        _ => (1, value.as_str()),
    };
    let mut seconds: i64 = 0;
    let mut number = String::new();
    for c in rest.strip_prefix('P')?.chars() {
        if c.is_ascii_digit() {
            number.push(c);
            continue;
        }
        if c == 'T' {
            continue;
        }
        let unit = match c {
            'W' => 7 * 24 * 3600,
            'D' => 24 * 3600,
            'H' => 3600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        let n: i64 = std::mem::take(&mut number).parse().ok()?;
        seconds = seconds.checked_add(n.checked_mul(unit)?)?;
    }
    Some(SignedDuration::from_secs(sign * seconds))
}

/// Whether `alarm` is a plain reminder, so many minutes before the start; an email the
/// server sends, or one at a set time, is left as it is.
fn minutes_before(alarm: &Component) -> Option<i64> {
    let action = alarm.prop("ACTION").map(|p| p.value.trim().to_string());
    if action
        .is_some_and(|a| !a.eq_ignore_ascii_case("DISPLAY") && !a.eq_ignore_ascii_case("AUDIO"))
    {
        return None;
    }
    let trigger = alarm.prop("TRIGGER")?;
    if trigger.is_param("VALUE", "DATE-TIME") || trigger.is_param("RELATED", "END") {
        return None;
    }
    Some(-duration(&trigger.value)?.as_mins())
}

fn alarms(component: &Component) -> Vec<i64> {
    let mut all: Vec<i64> = component
        .kids("VALARM")
        .filter_map(minutes_before)
        .collect();
    all.sort();
    all.dedup();
    all
}

/// What the editor changes of an event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub title: String,
    pub place: String,
    pub notes: String,
    pub link: String,
    pub start: When,
    pub end: When,
    /// As RRULE writes it.
    pub rule: Option<String>,
    pub alarms: Vec<i64>,
    pub guests: Vec<Person>,
    pub free: bool,
    pub privacy: Privacy,
    pub categories: Vec<String>,
}

impl Draft {
    pub fn new(start: When, end: When) -> Self {
        Draft {
            title: String::new(),
            place: String::new(),
            notes: String::new(),
            link: String::new(),
            start,
            end,
            rule: None,
            alarms: Vec::new(),
            guests: Vec::new(),
            free: false,
            privacy: Privacy::Public,
            categories: Vec::new(),
        }
    }

    pub fn of(event: &Event) -> Self {
        Draft {
            title: event.title.clone(),
            place: event.place.clone(),
            notes: event.notes.clone(),
            link: event.link.clone(),
            start: event.start.clone(),
            end: event.end.clone(),
            rule: event.rule.as_ref().map(Rule::write),
            alarms: event.alarms.clone(),
            guests: event
                .guests
                .iter()
                .filter(|g| {
                    event
                        .organizer
                        .as_ref()
                        .is_none_or(|o| !o.is(&g.person.email))
                })
                .map(|g| g.person.clone())
                .collect(),
            free: event.free,
            privacy: event.privacy,
            categories: event.categories.clone(),
        }
    }

    /// Whether it is when it was.
    pub fn same_time(&self, was: &Draft) -> bool {
        self.start == was.start && self.end == was.end && self.rule == was.rule
    }

    /// Writes into `component` what differs from `was`, times and repeating aside. What
    /// another app changed in the meantime, and this did not, stays.
    pub(crate) fn write_words(&self, was: Option<&Draft>, component: &mut Component) {
        fn changed<T: PartialEq>(now: &T, was: Option<&T>) -> bool {
            was != Some(now)
        }
        for (name, now, before) in [
            ("SUMMARY", &self.title, was.map(|w| &w.title)),
            ("LOCATION", &self.place, was.map(|w| &w.place)),
            ("DESCRIPTION", &self.notes, was.map(|w| &w.notes)),
        ] {
            if changed(now, before) {
                component.set_text(name, now.trim());
                // Outlook's and Apple's twins of the same words would go on saying the old.
                match name {
                    "DESCRIPTION" => component.drop("X-ALT-DESC"),
                    "LOCATION" => component.drop("X-APPLE-STRUCTURED-LOCATION"),
                    _ => {}
                }
            }
        }
        if changed(&self.link, was.map(|w| &w.link)) {
            match self.link.trim() {
                "" => component.drop("URL"),
                link => component.set(Prop::new("URL", link)),
            }
        }
        if changed(&self.free, was.map(|w| &w.free)) {
            let value = if self.free { "TRANSPARENT" } else { "OPAQUE" };
            component.set(Prop::new("TRANSP", value));
            // Exchange goes by its own.
            component.drop("X-MICROSOFT-CDO-BUSYSTATUS");
        }
        if changed(&self.privacy, was.map(|w| &w.privacy)) {
            match self.privacy {
                Privacy::Public => component.drop("CLASS"),
                Privacy::Private => component.set(Prop::new("CLASS", "PRIVATE")),
                Privacy::Confidential => component.set(Prop::new("CLASS", "CONFIDENTIAL")),
            }
        }
        if changed(&self.categories, was.map(|w| &w.categories)) {
            component.drop("CATEGORIES");
            if !self.categories.is_empty() {
                let all: Vec<_> = self.categories.iter().map(|c| escape(c)).collect();
                component.set(Prop::new("CATEGORIES", all.join(",")));
            }
        }
        if changed(&self.alarms, was.map(|w| &w.alarms)) {
            component
                .children
                .retain(|c| c.name != "VALARM" || minutes_before(c).is_none());
            for minutes in &self.alarms {
                let mut alarm = Component::new("VALARM");
                alarm.props.push(Prop::new("ACTION", "DISPLAY"));
                alarm.props.push(Prop::of_text(
                    "DESCRIPTION",
                    if self.title.is_empty() {
                        "Reminder"
                    } else {
                        &self.title
                    },
                ));
                alarm.props.push(Prop::new("TRIGGER", trigger(*minutes)));
                component.children.push(alarm);
            }
        }
    }

    /// Writes the guests who were added or taken off. `me` sends the invitations.
    pub(crate) fn write_guests(
        &self,
        was: Option<&Draft>,
        me: Option<&Person>,
        component: &mut Component,
    ) {
        let before = was.map(|w| w.guests.as_slice()).unwrap_or_default();
        let has = |list: &[Person], p: &Person| list.iter().any(|x| x.is(&p.email));
        let gone: Vec<&Person> = before.iter().filter(|p| !has(&self.guests, p)).collect();
        component.props.retain(|p| {
            p.name != "ATTENDEE"
                || Person::read(p).is_none_or(|p| !gone.iter().any(|g| g.is(&p.email)))
        });
        let there: Vec<Person> = component.all("ATTENDEE").filter_map(Person::read).collect();
        let new: Vec<&Person> = self
            .guests
            .iter()
            .filter(|p| !has(before, p) && !has(&there, p))
            .collect();
        if new.is_empty() {
            return;
        }
        if component.prop("ORGANIZER").is_none()
            && let Some(me) = me
        {
            component.props.push(me.write("ORGANIZER"));
            if !has(&there, me) {
                component.props.push(
                    me.write("ATTENDEE")
                        .with("ROLE", "REQ-PARTICIPANT")
                        .with("PARTSTAT", Answer::Yes.written()),
                );
            }
        }
        for guest in new {
            component.props.push(
                guest
                    .write("ATTENDEE")
                    .with("CUTYPE", "INDIVIDUAL")
                    .with("ROLE", "REQ-PARTICIPANT")
                    .with("PARTSTAT", Answer::None.written())
                    .with("RSVP", "TRUE"),
            );
        }
    }
}

pub(crate) fn trigger(minutes: i64) -> String {
    let sign = if minutes > 0 { "-" } else { "" };
    let minutes = minutes.abs();
    match minutes {
        0 => "PT0S".to_string(),
        m if m % (24 * 60) == 0 => format!("{sign}P{}D", m / (24 * 60)),
        m if m % 60 == 0 => format!("{sign}PT{}H", m / 60),
        m => format!("{sign}PT{m}M"),
    }
}

/// `at` as iCalendar's stamps have it, in UTC.
pub(crate) fn stamp(at: Timestamp) -> String {
    let utc = jiff::tz::Offset::UTC.to_datetime(at);
    When::At(utc, Zone::Utc).value()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ics;

    fn event(lines: &str) -> Event {
        let ics = format!("BEGIN:VEVENT\nUID:1\n{lines}\nEND:VEVENT");
        Event::read(&ics::parse(ics.as_bytes()).unwrap().children[0]).unwrap()
    }

    #[test]
    fn an_event_without_an_end_has_one_all_the_same() {
        let day = event("DTSTART;VALUE=DATE:20261224");
        assert_eq!(day.end.value(), "20261225");
        // Some apps end a day's event on the day itself.
        let same = event("DTSTART;VALUE=DATE:20261224\nDTEND;VALUE=DATE:20261224");
        assert_eq!(same.end.value(), "20261225");
        let lasts = event("DTSTART:20261224T100000Z\nDURATION:PT1H30M");
        assert_eq!(lasts.end.value(), "20261224T113000Z");
        let moment = event("DTSTART:20261224T100000Z");
        assert_eq!(moment.end, moment.start);
    }

    #[test]
    fn reminders_are_minutes_before_the_start() {
        let e = event(
            "DTSTART:20261224T100000Z\n\
BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:-PT15M\nEND:VALARM\n\
BEGIN:VALARM\nACTION:AUDIO\nTRIGGER:-P1DT2H\nEND:VALARM\n\
BEGIN:VALARM\nACTION:EMAIL\nTRIGGER:-PT5M\nEND:VALARM\n\
BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER;VALUE=DATE-TIME:20261224T090000Z\nEND:VALARM",
        );
        assert_eq!(e.alarms, [15, 26 * 60]);
        assert_eq!(trigger(15), "-PT15M");
        assert_eq!(trigger(120), "-PT2H");
        assert_eq!(trigger(2880), "-P2D");
        assert_eq!(trigger(0), "PT0S");
        assert_eq!(duration(&trigger(-30)).unwrap().as_mins(), 30);
    }

    #[test]
    fn guests_are_read_with_their_answers() {
        let e = event(
            "DTSTART:20261224T100000Z\nORGANIZER;CN=Ann:mailto:ann@example.com\n\
ATTENDEE;CN=Ann;PARTSTAT=ACCEPTED:mailto:ann@example.com\n\
ATTENDEE;PARTSTAT=TENTATIVE;ROLE=OPT-PARTICIPANT:MAILTO:Bob@Example.com\n\
ATTENDEE;CUTYPE=ROOM:mailto:room@example.com",
        );
        assert_eq!(e.guests.len(), 2);
        assert!(e.guests[1].optional);
        let me = |m: &str| vec![m.to_string()];
        assert_eq!(e.my_answer(&me("bob@example.com")), Some(Answer::Maybe));
        assert_eq!(e.my_answer(&me("ann@example.com")), None);
        assert!(e.is_mine(&me("ann@example.com")));
        assert_eq!(e.my_answer(&me("eve@example.com")), None);
    }

    #[test]
    fn the_link_to_join_is_a_call_s() {
        let join = |lines: &str| event(&format!("DTSTART:20261224T100000Z\n{lines}")).join();
        assert_eq!(
            join(
                "DESCRIPTION:Agenda https://example.com/a\\nJoin https://us02web.zoom.us/j/1?pwd=x."
            ),
            Some("https://us02web.zoom.us/j/1?pwd=x.".into())
        );
        assert_eq!(join("URL:https://example.com/page"), None);
        assert_eq!(join("LOCATION:https://notzoom.us/j/1"), None);
    }

    #[test]
    fn categories_may_hold_a_comma() {
        let e = event("DTSTART:20261224T100000Z\nCATEGORIES:Work,Home\\, garden\nCATEGORIES:Red");
        assert_eq!(e.categories, ["Work", "Home, garden", "Red"]);
    }
}
