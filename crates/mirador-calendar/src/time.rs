//! When things are: a day, or a clock time in a time zone, as iCalendar writes them
//! (`DTSTART;TZID=America/New_York:20261217T090000`).
//!
//! A zone is known by its IANA name, by the name Windows and Outlook give it ("Eastern
//! Standard Time"), or, failing both, by the file's own description of it (`VTIMEZONE`).

use std::collections::HashMap;

use jiff::civil::{Date, DateTime, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use serde::{Deserialize, Serialize};

use crate::ics::{Component, Prop};

/// Which clock a time is read on.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Zone {
    /// The same clock time wherever one is.
    Floating,
    Utc,
    /// By the file's name for it (TZID).
    Named(String),
}

/// The start or end of an event.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum When {
    Day(Date),
    At(DateTime, Zone),
}

impl When {
    pub fn is_day(&self) -> bool {
        matches!(self, When::Day(_))
    }

    /// Its date and clock time where it is; midnight for a day.
    pub fn civil(&self) -> DateTime {
        match self {
            When::Day(day) => day.at(0, 0, 0, 0),
            When::At(at, _) => *at,
        }
    }

    /// The same kind of time, on the same clock, at `civil`.
    pub fn at(&self, civil: DateTime) -> When {
        match self {
            When::Day(_) => When::Day(civil.date()),
            When::At(_, zone) => When::At(civil, zone.clone()),
        }
    }

    /// The moment it is. A day, and a floating time, are on `here`'s clock.
    pub fn moment(&self, zones: &Zones, here: &TimeZone) -> Timestamp {
        moment(self.civil(), &zones.of(self, here))
    }

    pub fn read(prop: &Prop) -> Option<When> {
        Self::read_value(prop.value.trim(), prop)
    }

    /// Reads one value of a property that can hold several (EXDATE, RDATE).
    pub fn read_value(value: &str, prop: &Prop) -> Option<When> {
        // An RDATE can be a period: its start.
        let value = value.split('/').next()?.trim();
        if value.len() == 8 {
            return date(value).map(When::Day);
        }
        if let Some(utc) = value.strip_suffix(['Z', 'z']) {
            return Some(When::At(clock(utc)?, Zone::Utc));
        }
        let at = clock(value)?;
        // A day written with a time all the same.
        if prop.is_param("VALUE", "DATE") {
            return Some(When::Day(at.date()));
        }
        Some(When::At(
            at,
            match prop.param("TZID") {
                Some(name) if is_utc(&name) => Zone::Utc,
                Some(name) if !name.trim().is_empty() => Zone::Named(name),
                _ => Zone::Floating,
            },
        ))
    }

    /// The property `name` that says this.
    pub fn write(&self, name: &str) -> Prop {
        match self {
            When::Day(_) => Prop::new(name, self.value()).with("VALUE", "DATE"),
            When::At(_, Zone::Named(zone)) => Prop::new(name, self.value()).with("TZID", zone),
            When::At(..) => Prop::new(name, self.value()),
        }
    }

    /// The value alone.
    pub fn value(&self) -> String {
        match self {
            When::Day(day) => day.strftime("%Y%m%d").to_string(),
            When::At(at, zone) => {
                let z = if *zone == Zone::Utc { "Z" } else { "" };
                format!("{}{z}", at.strftime("%Y%m%dT%H%M%S"))
            }
        }
    }
}

fn is_utc(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_uppercase().as_str(),
        "UTC" | "GMT" | "ETC/UTC" | "ETC/GMT" | "Z"
    )
}

/// Years of four digits, as iCalendar has them, well inside what can be reckoned with.
fn real(day: Date) -> Option<Date> {
    (1..=9998).contains(&day.year()).then_some(day)
}

fn date(value: &str) -> Option<Date> {
    if value.len() != 8 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let day = Date::new(
        value[..4].parse().ok()?,
        value[4..6].parse().ok()?,
        value[6..].parse().ok()?,
    );
    real(day.ok()?)
}

fn clock(value: &str) -> Option<DateTime> {
    let (day, time) = value.split_once(['T', 't'])?;
    if !(4..=6).contains(&time.len()) || !time.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let field = |at: usize| time.get(at..at + 2).unwrap_or("0").parse::<i8>().ok();
    // A leap second (60) is the last one there is on a clock here.
    let time = Time::new(field(0)?, field(2)?, field(4)?.min(59), 0).ok()?;
    Some(date(day)?.to_datetime(time))
}

/// The moment a clock in `zone` shows `civil`: the first of two where clocks go back, and as
/// long after the gap as `civil` is into it where they go forward.
pub fn moment(civil: DateTime, zone: &TimeZone) -> Timestamp {
    zone.to_ambiguous_timestamp(civil)
        .compatible()
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

/// The zones a file names, each with its rules.
#[derive(Clone, Debug, Default)]
pub struct Zones(HashMap<String, TimeZone>);

impl Zones {
    /// Every zone described or named in `root`.
    pub fn of_file(root: &Component) -> Self {
        let mut zones = HashMap::new();
        for described in root.kids("VTIMEZONE") {
            let Some(name) = described.prop("TZID").map(|p| p.value.clone()) else {
                continue;
            };
            let zone = known(&name)
                .or_else(|| known(&described.text("X-LIC-LOCATION")?))
                .or_else(|| described_zone(described));
            if let Some(zone) = zone {
                zones.insert(name, zone);
            }
        }
        for prop in root.children.iter().flat_map(|c| &c.props) {
            if let Some(name) = prop.param("TZID")
                && !zones.contains_key(&name)
                && let Some(zone) = known(&name)
            {
                zones.insert(name, zone);
            }
        }
        Zones(zones)
    }

    /// The zone a time is in; `here` for a day, a floating time and a zone nobody knows.
    pub fn of(&self, when: &When, here: &TimeZone) -> TimeZone {
        match when {
            When::At(_, Zone::Utc) => TimeZone::UTC,
            When::At(_, Zone::Named(name)) => self
                .0
                .get(name)
                .cloned()
                .or_else(|| known(name))
                .unwrap_or_else(|| here.clone()),
            _ => here.clone(),
        }
    }
}

/// A zone by its IANA name (some apps write a path before it) or by Windows' name for it.
pub fn known(name: &str) -> Option<TimeZone> {
    let name = name.trim().trim_matches('/');
    if name.is_empty() {
        return None;
    }
    if is_utc(name) {
        return Some(TimeZone::UTC);
    }
    if let Ok(zone) = TimeZone::get(name) {
        return Some(zone);
    }
    // "freeassociation.sourceforge.net/America/New_York": the last two or three parts.
    let parts: Vec<&str> = name.split('/').collect();
    for take in [3, 2] {
        if parts.len() > take
            && let Ok(zone) = TimeZone::get(&parts[parts.len() - take..].join("/"))
        {
            return Some(zone);
        }
    }
    let windows = WINDOWS
        .iter()
        .find(|(theirs, _)| theirs.eq_ignore_ascii_case(name))?;
    TimeZone::get(windows.1).ok()
}

/// Windows' name for a zone, for a server that knows no other: its own, or that of one that
/// goes by the same clock around `year`.
pub(crate) fn windows(zone: &TimeZone, year: i16) -> Option<String> {
    let name = zone.iana_name();
    if *zone == TimeZone::UTC || name.is_some_and(is_utc) {
        return Some("UTC".into());
    }
    if let Some((own, _)) = WINDOWS.iter().find(|(_, theirs)| Some(*theirs) == name) {
        return Some(own.to_string());
    }
    // Twice a month for two years: the clocks go forward and back in different weeks.
    let days: Vec<Timestamp> = (0..24)
        .flat_map(|month| [1, 15].map(|day| (month, day)))
        .filter_map(|(month, day)| {
            let date = Date::new(year + month / 12, (month % 12 + 1) as i8, day);
            Some(moment(date.ok()?.at(12, 0, 0, 0), &TimeZone::UTC))
        })
        .collect();
    let same = |other: &TimeZone| {
        days.iter()
            .all(|at| other.to_offset(*at) == zone.to_offset(*at))
    };
    WINDOWS
        .iter()
        .find(|(_, theirs)| TimeZone::get(theirs).is_ok_and(|other| same(&other)))
        .map(|(own, _)| own.to_string())
}

/// A zone from the file's own description: its standard and daylight times as they are now,
/// put as a POSIX rule.
fn described_zone(zone: &Component) -> Option<TimeZone> {
    struct Part {
        start: DateTime,
        /// Minutes east of UTC.
        to: i32,
        rule: Option<(i8, i8, Weekday)>,
    }
    let part = |c: &Component| {
        let said = |name: &str| c.prop(name).map(|p| p.value.trim().to_string());
        Some(Part {
            start: clock(&said("DTSTART")?)?,
            to: offset(&said("TZOFFSETTO")?)?,
            rule: said("RRULE").and_then(|r| yearly(&r)),
        })
    };
    // The newest of each: a file may tell the zone's whole history.
    let newest = |name: &str| zone.kids(name).filter_map(part).max_by_key(|p| p.start);
    let standard = newest("STANDARD")?;
    let std = format!("<STD>{}", posix_offset(standard.to));
    let fixed = || TimeZone::posix(&std).ok();
    let Some(daylight) = newest("DAYLIGHT") else {
        return fixed();
    };
    let (Some(summer), Some(winter)) = (daylight.rule, standard.rule) else {
        return fixed();
    };
    let change = |(month, nth, day): (i8, i8, Weekday), at: Time| {
        let nth = if nth < 0 { 5 } else { nth };
        let day = day.to_sunday_zero_offset();
        format!("M{month}.{nth}.{day}/{}:{:02}", at.hour(), at.minute())
    };
    TimeZone::posix(&format!(
        "{std}<DST>{},{},{}",
        posix_offset(daylight.to),
        change(summer, daylight.start.time()),
        change(winter, standard.start.time()),
    ))
    .ok()
    .or_else(fixed)
}

/// "+0530", "-0500" or "-050000", in minutes.
fn offset(value: &str) -> Option<i32> {
    let sign = match value.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let field = |at: usize| value.get(at..at + 2)?.parse::<i32>().ok();
    let minutes = field(1)? * 60 + field(3)?;
    (minutes < 24 * 60).then_some(sign * minutes)
}

/// POSIX counts west of UTC.
fn posix_offset(minutes: i32) -> String {
    let sign = if minutes > 0 { "-" } else { "" };
    let minutes = minutes.abs();
    format!("{sign}{}:{:02}", minutes / 60, minutes % 60)
}

/// A yearly rule's month, which weekday of it (-1 the last), and the weekday.
fn yearly(rule: &str) -> Option<(i8, i8, Weekday)> {
    let part = |key: &str| {
        rule.split(';')
            .filter_map(|p| p.split_once('='))
            .find(|(k, _)| k.trim().eq_ignore_ascii_case(key))
            .map(|(_, v)| v.trim())
    };
    let month = part("BYMONTH")?.parse().ok()?;
    let by_day = part("BYDAY")?;
    let (nth, day) = by_day.split_at_checked(by_day.len().checked_sub(2)?)?;
    let day = weekday(day)?;
    let nth: i8 = match nth.trim_start_matches('+') {
        // "SU" with days of the month 8 to 14 is the second Sunday.
        "" => {
            let first: i8 = part("BYMONTHDAY")?.split(',').next()?.parse().ok()?;
            (first - 1) / 7 + 1
        }
        nth => nth.parse().ok()?,
    };
    ((1..=12).contains(&month) && (-1..=5).contains(&nth) && nth != 0).then_some((month, nth, day))
}

pub(crate) fn weekday(name: &str) -> Option<Weekday> {
    Some(match name.trim().to_ascii_uppercase().as_str() {
        "MO" => Weekday::Monday,
        "TU" => Weekday::Tuesday,
        "WE" => Weekday::Wednesday,
        "TH" => Weekday::Thursday,
        "FR" => Weekday::Friday,
        "SA" => Weekday::Saturday,
        "SU" => Weekday::Sunday,
        _ => return None,
    })
}

pub(crate) fn weekday_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "MO",
        Weekday::Tuesday => "TU",
        Weekday::Wednesday => "WE",
        Weekday::Thursday => "TH",
        Weekday::Friday => "FR",
        Weekday::Saturday => "SA",
        Weekday::Sunday => "SU",
    }
}

/// The description (`VTIMEZONE`) of the IANA zone `name` as it is around `year`, for a file
/// with times in it: a server or an app that does not know the name reads it from there.
pub fn describe(name: &str, year: i16) -> Option<Component> {
    let zone = known(name)?;
    let mut out = Component::new("VTIMEZONE");
    out.props.push(Prop::new("TZID", name));
    let from = moment(Date::new(year, 1, 1).ok()?.at(0, 0, 0, 0), &zone);
    let until = moment(Date::new(year + 1, 1, 1).ok()?.at(0, 0, 0, 0), &zone);
    let changes: Vec<_> = zone
        .following(from)
        .take_while(|c| c.timestamp() < until)
        .collect();
    let part = |name: &str, start: DateTime, from: i32, to: i32| {
        let mut part = Component::new(name);
        part.props.push(Prop::new(
            "DTSTART",
            start.strftime("%Y%m%dT%H%M%S").to_string(),
        ));
        part.props
            .push(Prop::new("TZOFFSETFROM", written_offset(from)));
        part.props.push(Prop::new("TZOFFSETTO", written_offset(to)));
        part
    };
    if changes.len() != 2 {
        // No daylight time (or something rarer): the offset it begins the year with.
        let to = zone.to_offset(from).seconds();
        let start = Date::constant(1970, 1, 1).at(0, 0, 0, 0);
        out.children.push(part("STANDARD", start, to, to));
        return Some(out);
    }
    let mut before = zone.to_offset(from).seconds();
    for change in &changes {
        let after = change.offset().seconds();
        // On the clock as it was until then.
        let start = jiff::tz::Offset::from_seconds(before)
            .ok()?
            .to_datetime(change.timestamp());
        let kind = if change.dst().is_dst() {
            "DAYLIGHT"
        } else {
            "STANDARD"
        };
        let mut part = part(kind, start, before, after);
        let day = start.date();
        // "Last Sunday" where a week later is another month's, else "second Sunday".
        let last = day.checked_add(7.days()).ok()?.month() != day.month();
        let nth = if last { -1 } else { (day.day() - 1) / 7 + 1 };
        part.props.push(Prop::new(
            "RRULE",
            format!(
                "FREQ=YEARLY;BYMONTH={};BYDAY={nth}{}",
                day.month(),
                weekday_name(day.weekday())
            ),
        ));
        out.children.push(part);
        before = after;
    }
    Some(out)
}

fn written_offset(seconds: i32) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.abs() / 60;
    format!("{sign}{:02}{:02}", minutes / 60, minutes % 60)
}

/// Windows' names for time zones, as Outlook and Exchange write them, with the zone Unicode's
/// CLDR takes each for.
const WINDOWS: &[(&str, &str)] = &[
    ("Dateline Standard Time", "Etc/GMT+12"),
    ("UTC-11", "Etc/GMT+11"),
    ("Aleutian Standard Time", "America/Adak"),
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("Marquesas Standard Time", "Pacific/Marquesas"),
    ("Alaskan Standard Time", "America/Anchorage"),
    ("UTC-09", "Etc/GMT+9"),
    ("Pacific Standard Time (Mexico)", "America/Tijuana"),
    ("UTC-08", "Etc/GMT+8"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("Mountain Standard Time (Mexico)", "America/Mazatlan"),
    ("Mountain Standard Time", "America/Denver"),
    ("Yukon Standard Time", "America/Whitehorse"),
    ("Central America Standard Time", "America/Guatemala"),
    ("Central Standard Time", "America/Chicago"),
    ("Easter Island Standard Time", "Pacific/Easter"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"),
    ("Canada Central Standard Time", "America/Regina"),
    ("SA Pacific Standard Time", "America/Bogota"),
    ("Eastern Standard Time (Mexico)", "America/Cancun"),
    ("Eastern Standard Time", "America/New_York"),
    ("Haiti Standard Time", "America/Port-au-Prince"),
    ("Cuba Standard Time", "America/Havana"),
    ("US Eastern Standard Time", "America/Indiana/Indianapolis"),
    ("Turks And Caicos Standard Time", "America/Grand_Turk"),
    ("Paraguay Standard Time", "America/Asuncion"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("Venezuela Standard Time", "America/Caracas"),
    ("Central Brazilian Standard Time", "America/Cuiaba"),
    ("SA Western Standard Time", "America/La_Paz"),
    ("Pacific SA Standard Time", "America/Santiago"),
    ("Newfoundland Standard Time", "America/St_Johns"),
    ("Tocantins Standard Time", "America/Araguaina"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("SA Eastern Standard Time", "America/Cayenne"),
    ("Argentina Standard Time", "America/Argentina/Buenos_Aires"),
    ("Greenland Standard Time", "America/Nuuk"),
    ("Montevideo Standard Time", "America/Montevideo"),
    ("Magallanes Standard Time", "America/Punta_Arenas"),
    ("Saint Pierre Standard Time", "America/Miquelon"),
    ("Bahia Standard Time", "America/Bahia"),
    ("UTC-02", "Etc/GMT+2"),
    ("Azores Standard Time", "Atlantic/Azores"),
    ("Cape Verde Standard Time", "Atlantic/Cape_Verde"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("Sao Tome Standard Time", "Africa/Sao_Tome"),
    ("Morocco Standard Time", "Africa/Casablanca"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("Jordan Standard Time", "Asia/Amman"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("Middle East Standard Time", "Asia/Beirut"),
    ("Egypt Standard Time", "Africa/Cairo"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("Syria Standard Time", "Asia/Damascus"),
    ("West Bank Standard Time", "Asia/Hebron"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("FLE Standard Time", "Europe/Kyiv"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("South Sudan Standard Time", "Africa/Juba"),
    ("Kaliningrad Standard Time", "Europe/Kaliningrad"),
    ("Sudan Standard Time", "Africa/Khartoum"),
    ("Libya Standard Time", "Africa/Tripoli"),
    ("Namibia Standard Time", "Africa/Windhoek"),
    ("Arabic Standard Time", "Asia/Baghdad"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Arab Standard Time", "Asia/Riyadh"),
    ("Belarus Standard Time", "Europe/Minsk"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("E. Africa Standard Time", "Africa/Nairobi"),
    ("Volgograd Standard Time", "Europe/Volgograd"),
    ("Iran Standard Time", "Asia/Tehran"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("Astrakhan Standard Time", "Europe/Astrakhan"),
    ("Azerbaijan Standard Time", "Asia/Baku"),
    ("Russia Time Zone 3", "Europe/Samara"),
    ("Mauritius Standard Time", "Indian/Mauritius"),
    ("Saratov Standard Time", "Europe/Saratov"),
    ("Georgian Standard Time", "Asia/Tbilisi"),
    ("Caucasus Standard Time", "Asia/Yerevan"),
    ("Afghanistan Standard Time", "Asia/Kabul"),
    ("West Asia Standard Time", "Asia/Tashkent"),
    ("Qyzylorda Standard Time", "Asia/Qyzylorda"),
    ("Ekaterinburg Standard Time", "Asia/Yekaterinburg"),
    ("Pakistan Standard Time", "Asia/Karachi"),
    ("India Standard Time", "Asia/Kolkata"),
    ("Sri Lanka Standard Time", "Asia/Colombo"),
    ("Nepal Standard Time", "Asia/Kathmandu"),
    ("Central Asia Standard Time", "Asia/Bishkek"),
    ("Bangladesh Standard Time", "Asia/Dhaka"),
    ("Omsk Standard Time", "Asia/Omsk"),
    ("Myanmar Standard Time", "Asia/Yangon"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("Altai Standard Time", "Asia/Barnaul"),
    ("W. Mongolia Standard Time", "Asia/Hovd"),
    ("North Asia Standard Time", "Asia/Krasnoyarsk"),
    ("N. Central Asia Standard Time", "Asia/Novosibirsk"),
    ("Tomsk Standard Time", "Asia/Tomsk"),
    ("China Standard Time", "Asia/Shanghai"),
    ("North Asia East Standard Time", "Asia/Irkutsk"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("W. Australia Standard Time", "Australia/Perth"),
    ("Taipei Standard Time", "Asia/Taipei"),
    ("Ulaanbaatar Standard Time", "Asia/Ulaanbaatar"),
    ("Aus Central W. Standard Time", "Australia/Eucla"),
    ("Transbaikal Standard Time", "Asia/Chita"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("North Korea Standard Time", "Asia/Pyongyang"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Yakutsk Standard Time", "Asia/Yakutsk"),
    ("Cen. Australia Standard Time", "Australia/Adelaide"),
    ("AUS Central Standard Time", "Australia/Darwin"),
    ("E. Australia Standard Time", "Australia/Brisbane"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("West Pacific Standard Time", "Pacific/Port_Moresby"),
    ("Tasmania Standard Time", "Australia/Hobart"),
    ("Vladivostok Standard Time", "Asia/Vladivostok"),
    ("Lord Howe Standard Time", "Australia/Lord_Howe"),
    ("Bougainville Standard Time", "Pacific/Bougainville"),
    ("Russia Time Zone 10", "Asia/Srednekolymsk"),
    ("Magadan Standard Time", "Asia/Magadan"),
    ("Norfolk Standard Time", "Pacific/Norfolk"),
    ("Sakhalin Standard Time", "Asia/Sakhalin"),
    ("Central Pacific Standard Time", "Pacific/Guadalcanal"),
    ("Russia Time Zone 11", "Asia/Kamchatka"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
    ("UTC+12", "Etc/GMT-12"),
    ("Fiji Standard Time", "Pacific/Fiji"),
    ("Chatham Islands Standard Time", "Pacific/Chatham"),
    ("UTC+13", "Etc/GMT-13"),
    ("Tonga Standard Time", "Pacific/Tongatapu"),
    ("Samoa Standard Time", "Pacific/Apia"),
    ("Line Islands Standard Time", "Pacific/Kiritimati"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ics;
    use jiff::civil::{date as day, datetime};

    fn prop(line: &str) -> Prop {
        let ics = format!("BEGIN:VEVENT\n{line}\nEND:VEVENT");
        ics::parse(ics.as_bytes()).unwrap().children[0].props[0].clone()
    }

    fn utc(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn each_way_of_writing_a_time_is_read_and_written_again() {
        for line in [
            "DTSTART;VALUE=DATE:20261224",
            "DTSTART:20261224T100000Z",
            "DTSTART:20261224T100000",
            "DTSTART;TZID=Europe/Berlin:20261224T100000",
        ] {
            let read = When::read(&prop(line)).unwrap();
            let mut event = Component::new("VEVENT");
            event.props.push(read.write("DTSTART"));
            assert_eq!(event.write().lines().nth(1), Some(line));
        }
        for bad in ["DTSTART:20261340", "DTSTART:tomorrow", "DTSTART:2026日日"] {
            assert_eq!(When::read(&prop(bad)), None, "{bad}");
        }
    }

    #[test]
    fn a_zone_is_known_by_any_of_its_names() {
        for name in [
            "America/New_York",
            "/freeassociation.sourceforge.net/America/New_York",
            "/mozilla.org/20050126_1/America/New_York",
            "Eastern Standard Time",
        ] {
            let at = moment(datetime(2026, 7, 15, 9, 0, 0, 0), &known(name).unwrap());
            assert_eq!(at, utc("2026-07-15T13:00:00Z"), "{name}");
        }
        assert!(known("Nowhere/Special").is_none());
    }

    #[test]
    fn every_windows_zone_is_one_this_system_has() {
        for (theirs, ours) in WINDOWS {
            assert!(TimeZone::get(ours).is_ok(), "{theirs}: {ours}");
        }
    }

    #[test]
    fn a_zone_nobody_knows_is_read_from_the_file() {
        let ics = "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:Our office\n\
BEGIN:STANDARD\nDTSTART:16010101T020000\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\n\
RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=1SU;BYMONTH=11\nEND:STANDARD\n\
BEGIN:DAYLIGHT\nDTSTART:16010101T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\n\
RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=2SU;BYMONTH=3\nEND:DAYLIGHT\nEND:VTIMEZONE\nEND:VCALENDAR";
        let root = ics::parse(ics.as_bytes()).unwrap();
        let zones = Zones::of_file(&root);
        let at = |civil| {
            When::At(civil, Zone::Named("Our office".into())).moment(&zones, &TimeZone::UTC)
        };
        assert_eq!(
            at(datetime(2026, 7, 15, 9, 0, 0, 0)),
            utc("2026-07-15T13:00:00Z")
        );
        assert_eq!(
            at(datetime(2026, 12, 15, 9, 0, 0, 0)),
            utc("2026-12-15T14:00:00Z")
        );
        // The day clocks go forward: 01:59 is still winter, 03:00 summer.
        assert_eq!(
            at(datetime(2026, 3, 8, 1, 59, 0, 0)),
            utc("2026-03-08T06:59:00Z")
        );
        assert_eq!(
            at(datetime(2026, 3, 8, 3, 0, 0, 0)),
            utc("2026-03-08T07:00:00Z")
        );
    }

    /// What `describe` writes, read by a reader that does not know the name, gives the same
    /// moments all year.
    #[test]
    fn a_described_zone_says_what_the_zone_does() {
        for name in [
            "America/New_York",
            "Europe/Berlin",
            "Asia/Kolkata",
            "Australia/Sydney",
            "Asia/Tokyo",
            "Pacific/Auckland",
            "America/St_Johns",
        ] {
            let zone = known(name).unwrap();
            let read = described_zone(&describe(name, 2026).unwrap()).unwrap();
            let mut at = day(2026, 1, 1).at(12, 0, 0, 0);
            while at.year() == 2026 {
                assert_eq!(moment(at, &zone), moment(at, &read), "{name} {at}");
                at = at.checked_add(1.day()).unwrap();
            }
        }
    }
}
