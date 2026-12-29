//! Beside the grids: the small month, the calendars with their colours, the agenda, what a
//! search found, and the menus of a right-click.

use std::collections::HashSet;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, MouseButton, Pixels, Point, SharedString,
    Window, div,
};
use mirador_calendar::book::{COLORS, Calendar, Kind, Seen, Source};
use mirador_calendar::event::Draft;
use mirador_calendar::jiff::Timestamp;
use mirador_calendar::jiff::civil::Date;

use super::desk::here;
use super::layout::{self, days_of, plus};
use super::pane::{Login, Pane, now, same, stop};
use super::popup::Item;
use super::prefs::{self, View};
use super::sheets::Ask;
use super::signin::Provider;
use super::words;
use crate::a11y::Accessible as _;
use crate::theme::{Theme, c};
use crate::ui::{ButtonKind, Press as _, button, dp, icon, icon_button};
use crate::when;

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type Pick = Rc<dyn Fn(&mut Pane, Date, &mut Window, &mut Context<Pane>)>;

/// The column's width, as wide as the reference's.
pub const SIDE: f32 = 232.;
/// The most events a search lists.
const FOUND: usize = 200;

/// What a source is called: its own name, or this computer's.
pub(super) fn source_name(source: &Source) -> SharedString {
    match &source.kind {
        Kind::Here => t!("calendar-on-device"),
        Kind::Link { .. } if source.name.is_empty() => t!("calendar-by-link"),
        _ => source.name.clone().into(),
    }
}

pub(super) fn calendar_title(calendar: &Calendar) -> SharedString {
    if calendar.name.trim().is_empty() {
        t!("calendar-unnamed")
    } else {
        calendar.name.clone().into()
    }
}

impl Pane {
    /// A month as small squares, to go to a day or pick one.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn small_month(
        &self,
        t: &Theme,
        id: &'static str,
        month: Date,
        picked: Option<Date>,
        busy: &HashSet<Date>,
        (back, on): (Click, Click),
        pick: Pick,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let first = layout::month_grid(month, words::first_weekday());
        let today = now().date();
        let arrow = |name: &str, key: &'static str, label: SharedString, click: Click| {
            stop(
                div()
                    .id((id, usize::from(key == "on")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(dp(24.))
                    .rounded(dp(6.))
                    .cursor_pointer()
                    .hover({
                        let hover = t.hover;
                        move |s| s.bg(hover)
                    })
                    .child(icon(name, 13., t.text2)),
                t,
            )
            .a11y_button(label)
            .press(t)
            .on_click(move |event, window, cx| click(event, window, cx))
        };
        let title = words::day(month, when::MONTH_YEAR);
        let heads = (0..7).map(|n| {
            let name = words::weekday(plus(first, n));
            let short: String = name.chars().take(2).collect();
            div()
                .w(gpui::relative(1. / 7.))
                .flex()
                .justify_center()
                .text_size(dp(10.))
                .line_height(dp(16.))
                .text_color(t.text3)
                .child(short)
        });
        let days = (0..42).map(|n| {
            let day = plus(first, n);
            let in_month = day.month() == month.month();
            let (is_picked, is_today) = (picked == Some(day), day == today);
            let pick = pick.clone();
            let hover = t.hover;
            div()
                .w(gpui::relative(1. / 7.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .id((id, 10 + n as usize))
                        .role(gpui::Role::Button)
                        .aria_label(words::day(day, when::FULL_DAY))
                        .aria_selected(is_picked)
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(dp(27.))
                        .rounded_full()
                        .cursor_pointer()
                        .text_size(dp(11.5))
                        .line_height(dp(16.))
                        .text_color(if in_month { t.text } else { t.text3 })
                        .map(|d| {
                            if is_today {
                                d.bg(crate::ui::primary_fill(0.))
                                    .text_color(crate::theme::primary_words())
                                    .font_weight(FontWeight::SEMIBOLD)
                            } else {
                                d.hover(move |s| s.bg(hover))
                            }
                        })
                        .when(is_picked, |d| d.border_1().border_color(t.violet))
                        .when(is_picked && !is_today, |d| d.bg(t.selected))
                        .child(day.day().to_string())
                        .when(busy.contains(&day) && !is_today, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .bottom(dp(3.))
                                    .size(dp(3.))
                                    .rounded_full()
                                    .bg(t.text3),
                            )
                        })
                        .on_click(
                            cx.listener(move |this, _, window, cx| pick(this, day, window, cx)),
                        ),
                )
        });
        let days: Vec<_> = days.collect();
        div()
            .flex()
            .flex_col()
            .gap(dp(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(dp(6.))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(dp(12.5))
                            .child(title),
                    )
                    .child(arrow("back", "back", t!("calendar-month-before"), back))
                    .child(arrow("next", "on", t!("calendar-month-after"), on)),
            )
            .child(div().flex().children(heads))
            .child(div().flex().flex_wrap().gap_y(dp(1.)).children(days))
            .into_any_element()
    }

    pub(super) fn side_view(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let here = here();
        let first = layout::month_grid(self.month, words::first_weekday());
        let busy: HashSet<Date> = self
            .events(first, plus(first, 41), cx)
            .iter()
            .flat_map(|seen| {
                let (from, to) = days_of(&seen.at, &here);
                let days = layout::between(from, to).min(42);
                (0..=days).map(move |n| plus(from, n))
            })
            .collect();
        let step = |by: i64| -> Click {
            Box::new(cx.listener(move |this: &mut Pane, _: &ClickEvent, _, cx| {
                this.month = layout::plus_months(this.month, by);
                cx.notify();
            }))
        };
        let steps = (step(-1), step(1));
        let month = self.small_month(
            t,
            "calendar-small",
            self.month,
            Some(self.day),
            &busy,
            steps,
            Rc::new(|this, day, _, cx| this.show_day(day, cx)),
            cx,
        );
        let sources: Vec<Source> = self.desk.read(cx).book().sources().to_vec();
        let groups: Vec<AnyElement> = sources
            .iter()
            .map(|source| self.source_group(source, t, cx))
            .collect();
        div()
            .id("calendar-side-list")
            .flex_none()
            .w(dp(SIDE))
            .h_full()
            .border_r_1()
            .border_color(t.border)
            .overflow_y_scroll()
            .track_scroll(&self.side)
            .p(dp(10.))
            .flex()
            .flex_col()
            .gap(dp(14.))
            .child(month)
            .children(groups)
            .children(self.offers(t, cx))
            .child(
                div().flex_none().child(
                    stop(
                        button(t, ButtonKind::Ghost, &t!("calendar-add"), None).id("calendar-add"),
                        t,
                    )
                    .a11y_button(t!("calendar-add"))
                    .press_soft()
                    .on_click(cx.listener(|this, _, window, cx| this.open_add(window, cx))),
                ),
            )
            .into_any_element()
    }

    /// The mail accounts whose calendars are not here for want of a sign-in at Microsoft, or
    /// for being added before Google's came along: each with a button for them, until the
    /// user has them or does not want them.
    pub(super) fn offers(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let offered = self.logins.iter().filter(|login| login.offered);
        let offer = |(n, login): (usize, &Login)| {
            let (with, account) = (login.clone(), login.account.clone());
            let (mark, said) = match login.provider() {
                Some(Provider::Google) => (
                    gpui::img(crate::ui::GOOGLE_LOGO.clone())
                        .size(dp(13.))
                        .into_any_element(),
                    t!("calendar-offer-google"),
                ),
                _ => (
                    crate::ui::microsoft_logo(6.).into_any_element(),
                    t!("calendar-offer"),
                ),
            };
            div()
                .id(("calendar-offer", n))
                .flex()
                .flex_col()
                .flex_none()
                .gap(dp(8.))
                .w(dp(SIDE - 20.))
                .p(dp(10.))
                .rounded(dp(9.))
                .border_1()
                .border_color(t.border_strong)
                .child(
                    div().flex().items_center().gap(dp(8.)).child(mark).child(
                        div()
                            .flex_1()
                            .min_w(dp(0.))
                            .truncate()
                            .text_size(dp(12.))
                            .line_height(dp(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(login.email.clone()),
                    ),
                )
                .child(crate::ui::meta(said, t.text2))
                .child(
                    div()
                        .flex()
                        .gap(dp(4.))
                        .child(
                            stop(
                                button(t, ButtonKind::Secondary, &t!("calendar-offer-add"), None)
                                    .id("add"),
                                t,
                            )
                            .a11y_button(t!("calendar-offer-add"))
                            .press_soft()
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.open_offer(with.clone(), window, cx)
                                },
                            )),
                        )
                        .child(
                            stop(
                                button(t, ButtonKind::Ghost, &t!("calendar-offer-not-now"), None)
                                    .id("not-now"),
                                t,
                            )
                            .a11y_button(t!("calendar-offer-not-now"))
                            .press_soft()
                            .on_click(cx.listener(
                                move |_, _, _, cx| {
                                    prefs::came_with_mail(&account);
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .into_any_element()
        };
        offered.enumerate().map(offer).collect()
    }

    fn source_group(&self, source: &Source, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let desk = self.desk.read(cx);
        let calendars: Vec<Calendar> = desk
            .book()
            .calendars()
            .iter()
            .filter(|c| c.source == source.id)
            .cloned()
            .collect();
        let problem = desk.problem(&source.id).cloned();
        let sign_in = problem == Some(mirador_calendar::dav::Failure::SignIn);
        let name = source_name(source);
        let more = {
            let source = source.clone();
            stop(
                icon_button(t, "more")
                    .size(dp(24.))
                    .id(SharedString::from(format!("calendar-more-{}", source.id))),
                t,
            )
            .a11y_button(t!("calendar-options-for", name = name.to_string()))
            .press(t)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.source_menu(source.clone(), event.position(), window, cx)
            }))
        };
        let rows: Vec<AnyElement> = calendars
            .iter()
            .map(|calendar| self.calendar_row(calendar, t, cx))
            .collect();
        let id = source.id.clone();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(dp(26.))
                    .pl(dp(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(dp(0.))
                            .truncate()
                            .text_size(dp(11.5))
                            .line_height(dp(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text2)
                            .child(name),
                    )
                    .child(more),
            )
            .children(rows)
            .children(problem.map(|problem| {
                let said = match Provider::of(&source.kind).filter(|_| sign_in) {
                    Some(provider) => {
                        t!("calendar-browser-ended", provider = provider.name())
                    }
                    None => words::failure(&problem),
                };
                div()
                    .px(dp(6.))
                    .pt(dp(4.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(dp(6.))
                    .child(
                        div()
                            .flex()
                            .gap(dp(6.))
                            .text_size(dp(11.5))
                            .line_height(dp(16.))
                            .text_color(t.text2)
                            .child(div().pt(dp(2.)).child(icon("alert", 12., t.amber)))
                            .child(div().flex_1().min_w(dp(0.)).child(said)),
                    )
                    .when(sign_in, |d| {
                        d.child(
                            stop(
                                button(t, ButtonKind::Secondary, &t!("calendar-sign-in"), None)
                                    .id(SharedString::from(format!("calendar-sign-in-{id}"))),
                                t,
                            )
                            .a11y_button(t!("calendar-sign-in"))
                            .press_soft()
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.open_sign_in(&id, window, cx);
                                },
                            )),
                        )
                    })
            }))
            .into_any_element()
    }

    /// A calendar: its colour as a box that shows or hides its events.
    fn calendar_row(&self, calendar: &Calendar, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let color = c(calendar.color, 1.);
        let shown = calendar.shown;
        let name = calendar_title(calendar);
        let hover = t.hover;
        let (id, menu) = (calendar.id.clone(), calendar.clone());
        stop(
            div()
                .id(SharedString::from(format!("calendar-row-{}", calendar.id)))
                .flex()
                .items_center()
                .gap(dp(9.))
                .h(dp(28.))
                .px(dp(6.))
                .rounded(dp(7.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover)),
            t,
        )
        .role(gpui::Role::CheckBox)
        .aria_label(name.clone())
        .aria_toggled(if shown {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .press(t)
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(dp(15.))
                .rounded(dp(4.))
                .border_1()
                .border_color(color)
                .when(shown, |d| {
                    d.bg(color).child(icon("check", 11., c(0xffffff, 1.)))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w(dp(0.))
                .truncate()
                .text_color(if shown { t.text } else { t.text2 })
                .child(name),
        )
        .when(!calendar.writable, |d| d.child(icon("lock", 11., t.text3)))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.desk
                .update(cx, |desk, cx| desk.set_shown(&id, !shown, cx));
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.calendar_menu(menu.clone(), event.position, window, cx);
            }),
        )
        .into_any_element()
    }

    /// What can be done with an account, a link, or the calendars on this device.
    fn source_menu(
        &mut self,
        source: Source,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = source_name(&source);
        let calendars: Vec<Calendar> = self
            .desk
            .read(cx)
            .book()
            .calendars()
            .iter()
            .filter(|c| c.source == source.id)
            .cloned()
            .collect();
        let mut items: Vec<Item> = calendars
            .into_iter()
            .map(|calendar| {
                Item::new(calendar_title(&calendar), {
                    let calendar = calendar.clone();
                    move |this, window, cx| this.calendar_menu(calendar.clone(), at, window, cx)
                })
                .color(calendar.color)
            })
            .collect();
        let id = source.id.clone();
        match &source.kind {
            Kind::Here => {
                items.push(
                    Item::new(t!("calendar-add-here"), |this, window, cx| {
                        this.open_add_here(window, cx)
                    })
                    .icon("plus")
                    .apart(),
                );
            }
            kind => {
                let sync = id.clone();
                items.push(
                    Item::new(t!("calendar-sync"), move |this, _, cx| {
                        this.desk.update(cx, |desk, cx| desk.sync(&sync, cx));
                    })
                    .icon("reload")
                    .apart(),
                );
                let own = id.clone();
                if matches!(kind, Kind::Dav { .. }) {
                    if self.desk.read(cx).book().is_one_calendar(&id) {
                        let whole = id.clone();
                        items.push(
                            Item::new(t!("calendar-show-whole"), move |this, window, cx| {
                                this.show_whole_account(&whole, window, cx)
                            })
                            .icon("calendar"),
                        );
                    }
                    items.push(
                        Item::new(t!("calendar-edit-account"), move |this, window, cx| {
                            this.open_edit_account(&own, window, cx)
                        })
                        .icon("pencil"),
                    );
                } else if kind.user().is_some() {
                    items.push(
                        Item::new(t!("calendar-sign-in-again"), move |this, window, cx| {
                            this.open_sign_in(&own, window, cx)
                        })
                        .icon("key"),
                    );
                }
                let said = name.to_string();
                items.push(
                    Item::new(t!("calendar-remove-source"), move |this, window, cx| {
                        let id = id.clone();
                        let ask = Ask::new(t!("calendar-remove-title", name = said.clone()), cx)
                            .body(t!("calendar-remove-body"))
                            .danger(t!("calendar-remove"), move |this, _, cx| {
                                this.desk.update(cx, |desk, cx| desk.remove_source(&id, cx));
                            });
                        this.open_ask(ask, window, cx);
                    })
                    .icon("trash")
                    .danger(),
                );
            }
        }
        self.open_menu(name, at, 230., items, window, cx);
    }

    /// One calendar's: its name, its colour, and on this device, away with it.
    pub(super) fn calendar_menu(
        &mut self,
        calendar: Calendar,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = calendar.id.clone();
        let title = calendar_title(&calendar);
        let only = {
            let id = id.clone();
            Item::new(t!("calendar-show-only"), move |this, _, cx| {
                this.desk.update(cx, |desk, cx| {
                    let all: Vec<String> = desk
                        .book()
                        .calendars()
                        .iter()
                        .map(|c| c.id.clone())
                        .collect();
                    for other in all {
                        desk.set_shown(&other, other == id, cx);
                    }
                });
            })
            .icon("eye")
        };
        let rename = {
            let calendar = calendar.clone();
            Item::new(t!("calendar-rename"), move |this, window, cx| {
                this.open_rename(&calendar, window, cx)
            })
            .icon("pencil")
        };
        let mut items = vec![only, rename];
        for (n, color) in COLORS.into_iter().enumerate() {
            let id = id.clone();
            let item = Item::new(color_name(n), move |this, _, cx| {
                this.desk
                    .update(cx, |desk, cx| desk.set_color(&id, color, cx));
            })
            .color(color)
            .on(color == calendar.color);
            items.push(if n == 0 { item.apart() } else { item });
        }
        let here = self
            .desk
            .read(cx)
            .book()
            .source_of(&id)
            .is_some_and(|s| s.kind == Kind::Here);
        if here {
            let said = title.to_string();
            items.push(
                Item::new(t!("calendar-delete-calendar"), move |this, window, cx| {
                    let id = id.clone();
                    let ask = Ask::new(
                        t!("calendar-delete-calendar-title", name = said.clone()),
                        cx,
                    )
                    .body(t!("calendar-delete-calendar-body"))
                    .danger(t!("calendar-delete"), move |this, _, cx| {
                        this.desk.update(cx, |desk, cx| desk.remove_here(&id, cx));
                    });
                    this.open_ask(ask, window, cx);
                })
                .icon("trash")
                .danger()
                .apart(),
            );
        }
        self.open_menu(title, at, 210., items, window, cx);
    }

    // --------------------------------------------------------------------- the agenda

    pub(super) fn agenda(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let last = plus(self.day, self.weeks * 7);
        let events = self.events(self.day, last, cx);
        let here = here();
        let mut days: std::collections::BTreeMap<Date, Vec<Seen>> = Default::default();
        for seen in events {
            let (from, to) = days_of(&seen.at, &here);
            let from = from.max(self.day);
            for n in 0..=layout::between(from, to.min(last)) {
                days.entry(plus(from, n)).or_default().push(seen.clone());
            }
        }
        let none = days.is_empty();
        let groups: Vec<AnyElement> = days
            .iter()
            .map(|(day, events)| self.day_group(*day, events, t, cx))
            .collect();
        let until = words::day(last, when::DAY_MONTH_YEAR);
        self.listing(
            t,
            groups,
            none.then(|| t!("calendar-agenda-empty", day = until)),
            true,
            cx,
        )
    }

    pub(super) fn found(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query(cx);
        let here = here();
        let events = self
            .desk
            .read(cx)
            .book()
            .search(&query, Timestamp::now(), &here, FOUND);
        let mut groups: Vec<(Date, Vec<Seen>)> = Vec::new();
        for seen in events {
            let (day, _) = days_of(&seen.at, &here);
            match groups.last_mut() {
                Some((last, all)) if *last == day => all.push(seen),
                _ => groups.push((day, vec![seen])),
            }
        }
        let none = groups.is_empty();
        let groups: Vec<AnyElement> = groups
            .iter()
            .map(|(day, events)| self.day_group(*day, events, t, cx))
            .collect();
        let nothing = none.then(|| t!("calendar-found-nothing", query = query));
        self.listing(t, groups, nothing, false, cx)
    }

    fn listing(
        &self,
        t: &Theme,
        groups: Vec<AnyElement>,
        nothing: Option<SharedString>,
        goes_on: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id("calendar-list")
            .role(gpui::Role::List)
            .aria_label(t!("calendar-name"))
            .flex_1()
            .min_w(dp(0.))
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.list)
            .child(
                div()
                    .max_w(dp(780.))
                    .px(dp(22.))
                    .py(dp(16.))
                    .flex()
                    .flex_col()
                    .gap(dp(18.))
                    .children(nothing.map(|said| div().text_color(t.text2).child(said)))
                    .children(groups)
                    .when(goes_on, |d| {
                        d.child(
                            div().child(
                                stop(
                                    button(
                                        t,
                                        ButtonKind::Secondary,
                                        &t!("calendar-later-events"),
                                        None,
                                    )
                                    .id("calendar-later"),
                                    t,
                                )
                                .a11y_button(t!("calendar-later-events"))
                                .press_soft()
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.weeks += 8;
                                        cx.notify();
                                    },
                                )),
                            ),
                        )
                    }),
            )
            .into_any_element()
    }

    fn day_group(
        &self,
        day: Date,
        events: &[Seen],
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = now().date();
        let name = match layout::between(today, day) {
            0 => t!("date-today").to_string(),
            1 => t!("calendar-tomorrow").to_string(),
            _ => String::new(),
        };
        let date = if day.year() == today.year() {
            words::day(day, when::FULL_DAY)
        } else {
            t!(
                "calendar-day-and-time",
                day = words::day(day, when::FULL_WEEKDAY),
                time = words::day(day, when::DAY_MONTH_YEAR)
            )
            .to_string()
        };
        let rows: Vec<AnyElement> = events
            .iter()
            .enumerate()
            .map(|(n, seen)| self.list_row(day, n, seen, t, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(dp(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .pb(dp(2.))
                    .when(!name.is_empty(), |d| {
                        d.child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.violet)
                                .child(name),
                        )
                    })
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text2)
                            .child(date),
                    ),
            )
            .children(rows)
            .into_any_element()
    }

    /// An event of the agenda or a search: its time, its title, and where it is.
    fn list_row(
        &self,
        day: Date,
        n: usize,
        seen: &Seen,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let here = here();
        let color = c(self.color_of(seen, cx), 1.);
        let desk = self.desk.read(cx);
        let calendar = desk
            .book()
            .calendar(&seen.key.calendar)
            .map(|c| calendar_title(c).to_string())
            .unwrap_or_default();
        let event = &seen.at.event;
        let mut about = vec![calendar.clone()];
        about.extend((!event.place.trim().is_empty()).then(|| event.place.trim().to_string()));
        about.extend(
            seen.at
                .id
                .is_some()
                .then(|| t!("calendar-repeats").to_string()),
        );
        let picked = self.picked.as_ref().is_some_and(|p| same(p, seen));
        let hover = t.hover;
        let (open, menu) = (seen.clone(), seen.clone());
        stop(
            div()
                .id(SharedString::from(format!(
                    "calendar-list-{day}-{n}-{}",
                    seen.key.href
                )))
                .flex()
                .items_center()
                .gap(dp(12.))
                .px(dp(10.))
                .py(dp(7.))
                .rounded(dp(9.))
                .cursor_pointer()
                .when(picked, |d| d.bg(t.selected))
                .hover(move |s| s.bg(hover)),
            t,
        )
        .role(gpui::Role::ListItem)
        .aria_label(words::spoken(&seen.at, &calendar, &here))
        .press(t)
        .child(
            div()
                .flex_none()
                .w(dp(146.))
                .text_size(dp(12.))
                .text_color(t.text2)
                .child(words::on_day(&seen.at, day, &here)),
        )
        .child(
            div()
                .flex_none()
                .w(dp(3.))
                .h(dp(32.))
                .rounded(dp(1.5))
                .bg(color),
        )
        .child(
            div()
                .flex_1()
                .min_w(dp(0.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .min_w(dp(0.))
                        .font_weight(FontWeight::MEDIUM)
                        .when(event.cancelled, |d| d.line_through().text_color(t.text2))
                        .child(
                            div()
                                .flex_1()
                                .min_w(dp(0.))
                                .truncate()
                                .child(words::title(&event.title)),
                        ),
                )
                .child(
                    div().flex().min_w(dp(0.)).child(
                        div()
                            .flex_1()
                            .min_w(dp(0.))
                            .truncate()
                            .text_size(dp(11.5))
                            .line_height(dp(16.))
                            .text_color(t.text2)
                            .child(about.join(" · ")),
                    ),
                ),
        )
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            this.open_card(open.clone(), event.position(), window, cx)
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.event_menu(menu.clone(), event.position, window, cx);
            }),
        )
        .into_any_element()
    }

    // ------------------------------------------------------------------------- menus

    /// The calendars an event can go to.
    fn others(&self, seen: &Seen, cx: &App) -> Vec<Calendar> {
        let book = self.desk.read(cx).book();
        let all = book.calendars().iter();
        all.filter(|c| c.writable && c.id != seen.key.calendar)
            .cloned()
            .collect()
    }

    pub(super) fn event_menu(
        &mut self,
        seen: Seen,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picked = Some(seen.clone());
        let (edits, removes) = (self.can_edit(&seen, cx), self.can_remove(&seen, cx));
        let others = self.others(&seen, cx);
        let event = seen.at.event.clone();
        let mut items = Vec::new();
        let mut add = |item: Item| items.push(item);
        let of = |run: fn(&mut Pane, &Seen, Point<Pixels>, &mut Window, &mut Context<Pane>)| {
            let seen = seen.clone();
            move |this: &mut Pane, window: &mut Window, cx: &mut Context<Pane>| {
                run(this, &seen, at, window, cx)
            }
        };
        add(Item::new(
            t!("calendar-open"),
            of(|this, seen, at, window, cx| this.open_card(seen.clone(), at, window, cx)),
        )
        .icon("eye"));
        if edits {
            add(Item::new(
                t!("calendar-edit"),
                of(|this, seen, _, window, cx| this.edit(seen.clone(), window, cx)),
            )
            .icon("pencil"));
        }
        if let Some(link) = event.join() {
            add(
                Item::new(t!("calendar-join"), move |_, _, cx| cx.open_url(&link)).icon("external"),
            );
        }
        if edits {
            let toggle = |label, name, change: fn(&mut Draft)| {
                let seen = seen.clone();
                Item::new(
                    label,
                    move |this: &mut Pane, window: &mut Window, cx: &mut Context<Pane>| {
                        let was = seen.at.draft();
                        let mut now = was.clone();
                        change(&mut now);
                        this.propose(seen.clone(), was, now, |_, _, _| {}, window, cx);
                    },
                )
                .icon(name)
            };
            add(if event.free {
                toggle(t!("calendar-show-busy"), "calendar", |d| d.free = false)
            } else {
                toggle(t!("calendar-show-free"), "calendar", |d| d.free = true)
            }
            .apart());
            use mirador_calendar::event::Privacy;
            add(if event.privacy == Privacy::Public {
                toggle(t!("calendar-make-private"), "lock", |d| {
                    d.privacy = Privacy::Private
                })
            } else {
                toggle(t!("calendar-make-public"), "lock", |d| {
                    d.privacy = Privacy::Public
                })
            });
        }
        if self.desk.read(cx).calendar_for_new(None).is_some() {
            add(Item::new(
                t!("calendar-duplicate"),
                of(|this, seen, _, window, cx| this.duplicate(seen, window, cx)),
            )
            .icon("copy")
            .apart());
        }
        if !others.is_empty() {
            if removes && edits {
                add(Item::new(
                    t!("calendar-move-to"),
                    of(|this, seen, at, window, cx| this.pick_calendar(seen, true, at, window, cx)),
                )
                .icon("folder-input"));
            }
            add(Item::new(
                t!("calendar-copy-to"),
                of(|this, seen, at, window, cx| this.pick_calendar(seen, false, at, window, cx)),
            )
            .icon("copy"));
        }
        if !event.guests.is_empty() {
            add(Item::new(
                t!("calendar-write-guests"),
                of(|this, seen, _, _, cx| this.write_guests(seen, cx)),
            )
            .icon("mail"));
        }
        if removes {
            add(Item::new(
                t!("calendar-delete"),
                of(|this, seen, _, window, cx| this.ask_delete(seen.clone(), window, cx)),
            )
            .icon("trash")
            .danger()
            .apart());
        }
        self.open_menu(words::title(&event.title), at, 220., items, window, cx);
    }

    /// Which calendar to move or copy the event to.
    fn pick_calendar(
        &mut self,
        seen: &Seen,
        moves: bool,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self
            .others(seen, cx)
            .into_iter()
            .map(|calendar| {
                let (seen, id) = (seen.clone(), calendar.id.clone());
                Item::new(
                    calendar_title(&calendar),
                    move |this: &mut Pane, _: &mut Window, cx: &mut Context<Pane>| {
                        if !moves {
                            return this.copy_to(&seen, &id, cx);
                        }
                        this.close_card();
                        let done = this
                            .desk
                            .update(cx, |desk, cx| desk.move_to(&seen.key, &id, cx));
                        if let Err(why) = done {
                            this.say(format!("{why:#}").into(), cx);
                        }
                    },
                )
                .color(calendar.color)
            })
            .collect();
        let label = if moves {
            t!("calendar-move-to")
        } else {
            t!("calendar-copy-to")
        };
        self.open_menu(label, at, 220., items, window, cx);
    }

    /// A right-click on an empty place.
    pub(super) fn place_menu(
        &mut self,
        place: (Date, i32),
        days: bool,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut items = Vec::new();
        if self.desk.read(cx).calendar_for_new(None).is_some() {
            items.push(
                Item::new(t!("calendar-new-event"), move |this, window, cx| {
                    this.new_here(place, days, window, cx)
                })
                .icon("plus"),
            );
        }
        for (n, view) in View::ALL.into_iter().enumerate() {
            let item = Item::new(view.name(), move |this, _, cx| {
                this.show_day(place.0, cx);
                this.show(view, cx);
            })
            .on(view == self.view);
            items.push(if n == 0 { item.apart() } else { item });
        }
        let label = words::day(place.0, when::FULL_DAY);
        self.open_menu(label, at, 200., items, window, cx);
    }
}

/// A colour's name, in the order of `COLORS`.
pub(super) fn color_name(n: usize) -> SharedString {
    match n {
        0 => t!("calendar-color-violet"),
        1 => t!("calendar-color-blue"),
        2 => t!("calendar-color-green"),
        3 => t!("calendar-color-orange"),
        4 => t!("calendar-color-red"),
        5 => t!("calendar-color-purple"),
        6 => t!("calendar-color-olive"),
        _ => t!("calendar-color-brown"),
    }
}
