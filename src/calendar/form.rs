//! The event editor's values, apart from how they are drawn: when an event is, how it
//! repeats, and the draft that makes of them.

use mirador_calendar::event::Draft;
use mirador_calendar::jiff::civil::{Date, DateTime, Time, Weekday};
use mirador_calendar::jiff::{SignedDuration, tz::TimeZone};
use mirador_calendar::recur::{Freq, Rule, Until};
use mirador_calendar::time::{self, When, Zone};

use super::layout::{self, plus};

/// Reminders to pick, in minutes before the start.
pub const ALARMS: [i64; 11] = [0, 5, 10, 15, 30, 60, 120, 1440, 2880, 10080, 20160];
/// For an event of whole days: at nine that day, the day before, two days, a week before.
pub const DAY_ALARMS: [i64; 4] = [-540, 900, 2340, 9540];

/// When an event is, as the editor has it. An event of whole days keeps its times for when
/// it is no longer one, and its `end` is on its last day.
#[derive(Clone, Debug, PartialEq)]
pub struct Times {
    pub all_day: bool,
    pub start: DateTime,
    pub end: DateTime,
    /// The clock both are on; the end can have one of its own (a flight's).
    pub zone: Zone,
    pub end_zone: Zone,
}

impl Times {
    /// An event's times, on its own clock; one written in UTC on the clock here.
    fn of(draft: &Draft, here: &TimeZone) -> Times {
        let local = local_zone(here);
        let read = |when: &When| match when {
            When::Day(day) => (day.at(9, 0, 0, 0), local.clone()),
            When::At(at, Zone::Utc) => (
                time::moment(*at, &TimeZone::UTC)
                    .to_zoned(here.clone())
                    .datetime(),
                local.clone(),
            ),
            When::At(at, zone) => (*at, zone.clone()),
        };
        let (start, zone) = read(&draft.start);
        let (mut end, end_zone) = read(&draft.end);
        let all_day = draft.start.is_day();
        if all_day {
            let last = plus(end.date(), -1).max(start.date());
            end = last.at(10, 0, 0, 0);
        }
        Times {
            all_day,
            start,
            end,
            zone,
            end_zone,
        }
    }

    fn length(&self) -> SignedDuration {
        self.start.duration_until(self.end)
    }

    /// The start moves, and the end with it, so the event stays as long.
    pub fn set_start(&mut self, start: DateTime) {
        let length = self.length();
        self.start = start;
        self.end = start.checked_add(length).unwrap_or(start);
    }

    pub fn set_end(&mut self, end: DateTime) {
        self.end = end;
    }

    /// Both on this clock, at the times they show.
    pub fn set_zone(&mut self, zone: Zone) {
        self.end_zone = zone.clone();
        self.zone = zone;
    }

    /// Whether it ends before it starts, which no event can.
    pub fn backwards(&self) -> bool {
        if self.all_day {
            self.end.date() < self.start.date()
        } else if self.zone == self.end_zone {
            self.end < self.start
        } else {
            let at = |when: DateTime, zone: &Zone| match zone {
                Zone::Named(name) => time::known(name).map(|tz| time::moment(when, &tz)),
                _ => None,
            };
            match (at(self.start, &self.zone), at(self.end, &self.end_zone)) {
                (Some(start), Some(end)) => end < start,
                _ => false,
            }
        }
    }

    fn write(&self) -> (When, When) {
        if self.all_day {
            let last = self.end.date().max(self.start.date());
            (When::Day(self.start.date()), When::Day(plus(last, 1)))
        } else {
            (
                When::At(self.start, self.zone.clone()),
                When::At(self.end, self.end_zone.clone()),
            )
        }
    }
}

/// The clock here, by the name other apps know it by.
pub fn local_zone(here: &TimeZone) -> Zone {
    match here.iana_name() {
        Some("UTC" | "Etc/UTC") => Zone::Utc,
        Some(name) => Zone::Named(name.to_string()),
        None => Zone::Floating,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    /// As it was before the editor opened.
    was: Draft,
    before: Times,
    pub times: Times,
    rule_before: Option<Rule>,
    rule: Option<Rule>,
}

impl Form {
    pub fn new(was: Draft, here: &TimeZone) -> Form {
        let times = Times::of(&was, here);
        let rule = was.rule.as_deref().and_then(Rule::read);
        Form {
            before: times.clone(),
            times,
            rule_before: rule.clone(),
            rule,
            was,
        }
    }

    pub fn was(&self) -> &Draft {
        &self.was
    }

    pub fn rule(&self) -> Option<&Rule> {
        self.rule.as_ref()
    }

    /// Whether how it repeats was changed.
    pub fn rule_changed(&self) -> bool {
        self.rule != self.rule_before
    }

    pub fn set_rule(&mut self, rule: Option<Rule>) {
        // Another choice keeps when it ends.
        let until = self.rule.as_ref().map(|r| r.until.clone());
        self.rule = rule;
        if let (Some(rule), Some(until)) = (&mut self.rule, until)
            && rule.until == Until::Forever
        {
            rule.until = until;
        }
    }

    pub fn edit_rule(&mut self, edit: impl FnOnce(&mut Rule)) {
        if let Some(rule) = &mut self.rule {
            edit(rule);
        }
    }

    /// The start moves to another day or time. The days a rule names move with it, as long
    /// as they are the start's own.
    pub fn set_start(&mut self, start: DateTime) {
        let (from, to) = (self.times.start.date(), start.date());
        self.times.set_start(start);
        if from != to
            && let Some(rule) = &mut self.rule
        {
            rule.moved(from, to);
        }
    }

    /// The draft these values make, its words as they were. Times left alone are written
    /// back as they were read.
    pub fn draft(&self) -> Draft {
        let mut draft = self.was.clone();
        if self.times != self.before {
            (draft.start, draft.end) = self.times.write();
        }
        if self.rule_changed() {
            draft.rule = self.rule.as_ref().map(|rule| {
                let mut rule = rule.clone();
                if let Until::When(last) = &rule.until {
                    rule.until = Until::When(self.last_on(last.civil().date()));
                }
                rule.write()
            });
        }
        draft
    }

    /// The end of a rule on `day`, as the start's kind of time asks (RFC 5545: a day for
    /// whole days, else a moment in UTC).
    fn last_on(&self, day: Date) -> When {
        if self.times.all_day {
            return When::Day(day);
        }
        let evening = day.at(23, 59, 59, 0);
        match &self.times.zone {
            Zone::Named(name) => match time::known(name) {
                Some(zone) => {
                    let at = time::moment(evening, &zone).to_zoned(TimeZone::UTC);
                    When::At(at.datetime(), Zone::Utc)
                }
                None => When::At(evening, Zone::Utc),
            },
            zone => When::At(evening, zone.clone()),
        }
    }
}

/// How often an event can repeat, picked from a list: for one that starts on `day`.
pub fn repeats(day: Date) -> Vec<Rule> {
    let weekday = day.weekday();
    let which = i16::from((day.day() - 1) / 7 + 1);
    let mut weekdays = Rule::every(Freq::Weekly, 1);
    weekdays.by_day = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
    ]
    .map(|d| (0, d))
    .to_vec();
    let nth = |which: i16| {
        let mut rule = Rule::every(Freq::Monthly, 1);
        rule.by_day = vec![(which, weekday)];
        rule
    };
    let mut all = vec![
        Rule::every(Freq::Daily, 1),
        weekdays,
        Rule::every(Freq::Weekly, 1),
        Rule::every(Freq::Weekly, 2),
        Rule::every(Freq::Monthly, 1),
    ];
    if which <= 4 {
        all.push(nth(which));
    }
    if day.day() > day.days_in_month() - 7 {
        all.push(nth(-1));
    }
    all.push(Rule::every(Freq::Yearly, 1));
    all
}

/// The same rule but for when it ends.
pub fn same_days(a: &Rule, b: &Rule) -> bool {
    let bare = |rule: &Rule| Rule {
        until: Until::Forever,
        ..rule.clone()
    };
    bare(a) == bare(b)
}

/// A day the weekly rule falls on, or not any more. The last one stays: a rule with none
/// would fall on the start's.
pub fn toggle_weekday(rule: &mut Rule, day: Weekday, start: Date) {
    if rule.by_day.is_empty() {
        rule.by_day = vec![(0, start.weekday())];
    }
    match rule.by_day.iter().position(|(_, d)| *d == day) {
        Some(at) if rule.by_day.len() > 1 => {
            rule.by_day.remove(at);
        }
        Some(_) => {}
        None => {
            rule.by_day.push((0, day));
            rule.by_day.sort_by_key(|(_, d)| d.to_monday_zero_offset());
        }
    }
}

/// What a new event is when nothing said when: the next full hour, for an hour.
pub fn next_hour(day: Date, now: DateTime) -> (DateTime, DateTime) {
    let hour = if day == now.date() && now.hour() < 23 {
        now.hour() + 1
    } else {
        9
    };
    let start = day.at(hour, 0, 0, 0);
    (
        start,
        start
            .checked_add(SignedDuration::from_hours(1))
            .unwrap_or(start),
    )
}

/// `minutes` into `day`, which can be past its end.
pub fn at_minute(day: Date, minutes: i32) -> DateTime {
    let days = minutes.div_euclid(layout::DAY);
    let minutes = minutes.rem_euclid(layout::DAY);
    let time =
        Time::new((minutes / 60) as i8, (minutes % 60) as i8, 0, 0).unwrap_or(Time::midnight());
    plus(day, i64::from(days)).to_datetime(time)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirador_calendar::jiff::civil::{date, datetime};

    fn here() -> TimeZone {
        TimeZone::get("America/New_York").unwrap()
    }

    fn at(h: i8, m: i8) -> DateTime {
        datetime(2026, 11, 5, h, m, 0, 0)
    }

    fn named(name: &str) -> Zone {
        Zone::Named(name.into())
    }

    fn form(start: When, end: When, rule: Option<&str>) -> Form {
        let mut draft = Draft::new(start, end);
        draft.rule = rule.map(str::to_string);
        Form::new(draft, &here())
    }

    fn timed(rule: Option<&str>) -> Form {
        let zone = named("America/New_York");
        form(
            When::At(at(9, 0), zone.clone()),
            When::At(at(10, 0), zone),
            rule,
        )
    }

    #[test]
    fn what_is_left_alone_is_written_as_it_was() {
        // In UTC, as some apps write every time: shown on the clock here, kept in UTC.
        let utc = |h| When::At(at(h, 0), Zone::Utc);
        let mut form = form(utc(14), utc(15), Some("FREQ=DAILY;UNTIL=20261231T140000Z"));
        assert_eq!(form.times.start, at(9, 0));
        assert_eq!(form.draft(), *form.was());
        form.set_start(at(11, 0));
        let draft = form.draft();
        assert_eq!(draft.start, When::At(at(11, 0), named("America/New_York")));
        assert_eq!(draft.end, When::At(at(12, 0), named("America/New_York")));
        assert_eq!(
            draft.rule.as_deref(),
            Some("FREQ=DAILY;UNTIL=20261231T140000Z")
        );
    }

    #[test]
    fn the_end_follows_the_start_and_cannot_come_before_it() {
        let mut form = timed(None);
        form.set_start(datetime(2026, 11, 7, 22, 30, 0, 0));
        assert_eq!(form.times.end, datetime(2026, 11, 7, 23, 30, 0, 0));
        form.times.set_end(datetime(2026, 11, 7, 22, 0, 0, 0));
        assert!(form.times.backwards());
        // A flight west lands before it left, on the clocks.
        form.times.zone = named("Europe/London");
        form.times.end_zone = named("America/New_York");
        assert!(!form.times.backwards());
    }

    #[test]
    fn whole_days_end_on_their_last_day() {
        let mut form = form(
            When::Day(date(2026, 11, 5)),
            When::Day(date(2026, 11, 8)),
            None,
        );
        assert_eq!(form.times.end.date(), date(2026, 11, 7));
        assert_eq!(form.draft(), *form.was());
        form.set_start(date(2026, 11, 10).at(9, 0, 0, 0));
        let draft = form.draft();
        assert_eq!(draft.start, When::Day(date(2026, 11, 10)));
        assert_eq!(draft.end, When::Day(date(2026, 11, 13)));
        // No longer whole days: at times of the day, here.
        form.times.all_day = false;
        assert_eq!(
            form.draft().start,
            When::At(
                datetime(2026, 11, 10, 9, 0, 0, 0),
                named("America/New_York")
            )
        );
    }

    #[test]
    fn a_rule_moves_with_the_start_and_ends_as_the_times_ask() {
        let mut form = timed(Some("FREQ=WEEKLY;BYDAY=TH"));
        form.set_start(datetime(2026, 11, 6, 9, 0, 0, 0));
        assert_eq!(form.draft().rule.as_deref(), Some("FREQ=WEEKLY;BYDAY=FR"));
        form.edit_rule(|rule| rule.until = Until::When(When::Day(date(2026, 12, 31))));
        // The end of that day here, in UTC.
        assert_eq!(
            form.draft().rule.as_deref(),
            Some("FREQ=WEEKLY;UNTIL=20270101T045959Z;BYDAY=FR")
        );
        form.times.all_day = true;
        assert_eq!(
            form.draft().rule.as_deref(),
            Some("FREQ=WEEKLY;UNTIL=20261231;BYDAY=FR")
        );
        // Another choice keeps its end; none has none.
        form.set_rule(Some(Rule::every(Freq::Daily, 1)));
        assert_eq!(
            form.draft().rule.as_deref(),
            Some("FREQ=DAILY;UNTIL=20261231")
        );
        form.set_rule(None);
        assert_eq!(form.draft().rule, None);
    }

    #[test]
    fn the_choices_follow_the_day_it_starts() {
        let written = |day| -> Vec<String> { repeats(day).iter().map(Rule::write).collect() };
        // The first Thursday of November; the last Thursday of the month has its own.
        assert!(written(date(2026, 11, 5)).contains(&"FREQ=MONTHLY;BYDAY=1TH".to_string()));
        assert!(
            !written(date(2026, 11, 5))
                .iter()
                .any(|r| r.contains("-1TH"))
        );
        let last = written(date(2026, 11, 26));
        assert!(last.contains(&"FREQ=MONTHLY;BYDAY=4TH".to_string()));
        assert!(last.contains(&"FREQ=MONTHLY;BYDAY=-1TH".to_string()));
        // A fifth weekday is only the last: some months have no fifth.
        let fifth = written(date(2026, 12, 31));
        assert!(!fifth.iter().any(|r| r.contains("5TH")));
        assert!(fifth.contains(&"FREQ=MONTHLY;BYDAY=-1TH".to_string()));
    }

    #[test]
    fn a_weekly_rule_keeps_one_day_at_least() {
        let start = date(2026, 11, 5);
        let mut rule = Rule::every(Freq::Weekly, 1);
        toggle_weekday(&mut rule, Weekday::Monday, start);
        assert_eq!(rule.write(), "FREQ=WEEKLY;BYDAY=MO,TH");
        toggle_weekday(&mut rule, Weekday::Thursday, start);
        toggle_weekday(&mut rule, Weekday::Monday, start);
        assert_eq!(rule.write(), "FREQ=WEEKLY;BYDAY=MO");
    }

    #[test]
    fn minutes_run_into_the_next_day() {
        let day = date(2026, 11, 5);
        assert_eq!(at_minute(day, 90), at(1, 30));
        assert_eq!(at_minute(day, 1440), datetime(2026, 11, 6, 0, 0, 0, 0));
        assert_eq!(at_minute(day, -30), datetime(2026, 11, 4, 23, 30, 0, 0));
        assert_eq!(next_hour(day, at(14, 20)), (at(15, 0), at(16, 0)));
        assert_eq!(
            next_hour(date(2026, 11, 6), at(14, 20)).0,
            datetime(2026, 11, 6, 9, 0, 0, 0)
        );
    }
}
