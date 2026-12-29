//! The calendar's dates, times and rules in words, in the language and the region's way
//! (`when`), and times as people type them.

use gpui::SharedString;
use mirador_calendar::dav::Failure;
use mirador_calendar::event::Answer;
use mirador_calendar::jiff::civil::{Date, Time, Weekday};
use mirador_calendar::jiff::{Timestamp, tz::TimeZone};
use mirador_calendar::object::Occurrence;
use mirador_calendar::recur::{Freq, Rule, Until};

use super::layout;
use super::signin::{Provider, Trouble};
use crate::when::{self, Pattern};

pub fn day(date: Date, pattern: Pattern) -> String {
    chrono::NaiveDate::from_ymd_opt(
        i32::from(date.year()),
        date.month() as u32,
        date.day() as u32,
    )
    .map(|date| when::day(date, pattern))
    .unwrap_or_default()
}

pub fn clock(time: Time) -> String {
    when::clock(time.hour() as u32, time.minute() as u32, when::TIME)
}

pub fn minute(minute: i32) -> String {
    let minute = minute.rem_euclid(layout::DAY);
    when::clock(minute as u32 / 60, minute as u32 % 60, when::TIME)
}

pub fn time_of(at: Timestamp, here: &TimeZone) -> String {
    clock(at.to_zoned(here.clone()).time())
}

/// "Mon", in a grid's heading.
pub fn weekday(day: Date) -> String {
    let monday = chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap_or_default();
    let ahead = i64::from(day.weekday().to_monday_zero_offset());
    when::day(monday + chrono::Duration::days(ahead), when::SHORT_WEEKDAY)
}

/// The day weeks start on.
pub fn first_weekday() -> Weekday {
    let days = when::week_start().num_days_from_monday() as i8;
    Weekday::from_monday_zero_offset(days).unwrap_or(Weekday::Monday)
}

/// When an event is, in full: "Thursday, November 5 · 9:00 AM – 10:00 AM".
pub fn span(at: &Occurrence, here: &TimeZone) -> String {
    let (first, last) = layout::days_of(at, here);
    if at.days.is_some() {
        return if first == last {
            day(first, when::FULL_DAY)
        } else {
            t!(
                "calendar-from-to",
                from = day(first, when::FULL_DAY),
                to = day(last, when::FULL_DAY)
            )
            .to_string()
        };
    }
    let (from, to) = (time_of(at.start, here), time_of(at.end, here));
    let end = at.end.to_zoned(here.clone()).date();
    if at.start == at.end {
        t!(
            "calendar-day-and-time",
            day = day(first, when::FULL_DAY),
            time = from
        )
        .to_string()
    } else if end == first {
        let time = t!("calendar-from-to", from = from, to = to);
        t!(
            "calendar-day-and-time",
            day = day(first, when::FULL_DAY),
            time = time
        )
        .to_string()
    } else {
        let whole = |date: Date, time: String| {
            t!(
                "calendar-day-and-time",
                day = day(date, when::FULL_DAY),
                time = time
            )
        };
        t!(
            "calendar-from-to",
            from = whole(first, from),
            to = whole(end, to)
        )
        .to_string()
    }
}

/// When it is on one day of a list: "9:00 AM – 10:00 AM", "All day", "Until 10:00 AM".
pub fn on_day(at: &Occurrence, date: Date, here: &TimeZone) -> String {
    if at.days.is_some() {
        return t!("calendar-all-day").to_string();
    }
    let (first, last) = layout::days_of(at, here);
    let (from, to) = (time_of(at.start, here), time_of(at.end, here));
    if at.start == at.end {
        from
    } else if first == last {
        t!("calendar-from-to", from = from, to = to).to_string()
    } else if date == first {
        t!("calendar-from", time = from).to_string()
    } else if date == last {
        t!("calendar-until", time = to).to_string()
    } else {
        t!("calendar-all-day").to_string()
    }
}

/// What a screen reader says of an event.
pub fn spoken(at: &Occurrence, calendar: &str, here: &TimeZone) -> String {
    let place = at.event.place.trim();
    crate::a11y::spoken_join(
        [title(&at.event.title).to_string(), span(at, here)]
            .into_iter()
            .chain((!place.is_empty()).then(|| place.to_string()))
            .chain([calendar.to_string()]),
    )
}

pub fn title(title: &str) -> SharedString {
    let title = title.trim();
    if title.is_empty() {
        t!("calendar-no-title")
    } else {
        title.to_string().into()
    }
}

pub fn answer(answer: Answer) -> SharedString {
    match answer {
        Answer::None => t!("calendar-answer-none"),
        Answer::Yes => t!("calendar-answer-yes"),
        Answer::Maybe => t!("calendar-answer-maybe"),
        Answer::No => t!("calendar-answer-no"),
    }
}

/// Where the user's answer to an invitation of `who` goes: their calendar's server sends it
/// (`told`), or they do.
pub fn answer_note(who: &str, told: bool) -> SharedString {
    if told {
        t!("calendar-answer-told", who = who)
    } else {
        t!("calendar-answer-email", who = who)
    }
}

/// "15 minutes before". Of an event of whole days, "The day before at 9:00 AM".
pub fn alarm(minutes: i64, whole_days: bool) -> SharedString {
    let day = i64::from(layout::DAY);
    if whole_days {
        // From midnight, where the day starts.
        let days = minutes.div_euclid(day) + i64::from(minutes.rem_euclid(day) != 0);
        let time = minute((-minutes).rem_euclid(day) as i32);
        return match days {
            ..=0 => t!("calendar-alarm-same-day", time = time),
            days => t!("calendar-alarm-day-before", n = days, time = time),
        };
    }
    match minutes {
        ..=0 => t!("calendar-alarm-at-start"),
        m if m % (7 * 24 * 60) == 0 => t!("calendar-alarm-weeks", n = m / (7 * 24 * 60)),
        m if m % (24 * 60) == 0 => t!("calendar-alarm-days", n = m / (24 * 60)),
        m if m % 60 == 0 => t!("calendar-alarm-hours", n = m / 60),
        m => t!("calendar-alarm-minutes", n = m),
    }
}

/// How often an event repeats, as plain as it can be said. A rule with parts no choice of
/// the editor has is only said to repeat.
pub fn rule(rule: &Rule, start: Date) -> SharedString {
    let n = rule.interval.max(1);
    let plain = rule.by_year_day.is_empty()
        && rule.by_week.is_empty()
        && rule.by_hour.is_empty()
        && rule.by_minute.is_empty()
        && rule.by_second.is_empty()
        && rule.by_set.is_empty();
    let days = || {
        let mut days: Vec<Weekday> = rule.by_day.iter().map(|(_, d)| *d).collect();
        let first = first_weekday();
        days.sort_by_key(|d| d.since(first));
        let names: Vec<String> = days.into_iter().map(full_weekday).collect();
        names.join(", ")
    };
    let often = match rule.freq {
        _ if !plain => return t!("calendar-repeats"),
        Freq::Daily if rule.by_day.is_empty() => t!("calendar-every-days", n = n),
        Freq::Weekly if is_weekdays(rule) && n == 1 => t!("calendar-every-weekday"),
        Freq::Weekly if rule.by_day.is_empty() => {
            t!(
                "calendar-every-weeks",
                n = n,
                days = full_weekday(start.weekday())
            )
        }
        Freq::Weekly => t!("calendar-every-weeks", n = n, days = days()),
        Freq::Monthly => match (rule.by_day.as_slice(), rule.by_month_day.as_slice()) {
            ([], []) => t!("calendar-every-months", n = n, day = start.day() as i64),
            ([], [day]) if *day > 0 => t!("calendar-every-months", n = n, day = *day as i64),
            ([], [-1]) => t!("calendar-every-months-last", n = n),
            ([(which, day)], []) if (1..=4).contains(which) || *which == -1 => t!(
                "calendar-every-months-on",
                n = n,
                which = which_word(*which),
                day = full_weekday(*day)
            ),
            _ => return t!("calendar-repeats"),
        },
        Freq::Yearly if rule.by_day.is_empty() => t!(
            "calendar-every-years",
            n = n,
            day = day(start, when::DAY_MONTH)
        ),
        _ => return t!("calendar-repeats"),
    };
    match &rule.until {
        Until::Forever => often,
        Until::Count(times) => t!("calendar-rule-times", rule = often, n = *times),
        Until::When(last) => t!(
            "calendar-rule-until",
            rule = often,
            day = day(last.civil().date(), when::DAY_MONTH_YEAR)
        ),
    }
}

pub fn is_weekdays(rule: &Rule) -> bool {
    use Weekday::*;
    rule.by_day.len() == 5
        && [Monday, Tuesday, Wednesday, Thursday, Friday]
            .iter()
            .all(|d| rule.by_day.contains(&(0, *d)))
}

pub fn full_weekday(day: Weekday) -> String {
    let monday = chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap_or_default();
    let ahead = i64::from(day.to_monday_zero_offset());
    when::day(monday + chrono::Duration::days(ahead), when::FULL_WEEKDAY)
}

/// "second", "last".
pub fn which_word(which: i16) -> SharedString {
    match which {
        1 => t!("calendar-which-1"),
        2 => t!("calendar-which-2"),
        3 => t!("calendar-which-3"),
        4 => t!("calendar-which-4"),
        _ => t!("calendar-which-last"),
    }
}

/// What went wrong with a server, for a person.
pub fn failure(failure: &Failure) -> SharedString {
    match failure {
        Failure::Offline(_) => t!("calendar-failure-offline"),
        Failure::Later(_) => t!("calendar-failure-later"),
        Failure::SignIn => t!("calendar-failure-sign-in"),
        Failure::Gone => t!("calendar-failure-gone"),
        Failure::Changed => t!("calendar-failure-changed"),
        Failure::Refused(status, said) if said.trim().is_empty() => {
            t!("calendar-failure-refused", status = *status)
        }
        Failure::Refused(_, said) => {
            t!(
                "calendar-failure-refused-said",
                said = said.trim().to_string()
            )
        }
        Failure::Elsewhere(_) => t!("calendar-failure-elsewhere"),
        Failure::NoCalendars => t!("calendar-failure-none"),
        Failure::Repeat => t!("calendar-failure-repeat"),
    }
}

/// Why a sign-in on a provider's page came to nothing.
pub fn trouble(trouble: &Trouble, provider: Provider) -> SharedString {
    let provider = provider.name();
    match trouble {
        Trouble::Start => t!("calendar-browser-start"),
        Trouble::Cancelled => t!("calendar-browser-cancelled"),
        Trouble::Late => t!("calendar-browser-late"),
        Trouble::Failed(Failure::SignIn) => {
            t!("calendar-browser-refused", provider = provider)
        }
        Trouble::Failed(why) => failure(why),
        Trouble::Said(said) => {
            t!(
                "calendar-browser-said",
                provider = provider,
                said = said.clone()
            )
        }
    }
}

/// A time as typed: "9", "9:30", "930", "9.30", "9 pm", "9:30p", "21h15", "noon" in digits
/// only. `None` when it is no time of day.
pub fn read_time(typed: &str) -> Option<Time> {
    let text: String = typed
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .collect();
    // "9.30" is a time too: the point is only left out of "p.m.".
    let text = match typed.trim().split_once('.') {
        Some((hour, _)) if hour.chars().all(|c| c.is_ascii_digit()) && !hour.is_empty() => typed
            .to_lowercase()
            .replacen('.', ":", 1)
            .replace([' ', '.'], ""),
        _ => text,
    };
    let digits = text
        .find(|c: char| !(c.is_ascii_digit() || c == ':' || c == 'h'))
        .unwrap_or(text.len());
    let (time, half) = text.split_at(digits);
    let afternoon = match half {
        "" => None,
        "a" | "am" => Some(false),
        "p" | "pm" => Some(true),
        // The language's own words for them.
        half if same_half(half, 9) => Some(false),
        half if same_half(half, 21) => Some(true),
        _ => return None,
    };
    let (hour, minute) = match time.split_once([':', 'h']) {
        Some((hour, "")) => (hour.parse().ok()?, 0),
        Some((hour, minute)) if minute.len() == 2 => (hour.parse().ok()?, minute.parse().ok()?),
        Some(_) => return None,
        None if time.len() >= 3 => {
            let (hour, minute) = time.split_at(time.len() - 2);
            (hour.parse().ok()?, minute.parse().ok()?)
        }
        None => (time.parse().ok()?, 0),
    };
    let hour: i8 = match (hour, afternoon) {
        (1..=11, Some(true)) => hour + 12,
        (12, Some(false)) => 0,
        (0 | 13.., Some(_)) => return None,
        _ => hour,
    };
    if hour == 24 && minute == 0 {
        return Some(Time::midnight());
    }
    Time::new(hour, minute, 0, 0).ok()
}

/// Whether `half` is how the language writes the half of the day `hour` is in.
fn same_half(half: &str, hour: u32) -> bool {
    let shown = when::clock(hour, 0, when::TIME).to_lowercase();
    let word: String = shown.chars().filter(|c| c.is_alphabetic()).collect();
    !word.is_empty() && word == half
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirador_calendar::jiff::civil::{date, time};

    #[test]
    fn times_are_read_as_people_type_them() {
        let at = |h, m| Some(time(h, m, 0, 0));
        for (typed, read) in [
            ("9", at(9, 0)),
            ("9:30", at(9, 30)),
            ("930", at(9, 30)),
            ("1415", at(14, 15)),
            ("9.30", at(9, 30)),
            ("9 pm", at(21, 0)),
            ("9:30p", at(21, 30)),
            ("9.30 p.m.", at(21, 30)),
            ("12 am", at(0, 0)),
            ("12pm", at(12, 0)),
            ("21h15", at(21, 15)),
            ("24:00", at(0, 0)),
            ("13 pm", None),
            ("25", None),
            ("9:3", None),
            ("9:75", None),
            ("soon", None),
            ("", None),
        ] {
            assert_eq!(read_time(typed), read, "{typed}");
        }
    }

    #[test]
    fn rules_are_said_in_words() {
        let start = date(2026, 11, 5);
        let say = |text: &str| rule(&Rule::read(text).unwrap(), start).to_string();
        // Fluent wraps what is put in a message with isolates: left out here.
        let plain = |text: &str| -> String {
            say(text)
                .chars()
                .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
                .collect()
        };
        assert_eq!(plain("FREQ=DAILY"), "Every day");
        assert_eq!(plain("FREQ=DAILY;INTERVAL=3"), "Every 3 days");
        assert_eq!(plain("FREQ=WEEKLY"), "Every week on Thursday");
        assert_eq!(
            plain("FREQ=WEEKLY;INTERVAL=2;BYDAY=WE,MO"),
            "Every 2 weeks on Monday, Wednesday"
        );
        assert_eq!(plain("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR"), "Every weekday");
        assert_eq!(plain("FREQ=MONTHLY"), "Every month on day 5");
        assert_eq!(
            plain("FREQ=MONTHLY;BYDAY=1TH;COUNT=4"),
            "Every month on the first Thursday, 4 times"
        );
        assert_eq!(
            plain("FREQ=MONTHLY;BYMONTHDAY=-1"),
            "Every month on the last day"
        );
        assert_eq!(
            plain("FREQ=YEARLY;UNTIL=20301105"),
            "Every year on Nov 5, until Nov 5, 2030"
        );
        assert_eq!(plain("FREQ=YEARLY;BYWEEKNO=20"), "Repeats");
    }
}
