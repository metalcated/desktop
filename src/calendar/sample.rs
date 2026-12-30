//! The calendars of the sample mail (`MIRADOR_DEMO`): a few weeks with something of
//! everything, around today.

use mirador_calendar::book::{Book, COLORS};
use mirador_calendar::event::{Draft, Person};
use mirador_calendar::jiff::Timestamp;
use mirador_calendar::jiff::civil::Weekday;
use mirador_calendar::jiff::tz::TimeZone;
use mirador_calendar::object::Object;
use mirador_calendar::time::When;

use super::form::{at_minute, local_zone};
use super::layout::{plus, week_start};

/// One event: the day of this week it is on (Monday is 0), when it starts and ends in
/// minutes, or none for a whole day.
struct Line {
    calendar: usize,
    day: i64,
    minutes: Option<(i32, i32)>,
    title: &'static str,
    place: &'static str,
    rule: Option<&'static str>,
}

const fn at(
    calendar: usize,
    day: i64,
    minutes: (i32, i32),
    title: &'static str,
    place: &'static str,
) -> Line {
    Line {
        calendar,
        day,
        minutes: Some(minutes),
        title,
        place,
        rule: None,
    }
}

const fn hm(hour: i32, minute: i32) -> i32 {
    hour * 60 + minute
}

const CALENDARS: [(&str, u32); 4] = [
    ("Work", COLORS[0]),
    ("Personal", COLORS[2]),
    ("Family", COLORS[3]),
    ("Holidays", COLORS[4]),
];

const LINES: [Line; 18] = [
    Line {
        rule: Some("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR"),
        ..at(0, -14, (hm(9, 30), hm(9, 45)), "Standup", "")
    },
    Line {
        rule: Some("FREQ=WEEKLY;INTERVAL=2"),
        ..at(0, -13, (hm(14, 0), hm(15, 0)), "Design review", "Room 4")
    },
    at(
        0,
        0,
        (hm(11, 0), hm(12, 0)),
        "Roadmap for next quarter",
        "Room 2",
    ),
    at(
        0,
        1,
        (hm(13, 0), hm(13, 45)),
        "Interview: product designer",
        "",
    ),
    at(0, 2, (hm(10, 0), hm(11, 30)), "Launch rehearsal", "Studio"),
    at(0, 2, (hm(10, 30), hm(11, 0)), "Budget with Priya", ""),
    at(0, 3, (hm(15, 0), hm(16, 0)), "One to one with Theo", ""),
    at(0, 4, (hm(16, 0), hm(17, 0)), "Friday demos", "Kitchen"),
    at(0, 9, (hm(10, 0), hm(12, 0)), "Planning", "Room 2"),
    Line {
        rule: Some("FREQ=WEEKLY;BYDAY=TU,TH"),
        ..at(1, -13, (hm(7, 0), hm(7, 50)), "Run", "River path")
    },
    at(
        1,
        1,
        (hm(19, 0), hm(21, 0)),
        "Dinner with Ines",
        "Trattoria Lupo",
    ),
    at(1, 3, (hm(12, 30), hm(13, 15)), "Dentist", "12 Mill Street"),
    at(1, 5, (hm(10, 0), hm(11, 0)), "Farmers’ market", ""),
    at(
        2,
        0,
        (hm(17, 30), hm(18, 30)),
        "Swimming lesson",
        "City pool",
    ),
    at(2, 6, (hm(13, 0), hm(16, 0)), "Lunch at Grandma’s", ""),
    Line {
        minutes: None,
        ..at(2, 11, (0, 0), "Lou’s birthday", "")
    },
    Line {
        minutes: None,
        ..at(1, 4, (0, 0), "Weekend in the mountains", "Cabin")
    },
    Line {
        minutes: None,
        ..at(3, 14, (0, 0), "Public holiday", "")
    },
];

pub fn book(here: &TimeZone) -> Book {
    let mut book = Book::default();
    let ids: Vec<String> = CALENDARS
        .iter()
        .map(|(name, color)| book.add_here(name, *color).0)
        .collect();
    let now = Timestamp::now();
    let monday = week_start(now.to_zoned(here.clone()).date(), Weekday::Monday);
    let zone = local_zone(here);
    for (n, line) in LINES.iter().enumerate() {
        let day = plus(monday, line.day);
        let (start, end) = match line.minutes {
            Some((from, to)) => (
                When::At(at_minute(day, from), zone.clone()),
                When::At(at_minute(day, to), zone.clone()),
            ),
            None => {
                let days = if line.title.starts_with("Weekend") {
                    3
                } else {
                    1
                };
                (When::Day(day), When::Day(plus(day, days)))
            }
        };
        let mut draft = Draft::new(start, end);
        draft.title = line.title.into();
        draft.place = line.place.into();
        draft.rule = line.rule.map(str::to_string);
        if line.minutes.is_some() {
            draft.alarms = vec![15];
        }
        if line.title == "Launch rehearsal" {
            draft.link = "https://meet.example.com/launch".into();
            draft.notes = "Bring the final script. We record the second run.".into();
            draft.guests = [("Priya Shah", "priya"), ("Theo Martin", "theo")]
                .map(|(name, user)| Person {
                    name: Some(name.into()),
                    email: format!("{user}@example.com"),
                })
                .to_vec();
        }
        let object = Object::new(&draft, &format!("sample-{n}@example.com"), None, now);
        book.add_object(&ids[line.calendar], &object, None, here)
            .ok();
    }
    book
}
