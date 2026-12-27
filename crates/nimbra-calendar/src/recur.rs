//! Repeating: a rule (`RRULE`, RFC 5545 section 3.3.10) and the dates it gives.
//!
//! Dates are clock times where the event is: 9:00 every Monday stays 9:00 when the clocks
//! change. What moment each is, is the caller's (`object`).

use std::collections::BTreeSet;

use jiff::ToSpan as _;
use jiff::civil::{Date, DateTime, Time, Weekday};

use crate::time::{When, weekday, weekday_name};

/// How many periods in a row may give nothing before a rule is taken to give nothing more
/// (30 February; every year's 29 February has at most 7 empty years).
const MOST_EMPTY: usize = 2000;
/// The last year dates are given for.
const LAST_YEAR: i16 = 9990;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Freq {
    Yearly,
    Monthly,
    Weekly,
    Daily,
    Hourly,
    Minutely,
    Secondly,
}

/// Until when a rule repeats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Until {
    Forever,
    Count(u32),
    /// The last it may fall on, as the rule says it.
    When(When),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub freq: Freq,
    pub interval: u32,
    pub until: Until,
    pub week_start: Weekday,
    /// Which weekdays, each with which one of the month or year (0: every one; -1: the last).
    pub by_day: Vec<(i16, Weekday)>,
    pub by_month: Vec<i8>,
    pub by_month_day: Vec<i8>,
    pub by_year_day: Vec<i16>,
    pub by_week: Vec<i8>,
    pub by_hour: Vec<i8>,
    pub by_minute: Vec<i8>,
    pub by_second: Vec<i8>,
    pub by_set: Vec<i16>,
}

impl Rule {
    pub fn every(freq: Freq, interval: u32) -> Self {
        Rule {
            freq,
            interval: interval.max(1),
            until: Until::Forever,
            week_start: Weekday::Monday,
            by_day: Vec::new(),
            by_month: Vec::new(),
            by_month_day: Vec::new(),
            by_year_day: Vec::new(),
            by_week: Vec::new(),
            by_hour: Vec::new(),
            by_minute: Vec::new(),
            by_second: Vec::new(),
            by_set: Vec::new(),
        }
    }

    pub fn read(text: &str) -> Option<Rule> {
        let mut freq = None;
        let mut rule = Rule::every(Freq::Daily, 1);
        for part in text.trim().split(';') {
            let Some((key, value)) = part.split_once('=') else {
                continue;
            };
            let value = value.trim().to_ascii_uppercase();
            match key.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    freq = Some(match value.as_str() {
                        "YEARLY" => Freq::Yearly,
                        "MONTHLY" => Freq::Monthly,
                        "WEEKLY" => Freq::Weekly,
                        "DAILY" => Freq::Daily,
                        "HOURLY" => Freq::Hourly,
                        "MINUTELY" => Freq::Minutely,
                        "SECONDLY" => Freq::Secondly,
                        _ => return None,
                    })
                }
                "INTERVAL" => rule.interval = value.parse().ok().filter(|n| *n > 0)?,
                "COUNT" => rule.until = Until::Count(value.parse().ok()?),
                "UNTIL" => {
                    let prop = crate::ics::Prop::new("UNTIL", value);
                    rule.until = Until::When(When::read(&prop)?);
                }
                "WKST" => rule.week_start = weekday(&value)?,
                "BYDAY" => {
                    for day in value.split(',') {
                        let day = day.trim();
                        let (nth, name) = day.split_at_checked(day.len().checked_sub(2)?)?;
                        let nth = match nth.trim_start_matches('+') {
                            "" => 0,
                            nth => nth
                                .parse()
                                .ok()
                                .filter(|n: &i16| (1..=53).contains(&n.abs()))?,
                        };
                        rule.by_day.push((nth, weekday(name)?));
                    }
                }
                "BYMONTH" => rule.by_month = numbers(&value, 1, 12)?,
                "BYMONTHDAY" => rule.by_month_day = numbers(&value, -31, 31)?,
                "BYYEARDAY" => rule.by_year_day = numbers(&value, -366, 366)?,
                "BYWEEKNO" => rule.by_week = numbers(&value, -53, 53)?,
                "BYHOUR" => rule.by_hour = numbers(&value, 0, 23)?,
                "BYMINUTE" => rule.by_minute = numbers(&value, 0, 59)?,
                "BYSECOND" => rule.by_second = numbers(&value, 0, 60)?,
                "BYSETPOS" => rule.by_set = numbers(&value, -366, 366)?,
                _ => {}
            }
        }
        rule.freq = freq?;
        Some(rule)
    }

    pub fn write(&self) -> String {
        let mut out = format!(
            "FREQ={}",
            match self.freq {
                Freq::Yearly => "YEARLY",
                Freq::Monthly => "MONTHLY",
                Freq::Weekly => "WEEKLY",
                Freq::Daily => "DAILY",
                Freq::Hourly => "HOURLY",
                Freq::Minutely => "MINUTELY",
                Freq::Secondly => "SECONDLY",
            }
        );
        match &self.until {
            Until::Forever => {}
            Until::Count(n) => out.push_str(&format!(";COUNT={n}")),
            Until::When(when) => out.push_str(&format!(";UNTIL={}", when.value())),
        }
        if self.interval > 1 {
            out.push_str(&format!(";INTERVAL={}", self.interval));
        }
        let mut list = |name: &str, values: Vec<String>| {
            if !values.is_empty() {
                out.push_str(&format!(";{name}={}", values.join(",")));
            }
        };
        fn each<T: ToString>(values: &[T]) -> Vec<String> {
            values.iter().map(ToString::to_string).collect()
        }
        list("BYMONTH", each(&self.by_month));
        list("BYWEEKNO", each(&self.by_week));
        list("BYYEARDAY", each(&self.by_year_day));
        list("BYMONTHDAY", each(&self.by_month_day));
        let days = self.by_day.iter().map(|(nth, day)| match nth {
            0 => weekday_name(*day).to_string(),
            nth => format!("{nth}{}", weekday_name(*day)),
        });
        list("BYDAY", days.collect());
        list("BYHOUR", each(&self.by_hour));
        list("BYMINUTE", each(&self.by_minute));
        list("BYSECOND", each(&self.by_second));
        list("BYSETPOS", each(&self.by_set));
        if self.week_start != Weekday::Monday {
            out.push_str(&format!(";WKST={}", weekday_name(self.week_start)));
        }
        out
    }

    /// The dates of an event that starts at `start` and repeats by this rule, in order, from
    /// the first at or after `from`. `until` is the rule's end on the event's own clock (an
    /// UNTIL is written in UTC). The start itself counts and comes first, as every calendar
    /// has it, even where the rule would not give it.
    pub fn dates(&self, start: DateTime, until: Option<DateTime>, from: DateTime) -> Dates<'_> {
        let mut dates = Dates {
            rule: self,
            start,
            until,
            from,
            period: 0,
            left: match self.until {
                Until::Count(n) => Some(n),
                _ => None,
            },
            ready: Vec::new(),
            empty: 0,
            first: true,
            done: false,
        };
        dates.leap();
        dates
    }

    /// Moved by whole days, as the event it is on was: a weekly rule's weekdays, a monthly
    /// one's day of the month.
    pub fn moved(&mut self, from: Date, to: Date) {
        let days = from.until(to).map(|s| s.get_days()).unwrap_or(0);
        if days == 0 {
            return;
        }
        if self.freq == Freq::Weekly {
            for (_, day) in &mut self.by_day {
                *day = day.wrapping_add(days);
            }
            return;
        }
        // "The second Tuesday", moved to a Wednesday: that Wednesday's place.
        if let [(nth, day)] = self.by_day.as_mut_slice()
            && *nth != 0
        {
            *day = to.weekday();
            let of_month = i16::from((to.day() - 1) / 7 + 1);
            *nth = if *nth < 0 && to.day() + 7 > to.days_in_month() {
                -1
            } else {
                of_month
            };
        }
        if let [day] = self.by_month_day.as_mut_slice()
            && *day == from.day()
        {
            *day = to.day();
        }
        if let [month] = self.by_month.as_mut_slice()
            && *month == from.month()
        {
            *month = to.month();
        }
    }
}

fn numbers<T>(value: &str, least: T, most: T) -> Option<Vec<T>>
where
    T: std::str::FromStr + PartialOrd + Copy,
{
    value
        .split(',')
        .map(|n| {
            n.trim()
                .trim_start_matches('+')
                .parse::<T>()
                .ok()
                .filter(|n| *n >= least && *n <= most)
        })
        .collect()
}

/// A rule's dates (`Rule::dates`).
pub struct Dates<'a> {
    rule: &'a Rule,
    start: DateTime,
    until: Option<DateTime>,
    from: DateTime,
    /// How many intervals past the start's own period.
    period: i64,
    /// How many are left of its count.
    left: Option<u32>,
    /// The period's dates not given yet, the next one last.
    ready: Vec<DateTime>,
    empty: usize,
    first: bool,
    done: bool,
}

impl Dates<'_> {
    /// Goes straight to the period before `from`, where nothing is counted on the way.
    fn leap(&mut self) {
        if self.left.is_some() || self.from <= self.start {
            return;
        }
        let (start, from) = (self.start.date(), self.from.date());
        let days = i64::from(start.until(from).map(|s| s.get_days()).unwrap_or(0));
        let every = i64::from(self.rule.interval);
        let apart = match self.rule.freq {
            Freq::Yearly => i64::from(from.year() - start.year()),
            Freq::Monthly => months(from) - months(start),
            Freq::Weekly => days / 7,
            Freq::Daily => days,
            Freq::Hourly => days * 24,
            Freq::Minutely => days * 24 * 60,
            Freq::Secondly => days * 24 * 60 * 60,
        };
        self.period = (apart / every - 1).max(0);
        // The start is behind.
        self.first = false;
    }

    /// Every hour, minute or second, on a day or in an hour the rule gives nothing for: on
    /// to the end of it, rather than through it moment by moment.
    fn leave(&mut self, by: i64) {
        let (rule, start) = (self.rule, self.start);
        let unit: i64 = match rule.freq {
            Freq::Hourly => 3600,
            Freq::Minutely => 60,
            _ => 1,
        };
        let Some(at) = by
            .checked_mul(unit)
            .and_then(|s| start.checked_add(jiff::SignedDuration::from_secs(s)).ok())
        else {
            return;
        };
        let end = if !rule.gives(at.date(), start.date()) {
            at.date().tomorrow().ok().map(|day| day.at(0, 0, 0, 0))
        } else if rule.freq > Freq::Hourly
            && !rule.by_hour.is_empty()
            && !rule.by_hour.contains(&at.hour())
        {
            at.date().at(at.hour(), 0, 0, 0).checked_add(1.hour()).ok()
        } else {
            None
        };
        if let Some(end) = end {
            let step = unit * i64::from(rule.interval);
            let apart = start.duration_until(end).as_secs();
            self.period = self.period.max((apart + step - 1) / step);
        }
    }

    /// The dates of the next period, sorted. False when there are no more periods.
    fn fill(&mut self) -> bool {
        let by = self.period.saturating_mul(i64::from(self.rule.interval));
        self.period += 1;
        let Some(mut dates) = self.rule.period(self.start, by) else {
            return false;
        };
        if dates.is_empty() && self.rule.freq >= Freq::Hourly {
            self.leave(by);
        }
        dates.retain(|d| *d >= self.start);
        // The event's own start, where the rule does not give it.
        if self.first {
            self.first = false;
            if dates.first() != Some(&self.start) {
                dates.insert(0, self.start);
            }
        }
        self.empty = if dates.is_empty() { self.empty + 1 } else { 0 };
        dates.reverse();
        self.ready = dates;
        self.empty < MOST_EMPTY
    }
}

impl Iterator for Dates<'_> {
    type Item = DateTime;

    fn next(&mut self) -> Option<DateTime> {
        while !self.done {
            let Some(next) = self.ready.pop() else {
                self.done = !self.fill();
                continue;
            };
            if self.left == Some(0) || self.until.is_some_and(|until| next > until) {
                self.done = true;
                break;
            }
            if let Some(left) = &mut self.left {
                *left -= 1;
            }
            if next >= self.from {
                return Some(next);
            }
        }
        None
    }
}

fn months(day: Date) -> i64 {
    i64::from(day.year()) * 12 + i64::from(day.month()) - 1
}

impl Rule {
    /// The dates in the period `by` years, months, weeks... after the start's, sorted; `None`
    /// past the last year reckoned with.
    fn period(&self, start: DateTime, by: i64) -> Option<Vec<DateTime>> {
        let day = start.date();
        let days: Vec<Date> = match self.freq {
            Freq::Yearly => {
                let year = i16::try_from(i64::from(day.year()) + by)
                    .ok()
                    .filter(|y| *y <= LAST_YEAR)?;
                self.days_of(day, year, 1, 12)
            }
            Freq::Monthly => {
                let month = months(day) + by;
                let year = i16::try_from(month / 12).ok().filter(|y| *y <= LAST_YEAR)?;
                let month = (month % 12) as i8 + 1;
                self.days_of(day, year, month, month)
            }
            Freq::Weekly => {
                let into = i64::from(day.weekday().since(self.week_start));
                let first = after(day, by.checked_mul(7)?.checked_sub(into)?)?;
                (0..7)
                    .filter_map(|n| after(first, n))
                    .filter(|d| self.gives(*d, day))
                    .collect()
            }
            Freq::Daily => {
                let of = after(day, by)?;
                Vec::from_iter(self.gives(of, day).then_some(of))
            }
            Freq::Hourly | Freq::Minutely | Freq::Secondly => return self.short_period(start, by),
        };
        let times = self.times(start.time());
        let mut all: Vec<DateTime> = days
            .iter()
            .flat_map(|d| times.iter().map(|t| d.to_datetime(*t)))
            .collect();
        self.pick(&mut all);
        Some(all)
    }

    /// Every hour, minute or second: the period is one moment, or the minutes and seconds
    /// asked for in it.
    fn short_period(&self, start: DateTime, by: i64) -> Option<Vec<DateTime>> {
        let at = match self.freq {
            Freq::Hourly => start.checked_add(by.hours()),
            Freq::Minutely => start.checked_add(by.minutes()),
            _ => start.checked_add(by.seconds()),
        }
        .ok()
        .filter(|at| at.year() <= LAST_YEAR)?;
        let asked = |list: &[i8], n: i8| list.is_empty() || list.contains(&n);
        if !self.gives(at.date(), start.date())
            || !asked(&self.by_hour, at.hour())
            || (self.freq > Freq::Hourly && !asked(&self.by_minute, at.minute()))
            || (self.freq > Freq::Minutely && !asked(&self.by_second, at.second()))
        {
            return Some(Vec::new());
        }
        let or = |list: &[i8], within: bool, own: i8| match within && !list.is_empty() {
            true => list.to_vec(),
            false => vec![own],
        };
        let minutes = or(&self.by_minute, self.freq == Freq::Hourly, at.minute());
        let seconds = or(&self.by_second, self.freq < Freq::Secondly, at.second());
        let mut all: Vec<DateTime> = minutes
            .iter()
            .flat_map(|m| seconds.iter().map(move |s| (*m, (*s).min(59))))
            .filter_map(|(m, s)| Some(at.date().to_datetime(Time::new(at.hour(), m, s, 0).ok()?)))
            .collect();
        self.pick(&mut all);
        Some(all)
    }

    /// Sorts a period's dates, and keeps those BYSETPOS asks for: "the last weekday".
    fn pick(&self, all: &mut Vec<DateTime>) {
        all.sort();
        all.dedup();
        if self.by_set.is_empty() {
            return;
        }
        let len = all.len() as i64;
        let kept: BTreeSet<DateTime> = self
            .by_set
            .iter()
            .filter_map(|n| {
                let n = i64::from(*n);
                let at = if n > 0 { n - 1 } else { len + n };
                usize::try_from(at).ok().filter(|_| n != 0)
            })
            .filter_map(|at| all.get(at).copied())
            .collect();
        *all = kept.into_iter().collect();
    }

    fn times(&self, start: Time) -> Vec<Time> {
        let or = |list: &[i8], own: i8| {
            if list.is_empty() {
                vec![own]
            } else {
                list.to_vec()
            }
        };
        let mut times = Vec::new();
        for h in or(&self.by_hour, start.hour()) {
            for m in or(&self.by_minute, start.minute()) {
                for s in or(&self.by_second, start.second()) {
                    times.extend(Time::new(h, m, s.min(59), 0));
                }
            }
        }
        times
    }

    /// The days the rule gives in the months `first` to `last` of `year`.
    fn days_of(&self, start: Date, year: i16, first: i8, last: i8) -> Vec<Date> {
        // Weeks run over a year's ends: with BYWEEKNO, week 1 may begin in December. Those
        // days are the year's own period's, as they are here.
        (first..=last)
            .filter(|m| self.by_month.is_empty() || self.by_month.contains(m))
            .filter_map(|m| Date::new(year, m, 1).ok())
            .flat_map(|m| {
                (1..=m.days_in_month()).filter_map(move |d| Date::new(year, m.month(), d).ok())
            })
            .filter(|d| self.gives(*d, start))
            .collect()
    }

    /// Whether the rule gives `day`, as far as the day alone says. What the rule leaves open
    /// is the start's: its weekday, its day of the month, its month.
    fn gives(&self, day: Date, start: Date) -> bool {
        if !self.by_month.is_empty() && !self.by_month.contains(&day.month()) {
            return false;
        }
        let open = self.by_day.is_empty()
            && self.by_month_day.is_empty()
            && self.by_year_day.is_empty()
            && self.by_week.is_empty();
        if open {
            match self.freq {
                Freq::Yearly => {
                    return day.day() == start.day()
                        && (!self.by_month.is_empty() || day.month() == start.month());
                }
                Freq::Monthly => return day.day() == start.day(),
                Freq::Weekly => return day.weekday() == start.weekday(),
                _ => {}
            }
        }
        if !self.by_month_day.is_empty() {
            let back = day.day() - day.days_in_month() - 1;
            if !self.by_month_day.contains(&day.day()) && !self.by_month_day.contains(&back) {
                return false;
            }
        }
        if !self.by_year_day.is_empty() {
            let nth = day.day_of_year();
            let back = nth - day.days_in_year() - 1;
            if !self.by_year_day.contains(&nth) && !self.by_year_day.contains(&back) {
                return false;
            }
        }
        if !self.by_week.is_empty() {
            let (week, back) = self.week_of(day);
            if !self.by_week.contains(&week) && !self.by_week.contains(&back) {
                return false;
            }
            // "Week 20", and no more: on the start's weekday.
            if self.by_day.is_empty()
                && self.by_month_day.is_empty()
                && self.by_year_day.is_empty()
                && day.weekday() != start.weekday()
            {
                return false;
            }
        }
        if self.by_day.is_empty() {
            return true;
        }
        // "The second Tuesday" is of the month, or of the year where a yearly rule names no
        // month. Elsewhere a number says nothing.
        let (into, of) = match self.freq {
            Freq::Monthly => (i16::from(day.day()), i16::from(day.days_in_month())),
            Freq::Yearly if !self.by_month.is_empty() => {
                (i16::from(day.day()), i16::from(day.days_in_month()))
            }
            Freq::Yearly => (day.day_of_year(), day.days_in_year()),
            _ => (0, 0),
        };
        let numbered = of > 0 && self.by_week.is_empty();
        self.by_day.iter().any(|(nth, weekday)| {
            *weekday == day.weekday()
                && (*nth == 0
                    || !numbered
                    || (*nth > 0 && (into - 1) / 7 + 1 == *nth)
                    || (*nth < 0 && -((of - into) / 7 + 1) == *nth))
        })
    }

    /// The number of the week `day` is in, and counted back from the year's last. Of the
    /// year `day` itself is in: a day in the first or last days of a year that belongs to a
    /// week of the year beside it has that week's number.
    fn week_of(&self, day: Date) -> (i8, i8) {
        // The year of the week's fourth day is the week's.
        let into = i64::from(day.weekday().since(self.week_start));
        let Some(fourth) = after(day, 3 - into) else {
            return (0, 0);
        };
        let week = (fourth.day_of_year() - 1) / 7 + 1;
        let weeks = {
            // The last week is the one 28 December is in.
            let last = Date::new(fourth.year(), 12, 28).unwrap_or(fourth);
            let into = i64::from(last.weekday().since(self.week_start));
            after(last, 3 - into).map_or(52, |d| (d.day_of_year() - 1) / 7 + 1)
        };
        (week as i8, (week - weeks - 1) as i8)
    }
}

fn after(day: Date, days: i64) -> Option<Date> {
    day.checked_add(jiff::Span::new().try_days(days).ok()?)
        .ok()
        .filter(|d| d.year() <= LAST_YEAR + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{date, datetime};

    fn first(rule: &str, start: DateTime, n: usize) -> Vec<String> {
        let rule = Rule::read(rule).unwrap();
        rule.dates(start, None, start)
            .take(n)
            .map(|d| d.strftime("%Y-%m-%d").to_string())
            .collect()
    }

    /// Four hundred rules of every kind, against another reader's dates.
    #[test]
    fn rules_give_the_dates_another_reader_gives() {
        let mut wrong = Vec::new();
        let lines = include_str!("../testdata/recur.txt").lines();
        for line in lines.filter(|l| !l.starts_with('#')) {
            let [text, start, dates, from, later] =
                line.split('|').collect::<Vec<_>>().try_into().unwrap();
            let rule = Rule::read(text).unwrap();
            assert_eq!(Rule::read(&rule.write()).as_ref(), Some(&rule), "{text}");
            let at = |s: &str| s.parse::<DateTime>().unwrap();
            let start = at(start);
            for (from, theirs) in [(start, dates), (at(from), later)] {
                let theirs: Vec<DateTime> = theirs.split_whitespace().map(at).collect();
                let ours: Vec<DateTime> =
                    rule.dates(start, None, from).take(theirs.len()).collect();
                if ours != theirs {
                    wrong.push(format!(
                        "{text} from {from}\n ours {ours:?}\n not {theirs:?}"
                    ));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} wrong:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }

    #[test]
    fn a_rule_ends_after_its_count_or_on_its_last_day() {
        let start = datetime(2026, 12, 1, 9, 0, 0, 0);
        let rule = Rule::read("FREQ=DAILY;COUNT=5").unwrap();
        assert_eq!(rule.dates(start, None, start).count(), 5);
        // Counted from the start, also when asked from later on.
        let from = datetime(2026, 12, 4, 0, 0, 0, 0);
        assert_eq!(rule.dates(start, None, from).count(), 2);
        let rule = Rule::read("FREQ=DAILY;UNTIL=20261205T090000Z").unwrap();
        let until = Some(datetime(2026, 12, 5, 9, 0, 0, 0));
        assert_eq!(rule.dates(start, until, start).count(), 5);
    }

    #[test]
    fn a_start_the_rule_would_not_give_counts_all_the_same() {
        // A Tuesday, every Monday.
        let days = first("FREQ=WEEKLY;BYDAY=MO", datetime(2026, 12, 1, 9, 0, 0, 0), 3);
        assert_eq!(days, ["2026-12-01", "2026-12-07", "2026-12-14"]);
    }

    #[test]
    fn a_rule_that_gives_nothing_ends() {
        let days = first(
            "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
            datetime(2026, 1, 1, 0, 0, 0, 0),
            9,
        );
        assert_eq!(days, ["2026-01-01"]);
        let leap = first("FREQ=YEARLY", datetime(2096, 2, 29, 0, 0, 0, 0), 2);
        assert_eq!(leap, ["2096-02-29", "2104-02-29"]);
    }

    #[test]
    fn what_is_no_rule_is_not_read() {
        for bad in [
            "",
            "FREQ=SOMETIMES",
            "INTERVAL=2",
            "FREQ=DAILY;INTERVAL=0",
            "FREQ=WEEKLY;BYDAY=XX",
        ] {
            assert_eq!(Rule::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_rule_moves_with_its_event() {
        let moved = |rule: &str, from, to| {
            let mut rule = Rule::read(rule).unwrap();
            rule.moved(from, to);
            rule.write()
        };
        let tuesday = date(2026, 12, 8);
        assert_eq!(
            moved("FREQ=WEEKLY;BYDAY=TU,SA", tuesday, date(2026, 12, 10)),
            "FREQ=WEEKLY;BYDAY=TH,MO"
        );
        assert_eq!(
            moved("FREQ=MONTHLY;BYDAY=2TU", tuesday, date(2026, 12, 16)),
            "FREQ=MONTHLY;BYDAY=3WE"
        );
        assert_eq!(
            moved(
                "FREQ=MONTHLY;BYDAY=-1TU",
                date(2026, 12, 29),
                date(2026, 12, 30)
            ),
            "FREQ=MONTHLY;BYDAY=-1WE"
        );
        assert_eq!(
            moved("FREQ=MONTHLY;BYMONTHDAY=8", tuesday, date(2026, 12, 9)),
            "FREQ=MONTHLY;BYMONTHDAY=9"
        );
        assert_eq!(
            moved("FREQ=DAILY", tuesday, date(2026, 12, 9)),
            "FREQ=DAILY"
        );
    }
}
