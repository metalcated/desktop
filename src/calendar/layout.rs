//! Where events go on the calendar's grids, worked out apart from how they are drawn.

use mirador_calendar::jiff::civil::{Date, Weekday};
use mirador_calendar::jiff::{ToSpan as _, tz::TimeZone};
use mirador_calendar::object::Occurrence;

pub const DAY: i32 = 24 * 60;
/// An event shorter than this is drawn as if it took this long, so its title shows.
pub const SHORTEST: i32 = 30;

pub fn plus(day: Date, days: i64) -> Date {
    day.checked_add(days.days()).unwrap_or(day)
}

pub fn between(from: Date, to: Date) -> i64 {
    from.until(to).map_or(0, |span| span.get_days() as i64)
}

pub fn month_start(day: Date) -> Date {
    day.first_of_month()
}

pub fn plus_months(day: Date, months: i64) -> Date {
    day.checked_add(months.months()).unwrap_or(day)
}

/// The first day of the week `day` is in.
pub fn week_start(day: Date, first: Weekday) -> Date {
    plus(day, -i64::from(day.weekday().since(first)))
}

/// The six weeks a month is drawn as, from the week its first day is in.
pub fn month_grid(month: Date, first: Weekday) -> Date {
    week_start(month_start(month), first)
}

/// The days an event is on: the first, and the last (that one too).
pub fn days_of(at: &Occurrence, here: &TimeZone) -> (Date, Date) {
    if let Some((first, end)) = at.days {
        return (first, plus(end, -1).max(first));
    }
    let start = at.start.to_zoned(here.clone()).datetime();
    let end = at.end.to_zoned(here.clone()).datetime();
    // One that ends at midnight is not on the day that starts then.
    let last = if end.time() == Date::constant(2000, 1, 1).at(0, 0, 0, 0).time() && end > start {
        plus(end.date(), -1)
    } else {
        end.date()
    };
    (start.date(), last.max(start.date()))
}

/// Whether it is drawn above the hours: whole days, or a day long and more.
pub fn is_long(at: &Occurrence) -> bool {
    at.days.is_some() || at.end.duration_since(at.start).as_hours() >= 24
}

/// Its minutes on `day` (the first, and the one after the last), when it is on it.
pub fn minutes_on(at: &Occurrence, day: Date, here: &TimeZone) -> Option<(i32, i32)> {
    let (first, last) = days_of(at, here);
    if day < first || day > last {
        return None;
    }
    let minute = |time: mirador_calendar::jiff::Timestamp| {
        let time = time.to_zoned(here.clone()).time();
        i32::from(time.hour()) * 60 + i32::from(time.minute())
    };
    let from = if day == first { minute(at.start) } else { 0 };
    let to = if day == last && !ends_at_midnight(at, here) {
        minute(at.end)
    } else {
        DAY
    };
    // A clock set back can have it end before it starts.
    Some((from, to.max(from)))
}

fn ends_at_midnight(at: &Occurrence, here: &TimeZone) -> bool {
    let end = at.end.to_zoned(here.clone()).time();
    at.end > at.start && end.hour() == 0 && end.minute() == 0
}

/// A place beside the others at the same time: its column, how many columns there are, and
/// how many it can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beside {
    pub column: usize,
    pub of: usize,
    pub wide: usize,
}

/// Puts events that overlap side by side. `times` are minutes, in order of start.
pub fn beside(times: &[(i32, i32)]) -> Vec<Beside> {
    let shown = |(from, to): (i32, i32)| (from, to.max(from + SHORTEST));
    let mut places = vec![
        Beside {
            column: 0,
            of: 1,
            wide: 1
        };
        times.len()
    ];
    let mut start = 0;
    while start < times.len() {
        // Those that hang together: each starts before one before it ends.
        let mut end = start;
        let mut until = i32::MIN;
        while end < times.len() && (end == start || times[end].0 < until) {
            until = until.max(shown(times[end]).1);
            end += 1;
        }
        // Each in the first column that is free by then.
        let mut columns: Vec<i32> = Vec::new();
        for i in start..end {
            let (from, to) = shown(times[i]);
            let column = columns.iter().position(|busy| *busy <= from);
            let column = column.unwrap_or_else(|| {
                columns.push(0);
                columns.len() - 1
            });
            columns[column] = to;
            places[i].column = column;
        }
        for i in start..end {
            let (from, to) = shown(times[i]);
            // As far to the right as nothing else is at that time.
            let next = (start..end)
                .filter(|&j| j != i && places[j].column > places[i].column)
                .filter(|&j| {
                    let (f, t) = shown(times[j]);
                    f < to && from < t
                })
                .map(|j| places[j].column)
                .min()
                .unwrap_or(columns.len());
            places[i].of = columns.len();
            places[i].wide = next - places[i].column;
        }
        start = end;
    }
    places
}

/// A row for each of `spans` (its first and last column), so that none is over another.
/// The ones given first are nearest the top.
pub fn lanes(spans: &[(usize, usize)]) -> Vec<usize> {
    let mut lanes: Vec<Vec<(usize, usize)>> = Vec::new();
    spans
        .iter()
        .map(|&(from, to)| {
            let free = lanes
                .iter()
                .position(|lane| lane.iter().all(|&(f, t)| to < f || t < from));
            let lane = free.unwrap_or_else(|| {
                lanes.push(Vec::new());
                lanes.len() - 1
            });
            lanes[lane].push((from, to));
            lane
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirador_calendar::jiff::civil::date;
    use mirador_calendar::object::Object;

    fn at(ics: &str) -> Occurrence {
        let ics = format!(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\n{ics}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        );
        let object = Object::read(ics.as_bytes()).unwrap();
        let (from, to) = ("2026-01-01T00:00Z", "2027-12-31T00:00Z");
        object
            .occurrences(from.parse().unwrap(), to.parse().unwrap(), &TimeZone::UTC)
            .remove(0)
    }

    #[test]
    fn a_month_starts_with_the_week_its_first_day_is_in() {
        let month = date(2026, 11, 17);
        assert_eq!(month_grid(month, Weekday::Monday), date(2026, 10, 26));
        assert_eq!(month_grid(month, Weekday::Sunday), date(2026, 11, 1));
        assert_eq!(between(date(2026, 10, 26), date(2026, 12, 6)), 41);
        assert_eq!(plus_months(date(2026, 1, 31), 1), date(2026, 2, 28));
    }

    #[test]
    fn an_event_is_on_the_days_it_touches() {
        let here = TimeZone::UTC;
        let party = at("DTSTART:20261105T220000Z\r\nDTEND:20261106T010000Z");
        assert_eq!(
            days_of(&party, &here),
            (date(2026, 11, 5), date(2026, 11, 6))
        );
        assert_eq!(
            minutes_on(&party, date(2026, 11, 5), &here),
            Some((1320, DAY))
        );
        assert_eq!(minutes_on(&party, date(2026, 11, 6), &here), Some((0, 60)));
        assert_eq!(minutes_on(&party, date(2026, 11, 7), &here), None);
        // To midnight: not on the next day.
        let late = at("DTSTART:20261105T220000Z\r\nDTEND:20261106T000000Z");
        assert_eq!(
            days_of(&late, &here),
            (date(2026, 11, 5), date(2026, 11, 5))
        );
        assert_eq!(
            minutes_on(&late, date(2026, 11, 5), &here),
            Some((1320, DAY))
        );
        let trip = at("DTSTART;VALUE=DATE:20261105\r\nDTEND;VALUE=DATE:20261108");
        assert_eq!(
            days_of(&trip, &here),
            (date(2026, 11, 5), date(2026, 11, 7))
        );
        assert!(is_long(&trip) && !is_long(&party));
    }

    #[test]
    fn events_at_the_same_time_share_the_width() {
        let place = |column, of, wide| Beside { column, of, wide };
        // One alone, then two at once, then one alone again.
        assert_eq!(
            beside(&[(60, 120), (180, 240), (200, 260), (300, 360)]),
            [
                place(0, 1, 1),
                place(0, 2, 1),
                place(1, 2, 1),
                place(0, 1, 1)
            ]
        );
        // The third fits under the second, and the first is beside both.
        assert_eq!(
            beside(&[(0, 240), (0, 60), (120, 180)]),
            [place(0, 2, 1), place(1, 2, 1), place(1, 2, 1)]
        );
        // Three at once, then one with the first only: it takes what the others left.
        assert_eq!(
            beside(&[(0, 300), (0, 60), (0, 60), (120, 180)])[3],
            place(1, 3, 2)
        );
        // Drawn half an hour tall, a short one is not drawn under the next.
        assert_eq!(beside(&[(0, 5), (10, 40)])[1], place(1, 2, 1));
    }

    #[test]
    fn long_events_get_rows_of_their_own() {
        assert_eq!(lanes(&[(0, 6), (1, 2), (3, 3), (2, 4)]), [0, 1, 1, 2]);
        assert_eq!(lanes(&[(0, 0), (1, 1)]), [0, 0]);
    }
}
