//! The month's weeks, and the hours of a day, three days or a week.

use std::collections::HashMap;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, MouseButton, Pixels, Point, SharedString, Stateful,
    div, point, px,
};
use mirador_calendar::book::Seen;
use mirador_calendar::event::Answer;
use mirador_calendar::jiff::civil::Date;

use super::desk::here;
use super::form;
use super::layout::{self, DAY, days_of, is_long, plus};
use super::pane::{Grab, Pane, noted_place, now, same, share, stop, within};
use super::prefs::View;
use super::words;
use crate::a11y::Accessible as _;
use crate::theme::{Theme, c};
use crate::ui::{OwnPress as _, dp, from_screen, icon, to_screen};
use crate::when;

/// An hour's height in the days' views.
pub const HOUR: f32 = 52.;
/// Where the hours' names are.
pub const GUTTER: f32 = 58.;
/// A drag goes by this many minutes.
pub const SNAP: i32 = 15;
/// A row of the month and of the whole days.
const LINE: f32 = 21.;
/// A month's day number, over its events.
const DAY_HEAD: f32 = 28.;
/// The most rows of whole days shown; more scroll.
const MOST_ROWS: usize = 5;

impl Pane {
    pub(super) fn color_of(&self, seen: &Seen, cx: &gpui::App) -> u32 {
        self.desk
            .read(cx)
            .book()
            .calendar(&seen.key.calendar)
            .map_or(0x7c5cff, |c| c.color)
    }

    fn calendar_name(&self, seen: &Seen, cx: &gpui::App) -> String {
        self.desk
            .read(cx)
            .book()
            .calendar(&seen.key.calendar)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    }

    /// An event as every grid draws it: its colour, its words' look, and what a press on it
    /// does. `place` tells the same event's parts on two weeks apart.
    fn event_box(
        &self,
        seen: &Seen,
        place: (&'static str, usize),
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let color = c(self.color_of(seen, cx), 1.);
        let event = &seen.at.event;
        let mine = self.desk.read(cx).mine(&seen.key.calendar);
        let answer = event.my_answer(&mine);
        let off = event.cancelled || answer == Some(Answer::No);
        let picked = self.picked.as_ref().is_some_and(|p| same(p, seen));
        let faint = matches!(answer, Some(Answer::None | Answer::Maybe));
        let strong = if t.dark { 0.3 } else { 0.18 };
        let fill = color.opacity(match (picked, faint) {
            (true, _) => strong + 0.2,
            (false, true) => strong * 0.4,
            (false, false) => strong,
        });
        let hover = color.opacity(strong + 0.12);
        let spoken = words::spoken(&seen.at, &self.calendar_name(seen, cx), &here());
        let (open, menu) = (seen.clone(), seen.clone());
        let id = SharedString::from(format!(
            "{}-{}-{}-{}-{}",
            place.0,
            place.1,
            seen.key.calendar,
            seen.key.href,
            seen.at.start.as_second()
        ));
        stop(
            div()
                .id(id)
                .overflow_hidden()
                .rounded(dp(4.))
                .cursor_pointer()
                .bg(fill)
                .when(faint, |d| d.border_1().border_dashed().border_color(color))
                .when(!picked, |d| d.hover(move |s| s.bg(hover)))
                .text_size(dp(12.))
                .line_height(dp(16.))
                .text_color(if off { t.text2 } else { t.text })
                .when(off, |d| d.line_through()),
            t,
        )
        .a11y_button(spoken)
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                if std::mem::take(&mut this.dragged) || this.drag.as_ref().is_some_and(|d| d.moved)
                {
                    return;
                }
                if event.click_count() == 2 && this.can_edit(&open, cx) {
                    this.edit(open.clone(), window, cx);
                } else {
                    this.open_card(open.clone(), event.position(), window, cx);
                }
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.event_menu(menu.clone(), event.position, window, cx);
            }),
        )
    }

    /// The press that may drag it, where it can be changed.
    fn movable(
        &self,
        d: Stateful<Div>,
        seen: &Seen,
        days: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !self.can_edit(seen, cx) {
            return d.own_press();
        }
        let seen = seen.clone();
        d.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                let from = if days {
                    this.day_at(event.position).map(|day| (day, 0))
                } else {
                    this.exact_at(event.position)
                };
                if let Some(from) = from {
                    let grab = Grab::Move(Box::new(seen.clone()));
                    this.grab(grab, days, from, event.position, cx);
                }
            }),
        )
    }

    /// A press on an empty place: a drag makes an event there, a double-click too, and a
    /// right-click offers it.
    fn empty_place(&self, d: Stateful<Div>, days: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let at = move |this: &Pane, position: Point<Pixels>| {
            if days {
                this.day_at(position).map(|day| (day, 0))
            } else {
                this.minute_at(position)
            }
        };
        let can = self.desk.read(cx).calendar_for_new(None).is_some();
        d.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                window.focus(&this.focus, cx);
                let Some(from) = at(this, event.position) else {
                    return;
                };
                this.picked = None;
                if days {
                    this.show_day(from.0, cx);
                }
                if !can {
                    return cx.notify();
                }
                if event.click_count == 2 {
                    this.new_here(from, days, window, cx);
                } else {
                    this.grab(Grab::New, days, from, event.position, cx);
                }
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                if let Some(from) = at(this, event.position) {
                    if days {
                        this.show_day(from.0, cx);
                    }
                    this.place_menu(from, days, event.position, window, cx);
                }
            }),
        )
    }

    pub(super) fn new_here(
        &mut self,
        (day, minute): (Date, i32),
        days: bool,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.drag = None;
        if days {
            let (start, end) = form::next_hour(day, now().datetime());
            self.new_event(start, end, false, window, cx);
        } else {
            let start = form::at_minute(day, minute);
            let end = form::at_minute(day, minute + 60);
            self.new_event(start, end, false, window, cx);
        }
    }

    // --------------------------------------------------------------------- the month

    /// The day under the pointer, in the month or in the row of whole days.
    pub(super) fn day_at(&self, at: Point<Pixels>) -> Option<Date> {
        if self.view == View::Month {
            let (x, y) = within(&self.month_at, at)?;
            let first = layout::month_grid(self.day, words::first_weekday());
            return Some(plus(first, (y * 6.) as i64 * 7 + (x * 7.) as i64));
        }
        let days = self.columns();
        let (x, _) = within(&self.row_at, at)?;
        days.get((x * days.len() as f32) as usize).copied()
    }

    pub(super) fn month_view(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let first = layout::month_grid(self.day, words::first_weekday());
        let last = plus(first, 41);
        let events = self.events(first, last, cx);
        let head = 28.;
        let height = ((self.size.1 - crate::ui::top_bar() - head) / 6.).max(60.);
        // The rows an event can be in, the last kept for "+2 more" where there are more.
        let rows = (((height - DAY_HEAD - 3.) / LINE).floor() as usize).max(1);
        let weekdays = (0..7).map(|n| {
            div()
                .flex_1()
                .min_w(dp(0.))
                .px(dp(8.))
                .child(crate::ui::meta(words::weekday(plus(first, n)), t.text3))
        });
        let weeks: Vec<AnyElement> = (0..6)
            .map(|week| self.week_row(plus(first, week * 7), week as usize, &events, rows, t, cx))
            .collect();
        div()
            .flex_1()
            .min_w(dp(0.))
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .h(dp(head))
                    .children(weekdays),
            )
            .child(
                self.empty_place(
                    div()
                        .id("calendar-month")
                        .role(gpui::Role::Grid)
                        .aria_label(words::day(self.day, when::MONTH_YEAR)),
                    true,
                    cx,
                )
                .flex_1()
                .min_h(dp(0.))
                .relative()
                .flex()
                .flex_col()
                .child(noted_place(&self.month_at))
                .children(weeks),
            )
            .into_any_element()
    }

    fn week_row(
        &self,
        monday: Date,
        week: usize,
        events: &[Seen],
        rows: usize,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let here = here();
        let sunday = plus(monday, 6);
        let today = now().date();
        // This week's part of each event: its columns.
        let mut parts: Vec<(&Seen, usize, usize)> = events
            .iter()
            .filter_map(|seen| {
                let (from, to) = days_of(&seen.at, &here);
                (from <= sunday && to >= monday).then(|| {
                    let column = |day: Date| layout::between(monday, day).clamp(0, 6) as usize;
                    (seen, column(from), column(to))
                })
            })
            .collect();
        // The ones over several days on top, the longest first, then by their time.
        parts.sort_by_key(|(seen, from, to)| {
            let long = is_long(&seen.at) || from != to;
            (
                !long,
                if long { *from } else { 0 },
                std::cmp::Reverse(to - from),
            )
        });
        let spans: Vec<(usize, usize)> = parts.iter().map(|(_, f, l)| (*f, *l)).collect();
        let lanes = layout::lanes(&spans);
        let mut on: [usize; 7] = [0; 7];
        for (from, to) in &spans {
            on[*from..=*to].iter_mut().for_each(|n| *n += 1);
        }
        // Where all fit, all show; else the last row says how many more.
        let deepest = |column: usize| {
            let on = spans.iter().zip(&lanes);
            on.filter(|((f, l), _)| (*f..=*l).contains(&column))
                .map(|(_, lane)| lane + 1)
                .max()
                .unwrap_or(0)
        };
        let full: [bool; 7] = std::array::from_fn(|n| deepest(n) > rows);
        let fits = |lane: usize, from: usize, to: usize| {
            lane < rows && !((from..=to).any(|n| full[n]) && lane + 1 == rows)
        };
        let mut shown: [usize; 7] = [0; 7];
        for ((from, to), lane) in spans.iter().zip(&lanes) {
            if fits(*lane, *from, *to) {
                shown[*from..=*to].iter_mut().for_each(|n| *n += 1);
            }
        }
        let cells = (0..7usize).map(|n| {
            let day = plus(monday, n as i64);
            let this_month = day.month() == self.day.month() && day.year() == self.day.year();
            let picked = day == self.day;
            let number = if day.day() == 1 {
                words::day(day, when::DAY_MONTH)
            } else {
                day.day().to_string()
            };
            let more = on[n] - shown[n];
            div()
                .flex_1()
                .min_w(dp(0.))
                .h_full()
                .relative()
                .border_t_1()
                .when(n > 0, |d| d.border_l_1())
                .border_color(t.border)
                .when(picked, |d| d.bg(t.hover))
                .when(self.swept(day), |d| d.bg(t.violet.opacity(0.16)))
                .child(
                    div()
                        .flex()
                        .h(dp(DAY_HEAD))
                        .items_center()
                        .px(dp(5.))
                        .child(day_number(&number, day == today, this_month, t)),
                )
                .when(more > 0, |d| {
                    d.child(
                        stop(
                            div()
                                .id(("calendar-more", week * 7 + n))
                                .absolute()
                                .left(dp(4.))
                                .right(dp(4.))
                                .bottom(dp(2.))
                                .h(dp(LINE - 2.))
                                .px(dp(4.))
                                .rounded(dp(4.))
                                .cursor_pointer()
                                .text_size(dp(11.5))
                                .line_height(dp(LINE - 2.))
                                .text_color(t.text2)
                                .hover({
                                    let hover = t.hover;
                                    move |s| s.bg(hover)
                                })
                                .child(t!("calendar-more", n = more)),
                            t,
                        )
                        .a11y_button(t!(
                            "calendar-more-on",
                            n = more,
                            day = words::day(day, when::FULL_DAY)
                        ))
                        .own_press()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.show_day(day, cx);
                            this.show(View::Day, cx);
                        })),
                    )
                })
        });
        let cells: Vec<_> = cells.collect();
        let bars: Vec<AnyElement> = parts
            .iter()
            .zip(&lanes)
            .filter(|((_, from, to), lane)| fits(**lane, *from, *to))
            .map(|((seen, from, to), lane)| {
                let color = c(self.color_of(seen, cx), 1.);
                let long = is_long(&seen.at) || from != to;
                let time = (!long).then(|| words::time_of(seen.at.start, &here));
                let bar = self.event_box(seen, ("month", week), t, cx);
                let bar = if long {
                    bar
                } else {
                    bar.bg(gpui::transparent_black())
                };
                self.movable(bar, seen, true, cx)
                    .absolute()
                    .left(share(*from as f32 / 7.))
                    .w(share((to - from + 1) as f32 / 7.))
                    .top(dp(DAY_HEAD + *lane as f32 * LINE))
                    .h(dp(LINE - 2.))
                    .px(dp(3.))
                    .child(line(seen, time, color, long, t))
                    .into_any_element()
            })
            .collect();
        div()
            .id(("calendar-week", week))
            .role(gpui::Role::Row)
            .flex_1()
            .min_h(dp(0.))
            .relative()
            .flex()
            .overflow_hidden()
            .children(cells)
            .children(bars)
            .into_any_element()
    }

    /// A day that a drag for a new event covers.
    fn swept(&self, day: Date) -> bool {
        self.drag.as_ref().is_some_and(|d| {
            d.days
                && d.moved
                && matches!(d.grab, Grab::New)
                && (d.from.0.min(d.to.0)..=d.from.0.max(d.to.0)).contains(&day)
        })
    }

    // ---------------------------------------------------------------------- the hours

    /// The day under the pointer, and the quarter of an hour it is in.
    pub(super) fn minute_at(&self, at: Point<Pixels>) -> Option<(Date, i32)> {
        let (day, minute) = self.exact_at(at)?;
        Some((day, minute.div_euclid(SNAP) * SNAP))
    }

    /// The day and the minute under the pointer.
    pub(super) fn exact_at(&self, at: Point<Pixels>) -> Option<(Date, i32)> {
        let b = self.hours.bounds();
        let days = self.columns();
        let width = from_screen(b.size.width) - GUTTER;
        if width <= 0. {
            return None;
        }
        let x = (from_screen(at.x - b.origin.x) - GUTTER).clamp(0., width - 1.);
        let y = from_screen(at.y - b.origin.y - self.hours.offset().y);
        let day = days[((x / width * days.len() as f32) as usize).min(days.len() - 1)];
        let minute = (y / HOUR * 60.).floor() as i32;
        Some((day, minute.clamp(0, DAY)))
    }

    /// Dragged near the top or the bottom, the hours scroll.
    pub(super) fn edge_scroll(&self, at: Point<Pixels>) {
        const EDGE: f32 = 28.;
        let b = self.hours.bounds();
        let (top, bottom) = (
            from_screen(at.y - b.origin.y),
            from_screen(b.origin.y + b.size.height - at.y),
        );
        let by = if top < EDGE {
            10.
        } else if bottom < EDGE {
            -10.
        } else {
            return;
        };
        let offset = self.hours.offset();
        let most = self.hours.max_offset().y;
        let y = (offset.y + to_screen(by)).clamp(-most, px(0.));
        self.hours.set_offset(point(offset.x, y));
    }

    /// A view of hours opens in the morning, or an hour before now.
    pub(super) fn set_hours(&mut self) {
        if self.hours_set || matches!(self.view, View::Month | View::Agenda) {
            return;
        }
        self.hours_set = true;
        let now = now();
        let hour = if self.columns().contains(&now.date()) {
            (f32::from(now.hour()) - 1.).clamp(0., 7.5)
        } else {
            7.5
        };
        self.hours
            .set_offset(point(px(0.), -to_screen(hour * HOUR)));
    }

    pub(super) fn days_view(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let days = self.columns();
        let (first, last) = (days[0], days[days.len() - 1]);
        let events = self.events(first, last, cx);
        let (long, short): (Vec<Seen>, Vec<Seen>) =
            events.into_iter().partition(|s| is_long(&s.at));
        let now = now();
        let today = now.date();
        let heads = days.iter().enumerate().map(|(n, &day)| {
            let name = words::weekday(day);
            stop(
                div()
                    .id(("calendar-head", n))
                    .flex_1()
                    .min_w(dp(0.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(dp(5.))
                    .h(dp(38.))
                    .rounded(dp(8.))
                    .cursor_pointer()
                    .hover({
                        let hover = t.hover;
                        move |s| s.bg(hover)
                    })
                    .child(crate::ui::meta(name, t.text2))
                    .child(day_number(&day.day().to_string(), day == today, true, t)),
                t,
            )
            .a11y_button(words::day(day, when::FULL_DAY))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.show_day(day, cx);
                this.show(View::Day, cx);
            }))
        });
        let heads: Vec<_> = heads.collect();
        let columns: Vec<AnyElement> = days
            .iter()
            .enumerate()
            .map(|(n, &day)| self.day_column(n, day, &short, t, cx))
            .collect();
        let names = (1..24).map(|hour| {
            div()
                .absolute()
                .top(dp(hour as f32 * HOUR - 7.))
                .right(dp(8.))
                .text_size(dp(10.5))
                .line_height(dp(14.))
                .text_color(t.text3)
                .child(when::clock(hour, 0, when::HOUR))
        });
        let lines = (1..24).map(|hour| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(dp(hour as f32 * HOUR))
                .h(dp(1.))
                .bg(t.border)
        });
        let minutes = f32::from(now.hour()) * 60. + f32::from(now.minute());
        let at = days.iter().position(|d| *d == today);
        let count = days.len() as f32;
        let line_now = at.map(|column| {
            div()
                .absolute()
                .left(share(column as f32 / count))
                .w(share(1. / count))
                .top(dp(minutes / 60. * HOUR - 4.))
                .h(dp(8.))
                .child(
                    div()
                        .absolute()
                        .left(dp(-4.))
                        .top_0()
                        .size(dp(8.))
                        .rounded_full()
                        .bg(t.rose),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(dp(3.25))
                        .h(dp(1.5))
                        .bg(t.rose),
                )
        });
        div()
            .flex_1()
            .min_w(dp(0.))
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .py(dp(4.))
                    .pl(dp(GUTTER))
                    .children(heads),
            )
            .child(self.long_row(&days, &long, t, cx))
            .child(
                div()
                    .id("calendar-hours")
                    .role(gpui::Role::Grid)
                    .aria_label(t!("calendar-hours"))
                    .flex_1()
                    .min_h(dp(0.))
                    .overflow_y_scroll()
                    .track_scroll(&self.hours)
                    .child(
                        self.empty_place(div().id("calendar-hours-in"), false, cx)
                            .relative()
                            .h(dp(24. * HOUR))
                            .flex()
                            .child(
                                div()
                                    .flex_none()
                                    .relative()
                                    .w(dp(GUTTER))
                                    .h_full()
                                    .children(names),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(dp(0.))
                                    .h_full()
                                    .relative()
                                    .flex()
                                    .children(lines)
                                    .children(columns)
                                    .children(line_now),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// The row of whole days over the hours.
    fn long_row(
        &self,
        days: &[Date],
        long: &[Seen],
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let here = here();
        let count = days.len();
        let column = |day: Date| layout::between(days[0], day).clamp(0, count as i64 - 1) as usize;
        let spans: Vec<(usize, usize)> = long
            .iter()
            .map(|seen| {
                let (from, to) = days_of(&seen.at, &here);
                (column(from), column(to))
            })
            .collect();
        let lanes = layout::lanes(&spans);
        let rows = lanes.iter().max().map_or(1, |lane| lane + 1);
        let bars: Vec<AnyElement> = long
            .iter()
            .zip(spans.iter().zip(&lanes))
            .map(|(seen, ((from, to), lane))| {
                let color = c(self.color_of(seen, cx), 1.);
                let bar = self.event_box(seen, ("long", 0), t, cx);
                self.movable(bar, seen, true, cx)
                    .absolute()
                    .left(share(*from as f32 / count as f32))
                    .w(share((to - from + 1) as f32 / count as f32))
                    .top(dp(*lane as f32 * LINE + 2.))
                    .h(dp(LINE - 2.))
                    .px(dp(3.))
                    .child(line(seen, None, color, true, t))
                    .into_any_element()
            })
            .collect();
        let swept = days.iter().enumerate().filter(|(_, day)| self.swept(**day));
        let swept: Vec<_> = swept
            .map(|(n, _)| {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(share(n as f32 / count as f32))
                    .w(share(1. / count as f32))
                    .bg(t.violet.opacity(0.16))
            })
            .collect();
        div()
            .flex_none()
            .flex()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .flex_none()
                    .w(dp(GUTTER))
                    .pr(dp(8.))
                    .pt(dp(4.))
                    .flex()
                    .justify_end()
                    .text_size(dp(10.5))
                    .line_height(dp(14.))
                    .text_color(t.text3)
                    .child(t!("calendar-all-day-short")),
            )
            .child(
                div()
                    .id("calendar-long-rows")
                    .flex_1()
                    .min_w(dp(0.))
                    .max_h(dp(MOST_ROWS as f32 * LINE + 10.))
                    .overflow_y_scroll()
                    .child(
                        self.empty_place(div().id("calendar-long"), true, cx)
                            .relative()
                            .h(dp(rows as f32 * LINE + 6.))
                            .child(noted_place(&self.row_at))
                            .children(swept)
                            .children(bars),
                    ),
            )
            .into_any_element()
    }

    fn day_column(
        &self,
        n: usize,
        day: Date,
        short: &[Seen],
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let here = here();
        let mut on: Vec<(&Seen, (i32, i32))> = short
            .iter()
            .filter_map(|seen| Some((seen, layout::minutes_on(&seen.at, day, &here)?)))
            .collect();
        on.sort_by_key(|(_, (from, to))| (*from, std::cmp::Reverse(*to)));
        let times: Vec<(i32, i32)> = on.iter().map(|(_, m)| *m).collect();
        let places = layout::beside(&times);
        let mut seen_before: HashMap<String, usize> = HashMap::new();
        let boxes: Vec<AnyElement> = on
            .iter()
            .zip(places)
            .map(|((seen, (from, to)), place)| {
                let color = c(self.color_of(seen, cx), 1.);
                let minutes = (to - from).max(layout::SHORTEST);
                let height = minutes as f32 / 60. * HOUR;
                let n = *seen_before
                    .entry(seen.key.href.clone())
                    .and_modify(|n| *n += 1)
                    .or_insert(n);
                let d = self.event_box(seen, ("hours", n * 100), t, cx);
                let ends_here = days_of(&seen.at, &here).1 == day;
                let edits = self.can_edit(seen, cx);
                self.movable(d, seen, false, cx)
                    .absolute()
                    .top(dp(*from as f32 / 60. * HOUR + 1.))
                    .h(dp(height - 2.))
                    .left(share(place.column as f32 / place.of as f32))
                    .w(share(place.wide as f32 / place.of as f32))
                    .child(block(seen, height, color, &here, t))
                    // Its lower edge: dragged, it ends sooner or later.
                    .when(ends_here && edits, |d| {
                        let seen = (*seen).clone();
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .h(dp(6.))
                                .cursor(gpui::CursorStyle::ResizeUpDown)
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(
                                        move |this, event: &gpui::MouseDownEvent, _, cx| {
                                            cx.stop_propagation();
                                            if let Some(from) = this.exact_at(event.position) {
                                                let grab = Grab::End(Box::new(seen.clone()));
                                                this.grab(grab, false, from, event.position, cx);
                                            }
                                        },
                                    ),
                                ),
                        )
                    })
                    .into_any_element()
            })
            .collect();
        // Where a drag for a new event is.
        let new = self
            .drag
            .as_ref()
            .filter(|d| !d.days && d.moved && matches!(d.grab, Grab::New) && d.from.0 == day)
            .map(|d| {
                let (from, to) = d.span();
                let said = t!(
                    "calendar-from-to",
                    from = words::minute(from),
                    to = words::minute(to)
                );
                div()
                    .absolute()
                    .left(dp(1.))
                    .right(dp(6.))
                    .top(dp(from as f32 / 60. * HOUR))
                    .h(dp((to - from) as f32 / 60. * HOUR))
                    .px(dp(6.))
                    .rounded(dp(4.))
                    .bg(t.violet.opacity(0.25))
                    .border_1()
                    .border_color(t.violet)
                    .text_size(dp(11.))
                    .line_height(dp(14.))
                    .overflow_hidden()
                    .child(said)
            });
        div()
            .flex_1()
            .min_w(dp(0.))
            .h_full()
            .relative()
            .border_l_1()
            .border_color(t.border)
            // A little room at the right, to press on beside the events.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .right(dp(6.))
                    .children(boxes),
            )
            .children(new)
            .into_any_element()
    }
}

/// A day's number, in the accent's disc today.
fn day_number(number: &str, today: bool, strong: bool, t: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .h(dp(20.))
        .min_w(dp(20.))
        .px(dp(5.))
        .rounded_full()
        .text_size(dp(12.))
        .line_height(dp(16.))
        .map(|d| {
            if today {
                d.bg(crate::ui::primary_fill(0.))
                    .text_color(crate::theme::primary_words())
                    .font_weight(FontWeight::SEMIBOLD)
            } else {
                d.text_color(if strong { t.text } else { t.text3 })
            }
        })
        .child(number.to_string())
}

/// An event on one line: a bar or a dot in its colour, its time, its title.
fn line(seen: &Seen, time: Option<String>, color: Hsla, bar: bool, t: &Theme) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .gap(dp(5.))
        .child(if bar {
            div()
                .flex_none()
                .w(dp(3.))
                .h(dp(13.))
                .rounded(dp(1.5))
                .bg(color)
        } else {
            div().flex_none().size(dp(7.)).rounded_full().bg(color)
        })
        .children(time.map(|time| {
            div()
                .flex_none()
                .text_size(dp(11.))
                .text_color(t.text2)
                .child(time)
        }))
        .child(
            div()
                .flex_1()
                .min_w(dp(0.))
                .truncate()
                .child(words::title(&seen.at.event.title)),
        )
}

/// An event among the hours: as much of it as its height has room for.
fn block(
    seen: &Seen,
    height: f32,
    color: Hsla,
    here: &mirador_calendar::jiff::tz::TimeZone,
    t: &Theme,
) -> impl IntoElement {
    let event = &seen.at.event;
    let time = t!(
        "calendar-from-to",
        from = words::time_of(seen.at.start, here),
        to = words::time_of(seen.at.end, here)
    );
    let title = words::title(&event.title);
    let tall = height >= 44.;
    div()
        .size_full()
        .flex()
        .overflow_hidden()
        .child(div().flex_none().w(dp(3.)).h_full().bg(color))
        .child(
            div()
                .flex_1()
                .min_w(dp(0.))
                .px(dp(5.))
                .py(dp(if tall { 3. } else { 2. }))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .min_w(dp(0.))
                        .items_center()
                        .gap(dp(4.))
                        .child(
                            div()
                                .flex_1()
                                .min_w(dp(0.))
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(title),
                        )
                        .when(event.rule.is_some() || seen.at.id.is_some(), |d| {
                            d.child(icon("reload", 10., t.text3))
                        }),
                )
                .when(tall, |d| {
                    d.child(
                        div().flex().min_w(dp(0.)).child(
                            div()
                                .flex_1()
                                .min_w(dp(0.))
                                .truncate()
                                .text_size(dp(11.))
                                .text_color(t.text2)
                                .child(time),
                        ),
                    )
                })
                .when(height >= 62. && !event.place.trim().is_empty(), |d| {
                    d.child(
                        div().flex().min_w(dp(0.)).child(
                            div()
                                .flex_1()
                                .min_w(dp(0.))
                                .truncate()
                                .text_size(dp(11.))
                                .text_color(t.text2)
                                .child(event.place.trim().to_string()),
                        ),
                    )
                }),
        )
}
