//! The calendar's menus: a list to pick from, or a month to pick a day from, at a point of
//! the window, over everything else the calendar draws.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Focusable as _, MouseButton, Pixels, Point,
    ScrollHandle, SharedString, Window, div,
};
use nimbra_calendar::jiff::civil::Date;

use super::pane::Pane;
use crate::a11y::Accessible as _;
use crate::input::{InputEvent, TextInput};
use crate::theme::{Theme, c};
use crate::ui::{OwnPress as _, Press as _, dp, icon, shadow, to_screen};

pub type Run = Rc<dyn Fn(&mut Pane, &mut Window, &mut Context<Pane>)>;

const ROW: f32 = 32.;
/// The most rows shown at once; more scroll.
const MOST: usize = 11;
/// From this many, a field narrows the list.
const FIND_FROM: usize = 25;
/// A narrowed list shows no more than this.
const FOUND: usize = 60;

#[derive(Clone)]
pub enum Mark {
    None,
    Icon(&'static str),
    Color(u32),
}

/// A choice of a menu.
#[derive(Clone)]
pub struct Item {
    pub label: SharedString,
    pub mark: Mark,
    /// The one there is now: ticked.
    pub on: bool,
    /// Set apart from the one before.
    pub apart: bool,
    pub danger: bool,
    pub run: Run,
}

impl Item {
    pub fn new(
        label: impl Into<SharedString>,
        run: impl Fn(&mut Pane, &mut Window, &mut Context<Pane>) + 'static,
    ) -> Self {
        Item {
            label: label.into(),
            mark: Mark::None,
            on: false,
            apart: false,
            danger: false,
            run: Rc::new(run),
        }
    }

    pub fn icon(mut self, name: &'static str) -> Self {
        self.mark = Mark::Icon(name);
        self
    }

    pub fn color(mut self, color: u32) -> Self {
        self.mark = Mark::Color(color);
        self
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn apart(mut self) -> Self {
        self.apart = true;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

pub type PickDay = Rc<dyn Fn(&mut Pane, Date, &mut Window, &mut Context<Pane>)>;

enum What {
    List {
        items: Vec<Item>,
        lit: Option<usize>,
        find: Option<Entity<TextInput>>,
        scroll: ScrollHandle,
    },
    Days {
        month: Date,
        picked: Date,
        pick: PickDay,
    },
}

pub struct Popup {
    at: Point<Pixels>,
    label: SharedString,
    width: f32,
    what: What,
    focus: FocusHandle,
    /// What had the keyboard: it gets it back.
    back: Option<FocusHandle>,
    _find: Option<gpui::Subscription>,
}

impl Popup {
    pub fn focus(&self, cx: &gpui::App) -> FocusHandle {
        match &self.what {
            What::List {
                find: Some(find), ..
            } => find.focus_handle(cx),
            _ => self.focus.clone(),
        }
    }

    /// The list as it is narrowed: the places of the items shown.
    fn shown(&self, cx: &gpui::App) -> Vec<usize> {
        let What::List { items, find, .. } = &self.what else {
            return Vec::new();
        };
        let typed = find
            .as_ref()
            .map(|f| f.read(cx).text().to_lowercase())
            .unwrap_or_default();
        let words: Vec<&str> = typed.split_whitespace().collect();
        let all = items.iter().enumerate().filter(|(_, item)| {
            let label = item.label.to_lowercase().replace('_', " ");
            words.iter().all(|w| label.contains(w))
        });
        let most = if find.is_some() { FOUND } else { usize::MAX };
        all.map(|(i, _)| i).take(most).collect()
    }

    #[cfg(test)]
    pub fn labels(&self) -> Vec<String> {
        match &self.what {
            What::List { items, .. } => items.iter().map(|i| i.label.to_string()).collect(),
            What::Days { .. } => Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn run_of(&self, label: &str) -> Run {
        let What::List { items, .. } = &self.what else {
            panic!("not a list");
        };
        let found = items.iter().find(|i| i.label == label);
        found
            .unwrap_or_else(|| panic!("no {label} in {:?}", self.labels()))
            .run
            .clone()
    }
}

impl Pane {
    /// Opens a menu of `items` with its top left corner at `at`.
    pub(super) fn open_menu(
        &mut self,
        label: impl Into<SharedString>,
        at: Point<Pixels>,
        width: f32,
        items: Vec<Item>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        let t = self.theme();
        let find = (items.len() >= FIND_FROM)
            .then(|| cx.new(|cx| TextInput::new(cx, &t!("calendar-menu-find"), t.text3, t.violet)));
        let watch = find.as_ref().map(|find| {
            cx.subscribe_in(find, window, |this, _, event, window, cx| match event {
                InputEvent::Changed => {
                    if let Some(What::List { lit, scroll, .. }) =
                        this.popup.as_mut().map(|p| &mut p.what)
                    {
                        *lit = None;
                        scroll.scroll_to_item(0);
                    }
                    cx.notify();
                }
                InputEvent::Down => this.menu_step(1, cx),
                InputEvent::Up => this.menu_step(-1, cx),
                InputEvent::Enter => this.menu_run(window, cx),
                _ => {}
            })
        });
        let on = items.iter().position(|i| i.on);
        let scroll = ScrollHandle::new();
        if let Some(on) = on.filter(|on| *on >= MOST) {
            scroll.scroll_to_top_of_item(on.saturating_sub(MOST / 2));
        }
        let what = What::List {
            items,
            lit: None,
            find,
            scroll,
        };
        self.open_popup(label.into(), at, width, what, watch, window, cx);
    }

    /// Opens a month to pick a day from.
    pub(super) fn open_days(
        &mut self,
        label: impl Into<SharedString>,
        at: Point<Pixels>,
        picked: Date,
        pick: PickDay,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let what = What::Days {
            month: picked.first_of_month(),
            picked,
            pick,
        };
        self.open_popup(label.into(), at, 244., what, None, window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn open_popup(
        &mut self,
        label: SharedString,
        at: Point<Pixels>,
        width: f32,
        what: What,
        find: Option<gpui::Subscription>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let popup = Popup {
            at,
            label,
            width,
            what,
            focus: cx.focus_handle(),
            back: window.focused(cx),
            _find: find,
        };
        window.focus(&popup.focus(cx), cx);
        self.popup = Some(popup);
        cx.notify();
    }

    pub(super) fn close_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(popup) = self.popup.take() {
            match popup.back {
                Some(back) => window.focus(&back, cx),
                None => self.take_focus(window, cx),
            }
            cx.notify();
        }
    }

    pub(super) fn menu_step(&mut self, by: i32, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        if let What::Days { picked, .. } = &popup.what {
            let to = super::layout::plus(*picked, i64::from(by) * 7);
            return self.menu_to_day(to, cx);
        }
        let shown = popup.shown(cx);
        let Some(What::List { lit, scroll, .. }) = self.popup.as_mut().map(|p| &mut p.what) else {
            return;
        };
        if shown.is_empty() {
            return;
        }
        let at = lit.and_then(|lit| shown.iter().position(|i| *i == lit));
        let next = match at {
            None if by > 0 => 0,
            None => shown.len() - 1,
            Some(at) => (at as i32 + by).rem_euclid(shown.len() as i32) as usize,
        };
        *lit = Some(shown[next]);
        scroll.scroll_to_item(next);
        cx.notify();
    }

    /// ← and → in a month: a day back or on.
    pub(super) fn menu_side(&mut self, by: i64, cx: &mut Context<Self>) {
        if let Some(What::Days { picked, .. }) = self.popup.as_ref().map(|p| &p.what) {
            let to = super::layout::plus(*picked, by);
            self.menu_to_day(to, cx);
        }
    }

    fn menu_to_day(&mut self, to: Date, cx: &mut Context<Self>) {
        if let Some(What::Days { month, picked, .. }) = self.popup.as_mut().map(|p| &mut p.what) {
            *picked = to;
            *month = to.first_of_month();
            cx.notify();
        }
    }

    pub(super) fn menu_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        match &popup.what {
            What::Days { picked, pick, .. } => {
                let (picked, pick) = (*picked, pick.clone());
                self.close_popup(window, cx);
                pick(self, picked, window, cx);
            }
            What::List {
                items, lit, find, ..
            } => {
                // Typed enough to leave one: it needs no arrow.
                let only = find.as_ref().and_then(|_| match popup.shown(cx)[..] {
                    [only] => Some(only),
                    _ => None,
                });
                if let Some(run) = lit.or(only).map(|i| items[i].run.clone()) {
                    self.close_popup(window, cx);
                    run(self, window, cx);
                }
            }
        }
    }

    pub(super) fn popup_view(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let popup = self.popup.as_ref()?;
        let inside = match &popup.what {
            What::Days { month, picked, .. } => self.pick_days(t, *month, *picked, cx),
            What::List { .. } => self.pick_list(t, popup, cx),
        };
        let card = div()
            .id("calendar-popup")
            .key_context("CalendarMenu")
            .track_focus(&popup.focus)
            .occlude()
            .own_press()
            .w(dp(popup.width))
            .p(dp(6.))
            .flex()
            .flex_col()
            .rounded(dp(12.))
            .bg(t.raised)
            .border_1()
            .border_color(t.border_strong)
            .shadow(vec![shadow(
                c(0x000000, if t.dark { 0.5 } else { 0.18 }),
                12.,
                32.,
                -6.,
            )])
            .child(inside);
        Some(
            div()
                .id("calendar-popup-out")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_popup(window, cx)),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, window, cx| this.close_popup(window, cx)),
                )
                .child(
                    gpui::anchored()
                        .position(popup.at)
                        .snap_to_window_with_margin(to_screen(8.))
                        .child(card),
                )
                .into_any_element(),
        )
    }

    fn pick_list(&self, t: &Theme, popup: &Popup, cx: &mut Context<Self>) -> AnyElement {
        let What::List {
            items,
            lit,
            find,
            scroll,
        } = &popup.what
        else {
            return div().into_any_element();
        };
        let shown = popup.shown(cx);
        let ticks = items.iter().any(|i| i.on);
        let (hover, count) = (t.hover, shown.len());
        let rows = shown.iter().enumerate().map(|(place, &i)| {
            let item = &items[i];
            let color = if item.danger { t.error } else { t.text };
            let run = item.run.clone();
            div()
                .flex_none()
                .flex()
                .flex_col()
                .when(item.apart && place > 0, |d| {
                    d.child(div().h(dp(1.)).my(dp(5.)).mx(dp(4.)).bg(t.border))
                })
                .child(
                    div()
                        .id(("calendar-menu", i))
                        .role(gpui::Role::MenuItem)
                        .aria_label(item.label.clone())
                        .aria_position_in_set(place + 1)
                        .aria_size_of_set(count)
                        .aria_selected(item.on)
                        .flex()
                        .items_center()
                        .gap(dp(9.))
                        .h(dp(ROW))
                        .px(dp(9.))
                        .rounded(dp(7.))
                        .cursor_pointer()
                        .text_color(color)
                        .when(*lit == Some(i), |d| d.bg(hover))
                        .hover(move |s| s.bg(hover))
                        .press(t)
                        .map(|d| match item.mark {
                            Mark::None => d,
                            Mark::Icon(name) => {
                                d.child(icon(name, 15., if item.danger { t.rose } else { t.text2 }))
                            }
                            Mark::Color(color) => d.child(
                                div()
                                    .flex_none()
                                    .size(dp(10.))
                                    .rounded_full()
                                    .bg(c(color, 1.)),
                            ),
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w(dp(0.))
                                .truncate()
                                .child(item.label.clone()),
                        )
                        .when(ticks, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .w(dp(14.))
                                    .when(item.on, |d| d.child(icon("check", 14., t.violet))),
                            )
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.close_popup(window, cx);
                            run(this, window, cx);
                        })),
                )
        });
        let rows: Vec<_> = rows.collect();
        div()
            .flex()
            .flex_col()
            .when_some(find.clone(), |d, find| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(dp(8.))
                        .h(dp(32.))
                        .px(dp(9.))
                        .mb(dp(6.))
                        .rounded(dp(8.))
                        .bg(t.hover)
                        .child(icon("search", 14., t.text3))
                        .child(div().flex_1().min_w(dp(0.)).child(find)),
                )
            })
            .child(
                div()
                    .id("calendar-menu-list")
                    .role(gpui::Role::Menu)
                    .aria_label(popup.label.clone())
                    .flex()
                    .flex_col()
                    .max_h(dp(ROW * (MOST as f32 + 0.5)))
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .children(rows),
            )
            .when(shown.is_empty(), |d| {
                d.child(
                    div()
                        .px(dp(9.))
                        .py(dp(7.))
                        .text_color(t.text2)
                        .child(t!("calendar-menu-nothing")),
                )
            })
            .into_any_element()
    }

    fn pick_days(
        &self,
        t: &Theme,
        month: Date,
        picked: Date,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let step = |by: i64| {
            cx.listener(move |this: &mut Pane, _: &gpui::ClickEvent, _, cx| {
                if let Some(What::Days { month, .. }) = this.popup.as_mut().map(|p| &mut p.what) {
                    *month = super::layout::plus_months(*month, by);
                    cx.notify();
                }
            })
        };
        let (back, on) = (step(-1), step(1));
        self.small_month(
            t,
            "calendar-pick",
            month,
            Some(picked),
            &Default::default(),
            (Box::new(back), Box::new(on)),
            Rc::new(|this, day, window, cx| {
                let pick = match this.popup.as_ref().map(|p| &p.what) {
                    Some(What::Days { pick, .. }) => pick.clone(),
                    _ => return,
                };
                this.close_popup(window, cx);
                pick(this, day, window, cx);
            }),
            cx,
        )
    }
}

/// An icon button that opens a menu under itself: where it was drawn is where its menu goes.
pub fn below(bounds: &Rc<std::cell::Cell<gpui::Bounds<Pixels>>>) -> Point<Pixels> {
    let b = bounds.get();
    gpui::point(b.origin.x, b.origin.y + b.size.height + to_screen(4.))
}

/// Notes where the element it is put in is drawn, for `below`.
pub fn noted(bounds: &Rc<std::cell::Cell<gpui::Bounds<Pixels>>>) -> impl IntoElement + use<> {
    let bounds = bounds.clone();
    gpui::canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}

/// The name of a control and what it is set to, for a screen reader.
pub fn labelled(
    d: gpui::Stateful<gpui::Div>,
    label: &str,
    value: &str,
) -> gpui::Stateful<gpui::Div> {
    d.a11y_button(crate::a11y::spoken_join([label, value]))
}
